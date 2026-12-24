#ifndef NX_ENGINE_H
#define NX_ENGINE_H

#include <stddef.h>

#include "nx_modules.h"
#include "../luau/nx_luau.h"

#ifdef __cplusplus
extern "C" {
#endif

typedef void (*nx_engine_sink)(void *user, const nx_luau_event *ev, double *amount);

extern const nx_hook_bind nx_engine_binds[];
extern const size_t nx_engine_nbinds;

int nx_engine_init(nx_ctx *ctx);
void nx_engine_frame(nx_ctx *ctx, int in_map);
void nx_engine_map_reset(void);
void nx_engine_shutdown(nx_ctx *ctx);
void nx_engine_fill_api(nx_game_api *api);
void nx_engine_set_sink(nx_engine_sink sink, void *user);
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
size_t nx_engine_actors(int (*want)(const char *kind), unsigned part, unsigned parts, nx_actor *out,
                        size_t cap);
int nx_engine_actor_set(const nx_actor *a, unsigned what);

typedef struct nx_used {
    nx_game_ent ent;
    const char *kind;
    char param[65];
    float start[3];
    uint32_t who;
} nx_used;
typedef void (*nx_use_sink)(const nx_used *use);
void nx_engine_watch_use(int (*want)(const char *kind), nx_use_sink sink_fn);
int nx_engine_use(nx_game_ent ent, uint32_t who);
int nx_engine_param(nx_game_ent ent, char out[65]);

typedef struct nx_lift {
    float frame;
    int wait, still, up;
} nx_lift;
int nx_engine_ridden(nx_game_ent rider, nx_actor *lift);
int nx_engine_lift(nx_game_ent ent, nx_lift *l, int write);

#ifdef __cplusplus
}
#endif

#endif
