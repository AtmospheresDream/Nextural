#ifndef NX_MOVING_H
#define NX_MOVING_H

#include "nx_engine.h"

enum { NX_SOURCES = 128, NX_NEAR = 8, NX_TINT = 256 };

typedef struct {
    float at[3], reach, colour[3], direction[3], cone;
} nx_light;

typedef struct {
    char name[65], kind[65];
    uint32_t flags, row;
    nx_light light;
    float power;
} nx_fixture;

typedef struct {
    nx_fixture base;
    nx_game_ent ent;
    float level, rgb[3], flicker, last[3];
    int linked;
} nx_emitter;

typedef struct {
    unsigned generation;
    size_t n, cursor;
    uint32_t heard;
    nx_emitter sources[NX_SOURCES], shots[16];
    size_t next, live;
} nx_sources;

extern nx_sources nx_lamps;
extern void (*nx_light_added)(nx_game_ent, const char *);
int nx_light_set(void *ctx, const char *name, int power, const int *rgb, int flicker);
void nx_light_load(void);
int nx_engine_glow(nx_game_ent ent, float *rgba, float *rotation, int write, unsigned flags);
size_t nx_fixtures(const unsigned char *data, size_t len, nx_fixture *out, size_t cap);
#endif
