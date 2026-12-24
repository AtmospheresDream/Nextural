#ifndef NX_CAMPAIGN_H
#define NX_CAMPAIGN_H
#include <stddef.h>
#include <stdint.h>

#define NX_CAMPAIGNS_MAX 64u
#define NX_EPISODES_MAX 256u
#define NX_MAPS_MAX 1024u
#define NX_EPISODE_MAPS_MAX 64u
#define NX_NAMESPACE_MAX 58u
#define NX_FLOOR_MAX 999999u
#define NX_SAVE_PATH_MAX 240u
#define NX_STORE_MAX (256u * 1024u)
#define NX_STORE_VALUE_MAX 16384u
#define NX_STORE_ENTRIES_MAX 4096u
#define NX_STORE_TABLE_MAX 256u
#define NX_SIDECAR_MAX (64u * 1024u)
#define NX_SNAPSHOT_BLOCKS_MAX 1024u
#define NX_SNAPSHOT_BLOCK_MAX (NX_STORE_MAX + 37u)

typedef struct { const char *id, *title; int endless; } nx_campaign_def;
typedef struct {
    const char *id, *title, *campaign;
    const char *const *maps;
    size_t map_count;
} nx_episode_def;
typedef struct {
    const char *id, *bgm, *sky;
    int plane, has_sun;
    double sun[4];
} nx_map_def;
typedef struct {
    const char *id;
    const nx_campaign_def *campaigns;
    size_t campaign_count;
    const nx_episode_def *episodes;
    size_t episode_count;
    const nx_map_def *maps;
    size_t map_count;
} nx_campaign_mod;
typedef struct nx_registry nx_registry;
nx_registry *nx_registry_new(void);
void nx_registry_free(nx_registry *);
int nx_registry_add(nx_registry *, const nx_campaign_mod *);
int nx_registry_script(const nx_registry *, char *, size_t, size_t *);
void nx_registry_map_load(nx_registry *, const char *);
const char *nx_registry_active_mod(const nx_registry *);
const char *nx_registry_active_campaign(const nx_registry *);
int nx_registry_set_next(nx_registry *, const char *, const char *, int);
const char *nx_registry_next(const nx_registry *);
const char *nx_registry_next_override(const nx_registry *);
int nx_namespace(const char *, const char *, char [NX_NAMESPACE_MAX + 1]);
int nx_floor_parse(const char *, uint32_t *, uint32_t *);
void nx_floor_name(const char *, uint32_t, uint32_t, char *, size_t);
uint32_t nx_floor_next(uint32_t);
const char *nx_registry_floor(const nx_registry *, const char *, uint32_t *, uint32_t *);
const char *nx_registry_listed(const nx_registry *, const char *);

typedef enum { NX_SAVE_SLOT, NX_SAVE_THUMBNAIL, NX_SAVE_TEMP, NX_SAVE_PROGRESS, NX_SAVE_DEMO } nx_save_kind;
typedef enum { NX_SAVE_REFUSED = -1, NX_SAVE_UNCHANGED = 0, NX_SAVE_REDIRECTED = 1 } nx_save_result;
typedef struct { const char *mod, *campaign; } nx_save_context;
nx_save_result nx_save_redirect(int, nx_save_context, nx_save_kind, const char *,
                                char [NX_SAVE_PATH_MAX + 1]);
int nx_save_sidecar_path(nx_save_context, int64_t, int, char [NX_SAVE_PATH_MAX + 1]);
int nx_store_path(const char *, const char *, char [NX_SAVE_PATH_MAX + 1]);
typedef struct { const char *id, *version; } nx_save_mod;
typedef struct {
    nx_save_context context;
    const char *modset;
    uint32_t game_build;
    const nx_save_mod *mods;
    size_t mod_count;
    const char *floor;
} nx_save_metadata;
int nx_save_metadata_write(const nx_save_metadata *, char *, size_t, size_t *);
typedef enum { NX_SIDECAR_MATCH, NX_SIDECAR_WARN, NX_SIDECAR_REFUSE } nx_sidecar_result;
nx_sidecar_result nx_save_metadata_check(const void *, size_t, const char *, int);
int nx_save_metadata_floor(const void *, size_t, const char *);
int nx_save_metadata_version(const void *, size_t, const char *, char *, size_t);
int nx_save_metadata_difference(const void *, size_t, const nx_save_mod *, size_t, char *, size_t);

typedef struct { const unsigned char *data; size_t len; } nx_store_bytes;
typedef enum { NX_STORE_FALSE=1, NX_STORE_TRUE, NX_STORE_NUMBER, NX_STORE_STRING, NX_STORE_TABLE } nx_store_type;
typedef struct { nx_store_type type; double number; nx_store_bytes string; } nx_store_scalar;
typedef struct { nx_store_scalar key, value; } nx_store_pair;
typedef struct {
    nx_store_bytes key;
    nx_store_scalar value;
    const nx_store_pair *pairs;
    size_t pair_count;
} nx_store_entry;
typedef struct { const char *id; nx_store_bytes body; } nx_store_block;
int nx_store_encode(const nx_store_entry *, size_t, unsigned char *, size_t, size_t *);
int nx_store_validate(const void *, size_t);
typedef void (*nx_store_visit)(void *, const nx_store_entry *);
int nx_store_read(const void *, size_t, nx_store_visit, void *);
int nx_snapshot_encode(const nx_store_block *, size_t, unsigned char *, size_t, size_t *);
int nx_snapshot_validate(const void *, size_t, size_t);
int nx_snapshot_find(const void *, size_t, size_t, const char *, nx_store_bytes *);
typedef struct {
    void *ctx;
    int (*remove_file)(void *, const char *);
    int (*write_temp)(void *, const char *, const void *, size_t);
    int (*replace_file)(void *, const char *, const char *);
} nx_save_io;
int nx_store_publish(const nx_save_io *, const char *, const char *, const void *, size_t);
int nx_store_quarantine(const nx_save_io *, const char *, const char *);
int nx_save_publish(const nx_save_io *, const nx_save_metadata *, int64_t,
                    const void *, size_t);
#endif
