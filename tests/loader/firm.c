#include <math.h>
#include <stdio.h>

typedef struct {
    float x, y, z;
} vec;

static struct {
    vec at;
} run;

static float (*ground)(float z);

static float even(float z) { return z * 0; }
static float stairs(float z) { return z < 10 ? 0 : 16 * ceilf((z - 10) / 32); }
static float down(float z) { return -stairs(z); }
static float block(float z) { return z < 60 ? 0 : 100; }
static float pit(float z) { return z < 60 ? 0 : -500; }

static float flat(vec a) { return sqrtf(a.x * a.x + a.z * a.z); }

static int sight(vec from, vec to)
{
    for (int i = 0; i <= 200; ++i) {
        float part = (float)i / 200;
        if (from.y + (to.y - from.y) * part < ground(from.z + (to.z - from.z) * part))
            return 0;
    }
    return 1;
}

#include "steps_firm.inc"

int main(void)
{
    static const struct {
        const char *name;
        float (*ground)(float z);
        int firm;
    } places[] = {{"even ground", even, 1}, {"stairs up", stairs, 1}, {"stairs down", down, 1}, {"a wall", block, 0}, {"a pit", pit, 0}};
    int wrong = 0;
    for (size_t i = 0; i < sizeof places / sizeof *places; ++i) {
        ground = places[i].ground;
        if (firm((vec){0, 0, 1}) == places[i].firm)
            continue;
        printf("firm: %s is taken for the opposite\n", places[i].name);
        wrong = 1;
    }
    if (!wrong)
        puts("firm: all passed");
    return wrong;
}
