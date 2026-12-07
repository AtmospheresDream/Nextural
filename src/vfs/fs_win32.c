#include <windows.h>

#include "nx_vfs.h"
#include "vfs_int.h"

#include <stdlib.h>
#include <string.h>
#include <wchar.h>

struct nx_vfs_root {
    wchar_t *path;
    size_t len;
};

static int not_found(DWORD err)
{
    return err == ERROR_FILE_NOT_FOUND || err == ERROR_PATH_NOT_FOUND ||
           err == ERROR_INVALID_NAME || err == ERROR_DIRECTORY;
}

static wchar_t *final_path(HANDLE h, size_t *len)
{
    DWORD n = GetFinalPathNameByHandleW(h, NULL, 0, FILE_NAME_NORMALIZED | VOLUME_NAME_DOS);
    DWORD m;
    wchar_t *b;

    if (n == 0)
        return NULL;
    b = malloc((size_t)n * sizeof *b);
    if (!b)
        return NULL;
    m = GetFinalPathNameByHandleW(h, b, n, FILE_NAME_NORMALIZED | VOLUME_NAME_DOS);
    if (m == 0 || m >= n) {
        free(b);
        return NULL;
    }
    b[m] = L'\0';
    *len = m;
    return b;
}

nx_vfs_err nx_vfs_root_open(const char *path, nx_vfs_root **out)
{
    BY_HANDLE_FILE_INFORMATION fi;
    nx_vfs_root *r;
    wchar_t *w;
    HANDLE h;
    int wn;

    if (!out)
        return NX_VFS_E_ARG;
    *out = NULL;
    if (!path || !*path)
        return NX_VFS_E_ARG;
    wn = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path, -1, NULL, 0);
    if (wn <= 0)
        return NX_VFS_E_ARG;
    w = malloc((size_t)wn * sizeof *w);
    if (!w)
        return NX_VFS_E_NOMEM;
    MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path, -1, w, wn);
    h = CreateFileW(w, FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                    NULL, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, NULL);
    free(w);
    if (h == INVALID_HANDLE_VALUE)
        return not_found(GetLastError()) ? NX_VFS_E_NOTFOUND : NX_VFS_E_IO;
    if (!GetFileInformationByHandle(h, &fi) || !(fi.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY)) {
        CloseHandle(h);
        return NX_VFS_E_NOT_REGULAR;
    }
    r = malloc(sizeof *r);
    if (!r) {
        CloseHandle(h);
        return NX_VFS_E_NOMEM;
    }
    r->path = final_path(h, &r->len);
    CloseHandle(h);
    if (!r->path) {
        free(r);
        return NX_VFS_E_IO;
    }
    while (r->len > 0 && r->path[r->len - 1] == L'\\')
        r->path[--r->len] = L'\0';
    *out = r;
    return NX_VFS_OK;
}

void nx_vfs_root_close(nx_vfs_root *root)
{
    if (!root)
        return;
    free(root->path);
    free(root);
}

static wchar_t *join(const nx_vfs_root *r, const char *rel, size_t rl, int star)
{
    size_t i, n = r->len + 1 + rl + (star ? 2 : 0) + 1;
    wchar_t *w = malloc(n * sizeof *w), *o;

    if (!w)
        return NULL;
    memcpy(w, r->path, r->len * sizeof *w);
    o = w + r->len;
    *o++ = L'\\';
    for (i = 0; i < rl; i++)
        *o++ = rel[i] == '/' ? L'\\' : (wchar_t)(unsigned char)rel[i];
    if (star) {
        *o++ = L'\\';
        *o++ = L'*';
    }
    *o = L'\0';
    return w;
}

static nx_vfs_err dir_chain(const nx_vfs_root *root, const char *rel, size_t rl);

static wchar_t fold(wchar_t c)
{
    return (c >= L'A' && c <= L'Z') ? (wchar_t)(c + (L'a' - L'A')) : c;
}

static nx_vfs_err check_final(HANDLE h, const nx_vfs_root *r, const char *rel)
{
    size_t n = 0, i, rl = strlen(rel);
    wchar_t *f = final_path(h, &n);
    nx_vfs_err e = NX_VFS_E_ESCAPE;

    if (!f)
        return NX_VFS_E_IO;
    if (n == r->len + 1 + rl && wcsncmp(f, r->path, r->len) == 0 && f[r->len] == L'\\') {
        e = NX_VFS_OK;
        for (i = 0; i < rl; i++) {
            wchar_t want = rel[i] == '/' ? L'\\' : (wchar_t)(unsigned char)rel[i];
            if (fold(f[r->len + 1 + i]) != fold(want)) {
                e = NX_VFS_E_ESCAPE;
                break;
            }
        }
    }
    free(f);
    return e;
}

nx_vfs_err nx_vfs_read(const nx_vfs_root *root, const char *mod_path, uint64_t expect_size,
                       unsigned char **buf, size_t *len)
{
    char p[NX_VFS_PATH_MAX + 1];
    BY_HANDLE_FILE_INFORMATION fi;
    const char *slash;
    unsigned char *b = NULL, extra;
    uint64_t size, got = 0;
    wchar_t *full;
    HANDLE h;
    DWORD rd, at;
    nx_vfs_err e;

    if (!buf || !len)
        return NX_VFS_E_ARG;
    *buf = NULL;
    *len = 0;
    if (!root || !mod_path)
        return NX_VFS_E_ARG;
    e = nx_vfs_path_normalize(mod_path, strlen(mod_path), NX_VFS_FILE | NX_VFS_KEEP_CASE, p);
    if (e != NX_VFS_OK)
        return e;
    slash = strrchr(p, '/');
    if (slash) {
        e = dir_chain(root, p, (size_t)(slash - p));
        if (e != NX_VFS_OK)
            return e;
    }
    full = join(root, p, strlen(p), 0);
    if (!full)
        return NX_VFS_E_NOMEM;
    at = GetFileAttributesW(full);
    if (at != INVALID_FILE_ATTRIBUTES && (at & FILE_ATTRIBUTE_REPARSE_POINT)) {
        free(full);
        return NX_VFS_E_REPARSE;
    }
    h = CreateFileW(full, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING,
                    FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_SEQUENTIAL_SCAN, NULL);
    if (h == INVALID_HANDLE_VALUE) {
        DWORD err = GetLastError();
        at = GetFileAttributesW(full);
        free(full);
        if (at != INVALID_FILE_ATTRIBUTES && (at & FILE_ATTRIBUTE_REPARSE_POINT))
            return NX_VFS_E_REPARSE;
        if (at != INVALID_FILE_ATTRIBUTES && (at & FILE_ATTRIBUTE_DIRECTORY))
            return NX_VFS_E_NOT_REGULAR;
        return not_found(err) ? NX_VFS_E_NOTFOUND : NX_VFS_E_IO;
    }
    free(full);
    if (GetFileType(h) != FILE_TYPE_DISK) {
        e = NX_VFS_E_NOT_REGULAR;
        goto done;
    }
    if (!GetFileInformationByHandle(h, &fi)) {
        e = NX_VFS_E_IO;
        goto done;
    }
    if (fi.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) {
        e = NX_VFS_E_REPARSE;
        goto done;
    }
    if (fi.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_DEVICE)) {
        e = NX_VFS_E_NOT_REGULAR;
        goto done;
    }
    if (fi.nNumberOfLinks != 1) {
        e = NX_VFS_E_LINKS;
        goto done;
    }
    e = check_final(h, root, p);
    if (e != NX_VFS_OK)
        goto done;
    size = ((uint64_t)fi.nFileSizeHigh << 32) | fi.nFileSizeLow;
    if (size > NX_VFS_FILE_SIZE_MAX) {
        e = NX_VFS_E_SIZE;
        goto done;
    }
    if (expect_size != NX_VFS_SIZE_ANY && size != expect_size) {
        e = NX_VFS_E_CHANGED;
        goto done;
    }
    b = malloc(size ? (size_t)size : 1);
    if (!b) {
        e = NX_VFS_E_NOMEM;
        goto done;
    }
    while (got < size) {
        DWORD want = (size - got > (UINT64_C(1) << 20)) ? (DWORD)1 << 20 : (DWORD)(size - got);
        rd = 0;
        if (!ReadFile(h, b + got, want, &rd, NULL)) {
            e = NX_VFS_E_IO;
            goto done;
        }
        if (rd == 0) {
            e = NX_VFS_E_CHANGED;
            goto done;
        }
        got += rd;
    }
    rd = 0;
    if (!ReadFile(h, &extra, 1, &rd, NULL)) {
        e = NX_VFS_E_IO;
        goto done;
    }
    if (rd != 0) {
        e = NX_VFS_E_CHANGED;
        goto done;
    }
    *buf = b;
    *len = (size_t)size;
    b = NULL;
done:
    free(b);
    CloseHandle(h);
    return e;
}

typedef struct walk_ctx {
    nx_vfs_index *idx;
    const nx_vfs_root *root;
    int slot;
    size_t seen;
    nx_vfs_log_fn log;
    void *ctx;
    char rel[NX_VFS_REL_MAX];
} walk_ctx;

static int ascii_name(const wchar_t *w, char *out, size_t cap, size_t *n)
{
    size_t i;
    int ok = 1;

    for (i = 0; w[i] && i + 1 < cap; i++) {
        if (w[i] < 0x20 || w[i] >= 0x7f) {
            out[i] = '?';
            ok = 0;
        } else {
            out[i] = (char)w[i];
        }
    }
    if (w[i])
        ok = 0;
    out[i] = '\0';
    *n = i;
    return ok;
}

static nx_vfs_err walk(walk_ctx *w, size_t rl, size_t depth)
{
    WIN32_FIND_DATAW fd;
    wchar_t *pat = join(w->root, w->rel, rl, 1);
    nx_vfs_err ret = NX_VFS_OK;
    HANDLE fh;

    if (!pat)
        return NX_VFS_E_NOMEM;
    fh = FindFirstFileExW(pat, FindExInfoBasic, &fd, FindExSearchNameMatch, NULL, 0);
    free(pat);
    if (fh == INVALID_HANDLE_VALUE) {
        if (GetLastError() != ERROR_FILE_NOT_FOUND)
            nx_vfs__report(w->log, w->ctx, w->slot, w->rel, rl, NX_VFS_E_IO);
        return NX_VFS_OK;
    }
    do {
        char nm[MAX_PATH + 1];
        size_t nl, cl;
        int ok;
        DWORD at = fd.dwFileAttributes;
        nx_vfs_err e;

        if (wcscmp(fd.cFileName, L".") == 0 || wcscmp(fd.cFileName, L"..") == 0)
            continue;
        if (++w->seen > NX_VFS_FILES_MAX) {
            nx_vfs__report(w->log, w->ctx, w->slot, w->rel, rl, NX_VFS_E_COUNT);
            ret = NX_VFS_E_COUNT;
            break;
        }
        ok = ascii_name(fd.cFileName, nm, sizeof nm, &nl);
        cl = rl + 1 + nl;
        if (cl >= NX_VFS_REL_MAX) {
            nx_vfs__report(w->log, w->ctx, w->slot, w->rel, rl, NX_VFS_E_TOO_LONG);
            continue;
        }
        w->rel[rl] = '/';
        memcpy(w->rel + rl + 1, nm, nl + 1);
        if (!ok) {
            e = NX_VFS_E_BYTE;
        } else if (at & FILE_ATTRIBUTE_REPARSE_POINT) {
            e = NX_VFS_E_REPARSE;
        } else if (at & FILE_ATTRIBUTE_DIRECTORY) {
            char tmp[NX_VFS_PATH_MAX + 1];
            e = nx_vfs_path_normalize(w->rel, cl, 0, tmp);
            if (e == NX_VFS_OK && depth + 1 > NX_VFS_DEPTH_MAX)
                e = NX_VFS_E_DEPTH;
            if (e == NX_VFS_OK) {
                e = walk(w, cl, depth + 1);
                if (e != NX_VFS_OK) {
                    ret = e;
                    break;
                }
                continue;
            }
        } else if (at & FILE_ATTRIBUTE_DEVICE) {
            e = NX_VFS_E_NOT_REGULAR;
        } else {
            uint64_t size = ((uint64_t)fd.nFileSizeHigh << 32) | fd.nFileSizeLow;
            e = nx_vfs_index_add_file(w->idx, w->slot, w->rel, cl, size);
            if (e == NX_VFS_E_COUNT || e == NX_VFS_E_NOMEM) {
                nx_vfs__report(w->log, w->ctx, w->slot, w->rel, cl, e);
                ret = e;
                break;
            }
        }
        if (e != NX_VFS_OK)
            nx_vfs__report(w->log, w->ctx, w->slot, w->rel, cl, e);
    } while (FindNextFileW(fh, &fd));
    FindClose(fh);
    w->rel[rl] = '\0';
    return ret;
}

static nx_vfs_err dir_chain(const nx_vfs_root *root, const char *rel, size_t rl)
{
    size_t i;

    for (i = 1; i <= rl; i++) {
        wchar_t *p;
        DWORD at;
        if (i < rl && rel[i] != '/')
            continue;
        p = join(root, rel, i, 0);
        if (!p)
            return NX_VFS_E_NOMEM;
        at = GetFileAttributesW(p);
        free(p);
        if (at == INVALID_FILE_ATTRIBUTES || !(at & FILE_ATTRIBUTE_DIRECTORY))
            return NX_VFS_E_NOTFOUND;
        if (at & FILE_ATTRIBUTE_REPARSE_POINT)
            return NX_VFS_E_REPARSE;
    }
    return NX_VFS_OK;
}

nx_vfs_err nx_vfs_index_scan(nx_vfs_index *idx, int slot, const nx_vfs_root *root,
                             nx_vfs_log_fn log, void *ctx)
{
    walk_ctx *w;
    size_t i;
    nx_vfs_err ret = NX_VFS_OK;

    if (!nx_vfs__slot_ok(idx, slot) || !root)
        return NX_VFS_E_ARG;
    w = calloc(1, sizeof *w);
    if (!w)
        return NX_VFS_E_NOMEM;
    w->idx = idx;
    w->root = root;
    w->slot = slot;
    w->log = log;
    w->ctx = ctx;
    for (i = 0; ret == NX_VFS_OK; i++) {
        int skip;
        size_t k, rl, depth = 1;
        const char *r = nx_vfs__scan_root(idx, slot, i, &skip);
        nx_vfs_err e;

        if (!r)
            break;
        if (skip)
            continue;
        rl = strlen(r);
        for (k = 0; k < rl; k++)
            depth += r[k] == '/';
        if (depth > NX_VFS_DEPTH_MAX) {
            nx_vfs__report(log, ctx, slot, r, rl, NX_VFS_E_DEPTH);
            continue;
        }
        e = dir_chain(root, r, rl);
        if (e == NX_VFS_E_NOTFOUND)
            continue;
        if (e != NX_VFS_OK) {
            nx_vfs__report(log, ctx, slot, r, rl, e);
            if (e == NX_VFS_E_NOMEM)
                ret = e;
            continue;
        }
        memcpy(w->rel, r, rl + 1);
        ret = walk(w, rl, depth);
    }
    free(w);
    return ret;
}
