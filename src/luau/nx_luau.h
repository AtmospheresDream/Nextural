#ifndef NX_LUAU_H
#define NX_LUAU_H

#include <stddef.h>
#include <stdint.h>

#include "nx_game_api.h"
#include "nx_luau_net.h"

#ifdef __cplusplus
extern "C" {
#endif

#define NX_LUAU_MEM_DEFAULT_MB 32u
#define NX_LUAU_MEM_MAX_MB 64u
#define NX_LUAU_MEM_TOTAL_MB 128u
#define NX_LUAU_MAIN_BUDGET_US 200000u
#define NX_LUAU_CALL_BUDGET_US 20000u
#define NX_LUAU_TICK_BUDGET_US 2000u
#define NX_LUAU_SLICE_US 250u
#define NX_LUAU_GAME_US 1u
#define NX_LUAU_STALL_US 100000u
#define NX_LUAU_HARD_STOP_US 2000000u
#define NX_LUAU_LONG_GAP_US 20000u
#define NX_LUAU_SAMPLE_US 10000u
#define NX_LUAU_FREEZE_US 500000u
#define NX_LUAU_HELD_GAP_US 1000000u
#define NX_LUAU_HELD_US 5000000u
#define NX_LUAU_THAW 20u
#define NX_LUAU_STILL_FALL 4u
#define NX_LUAU_STRIKES 3u
#define NX_LUAU_ERRORS 50u
#define NX_LUAU_WINDOW_US 10000000u
#define NX_LUAU_API_CALLS 2000u
#define NX_LUAU_SPAWNS 16u
#define NX_LUAU_LIVE_SPAWNS 256u
#define NX_LUAU_ORDERS 64u
#define NX_LUAU_DEPTH 3
#define NX_LUAU_RAYS 64u
#define NX_LUAU_RAY_MAX 32768.0
#define NX_LUAU_RAY_TOTAL 262144.0
#define NX_LUAU_LIVE_SPAWNS_ALL 512u
#define NX_LUAU_QUEUE_MAX 256u
#define NX_LUAU_PATTERN_SUBJECT_MAX 4096u
#define NX_LUAU_PATTERN_MAX 256u
#define NX_LUAU_SEPARATOR_MAX 256u
#define NX_LUAU_REP_MAX (1u << 20)
#define NX_LUAU_NUMBER_MAX 1024u
#define NX_LUAU_FIND_MAX 65536u
#define NX_LUAU_DRAWS 512u
#define NX_LUAU_UI_TEXT_MAX 256u
#define NX_LUAU_UI_MESSAGE_MAX 128u
#define NX_LUAU_UI_MESSAGES_PER_S 4u
#define NX_LUAU_STORE_KEY_MAX 64u
#define NX_LUAU_STORE_VALUE_MAX 16384u
#define NX_LUAU_STORE_TABLE_MAX 256u
#define NX_LUAU_STORE_TOTAL_MAX (256u * 1024u)
#define NX_LUAU_STORE_ENTRIES_MAX 4096u
#define NX_LUAU_READ_TEXT_MAX (1u << 20)
#define NX_LUAU_SOURCE_MAX (256u << 10)
#define NX_LUAU_SOURCE_TOTAL_MAX (2u << 20)
#define NX_LUAU_LOOKUPS (8u << 20)
#define NX_LUAU_ALIKE "too many names or numbers with the same hash"
#define NX_LUAU_LOG_LINE_MAX 1024u
#define NX_LUAU_LOG_FILE_MAX (256u * 1024u)
#define NX_LUAU_EVENT_STR_MAX 255u

typedef struct nx_luau nx_luau;

typedef enum nx_luau_status {
    NX_LUAU_NO_SCRIPT = 0,
    NX_LUAU_READY,
    NX_LUAU_RUNNING,
    NX_LUAU_NOT_STARTED,
    NX_LUAU_DISABLED
} nx_luau_status;

typedef enum nx_luau_event_kind {
    NX_EV_MAP_START = 0,
    NX_EV_MAP_END,
    NX_EV_TICK,
    NX_EV_SPAWN,
    NX_EV_DAMAGE,
    NX_EV_DEATH,
    NX_EV_PICKUP,
    NX_EV_PICKUP_TAKEN,
    NX_EV_ZONE_ENTER,
    NX_EV_SECRET_FOUND,
    NX_EV_INPUT,
    NX_EV_UI_DRAW,
    NX_EV_SAVE,
    NX_EV_LOAD,
    NX_EV_NET_SESSION_START,
    NX_EV_NET_SESSION_END,
    NX_EV_NET_JOIN,
    NX_EV_NET_LEAVE,
    NX_EV_SHOT,
    NX_EV_RELOAD,
    NX_EV_WEAPON_CHANGE,
    NX_EV_RUN_FINISH,
    NX_EV_COUNT
} nx_luau_event_kind;

typedef struct nx_luau_event {
    nx_luau_event_kind kind;
    const char *str;
    const char *str2;
    nx_game_ent ent;
    nx_game_ent ent2;
    float pos[3];
    double num;
    int flag;
    int by, depth;
    int loaded, reserve;
} nx_luau_event;

typedef struct nx_luau_mod_config {
    const char *id;
    const char *title;
    const char *script;
    unsigned memory_mb;
    int net;
    int active;
} nx_luau_mod_config;

typedef struct nx_luau_config {
    const nx_game_api *game;
    const nx_luau_net_api *net;
    uint64_t session_seed;
    uint64_t hash_key;
    uint64_t (*clock_us)(void *ctx);
    uint64_t (*thread_us)(void *ctx);
    void *clock_ctx;
} nx_luau_config;

nx_luau *nx_luau_create(const nx_luau_config *cfg, const nx_luau_mod_config *mods, size_t n);
void nx_luau_set_branch(nx_luau *h, int (*choose)(int mod, const char *name));
void nx_luau_run_main(nx_luau *h);
int nx_luau_trial(nx_luau *h, int slot, const unsigned char *source, size_t len);
int nx_luau_dispatch(nx_luau *h, const nx_luau_event *ev, double *amount);
void nx_luau_tick_begin(nx_luau *h, double dt);
void nx_luau_tick_end(nx_luau *h);
void nx_luau_set_active(nx_luau *h, size_t mod, int active);
size_t nx_luau_spawned(nx_luau *h, size_t mod, nx_game_ent *out, size_t cap);
void nx_luau_set_session_seed(nx_luau *h, uint64_t seed);
void nx_luau_destroy(nx_luau *h);

size_t nx_luau_mod_count(const nx_luau *h);
nx_luau_status nx_luau_mod_status(const nx_luau *h, size_t mod);
#define NX_LUAU_DAMAGED "damaged file"
#define NX_LUAU_MISTAKE "mistake in the file"
#define NX_LUAU_FAILED "error at start"
int nx_luau_handles(const nx_luau *h, size_t mod, nx_luau_event_kind kind);
const char *nx_luau_mod_reason(const nx_luau *h, size_t mod);
const char *nx_luau_mod_message(const nx_luau *h, size_t mod);
const char *nx_luau_mod_error(const nx_luau *h, size_t mod);
uint64_t nx_luau_mod_memory(const nx_luau *h, size_t mod);

int nx_luau_store_export(const nx_luau *h, size_t mod, unsigned char **buf, size_t *len);
int nx_luau_store_import(nx_luau *h, size_t mod, const unsigned char *buf, size_t len);
void nx_luau_store_clear(nx_luau *h, size_t mod);

int nx_luau_source_ok(const unsigned char *src, size_t len);
char *nx_luau_compile(const unsigned char *src, size_t len, size_t *size);
uint64_t nx_luau_clock_us(void);

#ifdef __cplusplus
}
#endif

#endif
