#ifndef NX_LUAU_INT_H
#define NX_LUAU_INT_H

#include "nx_luau.h"
#include "nx_vfs.h"
#include "nx_vm.h"

#include "lua.h"
#include "lualib.h"

#include <float.h>

static inline int nx_finite(double d)
{
    return d >= -DBL_MAX && d <= DBL_MAX;
}

#define NX_TAG_ENT 1

enum { NX_UNKNOWN_NAMES = 16, NX_MEM_SHARED = 2, NX_BULK_ALLOC = 4096, NX_COMPARE_STEP = 65536, NX_COMPARE_CALL = 64, NX_DIGIT_COST = 64 };

#define NX_OWN_BUDGET                                                                          \
    (1u << NX_EV_MAP_START | 1u << NX_EV_MAP_END | 1u << NX_EV_UI_DRAW | 1u << NX_EV_SAVE |    \
     1u << NX_EV_LOAD | 1u << NX_EV_NET_SESSION_START | 1u << NX_EV_NET_SESSION_END |           \
     1u << NX_EV_RUN_FINISH)

#define NX_SHARED_WORLD                                                                        \
    (1u << NX_EV_SPAWN | 1u << NX_EV_DAMAGE | 1u << NX_EV_DEATH | 1u << NX_EV_PICKUP |         \
     1u << NX_EV_PICKUP_TAKEN | 1u << NX_EV_ZONE_ENTER | 1u << NX_EV_SECRET_FOUND |             \
     1u << NX_EV_SHOT | 1u << NX_EV_RELOAD | 1u << NX_EV_WEAPON_CHANGE | 1u << NX_EV_RUN_FINISH)

enum {
    NX_WARN_API = 1u,
    NX_WARN_SPAWN = 2u,
    NX_WARN_LIVE = 4u,
    NX_WARN_DRAW = 8u,
    NX_WARN_MESSAGE = 16u,
    NX_WARN_QUEUE = 32u,
    NX_WARN_NO_MAP = 64u,
    NX_WARN_COLOR = 128u,
    NX_WARN_BUDGET = 256u,
    NX_WARN_REMOTE = 512u,
    NX_WARN_ORDERS = 1024u,
    NX_WARN_DEPTH = 2048u,
    NX_WARN_RAYS = 4096u
};

typedef struct nx_store_entry {
    uint8_t klen;
    char key[NX_LUAU_STORE_KEY_MAX];
    unsigned char *val;
    uint32_t vlen;
} nx_store_entry;

typedef struct nx_store {
    nx_store_entry *e;
    size_t n;
    size_t cap;
    uint64_t bytes;
} nx_store;

enum { NX_HELD, NX_HEARD, NX_FROZEN, NX_ACCOUNTS };

typedef struct nx_account {
    uint64_t us;
    uint64_t round;
} nx_account;

typedef struct nx_qevent {
    nx_luau_event ev;
    struct nx_mod *by;
    char s1[NX_LUAU_EVENT_STR_MAX + 1];
    char s2[NX_LUAU_EVENT_STR_MAX + 1];
} nx_qevent;

typedef struct nx_mod {
    struct nx_luau *h;
    int index;
    char id[NX_VFS_MOD_ID_MAX + 1];
    char title[64];
    char script[NX_VFS_PATH_MAX + 1];
    int net;
    int active;
    nx_luau_status status;
    const char *reason;
    char message[128];

    lua_State *L;
    lua_State *T;
    int pending_close;
    int ref_handlers;
    int ref_loaded;
    int ref_loading;
    int ref_builtins;
    int ref_nethandlers;
    int ref_entmt;
    int ref_msgh;

    uint64_t cap;
    uint64_t live;
    int mem_failed;
    int in_call;
    enum { NX_SCRIPT, NX_GAME_CALL, NX_DRAWING } in_game;
    int abort;
    int over;
    int stop;
    const char *abort_msg;
    int in_main;
    int chunks;
    char *scratch;
    uint64_t budget;
    uint64_t last;
    uint64_t work;
    uint64_t wall, paused;
    uint64_t net_used;
    uint64_t used;
    nx_account shares[NX_ACCOUNTS];
    uint64_t spare;
    struct nx_mod *payer;
    uint64_t bulk_ns;
    uint64_t source;
    size_t compared;

    uint64_t strikes[NX_LUAU_STRIKES];
    unsigned nstrikes;
    uint64_t errors[NX_LUAU_ERRORS];
    unsigned nerrors;
    uint64_t remote_errors[NX_LUAU_ERRORS];
    unsigned nremote_errors;
    char failed[48];
    uint64_t msgs[NX_LUAU_UI_MESSAGES_PER_S];
    unsigned nmsgs;

    unsigned api_calls;
    unsigned spawns;
    unsigned orders;
    unsigned rays;
    double ray_length;
    unsigned draws;
    unsigned warned;
    unsigned unsupported;
    uint32_t unknown[NX_UNKNOWN_NAMES];
    unsigned nunknown;
    nx_game_ent spawned[NX_LUAU_LIVE_SPAWNS];
    size_t nspawned;

    uint32_t rng[4];
    uint64_t log_bytes;
    int log_full;
    nx_store store;

    nx_net_schema schemas[NX_NET_NAMES_MAX];
    size_t nschemas;
} nx_mod;

struct nx_luau {
    nx_game_api game;
    nx_game_ent found[NX_LUAU_FIND_MAX];
    nx_luau_net_api net;
    int has_net;
    nx_luau_sync_api sync;
    int (*choose)(int mod, const char *name);
    uint64_t (*clock_us)(void *ctx);
    uint64_t (*thread_us)(void *ctx);
    void *clock_ctx;
    uint64_t sampled;
    uint64_t sampled_ran;
    int fine_thread;
    uint64_t seed;
    nx_mod *mods;
    size_t nmods;
    uint64_t live;
    int depth;
    int order_depth;
    uint32_t wanted;
    int in_tick;
    int in_ui_draw;
    nx_mod *cur;
    nx_mod *net_mod;
    int remote;
    uint64_t shared_until;
    nx_account accounts[NX_ACCOUNTS];
    uint64_t busy;
    uint64_t heard;
    uint64_t still;
    uint64_t left;
    nx_qevent *queue;
    size_t qlen;
    size_t qcount;
};

static inline int nx_joined(nx_luau *h)
{
    return h->has_net && h->net.state && h->net.state(h->net.ctx) == NX_NET_JOINED;
}

uint64_t nx_now(nx_luau *h);
int nx_event_index(const char *name, size_t len);
const char *nx_event_name(int kind);
nx_mod *nx_mod_of(lua_State *L);
void nx_luau_log(nx_mod *m, const char *level, const char *text, size_t len);
void nx_logf(nx_mod *m, const char *level, const char *fmt, ...);
void nx_warn_once(nx_mod *m, unsigned bit, const char *text);
void nx_disable(nx_mod *m, const char *reason);
void nx_settle(nx_luau *h);
int nx_window_hit(uint64_t *t, unsigned *n, unsigned cap, uint64_t now, uint64_t span);
int nx_utf8_ok(const char *s, size_t len);

const char *nx_safe_tostring(lua_State *L, int idx, size_t *len);
void nx_env_open(lua_State *L, nx_mod *m);
void nx_rng_seed(nx_mod *m, uint64_t seed);

void nx_game_done(nx_mod *m);
void nx_push_api(lua_State *L, const luaL_Reg *fn);
void nx_bulk(lua_State *L, uint64_t least_us, uint64_t most_ns);
int nx_heard_enough(const nx_luau *h, uint64_t most);
uint64_t nx_call_budget(nx_mod *m);
int nx_call(nx_mod *m, lua_State *L, int nargs, int nres, int msgh, uint64_t budget,
            const char *what);
int nx_enter_mod(nx_mod *m, lua_CFunction fn, void *ud);

int nx_api_enter(lua_State *L, nx_mod *m);
void nx_api_open(lua_State *L, nx_mod *m);
void nx_push_ent(lua_State *L, nx_mod *m, nx_game_ent e);
int nx_require(lua_State *L);
int nx_load_chunk(lua_State *L, nx_mod *m, const char *path, const char **err);

void nx_store_open(lua_State *L);
void nx_store_free(nx_store *s);

void nx_net_open(lua_State *L, nx_mod *m, int builtins);

#endif
