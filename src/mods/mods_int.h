#ifndef NX_MODS_INT_H
#define NX_MODS_INT_H
#include "nx_mods.h"

nx_mod_error nx_mod_issue_set(nx_mod_issue *issue, const char *file, unsigned line,
    nx_mod_error code, const char *reason, nx_mod_log_fn log, void *ctx);
void nx_mod_manifest_trim(nx_mod_manifest *manifest);
void *nx_mod_append(void *array_ptr, size_t *count, size_t item_size, size_t limit);
int nx_mod_version_cmp(nx_mod_version a, nx_mod_version b);
int nx_mod_last_valid(const char *s);
int nx_mod_id_valid(const char *s);
int nx_mod_local_valid(const char *s);

typedef int (*nx_mod_folder_fn)(void *ctx, const char *name, int kind);
nx_mod_error nx_mod_list_folders(const char *dir, nx_mod_folder_fn fn, void *ctx);
int nx_mod_directory(const char *base, const char *rel);
nx_vfs_err nx_mod_small_read(const char *base, const nx_vfs_root *root,
    const char *rel, unsigned char **data, size_t *len);
typedef struct nx_mod_output nx_mod_output;
nx_mod_output *nx_mod_output_open(const char *dir);
FILE *nx_mod_output_file(nx_mod_output *out);
nx_mod_error nx_mod_output_close(nx_mod_output *out, const char *name, int success);
nx_mod_error nx_mod_write_bytes(const char *dir, const char *name, const unsigned char *data, size_t len);
#endif
