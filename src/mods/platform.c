#include "mods_int.h"
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#ifdef _WIN32
#include <windows.h>
#include <io.h>
#include <fcntl.h>
#include <wchar.h>
#else
#include "../vfs/vfs_int.h"
#include <dirent.h>
#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>
#endif

struct nx_mod_output {
    FILE *file;
#ifdef _WIN32
    wchar_t *dir, *tmp;
#else
    int dir;
    char tmp[64];
#endif
};
#ifdef _WIN32
static wchar_t *wide(const char *path)
{
    int n = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path, -1, NULL, 0);
    wchar_t *w;
    if (n <= 0 || n > 32768) return NULL;
    w = malloc((size_t)n * sizeof *w);
    if (w && !MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path, -1, w, n)) { free(w); return NULL; }
    return w;
}
static wchar_t *join(const wchar_t *base, const char *rel)
{
    size_t n = wcslen(base), r = strlen(rel), i;
    wchar_t *w;
    if ((uint64_t)n + r + 2 > 32768) return NULL;
    w = malloc((n + r + 2) * sizeof *w);
    if (!w) return NULL;
    memcpy(w, base, n * sizeof *w);
    w[n++] = L'\\';
    for (i = 0; i < r; ++i) w[n + i] = rel[i] == '/' ? L'\\' : (wchar_t)(unsigned char)rel[i];
    w[n + r] = 0;
    return w;
}
static int dir_ok(const wchar_t *w)
{
    DWORD at = GetFileAttributesW(w);
    return at != INVALID_FILE_ATTRIBUTES && (at & FILE_ATTRIBUTE_DIRECTORY) && !(at & FILE_ATTRIBUTE_REPARSE_POINT);
}
nx_mod_error nx_mod_list_folders(const char *dir, nx_mod_folder_fn fn, void *ctx)
{
    wchar_t *base = wide(dir), *pat;
    WIN32_FIND_DATAW f;
    HANDLE h;
    nx_mod_error e = NX_MOD_OK;
    if (!base || !dir_ok(base)) { free(base); return NX_MOD_IO; }
    pat = join(base, "*"); free(base);
    if (!pat) return NX_MOD_MEMORY;
    h = FindFirstFileW(pat, &f); free(pat);
    if (h == INVALID_HANDLE_VALUE) return GetLastError() == ERROR_FILE_NOT_FOUND ? NX_MOD_OK : NX_MOD_IO;
    do {
        char name[261]; size_t i;
        int folder = (f.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0;
        if (!wcscmp(f.cFileName, L".") || !wcscmp(f.cFileName, L"..")) continue;
        for (i = 0; i < 260 && f.cFileName[i]; ++i) name[i] = f.cFileName[i] >= 32 && f.cFileName[i] < 127 ? (char)f.cFileName[i] : '?';
        name[i] = 0;
        if (!fn(ctx, name, !folder ? -1 : !(f.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT))) { e = NX_MOD_LIMIT; break; }
    } while (FindNextFileW(h, &f));
    if (!e && GetLastError() != ERROR_NO_MORE_FILES) e = NX_MOD_IO;
    FindClose(h); return e;
}
int nx_mod_directory(const char *base, const char *rel)
{
    wchar_t *w = wide(base), *p;
    size_t i, n = strlen(rel);
    char part[241];
    int ok = w && dir_ok(w) && n <= 240;
    for (i = 1; ok && i <= n; ++i) if (i == n || rel[i] == '/') {
        memcpy(part, rel, i); part[i] = 0;
        p = join(w, part); ok = p && dir_ok(p); free(p);
    }
    free(w); return ok;
}
nx_vfs_err nx_mod_small_read(const char *base, const nx_vfs_root *root,
    const char *rel, unsigned char **data, size_t *len)
{
    wchar_t *w = wide(base), *p;
    WIN32_FILE_ATTRIBUTE_DATA f;
    uint64_t size;
    DWORD err;
    *data = NULL; *len = 0;
    if (!w || !dir_ok(w)) { free(w); return NX_VFS_E_IO; }
    p = join(w, rel); free(w);
    if (!p) return NX_VFS_E_NOMEM;
    if (!GetFileAttributesExW(p, GetFileExInfoStandard, &f)) {
        err = GetLastError(); free(p);
        return err == ERROR_FILE_NOT_FOUND || err == ERROR_PATH_NOT_FOUND ? NX_VFS_E_NOTFOUND : NX_VFS_E_IO;
    }
    free(p);
    if (f.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) return NX_VFS_E_REPARSE;
    if (f.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) return NX_VFS_E_NOT_REGULAR;
    size = ((uint64_t)f.nFileSizeHigh << 32) | f.nFileSizeLow;
    if (size > NX_MODS_FILE_MAX) return NX_VFS_E_SIZE;
    return nx_vfs_read(root, rel, size, data, len);
}
nx_mod_output *nx_mod_output_open(const char *dir)
{
    nx_mod_output *o = calloc(1, sizeof *o);
    unsigned i;
    if (!o) return NULL;
    o->dir = wide(dir);
    if (o->dir && dir_ok(o->dir)) for (i = 0; i < 1024; ++i) {
        char name[64]; HANDLE h; int fd;
        snprintf(name, sizeof name, ".nx-write-%lu-%u.tmp", (unsigned long)GetCurrentProcessId(), i);
        o->tmp = join(o->dir, name);
        if (!o->tmp) break;
        h = CreateFileW(o->tmp, GENERIC_WRITE, 0, NULL, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, NULL);
        if (h == INVALID_HANDLE_VALUE) {
            DWORD err = GetLastError(); free(o->tmp); o->tmp = NULL;
            if (err == ERROR_FILE_EXISTS || err == ERROR_ALREADY_EXISTS) continue;
            break;
        }
        fd = _open_osfhandle((intptr_t)h, _O_BINARY | _O_WRONLY);
        if (fd >= 0) { o->file = _fdopen(fd, "wb"); if (!o->file) _close(fd); }
        else CloseHandle(h);
        if (o->file) return o;
        DeleteFileW(o->tmp); break;
    }
    free(o->tmp); free(o->dir); free(o); return NULL;
}
static int publish(const wchar_t *tmp, const wchar_t *dst)
{
    BY_HANDLE_FILE_INFORMATION info;
    HANDLE h = CreateFileW(dst, FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                           NULL, OPEN_EXISTING, FILE_FLAG_OPEN_REPARSE_POINT, NULL);
    if (h == INVALID_HANDLE_VALUE)
        return GetLastError() == ERROR_FILE_NOT_FOUND && MoveFileExW(tmp, dst, MOVEFILE_WRITE_THROUGH);
    int ok = GetFileType(h) == FILE_TYPE_DISK && GetFileInformationByHandle(h, &info) &&
             !(info.dwFileAttributes & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DIRECTORY)) &&
             info.nNumberOfLinks == 1;
    CloseHandle(h);
    return ok && MoveFileExW(tmp, dst, MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH);
}
nx_mod_error nx_mod_output_close(nx_mod_output *o, const char *name, int success)
{
    wchar_t *dst = join(o->dir, name);
    if (fclose(o->file)) success = 0;
    if (!dst || !success || !nx_vfs_unlinked(o->dir, dst) || !publish(o->tmp, dst)) {
        DeleteFileW(o->tmp); success = 0;
    }
    free(dst); free(o->tmp); free(o->dir); free(o);
    return success ? NX_MOD_OK : NX_MOD_IO;
}
#else
static int open_dir(const char *dir) { return open(dir, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC); }
nx_mod_error nx_mod_list_folders(const char *dir, nx_mod_folder_fn fn, void *ctx)
{
    int fd = open_dir(dir);
    DIR *d;
    struct dirent *de;
    nx_mod_error e = NX_MOD_OK;
    if (fd < 0) return NX_MOD_IO;
    d = fdopendir(fd); if (!d) { close(fd); return NX_MOD_IO; }
    for (;;) {
        struct stat st;
        errno = 0; de = readdir(d);
        if (!de) { if (errno) e = NX_MOD_IO; break; }
        if (!strcmp(de->d_name, ".") || !strcmp(de->d_name, "..")) continue;
        if (fstatat(fd, de->d_name, &st, AT_SYMLINK_NOFOLLOW)) continue;
        if (!fn(ctx, de->d_name, S_ISDIR(st.st_mode) ? 1 : S_ISLNK(st.st_mode) ? 0 : -1)) { e = NX_MOD_LIMIT; break; }
    }
    closedir(d); return e;
}
int nx_mod_directory(const char *base, const char *rel)
{
    int fd = open_dir(base);
    int ok;
    if (fd < 0) return 0;
    ok = !*rel || nx_vfs__directory(fd, rel);
    close(fd); return ok;
}
nx_vfs_err nx_mod_small_read(const char *base, const nx_vfs_root *root,
    const char *rel, unsigned char **data, size_t *len)
{
    struct stat st;
    int fd = open_dir(base), r, err;
    *data = NULL; *len = 0;
    if (fd < 0) return NX_VFS_E_IO;
    r = fstatat(fd, rel, &st, AT_SYMLINK_NOFOLLOW); err = errno; close(fd);
    if (r) return err == ENOENT ? NX_VFS_E_NOTFOUND : NX_VFS_E_IO;
    if (S_ISLNK(st.st_mode)) return NX_VFS_E_REPARSE;
    if (!S_ISREG(st.st_mode)) return NX_VFS_E_NOT_REGULAR;
    if (st.st_size < 0 || (uint64_t)st.st_size > NX_MODS_FILE_MAX) return NX_VFS_E_SIZE;
    return nx_vfs_read(root, rel, (uint64_t)st.st_size, data, len);
}
nx_mod_output *nx_mod_output_open(const char *dir)
{
    nx_mod_output *o = calloc(1, sizeof *o);
    unsigned i;
    if (!o) return NULL;
    o->dir = open_dir(dir);
    if (o->dir < 0) { free(o); return NULL; }
    for (i = 0; i < 1024; ++i) {
        int fd;
        snprintf(o->tmp, sizeof o->tmp, ".nx-write-%ld-%u.tmp", (long)getpid(), i);
        fd = openat(o->dir, o->tmp, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0600);
        if (fd < 0) { if (errno == EEXIST) continue; break; }
        o->file = fdopen(fd, "wb");
        if (o->file) return o;
        close(fd); unlinkat(o->dir, o->tmp, 0); break;
    }
    close(o->dir); free(o); return NULL;
}
nx_mod_error nx_mod_output_close(nx_mod_output *o, const char *name, int success)
{
    struct stat st;
    if (fclose(o->file)) success = 0;
    if (success) {
        if (fstatat(o->dir, name, &st, AT_SYMLINK_NOFOLLOW)) success = errno == ENOENT;
        else success = S_ISREG(st.st_mode) && st.st_nlink == 1;
    }
    if (!success || renameat(o->dir, o->tmp, o->dir, name)) {
        unlinkat(o->dir, o->tmp, 0); success = 0;
    }
    close(o->dir); free(o);
    return success ? NX_MOD_OK : NX_MOD_IO;
}
#endif
FILE *nx_mod_output_file(nx_mod_output *out) { return out->file; }

nx_mod_error nx_mod_write_bytes(const char *dir, const char *name, const unsigned char *data, size_t len)
{
    nx_mod_output *out = nx_mod_output_open(dir);
    if (!out) return NX_MOD_IO;
    return nx_mod_output_close(out, name, fwrite(data, 1, len, nx_mod_output_file(out)) == len);
}

typedef struct {
    nx_mod_error (*write_bytes)(const char *, const char *, const unsigned char *, size_t);
    nx_mod_error (*list_folders)(const char *, nx_mod_folder_fn, void *);
    int (*directory)(const char *, const char *);
    nx_vfs_err (*small_read)(const char *, const nx_vfs_root *, const char *, unsigned char **, size_t *);
    nx_vfs_err (*root_open)(const char *, nx_vfs_root **);
    void (*root_close)(nx_vfs_root *);
    nx_vfs_err (*read)(const nx_vfs_root *, const char *, uint64_t, unsigned char **, size_t *);
    nx_vfs_index *(*index_new)(void);
    void (*index_free)(nx_vfs_index *);
    nx_vfs_err (*index_add_mod)(nx_vfs_index *, const char *, const nx_vfs_mapdir *, size_t, int *);
    nx_vfs_err (*index_scan)(nx_vfs_index *, int, const nx_vfs_root *, nx_vfs_log_fn, void *);
    void (*index_finish)(nx_vfs_index *, nx_vfs_log_fn, void *);
    size_t (*index_count)(const nx_vfs_index *);
    const nx_vfs_entry *(*index_at)(const nx_vfs_index *, size_t);
} nx_mod_io;

extern void nx_mod_register_io(const nx_mod_io *io);

__attribute__((constructor)) static void register_mod_io(void)
{
    static const nx_mod_io io = {
        nx_mod_write_bytes, nx_mod_list_folders, nx_mod_directory, nx_mod_small_read,
        nx_vfs_root_open, nx_vfs_root_close, nx_vfs_read, nx_vfs_index_new,
        nx_vfs_index_free, nx_vfs_index_add_mod, nx_vfs_index_scan, nx_vfs_index_finish,
        nx_vfs_index_count, nx_vfs_index_at
    };
    nx_mod_register_io(&io);
}
