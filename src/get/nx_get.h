#ifndef NX_GET_H
#define NX_GET_H

#include <stddef.h>
#include <stdint.h>
#include "../mods/nx_mods.h"

#ifdef __cplusplus
extern "C" {
#endif

#define NX_GET_LIST_MAX 65536u
#define NX_GET_MODS_MAX 64u
#define NX_GET_ARCHIVE_MAX 67108864u

typedef enum nx_get_error {
    NX_GET_OK,
    NX_GET_DAMAGED,
    NX_GET_NOT_SIGNED,
    NX_GET_OLD_LIST,
    NX_GET_EARLY,
    NX_GET_STALE,
    NX_GET_SIZE,
    NX_GET_HASH,
    NX_GET_ARCHIVE,
    NX_GET_MANIFEST,
    NX_GET_CHANGED,
    NX_GET_LINKED,
    NX_GET_DISK_FULL,
    NX_GET_DISK,
    NX_GET_MEMORY,
    NX_GET_STOPPED
} nx_get_error;

typedef nx_mod_version nx_get_version;

typedef struct nx_get_mod {
    char id[33], title[49], author[513], about[513];
    int fits, releases;
    nx_get_version version, nextural;
    uint32_t size, unpacked, files;
    uint8_t sha256[32], tree[32], manifest[32];
    uint8_t known[8][32];
    size_t saves_from_count;
    nx_get_version saves_from[16];
    int stale;
    size_t needs_count;
    nx_mod_dependency needs[16];
} nx_get_mod;

typedef struct nx_get_list {
    uint32_t serial;
    int64_t made, until;
    int stale;
    size_t count;
    nx_get_mod mods[NX_GET_MODS_MAX];
} nx_get_list;

typedef enum nx_get_state {
    NX_GET_ABSENT,
    NX_GET_SAME,
    NX_GET_UPDATE,
    NX_GET_NEWER,
    NX_GET_MINE,
    NX_GET_WAITING,
    NX_GET_UNREADABLE,
    NX_GET_IS_LINK,
    NX_GET_MODS_LINK
} nx_get_state;

typedef struct nx_get_local {
    nx_get_state state;
    nx_get_version version;
    int saves_lost;
    uint8_t tree[32];
} nx_get_local;

enum { NX_GET_REPLACE = 1, NX_GET_LOADED = 2 };

typedef int (*nx_get_step)(void *ctx, uint32_t done, uint32_t total);

void nx_get_begin(const char *game, int modded);
void nx_get_end(void);

nx_get_error nx_get_list_read(nx_get_list *out, const char *game, const void *data, size_t len,
                              const uint8_t (*keys)[32], size_t key_count,
                              nx_get_version nextural, int64_t now, uint32_t serial_min);
nx_get_error nx_get_look(nx_get_local *out, const char *game, const nx_get_mod *mod);
nx_get_error nx_get_install(const char *game, const nx_get_mod *mod, const nx_get_local *seen,
                            const void *archive, size_t len, unsigned flags, nx_get_step step,
                            void *ctx, int *waiting);

#ifdef __cplusplus
}
#endif

#endif
