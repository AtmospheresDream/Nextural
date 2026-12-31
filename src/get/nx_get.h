#ifndef NX_GET_H
#define NX_GET_H

#include <stddef.h>
#include <stdint.h>
#include "../mods/nx_mods.h"

#ifdef __cplusplus
extern "C" {
#endif

#define NX_GET_LIST_MAX 65536u
#define NX_GET_OPEN_LIST_MAX 524288u
#define NX_GET_MODS_MAX 320u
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
    NX_GET_STOPPED,
    NX_GET_INCOMPLETE,
    NX_GET_NO_MANIFEST,
    NX_GET_FORBIDDEN,
    NX_GET_MISSING,
    NX_GET_BAD_NAME,
    NX_GET_MANY_NEEDS,
    NX_GET_NEW_FORMAT,
    NX_GET_NOT_ZIP,
    NX_GET_LOCKED
} nx_get_error;

enum { NX_WINDOWS_7 = 0x601, NX_WINDOWS_8 = 0x602 };
unsigned nx_windows(void);

typedef nx_mod_version nx_get_version;

typedef struct nx_get_build {
    nx_get_version version;
    uint16_t beta;
} nx_get_build;

typedef struct nx_get_mod {
    char id[33], title[49], author[513], about[513];
    int fits, releases;
    nx_get_version version;
    nx_get_build nextural;
    uint32_t size, unpacked, files;
    uint8_t sha256[32], tree[32], manifest[32];
    uint8_t known[8][32];
    size_t saves_from_count;
    nx_get_version saves_from[16];
    int stale;
    size_t needs_count;
    nx_mod_dependency needs[16];
    int open;
    uint8_t key[32];
} nx_get_mod;

typedef struct nx_get_packed {
    uint32_t size;
    uint8_t sha256[32];
} nx_get_packed;

typedef struct nx_get_nextural {
    nx_get_build version;
    nx_get_packed loader, foehn;
    char news[91];
} nx_get_nextural;

typedef struct nx_get_list {
    uint32_t serial;
    int64_t made, until;
    int stale;
    size_t count, own;
    int sites;
    nx_get_mod mods[NX_GET_MODS_MAX];
    nx_get_nextural nextural, beta;
} nx_get_list;

typedef enum nx_get_state {
    NX_GET_ABSENT,
    NX_GET_SAME,
    NX_GET_UPDATE,
    NX_GET_NEWER,
    NX_GET_MINE,
    NX_GET_OTHER_MAKER,
    NX_GET_WAITING,
    NX_GET_UNREADABLE,
    NX_GET_IS_LINK,
    NX_GET_MODS_LINK,
    NX_GET_PENDING,
    NX_GET_BLOCKED,
    NX_GET_BACKUP,
    NX_GET_BLOCKED_READY
} nx_get_state;

typedef struct nx_get_local {
    nx_get_state state;
    nx_get_version version;
    int saves_lost, new_maker;
    uint8_t tree[32];
} nx_get_local;

enum { NX_GET_REPLACE = 1, NX_GET_LOADED = 2, NX_GET_TAKE_MAKER = 4, NX_GET_UNSIGNED = 8 };

typedef struct nx_get_source {
    const uint8_t (*keys)[32];
    size_t key_count;
    int64_t now;
    uint32_t serial_min;
    nx_get_build nextural;
} nx_get_source;

typedef struct nx_get_file {
    char name[260], detail[261];
    nx_get_error error;
    int duplicate, script, net, campaign, gameplay;
    uint8_t index[32], open[32];
} nx_get_file;

typedef int (*nx_get_step)(void *ctx, uint32_t done, uint32_t total);

void nx_get_begin(const char *game, int modded);
void nx_get_end(void);

nx_get_error nx_get_list_read(nx_get_list *out, const char *game, const void *data, size_t len,
                              const uint8_t (*keys)[32], size_t key_count,
                              nx_get_build nextural, int64_t now, uint32_t serial_min);
nx_get_error nx_get_open_read(nx_get_list *out, const char *game, const void *owner, size_t owner_len,
                              const void *data, size_t len, const uint8_t (*keys)[32], size_t key_count,
                              nx_get_build nextural, int64_t now);
int nx_get_open_used(const char *game);
nx_get_error nx_get_look(nx_get_local *out, const char *game, const nx_get_mod *mod);
nx_get_error nx_get_install(const char *game, const nx_get_mod *mod, const nx_get_local *seen,
                            const void *archive, size_t len, unsigned flags, nx_get_step step,
                            void *ctx, int *waiting);
nx_get_error nx_get_disk_read(nx_get_list *out, nx_get_file *files, const char *game,
                              const nx_get_source *source, nx_get_step step, void *ctx);
nx_get_error nx_get_disk_install(const char *game, const nx_get_source *source, const nx_get_file *file,
                                 const nx_get_mod *mod, const nx_get_local *seen, unsigned flags,
                                 nx_get_step step, void *ctx, int *waiting);

nx_get_error nx_visit_local(const char *game, nx_get_mod *out, uint32_t number);
nx_get_error nx_visit_exact(nx_get_mod *out, const uint8_t *owner, size_t len, const nx_get_source *source);
nx_get_error nx_visit_folder(const char *game, uint32_t number, const nx_get_mod *mods, size_t count, int create);
nx_get_error nx_visit_put(const char *game, uint32_t number, const nx_get_mod *mod, const uint8_t *archive,
                          size_t len, nx_get_step step);

#define NX_UPDATE_NAME_MAX 32

typedef enum nx_update_choice {
    NX_UPDATE_ASK,
    NX_UPDATE_ITSELF,
    NX_UPDATE_NO
} nx_update_choice;

typedef struct nx_update_notes {
    nx_update_choice choice;
    int no_betas;
    int64_t asked;
    nx_get_build passed;
    char ran[NX_UPDATE_NAME_MAX + 1], next[NX_UPDATE_NAME_MAX + 1], failed[NX_UPDATE_NAME_MAX + 1];
} nx_update_notes;

nx_get_error nx_update_read(nx_update_notes *out, const char *game);
nx_get_error nx_update_write(const char *game, const nx_update_notes *notes);
nx_get_error nx_update_works(const char *game, const char *running);
nx_get_error nx_update_put(const char *game, const char *running, const nx_get_nextural *own,
                           const void *archive, size_t len);
int nx_update_handed(const char *game, const nx_get_nextural *own, const void *list,
                     size_t list_len);
nx_get_error nx_update_hand(const char *game, const nx_get_nextural *own, const void *list,
                            size_t list_len, const void *archive, size_t len, nx_get_build from);
nx_get_error nx_update_keep(const char *game, const void *list, size_t len);
size_t nx_update_kept(const char *game, void *out, size_t cap);
nx_get_error nx_update_outside(char *out, size_t cap, const char *game, const char *versions,
                               const char *given, nx_get_build version,
                               const uint8_t (*keys)[32], size_t key_count, int64_t now,
                               uint32_t serial_min);
nx_get_error nx_update_ended(const char *versions, const char *program);

#ifdef __cplusplus
}
#endif

#endif
