#define NX_LUAU_NET_NAMESPACED
#include "nx_menu.h"
#include "../../src/get/nx_job.h"
#include "../../src/online/nx_call.h"
#include "../../src/online/nx_online.h"
#include "../../src/online/nx_signin.h"
#include "nx_loader.h"
#include "nx_moving.h"
#include "mod_match.h"
#include "mod_online.h"
#include "net_int.h"
#include "engine_gamedata.h"
#include "mod_coop.h"
#include "mod_coop_rows.h"
#include "mod_replica.h"
#include <math.h>
#include <assert.h>
#include <errno.h>
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <direct.h>
#include <windows.h>
#define make_dir(p) _mkdir(p)
#else
#include <sys/file.h>
#include <sys/stat.h>
#include <unistd.h>
#define make_dir(p) mkdir(p, 0700)
#endif

typedef struct {
    unsigned char padding, dead, asleep;
    float yaw;
} fake_actor;
static fake_actor actor;
static unsigned generation, spawn_count;
static float jump_speed = 13.5f, outgoing = 1.0f, boss_ratio = 1.0f;
static int32_t difficulty = 3, creeps = 200;
static uint8_t switches[4] = {0, 45, 67, 89};
static nx_beast_override beast_override;
static void (*ready)(void);
static unsigned disabled_lines;
static const char *const live_rows[] = {
    "ent.spawned", "save.loaded", "map.load_end",  "ent.type",  "ent.id",
    "ent.list",    "ent.dead",    "ent.type_name", "ent.freed", "ent.by_id"};

static nx_engine_sink engine_sink;
static void *engine_user;
static uint8_t jump_key, other_key;
static int32_t console_open;
static int final_death;
static float view_matrix[16], projection[16];
static unsigned logs;
static unsigned traces;
static char last_trace[512];
static char stop_lines[512], error_lines[1024];
static unsigned removed;
static uint32_t end_title[7] = {0, 0, 0, 0, 0, 0, 15};
static int32_t screen_size[2] = {1024, 768};
static int draw_calls, selection;
static uint32_t save_titles[9][7], save_notes[9][7];
static int save_picture, pending_slot, mouse_tick, mouse_pressed;
static uint8_t mouse_down;
static unsigned char save_used[9];
static char slot_title[49];
static char texts[64][80];
static unsigned text_count, box_count;
static int laying_out;
static struct {
    float x, y, w, h;
    uint32_t id;
    char text[sizeof texts[0]];
} boxes[80];
static unsigned registrations;
static char script_bytes[512];
static char *opened;
static int moods, game_state;
static int reading_script, menu_skill;
static const nx_hook_bind *binding(const nx_module *m, const char *id);
static int menu_open = 1, menu_page = 0, over;
static const nx_addr_entry gd[] = {
    {.id = "player.jump_speed",
     .kind = NX_K_GD,
     .type = NX_T_F32,
     .writable = 1,
     .min = 0,
     .max = 25},
    {.id = "game.skill", .kind = NX_K_DATA, .type = NX_T_I32},
    {.id = "skill.player_dmg", .kind = NX_K_DATA, .type = NX_T_F32, .writable = 1},
    {.id = "skill.max_creep", .kind = NX_K_DATA, .type = NX_T_I32, .writable = 1},
    {.id = "skill.run_and_gun", .kind = NX_K_DATA, .type = NX_T_U8, .writable = 1},
    {.id = "skill.boss_health_ratio", .kind = NX_K_DATA, .type = NX_T_F32, .writable = 1},
    {.id = "skill.auto_respawn", .kind = NX_K_DATA, .type = NX_T_I32, .writable = 1},
};
static const nx_addr_table table = {.entries = gd, .n = NX_COUNT(gd)};
#ifndef _WIN32
static int8_t pellets = 12, magazine[] = {12, 12, 11}, wrong_wait = 19;
static int32_t reserve = 150, boots = 4500, boots_kept = 4500, rounds = 12, fuse = 150, hp_start = 200;
static double stock_reach = 32, stock_health = 200;
static float stock_delay = 100, stock_hp = 200;
static uintptr_t reach_cell, delay_cell, hp_cell, health_cell;
static unsigned code_writes;
static int fail_health;
static const nx_addr_entry numbers[] = {
    {.id = "gun_shotgun.pellets", .kind = NX_K_NUM, .mode = NX_NUM_HERE, .type = NX_T_I8, .addr = 101, .min = 1, .max = -1},
    {.id = "gun_shotgun.magazine", .kind = NX_K_NUM, .mode = NX_NUM_HERE, .type = NX_T_I8, .addr = 102, .min = 1},
    {.id = "gun_shotgun.magazine.2", .kind = NX_K_NUM, .mode = NX_NUM_HERE, .type = NX_T_I8, .addr = 103, .min = 1},
    {.id = "gun_shotgun.magazine.3", .kind = NX_K_NUM, .mode = NX_NUM_HERE, .type = NX_T_I8, .addr = 104, .min = 1, .max = -1},
    {.id = "gun_shotgun.loaded", .kind = NX_K_NUM, .mode = NX_NUM_HERE, .type = NX_T_I32, .addr = 105, .min = 1},
    {.id = "gun_tool.wait", .kind = NX_K_NUM, .mode = NX_NUM_HERE, .type = NX_T_I8, .addr = 106, .min = 1},
    {.id = "gun_tool.reach", .kind = NX_K_NUM, .mode = NX_NUM_CELL, .type = NX_T_F64, .addr = 107, .min = 0.2},
    {.id = "gun_launcher.fuse", .kind = NX_K_NUM, .mode = NX_NUM_CELL, .type = NX_T_F32, .addr = 108, .min = 88.0 / 238, .max = 12},
    {.id = "gun_launcher.fuse.2", .kind = NX_K_NUM, .mode = NX_NUM_HERE, .type = NX_T_I32, .addr = 109, .min = 150.0 / 238},
    {.id = "gun_pistol.ammo_max", .kind = NX_K_NUM, .mode = NX_NUM_LIVE, .type = NX_T_I32, .addr = 110, .min = 1},
    {.id = "player.start_health", .kind = NX_K_NUM, .mode = NX_NUM_CELL, .type = NX_T_F32, .addr = 111, .min = 1},
    {.id = "player.start_health.2", .kind = NX_K_NUM, .mode = NX_NUM_HERE, .type = NX_T_I32, .addr = 112, .min = 1},
    {.id = "player.start_health.3", .kind = NX_K_NUM, .mode = NX_NUM_CELL, .type = NX_T_F64, .addr = 113, .min = 1},
    {.id = "item_boot.charge", .kind = NX_K_NUM, .mode = NX_NUM_LIVE, .type = NX_T_I32, .addr = 115, .min = 1},
    {.id = "item_boot.charge.2", .kind = NX_K_NUM, .mode = NX_NUM_LIVE, .type = NX_T_I32, .addr = 116, .min = 1},
    {.id = "gun_tool.throw_spread", .kind = NX_K_NUM, .mode = NX_NUM_CELL, .type = NX_T_F64, .addr = 114, .min = 1},
};

int nx_write_code(uint8_t *dst, const uint8_t *src, size_t n)
{
    if (fail_health && dst == (uint8_t *)&health_cell)
        return -1;
    ++code_writes;
    memcpy(dst, src, n);
    return 0;
}
#endif
void nx_engine_after_bind(void (*fn)(void)) { ready = fn; }
void nx_engine_beast_overrides(nx_beast_override fn) { beast_override = fn; }
int nx_engine_beast_ready(int damage)
{
    (void)damage;
    return 1;
}
void *nx_engine_gd_global(uint32_t p, uint32_t n, int write)
{
#ifndef _WIN32
    static double spread = 0.01;
    static uintptr_t spread_cell = (uintptr_t)&spread;
    void *words[] = {&pellets, magazine, magazine + 1, magazine + 2, &rounds, &wrong_wait, &reach_cell,
                     &delay_cell, &fuse, &reserve, &hp_cell, &hp_start, &health_cell, &spread_cell, &boots, &boots_kept};
    if (p >= 101 && p - 101 < NX_COUNT(words))
        return words[p - 101];
#endif
    (void)n;
    (void)write;
    return (void *)(uintptr_t)p;
}
void nx_engine_set_sink(nx_engine_sink sink, void *u)
{
    engine_sink = sink;
    engine_user = u;
}
static int yard_open;
static void yard_api(nx_game_api *a);
void nx_engine_tell(int last)
{
    if (last && final_death) {
        final_death = 0;
        nx_luau_event ev = {.kind = NX_EV_DEATH, .ent = {8, 38}};
        engine_sink(engine_user, &ev, NULL);
    }
}
int nx_engine_damage(nx_game_ent ent, uint32_t who, uint32_t caller, float *amount)
{
    nx_luau_event ev = {.kind = NX_EV_DAMAGE, .str = "other", .ent = ent, .ent2 = {who, 4}, .num = *amount};
    double value = *amount;
    (void)caller;
    if (engine_sink(engine_user, &ev, &value))
        return 0;
    *amount = (float)value;
    return 1;
}
void nx_engine_fill_api(nx_game_api *a)
{
    a->want = NULL;
    if (yard_open)
        yard_api(a);
    if (ready) {
        void (*fn)(void) = ready;
        ready = NULL;
        fn();
    }
}
int nx_engine_actor(nx_game_ent ent, nx_actor *out)
{
    (void)ent;
    (void)out;
    return 0;
}
void (*nx_light_added)(nx_game_ent, const char *);
int nx_engine_glow(nx_game_ent ent, float *rgb, float *rotation, int write, unsigned flags)
{
    (void)ent;
    (void)rgb;
    (void)rotation;
    (void)write;
    (void)flags;
    return 0;
}
size_t nx_engine_actors(int (*want)(const char *kind), unsigned part, unsigned parts, nx_actor *out,
                        size_t cap)
{
    (void)want;
    (void)part;
    (void)parts;
    (void)out;
    (void)cap;
    return 0;
}
int nx_engine_actor_set(const nx_actor *a, unsigned what)
{
    removed += what == NX_ACTOR_REMOVE && a->ent.gen;
    return 0;
}
void nx_engine_frame(nx_ctx *ctx, int map)
{
    (void)ctx;
    (void)map;
}
int nx_engine_param(nx_game_ent ent, char out[65])
{
    (void)ent;
    (void)out;
    return 0;
}
int nx_engine_ridden(nx_game_ent rider, nx_actor *lift)
{
    (void)rider;
    (void)lift;
    return 0;
}
int nx_engine_lift(nx_game_ent ent, nx_lift *l, int write)
{
    (void)ent;
    (void)l;
    (void)write;
    return 0;
}
int nx_engine_frames(nx_game_ent ent) { return (void)ent, 0; }
int nx_engine_wire(nx_game_ent ent, nx_wire *w, int write)
{
    (void)ent;
    (void)w;
    (void)write;
    return 0;
}
int nx_engine_watch_added(nx_added sink_fn) { return sink_fn != NULL; }
void nx_engine_watch_use(int (*want)(const char *kind), nx_use_sink sink_fn)
{
    (void)want;
    (void)sink_fn;
}
int nx_engine_take(nx_game_ent item)
{
    (void)item;
    return 0;
}
int nx_engine_use(nx_game_ent ent, uint32_t who)
{
    (void)ent;
    (void)who;
    return 0;
}
void nx_engine_map_reset(void) {}
static int rests;
static int scenery_rest;
void nx_engine_scenery_rest(int rest)
{
    assert(rest == !scenery_rest);
    scenery_rest = rest;
}
void nx_engine_beasts_rest(int rest)
{
    assert(rest == !(rests % 2));
    ++rests;
}
void nx_engine_beast_watch(const nx_beast_watch *w) { (void)w; }
int nx_engine_is_beast(const char *kind) { return !strcmp(kind, "xWasp"); }
size_t nx_engine_beasts(nx_game_ent *out, size_t cap) { return (void)out, (void)cap, 0; }
int nx_engine_pose(nx_game_ent e, nx_pose *out) { return (void)e, !out; }
int nx_engine_pose_set(nx_game_ent e, const nx_pose *p) { return (void)e, !p; }
int nx_engine_look(nx_game_ent e, nx_look *l, int write) { return (void)e, (void)write, !l; }
int nx_engine_hold(nx_game_ent e, int hide) { return (void)e, (void)hide, 0; }
int nx_engine_move(nx_game_ent e, const float pos[3], float rise) { return (void)e, (void)rise, !pos; }
int nx_engine_let_go(nx_game_ent e, int asleep) { return (void)e, (void)asleep, 0; }
int nx_engine_beast_end(nx_game_ent e, int how, uint32_t who) { return (void)e, (void)how, (void)who, 0; }
int nx_engine_beast_lay(nx_game_ent e) { return (void)e, 0; }
int nx_engine_beast_hurt(nx_game_ent e, float damage, uint32_t who, int part)
{
    return (void)e, (void)damage, (void)who, (void)part, 0;
}
int nx_engine_beast_bleed(nx_game_ent e, float damage, uint32_t who, int silent)
{
    return (void)e, (void)damage, (void)who, (void)silent, 0;
}
int nx_engine_beast_make(const char *kind, const nx_pose *p, nx_game_ent *out) { return !kind && !p && !out; }
int nx_engine_fire(nx_game_ent e, const nx_shot *shot, nx_game_ent *made) { return (void)e, (void)made, !shot; }
void nx_engine_spare(uint32_t flags, uint32_t bits) { (void)flags, (void)bits; }
int nx_engine_play(nx_game_ent e, const char *name, float volume) { return (void)e, (void)volume, !name; }
int nx_engine_player_hurt(float damage, uint32_t who, const float push[3])
{
    return (void)damage, (void)who, !push;
}
int nx_engine_retarget(nx_game_ent e, uint32_t target) { return (void)e, (void)target, 0; }
void nx_engine_kinds(const char *const (*names)[2], size_t n)
{
    assert(n == 73 && !strcmp(names[0][0], "beast_brute") && !strcmp(names[0][1], "xBrute"));
}
static char last_log[512];
void nx_log(const char *fmt, ...)
{
    va_list ap, last;
    va_start(last, fmt);
    vsnprintf(last_log, sizeof last_log, fmt, last);
    va_end(last);
    if (strstr(fmt, "disabled: missing or unverified"))
        ++disabled_lines;
    va_start(ap, fmt);
    if (!strncmp(fmt, "trace_vfs ", 10)) {
        va_list copy;
        va_copy(copy, ap);
        vsnprintf(last_trace, sizeof last_trace, fmt, copy);
        va_end(copy);
        ++traces;
    }
    if (strstr(fmt, "script %s stopped")) {
        size_t used = strlen(stop_lines);
        va_list copy;
        va_copy(copy, ap);
        vsnprintf(stop_lines + used, sizeof stop_lines - used, fmt, copy);
        va_end(copy);
    }
    if (!strncmp(fmt, "script error: ", 14)) {
        size_t used = strlen(error_lines);
        va_list copy;
        va_copy(copy, ap);
        vsnprintf(error_lines + used, sizeof error_lines - used, fmt, copy);
        va_end(copy);
        strncat(error_lines, "\n", sizeof error_lines - strlen(error_lines) - 1);
    }
    vfprintf(stderr, fmt, ap);
    va_end(ap);
    fputc('\n', stderr);
    ++logs;
}
void nx_write_lock(void) {}
void nx_write_unlock(void) {}
void nx_read_lock(void) {}
void nx_read_unlock(void) {}
void nx_menu_presented(void) {}
#ifdef _WIN32
void nx_test_run_open(void) {}
void nx_test_run_menu(void) {}
void nx_test_run_frame(void) {}
#endif
void nx_steps_background(void) {}
static int screen_in_play;
void nx_pages_begin(const char *name) { (void)name; }
void nx_screen_new(int in_play) { screen_in_play = in_play; }
void nx_screen_ours(void) {}
void nx_screen_report(void) {}
void nx_screen_text(double left, double top, double wide, double tall) { (void)left, (void)top, (void)wide, (void)tall; }
static uint32_t map_name[7];
static int furthest = 1, level_records[25][4] = {{1, 4, 2, 8}};
static int off_main;
int nx_main_thread(void) { return !off_main; }
int nx_hook_ok(const char *id)
{
#ifndef _WIN32
    for (size_t i = 0; i < NX_COUNT(numbers); ++i)
        if (!strcmp(numbers[i].id, id))
            return 1;
#endif
    if (!strcmp(id, "episode.find_level") || !strcmp(id, "episode.start") || !strcmp(id, "save.loaded") ||
        !strcmp(id, "save.before_load"))
        return 1;
    for (size_t i = 0; i < NX_COUNT(live_rows); ++i)
        if (!strcmp(live_rows[i], id))
            return 1;
    return nx_addr_of(id) != 0;
}
uint32_t nx_addr_of(const char *id)
{
    if (!strcmp(id, "console.open"))
        return (uint32_t)(uintptr_t)&console_open;
    if (!strncmp(id, "input.", 6))
        return (uint32_t)(uintptr_t)(!strcmp(id, "input.jump") ? &jump_key : &other_key);
    if (!strcmp(id, "view.matrix"))
        return (uint32_t)(uintptr_t)view_matrix;
    if (!strcmp(id, "view.projection"))
        return (uint32_t)(uintptr_t)projection;
    if (!strcmp(id, "ent.by_id") || !strcmp(id, "world.sight"))
        return 1;
    if (!strcmp(id, "ent.dead"))
        return (uint32_t)offsetof(fake_actor, dead);
    if (!strcmp(id, "ent.asleep"))
        return (uint32_t)offsetof(fake_actor, asleep);
    if (!strcmp(id, "ent.ori"))
        return (uint32_t)offsetof(fake_actor, yaw);
    void *globals[] = {&jump_speed, &difficulty, &outgoing, &creeps, switches, &boss_ratio, NULL};
    for (size_t i = 0; i < NX_COUNT(gd); ++i)
        if (!strcmp(id, gd[i].id))
            return (uint32_t)(uintptr_t)globals[i];
    if (!strcmp(id, "menu.open"))
        return (uint32_t)(uintptr_t)&menu_open;
    if (!strcmp(id, "level.end"))
        return (uint32_t)(uintptr_t)&over;
    if (!strcmp(id, "map.title"))
        return (uint32_t)(uintptr_t)end_title;
    if (!strcmp(id, "save.titles"))
        return (uint32_t)(uintptr_t)save_titles;
    if (!strcmp(id, "save.notes"))
        return (uint32_t)(uintptr_t)save_notes;
    if (!strcmp(id, "save.used"))
        return (uint32_t)(uintptr_t)save_used;
    if (!strcmp(id, "save.pending_slot"))
        return (uint32_t)(uintptr_t)&pending_slot;
    if (!strcmp(id, "save.picture"))
        return (uint32_t)(uintptr_t)&save_picture;
    if (!strcmp(id, "ui.screen"))
        return (uint32_t)(uintptr_t)screen_size;
    if (!strcmp(id, "menu.page"))
        return (uint32_t)(uintptr_t)&menu_page;
    if (!strcmp(id, "mouse.tick"))
        return (uint32_t)(uintptr_t)&mouse_tick;
    if (!strcmp(id, "mouse.pressed"))
        return (uint32_t)(uintptr_t)&mouse_pressed;
    if (!strcmp(id, "mouse.down"))
        return (uint32_t)(uintptr_t)&mouse_down;
    if (!strcmp(id, "map.name"))
        return (uint32_t)(uintptr_t)map_name;
    if (!strcmp(id, "game.state"))
        return game_state ? (uint32_t)(uintptr_t)&game_state : 0;
    if (!strcmp(id, "map.reach"))
        return (uint32_t)(uintptr_t)&furthest;
    if (!strcmp(id, "map.records"))
        return (uint32_t)(uintptr_t)level_records;
    if (!strcmp(id, "menu.skill"))
        return (uint32_t)(uintptr_t)&menu_skill;
    return 0;
}
int nx_call_special(const char *id, const char *conv, const uint32_t *a, unsigned n, uint32_t *ret)
{
    (void)ret;
    if (!strcmp(id, "episode.start"))
        return !strcmp(conv, "eax=level") && n == 1 && (a[0] == 37 || !a[0]) && menu_skill == 3;
    return 0;
}
void *nx_game_buffer(const void *data, uint32_t len)
{
    if (reading_script) {
        assert(len < sizeof script_bytes);
        memcpy(script_bytes, data, len);
        script_bytes[len] = 0;
        return script_bytes;
    }
    char *p = malloc(len + 1);
    assert(p);
    memcpy(p, data, len);
    p[len] = 0;
    opened = p;
    return p;
}
int nx_gstr_make(void *p, const char *s, uint32_t n)
{
    uint32_t *w = p;
    char *kept = texts[text_count++ % NX_COUNT(texts)];
    snprintf(kept, sizeof texts[0], "%.*s", (int)n, s);
    memset(p, 0, 28);
    w[5] = n;
    w[6] = n <= 15 ? 15 : n;
    if (n <= 15)
        memcpy(w + 1, s, n);
    else {
#ifdef _WIN32
        w[1] = (uint32_t)(uintptr_t)nx_game_buffer(s, n);
#else
        if (n >= sizeof texts[0])
            return -1;
        w[1] = (uint32_t)(uintptr_t)kept;
#endif
    }
    return 0;
}
void nx_gstr_free(void *p)
{
    uint32_t *w = p;
#ifdef _WIN32
    if (w[6] > 15)
        free((void *)(uintptr_t)w[1]);
#endif
    w[6] = 15;
}
long nx_gstr_read(const void *p, char *out, size_t cap)
{
    const uint32_t *w = p;
    if (!p || w[5] >= cap)
        return -1;
    memcpy(out, w[6] > 15 ? (const void *)(uintptr_t)w[1] : (const void *)(w + 1), w[5]);
    out[w[5]] = 0;
    return (long)w[5];
}
static float number(uint32_t bits)
{
    float f;
    memcpy(&f, &bits, 4);
    return f;
}
static void lay_out(uint32_t id, float x, float y, float w, float h, const void *text)
{
    if (!laying_out)
        return;
    assert(box_count < NX_COUNT(boxes) && nx_gstr_read(text, boxes[box_count].text, sizeof boxes[0].text) > 0);
    if (x < 1 || x + w > 639 || y < 1 || y + h > 474) {
        fprintf(stderr, "\"%s\" leaves the screen: %.0f %.0f %.0f %.0f\n", boxes[box_count].text, x, y, x + w, y + h);
        abort();
    }
    for (unsigned i = 0; i < box_count; ++i)
        if (x < boxes[i].x + boxes[i].w && boxes[i].x < x + w && y < boxes[i].y + boxes[i].h && boxes[i].y < y + h) {
            fprintf(stderr, "\"%s\" lies over \"%s\"\n", boxes[box_count].text, boxes[i].text);
            abort();
        }
    for (unsigned i = 0; id && i < box_count; ++i)
        assert(boxes[i].id != id);
    boxes[box_count].id = id;
    boxes[box_count].x = x, boxes[box_count].y = y, boxes[box_count].w = w, boxes[box_count++].h = h;
}
static int says;
static int within(const float p[3], const float low[3], const float high[3])
{
    return p[0] > low[0] && p[0] < high[0] && p[1] > low[1] && p[1] < high[1] && p[2] > low[2] && p[2] < high[2];
}

static int open_way(const float line[6])
{
    static const float room[2][3] = {{-100, 0, -100}, {100, 300, 100}}, block[2][3] = {{20, 0, -20}, {60, 100, 20}};
    int before = 0;
    for (int i = 0; i <= 2000; ++i) {
        float p[3];
        for (int j = 0; j < 3; ++j)
            p[j] = line[j] + (line[j + 3] - line[j]) * (float)i / 2000;
        int now = within(p, room[0], room[1]) + 2 * within(p, block[0], block[1]);
        if (i && now != before)
            return 0;
        before = now;
    }
    return 1;
}

static const char *archive_text;
static uint32_t freed;

int nx_game_call(const char *id, const uint32_t *a, unsigned n, uint64_t *ret)
{
    if (!strcmp(id, "crt.free")) {
        freed = a[0];
        return 0;
    }
    if (!strcmp(id, "world.sight")) {
        float line[6];
        assert(n == 6);
        memcpy(line, a, sizeof line);
        *ret = open_way(line) ? 1 : 2 * (unsigned)(line[0] == -90);
        return 0;
    }
    if (!strcmp(id, "ui.message")) {
        char line[64];
        assert(n == 7 && nx_gstr_read(a, line, sizeof line) >= 0);
        says += !strncmp(line, "Not saved", 9);
        nx_gstr_free((void *)a);
        return 0;
    }
    if (!strcmp(id, "ui.draw_text") && laying_out) {
        const char *s = texts[(text_count - 1) % NX_COUNT(texts)];
        float w = 0;
        for (size_t i = 0; s[i]; ++i)
            w += (float)nx_glyph_advance(s[i]) * (float)a[9] / 86;
        lay_out(0, (float)a[0], (float)a[1], w, (float)a[9], a + 2);
    }
    if (!strcmp(id, "script.run_text")) {
        uint32_t size = 0;
        assert(n == 7);
        reading_script = 1;
        nx_str28_fn read = (nx_str28_fn)binding(&nx_mod_vfs, "fs.open_read")->handler;
        uint32_t result = read(&size, (void *)a);
        reading_script = 0;
        assert(result == (uint32_t)(uintptr_t)script_bytes && size == strlen(script_bytes));
        moods += !strncmp(script_bytes, "SETMAPBGM pit__", 15) && strstr(script_bytes, "\nSETMAPSKY pit__");
        assert(moods || strstr(script_bytes, "ADDMAP campaign__first\n") || strstr(script_bytes, "ADDMAP pit__floor\n"));
        registrations += !moods;
        return 0;
    }
    if (!strcmp(id, "episode.find_level")) {
        char map[59];
        assert(n == 7 && nx_gstr_read(a, map, sizeof map) >= 0);
        *ret = registrations && !strcmp(map, "campaign__first") ? 37 : 0;
        nx_gstr_free((void *)a);
        return 0;
    }
    if (!strcmp(id, "ent.by_id")) {
        assert(n == 1 && a[0] == 73);
        *ret = (uint32_t)(uintptr_t)&actor;
        return 0;
    }
    if (!strcmp(id, "menu.button")) {
        assert(n == 13);
        ++draw_calls;
        lay_out(a[0], number(a[1]), number(a[2]), number(a[3]), number(a[4]), a + 5);
        assert(!laying_out || (int)strlen(boxes[box_count - 1].text) * 16 * 0.77 <= number(a[3]) - 8);
        *ret = a[0] == (uint32_t)selection;
        nx_gstr_free((void *)(a + 5));
        return 0;
    }
    return -1;
}
uint32_t nx_str28_call(nx_fn orig, uint32_t *size, const void *str)
{
    (void)orig;
    nx_gstr_free((void *)str);
    if (!archive_text)
        return 0;
    *size = 8;
    return (uint32_t)(uintptr_t)archive_text;
}

#ifndef _WIN32
void *nx_file_lock(const char *path)
{
    FILE *f = fopen(path, "ab");
    if (f && flock(fileno(f), LOCK_EX | LOCK_NB)) {
        fclose(f);
        return NULL;
    }
    return f;
}
void nx_file_unlock(void *lock) { assert(!fclose(lock)); }

int nx_file_unlinked(const char *path)
{
    struct stat s;
    return lstat(path, &s) || !S_ISLNK(s.st_mode);
}
uint64_t nx_file_stamp(const char *path)
{
    struct stat s;
    return stat(path, &s) ? 0 : (uint64_t)s.st_mtime;
}
int nx_file_missing(const char *path)
{
    struct stat s;
    return lstat(path, &s) && errno == ENOENT;
}
int nx_file_read(const char *path, size_t cap, unsigned char **out, size_t *len)
{
    FILE *f = fopen(path, "rb");
    *out = NULL;
    *len = 0;
    if (!f)
        return 0;
    assert(!fseek(f, 0, SEEK_END));
    long size = ftell(f);
    assert(size >= 0 && (size_t)size <= cap);
    rewind(f);
    *out = malloc((size_t)size + 1);
    assert(*out && fread(*out, 1, (size_t)size, f) == (size_t)size);
    assert(!fclose(f));
    *len = (size_t)size;
    return 1;
}
size_t nx_file_head(const char *path, void *out, size_t cap)
{
    FILE *f = fopen(path, "rb");
    size_t n = f ? fread(out, 1, cap, f) : 0;
    if (f)
        fclose(f);
    return n;
}
int nx_file_write(const char *path, const void *data, size_t len, int append)
{
    FILE *f = fopen(path, append ? "ab" : "wb");
    if (!f)
        return 0;
    assert(fwrite(data, 1, len, f) == len);
    return !fclose(f);
}
int nx_loose_writable(const char *path)
{
    int had = nx_file_stamp(path) != 0, ok = nx_file_write(path, "", 0, 1);
    return ok && (had || !remove(path));
}
static int no_name;
int nx_save_reachable(const char *path) { return !no_name && nx_file_stamp(path); }
static int remove_file(void *ctx, const char *p)
{
    (void)ctx;
    return nx_file_missing(p) || !remove(p);
}
static int no_writing;
static int write_temp(void *ctx, const char *p, const void *d, size_t n)
{
    (void)ctx;
    return !no_writing && nx_file_write(p, d, n, 0);
}
static int replace_file(void *ctx, const char *a, const char *b)
{
    (void)ctx;
    return !rename(a, b);
}
const nx_save_io nx_file_io = {NULL, remove_file, write_temp, replace_file};
size_t nx_menu_slots(nx_save_context c, nx_menu_slot *s, size_t n)
{
    size_t found = 0;
    for (int i = 0; i < 10 && found < n; ++i) {
        char source[40], path[241];
        snprintf(source, sizeof source, "save/slot%d.sav", i);
        if (nx_save_redirect(1, c, NX_SAVE_SLOT, source, path) == NX_SAVE_REDIRECTED && nx_file_stamp(path))
            s[found++].number = i;
    }
    return found;
}
#endif

static void put(const char *path, const char *s)
{
    FILE *f = fopen(path, "wb");
    assert(f && fwrite(s, 1, strlen(s), f) == strlen(s) && !fclose(f));
}

static void write_campaign_gd(int multiplier)
{
    char body[512];
    snprintf(body, sizeof body,
             "[player]\njump_speed = 6\n[skill.dominator]\nplayerDmg *= %d\nmaxCreep *= 0.5\n"
             "[beast_brute]\nhealth *= 1.5\ndamage *= 2\n[beast_hunter]\nhealth *= 2\n"
             "[beast_spiderfall]\nhealth = 99\n"
             "[gun_shotgun]\npellets *= 2\nmagazine = 8\nloaded = 20\n"
             "[gun_launcher]\nfuse = 119\n[gun_tool]\nreach = 240\nwait = 17\n"
             "[gun_pistol]\nammo_max = 50\n[player]\nstart_health = 300\n", multiplier);
    put("mods/campaign/gamedata/health.gd", body);
}

static void mod(const char *id, const char *extra)
{
    char dir[150], path[170], body[1024];
    snprintf(dir, sizeof dir, "mods/%s", id);
    assert(!make_dir(dir));
    snprintf(path, sizeof path, "%s/mod.txt", dir);
    snprintf(body, sizeof body, "format=1\nid=%s\ntitle=%s\nversion=1.2.3\n%s", id, id, extra);
    put(path, body);
}

static size_t record(const char *id)
{
    for (size_t i = 0; i < nx.set.count; ++i)
        if (!strcmp(nx.set.mods[i].folder, id))
            return i;
    abort();
}

static const nx_hook_bind *binding(const nx_module *m, const char *id)
{
    for (size_t i = 0; i < m->nbinds; ++i)
        if (!strcmp(m->binds[i].id, id))
            return &m->binds[i];
    abort();
}

typedef struct {
    uint32_t words[7];
} gd_path;
static unsigned char packed_file(gd_path path)
{
    char key[241];
    assert(nx_gstr_read(&path, key, sizeof key) >= 0);
    nx_gstr_free(&path);
    if (!strcmp(key, "data/loose.png")) {
        nx_trace_loose_open(key, "rb", 1);
        return 1;
    }
    return !strcmp(key, "data/packed.txt") || !strcmp(key, "data/base.png") ||
           !strcmp(key, "data/map_e1m1/map.mdx4");
}

static void original_episodes(void) {}

static void put_bones(const char *path, uint32_t bones)
{
    static const float pose[] = {0, 0, 0, 0, 0, 0, 1, 1, 1, 1}, box[6], skin[] = {0, 0, 0, 0, 1, 0};
    static const uint32_t one[] = {1, 0, 0, 0, 0}, all = 0x3f800000, zero[4], root[] = {0, UINT32_MAX, 0};
    int skeleton = !strcmp(path + strlen(path) - 5, ".xskb");
    FILE *f = fopen(path, "wb");
    assert(f && fwrite(skeleton ? "SKELBINF004" : "BAX003_2013", 12, 1, f) && fwrite(&bones, 4, 1, f) &&
           fwrite(one, 4, 1, f) && fwrite(zero, 16, 1, f));
    for (uint32_t i = 0; i < bones; ++i)
        assert((!skeleton || fwrite(root, 12, 1, f)) && fwrite(pose, 40, 1, f) &&
               (!skeleton || fwrite(box, 24, 1, f)));
    if (skeleton)
        assert(fwrite("SKINPAR", 8, 1, f) && fwrite(skin, 24, 1, f) && fwrite(one, 20, 1, f) &&
               fwrite(&all, 4, 1, f) && fwrite(zero, 12, 1, f));
    assert(!fclose(f));
}

static void bones_test(void)
{
    unsigned char (*exists)(gd_path) = (unsigned char (*)(gd_path))binding(&nx_mod_vfs, "fs.exists")->handler;
    static const char *const names[] = {"own.xskb", "own_anim.xska", "both.xskb", "both_anim.xska",
                                        "even.xskb", "even_anim.xska", "alone_anim.xska"};
    for (size_t i = 0; i < NX_COUNT(names); ++i) {
        gd_path path;
        char name[64];
        unsigned char *data;
        size_t len;
        int n = snprintf(name, sizeof name, "data/%s", names[i]);
        assert(nx_asset_read(name, (size_t)n, &data, &len));
        free(data);
        assert(!nx_gstr_make(&path, name, (uint32_t)n) && exists(path) == (i > 3));
    }
}

static void trace_test(void)
{
    unsigned char (*exists)(gd_path) =
        (unsigned char (*)(gd_path))binding(&nx_mod_vfs, "fs.exists")->handler;
    const char *names[] = {"data/packed.txt", "data/base.png", "data/loose.png", "data/miss.png"};
    const char *results[] = {"served by mod global", "game archive", "loose file", "missing"};
    for (size_t i = 0; i < NX_COUNT(names); ++i) {
        gd_path path;
        char expected[128];
        unsigned before = traces;
        for (size_t j = 0; j < 2; ++j) {
            assert(!nx_gstr_make(&path, names[i], (uint32_t)strlen(names[i])));
            assert(exists(path) == (i != 3));
        }
        snprintf(expected, sizeof expected, "trace_vfs fs.exists %s path=%s", results[i], names[i]);
        assert(traces == before + 1 && !strcmp(last_trace, expected));
    }
    unsigned before = traces;
    nx_trace_loose_open("data/loose.png", "wb", 1);
    nx_trace_loose_open("save/slot0.png", "rb", 1);
    nx_trace_loose_open("data/loose.png", "rb", 1);
    nx_trace_loose_open("DATA\\LOOSE.PNG", "rb", 1);
    assert(traces == before + 1 && !strcmp(last_trace, "trace_vfs save.path loose file path=data/loose.png"));
    gd_path path;
    uint32_t size;
    assert(!nx_gstr_make(&path, "data/miss.png", 13));
    nx_str28_fn open = (nx_str28_fn)binding(&nx_mod_vfs, "fs.open_read")->handler;
    assert(!open(&size, &path) && !strcmp(last_trace, "trace_vfs fs.open_read missing path=data/miss.png"));

    static const char full[] = "ADDMAP a the next block";
    archive_text = full;
    assert(!nx_gstr_make(&path, "data/map/e3m1/mover.SCRIPT", 26));
    assert(open(&size, &path) == (uint32_t)(uintptr_t)opened && size == 8 && !memcmp(opened, "ADDMAP a", 9));
    assert(freed == (uint32_t)(uintptr_t)full);
    free(opened);
    freed = 0;
    assert(!nx_gstr_make(&path, "data/here.png", 13));
    assert(open(&size, &path) == (uint32_t)(uintptr_t)full && size == 8 && !freed);
    archive_text = NULL;
}

static char restored_map[32];
static int restored_preset, reject_load, loaded_ends;
static float restored_dmg, expected_dmg, expected_jump;
static int32_t restored_creeps, expected_creeps;

static void fake_loaded_map(void)
{
    ++loaded_ends;
    assert(outgoing == expected_dmg && creeps == expected_creeps);
    assert(jump_speed == expected_jump);
    assert((beast_override != NULL) == (strcmp(restored_map, "base") != 0));
    if (beast_override) {
        float hp = 170, max = 170, dmg = 31;
        beast_override("xBrute", NULL, &hp, &max, &dmg);
        assert(hp == 255 && max == 255 && dmg == 62);
    }
}

static void fake_read_slot(gd_path path)
{
    nx_gstr_free(&path);
    assert(!beast_override);
    if (reject_load)
        return;
    nx_campaign_map(restored_map);
    nx_gamedata_map();
    assert(jump_speed == expected_jump && !beast_override);
    difficulty = restored_preset;
    outgoing = restored_dmg;
    creeps = restored_creeps;
#ifndef _WIN32
    boots = boots_kept = 123;
    reserve = 150;
#endif
    binding(&nx_mod_campaign, "map.load_end")->handler();
}

static void nothing(void) {}

static unsigned chosen_maps;
static void choose_nothing(void)
{
    ++chosen_maps;
    game_state = -3;
}

static void read_any_slot(gd_path path)
{
    nx_gstr_free(&path);
    binding(&nx_mod_campaign, "map.load_end")->handler();
}

static void enter(const char *map)
{
    assert(!nx_gstr_make(map_name, map, (uint32_t)strlen(map)));
    ((void (*)(nx_regs *))binding(&nx_mod_campaign, "map.load_begin")->handler)(NULL);
}

static void enter_first(gd_path path)
{
    nx_gstr_free(&path);
    enter("campaign__first");
}

static size_t stored(int slot)
{
    unsigned char *data;
    size_t len;
    assert(nx_luau_store_export(nx.host, (size_t)slot, &data, &len));
    free(data);
    return len;
}

static void write_bytes(const char *path, const void *data, size_t len)
{
    FILE *f = fopen(path, "wb");
    assert(f && fwrite(data, 1, len, f) == len && !fclose(f));
}

static void fake_write_slot(gd_path path)
{
    assert(scenery_rest && rests % 2);
    char physical[241];
    assert(nx_save_redirect(1, nx_save_current(), NX_SAVE_TEMP, "tempsave.sav", physical) == NX_SAVE_REDIRECTED);
    assert(!access(physical, F_OK));
    assert(nx_slot_path(8, physical));
    put(physical, "slot");
    assert(nx_gstr_read(end_title, slot_title, sizeof slot_title) >= 0);
    nx_gstr_free(&path);
}

static void slot_call(const char *id, const char *name)
{
    gd_path str;
    assert(!nx_gstr_make(&str, name, (uint32_t)strlen(name)));
    ((void (*)(gd_path))binding(&nx_mod_campaign, id)->handler)(str);
}

static int mesh_kept(const char *folder, const char *file)
{
    char path[64];
    snprintf(path, sizeof path, "data/mesh_%s/%s", folder, file);
    return nx_early_kept(path);
}

static void hold(const char *path, int on)
{
#ifdef _WIN32
    static HANDLE h;
    if (on)
        assert((h = CreateFileA(path, GENERIC_READ, 0, NULL, OPEN_EXISTING, 0, NULL)) != INVALID_HANDLE_VALUE);
    else
        assert(CloseHandle(h));
#else
    assert(!chmod(path, on ? 0 : 0600));
#endif
}

static void incomplete_save_test(void)
{
    assert(!make_dir("modsaves/campaign/camp/slot4.mod"));
    put("modsaves/campaign/camp/slot4.mod/keep", "keep");
    nx.notice[0] = 0;
    nx_slot_written(4);
    assert(strstr(nx.notice, "Save incomplete") && strstr(nx.notice, "another slot"));
    assert(!remove("modsaves/campaign/camp/slot4.mod/keep") && !rmdir("modsaves/campaign/camp/slot4.mod"));
    nx_slot_written(4);
    assert(!nx.notice[0] && nx_slot_allowed(4));
}

static void unreadable_store_test(void)
{
    static const char path[] = "modsaves/campaign/camp/store.dat";
    static const unsigned char kept[] = {'N', 'X', 'S', '1', 1, 0, 0, 0, 1, 'k', 2};
    int slot = nx.active_slot;
    for (int pass = 0; pass < 3; ++pass) {
        int held = pass < 2;
        unsigned char *data;
        size_t len;
        remove(path);
        assert(nx_file_missing(path) && nx_file_write(path, kept, sizeof kept, 0) && !nx_file_missing(path));
        if (held)
            hold(path, 1);
        nx.active_slot = -1;
        nx_store_live(1);
        nx.active_slot = slot;
        if (!pass)
            nx_store_new_run(slot);
        nx_store_live(1);
        if (held)
            hold(path, 0);
        assert(nx_luau_store_export(nx.host, (size_t)slot, &data, &len) && len == (held ? 8 : sizeof kept));
        free(data);
        nx_store_live(0);
        assert(nx_file_read(path, 512, &data, &len) && len == sizeof kept && !memcmp(data, kept, len));
        free(data);
    }
    put(path, "broken");
    nx_store_new_run(slot);
    nx_store_live(1);
    assert(nx_file_missing(path));
    unsigned char *bad;
    size_t size;
    assert(nx_file_read("modsaves/campaign/camp/store.dat.bad", 512, &bad, &size));
    assert(size == 6 && !memcmp(bad, "broken", 6));
    free(bad);
}

static int fail_store_value;
void *__real_malloc(size_t);
void *__wrap_malloc(size_t size)
{
    if (fail_store_value && size == NX_LUAU_STORE_VALUE_MAX) {
        fail_store_value = 0;
        return NULL;
    }
    return __real_malloc(size);
}

static void store_allocation_test(void)
{
    static const char path[] = "modsaves/campaign/camp/store.dat";
    static const char bad[] = "modsaves/campaign/camp/store.dat.bad";
    static const unsigned char progress[NX_LUAU_STORE_VALUE_MAX - 5] = "progress";
    nx_store_entry entries[] = {
        {.key = {(const unsigned char *)"a", 1}, .value = {.type = NX_STORE_NUMBER, .number = 25}},
        {.key = {(const unsigned char *)"progress", 8},
         .value = {.type = NX_STORE_STRING, .string = {progress, sizeof progress}}}
    };
    unsigned char saved[sizeof progress + 64], counter[32], *data;
    size_t n, kept, len;
    int slot = nx.active_slot;
    assert(nx_store_encode(entries, 2, saved, sizeof saved, &n));
    assert(nx_luau_store_import(nx.host, (size_t)slot, saved, n));
    nx_slot_written(1);
    entries[0].value.number = 37;
    assert(nx_store_encode(entries, 1, counter, sizeof counter, &kept));
    assert(nx_luau_store_import(nx.host, (size_t)slot, counter, kept));
    fail_store_value = 1;
    nx_slot_stores(1);
    assert(!fail_store_value && nx_luau_store_export(nx.host, (size_t)slot, &data, &len));
    assert(len == kept && !memcmp(data, counter, len));
    free(data);

    put(bad, "backup");
    for (int fail = 1; fail >= 0; --fail) {
        nx.active_slot = -1;
        nx_store_live(1);
        nx.active_slot = slot;
        fail_store_value = fail;
        nx_store_live(1);
        assert(!fail_store_value);
        nx_store_live(0);
        assert(nx_file_read(path, sizeof saved, &data, &len) && len == n && !memcmp(data, saved, len));
        free(data);
        assert(nx_file_read(bad, sizeof saved, &data, &len) && len == 6 && !memcmp(data, "backup", len));
        free(data);
        assert(nx_luau_store_export(nx.host, (size_t)slot, &data, &len));
        assert(fail ? len == 8 : len == n && !memcmp(data, saved, len));
        free(data);
    }
}

static void title_test(void)
{
    char out[49];
    const int32_t narrow[2] = {1024, 768}, wide[2] = {2560, 1080};
    nx_title_fit("Ember Station", narrow, out);
    assert(!strcmp(out, "Ember Station"));
    nx_title_fit("The Long Road Home", narrow, out);
    assert(!strcmp(out, "The Long Roa..."));
    nx_title_fit("The Long Road Home", wide, out);
    assert(!strcmp(out, "The Long Road Home"));
    const int32_t screens[][2] = {{1024, 768}, {1280, 720}, {1920, 1080}, {2560, 1600}, {3440, 1440}};
    for (size_t i = 0; i < NX_COUNT(screens); ++i) {
        nx_title_fit("WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW", screens[i], out);
        assert(strstr(out, "WW...") && nx_text_width("END OF ", 7, 32) + nx_text_width(out, strlen(out), 32) <
                                           nx_screen_width(screens[i]) - 8);
    }
}

static void gameplay_lifetime(nx_ctx *ctx)
{
    float hp = 19500, max = hp, dmg = 31;
    unsigned initial_logs = disabled_lines;
    unsigned char *schema;
    size_t n;
    assert(nx_file_read("mods/schema.txt", 32768, &schema, &n));
    char *text = malloc(n + 1);
    assert(text);
    memcpy(text, schema, n);
    text[n] = 0;
    assert(strstr(text, "skill.dominator.maxCreep i32 32 270 200 # ") &&
           strstr(text, "beast_hunter.health f32 1 100000 13000 * bossHealthRatio # ") &&
           !strstr(text, ".autoRespawn ") && !strstr(text, ".stateRatio "));
    free(text);
    free(schema);
    unsigned missing = 42;
    nx_gd_row row;
    nx_gd_binding use;
    for (uint32_t i = 0; nx_gd_v1_key(i, &row, &use); ++i)
        missing += use.places != 0;
    assert(initial_logs == missing);
    nx_campaign_map("campaign__first");
    difficulty = 3;
    outgoing = 2.5f;
    creeps = 200;
    nx_gamedata_map();
    assert(outgoing == 5 && creeps == 100 && beast_override);
    beast_override("xHunter", NULL, &hp, &max, &dmg);
    assert(hp == 39000 && hp == max);
    hp = max = 220;
    beast_override("xSpiderBomb", NULL, &hp, &max, &dmg);
    assert(hp == 220);
    beast_override("xSpiderBomb", "beast_spiderbomb", &hp, &max, &dmg);
    assert(hp == 220);
    beast_override("xSpiderBomb", "beast_spiderfall", &hp, &max, &dmg);
    assert(hp == 99 && hp == max);
    hp = -1;
    max = 170;
    beast_override("xBrute", NULL, &hp, &max, &dmg);
    assert(hp == -1 && max == 170 && dmg == 31);
    hp = 42;
    beast_override("xBrute", NULL, &hp, &max, &dmg);
    assert(hp == 42 && max == 170);
    hp = max = INFINITY;
    beast_override("xBrute", NULL, &hp, &max, &dmg);
    assert(isinf(hp) && isinf(max));
    switches[0] = 1;
    nx_gamedata_map();
    assert(outgoing == 5 && creeps == 100 && switches[0] == 1 && switches[1] == 45);
    char blocked[241], kept[sizeof nx.notice];
    assert(nx_save_redirect(1, nx_save_current(), NX_SAVE_TEMP, "tempsave.sav", blocked) == NX_SAVE_REDIRECTED);
    strcpy(kept, nx.notice);
    assert(!make_dir(blocked));
    slot_call("save.written", "save/slot8.sav");
    assert(says == 1 && strstr(nx.notice, "in the game folder"));
    assert(!strncmp(nx.notice, "Not saved: ", 11) && !nx_file_stamp("modsaves/campaign/camp/slot8.sav"));
    off_main = 1;
    assert(!strcmp(nx_refused_file("save/slot8.png", 1), "NUL"));
    assert(!strcmp(nx_refused_file("save\\slot8.png", 1), "NUL"));
    assert(!strcmp(nx_refused_file("save/slot7.png", 1), "save/slot7.png"));
    off_main = 0;
    assert(!strcmp(nx_refused_file("save/slot8.sav", 0), "save/slot8.sav"));
    slot_call("save.written", "save/slot0.sav");
    assert(says == 2);
    off_main = 1;
    assert(nx_refused_file("save/slot0.sav", 0));
    off_main = 0;
    assert(!nx_refused_file("save/slot0.sav", 0) && nx_refused_file("save/slot0.sav", 0));
    slot_call("save.written", "save/slot0.sav");
    assert(nx_refused_file("settings.conf", 0) && nx_refused_file("save/slot0.sav", 0));
    static const char *const astray[] = {"data5/bgm/../../mods/camp/x/song.ogg", "custom/map_a/..\\..\\mods\\camp\\x.png",
                                         "MODS/camp/x/song.ogg", "data/../save/slot1.sav", "modsaves\\camp\\store.dat",
                                         "./mods/camp/a.png", "\xe9/../mods/camp/a.png", "mods./a.png", "MODSAV~1/a.png",
                                         "c:a.png", "/a.png", "custom/map_a/con.png", ""};
    for (size_t i = 0; i < NX_COUNT(astray); ++i)
        assert(!nx_refused_file(astray[i], 0) && !nx_refused_file(astray[i], 1));
    static const char *const inside[] = {"data5/bgm/song.ogg", "custom/map_\xe9/map.mdx4", "screen/shot 1..2.jpg", "data//a"};
    for (size_t i = 0; i < NX_COUNT(inside); ++i)
        assert(nx_refused_file(inside[i], 0) == inside[i] && nx_refused_file(inside[i], 1) == inside[i]);
    assert(!rmdir(blocked));
#ifndef _WIN32
    no_name = 1;
    slot_call("save.written", "save/slot8.sav");
    assert(!strncmp(nx.notice, "Not saved: ", 11) && !nx_file_stamp("modsaves/campaign/camp/slot8.sav") &&
           !nx_file_stamp(blocked));
    no_name = 0;
    assert(!symlink("none/there", "modsaves/campaign/camp/slot8.sav"));
    slot_call("save.written", "save/slot8.sav");
    assert(!strncmp(nx.notice, "Not saved: ", 11) && !nx_file_missing("modsaves/campaign/camp/slot8.sav") &&
           !remove("modsaves/campaign/camp/slot8.sav"));
    assert(!make_dir("modsaves/campaign/camp/slot8.gdb"));
    slot_call("save.written", "save/slot8.sav");
    assert(nx_file_missing("modsaves/campaign/camp/slot8.gdb.tmp"));
    assert(!rmdir("modsaves/campaign/camp/slot8.gdb") && !remove("modsaves/campaign/camp/slot8.sav"));
#endif
    slot_call("save.written", "save/slot8.sav");
    assert(!nx.notice[0]);
    strcpy(nx.notice, kept);
    assert(access(blocked, F_OK));
    assert(!strcmp(nx_refused_file("save/slot8.png", 1), "save/slot8.png"));
    assert(nx_file_stamp("modsaves/campaign/camp/slot8.gdb"));
    assert(!strcmp(slot_title, "Till I Fal...") && end_title[5] == 14);
    reject_load = 1;
    slot_call("save.loaded", "save/slot8.sav");
    assert(beast_override && !loaded_ends);
    reject_load = 0;
    difficulty = 0;
    outgoing = 5;
    nx_gamedata_map();
    assert(outgoing == 15 && switches[0] == 0 && switches[1] == 45);
    switches[0] = 1;
    restored_dmg = expected_dmg = 5;
    restored_preset = 3;
    restored_creeps = expected_creeps = 100;
    expected_jump = 6;
    strcpy(restored_map, "campaign__first");
    slot_call("save.loaded", "save/slot8.sav");
    assert(loaded_ends == 1 && outgoing == 5 && switches[0] == 1);
    assert(end_title[5] == 14 && !memcmp(end_title + 1, "Till I Fall In", 14));
    nx_gamedata_map();
    assert(outgoing == 5 && creeps == 100);
    strcpy(restored_map, "base");
    expected_dmg = 2.5f;
    expected_creeps = 200;
    expected_jump = 16.875f;
    slot_call("save.loaded", "save/slot8.sav");
    assert(loaded_ends == 2 && !beast_override && ctx->in_level);
    ctx->in_level = 0;
    nx_campaign_map("menu2");
    binding(&nx_mod_campaign, "map.load_end")->handler();
    assert(loaded_ends == 3 && !ctx->in_level);
    nx_campaign_map("campaign__first");
    strcpy(restored_map, "campaign__first");
    expected_jump = 6;
    put("modsaves/campaign/camp/slot9.sav", "stock");
    restored_dmg = 2;
    expected_dmg = 4;
    restored_creeps = 200;
    expected_creeps = 100;
    slot_call("save.loaded", "save/slot9.sav");
    put("modsaves/campaign/camp/slot9.mod", "old modded slot");
    expected_dmg = restored_dmg = 7;
    expected_creeps = restored_creeps = 81;
    slot_call("save.loaded", "save/slot9.sav");
    nx_gamedata_map();
    assert(outgoing == 7 && creeps == 81);
    difficulty = 0;
    nx_mod_gamedata.frame(ctx, 0);
    difficulty = 3;
    nx_gamedata_map();
    assert(outgoing == 14 && creeps == 40 && disabled_lines == initial_logs);
    nx_mod_gamedata.shutdown(ctx);
    write_campaign_gd(3);
    assert(jump_speed == 13.5f);
#ifndef _WIN32
    static nx_addr_entry entries[NX_COUNT(gd) + NX_COUNT(numbers)];
    static const nx_addr_table extended = {.entries = entries, .n = NX_COUNT(entries)};
    memcpy(entries, gd, sizeof gd);
    memcpy(entries + NX_COUNT(gd), numbers, sizeof numbers);
    ctx->table = &extended;
    reach_cell = (uintptr_t)&stock_reach;
    delay_cell = (uintptr_t)&stock_delay;
    hp_cell = (uintptr_t)&stock_hp;
    health_cell = (uintptr_t)&stock_health;
    fail_health = 1;
#endif
    assert(!nx_mod_gamedata.init(ctx));
    nx_engine_fill_api(&nx.api);
#ifndef _WIN32
    assert(!code_writes);
    assert(nx_file_read("mods/schema.txt", 32768, &schema, &n));
    text = calloc(n + 1, 1);
    assert(text);
    memcpy(text, schema, n);
    assert(strstr(text, "gun_shotgun.pellets i32 1 60 13 # ") && strstr(text, "gun_launcher.fuse i32 18 770 238 # "));
    assert(!strstr(text, "gun_tool.wait ") && !strstr(text, "gun_tool.throw_spread "));
    free(text);
    free(schema);
#endif
    restored_dmg = 5;
    expected_dmg = 7.5f;
    restored_creeps = expected_creeps = 100;
    slot_call("save.loaded", "save/slot8.sav");
#ifndef _WIN32
    assert(boots == 4500 && boots_kept == 4500 && reserve == 50);
    assert(hp_start == 200 && hp_cell == (uintptr_t)&stock_hp && health_cell == (uintptr_t)&stock_health);
    fail_health = 0;
#endif
    nx_gamedata_map();
    assert(outgoing == 7.5f && creeps == 100);
#ifndef _WIN32
    assert(hp_start == 200 && nx_gamedata_ratio("player.start_health") == 1);
    assert(wrong_wait == 19 && nx_gamedata_ratio("gun_tool.wait") == 1);
    assert(pellets == 19 && rounds == 8 && !memcmp(magazine, (int8_t[]){8, 8, 7}, 3));
    assert(*(double *)reach_cell == 48 && stock_reach == 32 && nx_gamedata_ratio("gun_tool.reach") == 1.5);
    assert(*(float *)delay_cell == 56 && stock_delay == 100 && fuse == 75);
    assert(nx_gamedata_ratio("gun_launcher.fuse") == 0.5 && nx_gamedata_ratio("missing") == 1);
    reserve = 150;
    nx_mod_gamedata.frame(ctx, 0);
    assert(reserve == 150);
    nx_mod_gamedata.frame(ctx, 1);
    assert(reserve == 50);
    nx_campaign_map("base");
    nx_gamedata_map();
    assert(pellets == 9 && rounds == 6 && reserve == 150 && !memcmp(magazine, (int8_t[]){12, 12, 11}, 3));
    assert(reach_cell == (uintptr_t)&stock_reach && delay_cell == (uintptr_t)&stock_delay && fuse == 150);
    unsigned writes = code_writes;
    nx_gamedata_map();
    assert(writes == code_writes);
    nx_campaign_map("campaign__first");
    nx_gamedata_map();
    magazine[1] = 33;
    nx_gamedata_map();
    assert(!memcmp(magazine, (int8_t[]){12, 33, 11}, 3));
    magazine[1] = 12;
    nx_gamedata_map();
    assert(magazine[0] == 12 && rounds == 12 && pellets == 19);
#endif
}

static int listed(int slot, const char *title, const char *note)
{
    char text[64];
    return nx_gstr_read(save_titles[slot], text, sizeof text) >= 0 && !strcmp(text, title) &&
           nx_gstr_read(save_notes[slot], text, sizeof text) >= 0 && !strcmp(text, note);
}
static void save_list_test(void)
{
    put("modsaves/campaign/camp/slot5.sav", "cave 00:07 <desc>  Thu");
    put("modsaves/campaign/camp/slot6.sav", "no marker");
    nx_campaign_map("campaign__first");
    assert(listed(5, "cave 00:07 ", "  Thu") && listed(6, "no marker", "") && listed(7, "empty", ""));
    assert(save_used[5] && save_used[6] && !save_used[7]);
    save_picture = 5;
    nx_campaign_map("menu2");
    assert(listed(5, "empty", "") && listed(6, "empty", "") && !save_used[5] && save_picture == -1);
}
static char pause_map[64];
static void original_frame(void)
{
    ++draw_calls;
    if (nx.ctx->in_level)
        assert(nx_gstr_read(map_name, pause_map, sizeof pause_map) >= 0);
}
static int drew(const char *want)
{
    char all[NX_COUNT(texts) * sizeof texts[0]] = "";
    for (unsigned i = 0; i < text_count && i < NX_COUNT(texts); ++i)
        sprintf(all + strlen(all), "%s ", texts[i]);
    if (strstr(all, want))
        return 1;
    fprintf(stderr, "no \"%s\" in: %s\n", want, all);
    return 0;
}

static void press(int id)
{
    selection = id < 0 ? 0 : 0x6e7800 + id;
    text_count = 0;
    binding(&nx_mod_menu, "menu.frame")->handler();
    selection = 0;
    text_count = box_count = 0;
    laying_out = 1;
    binding(&nx_mod_menu, "menu.frame")->handler();
    laying_out = 0;
}

#ifdef NX_TEST_DATAGRAMS
static void clicks(void)
{
    nx_fn frame = binding(&nx_mod_menu, "menu.frame")->handler;
    mouse_tick = 500;
    mouse_pressed = 480;
    mouse_down = 0;
    frame();
    assert(!mouse_down);
    mouse_pressed = mouse_tick;
    frame();
    assert(mouse_down);
    ++mouse_tick;
    frame();
    assert(!mouse_down);
    ++mouse_tick;
    frame();
    assert(!mouse_down);
    mouse_pressed = mouse_tick;
    frame();
    mouse_pressed = ++mouse_tick;
    frame();
    assert(mouse_down);
    ++mouse_tick;
    mouse_down = 0;
    frame();
    assert(!mouse_down);
    mouse_tick = mouse_pressed = 0;
    frame();
    assert(!mouse_down);
}
#endif

static unsigned box(const char *text)
{
    for (unsigned i = 0; i < box_count; ++i)
        if (!strcmp(boxes[i].text, text))
            return i;
    for (unsigned i = 0; i < box_count; ++i)
        if (strstr(boxes[i].text, text))
            return i;
    fprintf(stderr, "no box \"%s\"\n", text);
    abort();
}

static void press_and_stay(int id, const char *text, const char *then)
{
    unsigned i = box(text), j;
    float x = boxes[i].x, y = boxes[i].y, w = boxes[i].w, h = boxes[i].h;
    press(id);
    j = box(then);
    assert(x >= boxes[j].x + boxes[j].w || boxes[j].x >= x + w || y >= boxes[j].y + boxes[j].h || boxes[j].y >= y + h);
}

static void type(const char *s)
{
    for (; *s; ++s)
        ((void (*)(int))binding(&nx_mod_menu, "input.text")->handler)(*s);
    press(-1);
}

enum { BACK = 1, CAMPAIGNS = 2, MULTIPLAYER = 3, ENABLE = 10, CONFLICTS = 13, SKILL = 17, NEW = 18, CONTINUE = 19,
       SLOTS = 20, FORWARDED = 81, DIRECT = 82, SAY_YES = 92, SAY_NO = 93, HOST = 37, JOIN = 38, OTHER_FIELDS = 43, CLEAR_FIELD = 51, NOT_LOADED = 53, SWITCH_OFF = 54, YES = 60, NO = 61, FIRST_MOD = 100, FIRST_CAMPAIGN = 400,
       FIRST_SLOT = 500, NEXT = 91 };

static void pages_test(nx_ctx *ctx)
{
    size_t station = record("campaign");
    nx.set.mods[station].enabled = 1;
    put("modsaves/campaign/camp/slot0.sav", "hall 01:20 <desc>  Fri Dec 25 09:00:00 2026\nSkill: Visitor");
    put("modsaves/campaign/camp/slot5.sav", "cave 00:07 <desc>  Thu Dec 24 16:15:32 2026\nSkill: Pushover");
    snprintf(nx.skipped[0], sizeof nx.skipped[0], "Nested Mod: put it right");
    nx.skipped_count = 1;
    press(-1);
    assert(drew("Mods (") && drew("Not loaded (1)") && drew("the lower one wins"));
    press(94);
    press(-1);
    assert(drew("Quality") && drew("> Normal"));
    int run_mode = ctx->test_run;
    ctx->test_run = NX_RUN_AUTHOR;
    press(-1);
    assert(drew("> High"));
    ctx->test_run = run_mode;
    press(98);
    press(-1);
    assert(drew("> High") && nx.set.active.lighting == 4);
    press(97);
    press(BACK);
    press(-1);
    strcpy(nx.set.mods[station].manifest.title, "A campaign with a very long title for the menu");
    press(-1);
    assert(drew("...  1.2.3  warning"));
    strcpy(nx.set.mods[station].manifest.title, "campaign");
    press_and_stay(NOT_LOADED, "Not loaded (1)", "Switch off missing");
    assert(drew("Nested Mod: put it right") && drew("Switch off missing"));
    assert(!make_dir("mods/nested") && nx_menu_switch("nested", 1));
    size_t on = nx.set.active.enabled_count;
    press(SWITCH_OFF);
    assert(nx_menu_listed("nested") && !nx_menu_listed("gone"));
    assert(!drew("Switch off missing") && nx.set.active.enabled_count == on - 1 && drew("missing mods are switched off"));
    assert(nx_menu_switch("nested", 0) && !rmdir("mods/nested"));
    press(BACK);
    nx.skipped_count = 0;
    press(FIRST_MOD + (int)station);
    assert(drew("campaign  1.2.3") && !drew("Author") && drew("Place 2 of") && drew("Conflicts (3)"));
    int slot = nx.set.mods[station].slot;
    nx_warn(slot, "line 1");
    nx_warn(slot, "line 2");
    nx_warn(slot, "line 2");
    press(-1);
    assert(drew("map first") && drew("Script stopped") && drew("line 2") && !drew("more, see"));
    nx_warn(slot, "line 3");
    press(-1);
    assert(drew("line 1") && !drew("line 2") && drew("and 2 more, see mods/loader.log"));
    press(CONFLICTS);
    assert(drew("data/shared.txt: global wins over campaign") && drew("data/honest_mod _game .txt: global wins over campaign") &&
           drew("player.jump_speed: global wins") &&
           !drew("packed.txt"));
    nx.active_slot = nx.set.mods[station].slot;
    press(-1);
    assert(drew("data/shared.txt: campaign wins over global") && drew("player.jump_speed: campaign wins") &&
           drew("its mod wins over all others"));
    nx.active_slot = -1;
    press(BACK);
    assert(!rename("mods/conflicts.log", "mods/conflicts.tmp"));
    press(CONFLICTS);
    assert(drew("Could not read mods/conflicts.log") && drew("Conflicts (3)"));
    assert(!rename("mods/conflicts.tmp", "mods/conflicts.log"));
    press(CONFLICTS);
    assert(drew("data/shared.txt: global wins over campaign"));
    press(BACK);
    press(BACK);
    press(NEXT);
    press(FIRST_MOD + (int)record("spare_c"));
    assert(drew("Place 10 of"));
    press(BACK);
    assert(drew("spare_c") && drew("Previous") && !drew("Mods changed"));
    press(BACK);
    press(0);
    press(FIRST_MOD + (int)record("broken"));
    assert(drew("mod.txt line 5: expected key = value") && drew("Disable"));
    press(ENABLE);
    assert(!drew("Enable") && nx_menu_toggle(record("broken")));
    press(BACK);
    press(CAMPAIGNS);
    assert(drew("Station"));
    nx.set.mods[station].enabled = 0;
    press(-1);
    assert(drew("not running: campaign, quiet") && drew("Start the game again to play"));
    assert(nx_menu_toggle(station));
    press(-1);
    assert(drew("not running: campaign, quiet") && drew("Its page has Enable"));
    assert(nx_menu_toggle(station));
    nx.set.mods[station].enabled = 1;
    press(FIRST_CAMPAIGN);
    const char *const skills[] = {"Warrior", "Dominator", "Subjugator", "Not that MAXED", "MAXED", "Visitor", "Pushover"};
    for (size_t i = 0; i < NX_COUNT(skills); ++i) {
        press(SKILL);
        assert(drew(skills[i]));
    }
    ctx->in_level = 1;
    press_and_stay(NEW, "New", "Yes");
    assert(drew("End current game?"));
    press(NO);
    assert(drew("Skill: "));
    press_and_stay(CONTINUE, "Continue", "Yes");
    assert(drew("End current game?"));
    press(NO);
    press(SLOTS);
    press_and_stay(FIRST_SLOT, "cave 00:07", "Yes");
    press(NO);
    press(BACK);
    press(CONTINUE);
    press(YES);
    assert(drew("Mods changed since this save") && drew("Skill: "));
    ctx->in_level = 0;
    press(NEW);
    assert(drew("Map first is not in the mod campaign"));
    press(BACK);
    assert(!drew("Map first"));
    press(FIRST_CAMPAIGN);
    press(SLOTS);
    assert(drew("cave 00:07") && drew("Slot 5  Pushover") && drew("Thu Dec 24 16:15") && drew("Quick save") && !drew("shipped"));
    press(FIRST_SLOT);
    assert(drew("Mods changed since this save"));
    press(BACK);
    assert(!drew("Mods changed"));
    press(BACK);
    press(BACK);
    press(MULTIPLAYER);
    assert(drew("Player limit") && nx_session_limit(0) == 25);
    press(826);
    assert(nx_session_limit(0) == 24);
    unsigned char *saved_limit;
    size_t saved_len;
    assert(nx_file_read("mods/players.txt", 8, &saved_limit, &saved_len));
    assert(saved_len == 3 && !memcmp(saved_limit, "24\n", 3));
    free(saved_limit);
    press(827);
    assert(nx_session_limit(0) == 25);
    uint32_t own = nx_net_own_ip();
    char address[16];
    snprintf(address, sizeof address, "%u.%u.%u.%u", own >> 24, own >> 16 & 255, own >> 8 & 255, own & 255);
    press(JOIN);
    assert(drew("Type the short code") && drew("With a short code, no player sees your IP"));
    press(BACK);
    press(HOST);
    assert(drew("Host online") && drew("No player sees your IP address. While Steam"));
    press(FORWARDED);
    assert(drew("The join code contains your IP address, and") && !drew("Start hosting") && (!own || !drew(address)));
    press(SAY_NO);
    assert(drew("Host online"));
    press(FORWARDED);
    press(BACK);
    assert(drew("Host online"));
    press(FORWARDED);
    press(SAY_YES);
    assert(!own || drew(address));
    press(42);
    type("10.0.0.7");
    assert(drew("10.0.0.7") && !drew(address));
    press(32);
    type("10.0.0.8");
    assert(drew("10.0.0.8") && !drew("0.0.0.01"));
    press(33);
    type("34744");
    assert(drew("34744") && !drew("27960"));
    press(32);
    press(33);
    type("4");
    assert(!drew("34744"));
    type("4");
    assert(drew("44"));
    type("\b\b");
    press(34);
    assert(drew("The port must be a number"));
    press(33);
    type("34744");
    press(BACK);
    assert(!drew("The port") && drew("Host online"));
    press(BACK);
    press(JOIN);
    for (const char *changed = "ZT\b"; *changed; ++changed) {
        press(36);
        assert(drew("This is not a whole join code"));
        type((char[]){*changed, 0});
        assert(!nx.notice[0]);
    }
    press(36);
    assert(drew("This is not a whole join code"));
    press(CLEAR_FIELD);
    assert(!nx.notice[0] && drew("Paste"));
    press(36);
    press(OTHER_FIELDS);
    assert(!nx.notice[0] && drew("Session key"));
    assert(drew("27960") && !drew("10.0.0.7"));
    type("10.0.0.9");
    press(45);
    type("12345");
    press(BACK);
    press(HOST);
    press(FORWARDED);
    press(SAY_YES);
    assert(drew("10.0.0.7") && drew("34744"));
    press(BACK);
    press(BACK);
    press(JOIN);
    assert(drew("10.0.0.9") && drew("12345"));
    press(36);
    assert(drew("Check the address"));
    press(OTHER_FIELDS);
    assert(!nx.notice[0] && drew("Paste"));
    press(BACK);
    press(BACK);
    press(BACK);
    menu_page = 3;
    snprintf(nx.notice, sizeof nx.notice, "Mods changed since this save: needs x");
    press(-1);
    assert(!drew("Mods changed"));
    snprintf(nx.notice, sizeof nx.notice, "Mods changed since this save: needs x");
    press(-1);
    assert(drew("Mods changed"));
    menu_page = 4;
    press(-1);
    assert(drew("Only modded saves. Campaign saves: MODS"));
    snprintf(nx.notice, sizeof nx.notice, "Mods changed since this save: needs x");
    press(-1);
    assert(drew("Mods changed") && !drew("Only modded saves"));
    menu_page = 0;
    press(-1);
}

#include "../get/pages.inc"

uint64_t __real_nx_net_now_ms(void);
uint64_t __wrap_nx_net_now_ms(void) { return __real_nx_net_now_ms() + skipped_ms; }
static size_t guests;
static int pretended_way = -1;
int __real_nx_net_way(const nx_net *n, int peer);
int __wrap_nx_net_way(const nx_net *n, int peer) { return pretended ? pretended_way : __real_nx_net_way(n, peer); }
int __real_nx_session_state(void);
int __wrap_nx_session_state(void) { return pretended ? pretended : __real_nx_session_state(); }
const char *__real_nx_session_note(void);
const char *__wrap_nx_session_note(void) { return pretended_note ? pretended_note : __real_nx_session_note(); }
int __real_nx_session_behind(void);
int __wrap_nx_session_behind(void) { return pretended_behind ? pretended_behind : __real_nx_session_behind(); }
int __real_nx_session_code(char out[65]);
int __wrap_nx_session_code(char out[65])
{
    if (!pretended)
        return __real_nx_session_code(out);
    strcpy(out, "ZT-255.255.255.255:65535-WWWWWWWWWWWWWWWWWWWWWWWWWW");
    return 1;
}
size_t __real_nx_session_players(nx_luau_net_peer *out, size_t cap);
size_t __wrap_nx_session_players(nx_luau_net_peer *out, size_t cap)
{
    if (!pretended)
        return __real_nx_session_players(out, cap);
    assert(guests <= cap);
    for (size_t i = 0; i < guests; ++i) {
        out[i] = (nx_luau_net_peer){.id = (uint32_t)i + 2, .ping = 1999};
        static const char *const long_names[] = {"Badger Blue Mountain", "Badger Gold Mountain", "Silver Badger East", "Silver Badger West",
                                                  "12345678901A123456789012", "12345678901B123456789012"};
        strcpy(out[i].name, i < NX_COUNT(long_names) ? long_names[i] : "WWWWWWWWWWWWWWWWWWWWWWWW");
    }
    return guests;
}
int __real_nx_session_bans(char names[][96], int indices[], int start, int cap);
int __wrap_nx_session_bans(char names[][96], int indices[], int start, int cap)
{
    if (!pretended)
        return __real_nx_session_bans(names, indices, start, cap);
    for (int i = start; i < 20 && i - start < cap; ++i) {
        strcpy(names[i - start], i ? "WWWWWWWWWWWWWWWWWWWWWWWW (nextural.dev)" : "{Kim} (one day)");
        indices[i - start] = i;
    }
    return 20;
}

#include "../online/pages.inc"

#ifdef NX_TEST_DATAGRAMS
static void session_pages_test(nx_ctx *ctx)
{
    enum { RESTART = 985, REVEAL = 31, COPY = 49, BANNED = 48 };
    int restart = nx.restart, left = online.left;
    nx.restart = 1;
    pretended = NX_NET_HOSTING;
    guests = NX_NET_PEERS_MAX - 1;
    ctx->in_level = 1;
    press(1150);
    assert(drew("Players (24)"));
    press(1183);
    assert(drew("Manage player"));
    press(BACK);
    press(BACK);
    assert(drew("Players") && drew("MODS"));
    guests = 0;
    ctx->in_level = 0;
    press(0);
    shows("End the session and restart.");
    pretended = NX_NET_JOINED;
    shows("Leave the session and restart.");
    playing("menu1");
    again_can = 1;
    press(CAMPAIGNS);
    shows("Leave & restart");
    press(RESTART);
    assert(drew("Leave the session and restart?") && !agains);
    job_view.busy = 1;
    press(YES);
    assert(drew("Wait for the download to finish.") && drew("Yes") && !agains && online.left == left);
    job_view.busy = 0;
    press(YES);
    assert(drew("Could not restart.") && drew("Yes") && agains == 1 && online.left == left);
    press(NO);
    assert(agains == 1 && online.left == left);
    press(BACK);
    pretended = NX_NET_HOSTING;
    guests = 1;
    press(RESTART);
    assert(drew("End the session for everyone and restart?") && agains == 1);
    press(YES);
    assert(agains == 2 && online.left == left + 1);
    agains = 0;
    press(BACK);
    again_can = pretended = 0;
    nx.restart = restart;
    static const char *const notes[] = {
        "", "WWWWWWWWWWWWWWWWWWWWWWWW joined.",
        "\"WWWWWWWWWWWWWWWWWWWWWWWW\" could not join: you have the same mods in another order. The other game has a button for it.",
        "WWWWWWWWWWWWWWWWWWWWWWWW cannot follow you: you have different versions of Nextural, and each builds its own "
        "floors here. You both need the same version. Yours is 10.10.10."};
    static const char no_answer[] =
        "No answer. Ask the host for the current join code. If it is the same, ask them to check UDP port 65535.";
    press(0);
    press(MULTIPLAYER);
    pretended_note = no_answer;
    press(-1);
    assert(drew("UDP port 65535.") && drew("The name other players see"));
    for (pretended = 1; pretended <= 3; ++pretended)
        for (size_t i = 0; i < NX_COUNT(notes); ++i)
            for (guests = 0; guests < NX_NET_PEERS_MAX; ++guests)
                for (int in_level = 0; in_level < 2; ++in_level) {
                    pretended_note = notes[i];
                    ctx->in_level = in_level;
                    press(COPY);
                    assert(pretended != 1 || drew("copy the join code."));
                    assert(!*notes[i] || drew(strrchr(notes[i], ' ') + 1));
                }
    pretended = 1;
    guests = NX_NET_PEERS_MAX - 1;
    ctx->in_level = 0;
    press(COPY);
    press(-1);
    assert(drew("copy the join code."));
    skipped_ms = 5001;
    press(-1);
    assert(!nx.notice[0]);
    press(COPY);
    pretended = 3;
    press(-1);
    assert(!nx.notice[0]);
    pretended = 1;
    press(COPY);
    strcpy(nx.notice, "Not saved: ");
    skipped_ms = 10003;
    press(-1);
    assert(drew("Not saved:"));
    skipped_ms = 0;
    nx.notice[0] = 0;
    press(REVEAL);
    assert(drew("Hide join code") && drew("Players (24)") && drew("This game is full (25 of 25)."));
    press(1150);
    shows("Choose a name");
    assert(drew("1999 ms") && !drew("Next"));
    assert(drew("Badger Blue...") && drew("Badger Gold..."));
    assert(drew("...Badger East") && drew("...Badger West"));
    assert(drew("...901A1234...") && drew("...901B1234..."));
    press(1160);
    shows("Badger Blue Mountain");
    press(BACK);
    press(1183);
    shows("Manage player");
    assert(drew("Mute") && drew("Kick") && drew("Ban"));
    press(1151);
    shows("Unmute");
    press(1151);
    --guests;
    shows("This player has left.");
    assert(!drew("Kick") && !drew("Ban"));
    ++guests;
    press(BACK);
    press(BACK);
    press(BANNED);
    assert(drew("Unban WWWWWWWWWWWWWWWWWWWWWWWW (nextural.dev)") && drew("Unban }Kim{ (one day)") && drew("the ban ends after 24 hours."));
    press(NEXT);
    assert(drew("Previous") && drew("Next"));
    press(BACK);
    pretended = 0;
    pretended_note = NULL;
    press(BACK);
    press(BACK);
}
#endif

static void pause_test(nx_ctx *ctx)
{
    char actual[64];
    ctx->in_level = 1;
    nx_campaign_map("campaign__first");
    playing(nx.map);
    press(-1);
    assert(!strcmp(pause_map, "Till I Fall In"));
    assert(nx_gstr_read(map_name, actual, sizeof actual) > 0 && !strcmp(actual, "campaign__first"));
    char *title = nx_slot(nx.active_slot)->manifest.maps[0].title;
    title[0] = 0;
    press(-1);
    assert(!strcmp(pause_map, "first"));
    strcpy(title, "WWWWWWWWWWWWWWWWWWWWWWWW");
    press(-1);
    assert(strstr(pause_map, "...") && nx_text_width(pause_map, strlen(pause_map), 16) <= 220);
    strcpy(title, "Till I Fall In");
    nx_campaign_map("e1m1");
    playing(nx.map);
    press(-1);
    assert(!strcmp(pause_map, "e1m1"));
    ctx->in_level = 0;
    nx_campaign_map("menu2");
    playing(nx.map);
}

static void menu_test(nx_ctx *ctx)
{
    const nx_hook_bind *b = binding(&nx_mod_menu, "menu.frame");
    *b->orig = original_frame;
    assert(!nx_mod_menu.init(ctx));
    menu_open = 0;
    b->handler();
    assert(draw_calls == 1);
    menu_open = 1;
    menu_page = 2;
    b->handler();
    assert(draw_calls == 2);
    menu_page = 0;
    const char *notice = ctx->notice;
    ctx->notice = NX_MSG_SAFE_MODE;
    text_count = 0;
    b->handler();
    assert(draw_calls == 4 && !strncmp(texts[0], "The game crashed", 16));
    ctx->notice = notice;
    selection = 0x6e7800;
    b->handler();
    assert(draw_calls == 6);
    char before[sizeof nx.notice];
    int cut = 0;
    strcpy(before, nx.notice);
    memset(nx.notice, 'W', sizeof nx.notice - 1);
    memcpy(nx.notice, "short words first ", 18);
    text_count = 0;
    b->handler();
    for (unsigned i = 0; i < text_count && i < NX_COUNT(texts); ++i) {
        size_t n = strlen(texts[i]);
        unsigned width = 0;
        if (texts[i][0] != 'W' && texts[i][0] != 's')
            continue;
        for (size_t j = 0; j < n; ++j)
            width += nx_glyph_advance(texts[i][j]);
        assert(width * 14 / 86 <= 600);
        cut += !strcmp(texts[i], "short words first") || !strcmp(texts[i] + n - 4, "W...");
    }
    assert(cut == 2);
    strcpy(nx.notice, before);
}

#ifdef _WIN32
typedef struct {
    uint32_t words[7];
} string28;
static unsigned char miss(string28 p)
{
    nx_gstr_free(&p);
    return 0;
}
static void *test_open(const char *path, const char *mode, int share)
{
    (void)share;
    return fopen(path, mode);
}

static DWORD WINAPI screenshot(void *unused)
{
    const nx_hook_bind *save = binding(&nx_mod_campaign, "save.path");
    FILE *(*open)(const char *, const char *, int) =
        (FILE * (*)(const char *, const char *, int)) save->handler;
    (void)unused;
    FILE *f = open("save/slot3.png", "wb", 0);
    assert(f && fputc('x', f) != EOF && !fclose(f));
    assert(!open("save/../../escape.txt", "wb", 0));
    return 0;
}

static const char checked_mover[] =
    "\nfunc \"setMover\"\nSETMSKIN Door rust 0 0 0\nendfunc\n";

static const char checked_zone[] =
    "<vecsurf><zone spec=\"mover\" type=\"conveyor\" name=\"Door\"/>"
    "<zone spec=\"_____\" type=\"________\" name=\"none\"/></vecsurf>";

static void wine_abi(void)
{
    const nx_hook_bind *exists = binding(&nx_mod_vfs, "fs.exists"),
                       *open = binding(&nx_mod_vfs, "fs.open_read");
    *exists->orig = (nx_fn)miss;
    *binding(&nx_mod_campaign, "save.path")->orig = (nx_fn)test_open;
    nx_campaign_map("campaign__first");
    HANDLE worker = CreateThread(NULL, 0, screenshot, NULL, 0, NULL);
    assert(worker && WaitForSingleObject(worker, 10000) == WAIT_OBJECT_0);
    CloseHandle(worker);
    assert(nx_file_stamp("modsaves/campaign/camp/slot3.png"));
    assert(GetFileAttributesA("save/slot3.png") == INVALID_FILE_ATTRIBUTES);
    assert(GetFileAttributesA("escape.txt") == INVALID_FILE_ATTRIBUTES);
    const char *key = "data/test.script";
    for (int i = 0; i < 1000; ++i) {
        string28 s;
        assert(!nx_gstr_make(&s, key, (uint32_t)strlen(key)));
        assert(((unsigned char (*)(string28))exists->handler)(s) == 1);
        assert(!nx_gstr_make(&s, "data/absent.script", 18));
        assert(!((unsigned char (*)(string28))exists->handler)(s));
    }
    uint32_t size = 0;
    string28 s;
    assert(!nx_gstr_make(&s, key, (uint32_t)strlen(key)));
    char *data = (char *)(uintptr_t)((nx_str28_fn)open->handler)(&size, &s);
    assert(data && size == 8 && !memcmp(data, "IMAGE x\n", 8) && !data[size]);
    free(data);
    key = "custom/map_campaign__first/mover.script";
    assert(!nx_gstr_make(&s, key, (uint32_t)strlen(key)));
    data = (char *)(uintptr_t)((nx_str28_fn)open->handler)(&size, &s);
    assert(data && size == strlen(checked_mover) && !memcmp(data, checked_mover, size + 1));
    free(data);
    key = "custom/map_campaign__first/map.zone";
    assert(!nx_gstr_make(&s, key, (uint32_t)strlen(key)));
    data = (char *)(uintptr_t)((nx_str28_fn)open->handler)(&size, &s);
    assert(data && size == strlen(checked_zone) && !memcmp(data, checked_zone, size + 1));
    free(data);
}
#endif

static int in_map(void *user)
{
    (void)user;
    return 1;
}
static uint32_t actor_generation(void *user, uint32_t id)
{
    (void)user;
    return id == 73 ? generation : 0;
}
static int registered(void *user, const char *kind)
{
    (void)user;
    return !strcmp(kind, "xWasp");
}
static int spawn_actor(void *user, const char *kind, const float pos[3], const float ori[3],
                       nx_game_ent *out)
{
    (void)pos;
    (void)ori;
    assert(registered(user, kind));
    *out = (nx_game_ent){73, ++generation};
    ++spawn_count;
    return 1;
}

static const char *actor_kind(void *user, uint32_t id)
{
    (void)user;
    return id == 73 ? "fixture_kind" : NULL;
}
static int actor_vector(void *user, uint32_t id, float out[3])
{
    (void)user;
    memset(out, 0, 3 * sizeof *out);
    return id == 73;
}
static int actor_hp(void *user, uint32_t id, double *hp)
{
    (void)user;
    *hp = 5;
    return id == 73;
}

static void sync_test(void)
{
    nx_game_api previous = nx.api;
    nx_luau_event event = {.kind = NX_EV_SPAWN, .ent = {73, generation + 1}};
    unsigned char *data;
    size_t len;
    ++generation;
    nx.api.in_map = in_map;
    nx.api.ent_gen = actor_generation;
    nx.api.ent_kind = actor_kind;
    nx.api.ent_pos = nx.api.ent_ori = actor_vector;
    nx.api.ent_hp = actor_hp;
    engine_sink(engine_user, &event, NULL);
    assert(nx_file_read("mods/global/log.txt", NX_LUAU_LOG_FILE_MAX, &data, &len));
    data[len - 1] = 0;
    assert(strstr((char *)data, "synced\tnil\tnil"));
    free(data);
    nx.api = previous;
}

static void replica_test(nx_ctx *ctx, int mod)
{
    nx_addr_entry fields[] = {{.id = "ent.dead", .kind = NX_K_FIELD, .type = NX_T_U8},
                              {.id = "ent.asleep", .kind = NX_K_FIELD, .type = NX_T_U8},
                              {.id = "ent.ori", .kind = NX_K_FIELD, .type = NX_T_F32}};
    nx_addr_table image = {.entries = fields, .n = 3};
    nx_game_api previous = nx.api;
    ctx->table = &image;
    nx.api = (nx_game_api){.in_map = in_map,
                           .spawn = spawn_actor,
                           .ent_gen = actor_generation,
                           .kind_registered = registered};
    nx_net_entity value = {.ori = {90, 0, 0}};
    nx_replica_spawn(NULL, mod, 2, "xWasp", NX_NET_SYNC_ORI, &value);
    nx_replica_step(0);
    assert(!spawn_count);
    nx_replica_step(1);
    assert(spawn_count == 1 && actor.asleep && fabs(actor.yaw - 1.570796) < 0.0001);
    actor.asleep = 0;
    value.ori[0] = 180;
    nx_replica_update(NULL, 2, NX_NET_SYNC_ORI, &value);
    nx_replica_step(1);
    assert(actor.asleep && fabs(actor.yaw - 3.141593) < 0.0001);
    nx_replica_remove(NULL, 2);
    nx_replica_step(0);
    assert(actor.dead);
    actor.dead = 0;
    nx_replica_spawn(NULL, mod, 2, "xWasp", NX_NET_SYNC_ORI, &value);
    nx_replica_step(1);
    assert(spawn_count == 2);
    ++generation;
    nx_replica_reset();
    nx_replica_step(0);
    assert(!actor.dead);
    spawn_count = 0;
    nx_replica_spawn(NULL, mod, 1, "beast_hunter", NX_NET_SYNC_ORI, &value);
    nx_replica_step(1);
    assert(!spawn_count);
    for (int i = 1; i <= NX_NET_ENTITIES_MAX; ++i)
        nx_replica_spawn(NULL, mod, i, "xWasp", NX_NET_SYNC_ORI, &value);
    nx_replica_step(1);
    assert(spawn_count == 1);
    for (int i = 0; i < NX_NET_ENTITIES_MAX; ++i)
        nx_replica_step(1);
    assert(spawn_count == 256);
    nx_replica_reset();
    nx_replica_step(0);
    nx.api = previous;
    ctx->table = &table;
}

static char peer_map[NX_NET_MAP_MAX + 1];
static int peer_stays = 1;

static int peer_map_allowed(void *user, const char *map)
{
    (void)user;
    snprintf(peer_map, sizeof peer_map, "%s", map);
    return peer_stays;
}

static nx_net *peer_new(nx_ctx *ctx, int *net_slot, int *coop_slot)
{
    const char *ids[8];
    unsigned char uses_net[8];
    uint8_t order[8], clash[NX_NET_TAG_LEN], stopped[32] = {0};
    int slots[8];
    nx_net_about abouts[8] = {{{0}, {0}, {0}, {0}, 0}};
    nx_net_config cfg = {.about = abouts};
    int slot = -1;
    for (size_t i = 0; i < nx.set.count; ++i) {
        nx_mod_record *m = &nx.set.mods[i];
        if (!m->enabled)
            continue;
        assert(cfg.nmods < 7);
        order[cfg.nmods] = (uint8_t)cfg.nmods;
        slots[cfg.nmods] = m->slot;
        nx_net_about *a = &abouts[cfg.nabout++];
        strcpy(a->id, m->folder);
        memcpy(a->version, (const uint16_t[3]){m->manifest.version.major, m->manifest.version.minor, m->manifest.version.patch}, sizeof a->version);
        memcpy(a->mark, m->mark, sizeof a->mark);
        a->stopped = (uint8_t)nx_script_stopped(m->slot);
        stopped[0] |= (uint8_t)(nx_script_stopped(m->slot) << cfg.nmods);
        ids[cfg.nmods] = m->folder;
        uses_net[cfg.nmods] = (unsigned char)(m->manifest.net != 0);
        if (uses_net[cfg.nmods])
            slot = cfg.nmods;
        ++cfg.nmods;
    }
    int coop = cfg.nmods++;
    ids[coop] = "_coop";
    uses_net[coop] = NX_NET_WIDE;
    cfg.mod_ids = ids;
    cfg.mod_net = uses_net;
    cfg.cb.map_allowed = peer_map_allowed;
    memcpy(cfg.game_build, ctx->table->exe_sha256, 32);
    for (int i = 0; i < 32; ++i) {
        char hex[] = {nx.hash[i * 2], nx.hash[i * 2 + 1], 0};
        cfg.mod_set_hash[i] = (uint8_t)strtoul(hex, NULL, 16) ^ stopped[i];
    }
    *net_slot = slot;
    *coop_slot = coop;
    nx_net *net = nx_net_create(&cfg);
    nx_net_direct(net, 1);
    for (int i = 1; i < coop; ++i)
        for (int j = i; j && slots[order[j - 1]] > slots[order[j]]; --j) {
            uint8_t later = order[j];
            order[j] = order[j - 1];
            order[j - 1] = later;
        }
    int by_order[8];
    for (int i = 0; i < coop; ++i)
        by_order[i] = slots[order[i]];
    nx_match_tag(by_order, coop, clash);
    nx_net_order_set(net, order, coop, clash);
    return net;
}

static int log_ends(const char *text)
{
    unsigned char *data;
    size_t len, n = strlen(text);
    assert(nx_file_read("mods/global/log.txt", NX_LUAU_LOG_FILE_MAX, &data, &len));
    int found = len >= n && !memcmp(data + len - n, text, n);
    free(data);
    return found;
}

static void put_players(void);
static nx_net *peer_talks(nx_ctx *ctx, int *slot)
{
    int coop;
    nx_net *peer = peer_new(ctx, slot, &coop);
    nx_net_field nonce = {"nonce", NX_NET_U32}, x = {"x", NX_NET_U32};
    assert(peer && *slot >= 0 && nx_net_define(peer, *slot, "hello", &nonce, 1, 1, 1) == 0);
    assert(nx_net_define(peer, *slot, "test", &x, 1, 0, 0) == 1);
    assert(nx_coop_define(peer, coop));
    return peer;
}

static void network_peer(nx_ctx *ctx, const char *invite)
{
    int slot;
    nx_net *peer = peer_talks(ctx, &slot);
    uint32_t ip;
    uint16_t port;
    uint8_t key[16];
    assert(!nx_net_join_code_parse(invite, strlen(invite), &ip, &port, key));
    assert(!nx_net_join(peer, 0, ip, port, key, "Fixture", nx_net_now_ms()));
    nx_net_var v = {0};
    uint64_t until = nx_net_now_ms() + 2500;
    while (nx_net_now_ms() < until && !nx_net_var_get(peer, slot, "value", &v)) {
        nx_mod_net.frame(ctx, 0);
        nx_net_poll(peer, nx_net_now_ms());
        nx_net_flush(peer);
    }
    assert(nx_net_state_get(peer) == NX_NET_JOINED && v.type == NX_NET_VAR_NUM &&
           v.num == 123456789.125);
    nx_net_value arg = {.num = 119};
    assert(nx_net_send(peer, slot, NX_NET_HOST_ID, 0, &arg, 1));
    until = nx_net_now_ms() + 2500;
    while (nx_net_now_ms() < until && !log_ends("RPC received\n")) {
        nx_net_poll(peer, nx_net_now_ms());
        nx_mod_net.frame(ctx, 0);
    }
    assert(log_ends("RPC received\n"));
    until = nx_net_now_ms() + 9000;
    size_t met = 0;
    const nx_met *last = nx_players_met(&met);
    assert(met == 30 && last[0].known && last[0].who.id[15] == 1 && !last[1].known && !strcmp(last[1].who.name, "Player 2"));
    last += 29;
    while (nx_net_now_ms() < until && strcmp(last->who.name, "Fixture")) {
        nx_net_poll(peer, nx_net_now_ms());
        nx_net_flush(peer);
        nx_mod_net.frame(ctx, 0);
        nx_mod_online.frame(ctx, 0);
    }
    int signed_in = 1;
    assert(!strcmp(nx_players_met(&met)->who.name, "Player 1") && met == 30 && !strcmp(last->who.name, "Fixture") && !last->known);
    assert(!strcmp(nx_name_of(2, &signed_in), "Fixture") && !signed_in && !strcmp(nx_name_of(7, &signed_in), "Player"));
    unsigned char *data;
    size_t len;
    assert(nx_file_read("online/players.txt", 4096, &data, &len) && len > 20 && !memcmp(data + len - 11, " - Fixture\n", 11));
    free(data);
    nx_net_leave(peer);
    nx_net_destroy(peer);
}

#ifdef NX_TEST_DATAGRAMS
static int both_until(nx_ctx *ctx, nx_net *peer, int (*done)(nx_net *, const char *), const char *what)
{
    uint64_t until = nx_net_now_ms() + 2500;
    while (nx_net_now_ms() < until && !done(peer, what)) {
        nx_mod_net.frame(ctx, 0);
        nx_net_poll(peer, nx_net_now_ms());
    }
    return done(peer, what);
}

static int peer_told(nx_net *peer, const char *map)
{
    (void)peer;
    return !strcmp(peer_map, map);
}

static int peer_alone(nx_net *host, const char *unused)
{
    nx_net_peer list[NX_NET_PEERS_MAX];
    (void)unused;
    return nx_net_peers(host, list, NX_NET_PEERS_MAX) == 1;
}

static int noted(nx_net *peer, const char *text)
{
    (void)peer;
    return strstr(nx_session_note(), text) != NULL;
}

static int settled(nx_net *peer, const char *unused)
{
    (void)peer;
    (void)unused;
    return nx_session_state() != NX_NET_JOINING;
}

static void floors_hosted(nx_ctx *ctx, const char *seed)
{
    char want[NX_NET_MAP_MAX + 1], invite[65];
    int slot, coop;
    uint32_t ip;
    uint16_t port;
    uint8_t key[16];
    snprintf(want, sizeof want, "pit__%.8s_1", seed);
    enter(want);
    binding(&nx_mod_campaign, "map.load_end")->handler();
    ctx->in_level = 1;
    assert(!nx_session_host("0.0.0.0", "127.0.0.1", 36240) && nx_session_code(invite));
    assert(!nx_net_join_code_parse(invite, strlen(invite), &ip, &port, key));
    nx_net *peer = peer_new(ctx, &slot, &coop);
    assert(peer && nx_coop_define(peer, coop));
    peer_map[0] = 0;
    assert(!nx_net_join(peer, 0, ip, port, key, "Fixture", nx_net_now_ms()));
    snprintf(want, sizeof want, "pit__%.8s_1." NX_VERSION, seed);
    assert(both_until(ctx, peer, peer_told, want) && nx_net_state_get(peer) == NX_NET_JOINED);
    enter("hall__start");
    binding(&nx_mod_campaign, "map.load_end")->handler();
    assert(both_until(ctx, peer, peer_told, "hall__start") && nx_net_state_get(peer) == NX_NET_JOINED);
    peer_stays = 0;
    snprintf(want, sizeof want, "pit__%.8s_2", seed);
    enter(want);
    binding(&nx_mod_campaign, "map.load_end")->handler();
    assert(!strcmp(nx.map, want));
    snprintf(want, sizeof want, "pit__%.8s_2." NX_VERSION, seed);
    assert(both_until(ctx, peer, peer_told, want));
    assert(both_until(ctx, peer, noted, "Fixture cannot follow you: you have different versions of Nextural"));
    assert(strstr(nx_session_note(), "Yours is " NX_VERSION ".") && nx_net_state_get(peer) == NX_NET_NONE);
    peer_stays = 1;
    nx_session_leave();
    ctx->in_level = 0;
    assert(!nx_session_host("0.0.0.0", "127.0.0.1", 36240) && nx_session_code(invite));
    assert(!nx_net_join_code_parse(invite, strlen(invite), &ip, &port, key));
    assert(!nx_net_join(peer, 0, ip, port, key, "Fixture", nx_net_now_ms()));
    assert(both_until(ctx, peer, peer_told, "_lobby") && nx_net_state_get(peer) == NX_NET_JOINED);
    nx_net_leave(peer);
    nx_net_destroy(peer);
    nx_session_leave();
}

static void floors_joined(nx_ctx *ctx)
{
    static const struct {
        const char *map, *note;
    } cases[] = {{"_lobby", NULL},
                 {"hall__start", NULL},
                 {"hall__start." NX_VERSION, "do not have the host's map"},
                 {"pit__89abcdef_7." NX_VERSION, NULL},
                 {"pit__89abcdef_7", "different versions of Nextural"},
                 {"pit__89abcdef_7.0.9.9", "different versions of Nextural"},
                 {"pit__89abcdef_7." NX_VERSION "0", "different versions of Nextural"},
                 {"pit__89abcdef_7." NX_VERSION "." NX_VERSION, "different versions of Nextural"},
                 {"pit__89abcdef_7/." NX_VERSION, "do not have the host's map"},
                 {"pit__89abcdef_0." NX_VERSION, "do not have the host's map"},
                 {"pit__89ABCDEF_7." NX_VERSION, "do not have the host's map"},
                 {"pit__floor." NX_VERSION, "do not have the host's map"},
                 {"gone__89abcdef_7." NX_VERSION, "do not have the host's map"},
                 {"_lobby." NX_VERSION, "do not have the host's map"}};
    for (size_t i = 0; i < 2 * NX_COUNT(cases); ++i) {
        const char *map = cases[i / 2].map, *why = cases[i / 2].note;
        int slot, coop, later = i & 1;
        uint8_t key[16];
        char invite[65], bare[NX_NET_MAP_MAX + 1], name[NX_NET_MAP_MAX + 1];
        nx_net *peer = peer_new(ctx, &slot, &coop);
        assert(peer && nx_coop_define(peer, coop));
        assert(!nx_net_host(peer, 0, 36241, "Old", later ? "_lobby" : map, nx_net_now_ms()));
        assert(!nx_net_session_key(peer, key));
        assert(!nx_net_join_code_format(0x7f000001, 36241, key, invite) && nx_session_join(invite, 0));
        assert(both_until(ctx, peer, settled, NULL));
        if (later) {
            assert(nx_session_state() == NX_NET_JOINED);
            for (int j = 0; j < 4; ++j)
                nx_mod_net.frame(ctx, 0);
            assert(nx_net_map_change(peer, map, 6));
        }
        if (why) {
            assert(both_until(ctx, peer, noted, why) && !nx_session_state());
            assert(both_until(ctx, peer, peer_alone, NULL));
        } else {
            snprintf(bare, sizeof bare, "%.*s", (int)strcspn(map, "."), map);
            uint64_t until = nx_net_now_ms() + 2500;
            do {
                nx_mod_net.frame(ctx, 0);
                nx_net_poll(peer, nx_net_now_ms());
                assert(nx_gstr_read(map_name, name, sizeof name) >= 0);
            } while (strcmp(map, "_lobby") && strcmp(name, bare) && nx_net_now_ms() < until);
            assert(!strcmp(map, "_lobby") || !strcmp(name, bare));
            assert(nx_session_state() == NX_NET_JOINED);
        }
        nx_session_leave();
        nx_net_leave(peer);
        nx_net_destroy(peer);
        enter("menu1");
    }
}

static void lost_test(nx_ctx *ctx)
{
    enum { CANCEL = 30 };
    static const struct {
        int code, keeps, in_level;
        const char *note;
    } cases[] = {{NXN_BYE_ELSEWHERE, 0, 0, "Your account joined this game from another computer."},
                 {NXN_BYE_ELSEWHERE, 0, 1, "from another computer. You play alone now."},
                 {NXN_BYE_TIMEOUT, 1, 0, "Reconnecting automatically..."},
                 {NXN_BYE_TIMEOUT, 1, 1, "Reconnecting automatically..."}};
    press(0);
    press(MULTIPLAYER);
    for (size_t i = 0; i < 2 * NX_COUNT(cases); ++i) {
        int slot, gives_up = i & 1;
        uint8_t key[16];
        char invite[65];
        nx_net *host = peer_talks(ctx, &slot);
        assert(!nx_net_host(host, 0, 36241, "Host", "_lobby", nx_net_now_ms()) && !nx_net_session_key(host, key));
        assert(!nx_net_join_code_format(0x7f000001, 36241, key, invite) && nx_session_join(invite, 0));
        assert(both_until(ctx, host, settled, NULL) && nx_session_state() == NX_NET_JOINED);
        memset(&online, 0, sizeof online);
        online.keeps = cases[i / 2].keeps;
        online.view.step = online.keeps ? NX_ONLINE_JOINED : NX_ONLINE_OFF;
        nx_mod_net.frame(ctx, 0);
        ctx->in_level = cases[i / 2].in_level;
        nxn_kick(host, &host->peers[1], cases[i / 2].code);
        assert(both_until(ctx, host, noted, cases[i / 2].note) && !nx_session_state());
        for (int k = 0; k < 3; ++k)
            nx_mod_net.frame(ctx, 0);
        assert(noted(host, cases[i / 2].note));
        if (online.keeps && gives_up) {
            online.view = (nx_online_view){.step = NX_ONLINE_FAILED, .why = NX_WHY_HOST_AWAY, .returns = 1};
            nx_mod_net.frame(ctx, 0);
            assert(noted(host, cases[i / 2].note));
            online.view.returns = 0;
            nx_mod_net.frame(ctx, 0);
            assert(!strcmp(nx_session_note(), nx_online_line()));
            online.view = (nx_online_view){.step = NX_ONLINE_LOST, .returns = 1};
            nx_mod_net.frame(ctx, 0);
            online.view = (nx_online_view){.step = NX_ONLINE_FAILED, .why = NX_WHY_USED_UP};
            ctx->in_level = 1;
            nx_mod_net.frame(ctx, 0);
            assert(!strcmp(nx_session_note(), "The state of online play. The old way still works."));
        }
        if (online.keeps && !gives_up) {
            shows("Cancel");
            press(CANCEL);
            assert(online.left && !online.view.step);
            nx_mod_net.frame(ctx, 0);
            press(-1);
            assert(drew("You left the session.") && !drew("Reconnecting automatically"));
        }
        nx_net_leave(host);
        nx_net_destroy(host);
        nx_session_leave();
        nx_mod_net.frame(ctx, 0);
        assert(!noted(host, "Reconnecting automatically"));
    }
    ctx->in_level = 0;
    memset(&online, 0, sizeof online);
    press(BACK);
    press(BACK);
}

static int three_until(nx_ctx *ctx, nx_net *host, nx_net *third, const char *what, const char *never)
{
    uint64_t until = nx_net_now_ms() + 4000;
    while (nx_net_now_ms() < until && !noted(host, what)) {
        nx_net_poll(host, nx_net_now_ms());
        nx_net_poll(third, nx_net_now_ms());
        nx_mod_net.frame(ctx, 0);
        assert(!never || !noted(host, never));
    }
    return noted(host, what);
}

static void greetings(nx_ctx *ctx)
{
    uint8_t key[16];
    char invite[65];
    int slot, coop;
    nx_net *host = peer_new(ctx, &slot, &coop), *third = peer_new(ctx, &slot, &coop);
    assert(host && third && nx_coop_define(host, coop) && nx_coop_define(third, coop));
    assert(!nx_net_host(host, 0, 36241, "Old. Ana", "_lobby", nx_net_now_ms()) && !nx_net_session_key(host, key));
    assert(!nx_net_join_code_format(0x7f000001, 36241, key, invite));
    assert(!nx_net_join(third, 0, 0x7f000001, 36241, key, "Third", nx_net_now_ms()));
    assert(!three_until(ctx, host, third, "Third", NULL) && nx_net_state_get(third) == NX_NET_JOINED);
    assert(nx_session_join(invite, 0));
    assert(three_until(ctx, host, third, "You joined the game of \"Old. Ana\" (not signed in).", "Third"));
    nx_net_leave(third);
    assert(three_until(ctx, host, third, "Third left.", NULL));
    assert(!nx_net_join(third, 0, 0x7f000001, 36241, key, "Third", nx_net_now_ms()));
    assert(three_until(ctx, host, third, "Third (not signed in) joined.", NULL));
    nx_net *mine = nx_session_net();
    for (int i = 0; i < NX_NET_PEERS_MAX; ++i)
        if (mine->peers[i].used && mine->peers[i].id != nx_net_self(mine)) {
            mine->peers[i].known = 1;
            memset(mine->peers[i].account, mine->peers[i].id, NX_NET_ACCOUNT_LEN);
            strcpy(mine->peers[i].name, "Kim");
        }
    nxn_refresh_roster(mine);
    nx_mod_net.frame(ctx, 0);
    int guest = 0;
    nx_net_peer list[NX_NET_PEERS_MAX];
    for (int i = nx_net_peers(host, list, NX_NET_PEERS_MAX); i--;)
        if (!strcmp(list[i].name, "Third"))
            guest = list[i].id;
    snprintf(invite, sizeof invite, "%02X%02X Kim was kicked.", guest, guest);
    assert(nx_net_kick(host, guest) && three_until(ctx, host, third, invite, NULL) && nx_net_remove_ban(host, 0));
    nx.set_changed = 1;
    nx_mod_net.frame(ctx, 0);
    nx.set_changed = 0;
    assert(!nx_session_state() && noted(host, "one of your mods stopped"));
    nx_net_destroy(third);
    nx_net_destroy(host);
}

static void joined_from_the_map(nx_ctx *ctx)
{
    uint8_t key[16];
    char invite[65];
    int slot, coop;
    nx_net *peer = peer_new(ctx, &slot, &coop);
    enter("hall__start");
    binding(&nx_mod_campaign, "map.load_end")->handler();
    ctx->in_level = 1;
    assert(peer && nx_coop_define(peer, coop) && !nx_net_host(peer, 0, 36241, "Again", "_lobby", nx_net_now_ms()));
    assert(!nx_net_session_key(peer, key));
    assert(!nx_net_join_code_format(0x7f000001, 36241, key, invite) && nx_session_join(invite, 0));
    assert(both_until(ctx, peer, settled, NULL) && nx_session_lobby());
    nx_mod_net.frame(ctx, 0);
    game_state = 1;
    nx_session_followed();
    assert(nx_net_map_change(peer, "hall__start", 6));
    int came = 0;
    for (uint64_t until = nx_net_now_ms() + 2500; nx_net_now_ms() < until && !came;) {
        nx_net_poll(peer, nx_net_now_ms());
        nx_mod_net.frame(ctx, 0);
        came = nx_session_followed();
    }
    assert(came && !nx_session_lobby());
    nx_session_leave();
    nx_net_leave(peer);
    nx_net_destroy(peer);
    ctx->in_level = 0;
    enter("menu1");
}

static void host_sends_and_goes(nx_ctx *ctx)
{
    static const char kept[] = "NXS1\1\0\0\0\6visits\3\0\0\0\0\0\0\0@";
    uint8_t key[16];
    char invite[65], name[NX_NET_MAP_MAX + 1];
    int slot, coop, hall = nx.set.mods[record("hall")].slot;
    unsigned char *data;
    size_t len;
    nx_net *peer = peer_new(ctx, &slot, &coop);
    assert(!make_dir("modsaves/hall") && !make_dir("modsaves/hall/up"));
    enter("menu1");
    write_bytes("modsaves/hall/up/store.dat", kept, sizeof kept - 1);
    assert(peer && nx_coop_define(peer, coop) && !nx_net_host(peer, 0, 36241, "Brief", "_lobby", nx_net_now_ms()));
    assert(!nx_net_session_key(peer, key));
    assert(!nx_net_join_code_format(0x7f000001, 36241, key, invite) && nx_session_join(invite, 0));
    assert(both_until(ctx, peer, settled, NULL) && nx_session_state() == NX_NET_JOINED);
    for (int i = 0; i < 4; ++i)
        nx_mod_net.frame(ctx, 0);
    assert(nx_net_map_change(peer, "hall__start", 6));
    for (uint64_t until = nx_net_now_ms() + 100; nx_net_now_ms() < until;)
        nx_net_poll(peer, nx_net_now_ms());
    nx_mod_net.frame(ctx, 0);
    assert(!nx_session_over());
    nx_net_leave(peer);
    assert(both_until(ctx, peer, noted, "The next one has a new code."));
    assert(nx_session_over());
    *binding(&nx_mod_menu, "menu.frame")->orig = original_frame;
    menu_open = 1;
    clicks();
    press(0);
    press(MULTIPLAYER);
    press(JOIN);
    press(35);
    type("K7QM");
    press(BACK);
    assert(drew("The name other players see") && !drew("Join the last session again"));
    press(BACK);
    assert(nx_gstr_read(map_name, name, sizeof name) >= 0 && !strcmp(name, "hall__start") && !nx_session_state());
    enter(name);
    assert(nx.active_slot == hall && nx_luau_store_export(nx.host, (size_t)hall, &data, &len));
    assert(len == sizeof kept - 1 && !memcmp(data, kept, len));
    free(data);
    enter("menu1");
    enter(name);
    assert(stored(hall) == 8);
    nx_net_destroy(peer);
    enter("menu1");
}
#endif

static void floor_is(const char *seed, unsigned number, const char *title)
{
    char name[64], want[64];
    assert(nx_gstr_read(map_name, name, sizeof name) >= 0);
    snprintf(want, sizeof want, "pit__%.8s_%u", seed, number);
    assert(!strcmp(name, want) && !strcmp(nx.map, want) && nx_map_present(want) && nx_map_allowed(want));
    assert(nx.active_slot == nx.set.mods[record("pit")].slot);
    binding(&nx_mod_campaign, "map.load_end")->handler();
    assert(nx_gstr_read(end_title, name, sizeof name) >= 0 && !strcmp(name, title));
}

static size_t floor_file(const char *seed, unsigned number, unsigned char **data)
{
    char path[128];
    size_t len = 0;
    int n = snprintf(path, sizeof path, "custom/map_pit__%.8s_%u/map.mdx4", seed, number);
    return nx_asset_read(path, (size_t)n, data, &len) ? len : 0;
}

int nx_floor_ready(uint32_t seed, uint32_t floor);
int nx_floor_build(uint32_t seed, uint32_t floor,
                   int (*each)(void *, const char *, size_t, const unsigned char *, size_t), void *ctx, char *error,
                   size_t cap);

static int served(void *map, const char *name, size_t name_len, const unsigned char *data, size_t len)
{
    char path[128];
    unsigned char *got;
    size_t got_len;
    uint32_t size = 0;
    gd_path asked;
    int n = snprintf(path, sizeof path, "custom/map_%s/%.*s", (const char *)map, (int)name_len, name);
    assert(!nx_gstr_make(&asked, path, (uint32_t)n));
    if (!((unsigned char (*)(gd_path))binding(&nx_mod_vfs, "fs.exists")->handler)(asked) ||
        !nx_asset_read(path, (size_t)n, &got, &got_len)) {
        fprintf(stderr, "%s is not served\n", path);
        return 0;
    }
    assert(!nx_gstr_make(&asked, path, (uint32_t)n));
    ((nx_str28_fn)binding(&nx_mod_vfs, "fs.open_read")->handler)(&size, &asked);
    int same = size == got_len && !memcmp(opened, got, got_len) &&
               (strstr(path, "/mover.script") || (got_len == len && !memcmp(got, data, len)));
    free(opened);
    free(got);
    if (!same)
        fprintf(stderr, "%s is served with other content\n", path);
    return same;
}

static void whole_floor(const char *seed, unsigned number)
{
    char map[64], why[256];
    snprintf(map, sizeof map, "pit__%.8s_%u", seed, number);
    assert(nx_floor_build((uint32_t)strtoul(seed, NULL, 16), number, served, map, why, sizeof why));
}

static char saved_floor[64];

static void enter_saved(gd_path path)
{
    nx_gstr_free(&path);
    enter(saved_floor);
    binding(&nx_mod_campaign, "map.load_end")->handler();
}

static int load_floor(const char *sidecar)
{
    put("modsaves/pit/down/slot2.mod", sidecar);
    game_state = 1;
    nx.notice[0] = 0;
    assert(nx_slot_allowed(2));
    slot_call("save.loaded", "save/slot2.sav");
    assert(!nx.notice[0]);
    binding(&nx_mod_campaign, "map.load_end")->handler();
    return game_state == -3;
}

static const unsigned char dot[] = "\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\1\0\0\0\1\b\0\0\0\0crc."
                                   "\0\0\0\rIDAT\x78\1\1\2\0\xfd\xff\0\0\0\2\0\1crc.\0\0\0\0IENDcrc.";

static const unsigned char beep[] = "RIFF\x28\0\0\0WAVEfmt \x10\0\0\0\1\0\1\0\x40\x1f\0\0\x80\x3e\0\0\2\0\x10\0data"
                                    "\4\0\0\0\0\0\0\0";

static void put_bytes(const char *path, const unsigned char *data, size_t len)
{
    FILE *f = fopen(path, "wb");
    assert(f && fwrite(data, 1, len, f) == len && !fclose(f));
}

static void put_dot(const char *path) { put_bytes(path, dot, sizeof dot - 1); }

static int dot_read(void)
{
    unsigned char *data;
    size_t len;
    int served = nx_asset_read("data/dot.png", 12, &data, &len);
    free(data);
    return served;
}

static void torn_dot(void)
{
    static const char path[] = "mods/global/assets/data/dot.png";
    FILE *f = fopen(path, "r+b");
    assert(f && !fseek(f, 47, SEEK_SET) && fputc('!', f) != EOF && !fclose(f));
    assert(nx_room_take("map.png", NX_CONTENT_PICTURES_MAX - (sizeof dot - 1) - 1, 0) && !dot_read());
    assert(!nx_room_take("map.png", 2, 0));
    put_dot(path);
    assert(!dot_read());
    nx_room_reset();
    assert(!dot_read());
}

static void count_name(void *ctx, const char *name) { *(int *)ctx += *name == 's'; }

static size_t surfaces(char *out, int rows)
{
    size_t n = (size_t)sprintf(out, "<vecsurf>");
    for (int i = 0; i < rows; ++i)
        n += (size_t)sprintf(out + n, "<mesh skin='S%d'/>", i);
    return n + (size_t)sprintf(out + n, "</vecsurf>");
}

static void large_map_format(void)
{
    static char rows[32768];
    size_t n = (size_t)sprintf(rows, "<vecsurf>");
    for (int i = 0; i < 513; ++i)
        n += (size_t)sprintf(rows + n, "<zone type=\"vis\"/>");
    n += (size_t)sprintf(rows + n, "</vecsurf>");
    put("mods/campaign/maps/map_first/many.zone", rows);
    const char *path = "custom/map_campaign__first/map.zone";
    const nx_vfs_entry *source = nx_vfs_resolve(nx.index, path, strlen(path), -1);
    assert(source);
    nx_mod_record *mod = nx_slot(source->slot);
    nx_vfs_entry e = {path, "maps/map_first/many.zone", n, source->slot, 1};
    unsigned char *bytes;
    size_t len;
    assert(mod->manifest.format == 1);
    assert(!nx_checked_read(&e, SIZE_MAX, &bytes, &len) && !bytes && !len);
    mod->manifest.format = 2;
    assert(nx_checked_read(&e, SIZE_MAX, &bytes, &len) && len == n);
    free(bytes);
    mod->manifest.format = 1;
}

static void missing_pictures(void)
{
    static char rows[9000 * 24];
    uint64_t budget = nx_map_check_us;
    int names = 0, before = logs;
    size_t n = surfaces(rows, 9000);
    nx_mod_skins((unsigned char *)rows, n, count_name, &names);
    assert(names == 8191);
    surfaces(rows, 200);
    put("mods/campaign/maps/map_first/map.surf", rows);
    nx_check_maps();
    assert(logs - before == 101);
    nx_map_check_us = 0;
    nx_check_maps();
    assert(logs - before == 102);
    nx_map_check_us = budget;
}

static int admitted(const char *path)
{
    size_t i = 0;
    while (strcmp(nx_vfs_index_at(nx.index, i)->vpath, path))
        ++i;
    return nx.admitted[i];
}

static int sound_opens(const char *path)
{
    gd_path asked;
    uint32_t size = 0;
    assert(!nx_gstr_make(&asked, path, (uint32_t)strlen(path)));
    if (!((nx_str28_fn)binding(&nx_mod_vfs, "fs.open_read")->handler)(&size, &asked))
        return 0;
    free(opened);
    return (int)size;
}

static void sounds_of_a_map(void)
{
    char dynamic[32], library[32], capitals[32], mixed[32];
    size_t len = sizeof beep - 1;
    snprintf(dynamic, sizeof dynamic, "%s_dyn/beep.wav", "data3/sound");
    snprintf(library, sizeof library, "%s/beep.wav", "data3/sound");
    snprintf(capitals, sizeof capitals, "%s_dyn/BEEP.wav", "data3/sound");
    snprintf(mixed, sizeof mixed, "%s_dyn/Beep.wav", "Data3\\sound");
    assert(nx_content_sound(beep, len) == len && nx_content_sound(beep, 5) == 5);
    nx_room_reset();
    assert(nx_room_take(dynamic, NX_CONTENT_SOUNDS_MAX - 3 * len, 0));
    assert(sound_opens(dynamic) && sound_opens(capitals) && dot_read());
    assert(sound_opens(library) && !sound_opens(mixed) && !sound_opens(dynamic));
    assert(admitted(dynamic) == NX_FILE_FULL && !nx_room_take(dynamic, 1, 0));
    nx_room_reset();
    assert(admitted(dynamic) == 1 && sound_opens(dynamic));
    assert(!nx_room_take(dynamic, NX_CONTENT_SOUNDS_MAX - 2 * len + 1, 0));
    assert(nx_room_take(dynamic, NX_CONTENT_SOUNDS_MAX - 2 * len, 0));
    nx_room_reset();
}

static void slow_files(nx_ctx *ctx)
{
    uint64_t budget = nx_start_check_us;
    unsigned char *data;
    size_t len;
    for (nx_start_check_us = 0; nx_start_check_us < 2; ++nx_start_check_us) {
        assert(!nx_mod_filter.init(ctx) && admitted("data/torn.png") && admitted("data/packed.txt"));
        assert(!nx_asset_read("data/torn.png", 13, &data, &len) && nx_asset_read("data/packed.txt", 15, &data, &len));
        assert(!admitted("data/torn.png") && admitted("data/packed.txt"));
        free(data);
        nx_mod_filter.shutdown(ctx);
    }
    nx_start_check_us = budget;
}

static void floor_saves(const char *seed)
{
    unsigned char *data;
    size_t len;
    char now[512], other[512], *at;
    snprintf(saved_floor, sizeof saved_floor, "pit__%.8s_4", seed);
    assert(!make_dir("modsaves/pit") && !make_dir("modsaves/pit/down"));
    enter(saved_floor);
    nx_slot_written(2);
    assert(nx_file_read("modsaves/pit/down/slot2.mod", sizeof now - 1, &data, &len) && len < sizeof now);
    snprintf(now, sizeof now, "%.*s", (int)len, (char *)data);
    free(data);
    *binding(&nx_mod_campaign, "save.loaded")->orig = (nx_fn)enter_saved;
    assert(!load_floor(now) && game_state == 1 && !nx.notice[0]);
    strcpy(other, now);
    assert((at = strstr(other, "floor = ")) != NULL);
    at[8] = at[8] == '0' ? '1' : '0';
    assert(load_floor(other) && strstr(nx.notice, "starts from the beginning"));
    memmove(at, strchr(at, '\n') + 1, strlen(strchr(at, '\n')));
    assert(load_floor(other) && strstr(nx.notice, "starts from the beginning"));
    assert((at = strstr(now, "modset = ")) != NULL);
    at[9] = at[9] == '0' ? '1' : '0';
    put("modsaves/pit/down/slot2.mod", now);
    assert(!nx_slot_allowed(2) && strstr(nx.notice, "files are different"));
    assert((at = strstr(now, "pit 1.2.3")) != NULL);
    at[8] = '2';
    assert(!load_floor(now));
    strcat(now, "mod = gone 1.0.0\n");
    put("modsaves/pit/down/slot2.mod", now);
    assert(!nx_slot_allowed(2) && strstr(nx.notice, "needs gone 1.0.0") && !strstr(nx.notice, "pit 1.2.2"));
}

static int slot_from(const char *now, const char *campaign, const char *global, const char *more)
{
    char text[1024], *at;
    snprintf(text, sizeof text, "%s%s", now, more);
    assert((at = strstr(text, "modset = ")) != NULL);
    at[9] = at[9] == '0' ? '1' : '0';
    assert((at = strstr(text, "mod = campaign 1.2.3")) != NULL);
    memcpy(at + 15, campaign, 5);
    assert((at = strstr(text, "mod = global 1.2.3")) != NULL);
    memcpy(at + 13, global, 5);
    put("modsaves/campaign/camp/slot3.mod", text);
    nx.notice[0] = 0;
    return nx_slot_allowed(3);
}

static void older_saves(void)
{
    unsigned char *data;
    size_t len;
    char now[900];
    assert(nx_file_read("modsaves/campaign/camp/slot3.mod", sizeof now - 1, &data, &len));
    snprintf(now, sizeof now, "%.*s", (int)len, (char *)data);
    free(data);
    assert(slot_from(now, "1.0.0", "1.2.3", "") && slot_from(now, "1.1.0", "1.2.3", "") && !nx.notice[0]);
    assert(!slot_from(now, "1.0.1", "1.2.3", "") && strstr(nx.notice, "needs campaign 1.0.1"));
    assert(!slot_from(now, "1.2.3", "1.2.3", "") && strstr(nx.notice, "files are different"));
    assert(!slot_from(now, "1.2.3", "1.0.0", "") && strstr(nx.notice, "needs global 1.0.0"));
    assert(!slot_from(now, "1.0.0", "1.0.0", "") && strstr(nx.notice, "needs global 1.0.0"));
    assert(!slot_from(now, "1.0.0", "1.2.3", "mod = gone 1.0.0\n") && strstr(nx.notice, "needs gone 1.0.0"));
    put("modsaves/campaign/camp/slot3.mod", now);
}

static int yard_bounds(void *ctx, float low[3], float high[3])
{
    (void)ctx;
    memcpy(low, (float[3]){-150, -50, -150}, 12);
    memcpy(high, (float[3]){150, 400, 150}, 12);
    return 1;
}

static int put_at(float x, float y, float z, float wanted_x, float wanted_y, float wanted_z)
{
    float feet[3] = {0};
    const char *why = nx_author_floor((float[3]){x, y, z}, feet);
    return !why && fabsf(feet[0] - wanted_x) < 1 && fabsf(feet[1] - wanted_y) < 1 && fabsf(feet[2] - wanted_z) < 1;
}

static int not_put(float x, float y, float z, const char *wanted)
{
    float feet[3];
    const char *why = nx_author_floor((float[3]){x, y, z}, feet);
    return why && strstr(why, wanted) != NULL;
}

static int in_yard(void *ctx) { return (void)ctx, 1; }
static int any_kind(void *ctx, const char *kind) { return (void)ctx, kind != NULL; }
static uint32_t same_life(void *ctx, uint32_t index) { return (void)ctx, index == 5 ? 9 : 0; }
static int make_thing(void *ctx, const char *kind, const float pos[3], const float ori[3], nx_game_ent *out)
{
    (void)ctx, (void)kind, (void)pos, (void)ori;
    *out = (nx_game_ent){5, 9};
    return 1;
}

static void yard_api(nx_game_api *a)
{
    a->in_map = in_yard;
    a->kind_registered = any_kind;
    a->ent_gen = same_life;
    a->spawn = make_thing;
    a->map_bounds = yard_bounds;
}

static int in_log(const char *text)
{
    unsigned char *data;
    size_t len;
    assert(nx_file_read("mods/yard/log.txt", NX_LUAU_LOG_FILE_MAX, &data, &len));
    data = realloc(data, len + 1);
    data[len] = 0;
    int count = 0;
    for (const char *at = (char *)data; (at = strstr(at, text)); ++at)
        ++count;
    free(data);
    return count;
}

static void test_author(nx_ctx *ctx)
{
    yard_open = 1;
    ctx->test_run = NX_RUN_AUTHOR;
    mod("yard", "script=scripts/main.luau\nscript_required=1\nnet=host_authority\n[campaign up]\ntitle=Yard\nepisode=up\n"
                "[episode up]\ntitle=Up\nmaps=start ending\n[map start]\ntitle=Start\n");
    assert(!make_dir("mods/yard/maps") && !make_dir("mods/yard/maps/map_start") && !make_dir("mods/yard/scripts"));
    put("mods/yard/maps/map_start/map.mdx4", "map");
    put("mods/yard/scripts/main.luau",
        "net.define('gate',{x='u32'})\non('map_start',function() local n=(store.get('n') or 0)+1 store.set('n',n)\n"
        "log.info('begins '..n) world.spawn('beast_brute',vector.create(0,0,0)) end)\n"
        "on('map_end',function(_,why) log.info('ends '..why) end)\non('ui_draw',function() local t t.x=1 end)\n");
    put("mods/active.txt", "format=1\nenabled=yard\n");
    assert(!nx_mod_mods.init(ctx) && !nx_mod_vfs.init(ctx) && !nx_mod_filter.init(ctx) && !nx_mod_campaign.init(ctx) &&
           !nx_mod_luau.init(ctx) && !nx_mod_net.init(ctx));
    *binding(&nx_mod_campaign, "map.load_end")->orig = nothing;
    *binding(&nx_mod_luau, "frame.hud_drawn")->orig = nothing;
    enter("yard__start");
    binding(&nx_mod_campaign, "map.load_end")->handler();
    assert(ctx->in_level && in_log("begins 1\n") == 1 && !removed);
    menu_open = 0;
    for (int i = 0; i < 3; ++i)
        binding(&nx_mod_luau, "frame.hud_drawn")->handler();
    assert(!strcmp(error_lines, "script error: yard scripts/main.luau:5: attempt to index nil with 'x'\n"));
    assert(nx_author_errors(0) == 3);

    assert(!nx_scripts_again() && !nx_author_errors(0));
    assert(in_log("ends other\n") == 1 && in_log("begins 1\n") == 2 && !in_log("begins 2\n") && removed == 1);
    put("mods/yard/scripts/part.luau", "return { name = 'a new part that makes this file longer' }\n");
    put("mods/yard/scripts/main.luau", "local part=require('part')\non('map_start',function() log.info('with '..part.name)\n"
                                      "error('stop\\nhere') end)\n");
    assert(!nx_scripts_again() && removed == 2 && in_log("with a new part") == 1 && nx_author_errors(0) == 1);
    assert(strstr(error_lines, "\nscript error: yard scripts/main.luau:3: stop\n"));

    put("mods/yard/scripts/main.luau", "local x =\n\n");
    assert(!nx_scripts_again() && nx_author_errors(0) == 1 && strstr(error_lines, "\nscript error: yard scripts/main.luau:3: "));
    assert(nx.set.mods[record("yard")].enabled && !nx.set_changed && nx_script_stopped(0));
    assert(strstr(nx.notice, "mistake in the file"));
    assert(!remove("mods/yard/scripts/main.luau"));
    assert(!nx_scripts_again() && nx_author_errors(0) == 1 &&
           strstr(error_lines, "\nscript error: yard scripts/main.luau:0: cannot read file\n"));
    put("mods/yard/scripts/main.luau", "\033Lua is what compiled code begins with");
    assert(!nx_scripts_again() && nx_author_errors(0) == 1 && nx_script_stopped(0));
    put("mods/yard/scripts/main.luau", "on('map_start',function() log.info('well') end)\n");
    assert(!nx_scripts_again() && !nx_author_errors(0) && in_log("well\n") == 1 && !nx_script_stopped(0) && !nx.notice[0]);
    assert(!nx.warnings[0][0]);

    assert(strstr(nx_session_host("0.0.0.0", "127.0.0.1", 27960), "test your map") &&
           !nx_session_join("ZT-127.0.0.1:27960-AAAAAAAAAAAAAAAAAAAAAAAAAA", 0));
    assert(!make_dir("modsaves") && !make_dir("modsaves/yard") && !make_dir("modsaves/yard/up") && !make_dir("modsaves/yard/up/save"));
    says = 0;
    slot_call("save.written", "save/slot1.sav");
    nx_store_live(0);
    assert(says == 1 && strstr(nx.notice, "writes no saves"));
    assert(nx_file_missing("modsaves/yard/up/slot1.sav") && nx_file_missing("modsaves/yard/up/slot1.mod") &&
           nx_file_missing("modsaves/yard/up/store.dat"));

    assert(put_at(-30, 200, 0, -30, 0, 0) && put_at(0, 200, 0, -12, 0, 0) && put_at(95, 200, 60, 68, 0, 60) && put_at(-95, 1, -95, -68, 0, -68));
    assert(put_at(40, 200, 0, 40, 100, 0));
    assert(not_put(40, 50, 0, "no room") && not_put(0, 340, 0, "outside of all rooms") &&
           not_put(120, 20, 0, "outside of all rooms") && not_put(0, 500, 0, "outside of the map") &&
           not_put(NAN, 0, 0, "outside of the map"));
    nx.api.map_bounds = NULL;
    assert(not_put(0, 200, 0, "cannot be read"));

    nx_author_errors(1);
    error_lines[0] = 0;
    nx_author_error(NULL, 0, "plain\001 words\ntest run: playing yard__start\nscripts/far.luau:12 function go\n", 69);
    nx_author_error(NULL, 0, "scripts/far.luau:12: the same line again", 40);
    nx_author_error(NULL, 0, "CPU budget", 10);
    assert(!strcmp(error_lines, "script error: yard scripts/far.luau:12: plain  words\n"
                                "script error: yard scripts/main.luau:0: CPU budget\n") && nx_author_errors(0) == 3);
    ctx->test_run = 0;
    assert(nx_scripts_again());
    menu_open = 1;
    nx_mod_net.shutdown(ctx);
    nx_mod_luau.shutdown(ctx);
    nx_mod_campaign.shutdown(ctx);
    nx_mod_vfs.shutdown(ctx);
    puts("loader author's run ok");
}

static void test_floors(nx_ctx *ctx)
{
    unsigned char *one, *again;
    char seed[64], other[64], name[64];
    mod("pit", "[campaign down]\ntitle=Pit\nendless=1\nepisode=down\n[episode down]\ntitle=Down\n"
               "maps=floor ending\n[map floor]\ntitle=Floor\n");
    mod("hall", "script=scripts/main.luau\n[campaign up]\ntitle=Hall\nepisode=up\n[episode up]\ntitle=Up\n"
                "maps=start ending\n[map start]\ntitle=Start\n");
    assert(!make_dir("mods/hall/maps") && !make_dir("mods/hall/maps/map_start"));
    put("mods/hall/maps/map_start/map.mdx4", "map");
    assert(!make_dir("mods/hall/scripts"));
    put("mods/hall/scripts/main.luau", "log.info('hall')");
    put("mods/active.txt", "format=1\nenabled=pit\nenabled=hall\n");
    assert(!nx_mod_mods.init(ctx) && !nx_mod_vfs.init(ctx) && !nx_mod_filter.init(ctx) && !nx_mod_campaign.init(ctx));
    assert(nx.set.mods[record("pit")].enabled && !nx.warnings[nx.set.mods[record("pit")].slot][0]);
    *binding(&nx_mod_campaign, "map.load_end")->orig = nothing;
    *binding(&nx_mod_campaign, "map.choose_next")->orig = choose_nothing;
    game_state = -3;
    enter("pit__floor");
    assert(nx_gstr_read(map_name, seed, sizeof seed) >= 0);
    memmove(seed, seed + 5, sizeof seed - 5);
    floor_is(seed, 1, "Floor 1");
    size_t len = floor_file(seed, 1, &one);
    assert(len && moods == 1);
    enter(nx.map);
    floor_is(seed, 1, "Floor 1");
    assert(moods == 1);
    for (unsigned i = 2; i < 5; ++i) {
        uint64_t until = nx_net_now_ms() + 60000;
        while (i > 2 && !nx_floor_ready((uint32_t)strtoul(seed, NULL, 16), i))
            assert(nx_net_now_ms() < until);
        game_state = 1;
        chosen_maps = 0;
        binding(&nx_mod_campaign, "map.choose_next")->handler();
        assert(nx_gstr_read(map_name, name, sizeof name) >= 0 && game_state == -3 && chosen_maps == 1);
        for (int state = -3; state < -1; ++state) {
            game_state = state;
            binding(&nx_mod_campaign, "map.choose_next")->handler();
            nx_campaign_next(NULL);
            assert(chosen_maps == 1 && game_state == state);
        }
        nx_campaign_next(name);
        assert(chosen_maps == 2 && game_state == -3);
        enter(name);
        snprintf(other, sizeof other, "Floor %u", i);
        floor_is(seed, i, other);
        whole_floor(seed, i - 1);
        whole_floor(seed, i);
    }
    assert(!floor_file(seed, 1, &again));
    snprintf(name, sizeof name, "pit__%.8s_1", seed);
    enter(name);
    floor_is(seed, 1, "Floor 1");
    assert(floor_file(seed, 1, &again) == len && !memcmp(one, again, len));
    free(one);
    free(again);
    enter("pit__floor");
    assert(nx_gstr_read(map_name, other, sizeof other) >= 0 && strncmp(other + 5, seed, 8));
    floor_saves(seed);
    assert(!nx_map_allowed("pit__0_1") && !nx_map_allowed("pit__89abcdef_0") && !nx_map_allowed("gone__89abcdef_1"));
#ifdef NX_TEST_DATAGRAMS
    assert(!nx_mod_luau.init(ctx) && !nx_mod_net.init(ctx));
    floors_hosted(ctx, seed);
    floors_joined(ctx);
    host_sends_and_goes(ctx);
    greetings(ctx);
    joined_from_the_map(ctx);
    nx_mod_net.shutdown(ctx);
    nx_mod_luau.shutdown(ctx);
#endif
    nx_mod_campaign.shutdown(ctx);
    nx_mod_vfs.shutdown(ctx);
    puts("loader floors ok");
}

#include "match.inc"
#include "mod_coop_state.h"

static int body_alive(void *ctx, uint32_t id)
{
    (void)ctx;
    return id != 0;
}

static int body_set_hp(void *ctx, uint32_t id, double hp)
{
    (void)ctx;
    (void)id;
    (void)hp;
    return 0;
}

static size_t find_bodies(void *ctx, const char *kind, nx_game_ent *out, size_t cap)
{
    (void)ctx;
    size_t n = !strcmp(kind, "*") ? 258 : 1;
    assert(cap >= n);
    for (uint32_t i = 0; i < n; ++i)
        out[i] = (nx_game_ent){i + 1, i + 11};
    return n;
}

static void find_players(void)
{
    nx_game_ent list[258];
    people[2] = (person){.body = {257, 267}, .hp = 200, .flags = PRESENT};
    for (unsigned up = 0; up <= 1; ++up) {
        if (up)
            people[2].flags |= ALIVE;
        assert(!strcmp(nx.api.ent_kind(NULL, 257), "player"));
        assert(!!nx.api.ent_alive(NULL, 257) == up);
        assert(nx.api.find(NULL, "player", list, 258) == 1 + up);
        assert(nx.api.find(NULL, "player*", list, 258) == 1 + up);
        assert(nx.api.find(NULL, "*", list, 258) == 257 + up);
        for (unsigned i = 0; i < 256 + up; ++i)
            assert(list[i].index == i + 1 && list[i].gen == i + 11);
        assert(list[256 + up].index == 258 && list[256 + up].gen == 268);
    }
    people[2] = (person){0};
}

static int local_player(void *ctx, nx_game_ent *out)
{
    (void)ctx;
    *out = (nx_game_ent){4, 14};
    return 1;
}

static double player_hp;

static int hp_of_player(void *ctx, uint32_t id, double *hp)
{
    (void)ctx;
    *hp = player_hp;
    return id == 4;
}

static void script_events(nx_ctx *ctx)
{
    unsigned char *data;
    size_t len;
    int was = game_state;
    nx_game_api previous = nx.api;
    nx.api.player_get = local_player;
    ctx->in_level = 1;
    nx.api.want(nx.api.ctx, NX_EV_INPUT);
    jump_key = 1;
    for (int i = 0; i < 5; ++i) {
        console_open = i == 2 || i == 3;
        nx_mod_luau.frame(ctx, 1);
        nx_mod_luau.frame(ctx, 0);
    }
    jump_key = 0;
    nx_mod_luau.frame(ctx, 1);
    nx_mod_luau.frame(ctx, 0);
    double amount = 50;
    nx_luau_event hit = {.kind = NX_EV_DAMAGE, .str = "hidden", .ent = {1, 14}, .ent2 = {3, 13}, .num = 50};
    pretended = NX_LNET_JOINED;
    assert(!engine_sink(engine_user, &hit, &amount) && amount == 50);
    hit.str = "local";
    hit.ent2 = (nx_game_ent){4, 14};
    assert(!engine_sink(engine_user, &hit, &amount) && amount == 50);
    hit.str = "stop";
    hit.ent = hit.ent2;
    hit.ent2 = (nx_game_ent){0};
    assert(engine_sink(engine_user, &hit, &amount) && amount == 50);
    pretended = 0;
    assert(engine_sink(engine_user, &hit, &amount));
    nx.api.ent_hp = hp_of_player;
    assert(!engine_sink(engine_user, &hit, &amount) && amount == 50);
    player_hp = 1;
    assert(engine_sink(engine_user, &hit, &amount) && amount == 50);
    nx.api.ent_hp = previous.ent_hp;
    hit.str = "host";
    assert(!engine_sink(engine_user, &hit, &amount) && amount == 7);
    float point[2];
    view_matrix[0] = view_matrix[5] = view_matrix[10] = 1;
    projection[0] = projection[5] = 1;
    projection[11] = -1;
    assert(nx.api.ui_project && nx.api.ui_project(NULL, (float[3]){5, -5, -10}, point));
    assert(point[0] == 0.75f && point[1] == 0.75f);
    assert(!nx.api.ui_project(NULL, (float[3]){0, 0, 10}, point));
    assert(!nx.api.ui_project(NULL, (float[3]){21, 0, -10}, point));
    final_death = 1;
    game_state = -5;
    nx_mod_campaign.frame(ctx, 0);
    nx_mod_luau.frame(ctx, 0);
    assert(!final_death && !ctx->in_level);
    assert(nx_file_read("mods/global/log.txt", NX_LUAU_LOG_FILE_MAX, &data, &len) && len);
    data[len - 1] = 0;
    char *log_text = (char *)data;
    assert(strstr(log_text, "key jump down\n") && strstr(log_text, "key jump up\n"));
    int n = 0;
    for (char *s = log_text; (s = strstr(s, "key jump ")); s += 9)
        ++n;
    assert(n == 4 && !strstr(log_text, "saw hidden") && strstr(log_text, "saw local"));
    char *stop = strstr(log_text, "saw stop");
    assert(stop && strstr(stop + 1, "saw stop") && strstr(log_text, "saw host"));
    char *death = strstr(log_text, "fixture death");
    assert(death && strstr(death, "fixture end"));
    free(data);
    game_state = was;
    nx.api = previous;
    nx_store_live(1);
}

static void test_longest(nx_ctx *ctx)
{
    char body[768] = "[campaign c]\ntitle=Long\nepisode=e\n[episode e]\ntitle=Long\nmaps=", name[64];
    size_t used = strlen(body);
    for (unsigned i = 0; i < NX_EPISODE_MAPS_MAX; ++i)
        used += (size_t)snprintf(body + used, sizeof body - used, "m%u ", i);
    snprintf(body + used, sizeof body - used, "ending\n");
    mod("long", body);
    assert(!make_dir("mods/long/maps"));
    for (unsigned i = 0; i < NX_EPISODE_MAPS_MAX; ++i) {
        snprintf(name, sizeof name, "mods/long/maps/map_m%u", i);
        assert(!make_dir(name));
    }
    put("mods/active.txt", "format=1\nenabled=long\n");
    assert(!nx_mod_mods.init(ctx) && !nx_mod_vfs.init(ctx) && !nx_mod_filter.init(ctx) && !nx_mod_campaign.init(ctx));
    assert(nx.set.mods[record("long")].enabled);
    nx_mod_campaign.shutdown(ctx);
    nx_mod_vfs.shutdown(ctx);
}

static void test_light_switch(void)
{
    nx_light_load();
    nx_lamps.n = 1;
    strcpy(nx_lamps.sources[0].base.name, "Beacon");
    const int rgb[] = {20, 30, 40};
    const uint8_t saved[] = {1, 50, 20, 30, 40, 5};
    assert(nx_light_set(NULL, "Beacon", 50, rgb, 5));
    assert(!nx_light_set(NULL, "Other", 0, NULL, 0));
    assert(!nx_light_set(NULL, "Beacon", 101, NULL, 0));
    assert(!memcmp(placements.lights[0], saved, sizeof saved));
    assert(nx_light_set(NULL, "Beacon", 0, NULL, 0));
    assert(nx_lamps.sources[0].level == 0 && placements.lights[0][1] == 0);
    const uint8_t page[] = {1, 0, 50, 20, 30, 40, 5, 0};
    placements.valid = 1;
    placements.read_lights(page, 1);
    assert(!memcmp(placements.lights[0], saved, sizeof saved));
    placements.valid = 0;
    memset(&nx_lamps, 0, sizeof nx_lamps);
    memset(placements.lights[0], 0, sizeof placements.lights[0]);
}

int main(int argc, char **argv)
{
    nx_ctx ctx = {.mode = NX_MODE_MODDED,
                  .tainted = 1,
                  .build = 17658549,
                  .table = &table,
                  .mods_dir = L"mods",
                  .game_dir = L""};
    unsigned char *data;
    size_t len;
    nx_luau_event event = {.kind = NX_EV_SECRET_FOUND, .num = 2};
#ifdef _WIN32
    static wchar_t here[512];
    DWORD in = GetCurrentDirectoryW(NX_COUNT(here) - 1, here);
    assert(in && in < NX_COUNT(here) - 1);
    wcscat(here, L"\\");
    ctx.game_dir = here;
#endif
    assert(!make_dir("mods"));
    if (argc == 2 && !strcmp(argv[1], "--author")) {
        test_author(&ctx);
        return 0;
    }
    assert(!make_dir("modsaves"));
    if (argc == 2 && !strcmp(argv[1], "--floors")) {
        test_floors(&ctx);
        return 0;
    }
    if (argc == 2 && !strcmp(argv[1], "--match")) {
        test_match(&ctx);
        return 0;
    }
    if (argc == 2 && !strcmp(argv[1], "--longest")) {
        test_longest(&ctx);
        return 0;
    }
    assert(!make_dir("modsaves/global"));
    test_light_switch();
    mod("campaign", "scope=campaign\nsaves_from=1.0.0,1.1.0\nscript=scripts/main.luau\ngamedata=gamedata/health.gd\n[campaign "
                    "camp]\ntitle=Station\nepisode=ep\n[episode ep]\ntitle=Station "
                    "One\nmaps=first ending\n[map first]\ntitle=Till I Fall In\n");
    assert(!make_dir("mods/campaign/gamedata"));
    write_campaign_gd(2);
    assert(!make_dir("mods/campaign/maps"));
    assert(!make_dir("mods/campaign/maps/map_first"));
    put("mods/campaign/maps/map_first/map.xtmap", "editor only");
    put("mods/campaign/maps/map_first/mover.script",
        "#mover script\nfunc \"setMover\"\nSETMSKIN Door rust 0 0 0\n"
        "SETMSKIN Gate rust 0 0 0\nSETMSKIN Door rust 1 0 1\nendfunc\n");
    put("mods/campaign/maps/map_first/map.zone",
        "<vecsurf><zone spec=\"mover\" type=\"conveyor\" name=\"Door\"/>"
        "<zone spec=\"mover\" type=\"conveyor\" name=\"none\"/></vecsurf>");
    static char spaces[8192];
    size_t surf = surfaces(spaces, 200);
    memset(spaces + 9, ' ', surf - 19);
    put("mods/campaign/maps/map_first/map.surf", spaces);
    unsigned char door[148] = "mdx4vec";
    door[32] = 1;
    memcpy(door + 36, "Door", 4);
    FILE *meshes = fopen("mods/campaign/maps/map_first/moverData.mdv4", "wb");
    assert(meshes && fwrite(door, 1, sizeof door, meshes) == sizeof door && !fclose(meshes));
    mod("global", "scope=global\nscript=scripts/main.luau\ngamedata=gamedata/"
                  "health.gd\nnet=host_authority\ncolour=red\n");
    assert(!make_dir("mods/global/scripts"));
    put("mods/global/store.dat", "a store that came with the mod");
    assert(!make_dir("mods/global/gamedata"));
    assert(!make_dir("mods/global/assets"));
    assert(!make_dir("mods/global/assets/data"));
    assert(!make_dir("mods/global/assets/data/font"));
    put("mods/global/assets/data/test.script", "IMAGE x\nNO_SUCH_COMMAND 1\n");
    put("mods/global/gamedata/health.gd",
        "[player]\njump_speed *= 1.25\n[skill.visitor]\nplayerDmg *= 3\nrunAndGun = 0\n[nonexistent]\n[nonexistent]\n"
        "[gun_shotgun]\npellets = 10\nloaded = 6\n");
    put("mods/global/scripts/main.luau",
        "on('secret_found',function(n) if n==2 then log.info('fixture event received') end end)\n"
        "on('input',function(k,d) log.info('key '..k..(d and ' down' or ' up')) end)\n"
        "on('damage',function(e,d) log.info('saw '..d.kind) if d.kind=='stop' then return false end return 7 end)\n"
        "on('death',function() log.info('fixture death') end)\n"
        "on('map_end',function() log.info('fixture end') end)\n"
        "local ok,msg=pcall(game.time); assert(not ok and string.find(msg,'unavailable'))\n"
        "store.set('counter',37)\n"
        "on('map_start',function(_,loaded) log.info('starts with',store.get('counter'),loaded) end)\n"
        "on('load',function(slot) log.info('slot',slot,'of',store.get('counter')) end)\n"
        "local sync=require('zt/sync'); sync.rpc('hello',{nonce='u32'},function(from,p) if from>1 "
        "and p.nonce==119 then log.info('RPC received') end end)\n"
        "sync.on_var('value',function(v) if v==123456789.125 then log.info('sync var received') "
        "end end)\n"
        "on('net_session_start',function(host) if host then sync.var('value',123456789.125) end "
        "end)\n"
        "on('ui_draw',function() error('oops') end)\n"
        "local drawn=0 on('ui_draw',function() drawn+=1 log.info('drawn',drawn) end)\n"
        "on('spawn',function(e) log.info('synced',sync.entity(e),sync.entity(e)) end)\n"
        "net.define('test',{x='u32'})\n");
    assert(!make_dir("mods/campaign/scripts"));
    assert(!make_dir("mods/campaign/save") && !make_dir("mods/campaign/save/camp"));
    put("mods/campaign/save/camp/slot7.sav", "shipped 00:01 <desc>  Fri Dec 25 09:00:00 2026\nSkill: Visitor");
    put("mods/campaign/save/camp/slot7.mod", "shipped");
    put("mods/campaign/scripts/main.luau", "while true do end");
    mod("loop", "scope=global\nscript=scripts/loop.luau\nscript_required=1\n");
    assert(!make_dir("mods/loop/assets"));
    assert(!make_dir("mods/loop/assets/data"));
    put("mods/loop/assets/data/test.script", "IMAGE bad\n");
    assert(!make_dir("mods/campaign/assets"));
    assert(!make_dir("mods/campaign/assets/data"));
    put("mods/campaign/assets/data/shared.txt", "campaign");
    put("mods/campaign/assets/data/honest_mod _game .txt", "campaign");
    put("mods/global/assets/data/honest_mod _game .txt", "global");
    put("mods/global/assets/data/shared.txt", "global");
    put("mods/global/assets/data/packed.txt", "replacement");
    assert(!make_dir("mods/global/assets/data/map_e1m1"));
    put("mods/global/assets/data/map_e1m1/new.txt", "extra");
    put("mods/global/assets/data/font/lost.txt", "a font");
    put("mods/global/assets/data/torn.png", "no picture");
    put_dot("mods/global/assets/data/dot.png");
    assert(!make_dir("mods/global/assets/data3") && !make_dir("mods/global/assets/data3/sound") &&
           !make_dir("mods/global/assets/data3/sound_dyn"));
    for (int i = 0; i < 2; ++i) {
        char path[64];
        snprintf(path, sizeof path, "mods/global/assets/data3/sound%s/beep.wav", i ? "_dyn" : "");
        put_bytes(path, beep, sizeof beep - 1);
    }
    put_bones("mods/global/assets/data/own.xskb", 2);
    put_bones("mods/global/assets/data/own_anim.xska", 3);
    put_bones("mods/global/assets/data/both.xskb", 2);
    put_bones("mods/campaign/assets/data/both_anim.xska", 3);
    put_bones("mods/global/assets/data/even.xskb", 3);
    put_bones("mods/global/assets/data/even_anim.xska", 3);
    put_bones("mods/global/assets/data/alone_anim.xska", 3);
    assert(!make_dir("mods/loop/scripts"));
    put("mods/loop/scripts/loop.luau", "while true do end");
    mod("broken", "bad syntax\n");
    mod("escape", "script=../outside.luau\n");
    mod("large", "");
    mod("quiet", "scope=campaign\n[campaign camp]\ntitle=Quiet\nepisode=ep\n[episode ep]\ntitle=Quiet\n"
                 "maps=first ending\n[map first]\ntitle=Quiet\n");
    assert(!make_dir("mods/quiet/maps"));
    assert(!make_dir("mods/quiet/maps/map_first"));
    mod("spare_a", "");
    mod("spare_b", "");
    mod("spare_c", "");
    assert(!make_dir("mods/large/assets"));
    assert(!make_dir("mods/large/assets/data"));
    FILE *large = fopen("mods/large/assets/data/big.txt", "wb");
    assert(large && !fseek(large, 128L * 1024 * 1024, SEEK_SET) && fputc('x', large) != EOF &&
           !fclose(large));
    static const char list[] = "format=1\ntrace_vfs=1\nenabled=campaign,global,loop,broken,escape\nenabled = Heavy-Boots\nenabled=large,gone,\n";
    put("mods/active.txt", list);
    put("mods/loadorder.txt", "campaign\nglobal\n");
    assert(!nx_mod_mods.init(&ctx));
    assert(nx.trace_vfs && nx.list_damaged && nx.skipped_count == 2);
    assert(!strcmp(nx.skipped[0], "mods/active.txt line 4: Heavy-Boots is not a mod folder name, ignored"));
    assert(!strcmp(nx.skipped[1], "mods/gone: switched on, but this folder is missing"));
    assert(!nx.set.mods[record("broken")].enabled && !nx.set.mods[record("escape")].enabled);
    assert(!nx_mod_vfs.init(&ctx));
    assert(!nx.set.mods[record("large")].enabled && nx.set.mods[record("global")].enabled);
    slow_files(&ctx);
    assert(!nx_mod_filter.init(&ctx) && !admitted("data/torn.png"));
    large_map_format();
    assert(!make_dir("modsaves/_tainted"));
    put("modsaves/_tainted/globsave.save",
        "SETREACH 3 \r\nSETMAPSTAT 0 1 5 8 \r\nSETMAPSTAT 2 2 6 9\nSETMAPSTAT 25 1 1 1\nSETMAPSTAT -1 1 1 1\n"
        "SETREACH 25\nSETREACH\nSETMAPSTAT 3 1");
    assert(!nx_mod_campaign.init(&ctx));
    assert(furthest == 3 && level_records[0][1] == 4 && level_records[0][2] == 5 && level_records[0][3] == 8);
    assert(level_records[2][0] == 1 && level_records[2][1] == 2 && level_records[2][3] == 9 && !level_records[3][0]);
    *binding(&nx_mod_campaign, "save.loaded")->orig = (nx_fn)fake_read_slot;
    *binding(&nx_mod_campaign, "save.written")->orig = (nx_fn)fake_write_slot;
    *binding(&nx_mod_campaign, "map.load_end")->orig = fake_loaded_map;
    assert(!nx_mod_gamedata.init(&ctx));
    nx.api.ent_alive = body_alive;
    nx.api.ent_kind = actor_kind;
    nx.api.ent_hp = actor_hp;
    nx.api.ent_set_hp = body_set_hp;
    nx.api.find = find_bodies;
    assert(!nx_mod_luau.init(&ctx));
    find_players();
    int station = nx.set.mods[record("campaign")].slot;
    assert(nx.set.mods[record("campaign")].enabled && nx_script_stopped(station));
    assert(!strcmp(nx.warnings[station], "Script stopped: CPU budget. Details: mods/campaign/log.txt"));
    assert(strstr(stop_lines, "script scripts/main.luau stopped: CPU budget"));
    assert(!nx.set.mods[record("loop")].enabled &&
           nx.set.mods[record("loop")].issue.code == NX_MOD_RUNTIME);
    assert(nx_asset_read("data/test.script", 16, &data, &len) && len == 8 &&
           !memcmp(data, "IMAGE x\n", 8));
    free(data);
    assert(nx_asset_read(NX_EPISODE_FILE, strlen(NX_EPISODE_FILE), &data, &len));
    const char script[] =
        "ADDCUSTOMEP \"Station One\" \"campaign__first\"\nADDMAP campaign__first\nADDMAP ending\n";
    assert(len == sizeof script - 1 && !memcmp(data, script, len));
    free(data);
    *binding(&nx_mod_vfs, "fs.exists")->orig = (nx_fn)packed_file;
    trace_test();
    bones_test();
    const nx_hook_bind *discovery = binding(&nx_mod_campaign, "script.custom_episodes_loaded");
    *discovery->orig = original_episodes;
    assert(!nx_menu_start("campaign__first", 3));
    nx_campaign_menu_ready();
    nx_campaign_menu_ready();
    assert(registrations == 1 && nx_menu_start("campaign__first", 3));
    assert(!nx_menu_start("absent", 3) && nx_menu_start(NX_FIRST_MAP, 3));
    assert(nx_map_allowed("_lobby") && nx_map_allowed(NX_FIRST_MAP) &&
           nx_map_allowed("campaign__first") && !nx_map_allowed("absent") &&
           !nx_map_allowed("menu1"));
    assert(!nx_mod_campaign.init(&ctx));
    discovery->handler();
    nx_campaign_menu_ready();
    assert(registrations == 2);
    assert(nx_base_file(NULL, "data/map_e1m1/map.mdx4") == (NX_MOD_BASE_MAP | NX_MOD_BASE_FILE));
    assert(nx_base_file(NULL, "data/map_other/new.txt") == 0);
    assert(nx_base_file(NULL, "data/map_e1m1/new.txt") == NX_MOD_BASE_MAP);
    assert(nx_mod_conflicts_write(&nx.set, nx.index, -1, "mods/missing", nx_base_file, NULL) == NX_MOD_IO);
    assert(nx.set.mods[record("global")].replaces_base_map);
    nx_conflicts();
    assert(nx.set.mods[record("global")].replaces_base_map);
    assert(nx_file_read("mods/conflicts.log", 65536, &data, &len));
    const char conflict[] =
        "asset\tdata/honest_mod _game .txt\tglobal\tcampaign\nasset\tdata/packed.txt\tglobal\t_game\n"
        "asset\tdata/shared.txt\tglobal\tcampaign\ngamedata\tplayer.jump_speed\tglobal\tcampaign\n";
    assert(nx.gameplay_conflicts[nx.set.mods[record("global")].slot] == 1);
    assert(len == sizeof conflict - 1 && !memcmp(data, conflict, len));
    free(data);
    ctx.visiting = 1;
    nx_campaign_map("campaign__first");
    assert(nx.list_damaged && nx_file_missing("mods/active.old.txt"));
    assert(nx_file_read("mods/active.txt", 512, &data, &len) && len == strlen(list) && !memcmp(data, list, len));
    free(data);
    assert(!remove("mods/active.txt"));
    nx.list_damaged = 0;
    nx.set.active.last_campaign[0] = 0;
    nx_campaign_map("campaign__first");
    assert(nx_file_missing("mods/active.txt"));
    ctx.visiting = 0;
    put("mods/active.txt", list);
    nx.list_damaged = 1;
    nx.set.active.last_campaign[0] = 0;
    nx_campaign_map("campaign__first");
    assert(!nx.list_damaged && strstr(nx.notice, "mods/active.old.txt"));
    assert(nx_file_read("mods/active.old.txt", 512, &data, &len) && len == strlen(list) && !memcmp(data, list, len));
    free(data);
    assert(nx_file_read("mods/active.txt", 512, &data, &len));
    data[len - 1] = 0;
    assert(strstr((char *)data, "enabled = campaign, global, loop, broken, escape, large, gone\n") &&
           strstr((char *)data, "last_campaign = campaign:camp\n"));
    free(data);
    assert(nx_asset_read("data/shared.txt", 15, &data, &len) && len == 8 &&
           !memcmp(data, "campaign", 8));
    free(data);
    char redirected[241];
    assert(nx_file_stamp("mods/global/store.dat") && !nx_file_stamp("mods/global/store.dat.bad"));
    assert(nx_slot_path(3, redirected) && !strcmp(redirected, "modsaves/campaign/camp/slot3.sav"));
    nx_gamedata_map();
    assert(jump_speed == 6);
    nx_gamedata_map();
    const char *told = nx.warnings[nx.set.mods[record("global")].slot];
    assert(!strncmp(told, "mod.txt line ", 13) && strstr(told, ": unknown key ignored\n") &&
           strstr(told, "gamedata/health.gd line 6: unknown section\n") &&
           strstr(told, "gamedata/health.gd line 7: ") && !strstr(told, "Script error"));
    assert(jump_speed == 6);
    assert(!make_dir("modsaves/campaign"));
    assert(!make_dir("modsaves/campaign/camp"));
    assert(!nx_slot_allowed(3));
    nx_slot_written(3);
    assert(nx_slot_allowed(3));
    older_saves();
    incomplete_save_test();
    unreadable_store_test();
    store_allocation_test();
    unsigned char sides[24] = "\x89PNG\r\n\x1a\n";
    sides[18] = sides[22] = 32;
    assert(nx_content_picture(sides, 24) == NX_CONTENT_PICTURES_MAX / 4 && !nx_content_picture(sides, 23));
    assert(nx_content_picture(sides, NX_CONTENT_PICTURES_MAX) == NX_CONTENT_PICTURES_MAX);
    sides[19] = 1;
    assert(nx_content_picture(sides, 24) == UINT64_MAX && !nx_room_take("wide.png", UINT64_MAX, 0));
    nx_room_reset();
    assert(nx_room_take("art.png", 1, 1) && nx_room_take("map.png", NX_CONTENT_PICTURES_MAX - 1, 0) &&
           !nx_room_take("one more.png", 1, 0) && !dot_read() && admitted("data/dot.png") == NX_FILE_FULL);
    nx_room_reset();
    assert(admitted("data/dot.png") == 1 && dot_read());
    sounds_of_a_map();
    torn_dot();
    assert(!nx_room_take("map.png", NX_CONTENT_PICTURES_MAX, 0) && nx_room_take("map.png", 4096, 0));
    size_t global_slot = (size_t)nx.set.mods[record("global")].slot;
    unsigned char *store, *restored;
    size_t store_len, restored_len;
    assert(nx_luau_store_export(nx.host, global_slot, &store, &store_len) && store_len > 8);
    nx_luau_store_clear(nx.host, global_slot);
    nx_slot_stores(3);
    assert(nx_luau_store_export(nx.host, global_slot, &restored, &restored_len) &&
           restored_len == store_len);
    assert(!memcmp(store, restored, store_len));
    free(restored);
    put("modsaves/campaign/camp/slot3.mst", "garbage");
    nx_slot_stores(3);
    assert(nx_luau_store_export(nx.host, global_slot, &restored, &restored_len) &&
           restored_len == store_len && !memcmp(store, restored, store_len));
    free(restored);
    nx_slot_written(3);
    nx_luau_store_clear(nx.host, global_slot);
    nx_fn *reader = binding(&nx_mod_campaign, "save.loaded")->orig, old_reader = *reader;
    nx_fn *ender = binding(&nx_mod_campaign, "map.load_end")->orig, old_ender = *ender;
    *reader = (nx_fn)read_any_slot;
    *ender = nothing;
    slot_call("save.loaded", "save/slot3.sav");
    *reader = old_reader;
    *ender = old_ender;
    ctx.in_level = 0;
    assert(nx_file_read("mods/global/log.txt", NX_LUAU_LOG_FILE_MAX, &data, &len) && len);
    data[len - 1] = 0;
    assert(strstr((char *)data, "starts with\t37\ttrue") && strstr((char *)data, "slot\t3\tof\t37"));
    free(data);
    nx_store_new_run((int)global_slot);
    nx_scripts_scope();
    assert(nx_luau_store_export(nx.host, global_slot, &restored, &restored_len) && restored_len == store_len);
    free(restored);
    assert(nx_luau_store_import(nx.host, (size_t)station, store, store_len));
    nx_scripts_scope();
    assert(nx_luau_store_export(nx.host, (size_t)station, &restored, &restored_len) && restored_len == store_len);
    free(restored);
    nx_store_new_run(station);
    nx_scripts_scope();
    assert(nx_luau_store_export(nx.host, (size_t)station, &restored, &restored_len) && restored_len == 8);
    free(restored);
    write_bytes("modsaves/campaign/camp/store.dat", store, store_len);
    enter("menu1");
    enter("campaign__first");
    assert(stored(station) == 8);
    assert(nx_luau_store_import(nx.host, (size_t)station, store, store_len));
    enter("campaign__first");
    assert(stored(station) == store_len);
    nx_registry *original = nx.registry;
    const nx_campaign_def campaigns[] = {{"camp", "Station", 0}, {"port", "Port", 0}};
    const char *first[] = {"first", "ending"}, *pier[] = {"pier", "ending"};
    const nx_episode_def episodes[] = {{"ep", "Station One", "camp", first, 2}, {"dock", "Dock", "port", pier, 2}};
    nx.registry = nx_registry_new();
    assert(nx_registry_add(nx.registry, &(nx_campaign_mod){"campaign", campaigns, 2, episodes, 2, NULL, 0}));
    nx_registry_map_load(nx.registry, "campaign__first");
    assert(!make_dir("modsaves/campaign/port"));
    write_bytes("modsaves/campaign/port/store.dat", store, store_len);
    assert(nx_registry_set_next(nx.registry, "campaign", "pier", 1));
    enter(nx_registry_next(nx.registry));
    assert(!strcmp(nx_registry_active_campaign(nx.registry), "port"));
    assert(stored(station) == 8);
    nx_registry_free(nx.registry);
    nx.registry = original;
    write_bytes("modsaves/campaign/camp/store.dat", store, store_len);
    enter("menu1");
    *reader = (nx_fn)enter_first;
    slot_call("save.loaded", "save/slot3.sav");
    *reader = old_reader;
    assert(stored(station) == store_len);
    free(store);
    put("modsaves/campaign/camp/slot3.mod", "bad metadata");
    assert(!nx_slot_allowed(3));
    nx.set.active.allow_hash_mismatch = 1;
    assert(nx_slot_allowed(3));
    nx.set.active.allow_hash_mismatch = 0;
    nx_campaign_map("base");
    nx_gamedata_map();
    assert(jump_speed == 16.875f);
    nx_campaign_map("menu1");
    nx_gamedata_map();
    assert(jump_speed == 13.5f);
    nx_campaign_map("base");
    nx_gamedata_map();
    assert(jump_speed == 16.875f);
    assert(nx_slot_path(3, redirected) && !strcmp(redirected, "modsaves/_tainted/slot3.sav"));
    assert(nx_asset_read("data/shared.txt", 15, &data, &len) && len == 6 &&
           !memcmp(data, "global", 6));
    free(data);
    nx_scripts_scope();
    nx.api.log_write(nx.api.ctx, (int)global_slot, "before a hang\n", 14);
    assert(nx_file_read("mods/global/log.txt", NX_LUAU_LOG_FILE_MAX, &data, &len));
    assert(len >= 14 && !memcmp(data + len - 14, "before a hang\n", 14));
    free(data);
    assert(engine_sink);
    engine_sink(engine_user, &event, NULL);
    assert(nx_file_read("mods/global/log.txt", NX_LUAU_LOG_FILE_MAX, &data, &len));
    assert(len >= 23 && !memcmp(data + len - 23, "fixture event received\n", 23));
    free(data);
    script_events(&ctx);
    *binding(&nx_mod_luau, "frame.hud_drawn")->orig = nothing;
    ctx.in_level = 1;
    for (int i = 0; i < 8; ++i) {
        menu_open = i & 1;
        over = i & 2;
        ctx.in_level = !(i & 4);
        binding(&nx_mod_luau, "frame.hud_drawn")->handler();
    }
    menu_open = 1;
    over = ctx.in_level = 0;
    nx_mod_luau.frame(&ctx, 0);
    assert(nx_file_read("mods/global/log.txt", NX_LUAU_LOG_FILE_MAX, &data, &len));
    assert(len >= 8 && !memcmp(data + len - 8, "drawn\t1\n", 8));
    free(data);
    nx_scripts_status();
    assert(strstr(told, "\nScript error in ui_draw handler. Details: mods/global/log.txt"));
    size_t global = record("global"), order[NX_MODS_DISCOVERY_MAX];
    assert(nx_menu_enabled(global) && nx_menu_toggle(global) && !nx_menu_enabled(global) &&
           nx.restart);
    assert(nx.set.mods[global].enabled && nx_menu_move(global, -1));
    assert(nx_menu_order(order) > 1 && order[0] == global);
    nx_mod_set disk;
    int trace = 0;
    assert(!nx_mod_discover_trace(&disk, "mods", (int32_t)ctx.build, NULL, NULL, &trace) && trace);
    assert(!disk.mods[global].requested && !strcmp(disk.priority.ids[0], "global"));
    nx_mod_set_free(&disk);
    assert(!nx_mod_net.init(&ctx));
    nx_mod_net.frame(&ctx, 1);
    nx_mod_net.frame(&ctx, 0);
    assert(strstr(nx_session_host("abc", "127.0.0.1", 27960), "listen on") && !nx_session_join("bad-code", 0));
    assert(strstr(nx_session_host("0.0.0.0", "", 27960), "address to share first") &&
           strstr(nx_session_host("0.0.0.0", "a friend", 27960), "address to share is not") &&
           strstr(nx_session_host("0.0.0.0", "127.0.0.1", 0), "port"));
    int network_test = argc == 2 && !strcmp(argv[1], "--udp");
#ifdef NX_TEST_DATAGRAMS
    network_test = 1;
#endif
    if (network_test) {
        int hosted = 0;
        for (unsigned p = 36232; p < 36240 && !hosted; ++p)
            hosted = !nx_session_host("0.0.0.0", "127.0.0.1", p);
        if (!hosted) {
            fputs("Loopback UDP host unavailable\n", stderr);
            return 77;
        }
        char invite[65];
        assert(nx_session_code(invite) && !strncmp(invite, "ZT-127.0.0.1:", 13));
        put_players();
        nx_mod_net.frame(&ctx, 0);
        assert(nx_file_read("mods/global/log.txt", NX_LUAU_LOG_FILE_MAX, &data, &len));
        assert(len >= 18 && !memcmp(data + len - 18, "sync var received\n", 18));
        free(data);
        ctx.in_level = 1;
        menu_open = 0;
        nx_coop_frame(nx_session_net(), 0, 1);
        people[2].flags = PRESENT | ALIVE;
        over = 3;
        binding(&nx_mod_luau, "frame.hud_drawn")->handler();
        assert(screen_in_play);
        nx_coop_frame(nx_session_net(), 1, 1);
        assert(!over);
        over = 3;
        binding(&nx_mod_luau, "frame.hud_drawn")->handler();
        assert(screen_in_play);
        nx_coop_left(2);
        nx_coop_frame(nx_session_net(), 1, 1);
        assert(over);
        binding(&nx_mod_luau, "frame.hud_drawn")->handler();
        assert(!screen_in_play);
        nx_mod_luau.frame(&ctx, 0);
        assert(nx_file_read("mods/global/log.txt", NX_LUAU_LOG_FILE_MAX, &data, &len));
        assert(len >= 8 && !memcmp(data + len - 8, "drawn\t3\n", 8));
        free(data);
        over = ctx.in_level = 0;
        nx_coop_round();
        menu_open = 1;
        sync_test();
        network_peer(&ctx, invite);
        nx_session_leave();
        assert(!nx_session_state());
        puts("host, join, replicated variable and Luau RPC passed");
    }
    replica_test(&ctx, (int)global_slot);
    menu_test(&ctx);
    title_test();
    save_list_test();
    pages_test(&ctx);
#ifdef NX_TEST_DATAGRAMS
    session_pages_test(&ctx);
    play_test(&ctx);
    lost_test(&ctx);
#endif
    pause_test(&ctx);
    get_test();
    update_test();
    if (!network_test)
        put_players();
    online_test(&ctx);
    missing_pictures();
    assert(nx_early_kept("data/any.xms") && mesh_kept("beast", "brutex/brutex.mdx4") &&
           mesh_kept("door", "switch.mdx4") && !mesh_kept("door", "switch5.mdx4") &&
           !mesh_kept("beast", "brutex/brutex.png") && !mesh_kept("item", "gun_pistol.mdx4"));
    size_t lost = 0;
    while (strcmp(nx_vfs_index_at(nx.index, lost)->vpath, "data/font/lost.txt"))
        ++lost;
    assert(nx.admitted[lost] == 1 && !nx_early_kept("data/font/lost.txt"));
    nx.admitted[lost] = NX_FILE_UNUSED;
    assert(nx_early_kept("data/font/lost.txt"));
    gameplay_lifetime(&ctx);
#ifdef _WIN32
    wine_abi();
#endif
    nx_mod_net.shutdown(&ctx);
    nx_mod_luau.shutdown(&ctx);
    nx_mod_gamedata.shutdown(&ctx);
#ifndef _WIN32
    assert(jump_speed == 13.5f && pellets == 12 && rounds == 12 && reserve == 150 && fuse == 150);
    assert(reach_cell == (uintptr_t)&stock_reach && delay_cell == (uintptr_t)&stock_delay);
#endif
    nx_mod_campaign.shutdown(&ctx);
    nx_mod_filter.shutdown(&ctx);
    nx_mod_vfs.shutdown(&ctx);
    nx_mod_mods.shutdown(&ctx);
    assert(logs);
    puts("loader feature integration passed");
    return 0;
}
