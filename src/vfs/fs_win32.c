#include <windows.h>

#include "nx_vfs.h"
#include "vfs_int.h"

#include <stdlib.h>
#include <string.h>
#include <wchar.h>

typedef char *(CDECL *unix_name_fn)(const wchar_t *);

struct nx_vfs_root {
    wchar_t *path;
    size_t len;
    unix_name_fn unix_name;
    char *upath;
    size_t ulen;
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

static int same_unix_file(const char *u, size_t n, const BY_HANDLE_FILE_INFORMATION *fi)
{
    BY_HANDLE_FILE_INFORMATION f2;
    wchar_t *w;
    HANDLE h;
    int wn, i, ok;

    if (n == 0 || n > 32000 || u[0] != '/')
        return 0;
    wn = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, u, (int)n, NULL, 0);
    if (wn <= 0)
        return 0;
    w = malloc(((size_t)wn + 9) * sizeof *w);
    if (!w)
        return 0;
    memcpy(w, L"\\\\?\\unix", 8 * sizeof *w);
    MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, u, (int)n, w + 8, wn);
    w[8 + wn] = L'\0';
    for (i = 8; i < 8 + wn; i++)
        if (w[i] == L'/')
            w[i] = L'\\';
    h = CreateFileW(w, FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                    NULL, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                    NULL);
    free(w);
    if (h == INVALID_HANDLE_VALUE)
        return 0;
    ok = GetFileInformationByHandle(h, &f2) &&
         f2.dwVolumeSerialNumber == fi->dwVolumeSerialNumber &&
         f2.nFileIndexHigh == fi->nFileIndexHigh && f2.nFileIndexLow == fi->nFileIndexLow;
    CloseHandle(h);
    return ok;
}

static int find_unix_name(unix_name_fn *out)
{
    HMODULE nt = GetModuleHandleW(L"ntdll.dll"), k32 = GetModuleHandleW(L"kernel32.dll");

    *out = k32 ? (unix_name_fn)(void (*)(void))GetProcAddress(k32, "wine_get_unix_file_name") : NULL;
    return *out || !((nt && GetProcAddress(nt, "wine_get_version")) ||
                     GetFileAttributesW(L"\\\\?\\unix\\") != INVALID_FILE_ATTRIBUTES);
}

static nx_vfs_err root_unix(nx_vfs_root *r, const BY_HANDLE_FILE_INFORMATION *fi)
{
    char *u;

    if (!find_unix_name(&r->unix_name))
        return NX_VFS_E_IO;
    if (!r->unix_name)
        return NX_VFS_OK;
    u = r->unix_name(r->path);
    if (!u)
        return NX_VFS_E_IO;
    r->ulen = strlen(u);
    while (r->ulen > 0 && u[r->ulen - 1] == '/')
        r->ulen--;
    r->upath = malloc(r->ulen + 1);
    if (r->upath) {
        memcpy(r->upath, u, r->ulen);
        r->upath[r->ulen] = '\0';
    }
    HeapFree(GetProcessHeap(), 0, u);
    if (!r->upath)
        return NX_VFS_E_NOMEM;
    return same_unix_file(r->upath, r->ulen, fi) ? NX_VFS_OK : NX_VFS_E_IO;
}

nx_vfs_err nx_vfs_root_open(const char *path, nx_vfs_root **out)
{
    BY_HANDLE_FILE_INFORMATION fi;
    nx_vfs_root *r;
    nx_vfs_err e;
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
    r = calloc(1, sizeof *r);
    if (!r) {
        CloseHandle(h);
        return NX_VFS_E_NOMEM;
    }
    r->path = final_path(h, &r->len);
    CloseHandle(h);
    e = r->path ? root_unix(r, &fi) : NX_VFS_E_IO;
    if (e != NX_VFS_OK) {
        nx_vfs_root_close(r);
        return e;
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
    free(root->upath);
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
        if (rl)
            *o++ = L'\\';
        *o++ = L'*';
    }
    *o = L'\0';
    return w;
}

static nx_vfs_err dir_chain(const nx_vfs_root *root, const char *rel, size_t rl);

static int fold(int c)
{
    return (c >= 'A' && c <= 'Z') ? c + ('a' - 'A') : c;
}

int nx_vfs_unlinked(const wchar_t *dir, const wchar_t *path)
{
    size_t i = 0, n = wcslen(dir), m;
    unix_name_fn name;
    char *base, *full;
    int ok = 0;

    if (!find_unix_name(&name))
        return 0;
    if (!name)
        return 1;
    while (n > 0 && dir[n - 1] == L'\\')
        n--;
    if (wcsncmp(dir, path, n) != 0 || path[n] != L'\\')
        return 0;
    base = name(dir);
    full = name(path);
    if (base && full) {
        m = strlen(base);
        while (m > 0 && base[m - 1] == '/')
            m--;
        if (strncmp(base, full, m) == 0) {
            while (path[n + i] && fold((unsigned char)full[m + i]) ==
                                      (path[n + i] == L'\\' ? '/' : fold(path[n + i])))
                i++;
            ok = !path[n + i] && !full[m + i];
        }
    }
    if (base)
        HeapFree(GetProcessHeap(), 0, base);
    if (full)
        HeapFree(GetProcessHeap(), 0, full);
    return ok;
}

static const wchar_t *plain(const wchar_t *p, int *unc)
{
    *unc = 1;
    if (wcsncmp(p, L"\\\\?\\UNC\\", 8) == 0)
        return p + 8;
    *unc = 0;
    if (wcsncmp(p, L"\\\\?\\", 4) == 0)
        return p + 4;
    *unc = wcsncmp(p, L"\\\\", 2) == 0;
    return *unc ? p + 2 : p;
}

static nx_vfs_err check_final(HANDLE h, const wchar_t *full)
{
    size_t n = 0;
    wchar_t *f = final_path(h, &n);
    const wchar_t *a, *b;
    int ua, ub;
    nx_vfs_err e;

    if (!f)
        return NX_VFS_E_IO;
    a = plain(f, &ua);
    b = plain(full, &ub);
    e = (ua == ub && CompareStringOrdinal(a, (int)wcslen(a), b, (int)wcslen(b), TRUE) == CSTR_EQUAL)
            ? NX_VFS_OK
            : NX_VFS_E_ESCAPE;
    free(f);
    return e;
}

static nx_vfs_err check_unix(const nx_vfs_root *r, const wchar_t *full, const char *rel,
                             const BY_HANDLE_FILE_INFORMATION *fi)
{
    size_t i, n, rl = strlen(rel);
    nx_vfs_err e = NX_VFS_E_REPARSE;
    char *u;

    if (!r->unix_name)
        return NX_VFS_OK;
    u = r->unix_name(full);
    if (!u)
        return NX_VFS_E_IO;
    n = strlen(u);
    if (n == r->ulen + 1 + rl && memcmp(u, r->upath, r->ulen) == 0 && u[r->ulen] == '/') {
        for (i = 0; i < rl && fold((unsigned char)u[r->ulen + 1 + i]) == fold((unsigned char)rel[i]);
             i++)
            ;
        if (i == rl)
            e = same_unix_file(u, n, fi) ? NX_VFS_OK : NX_VFS_E_CHANGED;
    }
    HeapFree(GetProcessHeap(), 0, u);
    return e;
}

static nx_vfs_err check_handle(const nx_vfs_root *r, HANDLE h, const wchar_t *full,
                               const char *rel, BY_HANDLE_FILE_INFORMATION *fi)
{
    FILE_ATTRIBUTE_TAG_INFO ti;
    nx_vfs_err e;

    if (GetFileType(h) != FILE_TYPE_DISK)
        return NX_VFS_E_NOT_REGULAR;
    if (!GetFileInformationByHandle(h, fi) ||
        !GetFileInformationByHandleEx(h, FileAttributeTagInfo, &ti, sizeof ti))
        return NX_VFS_E_IO;
    if (((fi->dwFileAttributes | ti.FileAttributes) & FILE_ATTRIBUTE_REPARSE_POINT) ||
        ti.ReparseTag != 0)
        return NX_VFS_E_REPARSE;
    if ((fi->dwFileAttributes | ti.FileAttributes) &
        (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_DEVICE))
        return NX_VFS_E_NOT_REGULAR;
    if (fi->nNumberOfLinks != 1)
        return NX_VFS_E_LINKS;
    e = check_final(h, full);
    if (e == NX_VFS_OK)
        e = check_unix(r, full, rel, fi);
    return e;
}

static nx_vfs_err open_checked(const nx_vfs_root *r, const char *rel, int scan, HANDLE *out,
                               BY_HANDLE_FILE_INFORMATION *fi)
{
    wchar_t *full = join(r, rel, strlen(rel), 0);
    nx_vfs_err e;
    HANDLE h;

    *out = INVALID_HANDLE_VALUE;
    if (!full)
        return NX_VFS_E_NOMEM;
    h = CreateFileW(full, scan ? FILE_READ_ATTRIBUTES : GENERIC_READ,
                    scan ? FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE : FILE_SHARE_READ,
                    NULL, OPEN_EXISTING, FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_SEQUENTIAL_SCAN,
                    NULL);
    if (h == INVALID_HANDLE_VALUE) {
        DWORD err = GetLastError(), at = GetFileAttributesW(full);
        free(full);
        if (at != INVALID_FILE_ATTRIBUTES && (at & FILE_ATTRIBUTE_REPARSE_POINT))
            return NX_VFS_E_REPARSE;
        if (at != INVALID_FILE_ATTRIBUTES && (at & FILE_ATTRIBUTE_DIRECTORY))
            return NX_VFS_E_NOT_REGULAR;
        return not_found(err) ? NX_VFS_E_NOTFOUND : NX_VFS_E_IO;
    }
    e = check_handle(r, h, full, rel, fi);
    free(full);
    if (e != NX_VFS_OK) {
        CloseHandle(h);
        return e;
    }
    *out = h;
    return NX_VFS_OK;
}

nx_vfs_err nx_vfs_read(const nx_vfs_root *root, const char *mod_path, uint64_t expect_size,
                       unsigned char **buf, size_t *len)
{
    char p[NX_VFS_PATH_MAX + 1];
    BY_HANDLE_FILE_INFORMATION fi;
    const char *slash;
    unsigned char *b = NULL, extra;
    uint64_t size, got = 0;
    HANDLE h;
    DWORD rd;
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
    e = open_checked(root, p, 0, &h, &fi);
    if (e != NX_VFS_OK)
        return e;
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
    size_t files, directories;
    int stray;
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
        if (!w->stray && GetLastError() != ERROR_FILE_NOT_FOUND)
            nx_vfs__report(w->log, w->ctx, w->slot, w->rel, rl, NX_VFS_E_IO);
        return NX_VFS_OK;
    }
    do {
        char nm[MAX_PATH + 1];
        size_t nl, cl, start = rl ? rl + 1 : 0;
        int ok;
        DWORD at = fd.dwFileAttributes;
        nx_vfs_err e;

        if (wcscmp(fd.cFileName, L".") == 0 || wcscmp(fd.cFileName, L"..") == 0)
            continue;
        if (((at & FILE_ATTRIBUTE_DIRECTORY) ? ++w->directories : ++w->files) > NX_VFS_FILES_MAX) {
            if (!w->stray)
                nx_vfs__report(w->log, w->ctx, w->slot, w->rel, rl, NX_VFS_E_COUNT);
            ret = NX_VFS_E_COUNT;
            break;
        }
        ok = ascii_name(fd.cFileName, nm, sizeof nm, &nl);
        cl = start + nl;
        if (cl >= NX_VFS_REL_MAX) {
            if (!w->stray)
                nx_vfs__report(w->log, w->ctx, w->slot, w->rel, rl, NX_VFS_E_TOO_LONG);
            continue;
        }
        if (rl)
            w->rel[rl] = '/';
        memcpy(w->rel + start, nm, nl + 1);
        if (w->stray) {
            int folder = (at & FILE_ATTRIBUTE_DIRECTORY) != 0;
            if (!ok || (at & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DEVICE)) ||
                !nx_vfs__stray(w->idx, w->slot, w->rel, folder))
                continue;
            if (folder) {
                if (depth < NX_VFS_DEPTH_MAX)
                    walk(w, cl, depth + 1);
                continue;
            }
            nx_vfs__report(w->log, w->ctx, w->slot, w->rel, cl, NX_VFS_E_FOLDER);
            if (rl)
                break;
            continue;
        }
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
            char tmp[NX_VFS_PATH_MAX + 1];
            BY_HANDLE_FILE_INFORMATION fi;
            HANDLE h;
            e = nx_vfs_path_normalize(w->rel, cl, NX_VFS_FILE, tmp);
            if (e == NX_VFS_OK)
                e = open_checked(w->root, w->rel, 1, &h, &fi);
            if (e == NX_VFS_OK) {
                CloseHandle(h);
                e = nx_vfs_index_add_file(w->idx, w->slot, w->rel, cl,
                                          ((uint64_t)fi.nFileSizeHigh << 32) | fi.nFileSizeLow);
            }
            if (e == NX_VFS_E_COUNT || e == NX_VFS_E_MOD_SIZE || e == NX_VFS_E_NOMEM) {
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
    if (ret == NX_VFS_OK) {
        w->stray = 1;
        w->files = w->directories = 0;
        w->rel[0] = '\0';
        walk(w, 0, 0);
    }
    free(w);
    return ret;
}
