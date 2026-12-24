#ifndef NX_VFS_H
#define NX_VFS_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define NX_VFS_PATH_MAX 240
#define NX_VFS_DEPTH_MAX 16
#define NX_VFS_FILES_MAX 10000
#define NX_VFS_FILE_SIZE_MAX (UINT64_C(128) << 20)
#define NX_VFS_MOD_SIZE_MAX (UINT64_C(1) << 30)
#define NX_VFS_MOD_ID_MAX 32
#define NX_VFS_LOCAL_NAME_MAX 24
#define NX_VFS_SIZE_ANY UINT64_MAX

#define NX_VFS_FILE 1u
#define NX_VFS_KEEP_CASE 2u

typedef enum nx_vfs_err {
    NX_VFS_OK = 0,
    NX_VFS_E_ARG,
    NX_VFS_E_EMPTY,
    NX_VFS_E_TOO_LONG,
    NX_VFS_E_DOT,
    NX_VFS_E_ABSOLUTE,
    NX_VFS_E_UNC,
    NX_VFS_E_DRIVE,
    NX_VFS_E_COLON,
    NX_VFS_E_BYTE,
    NX_VFS_E_CHAR,
    NX_VFS_E_TRAILING,
    NX_VFS_E_SHORTNAME,
    NX_VFS_E_DEVICE,
    NX_VFS_E_EXT,
    NX_VFS_E_DEPTH,
    NX_VFS_E_NAME,
    NX_VFS_E_FOLDER,
    NX_VFS_E_SIZE,
    NX_VFS_E_MOD_SIZE,
    NX_VFS_E_COUNT,
    NX_VFS_E_DUP,
    NX_VFS_E_NOMEM,
    NX_VFS_E_NOTFOUND,
    NX_VFS_E_IO,
    NX_VFS_E_NOT_REGULAR,
    NX_VFS_E_REPARSE,
    NX_VFS_E_LINKS,
    NX_VFS_E_ESCAPE,
    NX_VFS_E_CHANGED,
    NX_VFS_E_PLACE
} nx_vfs_err;

typedef struct nx_vfs_mapdir {
    const char *dir;
    const char *name;
} nx_vfs_mapdir;

typedef struct nx_vfs_entry {
    const char *vpath;
    const char *src;
    uint64_t size;
    int slot;
    int loader_only;
} nx_vfs_entry;

typedef struct nx_vfs_index nx_vfs_index;
typedef struct nx_vfs_root nx_vfs_root;

typedef void (*nx_vfs_log_fn)(void *ctx, int slot, const char *path, nx_vfs_err err);
typedef void (*nx_vfs_each_fn)(void *ctx, const char *vpath, const int *slots, size_t n);

const char *nx_vfs_strerror(nx_vfs_err err);

nx_vfs_err nx_vfs_path_normalize(const char *in, size_t len, unsigned flags,
                                 char out[NX_VFS_PATH_MAX + 1]);
int nx_vfs_ext_allowed(const char *ext, size_t len);
int nx_vfs_valid_mod_id(const char *s, size_t len);
int nx_vfs_valid_local_name(const char *s, size_t len);
nx_vfs_err nx_vfs_map_path(const char *mod_id, const nx_vfs_mapdir *dirs, size_t ndirs,
                           const char *mod_path, char vpath[NX_VFS_PATH_MAX + 1],
                           int *loader_only);

nx_vfs_index *nx_vfs_index_new(void);
void nx_vfs_index_free(nx_vfs_index *idx);
nx_vfs_err nx_vfs_index_add_mod(nx_vfs_index *idx, const char *mod_id,
                                const nx_vfs_mapdir *dirs, size_t ndirs, int *slot);
nx_vfs_err nx_vfs_index_add_file(nx_vfs_index *idx, int slot, const char *mod_path,
                                 size_t len, uint64_t size);
nx_vfs_err nx_vfs_index_scan(nx_vfs_index *idx, int slot, const nx_vfs_root *root,
                             nx_vfs_log_fn log, void *ctx);
void nx_vfs_index_finish(nx_vfs_index *idx, nx_vfs_log_fn log, void *ctx);
size_t nx_vfs_index_count(const nx_vfs_index *idx);
const nx_vfs_entry *nx_vfs_index_at(const nx_vfs_index *idx, size_t i);
const nx_vfs_entry *nx_vfs_resolve(const nx_vfs_index *idx, const char *game_path,
                                   size_t len, int active_slot);
nx_vfs_err nx_vfs_each_vpath(const nx_vfs_index *idx, int active_slot, nx_vfs_each_fn fn,
                             void *ctx);

nx_vfs_err nx_vfs_root_open(const char *path, nx_vfs_root **out);
void nx_vfs_root_close(nx_vfs_root *root);
nx_vfs_err nx_vfs_read(const nx_vfs_root *root, const char *mod_path, uint64_t expect_size,
                       unsigned char **buf, size_t *len);
#ifdef _WIN32
int nx_vfs_unlinked(const wchar_t *dir, const wchar_t *path);
#endif

#ifdef __cplusplus
}
#endif

#endif
