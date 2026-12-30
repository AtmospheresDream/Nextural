#ifndef NX_ENGINE_H
#define NX_ENGINE_H

#include <math.h>
#include <stddef.h>
#include <string.h>

#include "nx_modules.h"
#include "../luau/nx_luau.h"

#ifdef __cplusplus
extern "C" {
#endif

typedef int (*nx_engine_sink)(void *user, const nx_luau_event *ev, double *amount);

extern const nx_hook_bind nx_engine_binds[];
extern const size_t nx_engine_nbinds;

int nx_engine_init(nx_ctx *ctx);
void nx_engine_frame(nx_ctx *ctx, int in_map);
void nx_engine_map_reset(void);
size_t nx_coop_people(nx_game_ent *out, size_t cap);
void nx_engine_shutdown(nx_ctx *ctx);
void nx_engine_fill_api(nx_game_api *api);
void nx_engine_set_sink(nx_engine_sink sink, void *user);
enum { NX_HURT_ASKED = 2 };

int nx_engine_damage(nx_game_ent ent, uint32_t who, uint32_t caller, float *amount);
void nx_engine_tell(int last);
void nx_engine_kinds(const char *const (*names)[2], size_t n);

static inline unsigned nx_glyph_advance(int c)
{
    static const uint8_t advance[] = {
        36, 36, 52, 75, 85, 114, 94, 28, 47, 47, 66, 75, 33,  42, 33, 61,  89,  44,  85,
        84, 90, 84, 88, 76, 86,  88, 35, 35, 75, 75, 75, 66,  85, 102, 92, 81,  93,  87,
        83, 87, 95, 37, 72, 90,  80, 117, 99, 93, 90, 93, 94, 85, 81,  92, 102, 130, 87,
        89, 85, 47, 61, 47, 75,  74, 36, 71, 77, 63, 77,  70, 51, 77,  79, 34,  37,  72,
        34, 111, 79, 72, 77, 77, 46, 64, 51, 78, 73, 95,  72, 74, 65,  47, 44,  47,  75};
    return advance[(c < ' ' || c > 126 ? 'W' : c) - ' '];
}

static inline double nx_text_width(const char *s, size_t n, int size)
{
    unsigned used = 0;
    for (size_t i = 0; i < n; ++i)
        used += nx_glyph_advance(s[i]);
    return used * size / 86.0;
}

static inline double nx_screen_width(const int32_t screen[2])
{
    return screen[0] > 0 && screen[1] > 0 ? fmax(640, 640 * (2 - 1.33 * screen[1] / screen[0])) : 0;
}

static inline void nx_text_cut(char *s, int size, int width)
{
    size_t n = strlen(s), keep = n;
    if (n < 3 || nx_text_width(s, n, size) <= width)
        return;
    while (keep && (keep + 3 > n || nx_text_width(s, keep, size) + nx_text_width("...", 3, size) > width))
        --keep;
    strcpy(s + keep, "...");
}

static inline size_t nx_text_fit(const char *s, int size, int width)
{
    size_t n = 0, end;
    for (unsigned used = 0; s[n]; ++n)
        if ((used += nx_glyph_advance(s[n])) * (unsigned)size > (unsigned)width * 86)
            break;
    for (end = n; s[n] && end && s[end] != ' '; --end)
        ;
    return end ? end : n;
}

typedef struct nx_actor {
    nx_game_ent ent;
    const char *kind;
    float pos[3], start[3], yaw, hp, hp_max, frame, half_height;
    uint32_t target;
    int asleep;
} nx_actor;

enum {
    NX_ACTOR_POS = 1,
    NX_ACTOR_YAW = 2,
    NX_ACTOR_HP = 4,
    NX_ACTOR_TARGET = 8,
    NX_ACTOR_SLEEP = 16,
    NX_ACTOR_MONSTER = 32,
    NX_ACTOR_REMOVE = 64,
    NX_ACTOR_KILL = 128,
    NX_ACTOR_FRAME = 256
};

int nx_engine_actor(nx_game_ent ent, nx_actor *out);
void nx_engine_spare(uint32_t flags, uint32_t bits);
size_t nx_engine_actors(int (*want)(const char *kind), unsigned part, unsigned parts, nx_actor *out,
                        size_t cap);
int nx_engine_actor_set(const nx_actor *a, unsigned what);
typedef int (*nx_added)(uint32_t ptr, const char *kind);
int nx_engine_watch_added(nx_added sink_fn);

typedef struct nx_used {
    nx_game_ent ent;
    const char *kind;
    char param[65];
    float start[3];
    int32_t sends;
    uint32_t who;
} nx_used;
typedef void (*nx_use_sink)(const nx_used *use);
void nx_engine_watch_use(int (*want)(const char *kind), nx_use_sink sink_fn);
int nx_engine_use(nx_game_ent ent, uint32_t who);
int nx_engine_take(nx_game_ent item);
int nx_engine_param(nx_game_ent ent, char out[65]);

typedef struct nx_lift {
    float frame;
    int wait, still, up;
} nx_lift;
int nx_engine_ridden(nx_game_ent rider, nx_actor *lift);
int nx_engine_lift(nx_game_ent ent, nx_lift *l, int write);
int nx_engine_frames(nx_game_ent ent);

typedef struct nx_wire {
    int32_t tag, sends;
    int off, ready;
    char name[65];
} nx_wire;
int nx_engine_wire(nx_game_ent ent, nx_wire *w, int write);

typedef struct nx_pose {
    float pos[3], place[3], aim[3], rise, turn, pitch, roll, frame, row[3], pulse, rotation[4], parts[3], hp;
    int32_t state, shot_rest, hit_rest;
    uint32_t target;
    uint8_t done, shown, gun_gone, head_gone, aims, asleep;
} nx_pose;

typedef struct nx_look {
    float hp_max, scale, tint[3];
} nx_look;

typedef struct nx_shot {
    char kind[33];
    float pos[3], speed[3], rotation[4], damage, life, special;
    uint32_t owner, target;
    int pellet;
} nx_shot;

enum { NX_BEAST_FALL = 1, NX_BEAST_BURST, NX_BEAST_BLOWN, NX_BEAST_GONE, NX_BEAST_LOST };

typedef struct nx_beast_watch {
    void (*born)(nx_game_ent beast);
    int (*hurt)(nx_game_ent beast, float damage, uint32_t who, int part);
    int (*kill)(nx_game_ent beast, int blown);
    int (*shot)(const nx_shot *shot);
    int (*rise)(void);
    float (*strength)(float damage, uint32_t who);
    void (*sound)(nx_game_ent beast, const char *name, const float pos[3], float volume);
} nx_beast_watch;

void nx_engine_beast_watch(const nx_beast_watch *w);
int nx_engine_is_beast(const char *kind);
size_t nx_engine_beasts(nx_game_ent *out, size_t cap);
int nx_engine_pose(nx_game_ent ent, nx_pose *out);
int nx_engine_pose_set(nx_game_ent ent, const nx_pose *p);
int nx_engine_look(nx_game_ent ent, nx_look *l, int write);
int nx_engine_hold(nx_game_ent ent, int hide);
int nx_engine_move(nx_game_ent ent, const float pos[3], float rise);
int nx_engine_let_go(nx_game_ent ent, int asleep);
void nx_engine_beasts_rest(int rest);
void nx_engine_scenery_rest(int rest);
int nx_engine_beast_end(nx_game_ent ent, int how, uint32_t who);
int nx_engine_beast_lay(nx_game_ent ent);
int nx_engine_beast_hurt(nx_game_ent ent, float damage, uint32_t who, int part);
int nx_engine_beast_bleed(nx_game_ent ent, float damage, uint32_t who, int silent);
int nx_engine_beast_make(const char *kind, const nx_pose *p, nx_game_ent *out);
int nx_engine_fire(nx_game_ent ent, const nx_shot *shot, nx_game_ent *made);
int nx_engine_shot(nx_game_ent from, const nx_shot *shot, nx_game_ent *made);
int nx_engine_play(nx_game_ent ent, const char *name, float volume);
int nx_engine_player_hurt(float damage, uint32_t who, const float push[3]);
int nx_engine_retarget(nx_game_ent ent, uint32_t target);
extern void (*nx_ui_text_seen)(double left, double top, double wide, double tall);

#ifdef __cplusplus
}
#endif

#endif
