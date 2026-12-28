#include "nx_vfs.h"
#include "vfs_int.h"

#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <unistd.h>

struct nx_vfs_root {
    int fd;
};

nx_vfs_err nx_vfs_root_open(const char *path, nx_vfs_root **out)
{
    nx_vfs_root *r;
    struct stat st;
    int fd;

    if (!out)
        return NX_VFS_E_ARG;
    *out = NULL;
    if (!path || !*path)
        return NX_VFS_E_ARG;
    fd = open(path, O_RDONLY | O_DIRECTORY | O_CLOEXEC);
    if (fd < 0)
        return (errno == ENOENT || errno == ENOTDIR) ? NX_VFS_E_NOTFOUND : NX_VFS_E_IO;
    if (fstat(fd, &st) != 0 || !S_ISDIR(st.st_mode)) {
        close(fd);
        return NX_VFS_E_NOT_REGULAR;
    }
    r = malloc(sizeof *r);
    if (!r) {
        close(fd);
        return NX_VFS_E_NOMEM;
    }
    r->fd = fd;
    *out = r;
    return NX_VFS_OK;
}

void nx_vfs_root_close(nx_vfs_root *root)
{
    if (!root)
        return;
    close(root->fd);
    free(root);
}

static nx_vfs_err open_failed(int dfd, const char *name, int err)
{
    struct stat st;

    if (err == ELOOP)
        return NX_VFS_E_REPARSE;
    if (fstatat(dfd, name, &st, AT_SYMLINK_NOFOLLOW) == 0 && S_ISLNK(st.st_mode))
        return NX_VFS_E_REPARSE;
    if (err == ENOENT || err == ENOTDIR)
        return NX_VFS_E_NOTFOUND;
    return NX_VFS_E_IO;
}

static int folder_spelling(int dfd, char *name)
{
    int fd = openat(dfd, ".", O_RDONLY | O_DIRECTORY | O_CLOEXEC);
    DIR *d;
    struct dirent *de;
    size_t count = 0, len = strlen(name);
    int found = 0;

    if (fd < 0)
        return 0;
    d = fdopendir(fd);
    if (!d) {
        close(fd);
        return 0;
    }
    while (count++ < 2 * NX_VFS_FILES_MAX + 2 && (de = readdir(d)) != NULL) {
        if (strlen(de->d_name) == len && !strcasecmp(name, de->d_name) &&
            (!found || strcmp(de->d_name, name) < 0)) {
            memcpy(name, de->d_name, len);
            found = 1;
        }
    }
    closedir(d);
    return found;
}

static nx_vfs_err open_rel(int rootfd, char *rel, int want_dir, int *out)
{
    char buf[NX_VFS_PATH_MAX + 1];
    char *p = buf;
    int dfd = rootfd;
    size_t n = strlen(rel);
    nx_vfs_err e;

    if (n == 0 || n > NX_VFS_PATH_MAX)
        return NX_VFS_E_ARG;
    memcpy(buf, rel, n + 1);
    for (;;) {
        char *slash = strchr(p, '/');
        int fd, last = slash == NULL;

        if (slash)
            *slash = '\0';
        if (last && !want_dir) {
            struct stat st;
            if (fstatat(dfd, p, &st, AT_SYMLINK_NOFOLLOW) != 0) {
                e = open_failed(dfd, p, errno);
                break;
            }
            if (S_ISLNK(st.st_mode)) {
                e = NX_VFS_E_REPARSE;
                break;
            }
            if (!S_ISREG(st.st_mode)) {
                e = NX_VFS_E_NOT_REGULAR;
                break;
            }
            fd = openat(dfd, p, O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_NOCTTY | O_CLOEXEC);
        } else {
            fd = openat(dfd, p, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
            if (fd < 0 && want_dir && errno == ENOENT) {
                if (!folder_spelling(dfd, p)) {
                    e = NX_VFS_E_NOTFOUND;
                    break;
                }
                memcpy(rel + (p - buf), p, strlen(p));
                fd = openat(dfd, p, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
            }
        }
        if (fd < 0) {
            e = open_failed(dfd, p, errno);
            break;
        }
        if (dfd != rootfd)
            close(dfd);
        dfd = fd;
        if (last) {
            *out = fd;
            return NX_VFS_OK;
        }
        p = slash + 1;
    }
    if (dfd != rootfd)
        close(dfd);
    return e;
}

int nx_vfs__directory(int rootfd, const char *rel)
{
    char path[NX_VFS_PATH_MAX + 1];
    int fd;

    if (strlen(rel) > NX_VFS_PATH_MAX)
        return 0;
    strcpy(path, rel);
    if (open_rel(rootfd, path, 1, &fd) != NX_VFS_OK)
        return 0;
    close(fd);
    return 1;
}

nx_vfs_err nx_vfs_read(const nx_vfs_root *root, const char *mod_path, uint64_t expect_size,
                       unsigned char **buf, size_t *len)
{
    char p[NX_VFS_PATH_MAX + 1];
    unsigned char *b = NULL, extra;
    struct stat st;
    size_t size, got = 0;
    ssize_t r;
    int fd;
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
    e = open_rel(root->fd, p, 0, &fd);
    if (e != NX_VFS_OK)
        return e;
    if (fstat(fd, &st) != 0) {
        e = NX_VFS_E_IO;
        goto done;
    }
    if (!S_ISREG(st.st_mode)) {
        e = NX_VFS_E_NOT_REGULAR;
        goto done;
    }
    if (st.st_nlink != 1) {
        e = NX_VFS_E_LINKS;
        goto done;
    }
    if (st.st_size < 0 || (uint64_t)st.st_size > NX_VFS_FILE_SIZE_MAX) {
        e = NX_VFS_E_SIZE;
        goto done;
    }
    if (expect_size != NX_VFS_SIZE_ANY && (uint64_t)st.st_size != expect_size) {
        e = NX_VFS_E_CHANGED;
        goto done;
    }
    size = (size_t)st.st_size;
    b = malloc(size ? size : 1);
    if (!b) {
        e = NX_VFS_E_NOMEM;
        goto done;
    }
    while (got < size) {
        r = read(fd, b + got, size - got);
        if (r < 0 && errno == EINTR)
            continue;
        if (r < 0) {
            e = NX_VFS_E_IO;
            goto done;
        }
        if (r == 0) {
            e = NX_VFS_E_CHANGED;
            goto done;
        }
        got += (size_t)r;
    }
    do
        r = read(fd, &extra, 1);
    while (r < 0 && errno == EINTR);
    if (r != 0) {
        e = r > 0 ? NX_VFS_E_CHANGED : NX_VFS_E_IO;
        goto done;
    }
    *buf = b;
    *len = size;
    b = NULL;
done:
    free(b);
    close(fd);
    return e;
}

typedef struct scanned_root {
    struct scanned_root *next;
    char path[];
} scanned_root;

typedef struct walk_ctx {
    nx_vfs_index *idx;
    int slot;
    size_t files, directories;
    int stray;
    scanned_root *scanned;
    nx_vfs_log_fn log;
    void *ctx;
    char rel[NX_VFS_REL_MAX];
} walk_ctx;

static int covered(const walk_ctx *w)
{
    const scanned_root *a;
    for (a = w->scanned; a; a = a->next) {
        size_t n = strlen(a->path);
        if (!strncmp(w->rel, a->path, n) && (!w->rel[n] || w->rel[n] == '/'))
            return 1;
    }
    return 0;
}

static nx_vfs_err walk(walk_ctx *w, int dfd, size_t rl, size_t depth)
{
    DIR *d = fdopendir(dfd);
    struct dirent *de;
    nx_vfs_err ret = NX_VFS_OK;
    int warned = 0;

    if (!d) {
        close(dfd);
        if (!w->stray)
            nx_vfs__report(w->log, w->ctx, w->slot, w->rel, rl, NX_VFS_E_IO);
        return NX_VFS_OK;
    }
    while ((de = readdir(d)) != NULL) {
        const char *nm = de->d_name;
        size_t nl = strlen(nm), at = rl ? rl + 1 : 0, cl = at + nl;
        struct stat st;
        int stat_ok;
        nx_vfs_err e;

        if (strcmp(nm, ".") == 0 || strcmp(nm, "..") == 0)
            continue;
        if (cl >= NX_VFS_REL_MAX) {
            if (!w->stray)
                nx_vfs__report(w->log, w->ctx, w->slot, w->rel, rl, NX_VFS_E_TOO_LONG);
            continue;
        }
        if (rl)
            w->rel[rl] = '/';
        memcpy(w->rel + at, nm, nl + 1);
        stat_ok = fstatat(dirfd(d), nm, &st, AT_SYMLINK_NOFOLLOW) == 0;
        if (((stat_ok && S_ISDIR(st.st_mode)) ? ++w->directories : ++w->files) > NX_VFS_FILES_MAX) {
            if (!w->stray)
                nx_vfs__report(w->log, w->ctx, w->slot, w->rel, cl, NX_VFS_E_COUNT);
            ret = NX_VFS_E_COUNT;
            break;
        }
        if (w->stray) {
            int folder = stat_ok && S_ISDIR(st.st_mode);
            if (!stat_ok || (!folder && !S_ISREG(st.st_mode)) || (folder && covered(w)) ||
                !nx_vfs__stray(w->idx, w->slot, w->rel, folder))
                continue;
            if (folder) {
                int cfd = depth < NX_VFS_DEPTH_MAX
                              ? openat(dirfd(d), nm, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC)
                              : -1;
                if (cfd >= 0)
                    walk(w, cfd, cl, depth + 1);
                continue;
            }
            e = NX_VFS_E_FOLDER;
        } else if (!stat_ok) {
            e = NX_VFS_E_IO;
        } else if (strchr(nm, '\\')) {
            e = NX_VFS_E_CHAR;
        } else if (S_ISLNK(st.st_mode)) {
            e = NX_VFS_E_REPARSE;
        } else if (S_ISDIR(st.st_mode)) {
            char tmp[NX_VFS_PATH_MAX + 1];
            int cfd;
            e = nx_vfs_path_normalize(w->rel, cl, 0, tmp);
            if (e == NX_VFS_OK && depth + 1 > NX_VFS_DEPTH_MAX)
                e = NX_VFS_E_DEPTH;
            if (e == NX_VFS_OK) {
                cfd = openat(dirfd(d), nm, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
                if (cfd < 0) {
                    e = open_failed(dirfd(d), nm, errno);
                } else {
                    e = walk(w, cfd, cl, depth + 1);
                    if (e != NX_VFS_OK) {
                        ret = e;
                        break;
                    }
                    continue;
                }
            }
        } else if (!S_ISREG(st.st_mode)) {
            e = NX_VFS_E_NOT_REGULAR;
        } else if (st.st_nlink != 1) {
            e = NX_VFS_E_LINKS;
        } else {
            e = nx_vfs_index_add_file(w->idx, w->slot, w->rel, cl, (uint64_t)st.st_size);
            if (e == NX_VFS_E_COUNT || e == NX_VFS_E_MOD_SIZE || e == NX_VFS_E_NOMEM) {
                nx_vfs__report(w->log, w->ctx, w->slot, w->rel, cl, e);
                ret = e;
                break;
            }
        }
        if (e == NX_VFS_E_FOLDER) {
            if (warned)
                continue;
            warned = 1;
        }
        if (e != NX_VFS_OK)
            nx_vfs__report(w->log, w->ctx, w->slot, w->rel, cl, e);
    }
    closedir(d);
    w->rel[rl] = '\0';
    return ret;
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
    w->slot = slot;
    w->log = log;
    w->ctx = ctx;
    for (i = 0; ret == NX_VFS_OK; i++) {
        int skip, fd;
        scanned_root *seen;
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
        memcpy(w->rel, r, rl + 1);
        e = open_rel(root->fd, w->rel, 1, &fd);
        if (e == NX_VFS_E_NOTFOUND)
            continue;
        if (e != NX_VFS_OK) {
            nx_vfs__report(log, ctx, slot, w->rel, rl, e);
            continue;
        }
        if (covered(w)) {
            close(fd);
            continue;
        }
        seen = malloc(sizeof *seen + rl + 1);
        if (!seen) {
            close(fd);
            ret = NX_VFS_E_NOMEM;
            break;
        }
        memcpy(seen->path, w->rel, rl + 1);
        seen->next = w->scanned;
        w->scanned = seen;
        ret = walk(w, fd, rl, depth);
    }
    if (ret == NX_VFS_OK) {
        int fd = openat(root->fd, ".", O_RDONLY | O_DIRECTORY | O_CLOEXEC);
        w->stray = 1;
        w->files = w->directories = 0;
        w->rel[0] = '\0';
        if (fd >= 0)
            walk(w, fd, 0, 0);
    }
    while (w->scanned) {
        scanned_root *seen = w->scanned;
        w->scanned = seen->next;
        free(seen);
    }
    free(w);
    return ret;
}
