#ifndef NX_VFS_INT_H
#define NX_VFS_INT_H

#include "nx_vfs.h"

#define NX_VFS_REL_MAX 512

#ifndef _WIN32
int nx_vfs__directory(int rootfd, const char *rel);
#endif

const char *nx_vfs__scan_root(const nx_vfs_index *idx, int slot, size_t i, int *skip);
int nx_vfs__stray(const nx_vfs_index *idx, int slot, const char *rel, int folder);
void nx_vfs__report(nx_vfs_log_fn log, void *ctx, int slot, const char *path, size_t len,
                    nx_vfs_err err);
int nx_vfs__slot_ok(const nx_vfs_index *idx, int slot);

#endif
