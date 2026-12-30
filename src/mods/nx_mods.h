#ifndef NX_MODS_H
#define NX_MODS_H

#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include "../vfs/nx_vfs.h"

#ifdef __cplusplus
extern "C" {
#endif

#define NX_MODS_TEXT_MAX 512
#define NX_MODS_FILE_MAX 65536
#define NX_MODS_LINES_MAX 2000
#define NX_MODS_LINE_MAX 1024
#define NX_MODS_MAPS_PER_EPISODE 64
#define NX_MODS_DISCOVERY_MAX 256
#define NX_MODS_GAMEDATA_MAX 16
#define NX_MODS_SAVES_FROM_MAX 16
#define NX_MOD_BASE_FILE 1u
#define NX_MOD_BASE_MAP 2u
#define NX_MOD_BASE_KEPT 4u

typedef char nx_mod_id[33];
typedef char nx_mod_name[25];
typedef char nx_mod_path[241];
typedef struct { uint16_t major, minor, patch; } nx_mod_version;
typedef enum { NX_MOD_ANY, NX_MOD_EQUAL, NX_MOD_AT_LEAST } nx_mod_compare;
typedef enum { NX_MOD_GLOBAL, NX_MOD_CAMPAIGN } nx_mod_scope;
typedef enum { NX_MOD_NET_NONE, NX_MOD_NET_HOST_AUTHORITY } nx_mod_net;
typedef enum {
    NX_MOD_OK, NX_MOD_SYNTAX, NX_MOD_LIMIT, NX_MOD_REQUIRED, NX_MOD_VALUE,
    NX_MOD_DUP_KEY, NX_MOD_DUP_SECTION, NX_MOD_REFERENCE, NX_MOD_ID_MISMATCH,
    NX_MOD_IO, NX_MOD_MEMORY, NX_MOD_DEPENDENCY, NX_MOD_VERSION, NX_MOD_CYCLE,
    NX_MOD_CONFLICT, NX_MOD_RUNTIME
} nx_mod_error;
typedef struct { nx_mod_error code; unsigned line; char text[256]; } nx_mod_issue;
typedef void (*nx_mod_log_fn)(void *ctx, const char *line);
typedef struct { nx_mod_id id; nx_mod_compare compare; nx_mod_version version; } nx_mod_dependency;
typedef struct {
    nx_mod_name id;
    char title[49], description[513];
    nx_mod_name *episodes;
    size_t episode_count;
    unsigned line;
    int endless;
} nx_mod_campaign;
typedef struct {
    nx_mod_name id;
    char title[49];
    nx_mod_name *maps;
    size_t map_count;
    unsigned line;
} nx_mod_episode;
typedef struct {
    nx_mod_name id;
    nx_mod_path dir;
    char title[49], bgm[33], sky[33];
    int custom_bgm, custom_sky, plane, has_sun, explicit_dir;
    double sun[4];
    unsigned line;
} nx_mod_map;
typedef struct {
    nx_mod_id id;
    char title[49], author[513], description[513];
    nx_mod_version version;
    int has_game_build;
    int32_t game_build;
    nx_mod_scope scope;
    nx_mod_net net;
    unsigned players, memory_mb;
    int script_required;
    nx_mod_path script, gamedata[NX_MODS_GAMEDATA_MAX];
    uint8_t format;
    size_t gamedata_count;
    nx_mod_version saves_from[NX_MODS_SAVES_FROM_MAX];
    size_t saves_from_count;
    nx_mod_dependency *requires;
    size_t requires_count;
    nx_mod_id *load_after, *conflicts;
    size_t load_after_count, conflict_count;
    nx_mod_campaign *campaigns;
    size_t campaign_count;
    nx_mod_episode *episodes;
    size_t episode_count;
    nx_mod_map *maps;
    size_t map_count;
} nx_mod_manifest;
typedef struct {
    nx_mod_id *enabled;
    size_t enabled_count;
    char last_campaign[58];
    unsigned char lighting;
    int allow_hash_mismatch;
} nx_mod_active;
typedef struct { nx_mod_id *ids; size_t count; } nx_mod_order;
enum { NX_MOD_TRIMMED_CAMPAIGN = 2 };
typedef struct {
    nx_mod_id folder;
    nx_mod_manifest manifest;
    nx_mod_issue issue;
    int requested, enabled, build_warning, slot, replaces_base_map, trimmed;
    size_t asset_conflicts;
    nx_vfs_root *root;
    uint8_t manifest_hash[32];
    size_t manifest_size;
    uint8_t mark[4];
} nx_mod_record;
typedef struct {
    nx_mod_record *mods;
    size_t count, enabled_count, over_limit;
    size_t *order;
    nx_mod_active active;
    nx_mod_order priority;
} nx_mod_set;
typedef struct { const char *key; const int *slots; size_t count; } nx_mod_game_conflict;
typedef unsigned (*nx_mod_base_fn)(void *ctx, const char *vpath);

nx_mod_error nx_mod_manifest_parse(nx_mod_manifest *out, const char *folder,
    const void *data, size_t len, nx_mod_issue *issue, nx_mod_log_fn log, void *ctx);
void nx_mod_manifest_free(nx_mod_manifest *manifest);
nx_mod_error nx_mod_active_parse(nx_mod_active *out, const void *data, size_t len,
    nx_mod_issue *issue, nx_mod_log_fn log, void *ctx);
nx_mod_error nx_mod_order_parse(nx_mod_order *out, const void *data, size_t len,
    nx_mod_issue *issue, nx_mod_log_fn log, void *ctx);
void nx_mod_active_free(nx_mod_active *active);
void nx_mod_order_free(nx_mod_order *order);
nx_mod_error nx_mod_active_write(const char *mods_dir, const nx_mod_active *active);
nx_mod_error nx_mod_order_write(const char *mods_dir, const nx_mod_order *order);
nx_mod_error nx_mod_discover(nx_mod_set *set, const char *mods_dir, int32_t build,
    nx_mod_log_fn log, void *ctx);
nx_mod_error nx_mod_resolve(nx_mod_set *set, nx_mod_log_fn log, void *ctx);
void nx_mod_set_free(nx_mod_set *set);
nx_mod_error nx_mod_build_index(nx_mod_set *set, nx_vfs_index **out,
    nx_vfs_log_fn log, void *ctx);
nx_mod_error nx_mod_set_hash(nx_mod_set *set, const nx_vfs_index *index, char out[65]);
nx_mod_error nx_mod_conflicts_write(nx_mod_set *set, const nx_vfs_index *index,
    int active_slot, const char *mods_dir, nx_mod_base_fn base, void *base_ctx);
nx_mod_error nx_mod_conflicts_write_full(nx_mod_set *set, const nx_vfs_index *index,
    int active_slot, const char *mods_dir, const nx_mod_game_conflict *game, size_t game_count,
    nx_mod_base_fn base, void *base_ctx);
typedef int (*nx_mod_has_fn)(void *ctx, const char *path);
typedef enum { NX_MOD_MAP_FAULT, NX_MOD_MAP_EMPTY, NX_MOD_MAP_UNKNOWN } nx_mod_map_state;
typedef void (*nx_mod_map_fn)(void *ctx, nx_mod_map_state state, const char *text);
void nx_mod_map_check(const nx_mod_map *map, const char *mod, const unsigned char *surf, size_t surf_len,
    nx_mod_has_fn has, nx_mod_map_fn tell, void *ctx);
void nx_mod_skins(const unsigned char *surf, size_t len, void (*each)(void *ctx, const char *name), void *ctx);
void nx_mod_text_ascii(char out[NX_MODS_TEXT_MAX + 1], const char *text);

#ifdef __cplusplus
}
#endif
#endif
