#include "nx_hand.h"
#include <stdio.h>
#include <stdlib.h>

#define CHECK(x) do { if (!(x)) { printf("test_hand line %d: %s\n", __LINE__, #x); exit(1); } } while (0)

enum { STEPS = 240 };

static float turn(uint32_t seed, float goal, int mode, float *trace)
{
    nx_hand h;
    float yaw = 0, pitch = 0;
    int left, up;
    nx_hand_take(&h, seed);
    for (int i = 0; i < 30; ++i) {
        nx_hand_move(&h, yaw, pitch, 0, 0, mode, 0.05f, &left, &up);
        CHECK(!left && !up);
    }
    for (int i = 0; i < STEPS; ++i) {
        nx_hand_move(&h, yaw, pitch, goal, 0, mode, 0.05f, &left, &up);
        CHECK(fabsf((float)left) * NX_HAND_COUNT < 0.35f);
        yaw = nx_hand_wrap(yaw + (float)left * NX_HAND_COUNT);
        pitch += (float)up * NX_HAND_COUNT;
        trace[i] = yaw;
    }
    CHECK(fabsf(pitch) < 0.1f);
    return fabsf(nx_hand_wrap(yaw - goal));
}

static float follow(uint32_t seed)
{
    nx_hand h;
    float yaw = 0;
    int left, up;
    nx_hand_take(&h, seed);
    for (int i = 0; i < STEPS; ++i) {
        nx_hand_move(&h, yaw, 0, i & 1 ? 1.2f : 1.6f, 0, NX_HAND_LOOK, 0.3f, &left, &up);
        yaw = nx_hand_wrap(yaw + (float)left * NX_HAND_COUNT);
    }
    return yaw;
}

int main(void)
{
    static const float goals[] = {0.1f, -0.6f, 1.5f, -2.9f};
    float one[STEPS], same[STEPS], other[STEPS];
    for (uint32_t seed = 1; seed <= 200; ++seed)
        for (int t = 0; t < 4; ++t) {
            CHECK(turn(seed, goals[t], (int)(seed & 1), one) < 0.06f);
            for (int i = STEPS - 60; i < STEPS; ++i)
                CHECK(one[i] == one[STEPS - 1]);
        }
    for (uint32_t seed = 1; seed <= 200; ++seed)
        CHECK(follow(seed) > 0.8f);
    turn(7, 1.5f, NX_HAND_LOOK, one);
    turn(7, 1.5f, NX_HAND_LOOK, same);
    turn(8, 1.5f, NX_HAND_LOOK, other);
    CHECK(!memcmp(one, same, sizeof one));
    CHECK(memcmp(one, other, sizeof one));
    for (int i = 0; i < 4; ++i)
        CHECK(!one[i]);
    printf("test_hand: ok\n");
    return 0;
}
