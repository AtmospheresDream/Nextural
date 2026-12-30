#include "luau_int.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/time.h>
#include <time.h>

#define MAXMODS 8
#define MAXFILES 32
#define MAXENTS 700
#define LOGCAP (300u * 1024u)

typedef struct fent {
    uint32_t gen;
    int alive;
    char kind[32];
    float pos[3];
    double hp;
} fent;

typedef struct ffile {
    int mod;
    char path[64];
    const char *data;
    size_t len;
} ffile;

static struct {
    nx_luau *h;
    int in_map, alone, gives;
    fent ents[MAXENTS];
    uint32_t next_gen;
    ffile files[MAXFILES];
    int nfiles;
    char *logs[MAXMODS];
    size_t loglen[MAXMODS];
    char last_message[256];
    int messages;
    int draws;
    int steps, practice, rects, laps;
    char hud[256];
    int spawns;
    int dispatch_spawn;
    int extended, joined, camera, awake, crowd;
    int down_calls, down[MAXMODS];
    int wants[NX_EV_COUNT];
    int orders, rays, damage_by;
    nx_game_order last_order;
    uint32_t ignore;
    int use_fake_clock;
    int busy;
    uint64_t fake_ran;
    uint64_t fake_now;
    uint64_t fake_step, fake_stall, game_cost, draw_cost;
    unsigned file_reads, quantum, pause_at;
    unsigned stall_every, reads;
    nx_net_schema defined[4];
    int ndefined;
    nx_net_value sent[NX_NET_FIELDS_MAX];
    char sent_str[NX_NET_STR_MAX + 1];
    size_t nsent;
    int sends;
    char told[4][512];
    int ntold;
} G;

static int failures;

#define CHECK(c, what)                                                                         \
    do {                                                                                       \
        if (!(c)) {                                                                            \
            failures++;                                                                        \
            printf("FAIL %s:%d: %s\n", __FILE__, __LINE__, what);                              \
            dump_logs();                                                                       \
        }                                                                                      \
    } while (0)

static void dump_logs(void)
{
    int i;
    for (i = 0; i < MAXMODS; i++)
        if (G.loglen[i])
            printf("  log[%d]:\n%.*s\n", i, (int)(G.loglen[i] > 4000 ? 4000 : G.loglen[i]),
                   G.logs[i]);
}

static int log_count(int mod, const char *s)
{
    size_t n = strlen(s), i;
    int found = 0;
    if (!G.logs[mod] || G.loglen[mod] < n)
        return 0;
    for (i = 0; i + n <= G.loglen[mod]; i++)
        found += memcmp(G.logs[mod] + i, s, n) == 0;
    return found;
}

static int log_has(int mod, const char *s) { return log_count(mod, s) > 0; }

static void add_file(int mod, const char *path, const char *src)
{
    ffile *f = &G.files[G.nfiles++];
    f->mod = mod;
    snprintf(f->path, sizeof f->path, "%s", path);
    f->data = src;
    f->len = strlen(src);
}

static void add_file_n(int mod, const char *path, const char *src, size_t len)
{
    add_file(mod, path, src);
    G.files[G.nfiles - 1].len = len;
}

static int g_in_map(void *c)
{
    (void)c;
    return G.in_map;
}

static int g_map_info(void *c, nx_game_map_info *mi)
{
    (void)c;
    mi->name = "custom/map_m1__start";
    mi->mod = "m1";
    mi->local_name = "start";
    mi->campaign = NULL;
    mi->episode = NULL;
    return 1;
}

static int g_bounds(void *c, float mn[3], float mx[3])
{
    int i;
    (void)c;
    for (i = 0; i < 3; i++) {
        mn[i] = -1000.0f;
        mx[i] = 1000.0f;
    }
    return 1;
}

static uint32_t g_ent_gen(void *c, uint32_t i)
{
    (void)c;
    return i < MAXENTS ? G.ents[i].gen : 0;
}

static const char *g_ent_kind(void *c, uint32_t i)
{
    (void)c;
    return i < MAXENTS && G.ents[i].gen ? G.ents[i].kind : NULL;
}

static int g_ent_alive(void *c, uint32_t i)
{
    (void)c;
    return i < MAXENTS && G.ents[i].gen && G.ents[i].alive;
}

static int g_ent_pos(void *c, uint32_t i, float out[3])
{
    (void)c;
    if (i >= MAXENTS || !G.ents[i].gen)
        return 0;
    memcpy(out, G.ents[i].pos, sizeof G.ents[i].pos);
    return 1;
}

static int g_ent_hp(void *c, uint32_t i, double *hp)
{
    (void)c;
    if (i >= MAXENTS || !G.ents[i].gen)
        return 0;
    *hp = G.ents[i].hp;
    return 1;
}

static int g_ent_hp_max(void *c, uint32_t i, double *hp)
{
    if (!g_ent_hp(c, i, hp))
        return 0;
    *hp = i == 3 ? 0 : 100;
    return 1;
}

static int g_secrets(void *c, int32_t *found, int32_t *total)
{
    (void)c;
    *found = 2;
    *total = 5;
    return 1;
}

static double g_aspect(void *c)
{
    (void)c;
    return 16.0 / 9;
}

static int g_ent_set_hp(void *c, uint32_t i, double hp)
{
    (void)c;
    if (i >= MAXENTS || !G.ents[i].gen)
        return 0;
    G.ents[i].hp = hp > 100.0 ? 100.0 : hp;
    if (G.ents[i].hp <= 0.0)
        G.ents[i].alive = 0;
    return 1;
}

static int g_ent_set_pos(void *c, uint32_t i, const float p[3])
{
    (void)c;
    if (i >= MAXENTS || !G.ents[i].gen)
        return 0;
    memcpy(G.ents[i].pos, p, sizeof G.ents[i].pos);
    return 1;
}

static uint32_t new_ent(const char *kind)
{
    uint32_t i;
    for (i = 1; i < MAXENTS; i++) {
        if (!G.ents[i].gen) {
            G.ents[i].gen = ++G.next_gen;
            G.ents[i].alive = 1;
            G.ents[i].hp = 50.0;
            snprintf(G.ents[i].kind, sizeof G.ents[i].kind, "%s", kind);
            return i;
        }
    }
    return 0;
}

static size_t g_find(void *c, const char *kind, nx_game_ent *out, size_t cap)
{
    size_t n = 0;
    uint32_t i;
    (void)c;
    if (G.crowd && !strcmp(kind, "beast_*")) {
        while (n < cap && n < (size_t)G.crowd) {
            out[n] = (nx_game_ent){(uint32_t)n + 1, 1};
            ++n;
        }
        return n;
    }
    const char *star = strchr(kind, '*');
    for (i = 1; i < MAXENTS && n < cap; i++)
        if (G.ents[i].gen && (star ? !strncmp(kind, G.ents[i].kind, (size_t)(star - kind)) :
                                    !strcmp(kind, G.ents[i].kind))) {
            out[n].index = i;
            out[n].gen = G.ents[i].gen;
            n++;
        }
    return n;
}

static int g_kind_registered(void *c, const char *kind)
{
    (void)c;
    return strcmp(kind, "beast_brute") == 0 || strcmp(kind, "item_healthkit") == 0;
}

static int g_spawn(void *c, const char *kind, const float pos[3], const float ori[3],
                   nx_game_ent *out)
{
    uint32_t i = new_ent(kind);
    (void)c;
    (void)ori;
    if (!i)
        return 0;
    memcpy(G.ents[i].pos, pos, sizeof G.ents[i].pos);
    out->index = i;
    out->gen = G.ents[i].gen;
    G.spawns++;
    if (G.dispatch_spawn) {
        nx_luau_event ev;
        memset(&ev, 0, sizeof ev);
        ev.kind = NX_EV_SPAWN;
        ev.ent = *out;
        nx_luau_dispatch(G.h, &ev, NULL);
    }
    if (G.damage_by) {
        nx_luau_event ev = {.kind = NX_EV_DAMAGE, .ent = *out, .by = G.damage_by, .depth = 1};
        double amount = 17;
        CHECK(!nx_luau_dispatch(G.h, &ev, &amount) && amount == 17, "queued hit returns unchanged");
    }
    return 1;
}

static int g_player_get(void *c, nx_game_ent *out)
{
    (void)c;
    G.fake_now += G.game_cost;
    out->index = 1;
    out->gen = G.ents[1].gen;
    return G.ents[1].gen != 0;
}

static int g_peer(void *c, nx_game_ent e)
{
    if (G.alone || strcmp(g_ent_kind(c, e.index), "player"))
        return 0;
    return e.index == 1 ? (G.joined ? 2 : 1) : (G.joined ? 1 : 2);
}

static void g_set_down(void *c, int mod, int on)
{
    (void)c;
    ++G.down_calls;
    G.down[mod] = on;
}

static int g_give(void *c, const char *kind, nx_game_ent *out)
{
    static const float at[3];
    return g_spawn(c, kind, at, at, out);
}

static int g_pickup(void *c, const char *kind, const float pos[3], nx_game_ent *out)
{
    static const float ori[3];
    return !strcmp(kind, "ammo_shell") && g_spawn(c, kind, pos, ori, out);
}

static int g_control(void *c, nx_game_ent ent, const char *action)
{
    (void)c;
    return ent.gen && !strcmp(action, "stop");
}

static int shells;
static int g_inventory(void *c, const char *kind, int op, int n, int *out)
{
    (void)c;
    if (strcmp(kind, "ammo_shell"))
        return 0;
    if (op == NX_STOCK_SET)
        shells = n;
    if (op == NX_STOCK_TAKE)
        shells = shells > n ? shells - n : 0;
    *out = shells;
    return 1;
}

static double g_time(void *c)
{
    (void)c;
    return 1.5;
}

static int g_build(void *c)
{
    (void)c;
    return 2008;
}

static void g_ui_text(void *c, float x, float y, const char *s, size_t len, float size,
                      uint32_t color, int align)
{
    (void)c;
    (void)x;
    (void)y;
    (void)size;
    (void)color;
    (void)align;
    G.fake_now += G.draw_cost;
    if (len < sizeof G.hud) {
        memcpy(G.hud, s, len);
        G.hud[len] = 0;
    }
    G.draws++;
}

static void g_rect(void *c, float x, float y, float w, float h, uint32_t colour)
{
    (void)c;
    CHECK(x > 0 && y > 0 && w > 0 && h > 0 && colour, "projected body");
    ++G.rects;
}

static int g_steps(void *c)
{
    (void)c;
    return G.steps;
}

static void g_mark(void *c, int reason)
{
    (void)c;
    G.practice |= reason;
}

static int g_race(void *c, int mod, int limit, int best)
{
    (void)c;
    CHECK(!mod && limit == NX_GHOST_STEPS, "race arguments");
    return best ? 120 : 0;
}

static int g_pose(void *c, int mod, int step, float pos[3], float ori[3])
{
    (void)c;
    CHECK(!mod, "own route");
    if (!step)
        step = G.steps;
    if (step < 1 || step > 120)
        return 0;
    pos[0] = 1000.0f + (float)step;
    pos[1] = 2048;
    pos[2] = -800;
    if (G.laps) {
        float a = (float)(step % 60) * 6.2831853f / 60;
        pos[0] = 1000 + 75 * cosf(a);
        pos[2] += 75 * sinf(a);
    }
    ori[0] = 90;
    ori[1] = ori[2] = 0;
    return 1;
}

static const char *g_status(void *c, int mod)
{
    (void)c;
    (void)mod;
    return G.joined ? "off" : "recording";
}

static void g_ui_message(void *c, const char *s, size_t len)
{
    (void)c;
    snprintf(G.last_message, sizeof G.last_message, "%.*s", (int)len, s);
    G.messages++;
}

static int g_read_file(void *c, int mod, const char *path, size_t max, unsigned char **buf,
                       size_t *len)
{
    int i;
    (void)c;
    if (!strcmp(path, "ui/story.txt")) {
        G.file_reads++;
        G.fake_now += G.game_cost;
        G.fake_ran += G.busy ? G.game_cost : 0;
    }
    for (i = 0; i < G.nfiles; i++) {
        if (G.files[i].mod == mod && strcmp(G.files[i].path, path) == 0) {
            if (G.files[i].len > max)
                return 0;
            *buf = (unsigned char *)malloc(G.files[i].len ? G.files[i].len : 1);
            if (!*buf)
                return 0;
            memcpy(*buf, G.files[i].data, G.files[i].len);
            *len = G.files[i].len;
            return 1;
        }
    }
    return 0;
}

static void g_log_write(void *c, int mod, const char *line, size_t len)
{
    (void)c;
    if (mod < 0 || mod >= MAXMODS)
        return;
    if (!G.logs[mod])
        G.logs[mod] = (char *)malloc(LOGCAP);
    if (G.loglen[mod] + len > LOGCAP)
        return;
    memcpy(G.logs[mod] + G.loglen[mod], line, len);
    G.loglen[mod] += len;
    if (getenv("NX_LUAU_VERBOSE"))
        printf("[mod %d] %.*s", mod, (int)len, line);
}

static int telling;
static void g_error(void *c, int mod, const char *text, size_t len)
{
    (void)c;
    if (G.ntold < 4)
        snprintf(G.told[G.ntold], sizeof G.told[0], "%d %.*s", mod, (int)len, text);
    G.ntold++;
}

static void g_want(void *c, int event)
{
    (void)c;
    G.wants[event]++;
}

static int g_vel(void *c, uint32_t i, float out[3])
{
    (void)c;
    out[0] = (float)i;
    out[1] = -3;
    out[2] = 4;
    return 1;
}

static int g_awake(void *c, uint32_t i, int *out)
{
    (void)c;
    *out = G.awake;
    return i == 2;
}

static int g_order(void *c, const nx_game_order *order)
{
    uint32_t i = order->ent.index;
    if (!g_ent_alive(c, i) || (i == 3 && order->what != NX_GAME_PUSH))
        return 0;
    G.last_order = *order;
    G.orders++;
    return 1;
}

static int g_raycast(void *c, const float a[3], const float b[3], uint32_t ignore,
                     float hit[3], nx_game_ent *ent)
{
    (void)c;
    G.rays++;
    G.ignore = ignore;
    if (b[0] < a[0])
        return 0;
    for (int i = 0; i < 3; i++)
        hit[i] = (a[i] + b[i]) / 2;
    if (ignore != 2)
        *ent = (nx_game_ent){2, G.ents[2].gen};
    return 1;
}

static int g_view(void *c, float eye[3], float direction[3])
{
    (void)c;
    memcpy(eye, (float[]){1, 2, 3}, sizeof(float[3]));
    memcpy(direction, (float[]){0, 0, -1}, sizeof(float[3]));
    return !G.camera;
}

static int g_project(void *c, const float at[3], float out[2])
{
    (void)c;
    G.fake_now += G.draw_cost;
    out[0] = at[0] / 4096;
    out[1] = at[1] / 4096;
    return at[2] < 0;
}

static const nx_game_api fake_game = {
    .in_map = g_in_map, .map_info = g_map_info, .map_bounds = g_bounds,
    .ent_gen = g_ent_gen, .ent_kind = g_ent_kind, .ent_alive = g_ent_alive,
    .ent_pos = g_ent_pos, .ent_ori = g_ent_pos, .ent_hp = g_ent_hp,
    .ent_set_hp = g_ent_set_hp, .ent_set_pos = g_ent_set_pos, .find = g_find,
    .kind_registered = g_kind_registered, .spawn = g_spawn, .player_get = g_player_get,
    .time = g_time, .build = g_build, .ui_text = g_ui_text, .ui_message = g_ui_message,
    .read_file = g_read_file, .log_write = g_log_write, .script_error = g_error, .missing_events = 1u << NX_EV_INPUT};

static int n_state(void *c)
{
    (void)c;
    return G.alone ? NX_NET_NONE : G.joined ? NX_NET_JOINED : NX_NET_HOSTING;
}

static int n_is_host(void *c)
{
    (void)c;
    return !G.joined;
}

static int n_define(void *c, int mod, int slot, const nx_net_schema *s)
{
    (void)c;
    (void)mod;
    if (slot < 4)
        G.defined[slot] = *s;
    G.ndefined++;
    return 1;
}

static int n_send(void *c, int mod, int slot, int to, uint32_t peer, const nx_net_value *v,
                  size_t n)
{
    size_t i;
    (void)c;
    (void)mod;
    (void)slot;
    (void)to;
    (void)peer;
    G.sends++;
    G.nsent = n;
    for (i = 0; i < n; i++) {
        G.sent[i] = v[i];
        if (v[i].type == NX_NET_STR) {
            snprintf(G.sent_str, sizeof G.sent_str, "%.*s", (int)v[i].as.s.len, v[i].as.s.p);
            G.sent[i].as.s.p = G.sent_str;
        }
    }
    return 1;
}

static const nx_luau_net_api fake_net = {NULL, n_state, n_is_host, NULL, NULL,
                                         NULL, n_define, n_send,   NULL};

static uint64_t fake_clock(void *c)
{
    (void)c;
    G.fake_now += G.fake_step;
    if (G.stall_every && ++G.reads % G.stall_every == 0) {
        G.fake_now += G.fake_stall;
        G.fake_ran += G.busy ? G.fake_stall : 0;
    }
    return G.fake_now;
}

static uint64_t fake_thread(void *c)
{
    (void)c;
    return G.fake_ran;
}

static void reset(void)
{
    int i;
    for (i = 0; i < MAXMODS; i++) {
        free(G.logs[i]);
        G.logs[i] = NULL;
        G.loglen[i] = 0;
    }
    memset(&G, 0, sizeof G);
}

static nx_luau *start(int nmods, const unsigned *mem_mb, int net)
{
    nx_luau_config cfg;
    nx_game_api game = fake_game;
    nx_luau_mod_config mods[MAXMODS];
    static char ids[MAXMODS][16];
    int i;
    memset(&cfg, 0, sizeof cfg);
    if (G.gives)
        game.player_give = g_give;
    game.control = g_control;
    game.pickup = g_pickup;
    game.inventory = g_inventory;
    if (!telling)
        game.script_error = NULL;
    if (G.extended) {
        game.want = g_want;
        game.ent_vel = g_vel;
        game.ent_awake = g_awake;
        game.ent_hp_max = g_ent_hp_max;
        game.secrets = g_secrets;
        game.ui_aspect = g_aspect;
        game.ent_peer = g_peer;
        game.player_set_down = g_set_down;
        game.ent_order = g_order;
        game.raycast = g_raycast;
        game.player_view = g_view;
        game.ui_project = g_project;
        game.ui_rect = g_rect;
        game.steps = g_steps;
        game.mark_run = g_mark;
        game.race = g_race;
        game.ghost_pose = g_pose;
        game.ghost_status = g_status;
        game.missing_events = 0;
    }
    cfg.game = &game;
    cfg.net = &fake_net;
    cfg.session_seed = 42;
    cfg.hash_key = 0x0706050403020100u;
    if (G.use_fake_clock) {
        cfg.clock_us = fake_clock;
        cfg.thread_us = fake_thread;
    }
    memset(mods, 0, sizeof mods);
    for (i = 0; i < nmods; i++) {
        snprintf(ids[i], sizeof ids[i], "m%d", i + 1);
        mods[i].id = ids[i];
        mods[i].title = ids[i];
        mods[i].script = "scripts/main.luau";
        mods[i].memory_mb = mem_mb ? mem_mb[i] : 0;
        mods[i].net = (net >> i) & 1;
        mods[i].active = 1;
    }
    G.h = nx_luau_create(&cfg, mods, (size_t)nmods);
    return G.h;
}

static nx_luau *run1(const char *src)
{
    reset();
    add_file(0, "scripts/main.luau", src);
    start(1, NULL, 0);
    nx_luau_run_main(G.h);
    return G.h;
}

static void finish(void)
{
    size_t i;
    for (i = 0; i < nx_luau_mod_count(G.h); i++)
        CHECK(nx_luau_mod_status(G.h, i) == NX_LUAU_DISABLED || nx_luau_mod_memory(G.h, i) > 0 ||
                  nx_luau_mod_status(G.h, i) != NX_LUAU_RUNNING,
              "memory accounted while running");
    nx_luau_destroy(G.h);
    G.h = NULL;
}

static int running(int mod)
{
    return nx_luau_mod_status(G.h, (size_t)mod) == NX_LUAU_RUNNING;
}

static const char *reason(int mod)
{
    const char *r = nx_luau_mod_reason(G.h, (size_t)mod);
    return r ? r : "";
}

static void ev_simple(nx_luau_event_kind k)
{
    nx_luau_event ev;
    memset(&ev, 0, sizeof ev);
    ev.kind = k;
    ev.str = "custom/map_m1__start";
    nx_luau_dispatch(G.h, &ev, NULL);
}

static void test_rule_replay(void)
{
    FILE *f = fopen("editor/src/code/helper/map.luau", "rb");
#ifdef _WIN32
    if (!f)
        return;
#endif
    CHECK(f, "open Quarry rules");
    if (!f)
        return;
    char helper[65536];
    size_t n = fread(helper, 1, sizeof helper - 1, f);
    fclose(f);
    helper[n] = 0;
    reset();
    G.use_fake_clock = 1;
    add_file(0, "scripts/map.luau", helper);
    add_file(0, "scripts/names/hall.luau", "return {}");
    add_file(0, "scripts/main.luau",
             "local events, sent, receive, refused = {}, {}, nil, false\n"
             "function on(k, f) events[k] = events[k] or {} table.insert(events[k], f) end\n"
             "local function fire(k) for _, f in events[k] do f() end end\n"
             "local function yes() return true end\n"
             "game = { time = function() return 0 end }\n"
             "player = { get = function() end, give = yes }\n"
             "world = { map_info = function() return {local_name='hall'} end }\n"
             "store = { set = yes }\n"
             "net = { state=yes, is_host=yes, define=yes, on=function(_, f) receive=f end,\n"
             " peers=function() return {{id=2}} end, send=function(_, _, step)\n"
             " if not refused and step.value=='b' then refused=true return false end\n"
             " table.insert(sent, step.value) return true end }\n"
             "local map = require('map')('hall')\n"
             "map.rule({'start'}, nil, function() map.give('a') map.give('b') map.give('c') end)\n"
             "fire('map_start') fire('tick') fire('tick')\n"
             "receive(2,{map='hall',what='ready'}) fire('tick') fire('tick')\n"
             "assert(refused and table.concat(sent)=='abc', table.concat(sent))\n"
             "print('replayed once')\n");
    start(1, NULL, 0);
    nx_luau_run_main(G.h);
    CHECK(log_has(0, "replayed once"), "retry the refused gift without repeating the first");
    finish();
}

static void test_trial_imports(void)
{
    run1("on('tick', function(dt) if math.abs(dt) == 42 then print('trial value') end end)");
    static const unsigned char source[] = "math = {abs = function() return 42 end}";
    CHECK(nx_luau_trial(G.h, 0, source, sizeof source - 1), "trial replaces math");
    nx_luau_tick_begin(G.h, 0.016);
    nx_luau_tick_end(G.h);
    CHECK(log_has(0, "trial value"), "existing handlers see trial globals");
    finish();
}

static void test_environment(void)
{
    run1("assert(type(print) == 'function' and type(tostring) == 'function')\n"
         "for _, t in ipairs({world, player, game, ui, store, assets, log, string, table, math,\n"
         "  utf8, bit32, vector, buffer, coroutine, net}) do assert(type(t) == 'table') end\n"
         "assert(os == nil and io == nil and debug == nil and load == nil)\n"
         "assert(loadstring == nil and dofile == nil and loadfile == nil)\n"
         "assert(getfenv == nil and setfenv == nil and newproxy == nil and gcinfo == nil)\n"
         "assert(string.dump == nil)\n"
         "assert(type(collectgarbage('count')) == 'number')\n"
         "assert(not pcall(collectgarbage))\n"
         "assert(not pcall(collectgarbage, 'collect'))\n"
         "assert(not pcall(collectgarbage, 'count\\0x'))\n"
         "assert(type(require) == 'function' and type(on) == 'function')\n"
         "assert(type(string) == 'table' and type(unpack) == 'function')\n"
         "assert(type(vector.create) == 'function' and type(buffer.create) == 'function')\n"
         "assert(not pcall(function() string.upper = nil end))\n"
         "assert(not pcall(function() math.floor = nil end))\n"
         "assert(not pcall(function() table.insert = nil end))\n"
         "assert(not pcall(rawset, string, 'x', 1))\n"
         "assert(not pcall(setmetatable, string, {}))\n"
         "assert(not pcall(function() getmetatable('').__index = {} end))\n"
         "assert(not pcall(function() world.find = nil end))\n"
         "local sync = require('zt/sync')\n"
         "assert(not pcall(function() sync.var = nil end), 'zt/sync must be read-only')\n"
         "assert(not pcall(function() log.info = print end))\n"
         "assert(not pcall(function() getmetatable(vector.create(1,2,3)).x = 1 end))\n"
         "x = 1\n"
         "assert(x == 1)\n"
         "local orig = tostring tostring = nil\n"
         "assert(tostring == orig and _G == nil and _VERSION == nil)\n");
    CHECK(running(0), "environment checks");
    finish();
}

static void test_tostring(void)
{
    run1("local function noaddr(s) return not s:find('0x') and not s:find('%x%x%x%x%x%x') end\n"
         "assert(tostring({}) == 'table')\n"
         "assert(tostring(print) == 'function')\n"
         "assert(tostring(function() end) == 'function')\n"
         "assert(tostring(coroutine.create(function() end)) == 'thread')\n"
         "assert(tostring(buffer.create(4)) == 'buffer')\n"
         "assert(tostring(nil) == 'nil' and tostring(true) == 'true' and tostring(12) == '12')\n"
         "assert(tostring(setmetatable({}, {__tostring = function() return 'hi' end})) == 'hi')\n"
         "assert(string.format('%s', {}) == 'table')\n"
         "assert(string.format('%s|%s', print, 5) == 'function|5')\n"
         "assert(noaddr(string.format('%*', {})))\n"
         "assert(noaddr(tostring(coroutine.running())))\n"
         "local ok, err = pcall(error, {})\n"
         "print({}, print, 'x')\n");
    CHECK(running(0), "tostring checks");
    CHECK(log_has(0, "table\tfunction\tx"), "print uses safe tostring");
    CHECK(!log_has(0, "0x"), "no address in log");
    finish();
}

static void test_bytecode(void)
{
    static const char bc[] = "\x06\x03\x00\x01print";
    static const char nul[] = "print('a')\0print('b')";
    unsigned char ok_src[] = "-- hi\n";
    CHECK(!nx_luau_source_ok((const unsigned char *)bc, sizeof bc - 1), "bytecode rejected");
    CHECK(!nx_luau_source_ok((const unsigned char *)"\x1b" "Lua", 4), "Lua bytecode rejected");
    CHECK(!nx_luau_source_ok((const unsigned char *)nul, sizeof nul - 1), "NUL rejected");
    CHECK(nx_luau_source_ok(ok_src, sizeof ok_src - 1), "source accepted");
    CHECK(nx_luau_source_ok(ok_src, 0), "empty source accepted");

    reset();
    add_file_n(0, "scripts/main.luau", bc, sizeof bc - 1);
    start(1, NULL, 0);
    nx_luau_run_main(G.h);
    CHECK(!running(0) && strcmp(reason(0), NX_LUAU_DAMAGED) == 0, "bytecode main chunk");
    CHECK(log_has(0, "bytecode"), "bytecode log line");
    finish();

    reset();
    add_file(0, "scripts/main.luau", "local x = require('evil')\n");
    add_file_n(0, "scripts/evil.luau", bc, sizeof bc - 1);
    start(1, NULL, 0);
    nx_luau_run_main(G.h);
    CHECK(!running(0), "bytecode via require rejected");
    finish();

    reset();
    {
        nx_luau_config cfg;
        nx_luau_mod_config mc[3];
        memset(&cfg, 0, sizeof cfg);
        memset(mc, 0, sizeof mc);
        cfg.game = &fake_game;
        mc[0].id = "m1";
        mc[0].script = "scripts/main.luauc";
        mc[1].id = "m2";
        mc[1].script = "../main.luau";
        mc[2].id = "Bad";
        mc[2].script = "scripts/main.luau";
        G.h = nx_luau_create(&cfg, mc, 3);
        CHECK(nx_luau_mod_status(G.h, 0) == NX_LUAU_NOT_STARTED, ".luauc refused");
        CHECK(nx_luau_mod_status(G.h, 1) == NX_LUAU_NOT_STARTED, "path escape refused");
        CHECK(nx_luau_mod_status(G.h, 2) == NX_LUAU_NOT_STARTED, "bad id refused");
        nx_luau_destroy(G.h);
    }
    run1("local ok = pcall(require, 'x') assert(not ok)\n"
         "syntax error here (\n");
    CHECK(!running(0) && log_has(0, "scripts/main.luau"), "compile error reported");
    finish();
}

static void test_main_loop(void)
{
    uint64_t t0;
    reset();
    add_file(0, "scripts/main.luau",
             "while true do pcall(function() while true do end end) end\n");
    add_file(1, "scripts/main.luau", "store.set('ok', true)\n");
    start(2, NULL, 0);
    t0 = nx_luau_clock_us();
    nx_luau_run_main(G.h);
    CHECK(!running(0) && strcmp(reason(0), "CPU budget") == 0, "main loop disabled");
    CHECK(nx_luau_clock_us() - t0 < 5000000u, "main loop stopped quickly");
    CHECK(running(1), "other mod runs");
    CHECK(strcmp(G.last_message, "m1: script stopped (CPU budget).") == 0, "stop message");
    CHECK(nx_luau_mod_memory(G.h, 0) == 0, "disabled state closed");
    finish();
}

static void test_handler_loop(void)
{
    int i;
    reset();
    add_file(0, "scripts/main.luau", "on('tick', function() while true do end end)\n");
    add_file(1, "scripts/main.luau",
             "n = 0\non('tick', function() n = n + 1 store.set('ticks', n) end)\n");
    start(2, NULL, 0);
    nx_luau_run_main(G.h);
    for (i = 0; i < 2; i++) {
        nx_luau_tick_begin(G.h, 0.016);
        nx_luau_tick_end(G.h);
    }
    CHECK(running(0), "two strikes keep the mod");
    nx_luau_tick_begin(G.h, 0.016);
    nx_luau_tick_end(G.h);
    CHECK(!running(0) && strcmp(reason(0), "CPU budget") == 0, "three strikes disable");
    for (i = 0; i < 2; i++) {
        nx_luau_tick_begin(G.h, 0.016);
        nx_luau_tick_end(G.h);
    }
    CHECK(running(1), "other mod keeps running");
    {
        unsigned char *buf;
        size_t len;
        CHECK(nx_luau_store_export(G.h, 1, &buf, &len), "export");
        CHECK(len > 8 && buf[len - 9] == 3 && buf[len - 1] == 0x40, "ticks reached 5");
        free(buf);
    }
    finish();

    reset();
    add_file(0, "scripts/main.luau",
             "on('map_start', function() local t = os and 1 or 0 while true do t = t + 1 end end)\n");
    start(1, NULL, 0);
    nx_luau_run_main(G.h);
    {
        uint64_t t0 = nx_luau_clock_us(), dt;
        ev_simple(NX_EV_MAP_START);
        dt = nx_luau_clock_us() - t0;
        CHECK(dt >= 19000u && dt < 2000000u, "handler budget about 20 ms");
    }
    CHECK(running(0), "one strike only");
    CHECK(log_has(0, "CPU budget exceeded"), "strike logged");
    finish();
}

static void clock_mod(const char *src, uint64_t step, unsigned every, uint64_t stall)
{
    reset();
    G.use_fake_clock = 1;
    G.fake_step = step;
    G.stall_every = every;
    G.fake_stall = stall;
    add_file(0, "scripts/main.luau", src);
    start(1, NULL, 0);
    nx_luau_run_main(G.h);
}

static uint64_t wall_us(void)
{
    struct timeval t;
    gettimeofday(&t, NULL);
    return (uint64_t)t.tv_sec * 1000000u + (uint64_t)t.tv_usec;
}

static void test_clock(void)
{
    uint64_t start = wall_us(), last = nx_luau_clock_us(), now = last, clock, wall;
    int back = 0;
    while (wall_us() - start < 250000u) {
        now = nx_luau_clock_us();
        back += now < last;
        last = now;
    }
    CHECK(!back, "clock never runs backwards");
    wall = wall_us();
    clock = nx_luau_clock_us();
    while (wall_us() - wall < 300000u)
        ;
    clock = nx_luau_clock_us() - clock;
    wall = wall_us() - wall;
    CHECK(clock > wall - wall / 10 && clock < wall + wall / 10, "clock keeps the system's time");
}

static void test_busy_machine(void)
{
    uint64_t before;
    int i;
    clock_mod("for i = 1, 50000 do end\n"
              "on('tick', function() for i = 1, 500 do end end)\n",
              1, 200, 5000);
    CHECK(running(0), "main chunk is not charged for time taken by other programs");
    for (i = 0; i < 300; i++) {
        nx_luau_tick_begin(G.h, 0.016);
        nx_luau_tick_end(G.h);
    }
    CHECK(running(0) && !log_has(0, "CPU budget"), "a small handler never strikes when descheduled");
    finish();

    clock_mod("on('map_start', function() while true do end end)\n", 0, 1, 90000);
    before = G.fake_now;
    ev_simple(NX_EV_MAP_START);
    CHECK(G.fake_now - before <= NX_LUAU_HARD_STOP_US + 10u * 90000u, "hard stop");
    CHECK(log_has(0, "CPU budget exceeded"), "hard stop is a strike");
    finish();

    clock_mod("on('map_start', function() for i = 1, 1500 do local p = player.get() end end)\n", 0, 0,
              0);
    G.game_cost = 100;
    G.in_map = 1;
    before = G.fake_now;
    for (i = 0; i < 3; i++)
        ev_simple(NX_EV_MAP_START);
    CHECK(G.fake_now - before >= NX_LUAU_API_CALLS * 100u, "the game was asked");
    CHECK(running(0) && !log_has(0, "CPU budget"), "answers from the game are not charged");
    finish();
}

static uint64_t fake_time(int kind, int times)
{
    uint64_t before = G.fake_now;
    while (times--)
        ev_simple(kind);
    return G.fake_now - before;
}

static void test_long_gap(void)
{
    int i;
    clock_mod("on('tick', function() end)\n", 0, 0, 0);
    G.stall_every = 40;
    G.fake_stall = 1900000;
    for (i = 0; i < 200; i++) {
        G.fake_now += 200000;
        nx_luau_tick_begin(G.h, 0.016);
        nx_luau_tick_end(G.h);
    }
    CHECK(running(0) && !log_has(0, "CPU budget"), "time that another program took is not charged");
    G.busy = 1;
    for (i = 0; i < 80 && running(0); i++) {
        G.fake_now += 200000;
        nx_luau_tick_begin(G.h, 0.016);
        nx_luau_tick_end(G.h);
    }
    CHECK(!running(0) && strcmp(reason(0), "CPU budget") == 0, "one freeze that the script caused stops it");
    finish();
}

static void test_straight_line(void)
{
    static const char *const kinds[][2] = {
        {"local t = setmetatable({[0.5] = 1}, {__len = next})\n", "x = #t\n"},
        {"local t = setmetatable({}, {__concat = rawequal})\n", "x = t .. t\n"},
        {"local t = setmetatable({}, {__index = rawget})\n", "x = t[1]\n"},
        {"local t = setmetatable({}, {__newindex = rawequal})\n", "t[1] = 1\n"},
        {"local t = '1.' .. string.rep('9', 1000)\n", "x = -t\n"},
        {"local t = '1.' .. string.rep('9', 1000)\n", "x = tonumber(t)\n"},
        {"local t = {[0.5] = 1} for i = 1, 90 do t = setmetatable({[0.5 + i] = 1}, {__index = t}) end\n", "x = t[0.5]\n"},
        {"local t = {k = 1} for i = 1, 90 do t = setmetatable({['k' .. i] = 1}, {__index = t}) end\n", "x = t.k\n"},
        {"local k = {} k[k] = 1 local t = table.create(4000, k)\n", "table.sort(t, next)\n"}};
    size_t i, k;
    char *row = (char *)malloc(1u << 17);
    CHECK(row != NULL, "memory for a long script");
    for (i = 0; row && i < sizeof kinds / sizeof *kinds; i++) {
        size_t len = (size_t)sprintf(row, "%son('map_start', function() local x\n", kinds[i][0]);
        for (k = 0; k < 4000; k++)
            len += (size_t)sprintf(row + len, "%s", kinds[i][1]);
        sprintf(row + len, "end)\n");
        clock_mod(row, 300, 0, 0);
        CHECK(running(0), "main chunk before a row of statements");
        if (fake_time(NX_EV_MAP_START, 1) >= 40000u || !log_has(0, "CPU budget exceeded")) {
            printf("kind %d: %s", (int)i, kinds[i][1]);
            CHECK(0, "a row of statements without a loop ends near the budget");
        }
        finish();
    }
    free(row);
}

static void test_unsupported(void)
{
    char *first, *second;
    run1("on('input', function() end)\non('input', function() end)\non('tick', function() end)\n"
         "on('map_start', function() player.give('item_a') world.raycast(vector.create(0, 0, 0), "
         "vector.create(1, 1, 1)) end)\n");
    G.in_map = 1;
    ev_simple(NX_EV_MAP_START);
    CHECK(running(0) && log_has(0, "warn: player.give is not supported on this game build"), "give");
    CHECK(log_has(0, "warn: world.raycast is not supported on this game build"), "raycast");
    CHECK(!log_has(0, "event tick"), "supported event");
    G.logs[0][G.loglen[0]] = 0;
    first = strstr(G.logs[0], "event input is not supported on this game build");
    second = first ? strstr(first + 1, "event input") : NULL;
    CHECK(first && !second, "unsupported event is named once");
    finish();

    run1("on('ui_draw', function()\n"
         "  local e = player.get()\n"
         "  assert(e.vel == nil and e.awake == nil and player.view() == nil)\n"
         "  assert(not e:hurt(1) and not e:kill() and not e:push(e.pos))\n"
         "  assert(ui.project(e.pos) == nil and world.raycast(e.pos,e.pos,e) == false)\n"
         "end)\n");
    G.in_map = 1;
    new_ent("player");
    ev_simple(NX_EV_UI_DRAW);
    ev_simple(NX_EV_UI_DRAW);
    CHECK(running(0) && !log_has(0, "error") && log_count(0, "is not supported") == 8,
          "missing game functions fail and warn once apiece");
    finish();
}

static void test_memory(void)
{
    run1("local b = buffer.create(1024 * 1024 * 1024)\n");
    CHECK(!running(0) && strcmp(reason(0), "memory cap, see memory_mb in mod.txt") == 0, "1 GiB allocation");
    finish();

    run1("local t = {} local s = string.rep('x', 100000)\n"
         "while true do t[#t + 1] = s .. #t end\n");
    CHECK(!running(0) && strcmp(reason(0), "memory cap, see memory_mb in mod.txt") == 0, "growth hits cap");
    finish();

    reset();
    add_file(0, "scripts/main.luau",
             "on('map_start', function()\n"
             "  local ok = pcall(buffer.create, 2^30)\n"
             "  store.set('after', true)\n"
             "  while true do pcall(function() end) end\n"
             "end)\n");
    start(1, NULL, 0);
    nx_luau_run_main(G.h);
    ev_simple(NX_EV_MAP_START);
    CHECK(!running(0) && strcmp(reason(0), "memory cap, see memory_mb in mod.txt") == 0, "pcall cannot hide memory cap");
    {
        unsigned char *buf;
        size_t len;
        nx_luau_store_export(G.h, 0, &buf, &len);
        CHECK(len == 8, "no API call after memory failure");
        free(buf);
    }
    finish();

    reset();
    {
        static const char fill[] = "t = {} for i = 1, 50 do t[i] = buffer.create(2^20) end\n";
        static const char more[] = "t = buffer.create(55 * 2^20)\n";
        unsigned mem[4] = {64, 64, 64, 64};
        int i;
        for (i = 0; i < 4; i++)
            add_file(i, "scripts/main.luau", i == 3 ? "x = 1\n" : i == 2 ? more : fill);
        start(4, mem, 0);
        nx_luau_run_main(G.h);
        CHECK(running(0) && running(1), "memory of all mods is counted by use");
        CHECK(!running(2) && strcmp(reason(2), "memory cap of all mods together, 128 MB") == 0,
              "third mod takes more than is left");
        CHECK(running(3), "a stopped mod gives its memory back");
        finish();
    }

    reset();
    {
        unsigned mem[3] = {64, 64, 64};
        add_file(0, "scripts/main.luau", "t = buffer.create(60 * 2^20)\n");
        add_file(1, "scripts/main.luau", "t = buffer.create(62 * 2^20)\n");
        add_file(2, "scripts/main.luau", "t = {} for i = 1, 8 do t[i] = buffer.create(2^20) end\n");
        start(3, mem, 0);
        nx_luau_run_main(G.h);
        CHECK(running(0) && running(2), "a small mod is not stopped for what others hold");
        CHECK(!running(1) && strcmp(reason(1), "memory cap of all mods together, 128 MB") == 0,
              "the mod that holds the most is stopped");
        CHECK(log_has(1, "holds 62 MB of the 128 MB"), "the log says who holds the memory");
        CHECK(nx_luau_mod_memory(G.h, 1) == 0, "its memory is free at once");
        finish();
    }
}

static void test_unknown_names(void)
{
    run1("on('map_start', function()\n"
         "  for i = 1, 3 do\n"
         "    assert(not world.spawn('brute', vector.create(0, 0, 0)))\n"
         "    assert(#world.find('brute') == 0)\n"
         "    assert(not player.give('shotgun'))\n"
         "    assert(player.inventory('unknown') == nil)\n"
         "    assert(not player.take('unknown', 1))\n"
         "    assert(not player.set_inventory('unknown', 0))\n"
         "    assert(not pcall(player.take, 'health', -1))\n"
         "    assert(not pcall(player.set_inventory, 'health', 1.5))\n"
         "    assert(not pcall(player.take, 'ammo_shell', 10000))\n"
         "    assert(not pcall(world.control, 1, 'open'))\n"
         "    assert(not world.pickup('unknown', vector.create(0, 0, 0)))\n"
         "    assert(not world.spawn('food_soda', vector.create(0, 0, 0)))\n"
         "    assert(not world.trigger('door'))\n"
         "    assert(not world.trigger('1-2'))\n"
         "    assert(not world.trigger('--3'))\n"
         "    assert(not world.trigger('-2147483649'))\n"
         "    assert(not world.trigger('2147483648'))\n"
         "    assert(not world.set_next_map('yard_nite'))\n"
         "  end\n"
         "  world.trigger('-2147483648') world.trigger('002147483647')\n"
         "  assert(#world.find('beast_brute') == 0)\n"
         "end)\n");
    G.in_map = 1;
    ev_simple(NX_EV_MAP_START);
    CHECK(running(0) && log_has(0, "world.spawn: \"brute\" is not a kind of thing"), "unknown spawn kind");
    CHECK(log_has(0, "world.find: \"brute\" is not a kind of thing"), "unknown find kind");
    CHECK(log_has(0, "world.spawn: \"food_soda\" is a pick-up"), "a pick-up is named as one");
    CHECK(!log_has(0, "beast_brute"), "a known kind that is not on the map is no mistake");
    CHECK(log_has(0, "world.trigger: \"door\" is not a tag"), "tag that is no number");
    CHECK(log_count(0, "world.trigger: \"1-2\"") == 1 && log_count(0, "world.trigger: \"--3\"") == 1,
          "misplaced minus signs in tags warned once");
    CHECK(log_has(0, "world.trigger: \"-2147483649\"") && log_has(0, "world.trigger: \"2147483648\"") &&
              !log_has(0, "world.trigger: \"-2147483648\"") && !log_has(0, "world.trigger: \"002147483647\""),
          "tag warnings respect the signed 32-bit range");
    CHECK(log_has(0, "world.set_next_map: \"yard_nite\" is not a map"), "unknown map");
    CHECK(log_count(0, "yard_nite") == 1, "one line for each name");
    finish();
    G.in_map = 0;
    run1("ui.message('too early') ui.message('too early')\n");
    CHECK(log_count(0, "ui.message shows nothing while no map is running") == 1, "message without a map");
    finish();
}

static void test_recursion(void)
{
    char *deep;
    size_t i, n;
    run1("local function f(n) return f(n + 1) + 1 end\n"
         "local ok, err = pcall(f, 1)\n"
         "assert(not ok)\n"
         "local t = setmetatable({}, {__index = function(t, k) return t[k] end})\n"
         "assert(not pcall(function() return t.x end))\n"
         "local function g(s) return (s:gsub('.', function(c) return g(c) end)) end\n"
         "assert(not pcall(g, 'ab'))\n"
         "local co\n"
         "local function nest(d) if d > 0 then return coroutine.wrap(nest)(d - 1) end return 0 end\n"
         "assert(not pcall(nest, 100000))\n");
    CHECK(running(0), "recursion caught");
    finish();

    n = 900;
    deep = (char *)malloc(n * 2 + 32);
    memcpy(deep, "local x = ", 10);
    for (i = 0; i < n; i++)
        deep[10 + i] = '(';
    deep[10 + n] = '1';
    for (i = 0; i < n; i++)
        deep[11 + n + i] = ')';
    deep[11 + 2 * n] = '\n';
    deep[12 + 2 * n] = 0;
    run1(deep);
    CHECK(running(0) || strcmp(reason(0), NX_LUAU_DAMAGED) == 0, "deep nesting no crash");
    finish();
    free(deep);

    n = 100000;
    deep = (char *)malloc(n * 2 + 32);
    memcpy(deep, "local x = ", 10);
    for (i = 0; i < n; i++)
        deep[10 + i] = '(';
    deep[10 + n] = '1';
    for (i = 0; i < n; i++)
        deep[11 + n + i] = ')';
    deep[11 + 2 * n] = '\n';
    deep[12 + 2 * n] = 0;
    run1(deep);
    CHECK(!running(0) && strcmp(reason(0), NX_LUAU_DAMAGED) == 0, "very deep nesting refused");
    finish();
    free(deep);
}

static void test_patterns(void)
{
    run1("assert(not pcall(string.find, string.rep('a', 4097), 'a'))\n"
         "assert(not pcall(string.match, 'a', string.rep('a', 257)))\n"
         "assert(not pcall(string.gsub, string.rep('a', 5000), 'a', 'b'))\n"
         "assert(not pcall(string.gmatch, string.rep('a', 5000), 'a'))\n"
         "assert(not pcall(function() return ('a'):rep(5000):find('a') end))\n"
         "assert(string.find(string.rep('a', 4096), 'a', 1, true) == 1)\n"
         "assert(string.match('key=value', '(%w+)=(%w+)') == 'key')\n"
         "local n = 0 for w in string.gmatch('a b c', '%a') do n = n + 1 end assert(n == 3)\n"
         "assert(select(2, string.gsub('aaa', 'a', 'b')) == 3)\n");
    CHECK(running(0), "pattern guards");
    finish();

    run1("string.find(string.rep('a', 4000), string.rep('a*', 60) .. 'b')\n");
    CHECK(!running(0) && strcmp(reason(0), "CPU budget") == 0, "catastrophic pattern stopped");
    finish();

    run1("assert(#string.rep('ab', 2^19) == 2^20)\n"
         "assert(not pcall(string.rep, 'x', 2^20 + 1))\n"
         "assert(not pcall(function() return ('x'):rep(2^21) end))\n"
         "assert(not pcall(string.rep, 'xy', 2^19 + 1))\n"
         "assert(not pcall(string.rep, 'x', 1e300))\n"
         "assert(string.rep('x', -5) == '' and string.rep('', 1e300) == '')\n"
         "assert(string.rep('ab', 3) == 'ababab')\n");
    CHECK(running(0), "string.rep guard");
    finish();
}

static void test_errors(void)
{
    int i;
    reset();
    G.use_fake_clock = 1;
    G.fake_now = 1000000;
    add_file(0, "scripts/main.luau", "on('map_start', function() error('boom') end)\n");
    add_file(1, "scripts/main.luau", "n = 0 on('map_start', function() n = n + 1 end)\n");
    start(2, NULL, 0);
    nx_luau_run_main(G.h);
    for (i = 0; i < 49; i++)
        ev_simple(NX_EV_MAP_START);
    CHECK(running(0), "49 errors keep the mod");
    G.fake_now += 11000000u;
    for (i = 0; i < 49; i++)
        ev_simple(NX_EV_MAP_START);
    CHECK(running(0), "errors spread over 10 s keep the mod");
    ev_simple(NX_EV_MAP_START);
    CHECK(!running(0) && strcmp(reason(0), "error rate") == 0, "50 errors in 10 s disable");
    CHECK(running(1), "other mod unaffected");
    CHECK(log_has(0, "boom") && log_has(0, "error in map_start handler"), "error logged with traceback");
    finish();

    run1("on('map_start', function() coroutine.yield() end)\n");
    ev_simple(NX_EV_MAP_START);
    CHECK(running(0) && log_has(0, "yield"), "yield in handler is an error");
    finish();
}

static void forget_ents(void)
{
    uint32_t i;
    for (i = 2; i < MAXENTS; i++)
        G.ents[i].gen = 0;
}

static int told(int i, const char *how)
{
    return i < G.ntold && !strncmp(G.told[i], how, strlen(how));
}

static void test_error_reports(void)
{
    nx_game_ent mine[NX_LUAU_LIVE_SPAWNS];
    telling = 1;
    run1("local x = 1\nlocal = 2\n");
    CHECK(G.ntold == 1 && told(0, "0 scripts/main.luau:2: "), "a script that does not compile is told with its line");
    CHECK(!running(0) && !strcmp(reason(0), NX_LUAU_MISTAKE), "its author reads that it has a mistake");
    finish();
    run1("local t\n\nt.x = 1\n");
    CHECK(G.ntold == 1 && told(0, "0 scripts/main.luau:3: "), "an error at the start is told with its line");
    finish();

    reset();
    add_file(1, "scripts/main.luau",
             "local far = require('far')\non('map_start', function() far.go() end)\non('map_end', function() error('plain', 0) end)\n");
    add_file(1, "scripts/far.luau", "return { go = function()\n    error('too far')\nend }\n");
    start(2, NULL, 0);
    nx_luau_run_main(G.h);
    CHECK(G.ntold == 1 && told(0, "0 cannot read file"), "a script that is not there is told");
    ev_simple(NX_EV_MAP_START);
    CHECK(G.ntold == 2 && told(1, "1 scripts/far.luau:2: too far\n"), "an error in a file of its own names that file");
    ev_simple(NX_EV_MAP_END);
    CHECK(G.ntold == 3 && told(2, "1 plain\nscripts/main.luau:3"), "an error without a place has it in the trace");
    finish();

    run1("on('map_start', function() while true do end end)\n");
    ev_simple(NX_EV_MAP_START);
    CHECK(G.ntold == 1 && strstr(G.told[0], "CPU budget exceeded"), "a handler that took too long is told as that");
    finish();

    reset();
    G.in_map = 1;
    new_ent("player");
    add_file(0, "scripts/main.luau", "for _ = 1, 3 do world.spawn('beast_brute', vector.create(0, 0, 0)) end\n");
    start(1, NULL, 0);
    nx_luau_run_main(G.h);
    CHECK(nx_luau_spawned(G.h, 0, mine, NX_LUAU_LIVE_SPAWNS) == 3 && mine[2].gen, "what a script has put into the map is listed");
    CHECK(nx_luau_spawned(G.h, 0, mine, 2) == 2 && !nx_luau_spawned(G.h, 1, mine, 2), "and no more than there is room for");
    forget_ents();
    CHECK(!nx_luau_spawned(G.h, 0, mine, NX_LUAU_LIVE_SPAWNS), "what is gone is not listed");
    finish();
    telling = 0;
}

static void test_require(void)
{
    reset();
    add_file(0, "scripts/main.luau",
             "local function bad(n) local ok = pcall(require, n) assert(not ok, n) end\n"
             "bad('../x') bad('/etc/passwd') bad('C:/x') bad('a/../../b') bad('con')\n"
             "bad('x\\\\..\\\\y') bad('') bad('a//b/') bad('zt/nope') bad('missing')\n"
             "bad('x:y') bad('\\\\\\\\server\\\\share') bad(string.rep('a', 300))\n"
             "assert(require('zt/world') == world and require('zt/net') == net)\n"
             "assert(require('zt/light') == light and type(light.set) == 'function')\n"
             "assert(not pcall(light.set, 'ball', 101) and not pcall(light.set, 'ball', 1, 255))\n"
             "assert(type(require('zt/sync')) == 'table')\n"
             "local m = require('util/maths')\n"
             "assert(m.add(2, 3) == 5)\n"
             "assert(require('UTIL/maths') == m)\n"
             "assert(loads == 1)\n"
             "assert(require('nothing') == true)\n"
             "assert(not pcall(require, 'cyc_a'))\n"
             "assert(not pcall(require, 'broken'))\n"
             "assert(not pcall(require, 'broken'))\n");
    add_file(0, "scripts/util/maths.luau",
             "loads = (loads or 0) + 1\nreturn { add = function(a, b) return a + b end }\n");
    add_file(0, "scripts/nothing.luau", "local x = 1\n");
    add_file(0, "scripts/cyc_a.luau", "return require('cyc_b')\n");
    add_file(0, "scripts/cyc_b.luau", "return require('cyc_a')\n");
    add_file(0, "scripts/broken.luau", "error('module failed')\n");
    add_file(1, "scripts/main.luau", "local ok = pcall(require, 'util/maths') assert(not ok)\n");
    start(2, NULL, 0);
    nx_luau_run_main(G.h);
    CHECK(running(0), "require rules");
    CHECK(running(1), "require reads only own mod");
    finish();

    reset();
    add_file(0, "scripts/main.luau",
             "for _, name in {'nowhere', 'faulty'} do\n"
             "  local _, first = pcall(require, name)\n"
             "  local _, again = pcall(require, name)\n"
             "  assert(first == again and not string.find(again, 'cycle'), again)\n"
             "end\n"
             "local n = 0\n"
             "for i = 1, 100 do local _, e = pcall(require, 'heavy') "
             "if string.find(e, 'heavy failed') then n = n + 1 end end\n"
             "assert(n == 7, n)\n");
    add_file(0, "scripts/faulty.luau", "syntax error here (\n");
    {
        static char heavy[NX_LUAU_SOURCE_MAX + 2];
        memset(heavy, ' ', sizeof heavy - 1);
        memcpy(heavy, "error('heavy failed')\n", 22);
        add_file_n(0, "scripts/heavy.luau", heavy, NX_LUAU_SOURCE_MAX);
        add_file_n(1, "scripts/main.luau", heavy, NX_LUAU_SOURCE_MAX + 1);
        start(2, NULL, 0);
        nx_luau_run_main(G.h);
        CHECK(running(0), "a failed module is named and not compiled without end");
        CHECK(!running(1) && log_has(1, "cannot read file"), "source over the limit refused");
    }
    finish();
}

static uint32_t name_hash(int kind, const char *s, size_t len)
{
    uint32_t h = kind == 0 ? 2166136261u : (uint32_t)len;
    size_t i;
    for (i = 0; i < len; i++)
        if (kind == 0)
            h = (h ^ (uint8_t)s[i]) * 16777619u;
        else
            h ^= (h << 5) + (h >> 2) + (uint8_t)s[len - 1 - i];
    return h;
}

static uint32_t number_hash(double d)
{
    const uint32_t m = 0x5bd1e995u;
    uint64_t v;
    uint32_t a, b;
    memcpy(&v, &d, sizeof v);
    a = (uint32_t)v;
    b = (uint32_t)(v >> 32) ^ 2u * m;
    a = (a ^ b >> 18) * m;
    b = (b ^ a >> 22) * m;
    a = (a ^ b >> 17) * m;
    return (b ^ a >> 19) * m;
}

static size_t many_words(char *out, int kind)
{
    size_t len = (size_t)sprintf(out, "return{"), n = 0;
    uint32_t i, k, h;
    for (i = 0; n < 32000; i++) {
        char word[8] = "_aaaaaa";
        if (kind == 2)
            sprintf(word, "%u", 1000000u + i);
        else
            for (h = i, k = 1; k < 7; k++, h /= 26u)
                word[k] = (char)('a' + h % 26u);
        h = kind == 2 ? number_hash(1000000.0 + i) : name_hash(kind, word, 7);
        if (kind == 1 ? (h & 2047u) == 291u : kind == 3 || (h * UINT64_C(11400714819323198485)) >> 47 < 1500u) {
            len += (size_t)sprintf(out + len, "%s,", word);
            n++;
        }
    }
    return len + (size_t)sprintf(out + len, "}");
}

static void test_alike_words(void)
{
    char *text = (char *)malloc(NX_LUAU_SOURCE_MAX + 1);
    int kind;
    CHECK(text != NULL, "memory for a long script");
    for (kind = 0; text && kind < 4; kind++) {
        reset();
        add_file_n(0, "scripts/main.luau", text, many_words(text, kind));
        start(1, NULL, 0);
        nx_luau_run_main(G.h);
        if (kind == 1 || kind == 3)
            CHECK(running(0), "a script with many names runs");
        else
            CHECK(!running(0) && log_has(0, NX_LUAU_ALIKE), "words chosen to share a hash are refused");
        finish();
    }
    free(text);
}

static uint32_t inverse(uint32_t odd)
{
    uint32_t x = odd;
    int i;
    for (i = 0; i < 4; i++)
        x *= 2u - odd * x;
    return x;
}

static void alike_word(char *out, size_t cap, uint32_t *seed)
{
    static const char letters[] = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_0123456789";
    char s[16];
    size_t len = 10 + *seed % 5, i;
    uint32_t a, b, c;
    for (;;) {
        for (i = 3; i < len; i++)
            s[i] = letters[(*seed = *seed * 1664525u + 1013904223u) >> 16 & 63 ? (*seed >> 16 & 63) - 1 : 0];
        for (a = 0; a < 63; a++)
            for (b = 0; b < 63; b++) {
                uint32_t h = (uint32_t)len;
                s[2] = letters[a];
                s[1] = letters[b];
                for (i = len; i > 1; i--)
                    h ^= (h << 5) + (h >> 2) + (uint8_t)s[i - 1];
                c = ((h ^ 77u) - (h << 5) - (h >> 2)) & 255u;
                if (c && c < 128 && strchr(letters, (int)c)) {
                    s[0] = (char)c;
                    if ((name_hash(1, s, len) & 0x3FFFu) == 77u) {
                        snprintf(out, cap, "%.*s", (int)len, s);
                        return;
                    }
                }
            }
    }
}

static void alike_number(char *out, size_t cap, uint32_t *seed)
{
    const uint32_t back = inverse(0x5bd1e995u);
    for (;;) {
        uint32_t a = *seed = *seed * 1664525u + 1013904223u, b = (a >> 3) << 17;
        uint64_t v;
        double d, again;
        b = b * back ^ a >> 19;
        a = a * back ^ b >> 17;
        b = b * back ^ a >> 22;
        a = a * back ^ b >> 18;
        v = (uint64_t)b << 32 | a;
        memcpy(&d, &v, sizeof d);
        if (b >> 31 || !(fabs(d) < 1.7e308))
            continue;
        snprintf(out, cap, "%.17g", d);
        again = strtod(out, NULL);
        if (again == d)
            return;
    }
}

static void alike_vector(char *out, size_t cap, uint32_t *seed)
{
    for (;;) {
        uint32_t x = *seed = *seed * 1664525u + 1013904223u, y = (x ^ x >> 17) * 73856093u * inverse(19349663u);
        float a, b;
        y ^= y >> 17;
        memcpy(&a, &x, sizeof a);
        memcpy(&b, &y, sizeof b);
        if (isfinite(a) && isfinite(b)) {
            snprintf(out, cap, "%.9g %.9g", (double)a, (double)b);
            return;
        }
    }
}

static double alike_keys(void (*word)(char *, size_t, uint32_t *), const char *key, int plain)
{
    static char words[2][NX_LUAU_SOURCE_MAX];
    char script[65536];
    size_t len;
    uint32_t seed = 88172645u;
    clock_t before;
    int i, k;
    reset();
    G.use_fake_clock = 1;
    for (i = 0; i < 2; i++) {
        len = (size_t)sprintf(words[i], "return '");
        for (k = 0; k < 5000; k++) {
            char one[64];
            if (plain)
                snprintf(one, sizeof one, "%u.5 %u", seed = seed * 1664525u + 1013904223u, (unsigned)k);
            else
                word(one, sizeof one, &seed);
            len += (size_t)sprintf(words[i] + len, "%s%s", k ? "," : "", one);
        }
        sprintf(words[i] + len, "'");
        add_file(0, i ? "scripts/b.luau" : "scripts/a.luau", words[i]);
    }
    len = (size_t)sprintf(script,
                          "local t, first, count = {}, nil, 0\n"
                          "local function key(w) %s end\n"
                          "for _, name in {'a', 'b'} do for _, w in string.split(require(name)) do\n"
                          "  local k = key(w) if k and not t[k] then t[k] = true first = first or k count += 1 end\n"
                          "end end\n"
                          "assert(count >= 9000, count)\n"
                          "local head, tail = string.sub(tostring(first), 1, 4), string.sub(tostring(first), 5)\n"
                          "on('map_start', function() local x\n",
                          key);
    for (i = 0; i < 2000; i++)
        len += (size_t)sprintf(script + len, "x = t[first] x = head .. tail\n");
    sprintf(script + len, "assert(x == tostring(first)) store.set('done', true) end)\n");
    add_file(0, "scripts/main.luau", script);
    before = clock();
    start(1, NULL, 0);
    nx_luau_run_main(G.h);
    ev_simple(NX_EV_MAP_START);
    CHECK(running(0) && !log_has(0, "error"), "a script with many keys runs");
    finish();
    return (double)(clock() - before) / CLOCKS_PER_SEC;
}

static void test_alike_keys(void)
{
    static const struct {
        void (*word)(char *, size_t, uint32_t *);
        const char *key;
    } kinds[] = {{alike_word, "return w"},
                 {alike_number, "return tonumber(string.split(w, ' ')[1])"},
                 {alike_vector, "local p = string.split(w, ' ') return vector.create(tonumber(p[1]), tonumber(p[2]), 0)"}};
    size_t i;
    for (i = 0; i < sizeof kinds / sizeof *kinds; i++) {
        double plain = alike_keys(kinds[i].word, kinds[i].key, 1), alike = alike_keys(kinds[i].word, kinds[i].key, 0);
        printf("keys of kind %d: %.0f ms, chosen to share a hash: %.0f ms\n", (int)i, plain * 1000, alike * 1000);
        CHECK(alike < plain * 4 + 0.05, "keys chosen to share a hash cost no more than others");
    }
}

static void test_library_calls(void)
{
    static const char *const slow[] = {
        "local a, t = string.rep('x', 2^20), {}\n"
        "local y, z = a .. a .. 'y', a .. a .. 'z'\n"
        "for i = 1, 400 do t[i] = i % 2 == 0 and y or z end\n"
        "on('map_start', function() table.sort(t) end)\n",
        "local a = string.rep('x', 2^20)\n"
        "local b, c = a .. 'y', a .. 'z'\n"
        "on('map_start', function() while b < c do end end)\n",
        "on('map_start', function() table.move({}, 1, 2^31 - 2, 1, {}) end)\n",
        "local t = table.create(1500000, 0)\n"
        "on('map_start', function() table.sort(t) end)\n",
        "local s = string.rep('x', 2^20) s = s .. s .. s\n"
        "on('map_start', function() string.split(s, string.rep('x', 256)) end)\n",
    };
    static const char *const lines[] = {"sub(s, 1, n)\n", "a = s .. b\n"};
    size_t i, k;
    char *row = (char *)malloc(1u << 17);
    CHECK(row != NULL, "memory for a long script");
    for (i = 0; row && i < sizeof lines / sizeof *lines; i++) {
        size_t len = (size_t)sprintf(row, "local a, b, n, sub = '', 'yz', 2^20 - 1, string.sub\n"
                                          "local s = string.rep('x', 2^20) local t = sub(s, 1, n)\n"
                                          "on('map_start', function()\n");
        for (k = 0; k < 4000; k++)
            len += (size_t)sprintf(row + len, "%s", lines[i]);
        sprintf(row + len, "end)\n");
        clock_mod(row, 5, 0, 0);
        CHECK(running(0), "main chunk of a mod with long strings");
        CHECK(fake_time(NX_EV_MAP_START, 1) < 40000u, "calls in a row end near the budget");
        CHECK(running(0) && log_has(0, "CPU budget exceeded"), "calls in a row are a strike");
        finish();
    }
    free(row);
    for (i = 0; i < sizeof slow / sizeof *slow; i++) {
        clock_mod(slow[i], 5, 0, 0);
        CHECK(running(0), "main chunk of a slow mod");
        CHECK(fake_time(NX_EV_MAP_START, 1) < 40000u, "a slow library call ends near its budget");
        CHECK(running(0) && log_has(0, "CPU budget exceeded"), "a slow library call is a strike");
        fake_time(NX_EV_MAP_START, 2);
        CHECK(!running(0) && strcmp(reason(0), "CPU budget") == 0, "three slow calls stop the mod");
        finish();
    }

    run1("assert(not pcall(string.split, 'abc', string.rep('b', 257)))\n"
         "local p = string.split('a,b,,c', ',') assert(#p == 4 and p[3] == '' and p[4] == 'c')\n"
         "assert(#string.split('abc', '') == 3 and #string.split('a, b', ', ') == 2)\n"
         "assert(tonumber(string.rep('1', 1024)) == nil and tonumber(string.rep('1', 1024), 2) == nil)\n"
         "assert(tonumber(string.rep('0', 1000) .. '7') == 7 and tonumber(' 0x10 ') == 16)\n"
         "assert(tonumber('ff', 16) == 255 and '12' + 1 == 13 and tonumber({}) == nil)\n"
         "assert(not pcall(function() return string.rep('1', 2000) + 1 end))\n"
         "local t = {5, 3, 9} table.sort(t) assert(t[1] == 3 and t[3] == 9)\n"
         "table.sort(t, function(a, b) return a > b end) assert(t[1] == 9 and t[3] == 3)\n"
         "local w = {'b', 'a', 'ab', 'a\\0b', ''} table.sort(w)\n"
         "assert(table.concat(w, '|') == '|a|a\\0b|ab|b')\n"
         "table.insert(t, 1, 7) assert(t[1] == 7 and table.remove(t, 1) == 7 and #t == 3)\n"
         "table.move(t, 1, 3, 2) assert(t[2] == 9 and #t == 4 and table.find(t, 5) == 3)\n"
         "assert(('aB'):upper() == 'AB' and utf8.len('ab') == 2)\n");
    CHECK(running(0), "checked library functions work as before");
    finish();
}

static void draw_wait(void *ctx, float x, float y, float w, float h, uint32_t colour)
{
    g_ui_text(ctx, x, y, "", 0, w + h, colour, 0);
}

static int image_wait(void *ctx, int mod, const char *path, float x, float y, float w, float h)
{
    (void)path;
    draw_wait(ctx, x, y, w, h, (uint32_t)mod);
    return 1;
}

static void test_game_waits(void)
{
    clock_mod("on('ui_draw',function() ui.text(0,0,'x') ui.rect(0,0,1,1,255) "
              "ui.image('a.png',0,0,1,1) ui.project(vector.create(0,0,-1)) end)", 1, 0, 0);
    G.h->game.ui_rect = draw_wait;
    G.h->game.ui_image = image_wait;
    G.h->game.ui_project = g_project;
    G.draw_cost = 110000;
    for (int i = 0; i < 60; i++) {
        G.fake_now += 16000;
        ev_simple(NX_EV_UI_DRAW);
    }
    CHECK(running(0) && G.draws == 180 && G.h->accounts[NX_HELD].us < 1000 &&
          !G.h->accounts[NX_FROZEN].us, "drawing waits do not count against the HUD");
    CHECK(G.h->busy >= NX_LUAU_HELD_US / 2, "drawing still counts for shared messages");
    finish();

    for (int busy = 0; busy <= 1; busy++) {
        clock_mod("on('ui_draw',function() for i=1,8 do assets.read_text('ui/story.txt') end end)", 1, 0, 0);
        add_file(0, "ui/story.txt", "hello");
        G.busy = busy;
        G.game_cost = 900000;
        ev_simple(NX_EV_UI_DRAW);
        CHECK(!running(0) && G.file_reads == 6, "six slow reads stop the mod whether waiting or computing");
        finish();
    }

    reset();
    G.use_fake_clock = 1;
    G.fake_step = 10;
    add_file(0, "scripts/main.luau", "on('ui_draw',function() assets.read_text('ui/story.txt') end)");
    add_file(0, "ui/story.txt", "hello");
    for (int i = 1; i < 3; i++)
        add_file(i, "scripts/main.luau", "net.define('x',{n='u8'}) net.on('x',function() for i=1,230 do end end)");
    start(3, NULL, 6);
    nx_luau_run_main(G.h);
    G.game_cost = 40000;
    for (int i = 0; i < 120; i++) {
        G.fake_now += 16000;
        ev_simple(NX_EV_UI_DRAW);
        nx_luau_net_frame(G.h);
    }
    nx_net_value v = {.type = NX_NET_U8};
    CHECK(nx_luau_net_ready(G.h, 1) && nx_luau_net_deliver(G.h, 1, 0, 2, &v, 1) && !nx_luau_net_ready(G.h, 2),
          "other players still share the message budget while the game waits");
    finish();
}

static uint64_t stepped(void *ctx)
{
    (void)ctx;
    return G.fake_ran / G.quantum * G.quantum;
}

static uint64_t interrupted(void *ctx)
{
    (void)ctx;
    G.fake_now += 10;
    G.fake_ran += 10;
    if (G.h->cur && G.h->cur->in_call) {
        G.reads++;
        if (G.quantum && G.reads == 3)
            G.fake_now += 16000;
        if (G.reads == G.pause_at) {
            G.fake_now += G.fake_stall;
            G.fake_ran += G.busy ? G.fake_stall : 0;
        }
    }
    return G.fake_now;
}

static void test_interruptions(void)
{
    for (int mods = 1; mods <= 2; mods++) {
        reset();
        G.use_fake_clock = 1;
        for (int i = 0; i < mods; i++)
            add_file(i, "scripts/main.luau", "on('ui_draw',function() for i=1,505 do end end)");
        start(mods, NULL, 0);
        nx_luau_run_main(G.h);
        G.h->clock_us = interrupted;
        G.pause_at = 500 * mods;
        for (int i = 0; i < 100; i++) {
            G.reads = 0;
            G.fake_now += 16000;
            G.fake_stall = i % 2 ? 11000 : 100000;
            uint64_t before = G.fake_ran;
            ev_simple(NX_EV_UI_DRAW);
            CHECK(G.h->accounts[NX_HELD].us <= G.fake_ran - before, "work before a pause counts only once");
        }
        CHECK(running(0) && running(mods - 1), "pauses do not stop either HUD");
        finish();
    }
    const unsigned steps[] = {10000, 15625, 16000};
    for (size_t k = 0; k < sizeof steps / sizeof steps[0]; k++) {
        clock_mod("on('tick',function() for i=1,15 do end log.info('finished') end)", 0, 0, 0);
        G.quantum = steps[k];
        G.h->clock_us = interrupted;
        G.h->thread_us = stepped;
        G.pause_at = 6;
        G.fake_stall = 30000;
        for (unsigned i = 0; i < 3; i++) {
            G.fake_now += 50000;
            G.fake_ran = (101 + i) * G.quantum - 60;
            G.reads = 0;
            nx_luau_tick_begin(G.h, 0.016);
            nx_luau_tick_end(G.h);
        }
        CHECK(running(0) && log_count(0, "finished") == 3, "one step of a coarse clock is not a slow script");
        G.busy = 1;
        G.fake_stall = NX_LUAU_FREEZE_US;
        G.fake_now += 50000;
        G.reads = 0;
        nx_luau_tick_begin(G.h, 0.016);
        nx_luau_tick_end(G.h);
        CHECK(!running(0), "a real half second freeze stops immediately on a coarse clock");
        finish();
    }
}

static void test_slow_work(void)
{
    int i;
    clock_mod("on('map_start', function() log.info(string.rep('\\n', 2^20)) end)\n", 0, 0, 0);
    ev_simple(NX_EV_MAP_START);
    CHECK(log_has(0, "log limit reached"), "a long text fills the log");
    G.loglen[0] = 0;
    ev_simple(NX_EV_MAP_START);
    CHECK(G.loglen[0] == 0, "a full log takes nothing");
    finish();

    clock_mod("on('tick', function() player.get() end)", 0, 0, 0);
    G.in_map = 1;
    G.game_cost = 900000;
    for (i = 0; i < 60 && running(0); i++) {
        G.fake_now += 1000000;
        nx_luau_tick_begin(G.h, 0.016);
        nx_luau_tick_end(G.h);
    }
    CHECK(running(0), "a mod that has less than half of the time stays");
    for (i = 0; i < 20 && running(0); i++) {
        G.fake_now += 16000;
        nx_luau_tick_begin(G.h, 0.016);
        nx_luau_tick_end(G.h);
    }
    CHECK(!running(0) && log_has(0, "waiting for this script"),
          "a mod that holds up the game is stopped whatever the reason");
    finish();
}

static int frames_of(const char *src, int nmods, uint64_t cost, uint64_t between, int most)
{
    int i;
    reset();
    G.use_fake_clock = 1;
    for (i = 0; i < nmods; i++)
        add_file(i, "scripts/main.luau", src);
    add_file(nmods, "scripts/main.luau", "on('ui_draw', function() local p = player.get() end)\n");
    start(nmods + 1, NULL, 0);
    nx_luau_run_main(G.h);
    G.in_map = 1;
    G.game_cost = cost;
    for (i = 0; i < most; i++) {
        int left = 0, k;
        for (k = 0; k < nmods; k++)
            left += running(k);
        if (!left)
            break;
        ev_simple(NX_EV_UI_DRAW);
        G.fake_now += between;
    }
    CHECK(running(nmods), "a small script beside slow ones is never the one that is stopped");
    return i;
}

static void test_slow_together(void)
{
    static const char busy[] = "on('ui_draw', function() for i = 1, 1000 do local p = player.get() end end)\n";
    CHECK(frames_of(busy, 3, 2000, 16000, 40) < 10, "scripts that take turns in holding up the game are stopped");
    CHECK(log_has(0, "waiting for") || log_has(1, "waiting for"), "and the log says why");
    finish();
    CHECK(frames_of(busy, 1, 2000, 3400000, 40) < 6, "so is one that makes the game stand still now and then");
    CHECK(log_has(0, "stand still"), "and the log says that too");
    finish();
    CHECK(frames_of(busy, 2, 90, 100000, 2000) == 2000, "two that hold up the game together lose the slower one");
    CHECK(running(0) != running(1), "and only that one");
    finish();
    CHECK(frames_of(busy, 3, 4, 16000, 5000) == 5000 && !log_has(0, "waiting for"), "scripts that fit in stay");
    finish();
}

static void test_many_handlers(void)
{
    uint64_t before;
    clock_mod("n = 0\nfor i = 1, 500 do on('ui_draw', function() n = n + 1 store.set('n', n)\n"
              "for j = 1, 100 do end end) end\n",
              10, 0, 0);
    before = fake_time(NX_EV_UI_DRAW, 1);
    CHECK(before >= 10000u && before < 40000u, "all handlers of a mod share one budget per frame");
    fake_time(NX_EV_UI_DRAW, 2);
    CHECK(!running(0) && strcmp(reason(0), "CPU budget") == 0, "three such frames stop the mod");
    finish();

    clock_mod("on('ui_draw', function() for j = 1, 1000 do end end)\n", 10, 0, 0);
    fake_time(NX_EV_UI_DRAW, 20);
    CHECK(running(0) && !log_has(0, "CPU budget"), "every frame has its own budget");
    finish();
}

static void test_split_freeze(void)
{
    static const char split[] = "for i = 1, 40 do on('ui_draw', function() for j = 1, 10 do local p = player.get() end end) end\n";
    CHECK(frames_of(split, 1, 5000, 3400000, 40) < 6, "a freeze that is split over many handlers counts as one");
    CHECK(log_has(0, "stand still"), "and the log says so");
    finish();
    CHECK(frames_of(split, 4, 1200, 3400000, 80) < 60, "so does one that is split over several mods");
    finish();
    CHECK(frames_of(split, 1, 200, 3400000, 200) == 200 && !log_has(0, "stand still"), "80 ms now and then are no freeze");
    finish();
}

static void test_stopped_share(void)
{
    int i;
    reset();
    G.use_fake_clock = 1;
    add_file(0, "scripts/main.luau",
             "local k = 0\non('ui_draw', function() k += 1 for _ = 1, 900 do local p = player.get() end end)\n"
             "for _ = 1, 50 do on('ui_draw', function() if k == 3 then error('done') end end) end\n");
    add_file(1, "scripts/main.luau",
             "local k = 0\non('ui_draw', function() k += 1 if k == 1 then for _ = 1, 1600 do local p = player.get() end end\n"
             "if k == 3 then for _ = 1, 800 do local p = player.get() end end end)\n");
    for (i = 2; i < 5; i++)
        add_file(i, "scripts/main.luau", "on('ui_draw', function() local p = player.get() end)\n");
    start(5, NULL, 0);
    nx_luau_run_main(G.h);
    G.in_map = 1;
    G.game_cost = 1000;
    for (i = 0; i < 6; i++) {
        ev_simple(NX_EV_UI_DRAW);
        G.fake_now += 1000;
    }
    CHECK(!running(0) && strcmp(reason(0), "error rate") == 0, "a slow script is stopped for its errors");
    CHECK(running(1) && running(2) && running(3) && running(4), "and nobody else pays for the time it took");
    finish();
}

static void test_events_of_mods(void)
{
    int i;
    reset();
    G.use_fake_clock = 1;
    add_file(0, "scripts/main.luau",
             "on('tick', function() for i = 1, 16 do world.spawn('beast_brute', vector.create(0, 0, 0)) end end)\n");
    add_file(1, "scripts/main.luau", "on('spawn', function() for i = 1, 15 do end end)\n");
    add_file(2, "scripts/main.luau", "on('spawn', function() error('odd monster') end)\n");
    start(3, NULL, 0);
    nx_luau_run_main(G.h);
    G.alone = G.in_map = G.dispatch_spawn = 1;
    G.fake_step = 20;
    for (i = 0; i < 600; i++) {
        nx_luau_tick_begin(G.h, 0.016);
        nx_luau_tick_end(G.h);
        G.fake_now += 14000;
        forget_ents();
    }
    CHECK(G.spawns == 600 * 16 && running(0), "a mod may spawn without end");
    CHECK(running(1) && !log_has(1, "exceeded"), "what one mod sets off is no strike for another");
    CHECK(running(2) && log_has(2, "only some are listed"), "nor are the errors in it");
    G.fake_step = 100;
    for (i = 0; i < 4000 && running(0); i++) {
        nx_luau_tick_begin(G.h, 0.016);
        nx_luau_tick_end(G.h);
        forget_ents();
    }
    CHECK(!running(0) && running(1), "and the one that sets it off pays for the time it takes");
    finish();
}

static void test_give(void)
{
    int i;
    reset();
    G.in_map = 1;
    add_file(0, "scripts/main.luau",
             "on('tick', function()\n"
             " assert(player.set_inventory('ammo_shell', 9))\n"
             " assert(player.take('ammo_shell', 2) and player.inventory('ammo_shell') == 7)\n"
             " local item = world.pickup('ammo_shell', vector.create(1, 2, 3))\n"
             " assert(item and world.control(item, 'stop') and not world.control(item, 'bogus'))\n"
             " log.info('supplies checked')\nend)\n");
    start(1, NULL, 0);
    nx_luau_run_main(G.h);
    nx_luau_tick_begin(G.h, 0.016);
    nx_luau_tick_end(G.h);
    CHECK(running(0) && G.spawns == 1 && log_has(0, "supplies checked"), "rule controls and inventory");
    finish();
    reset();
    G.in_map = G.gives = 1;
    add_file(0, "scripts/main.luau",
             "on('tick', function() local n = 0\nfor _ = 1, 10 do world.spawn('beast_brute', vector.create(0, 0, 0)) end\n"
             "for _ = 1, 400 do if player.give('item_healthkit') then n += 1 end end\nlog.info('gave ' .. n) end)\n");
    start(1, NULL, 0);
    nx_luau_run_main(G.h);
    nx_luau_tick_begin(G.h, 0.016);
    nx_luau_tick_end(G.h);
    CHECK(G.spawns == NX_LUAU_SPAWNS && log_has(0, "gave 6"), "player.give and world.spawn share the limit of a tick");
    for (i = 0; i < 30; i++) {
        nx_luau_tick_begin(G.h, 0.016);
        nx_luau_tick_end(G.h);
    }
    CHECK(G.spawns == NX_LUAU_LIVE_SPAWNS && log_has(0, "live spawned entity limit"), "and the limit of what may lie around");
    forget_ents();
    nx_luau_tick_begin(G.h, 0.016);
    nx_luau_tick_end(G.h);
    CHECK(running(0) && G.spawns == NX_LUAU_LIVE_SPAWNS + NX_LUAU_SPAWNS, "what the player took makes room");
    finish();

    reset();
    G.in_map = 1;
    for (i = 0; i < 4; i++)
        add_file(i, "scripts/main.luau",
                 "on('tick', function() for _ = 1, 16 do world.spawn('beast_brute', vector.create(0, 0, 0)) end end)\n");
    start(4, NULL, 0);
    nx_luau_run_main(G.h);
    for (i = 0; i < 30; i++) {
        nx_luau_tick_begin(G.h, 0.016);
        nx_luau_tick_end(G.h);
    }
    CHECK(G.spawns == NX_LUAU_LIVE_SPAWNS_ALL && log_has(3, "all mods together"), "all mods share a limit too");
    finish();
}

static void test_entities(void)
{
    uint32_t idx;
    nx_luau_event ev;
    reset();
    G.in_map = 1;
    add_file(0, "scripts/main.luau",
             "on('spawn', function(e)\n"
             "  held = e\n"
             "  assert(typeof(e) == 'Entity' and type(e) == 'userdata')\n"
             "  assert(e.kind == 'beast_brute' and e.alive == true and e.hp == 50)\n"
             "  assert(e.id == " "3" ")\n"
             "  assert(tostring(e) == 'Entity(beast_brute#3)')\n"
             "  assert(getmetatable(e) == 'locked')\n"
             "  assert(not pcall(setmetatable, e, {}))\n"
             "  assert(not pcall(function() e.kind = 'x' end))\n"
             "  assert(not pcall(function() e.foo = 1 end))\n"
             "  assert(e.foo == nil)\n"
             "  assert(e:set_pos(vector.create(5000, 1, 2)) == true)\n"
             "  assert(e.pos == vector.create(1000, 1, 2))\n"
             "  assert(not pcall(e.set_pos, e, vector.create(0/0, 1, 2)))\n"
             "  assert(not pcall(e.set_hp, e, math.huge))\n"
             "  assert(e:set_hp(500) == true and e.hp == 100)\n"
             "  local again = world.find('beast_brute')[1]\n"
             "  assert(again == e and rawequal(again, e) == false)\n"
             "  store.set('spawn_ok', true)\n"
             "end)\n"
             "on('map_end', function()\n"
             "  assert(held.alive == false and held.kind == nil and held.pos == nil)\n"
             "  assert(held:set_hp(1) == false)\n"
             "  assert(tostring(held) == 'Entity(stale#3)')\n"
             "  local now = world.find('*')[1]\n"
             "  assert(now ~= held and now.kind == 'item_healthkit')\n"
             "  store.set('stale_ok', true)\n"
             "end)\n");
    start(1, NULL, 0);
    nx_luau_run_main(G.h);
    new_ent("player");
    new_ent("door");
    idx = new_ent("beast_brute");
    memset(&ev, 0, sizeof ev);
    ev.kind = NX_EV_SPAWN;
    ev.ent.index = idx;
    ev.ent.gen = G.ents[idx].gen;
    nx_luau_dispatch(G.h, &ev, NULL);
    G.ents[1].gen = 0;
    G.ents[2].gen = 0;
    G.ents[idx].gen = 0;
    new_ent("item_healthkit");
    ev_simple(NX_EV_MAP_END);
    {
        unsigned char *buf;
        size_t len;
        nx_luau_store_export(G.h, 0, &buf, &len);
        CHECK(len > 8 && buf[4] == 2, "entity checks ran");
        free(buf);
    }
    CHECK(running(0), "entity handle rules");
    finish();
}

static void start_map(const char *first, const char *second)
{
    reset();
    G.extended = G.use_fake_clock = G.alone = 1;
    add_file(0, "scripts/main.luau", first);
    if (second)
        add_file(1, "scripts/main.luau", second);
    start(second ? 2 : 1, NULL, 0);
    nx_luau_run_main(G.h);
    CHECK(running(0) && (!second || running(1)), "scripts started");
    G.in_map = 1;
    new_ent("player");
    new_ent("beast_brute");
    new_ent("door");
}

static void test_map_reads(void)
{
    start_map(
        "assert(not pcall(world.secrets))\n"
        "local starts, held = 0, nil\n"
        "on('map_start', function(map, loaded)\n"
        "  assert(map == 'custom/map_m1__start' and loaded == (starts > 0))\n"
        "  starts += 1\n"
        "  local found, total = world.secrets()\n"
        "  assert(found == 2 and total == 5)\n"
        "  local list = world.find('beast_*')\n"
        "  assert(#list == 1 and list[1].hp == 50 and list[1].hp_max == 100)\n"
        "  held = list[1]\n"
        "  assert(not pcall(function() held.hp_max = 20 end))\n"
        "  assert(world.find('door')[1].hp_max == nil and #world.find('missing*') == 0)\n"
        "  assert(not pcall(world.find,'be*st') and not pcall(world.find,'**'))\n"
        "  assert(not pcall(world.find,string.rep('a',64)..'*'))\n"
        "  print('started')\n"
        "end)\n"
        "on('ui_draw', function() assert(ui.aspect() == 16/9 and held.hp_max == nil) print('wide') end)\n"
        "on('tick', function()\n"
        "  for i = 1, 2000 do assert(ui.aspect()) end\n"
        "  assert(ui.aspect() == nil and world.secrets() == nil and world.find('*') == nil)\n"
        "end)\n"
        "on('pickup_taken', function(p, kind, pos)\n"
        "  assert(p == player.get() and kind == 'ammo_shell' and pos == vector.create(4,5,6))\n"
        "  print('got shells') return false\n"
        "end)\n"
        "on('pickup_taken', function() print('still heard') end)\n", NULL);
    ev_simple(NX_EV_MAP_START);
    nx_luau_event load = {.kind = NX_EV_MAP_START, .str = "custom/map_m1__start", .flag = 1};
    nx_luau_dispatch(G.h, &load, NULL);
    ++G.ents[2].gen;
    ev_simple(NX_EV_UI_DRAW);
    nx_luau_event take = {.kind = NX_EV_PICKUP_TAKEN, .str = "ammo_shell", .ent = {1, 1}, .pos = {4, 5, 6}};
    G.alone = 0;
    for (int i = 0; i < 2; ++i) {
        G.joined = i;
        CHECK(!nx_luau_dispatch(G.h, &take, NULL), "a taken pickup cannot be cancelled");
    }
    nx_luau_tick_begin(G.h, 0.016);
    nx_luau_tick_end(G.h);
    CHECK(log_has(0, "API call limit"), "new reads use the same per-tick call limit");
    CHECK(log_count(0, "started") == 2 && log_has(0, "wide") && log_count(0, "got shells") == 2 &&
          log_count(0, "still heard") == 2 && !log_has(0, "missing*") && !log_has(0, "error"),
          "map starts, live reads and each player's own pickups");
    finish();

    run1("local n = 0\n"
         "on('tick', function()\n"
         "  local list = world.find('beast_*')\n"
         "  assert(#list == 2000 and list[1].id == 1 and list[2000].id == 2000)\n"
         "  n += 1 if n == 300 then print('crowd complete') end\n"
         "end)\n");
    G.in_map = G.alone = 1;
    G.crowd = 2000;
    for (int i = 0; i < 300; ++i) {
        nx_luau_tick_begin(G.h, 0.016);
        nx_luau_tick_end(G.h);
    }
    CHECK(running(0) && log_has(0, "crowd complete") && !log_has(0, "budget"),
          "a list of 2000 every tick fits the script budget");
    finish();
}

static void test_coop_players(void)
{
    start_map(
        "local me, friend\n"
        "on('map_start', function()\n"
        "  me, friend = player.get(), world.find('player')[2]\n"
        "  assert(me.peer == nil and friend.peer == nil)\n"
        "  assert(player.set_down(true))\n"
        "  assert(not pcall(function() me.peer = 1 end))\n"
        "end)\n"
        "on('damage', function(e, info)\n"
        "  assert(e.peer == nil and info.source.peer == 2 and me.peer == 1)\n"
        "  print('guest hit')\n"
        "end)\n"
        "on('death', function(e, killer)\n"
        "  assert(killer.peer == 2 and me.peer == 1)\n"
        "  print('guest kill')\n"
        "end)\n"
        "on('tick', function()\n"
        "  assert(friend.peer == nil and me.peer == 2)\n"
        "  print('stale friend')\n"
        "end)\n",
        "assert(player.set_down(true) == false)\n"
        "on('tick', function()\n"
        "  local p = player.get()\n"
        "  assert(not pcall(player.set_down, 1))\n"
        "  assert(player.set_down(true) == p.alive)\n"
        "  assert(p == player.get() and p.hp == 50)\n"
        "  print('checked')\n"
        "end)\n"
        "on('input', function()\n"
        "  assert(player.set_down(false) == player.get().alive)\n"
        "end)\n");
    uint32_t other = new_ent("player");
    ev_simple(NX_EV_MAP_START);
    CHECK(G.down_calls == 1 && G.down[0], "a living player can mark himself down alone");
    G.alone = 0;
    nx_luau_event ev = {.kind = NX_EV_DAMAGE, .ent = {2, G.ents[2].gen}, .ent2 = {other, G.ents[other].gen},
                        .str = "other"};
    double amount = 10;
    nx_luau_dispatch(G.h, &ev, &amount);
    ev.kind = NX_EV_DEATH;
    nx_luau_dispatch(G.h, &ev, NULL);
    ++G.ents[other].gen;
    G.joined = 1;
    for (int i = 0; i < 2; ++i) {
        nx_luau_tick_begin(G.h, 0.016);
        CHECK(G.down[1] == G.ents[1].alive, "guest down flag belongs to the calling mod");
        ev_simple(NX_EV_INPUT);
        nx_luau_tick_end(G.h);
        G.ents[1].alive = 0;
    }
    CHECK(log_has(0, "guest hit") && log_has(0, "guest kill") && log_count(0, "stale friend") == 2 &&
              !log_has(0, "error"), "peer numbers on hits, kills and stale handles");
    CHECK(log_count(1, "checked") == 2 && G.down_calls == 3 && !G.down[1] && !log_has(1, "error"),
          "only a living guest in a map can mark himself down");
    finish();
}

static void test_orders(void)
{
    start_map(
        "local v = vector.create\n"
        "local p, e\n"
        "on('map_start', function()\n"
        "  p, e = player.get(), world.find('beast_brute')[1]\n"
        "  assert(e.vel == v(2,-3,4) and e.awake == false and p.awake == nil)\n"
        "  assert(not pcall(e.hurt, nil, 1) and not pcall(e.hurt, e, nil))\n"
        "  assert(not pcall(e.hurt, e, '3') and not pcall(e.hurt, e, 0/0))\n"
        "  assert(not pcall(e.hurt, e, math.huge) and not pcall(e.hurt, e, 2, {}))\n"
        "  assert(not pcall(e.kill, e, 1) and not pcall(e.push, e, nil))\n"
        "  assert(not pcall(e.push, e, v(1,math.huge,2)))\n"
        "  assert(not e:hurt(0) and not e:hurt(-1) and not e:hurt(1000001))\n"
        "  local d = world.find('door')[1]\n"
        "  assert(not d:hurt(1) and not d:kill())\n"
        "  assert(e:hurt(1e6, p))\n"
        "end)\n"
        "on('input', function(action, down)\n"
        "  assert(action == 'altfire' and e.awake)\n"
        "  if down == true then assert(e:kill(nil))\n"
        "  else assert(down == false and p:push(v(-3,5,2000))) end\n"
        "end)\n"
        "on('tick', function()\n"
        "  assert(e.vel == nil and e.awake == nil and not e:kill(p))\n"
        "  assert(not e:hurt(5) and not p:hurt(5, e) and not e:push(v(1,2,3)))\n"
        "  print('stale')\n"
        "end)\n",
        "on('input', function() end)\n"
        "on('input', function() end)\n"
        "assert(not pcall(on, 'death', nil))\n");
    for (int i = 0; i < NX_EV_COUNT; i++)
        CHECK(G.wants[i] == (i == NX_EV_INPUT || i == NX_EV_TICK || i == NX_EV_MAP_START),
              "want once per registered event across mods");
    ev_simple(NX_EV_MAP_START);
    nx_game_order *o = &G.last_order;
    CHECK(G.orders == 1 && o->what == NX_GAME_HURT && o->ent.index == 2 && o->ent.gen == 2 &&
              o->source.index == 1 && o->source.gen == 1 && o->value[0] == 1e6 &&
              o->by == 1 && !o->depth, "hurt amount, target and source");
    G.awake = 1;
    nx_luau_event ev = {.kind = NX_EV_INPUT, .str = "altfire", .flag = 1};
    nx_luau_dispatch(G.h, &ev, NULL);
    CHECK(G.orders == 2 && o->what == NX_GAME_KILL && !o->source.gen, "press to kill");
    ev.flag = 0;
    nx_luau_dispatch(G.h, &ev, NULL);
    CHECK(G.orders == 3 && o->what == NX_GAME_PUSH && o->ent.index == 1 &&
              o->value[0] == -3 && o->value[1] == 5 && o->value[2] == 2000, "release to push");
    G.ents[2].gen++;
    nx_luau_tick_begin(G.h, 0.016);
    nx_luau_tick_end(G.h);
    CHECK(G.orders == 3 && log_has(0, "stale") && !log_has(0, "error"), "old handles rejected");
    finish();

    start_map("on('tick', function()\n"
              "  local p, e, v = player.get(), world.find('beast_brute')[1], vector.create(1,2,3)\n"
              "  assert(not e:hurt(10, p) and not p:kill() and not e:push(v))\n"
              "  assert(p:push(v) == p.alive)\n"
              "  print('guest')\n"
              "end)\n"
              "on('damage', function() return false end)\n"
              "on('damage', function() print('heard') return 0 end)\n", NULL);
    G.alone = 0;
    G.joined = 1;
    for (int i = 0; i < 2; i++) {
        nx_luau_tick_begin(G.h, 0.016);
        nx_luau_tick_end(G.h);
        G.ents[1].alive = 0;
    }
    CHECK(G.orders == 1 && G.last_order.what == NX_GAME_PUSH && G.last_order.ent.index == 1 &&
              log_count(0, "guest") == 2, "a guest can only push the living local player");
    double amount = 42;
    ev = (nx_luau_event){.kind = NX_EV_DAMAGE};
    CHECK(!nx_luau_dispatch(G.h, &ev, &amount) && amount == 42 && log_has(0, "heard"),
          "guest observes damage without changing or cancelling it");
    G.ents[1].alive = 1;
    nx_game_ent own;
    CHECK(g_player_get(NULL, &own), "the guest has a player");
    ev = (nx_luau_event){.kind = NX_EV_DAMAGE, .ent = own};
    CHECK(nx_luau_dispatch(G.h, &ev, &amount), "a guest decides on the hits on his own player");
    finish();
}

static void test_view(void)
{
    start_map(
        "local v = vector.create\n"
        "local a, b = v(-2000,3000,0), v(6000,5000,2)\n"
        "assert(player.view() == nil and not pcall(ui.project, a))\n"
        "local e\n"
        "on('map_start', function()\n"
        "  local eye, dir = player.view()\n"
        "  assert(eye == v(1,2,3) and dir == v(0,0,-1))\n"
        "  assert(not pcall(world.raycast, nil, b) and not pcall(world.raycast, a, b, 2))\n"
        "  assert(not pcall(world.raycast, a, v(0/0,1,2)))\n"
        "  local hit, point, ent = world.raycast(a,b)\n"
        "  assert(hit and point == v(2000,4000,1) and ent.kind == 'beast_brute')\n"
        "  e = ent\n"
        "  assert(world.raycast(b,a,nil) == false)\n"
        "  hit, point, ent = world.raycast(a,b,e)\n"
        "  assert(hit and point == v(2000,4000,1) and ent == nil)\n"
        "end)\n"
        "on('ui_draw', function()\n"
        "  assert(not pcall(ui.project, nil) and not pcall(ui.project, v(1,2,math.huge)))\n"
        "  assert(ui.project(v(1,2,3)) == nil)\n"
        "  local x,y = ui.project(v(1024,3072,-1))\n"
        "  assert(x == 0.25 and y == 0.75 and player.view() == nil)\n"
        "  local hit, _, ent = world.raycast(a,b,e)\n"
        "  assert(hit and ent and ent ~= e)\n"
        "  print('projected')\n"
        "end)\n", NULL);
    ev_simple(NX_EV_MAP_START);
    CHECK(G.rays == 3 && G.ignore == 2 && !log_has(0, "error"), "unclamped rays and ignore");
    G.ents[2].gen++;
    G.camera = 1;
    ev_simple(NX_EV_UI_DRAW);
    CHECK(!G.ignore && log_has(0, "projected") && !G.draws, "stale ignore, map camera and projection");
    finish();
}

static void test_order_ray_limits(void)
{
    const char *src =
        "local v, a = vector.create, vector.create(0,0,0)\n"
        "on('tick', function()\n"
        "  local e = player.get()\n"
        "  for i = 1, 62 do assert(e:hurt(0.5,nil)) end\n"
        "  assert(e:kill() and e:push(a))\n"
        "  assert(not e:kill() and not e:hurt(1) and not e:push(a))\n"
        "  for i = 1, 64 do assert(world.raycast(a,v(1,0,0))) end\n"
        "  assert(not world.raycast(a,a) and not world.raycast(a,a))\n"
        "  print('limited')\n"
        "end)\n"
        "on('ui_draw', function() assert(not player.get():kill() and not world.raycast(a,a)) end)\n";
    start_map(src, src);
    for (int i = 0; i < 2; i++) {
        nx_luau_tick_begin(G.h, 0.016);
        nx_luau_tick_end(G.h);
        ev_simple(NX_EV_UI_DRAW);
    }
    CHECK(G.orders == 4 * NX_LUAU_ORDERS && G.rays == 4 * NX_LUAU_RAYS, "limits per mod and tick");
    for (int i = 0; i < 2; i++)
        CHECK(log_count(i, "limited") == 2 && log_count(i, "push limit") == 2 &&
                  log_count(i, "world.raycast call limit") == 2 && !log_has(i, "error"),
              "one warning per tick for orders and rays");
    finish();

    start_map("local a = vector.create(0,0,0)\n"
              "on('map_start', function() assert(player.get():push(a) and world.raycast(a,a)) print('fresh') end)\n"
              "on('tick', function()\n"
              "  for i = 1, 64 do assert(player.get():push(a) and world.raycast(a,a)) end\n"
              "end)\n", NULL);
    for (int i = 0; i < 2; i++) {
        ev_simple(NX_EV_MAP_START);
        nx_luau_tick_begin(G.h, 0.016);
        nx_luau_tick_end(G.h);
    }
    CHECK(log_count(0, "fresh") == 2 && !log_has(0, "error"), "a new map starts with fresh limits");
    finish();

    start_map("local v, a = vector.create, vector.create(0,0,0)\n"
              "on('tick', function()\n"
              "  assert(not world.raycast(a,v(32768,1,0)))\n"
              "  assert(not world.raycast(v(-3e38,0,0),v(3e38,0,0)))\n"
              "  for i = 1,8 do assert(world.raycast(a,v(0,0,32768))) end\n"
              "  assert(not world.raycast(a,v(0,0.5,0)))\n"
              "  for i = 12,64 do assert(not world.raycast(a,v(32769,0,0))) end\n"
              "  assert(not world.raycast(a,a))\n"
              "  print('length')\n"
              "end)\n", NULL);
    for (int i = 0; i < 2; i++) {
        nx_luau_tick_begin(G.h, 0.016);
        nx_luau_tick_end(G.h);
    }
    CHECK(G.rays == 16 && log_count(0, "info: length") == 2 &&
              log_count(0, "world.raycast exceeds") == 2, "individual and total ray length");
    finish();
}

static void test_damage_orders(void)
{
    start_map(
        "on('damage', function(e, info)\n"
        "  assert(e.kind == 'beast_brute' and info.source == player.get())\n"
        "  if info.kind == 'head' then return -1 end\n"
        "  if info.kind == 'shot' then return info.amount * 2 end\n"
        "  if info.kind == 'blast' then return 1e9 end\n"
        "  if info.kind == 'kick' then return 0/0 end\n"
        "  if info.kind == 'fire' then error('bad hit') end\n"
        "  if info.kind == 'zone' then while true do end end\n"
        "end)\n",
        "on('map_start', function() assert(world.find('beast_brute')[1]:hurt(4,player.get())) end)\n"
        "on('damage', function(e, info)\n"
        "  if info.kind == 'script' then\n"
        "    if not e:hurt(info.amount, info.source) then\n"
        "      assert(not e:kill() and not e:push(e.vel)) print('refused')\n"
        "    end\n"
        "  elseif info.kind == 'shot' then assert(info.amount == 8) return false\n"
        "  elseif info.kind == 'blast' then assert(info.amount == 1e6) return 7\n"
        "  elseif info.kind == 'head' then assert(info.amount == 0)\n"
        "  else assert(info.amount == 4) print('unchanged') end\n"
        "end)\n"
        "on('death', function(e,killer)\n"
        "  assert(e.kind == 'beast_brute' and e.hp == 0 and not e.alive and e.pos and e.ori and e.id == 2)\n"
        "  assert(not e:hurt(1) and not e:kill() and not e:push(e.pos))\n"
        "  if killer then assert(killer:push(killer.vel)) else print('unknown') end\n"
        "end)\n");
    ev_simple(NX_EV_MAP_START);
    nx_game_order *o = &G.last_order;
    nx_luau_event ev = {.kind = NX_EV_DAMAGE, .str = "script"};
    for (int i = 0; i <= NX_LUAU_DEPTH; i++) {
        CHECK(G.orders == i + 1 && o->depth == i && o->by == 2 && o->what == NX_GAME_HURT,
              "order depth and mod follow the hit");
        ev.ent = o->ent;
        ev.ent2 = o->source;
        ev.by = o->by;
        ev.depth = o->depth;
        double amount = o->value[0];
        nx_luau_tick_begin(G.h, 0.016);
        nx_luau_dispatch(G.h, &ev, &amount);
        nx_luau_tick_end(G.h);
    }
    CHECK(G.orders == 4 && log_count(1, "damage chain too deep") == 1 && log_has(1, "refused"),
          "all orders refused past depth three");
    ev.by = ev.depth = 0;
    static const char *kinds[] = {"shot", "head", "blast", "kick", "fire", "zone"};
    static const double expected[] = {8, 0, 7, 4, 4, 4};
    for (int i = 0; i < 6; i++) {
        double amount = 4;
        ev.str = kinds[i];
        G.fake_step = i == 5 ? 50 : 0;
        nx_luau_tick_begin(G.h, 0.016);
        CHECK(nx_luau_dispatch(G.h, &ev, &amount) == (i == 0) && amount == expected[i],
              "two mods change, clamp, cancel or leave damage alone");
        nx_luau_tick_end(G.h);
    }
    CHECK(log_has(0, "non-finite") && log_has(0, "bad hit") && log_has(0, "CPU budget exceeded") &&
              log_count(1, "unchanged") == 3, "invalid replies, errors and overruns leave damage alone");
    ev.str = "shot";
    ev.num = 4;
    CHECK(nx_luau_dispatch(G.h, &ev, NULL), "direct hit can use the amount in the event");
    G.ents[2].alive = 0;
    G.ents[2].hp = 0;
    ev.kind = NX_EV_DEATH;
    ev.depth = 3;
    nx_luau_dispatch(G.h, &ev, NULL);
    ev.ent2 = (nx_game_ent){0};
    nx_luau_dispatch(G.h, &ev, NULL);
    CHECK(G.orders == 5 && !o->depth && log_has(1, "unknown") && !log_has(1, "error"),
          "death arguments and depth after damage");
    finish();
}

static void test_queued_damage(void)
{
    start_map("on('map_start', function() world.spawn('beast_brute',vector.create(0,0,0)) end)\n"
              "on('damage', function() return 3 end)\n"
              "on('damage', function(_,info) assert(info.amount == 17) return false end)\n",
              "on('damage', function(e,info)\n"
              "  assert(info.amount == 17 and info.source == nil and info.kind == 'other')\n"
              "  assert(e:hurt(1))\n"
              "end)\n");
    G.damage_by = 2;
    ev_simple(NX_EV_MAP_START);
    CHECK(G.orders == 1 && G.last_order.depth == 2 && !log_has(0, "error") && !log_has(1, "error"),
          "queued damage keeps its amount and depth, ignores every reply");
    finish();

    for (int queued = 0; queued < 2; queued++) {
        start_map("on('map_start', function() world.spawn('beast_brute',vector.create(0,0,0)) end)\n"
                  "on('damage', function() player.get() end)\n", "");
        G.game_cost = 1900;
        G.damage_by = 2;
        nx_luau_event ev = {.kind = NX_EV_DAMAGE, .num = 17, .by = 2};
        for (int i = 0; i < 3000 && running(1) && running(0); i++) {
            nx_luau_tick_begin(G.h, 0.016);
            if (queued) {
                ev_simple(NX_EV_MAP_START);
                forget_ents();
            } else
                nx_luau_dispatch(G.h, &ev, NULL);
            nx_luau_tick_end(G.h);
        }
        CHECK(running(0) && !running(1) && !strcmp(reason(1), "CPU budget"),
              "the named mod pays for direct and queued damage handlers");
        finish();
    }
}

static void test_run_events(void)
{
    reset();
    G.in_map = G.joined = G.extended = 1;
    add_file(0, "scripts/main.luau",
             "on('shot', function(e, s)\n"
             "  assert(e.id == 1 and s.weapon == 'gun_shotgun' and s.mode == 'alt' and s.count == 26)\n"
             "  assert(not pcall(function() s.count = 1 end)) print('double') return false end)\n"
             "on('reload', function(e, r)\n"
             "  assert(e.id == 1 and r.weapon == 'gun_shotgun' and r.count == 2 and r.loaded == 7 and r.reserve == 4)\n"
             "  assert(not pcall(function() r.loaded = 1 end)) print('transfer') end)\n"
             "on('weapon_change', function(e, now, old)\n"
             "  assert(e.id == 1 and now == 'gun_pistol' and old == 'gun_shotgun') print('switched') end)\n"
             "on('run_finish', function(steps, r)\n"
             "  assert(steps == 120 and game.steps() == steps and r.flag == 3 and r.map == 'yard')\n"
             "  assert(r.practice and r.session and not r.gap and not r.clean and not r.loaded)\n"
             "  assert(not pcall(function() r.clean = true end)) print('finish step') end)\n");
    start(1, NULL, 0);
    nx_luau_run_main(G.h);
    new_ent("player");
    nx_luau_event e = {.kind = NX_EV_SHOT, .ent = {1, G.ents[1].gen},
                       .str = "gun_shotgun", .str2 = "alt", .num = 26};
    CHECK(!nx_luau_dispatch(G.h, &e, NULL), "a shot cannot be cancelled");
    e.kind = NX_EV_RELOAD;
    e.num = 2;
    e.loaded = 7;
    e.reserve = 4;
    nx_luau_dispatch(G.h, &e, NULL);
    e.kind = NX_EV_WEAPON_CHANGE;
    e.str2 = e.str;
    e.str = "gun_pistol";
    nx_luau_dispatch(G.h, &e, NULL);
    CHECK(log_has(0, "double") && log_has(0, "transfer") && log_has(0, "switched"), "local weapon events");
    G.steps = 120;
    e = (nx_luau_event){.kind = NX_EV_RUN_FINISH, .str = "yard", .num = 120,
                        .flag = NX_RUN_SESSION | NX_RUN_PRACTICE | 3};
    nx_luau_dispatch(G.h, &e, NULL);
    CHECK(log_has(0, "finish step"), "read-only result");
    finish();
}

static void test_ghost(void)
{
    reset();
    G.extended = G.alone = G.in_map = 1;
    new_ent("player");
    new_ent("beast_brute");
    add_file(0, "scripts/main.luau",
             "local g = require('zt/ghost')\n"
             "assert(g.race(108000) == 0 and not g.pose())\n"
             "for _,v in {0, -1, 2.5, 108001, math.huge} do\n"
             "  assert(not pcall(g.race, v) and not pcall(g.pose, v)) end\n"
             "assert(not pcall(g.race, 1, 'bad'))\n"
             "local p,o = g.pose(120) assert(p.X == 1120 and o.X == 90 and not g.pose(121))\n"
             "game.practice() print('ghost calls')\n"
             "on('map_start', function() assert(world.find('beast_brute')[1]:set_pos(vector.zero)) end)\n"
             "on('tick', function() assert(player.get():set_pos(vector.create(0,0,-640))) end)\n");
    start(1, NULL, 0);
    nx_luau_run_main(G.h);
    CHECK(log_has(0, "ghost calls") && G.practice == NX_RUN_PRACTICE, "route API and bounds");
    ev_simple(NX_EV_MAP_START);
    CHECK(G.practice == (NX_RUN_PRACTICE | NX_RUN_RULES), "moving a monster keeps the route");
    nx_luau_tick_begin(G.h, 1.0 / 60);
    nx_luau_tick_end(G.h);
    CHECK(G.practice & NX_RUN_MOVED, "moving the player interrupts the route");
    finish();

    FILE *f = fopen("examples/ghost_race/scripts/main.luau", "rb");
#ifdef _WIN32
    if (!f)
        return;
#endif
    CHECK(f, "open Ghost Race");
    if (!f)
        return;
    char script[8192];
    size_t n = fread(script, 1, sizeof script - 1, f);
    fclose(f);
    script[n] = 0;
    reset();
    G.extended = G.in_map = G.alone = G.use_fake_clock = 1;
    new_ent("player");
    add_file(0, "scripts/main.luau", script);
    start(1, NULL, 0);
    nx_luau_run_main(G.h);
    for (int route = 0; route < 3; ++route) {
        int miss = route == 1;
        G.laps = route == 2;
        ev_simple(NX_EV_MAP_START);
        for (int i = 1; i <= 90; ++i) {
            float ori[3];
            G.steps = i + (G.laps ? 0 : 6);
            g_pose(NULL, 0, i, G.ents[1].pos, ori);
            if (miss && i == 30)
                G.ents[1].pos[2] += 150;
            nx_luau_tick_begin(G.h, 1.0 / 60);
            nx_luau_tick_end(G.h);
            if (i % 30)
                continue;
            ev_simple(NX_EV_UI_DRAW);
            CHECK(strstr(G.hud, "Best 2.00"), "best time");
            if (miss && i == 30)
                CHECK(!strstr(G.hud, "25%"), "missed split");
            else {
                char split[32];
                snprintf(split, sizeof split, "%d%%  %s", i / 30 * 25, G.laps ? "+0.00" : "+0.10");
                CHECK(strstr(G.hud, split), "split time");
            }
        }
    }
    CHECK(G.draws == 9 && G.rects == 81, "projected ghosts");
    nx_luau_event toggle = {.kind = NX_EV_INPUT, .str = "nightvision", .flag = 1};
    nx_luau_dispatch(G.h, &toggle, NULL);
    ev_simple(NX_EV_UI_DRAW);
    CHECK(G.draws == 9 && G.rects == 81, "key hides the ghost");
    nx_luau_dispatch(G.h, &toggle, NULL);
    G.joined = 1;
    ev_simple(NX_EV_UI_DRAW);
    CHECK(G.draws == 9 && G.rects == 81 && running(0), "no ghost in a session");
    finish();
}

static void test_dispatch(void)
{
    nx_luau_event ev;
    double amount = 10;
    int cancel;
    reset();
    G.in_map = 1;
    G.dispatch_spawn = 1;
    add_file(0, "scripts/main.luau",
             "on('damage', function(e, info)\n"
             "  assert(not pcall(function() info.amount = 1 end))\n"
             "  assert(info.kind == 'fire')\n"
             "  return info.amount * 2\n"
             "end)\n"
             "on('map_start', function()\n"
             "  inside = true\n"
             "  for i = 1, 20 do world.spawn('beast_brute', vector.create(0, 0, 0)) end\n"
             "  assert(world.spawn('not_registered', vector.create(0, 0, 0)) == nil)\n"
             "  inside = false\n"
             "end)\n"
             "spawned = 0\n"
             "on('spawn', function(e) assert(not inside) spawned = spawned + 1\n"
             "  store.set('spawned', spawned) end)\n");
    add_file(1, "scripts/main.luau",
             "on('damage', function(e, info) assert(info.amount == 20) return 1e9 end)\n");
    add_file(2, "scripts/main.luau",
             "on('damage', function(e, info) assert(info.amount == 1e6) return false end)\n"
             "on('pickup', function() return false end)\n");
    start(3, NULL, 0);
    nx_luau_run_main(G.h);
    new_ent("player");
    memset(&ev, 0, sizeof ev);
    ev.kind = NX_EV_DAMAGE;
    ev.ent.index = 1;
    ev.ent.gen = G.ents[1].gen;
    ev.str = "fire";
    cancel = nx_luau_dispatch(G.h, &ev, &amount);
    CHECK(cancel == 1, "damage cancelled by third mod");
    CHECK(amount == 1e6, "damage amount chained and clamped");
    nx_luau_set_active(G.h, 2, 0);
    amount = 10;
    cancel = nx_luau_dispatch(G.h, &ev, &amount);
    CHECK(cancel == 0 && amount == 1e6, "inactive mod skipped");
    ev.kind = NX_EV_PICKUP;
    CHECK(nx_luau_dispatch(G.h, &ev, NULL) == 0, "inactive pickup handler skipped");
    nx_luau_set_active(G.h, 2, 1);
    CHECK(nx_luau_dispatch(G.h, &ev, NULL) == 1, "pickup cancelled");
    nx_luau_tick_begin(G.h, 0.016);
    ev_simple(NX_EV_MAP_START);
    nx_luau_tick_end(G.h);
    CHECK(G.spawns == 16, "spawn limit per tick");
    CHECK(running(0) && running(1) && running(2), "dispatch mods running");
    CHECK(log_has(0, "world.spawn limit"), "spawn limit warned");
    {
        unsigned char *buf;
        size_t len;
        nx_luau_store_export(G.h, 0, &buf, &len);
        CHECK(len == 8 + 1 + 7 + 9 && buf[len - 2] == 0x30, "16 queued spawn events delivered");
        free(buf);
    }
    finish();
}

static void test_limits(void)
{
    nx_luau_event ev;
    reset();
    G.use_fake_clock = 1;
    G.in_map = 1;
    add_file(0, "scripts/main.luau",
             "local again\n"
             "assert(not pcall(ui.text, 0, 0, 'x'))\n"
             "ui.message('hello from main')\n"
             "on('ui_draw', function()\n"
             "  for i = 1, 600 do ui.text(0.1, 0.1, 'hi\\n', {size = 5, color = 0xFF0000FF}) end\n"
             "  assert(not pcall(ui.text, 0, 0, string.rep('x', 257)))\n"
             "  assert(not pcall(ui.text, 0/0, 0, 'x'))\n"
             "  assert(not pcall(ui.rect, 0, 0, 1, 1, -1))\n"
             "  ui.text(0, 0, 'x', {color = 0x00FF00FF})\n"
             "  ui.text(0, 0, 'x', {color = 0x000000A0})\n"
             "  if again then ui.text(0, 0, 'x', {color = 0xFF8000}) end\n"
             "  again = true\n"
             "  assert(not pcall(ui.text, 0, 0, 'x', {align = 'up'}))\n"
             "end)\n"
             "on('tick', function()\n"
             "  local last\n"
             "  for i = 1, 2100 do last = game.build() end\n"
             "  store.set('last', last == nil)\n"
             "  for i = 1, 10 do ui.message('m') end\n"
             "end)\n");
    start(1, NULL, 0);
    nx_luau_run_main(G.h);
    CHECK(running(0) && G.messages == 1, "main chunk ui.message");
    memset(&ev, 0, sizeof ev);
    ev.kind = NX_EV_UI_DRAW;
    nx_luau_dispatch(G.h, &ev, NULL);
    CHECK(G.draws == 512, "draw limit per frame");
    CHECK(!log_has(0, "eight digits"), "no warning for a solid colour without red or a clear black");
    nx_luau_dispatch(G.h, &ev, NULL);
    CHECK(log_has(0, "colour 0xFF8000 is read as 0x00FF8000, which is 0% opaque"), "six-digit colour warned");
    CHECK(G.draws == 1024, "draw limit resets per frame");
    nx_luau_tick_begin(G.h, 0.016);
    nx_luau_tick_end(G.h);
    nx_luau_dispatch(G.h, &ev, NULL);
    CHECK(log_count(0, "eight digits") == 1, "six-digit colour warned once");
    CHECK(running(0), "limits keep mod running");
    CHECK(log_has(0, "API call limit"), "API limit warned");
    finish();

    reset();
    G.use_fake_clock = 1;
    add_file(0, "ui/story.txt", "start");
    add_file(0, "scripts/main.luau",
             "assert(assets.read_text('ui/story.txt') == 'start')\n"
             "for i = 2, 2000 do assert(game.build()) end\n"
             "local text, why = assets.read_text('ui/story.txt')\n"
             "assert(text == nil and why == 'API call limit reached', tostring(why))\n");
    start(1, NULL, 0);
    nx_luau_run_main(G.h);
    CHECK(running(0), "assets.read_text explains a refused read at the API limit");
    finish();

    run1("for i = 1, 4000 do log.info(string.rep('y', 200)) end\n");
    CHECK(G.loglen[0] <= NX_LUAU_LOG_FILE_MAX && log_has(0, "log limit reached"), "log cap");
    finish();
    run1("log.info('a\\nb\\27[31m', {}, nil)\nlog.info('\\194\\15531m \\195\\171')\nlog.warn(string.rep('z', 5000))\n");
    CHECK(log_has(0, "info: a\n") && log_has(0, "info: b?[31m\ttable\tnil") &&
              log_has(0, "info: ?31m \xc3\xab\n"),
          "log sanitised");
    CHECK(log_has(0, "warn: zzz"), "warn level");
    finish();
}

static void test_store(void)
{
    unsigned char *buf, *copy;
    size_t len, i;
    unsigned seed = 1;
    run1("local long = string.rep('x', 16385)\n"
         "assert(store.set('progress', 42))\n"
         "for _, value in {long, {text = long}, {[long] = true}} do\n"
         "  local ok, why = store.set('progress', value)\n"
         "  assert(not ok and store.get('progress') == 42)\n"
         "  assert(why:find('16 KiB'), why)\n"
         "end\n");
    CHECK(running(0), "oversized strings report the store value limit");
    finish();

    run1("assert(store.set('a', 1))\n"
         "assert(store.set('b', 'text'))\n"
         "assert(store.set('c', {x = 1, [2] = 'y', z = true}))\n"
         "assert(store.get('a') == 1 and store.get('b') == 'text')\n"
         "local t = store.get('c') t.x = 5 assert(store.get('c').x == 1)\n"
         "assert(not store.set('d', {{}}))\n"
         "assert(not store.set('d', 0/0))\n"
         "assert(not store.set('d', print))\n"
         "assert(not store.set('d', string.rep('x', 16380)))\n"
         "assert(store.set('d', string.rep('x', 16379)))\n"
         "local big = {} for i = 1, 257 do big[i] = i end assert(not store.set('e', big))\n"
         "assert(not pcall(store.set, string.rep('k', 65), 1))\n"
         "assert(not pcall(store.set, '', 1))\n"
         "assert(not pcall(store.set, '\\255', 1))\n"
         "assert(not pcall(store.set, 'a\\0b', 1))\n"
         "assert(not pcall(store.set, string.pack('<I4', 1), true))\n"
         "for i = 1, 20 do store.set('f' .. i, string.rep('v', 16000)) end\n"
         "local ok, why = store.set('g', string.rep('v', 16000))\n"
         "assert(not ok and why:find('256'))\n"
         "store.del('d') store.del('nope')\n"
         "assert(store.get('d') == nil)\n");
    CHECK(running(0), "store API");
    CHECK(nx_luau_store_export(G.h, 0, &buf, &len), "store export");
    CHECK(len <= NX_LUAU_STORE_TOTAL_MAX, "store total cap");
    CHECK(nx_luau_store_import(G.h, 0, buf, len), "store import roundtrip");
    {
        size_t kept;
        copy = NULL;
        CHECK(!nx_luau_store_import(G.h, 0, buf, len - 1), "truncated store refused");
        CHECK(nx_luau_store_export(G.h, 0, &copy, &kept) && kept == len && !memcmp(copy, buf, len),
              "failed import keeps the current store");
        free(copy);
        copy = NULL;
        CHECK(nx_luau_store_import(G.h, 0, (const unsigned char *)"NXS1\0\0\0\0", 8), "empty store accepted");
        CHECK(nx_luau_store_export(G.h, 0, &copy, &kept) && kept == 8, "valid empty store replaces the old one");
        free(copy);
    }
    copy = (unsigned char *)malloc(len);
    for (i = 0; i < 20000; i++) {
        size_t j, flips = 1 + (size_t)(seed % 4);
        memcpy(copy, buf, len);
        for (j = 0; j < flips; j++) {
            seed = seed * 1103515245u + 12345u;
            copy[(seed >> 8) % len] = (unsigned char)(seed >> 16);
        }
        seed = seed * 1103515245u + 12345u;
        nx_luau_store_import(G.h, 0, copy, (seed >> 4) % 3 == 0 ? (seed >> 8) % (len + 1) : len);
    }
    CHECK(!nx_luau_store_import(G.h, 0, (const unsigned char *)"NXS1\xff\xff\xff\xff", 8),
          "huge count refused");
    CHECK(!nx_luau_store_import(G.h, 0, (const unsigned char *)"NXS2\0\0\0\0", 8), "magic");
    CHECK(nx_luau_store_import(G.h, 0, (const unsigned char *)"NXS1\0\0\0\0", 8), "empty ok");
    {
        static const unsigned char nan_val[] = {'N', 'X', 'S', '1', 1, 0, 0, 0, 1, 'k', 3,
                                                0, 0, 0, 0, 0, 0, 0xF8, 0x7F};
        static const unsigned char bad_key[] = {'N', 'X', 'S', '1', 1, 0, 0, 0, 1, 0xFF, 2};
        static const unsigned char nul_key[] = {'N', 'X', 'S', '1', 1, 0, 0, 0, 2, 'k', 0, 2};
        static const unsigned char str_over[] = {'N', 'X', 'S', '1', 1, 0, 0, 0, 1, 'k', 4,
                                                 0xFF, 0xFF, 0xFF, 0x7F};
        CHECK(!nx_luau_store_import(G.h, 0, nan_val, sizeof nan_val), "NaN refused");
        CHECK(!nx_luau_store_import(G.h, 0, bad_key, sizeof bad_key), "bad UTF-8 key refused");
        CHECK(!nx_luau_store_import(G.h, 0, nul_key, sizeof nul_key), "key with a zero byte refused");
        CHECK(!nx_luau_store_import(G.h, 0, str_over, sizeof str_over), "long string refused");
    }
    CHECK(nx_luau_store_import(G.h, 0, buf, len), "store import again");
    free(copy);
    free(buf);
    finish();
}

static void test_net_time(void)
{
    nx_net_value v = {.type = NX_LNET_U8};
    int frames = 0;
    reset();
    G.use_fake_clock = 1;
    add_file(0, "scripts/main.luau",
             "net.define('work', {n = 'u8'})\n"
             "net.on('work', function() for i = 1, 20 do end store.set('done', true) end)\n");
    start(1, NULL, 1);
    nx_luau_run_main(G.h);
    CHECK(running(0) && nx_luau_net_ready(G.h, 0), "net handlers may run at first");
    CHECK(nx_luau_net_deliver(G.h, 0, 0, 2, &v, 1) && nx_luau_net_ready(G.h, 0), "a cheap handler leaves time");
    G.fake_step = 1000;
    CHECK(nx_luau_net_deliver(G.h, 0, 0, 2, &v, 1), "a slow handler still runs to its end");
    CHECK(!nx_luau_net_ready(G.h, 0) && !log_has(0, "CPU budget"), "then the mod's messages wait");
    while (!nx_luau_net_ready(G.h, 0) && frames < 100) {
        nx_luau_net_frame(G.h);
        frames++;
    }
    CHECK(frames >= 2 && frames <= 10, "for as many frames as it took too long");
    CHECK(nx_luau_net_ready(G.h, 7) && nx_luau_net_ready(NULL, 0), "nothing to wait for");
    finish();

    reset();
    G.use_fake_clock = 1;
    add_file(0, "scripts/main.luau",
             "net.define('work', {n = 'u8'})\n"
             "net.on('work', function() world.spawn('beast_brute', vector.create(0, 0, 0)) end)\n");
    add_file(1, "scripts/main.luau", "on('spawn', function() for i = 1, 20 do end end)\n");
    start(2, NULL, 1);
    nx_luau_run_main(G.h);
    G.in_map = 1;
    G.dispatch_spawn = 1;
    G.fake_step = 200;
    CHECK(nx_luau_net_deliver(G.h, 0, 0, 2, &v, 1) && G.spawns == 1 && G.fake_now > 4000, "another mod is slow");
    CHECK(nx_luau_net_ready(G.h, 0) && nx_luau_net_ready(G.h, 1), "and the message is not charged for it");
    for (frames = 0; frames < 20; frames++)
        nx_luau_net_deliver(G.h, 0, 0, 2, &v, 1);
    CHECK(log_has(1, "CPU budget used up"), "the slow one keeps within its own share");
    finish();

    for (int spawn = 0; spawn < 2; spawn++) {
        reset();
        G.use_fake_clock = 1;
        add_file(0, "scripts/main.luau",
                 "local n = 0\nlocal function work() for i = 1, 20 do end n += 1 end\n"
                 "on('net_join', work)\non('net_leave', work)\non('spawn', work)\n"
                 "on('ui_draw', function() log.info('seen ' .. n) end)\n");
        start(1, NULL, 1);
        nx_luau_run_main(G.h);
        G.in_map = 1;
        G.fake_step = 20;
        nx_luau_event ev = {.kind = spawn ? NX_EV_SPAWN : NX_EV_NET_JOIN, .str = "guest", .num = 2, .ent = {1, 1}};
        nx_luau_net_remote(G.h, spawn);
        for (frames = 0; frames < 60; frames++) {
            for (int i = 0; i < 100 && (spawn || nx_luau_net_ready(G.h, 0)); i++)
                nx_luau_dispatch(G.h, &ev, NULL);
            nx_luau_net_frame(G.h);
        }
        nx_luau_net_remote(G.h, 0);
        ev.kind = NX_EV_UI_DRAW;
        nx_luau_dispatch(G.h, &ev, NULL);
        CHECK(running(0) && !log_has(0, "exceeded") && log_has(0, "seen "), "what other players cause is no strike");
        finish();
    }

    for (int alone = 0; alone < 2; alone++) {
        nx_luau_event ev = {.kind = NX_EV_SPAWN, .ent = {1, 1}};
        reset();
        G.use_fake_clock = 1;
        add_file(0, "scripts/main.luau", "on('spawn', function() for i = 1, 15 do end end)\n");
        add_file(1, "scripts/main.luau", "on('spawn', function() error('odd monster') end)\n");
        add_file(2, "scripts/main.luau", "on('spawn', function() while true do end end)\n");
        start(3, NULL, 1);
        nx_luau_run_main(G.h);
        G.in_map = 1;
        G.fake_step = 200;
        for (frames = 0; frames < 20; frames++) {
            G.alone = alone || frames >= 10;
            for (int i = 0; i < 20; i++)
                nx_luau_dispatch(G.h, &ev, NULL);
            nx_luau_tick_begin(G.h, 0.016);
            for (int i = 0; i < 3; i++)
                nx_luau_dispatch(G.h, &ev, NULL);
            nx_luau_tick_end(G.h);
        }
        CHECK(running(0) == !alone && running(1) == !alone,
              "what happens in a session, and right after it, stops no mod that would do alone");
        CHECK(!running(2), "a handler that never ends is stopped in both");
        CHECK(alone || (log_has(0, "cut short") && log_has(1, "only some are listed")), "and the log tells of it");
        finish();
    }

    reset();
    add_file(0, "scripts/main.luau",
             "net.define('work', {n = 'u8'})\n"
             "net.on('work', function(_, data) error('bad number ' .. data.n) end)\n"
             "on('net_join', function() error('bad name') end)\n"
             "on('ui_draw', function() error('own') end)\n");
    start(1, NULL, 1);
    nx_luau_run_main(G.h);
    for (frames = 0; frames < 200; frames++) {
        nx_luau_net_deliver(G.h, 0, 0, 2, &v, 1);
        ev_simple(NX_EV_NET_JOIN);
    }
    CHECK(running(0) && log_has(0, "bad number 0"), "messages of a player cannot stop a mod by its errors");
    CHECK(log_has(0, "many errors in handlers") && G.loglen[0] < 20000, "nor fill its log");
    for (frames = 0; frames < 50; frames++)
        ev_simple(NX_EV_UI_DRAW);
    CHECK(!running(0) && strcmp(reason(0), "error rate") == 0, "the mod's own errors still do");
    finish();
}

static void test_messages_beside_a_busy_script(void)
{
    nx_net_value v = {.type = NX_LNET_U8};
    int frames, silent = 0, longest = 0, told = 0, busy = 0;
    uint64_t cost = 0;
    reset();
    G.use_fake_clock = 1;
    add_file(0, "scripts/main.luau", "on('ui_draw', function() local p = player.get() end)\n");
    add_file(1, "scripts/main.luau",
             "net.define('work', {n = 'u8'})\nnet.on('work', function() local p = player.get() end)\n");
    start(2, NULL, 2);
    nx_luau_run_main(G.h);
    G.in_map = 1;
    for (frames = 0; frames < 6000; frames++) {
        uint64_t began = G.fake_now;
        G.game_cost = busy ? 8000 : 10000;
        ev_simple(NX_EV_UI_DRAW);
        G.game_cost = 1000;
        nx_luau_net_frame(G.h);
        busy = frames >= 640;
        cost = G.fake_now;
        if (busy) {
            for (int k = 0; k < 20 && nx_luau_net_ready(G.h, 1); k++, silent = -1)
                told += nx_luau_net_deliver(G.h, 1, 0, 2, &v, 1);
            silent++;
            longest = longest > silent ? longest : silent;
        }
        cost = G.fake_now - cost;
        G.fake_now = began + 16000 + cost;
    }
    CHECK(running(0) && running(1) && busy, "a script takes just under half of the time for minutes");
    CHECK(longest <= 4 && told > 2000, "messages still arrive every few frames");
    CHECK(told <= 2 * frames, "but take no more than 2 ms of a frame in all");
    finish();
}

typedef struct nx_guest {
    uint64_t own, hand;
    int mods, calm, on, off, kills;
} nx_guest;

static uint64_t play_with(nx_guest g, int seconds)
{
    nx_net_value v = {.type = NX_LNET_U8};
    nx_luau_event kill = {.kind = NX_EV_DEATH, .ent = {1, 1}};
    uint64_t start_at, heard, longest = 0;
    int i, k;
    reset();
    G.use_fake_clock = 1;
    add_file(0, "scripts/main.luau", "on('ui_draw', function() local p = player.get() end)\n");
    for (i = 1; i <= g.mods; i++)
        add_file(i, "scripts/main.luau",
                 "local function work() local p = player.get() end\n"
                 "net.define('work', {n = 'u8'})\nnet.on('work', work)\non('death', work)\n");
    start(g.mods + 1, NULL, 0xFE);
    nx_luau_run_main(G.h);
    G.in_map = 1;
    start_at = heard = G.fake_now;
    while (G.fake_now - start_at < (uint64_t)seconds * 1000000 && running(0)) {
        uint64_t began = G.fake_now;
        int second = (int)((began - start_at) / 1000000), talks = second % (g.on + g.off) < g.on;
        G.game_cost = second < g.calm ? 100 : g.own;
        ev_simple(NX_EV_UI_DRAW);
        G.game_cost = g.hand;
        nx_luau_net_frame(G.h);
        nx_luau_net_remote(G.h, 1);
        for (k = 0; k < g.kills; k++)
            nx_luau_dispatch(G.h, &kill, NULL);
        nx_luau_net_remote(G.h, 0);
        for (k = 0; talks && k < 4 * g.mods; k++)
            if (nx_luau_net_ready(G.h, k % g.mods + 1) && nx_luau_net_deliver(G.h, k % g.mods + 1, 0, 2, &v, 1))
                heard = G.fake_now;
        if (!talks)
            heard = G.fake_now;
        longest = longest > G.fake_now - heard ? longest : G.fake_now - heard;
        if (G.fake_now < began + 16000)
            G.fake_now = began + 16000;
    }
    return longest;
}

static int all_run(int n)
{
    while (n && running(n - 1))
        n--;
    return !n;
}

static void test_guests_stop_no_script(void)
{
    static const uint64_t own[] = {7000, 7900, 8000}, hand[] = {1000, 5000, 19000};
    int i, k;
    for (i = 0; i < 3; i++)
        for (k = 0; k < 3; k++) {
            uint64_t silent = play_with((nx_guest){.own = own[i], .hand = hand[k], .mods = 1, .on = 1}, 130);
            CHECK(all_run(2), "messages to one mod do not get another one stopped that is busy");
            CHECK(silent < 1000000, "and still arrive");
            finish();
        }
    CHECK(play_with((nx_guest){.own = 8000, .hand = 1000, .mods = 2, .calm = 60, .on = 1}, 90) < 1000000 && all_run(3),
          "messages that came while the scripts had time do not make later ones wait");
    finish();
    play_with((nx_guest){.own = 5000, .hand = 19000, .mods = 3, .on = 3, .off = 4}, 60);
    CHECK(all_run(4), "messages in bursts to several mods stop none of them");
    finish();
    play_with((nx_guest){.own = 7600, .hand = 3000, .mods = 3, .on = 1, .kills = 5}, 60);
    CHECK(all_run(4), "neither does what other players kill");
    finish();
    play_with((nx_guest){.own = 9500, .hand = 1000, .mods = 1, .on = 1}, 60);
    CHECK(!running(0) && running(1) && log_has(0, "waiting for this script"), "a script that takes more than half by itself is stopped as before");
    finish();
}

static void test_messages_and_work(void)
{
    nx_net_value v = {.type = NX_LNET_U8};
    int frames, i, k, told = 0, waited = 0;
    reset();
    G.use_fake_clock = 1;
    for (i = 0; i < 5; i++)
        add_file(i, "scripts/main.luau",
                 "net.define('work', {n = 'u8'})\nnet.on('work', function() local p = player.get() end)\n"
                 "on('ui_draw', function() local p = player.get() end)\n");
    start(5, NULL, 31);
    nx_luau_run_main(G.h);
    G.in_map = 1;
    G.game_cost = 600;
    for (frames = 0; frames < 4000; frames++) {
        ev_simple(NX_EV_UI_DRAW);
        nx_luau_net_frame(G.h);
        for (k = 0; k < 20; k++)
            for (i = 0; i < 5; i++)
                if (nx_luau_net_ready(G.h, i))
                    told += nx_luau_net_deliver(G.h, i, 0, 2, &v, 1);
                else
                    waited++;
        G.fake_now += 9000;
    }
    CHECK(running(0) && running(1) && running(2) && running(3) && running(4),
          "messages at the allowed rate stop no mod that has work of its own");
    CHECK(told > 4000 && waited > 4000, "they wait while all scripts together take half of the time");
    G.fake_now += 3000000;
    nx_luau_net_frame(G.h);
    CHECK(nx_luau_net_ready(G.h, 0), "and go on afterwards");
    G.game_cost = 90000;
    for (frames = 0; frames < 100 && running(0); frames++) {
        nx_luau_net_deliver(G.h, 0, 0, 2, &v, 1);
        G.fake_now += 16000;
    }
    CHECK(!running(0) && running(1), "a mod that takes long for a single message is still stopped");
    finish();
}

static int sync_score(int mod, const char *name, const nx_net_value *set, nx_net_value *out)
{
    static nx_net_value score;
    if (mod != 0 || strcmp(name, "score"))
        return 0;
    if (set) {
        if (set->type != NX_LNET_NUMBER)
            return 0;
        score = *set;
    }
    *out = score;
    return 1;
}

static void test_net(void)
{
    nx_net_value v[3];
    const nx_luau_sync_api sync = {sync_score, NULL};
    reset();
    add_file(0, "scripts/main.luau",
             "local sync = require('zt/sync')\n"
             "assert(sync.var('score', 42.5) == 42.5)\n"
             "for _, n in {0/0, math.huge, -math.huge} do\n"
             "  local ok, why = pcall(sync.var, 'score', n)\n"
             "  assert(not ok and why:find('finite'), 'expected an error for a non-finite score')\n"
             "  assert(sync.var('score') == 42.5)\n"
             "end\n");
    start(1, NULL, 1);
    nx_luau_set_sync(G.h, &sync);
    nx_luau_run_main(G.h);
    CHECK(running(0), "sync.var rejects non-finite numbers in the script");
    finish();

    reset();
    add_file(0, "scripts/main.luau",
             "net.define('hit', {who = 'u8', name = 'str', at = 'vec3'}, {reliable = true})\n"
             "assert(not pcall(net.define, 'hit', {a = 'u8'}))\n"
             "assert(not pcall(net.define, 'Bad', {a = 'u8'}))\n"
             "assert(not pcall(net.define, 'x', {a = 'u64'}))\n"
             "assert(net.state() == 'hosting' and net.is_host() == true)\n"
             "assert(net.send('all', 'hit', {who = 300, name = 'a', at = vector.create(0,0,0)}) == false)\n"
             "assert(net.send('all', 'hit', {who = 1, name = 'a', at = vector.create(0,0,0), x = 1}) == false)\n"
             "assert(net.send('all', 'hit', {who = 1, name = 'a\\0', at = vector.create(0,0,0)}) == false)\n"
             "assert(net.send('all', 'hit', {who = 1, name = 'a'}) == false)\n"
             "assert(net.send('all', 'nope', {}) == false)\n"
             "assert(not pcall(net.send, 'everyone', 'hit', {}))\n"
             "assert(net.send(2, 'hit', {who = 7, name = 'bob', at = vector.create(1,2,3)}) == true)\n"
             "net.on('hit', function(from, data)\n"
             "  assert(from == 2 and data.who == 9 and data.name == 'zed' and data.at.y == 2)\n"
             "  assert(not pcall(function() data.who = 1 end))\n"
             "  store.set('got', true)\n"
             "end)\n"
             "assert(not pcall(net.on, 'other', print))\n"
             "on('map_start', function() assert(not pcall(net.define, 'late', {})) store.set('late', true) end)\n");
    add_file(1, "scripts/main.luau",
             "local ok, err = pcall(net.state) assert(not ok and err:find('net not declared'))\n"
             "assert(not pcall(require('zt/sync').var, 'x'))\n");
    start(2, NULL, 1);
    nx_luau_run_main(G.h);
    CHECK(running(0), "net script");
    CHECK(G.ndefined == 1 && G.defined[0].nfields == 3 && G.defined[0].reliable, "define");
    CHECK(strcmp(G.defined[0].fields[0].name, "at") == 0 &&
              strcmp(G.defined[0].fields[1].name, "name") == 0 &&
              strcmp(G.defined[0].fields[2].name, "who") == 0,
          "fields sorted");
    CHECK(G.sends == 1 && G.nsent == 3 && G.sent[2].as.u == 7 && strcmp(G.sent_str, "bob") == 0,
          "send values");
    v[0].type = NX_NET_VEC3;
    v[0].as.v[0] = 1;
    v[0].as.v[1] = 2;
    v[0].as.v[2] = 3;
    v[1].type = NX_NET_STR;
    v[1].as.s.p = "zed";
    v[1].as.s.len = 3;
    v[2].type = NX_NET_U8;
    v[2].as.u = 9;
    CHECK(nx_luau_net_deliver(G.h, 0, 0, 2, v, 3), "deliver");
    v[1].as.s.p = "\xff";
    v[1].as.s.len = 1;
    CHECK(!nx_luau_net_deliver(G.h, 0, 0, 2, v, 3), "bad UTF-8 refused");
    v[1].as.s.p = "zed";
    v[2].as.u = 256;
    CHECK(!nx_luau_net_deliver(G.h, 0, 0, 2, v, 3), "u8 range refused");
    v[2].as.u = 9;
    v[0].as.v[1] = NAN;
    CHECK(!nx_luau_net_deliver(G.h, 0, 0, 2, v, 3), "NaN refused");
    CHECK(!nx_luau_net_deliver(G.h, 0, 5, 2, v, 3), "bad slot refused");
    CHECK(!nx_luau_net_deliver(G.h, 0, 0, 2, v, 2), "bad count refused");
    ev_simple(NX_EV_MAP_START);
    {
        unsigned char *buf;
        size_t len;
        nx_luau_store_export(G.h, 0, &buf, &len);
        CHECK(len > 8 && buf[4] == 2, "net handler and late define ran");
        free(buf);
    }
    CHECK(running(1), "non-net mod");
    finish();

    reset();
    add_file(0, "scripts/main.luau",
             "for i = 1, 14 do net.define('m' .. i, {a = 'u8'}) end\n"
             "local depth = 0\n"
             "local function options() return setmetatable({}, {__index = function()\n"
             "  depth += 1\n"
             "  if depth < 6 then pcall(net.define, 'n' .. depth, {a = 'u8'}, options()) end\n"
             "  return true\n"
             "end}) end\n"
             "assert(not pcall(net.define, 'last', {a = 'u8'}, options()))\n"
             "local same = setmetatable({}, {__index = function() pcall(net.define, 'same', {a = 'u8'}) end})\n"
             "assert(not pcall(net.define, 'same', {a = 'u8'}, same))\n"
             "assert(not pcall(net.define, 'more', {a = 'u8'}))\n");
    add_file(1, "scripts/main.luau", "store.set('here', true)\n");
    start(2, NULL, 3);
    nx_luau_run_main(G.h);
    CHECK(running(0) && running(1), "options that define messages themselves");
    CHECK(nx_luau_net_schema_count(G.h, 0) == NX_NET_NAMES_MAX && G.ndefined == NX_NET_NAMES_MAX,
          "never more than 16 messages");
    finish();
}

static void test_random(void)
{
    char a[64], b[64];
    int r;
    const char *src = "local s = '' for i = 1, 8 do s = s .. math.random(1, 9) end\n"
                      "math.randomseed(1)\n"
                      "for i = 1, 1000 do local v = math.random(3, 5) assert(v >= 3 and v <= 5) end\n"
                      "for i = 1, 1000 do local v = math.random() assert(v >= 0 and v < 1) end\n"
                      "assert(not pcall(math.random, 5, 1))\n"
                      "assert(not pcall(math.random, 1e300))\n"
                      "assert(math.random(-2147483648, 2147483647) ~= nil)\n"
                      "log.info('seq=' .. s)\n";
    run1(src);
    CHECK(running(0), "random api");
    r = G.loglen[0] > 0 && sscanf(strstr(G.logs[0], "seq="), "seq=%63s", a) == 1;
    finish();
    run1(src);
    r = r && sscanf(strstr(G.logs[0], "seq="), "seq=%63s", b) == 1;
    CHECK(r && strcmp(a, b) == 0, "same seed same sequence");
    finish();
}

#include "horde.inc"
int main(void)
{
    test_rule_replay();
    test_trial_imports();
    test_environment();
    test_tostring();
    test_bytecode();
    test_main_loop();
    test_handler_loop();
    test_clock();
    test_busy_machine();
    test_long_gap();
    test_straight_line();
    test_unsupported();
    test_memory();
    test_unknown_names();
    test_recursion();
    test_patterns();
    test_errors();
    test_error_reports();
    test_require();
    test_alike_words();
    test_alike_keys();
    test_library_calls();
    test_slow_work();
    test_game_waits();
    test_interruptions();
    test_slow_together();
    test_many_handlers();
    test_split_freeze();
    test_stopped_share();
    test_events_of_mods();
    test_give();
    test_entities();
    test_map_reads();
    test_coop_players();
    test_horde();
    test_orders();
    test_view();
    test_order_ray_limits();
    test_damage_orders();
    test_queued_damage();
    test_run_events();
    test_ghost();
    test_dispatch();
    test_limits();
    test_store();
    test_net();
    test_net_time();
    test_messages_beside_a_busy_script();
    test_guests_stop_no_script();
    test_messages_and_work();
    test_random();
    reset();
    if (failures) {
        printf("luau tests: %d failure(s)\n", failures);
        return 1;
    }
    printf("luau tests: all passed\n");
    return 0;
}
