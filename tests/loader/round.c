#include <math.h>
#include <stdio.h>

typedef struct {
    float x, y, z;
} vec;

static struct {
    vec at;
} run;

typedef struct {
    float from[2], to[2];
} box;

static const box *walls, *holes;

static int inside(const box *b, vec at)
{
    for (; b && b->from[0] < b->to[0]; ++b)
        if (at.x > b->from[0] && at.x < b->to[0] && at.z > b->from[1] && at.z < b->to[1])
            return 1;
    return 0;
}

static int sight_of(vec from, vec to)
{
    for (int i = 0; i <= 200; ++i) {
        float part = (float)i / 200;
        vec at = {from.x + (to.x - from.x) * part, from.y + (to.y - from.y) * part, from.z + (to.z - from.z) * part};
        if (inside(walls, at) || (at.y < 0 && !inside(holes, at)))
            return 0;
    }
    return 1;
}

#define NX_COUNT(a) (sizeof(a) / sizeof((a)[0]))
#include "steps_round.inc"

int main(void)
{
    static const box leaf[] = {{{-42, 40}, {86, 56}}, {{0, 0}, {0, 0}}};
    static const box wall[] = {{{-900, 40}, {900, 56}}, {{0, 0}, {0, 0}}};
    static const box pit[] = {{{-900, 20}, {-60, 900}}, {{0, 0}, {0, 0}}};
    static const struct {
        const char *name;
        const box *walls, *holes;
        int goes, side;
    } places[] = {
        {"an open way", NULL, NULL, 0, 0},
        {"a closed wall", wall, NULL, 0, 0},
        {"a door leaf", leaf, NULL, 1, -1},
        {"a door leaf beside a pit", leaf, pit, 1, 1},
    };
    int wrong = 0;
    for (size_t i = 0; i < NX_COUNT(places); ++i) {
        vec around[2] = {{0, 0, 0}, {0, 0, 0}};
        walls = places[i].walls;
        holes = places[i].holes;
        int goes = way_round((vec){0, 0, 1}, around), side = around[1].x < 0 ? -1 : around[1].x > 0;
        if (goes == places[i].goes && side == places[i].side && (!goes || around[1].z > 56))
            continue;
        printf("round: wrong at %s: %d, to %.0f %.0f\n", places[i].name, goes, (double)around[1].x, (double)around[1].z);
        wrong = 1;
    }
    if (!wrong)
        puts("round: all passed");
    return wrong;
}
