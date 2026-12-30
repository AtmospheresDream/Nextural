#ifndef _WIN32
#define _GNU_SOURCE
#endif
#include "nx_get.h"
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include "../vfs/nx_vfs.h"
#include <windows.h>
#include <wchar.h>
#else
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stdio.h>
#include <sys/stat.h>
#include <sys/statvfs.h>
#include <time.h>
#include <unistd.h>
#endif

enum { ABSENT, PLAIN_FILE, FOLDER, ODD };
enum { UNLOCKED, SHARED, ALONE, WRITER };
enum { USED, MOVER };
#define LOCK_NAME "mods/use.lock"

typedef void (*each_fn)(void *ctx, const char *name, int kind, uint64_t size);

typedef struct get_io {
    void *(*open)(const char *game);
    void (*close)(void *root);
    int (*kind)(void *root, const char *path, int *kind);
    int (*list)(void *root, const char *path, each_fn each, void *ctx);
    int (*read)(void *root, const char *path, uint8_t *out, size_t cap, size_t *len);
    int (*create)(void *root, const char *path, const uint8_t *data, size_t len);
    int (*folder)(void *root, const char *path);
    int (*rename)(void *root, const char *from, const char *to, int replace);
    int (*remove)(void *root, const char *path, int folder);
    int (*room)(void *root, uint64_t *bytes);
    int (*lock)(void *root, int how);
} get_io;

typedef char mod_has_the_size_of_rust[sizeof(nx_get_mod) == (sizeof(size_t) == 8 ? 2424 : 2408) ? 1 : -1];
typedef char local_has_the_size_of_rust[sizeof(nx_get_local) == 52 ? 1 : -1];
typedef char nextural_has_the_size_of_rust[sizeof(nx_get_nextural) == 172 ? 1 : -1];
typedef char notes_have_the_size_of_rust[sizeof(nx_update_notes) == 128 ? 1 : -1];

extern void nx_get_register_io(const get_io *io);

#ifdef _WIN32
typedef HANDLE lock_file;
#define NO_FILE INVALID_HANDLE_VALUE

static int why(DWORD error)
{
    switch (error) {
    case ERROR_DISK_FULL:
    case ERROR_HANDLE_DISK_FULL:
    case ERROR_DISK_QUOTA_EXCEEDED:
        return NX_GET_DISK_FULL;
    case ERROR_FILE_EXISTS:
    case ERROR_ALREADY_EXISTS:
        return NX_GET_CHANGED;
    case ERROR_NOT_ENOUGH_MEMORY:
    case ERROR_OUTOFMEMORY:
        return NX_GET_MEMORY;
    default:
        return NX_GET_DISK;
    }
}

static wchar_t *join(const void *root, const char *path, const char *more)
{
    size_t n = wcslen(root), a = strlen(path), b = strlen(more), i;
    wchar_t *w = n > 0 && n + a + b < 32000 ? malloc((n + a + b + 2) * sizeof *w) : NULL;

    if (!w)
        return NULL;
    memcpy(w, root, n * sizeof *w);
    if (w[n - 1] != L'\\')
        w[n++] = L'\\';
    for (i = 0; i < a + b; i++) {
        char c = i < a ? path[i] : more[i - a];
        w[n + i] = c == '/' ? L'\\' : (wchar_t)(unsigned char)c;
    }
    w[n + i] = L'\0';
    return w;
}

static void *open_root(const char *game)
{
    int n = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, game, -1, NULL, 0);
    wchar_t *w = n > 0 && n < 32000 ? malloc((size_t)n * sizeof *w) : NULL, *root = NULL;
    DWORD need, got;
    HANDLE h;

    if (!w)
        return NULL;
    MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, game, -1, w, n);
    h = CreateFileW(w, FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                    NULL, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, NULL);
    free(w);
    if (h == INVALID_HANDLE_VALUE)
        return NULL;
    need = GetFinalPathNameByHandleW(h, NULL, 0, FILE_NAME_NORMALIZED | VOLUME_NAME_DOS);
    if (need > 0 && need < 32000)
        root = malloc(((size_t)need + 1) * sizeof *root);
    if (root) {
        got = GetFinalPathNameByHandleW(h, root, need + 1, FILE_NAME_NORMALIZED | VOLUME_NAME_DOS);
        if (got == 0 || got > need) {
            free(root);
            root = NULL;
        } else {
            while (got > 1 && root[got - 1] == L'\\' && root[got - 2] != L':')
                got--;
            root[got] = L'\0';
        }
    }
    CloseHandle(h);
    return root;
}

static int kind_of(const void *root, const wchar_t *path, DWORD attributes)
{
    if ((attributes & FILE_ATTRIBUTE_REPARSE_POINT) || !nx_vfs_unlinked(root, path))
        return ODD;
    return attributes & FILE_ATTRIBUTE_DIRECTORY ? FOLDER : PLAIN_FILE;
}

static int look(void *root, const char *path, int *kind)
{
    wchar_t *w = join(root, path, "");
    DWORD attributes, error = 0;

    if (!w)
        return NX_GET_MEMORY;
    attributes = GetFileAttributesW(w);
    if (attributes == INVALID_FILE_ATTRIBUTES)
        error = GetLastError();
    else
        *kind = kind_of(root, w, attributes);
    free(w);
    if (error == ERROR_FILE_NOT_FOUND || error == ERROR_PATH_NOT_FOUND) {
        *kind = ABSENT;
        return NX_GET_OK;
    }
    return error ? why(error) : NX_GET_OK;
}

static int list(void *root, const char *path, each_fn each, void *ctx)
{
    wchar_t *w = join(root, path, "/*");
    WIN32_FIND_DATAW f;
    DWORD error;
    HANDLE h;

    if (!w)
        return NX_GET_MEMORY;
    h = FindFirstFileW(w, &f);
    free(w);
    if (h == INVALID_HANDLE_VALUE) {
        error = GetLastError();
        return error == ERROR_FILE_NOT_FOUND ? NX_GET_OK : why(error);
    }
    do {
        char name[MAX_PATH + 1], *full;
        int kind = ODD;
        size_t i, n = strlen(path);

        if (!wcscmp(f.cFileName, L".") || !wcscmp(f.cFileName, L".."))
            continue;
        for (i = 0; i < MAX_PATH && f.cFileName[i]; i++)
            name[i] = f.cFileName[i] > 31 && f.cFileName[i] < 127 ? (char)f.cFileName[i] : 1;
        name[i] = '\0';
        full = malloc(n + i + 2);
        if (!full) {
            FindClose(h);
            return NX_GET_MEMORY;
        }
        memcpy(full, path, n);
        full[n] = '/';
        memcpy(full + n + 1, name, i + 1);
        w = join(root, full, "");
        free(full);
        if (!w) {
            FindClose(h);
            return NX_GET_MEMORY;
        }
        if (!strchr(name, 1))
            kind = kind_of(root, w, f.dwFileAttributes);
        free(w);
        each(ctx, name, kind, ((uint64_t)f.nFileSizeHigh << 32) | f.nFileSizeLow);
    } while (FindNextFileW(h, &f));
    error = GetLastError();
    FindClose(h);
    return error == ERROR_NO_MORE_FILES ? NX_GET_OK : why(error);
}

static int read_file(void *root, const char *path, uint8_t *out, size_t cap, size_t *len)
{
    wchar_t *w = join(root, path, "");
    LARGE_INTEGER size;
    size_t done = 0;
    DWORD got = 1;
    HANDLE h;
    int error;

    if (!w)
        return NX_GET_MEMORY;
    h = CreateFileW(w, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL,
                    OPEN_EXISTING, FILE_FLAG_OPEN_REPARSE_POINT, NULL);
    free(w);
    if (h == INVALID_HANDLE_VALUE)
        return why(GetLastError());
    error = GetFileType(h) == FILE_TYPE_DISK && GetFileSizeEx(h, &size) ? NX_GET_OK : NX_GET_DISK;
    if (!error) {
        *len = (uint64_t)size.QuadPart > SIZE_MAX ? SIZE_MAX : (size_t)size.QuadPart;
        if (*len > cap)
            error = NX_GET_SIZE;
    }
    while (!error && done < *len && got > 0) {
        size_t part = *len - done;
        if (!ReadFile(h, out + done, part > 1048576 ? 1048576 : (DWORD)part, &got, NULL))
            error = why(GetLastError());
        done += got;
    }
    CloseHandle(h);
    return error ? error : done == *len ? NX_GET_OK : NX_GET_DISK;
}

static int create(void *root, const char *path, const uint8_t *data, size_t len)
{
    wchar_t *w = join(root, path, "");
    size_t done = 0;
    HANDLE h;
    int error = NX_GET_OK;

    if (!w)
        return NX_GET_MEMORY;
    h = CreateFileW(w, GENERIC_WRITE, 0, NULL, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, NULL);
    if (h == INVALID_HANDLE_VALUE) {
        error = why(GetLastError());
        free(w);
        return error;
    }
    while (!error && done < len) {
        size_t part = len - done;
        DWORD put = 0;
        if (!WriteFile(h, data + done, part > 1048576 ? 1048576 : (DWORD)part, &put, NULL))
            error = why(GetLastError());
        else if (put == 0)
            error = NX_GET_DISK_FULL;
        done += put;
    }
    if (!error && !FlushFileBuffers(h))
        error = why(GetLastError());
    if (!CloseHandle(h) && !error)
        error = NX_GET_DISK;
    if (error)
        DeleteFileW(w);
    free(w);
    return error;
}

static int folder(void *root, const char *path)
{
    wchar_t *w = join(root, path, "");
    int error;

    if (!w)
        return NX_GET_MEMORY;
    error = CreateDirectoryW(w, NULL) ? NX_GET_OK : why(GetLastError());
    free(w);
    return error;
}

static int move(void *root, const char *from, const char *to, int replace)
{
    wchar_t *a = join(root, from, ""), *b = join(root, to, "");
    DWORD flags = MOVEFILE_WRITE_THROUGH | (replace ? MOVEFILE_REPLACE_EXISTING : 0);
    DWORD error = ERROR_NOT_ENOUGH_MEMORY;
    int again;

    for (again = 0; a && b && again < 10; again++) {
        if (again)
            Sleep(100);
        error = MoveFileExW(a, b, flags) ? 0 : GetLastError();
        if (error != ERROR_ACCESS_DENIED && error != ERROR_SHARING_VIOLATION)
            break;
    }
    free(a);
    free(b);
    return error ? why(error) : NX_GET_OK;
}

static int drop(void *root, const char *path, int is_folder)
{
    wchar_t *w = join(root, path, "");
    int error;

    if (!w)
        return NX_GET_MEMORY;
    error = (is_folder ? RemoveDirectoryW(w) : DeleteFileW(w)) ? NX_GET_OK : why(GetLastError());
    free(w);
    return error;
}

static int space(void *root, uint64_t *bytes)
{
    wchar_t *w = join(root, "", "");
    ULARGE_INTEGER left;
    int error;

    if (!w)
        return NX_GET_MEMORY;
    error = GetDiskFreeSpaceExW(w, &left, NULL, NULL) ? NX_GET_OK : why(GetLastError());
    free(w);
    if (!error)
        *bytes = left.QuadPart;
    return error;
}

static lock_file lock_open(void *root)
{
    wchar_t *w = root ? join(root, LOCK_NAME, "") : NULL;
    HANDLE h = NO_FILE;

    if (w)
        h = CreateFileW(w, GENERIC_READ | GENERIC_WRITE,
                        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL, OPEN_ALWAYS,
                        FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OPEN_REPARSE_POINT, NULL);
    free(w);
    return h;
}

static int take(lock_file file, int byte, int alone)
{
    OVERLAPPED at;

    memset(&at, 0, sizeof at);
    at.Offset = (DWORD)byte;
    return LockFileEx(file, LOCKFILE_FAIL_IMMEDIATELY | (alone ? LOCKFILE_EXCLUSIVE_LOCK : 0), 0, 1,
                      0, &at) != 0;
}

static void give(lock_file file, int byte)
{
    OVERLAPPED at;

    memset(&at, 0, sizeof at);
    at.Offset = (DWORD)byte;
    UnlockFileEx(file, 0, 1, 0, &at);
}

static void lock_close(lock_file file)
{
    CloseHandle(file);
}

static void rest(void)
{
    Sleep(50);
}
#else
typedef int lock_file;
#define NO_FILE (-1)

static int why(int error)
{
    return error == ENOSPC || error == EDQUOT ? NX_GET_DISK_FULL :
           error == EEXIST || error == ENOTEMPTY ? NX_GET_CHANGED :
           error == ENOMEM ? NX_GET_MEMORY : NX_GET_DISK;
}

static int join(char out[PATH_MAX], const void *root, const char *path)
{
    int n = snprintf(out, PATH_MAX, "%s/%s", (const char *)root, path);
    return n > 0 && n < PATH_MAX;
}

static void *open_root(const char *game)
{
    return realpath(game, NULL);
}

static int kind_of(mode_t mode)
{
    return S_ISDIR(mode) ? FOLDER : S_ISREG(mode) ? PLAIN_FILE : ODD;
}

static int look(void *root, const char *path, int *kind)
{
    char full[PATH_MAX];
    struct stat st;

    if (!join(full, root, path))
        return NX_GET_DISK;
    if (lstat(full, &st) == 0)
        *kind = kind_of(st.st_mode);
    else if (errno == ENOENT || errno == ENOTDIR)
        *kind = ABSENT;
    else
        return why(errno);
    return NX_GET_OK;
}

static int list(void *root, const char *path, each_fn each, void *ctx)
{
    char full[PATH_MAX];
    struct dirent *e;
    struct stat st;
    DIR *d;
    int error;

    if (!join(full, root, path))
        return NX_GET_DISK;
    d = opendir(full);
    if (!d)
        return why(errno);
    while (errno = 0, (e = readdir(d)) != NULL) {
        if (!strcmp(e->d_name, ".") || !strcmp(e->d_name, ".."))
            continue;
        if (fstatat(dirfd(d), e->d_name, &st, AT_SYMLINK_NOFOLLOW) != 0)
            break;
        each(ctx, e->d_name, kind_of(st.st_mode), (uint64_t)st.st_size);
    }
    error = errno;
    closedir(d);
    return error ? why(error) : NX_GET_OK;
}

static int read_file(void *root, const char *path, uint8_t *out, size_t cap, size_t *len)
{
    char full[PATH_MAX];
    struct stat st;
    size_t done = 0;
    ssize_t got = 1;
    int fd, error = NX_GET_OK;

    if (!join(full, root, path))
        return NX_GET_DISK;
    fd = open(full, O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC);
    if (fd < 0)
        return why(errno);
    if (fstat(fd, &st) != 0 || !S_ISREG(st.st_mode)) {
        close(fd);
        return NX_GET_DISK;
    }
    *len = (size_t)st.st_size;
    if (*len > cap)
        error = NX_GET_SIZE;
    while (!error && done < *len && got > 0) {
        got = read(fd, out + done, *len - done);
        if (got < 0)
            error = why(errno);
        else
            done += (size_t)got;
    }
    close(fd);
    return error ? error : done == *len ? NX_GET_OK : NX_GET_DISK;
}

static int create(void *root, const char *path, const uint8_t *data, size_t len)
{
    char full[PATH_MAX];
    size_t done = 0;
    int fd, error = NX_GET_OK;

    if (!join(full, root, path))
        return NX_GET_DISK;
    fd = open(full, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0644);
    if (fd < 0)
        return why(errno);
    while (!error && done < len) {
        ssize_t put = write(fd, data + done, len - done);
        if (put < 0)
            error = why(errno);
        else
            done += (size_t)put;
    }
    if (!error && fsync(fd) != 0)
        error = why(errno);
    if (close(fd) != 0 && !error)
        error = why(errno);
    if (error)
        unlink(full);
    return error;
}

static int folder(void *root, const char *path)
{
    char full[PATH_MAX];

    if (!join(full, root, path))
        return NX_GET_DISK;
    return mkdir(full, 0755) == 0 ? NX_GET_OK : why(errno);
}

static int move(void *root, const char *from, const char *to, int replace)
{
    char a[PATH_MAX], b[PATH_MAX];

    if (!join(a, root, from) || !join(b, root, to))
        return NX_GET_DISK;
    return renameat2(AT_FDCWD, a, AT_FDCWD, b, replace ? 0 : RENAME_NOREPLACE) == 0 ? NX_GET_OK
                                                                                   : why(errno);
}

static int drop(void *root, const char *path, int is_folder)
{
    char full[PATH_MAX];

    if (!join(full, root, path))
        return NX_GET_DISK;
    return (is_folder ? rmdir(full) : unlink(full)) == 0 ? NX_GET_OK : why(errno);
}

static int space(void *root, uint64_t *bytes)
{
    struct statvfs fs;

    if (statvfs(root, &fs) != 0)
        return why(errno);
    *bytes = (uint64_t)fs.f_bavail * fs.f_frsize;
    return NX_GET_OK;
}

static lock_file lock_open(void *root)
{
    char full[PATH_MAX];

    if (!root || !join(full, root, LOCK_NAME))
        return NO_FILE;
    return open(full, O_RDWR | O_CREAT | O_NOFOLLOW | O_CLOEXEC, 0644);
}

static int set_lock(lock_file file, int byte, short type)
{
    struct flock lock;

    memset(&lock, 0, sizeof lock);
    lock.l_type = type;
    lock.l_whence = SEEK_SET;
    lock.l_start = byte;
    lock.l_len = 1;
    return fcntl(file, F_OFD_SETLK, &lock) == 0;
}

static int take(lock_file file, int byte, int alone)
{
    return set_lock(file, byte, alone ? F_WRLCK : F_RDLCK);
}

static void give(lock_file file, int byte)
{
    set_lock(file, byte, F_UNLCK);
}

static void lock_close(lock_file file)
{
    close(file);
}

static void rest(void)
{
    struct timespec t = {0, 50000000};
    nanosleep(&t, NULL);
}
#endif

static int lock(void *root, int how)
{
    static lock_file file = NO_FILE;
    static int held;
    int tries, before = held;

    if (how == held)
        return 1;
    if (file == NO_FILE)
        file = lock_open(root);
    if (file == NO_FILE)
        return 0;
    if (how == WRITER) {
        if (before != SHARED)
            return 0;
        for (tries = 40; tries > 0; --tries) {
            if (take(file, MOVER, 1)) {
                held = WRITER;
                return 1;
            }
            rest();
        }
        return 0;
    }
    if (before == WRITER && how != ALONE) {
        give(file, MOVER);
        held = before = SHARED;
        if (how == SHARED)
            return 1;
    }
    held = UNLOCKED;
    if (how == ALONE && before != WRITER && !take(file, MOVER, 1)) {
        held = before;
    } else if (how == ALONE) {
        if (before == SHARED || before == WRITER)
            give(file, USED);
        if (take(file, USED, 1))
            held = ALONE;
        else if ((before == SHARED || before == WRITER) && take(file, USED, 0))
            held = SHARED;
        if (held != ALONE)
            give(file, MOVER);
    } else {
        if (before != UNLOCKED)
            give(file, USED);
        for (tries = 40; how == SHARED && held != SHARED && tries > 0; tries--) {
            if (take(file, USED, 0))
                held = SHARED;
            else
                rest();
        }
        if (before == ALONE)
            give(file, MOVER);
    }
    if (held == UNLOCKED) {
        lock_close(file);
        file = NO_FILE;
    }
    return held == how;
}

static int erase(void *root, const char *path, int is_folder)
{
    int kind = ABSENT, error = look(root, path, &kind);

    if (error)
        return error;
    return kind == (is_folder ? FOLDER : PLAIN_FILE) ? drop(root, path, is_folder) : NX_GET_DISK;
}

__attribute__((constructor)) static void register_get_io(void)
{
    static const get_io io = {open_root, free, look, list, read_file, create,
                              folder,    move, erase, space, lock};
    nx_get_register_io(&io);
}
