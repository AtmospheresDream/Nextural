#ifndef NX_HAND_H
#define NX_HAND_H

#include <math.h>
#include <stdint.h>
#include <string.h>

#define NX_HAND_COUNT 0.0032f

enum { NX_HAND_LOOK, NX_HAND_AIM };

typedef struct {
    uint32_t seed;
    int age, lasts, rest, waits, late, mode;
    float yaw, pitch, bow, rough;
    float goal_yaw, goal_pitch, drift_yaw, drift_pitch;
    float owed_left, owed_up;
} nx_hand;

static inline float nx_hand_wrap(float a)
{
    return a - 6.28318531f * floorf(a / 6.28318531f + 0.5f);
}

static inline float nx_hand_any(nx_hand *h, float low, float high)
{
    h->seed ^= h->seed << 13;
    h->seed ^= h->seed >> 17;
    h->seed ^= h->seed << 5;
    return low + (high - low) * (float)(h->seed >> 8) / 16777216.0f;
}

static inline void nx_hand_take(nx_hand *h, uint32_t seed)
{
    memset(h, 0, sizeof *h);
    h->seed = (seed + 1) * 2654435761u | 1;
    h->goal_yaw = h->goal_pitch = 1e9f;
}

static inline float nx_hand_share(int age, int lasts)
{
    float u = age >= lasts ? 1 : powf((float)age / (float)lasts, 0.8f);
    return u * u * u * (10 + u * (-15 + 6 * u));
}

static inline void nx_hand_pull(nx_hand *h, float yaw, float pitch)
{
    const int aims = h->mode == NX_HAND_AIM;
    const float far = sqrtf(yaw * yaw + pitch * pitch);
    const float by = far > 1.2f ? nx_hand_any(h, 0.74f, 0.9f) : nx_hand_any(h, 0.92f, 1.04f);
    const float seconds = aims ? 0.10f + 0.085f * log2f(1 + far / 0.09f) : 0.17f + 0.13f * log2f(1 + far / 0.09f);
    h->late = 0;
    h->yaw = yaw * by;
    h->pitch = pitch * by;
    h->bow = far * nx_hand_any(h, -0.05f, 0.05f);
    h->age = 0;
    h->lasts = 3 + (int)(seconds * 60 * nx_hand_any(h, 0.85f, 1.2f));
    h->rest = (int)(aims ? nx_hand_any(h, 0, 6) : nx_hand_any(h, 3, 14));
}

static inline int nx_hand_whole(float *owed, float angle)
{
    *owed += angle / NX_HAND_COUNT;
    const float n = floorf(*owed + 0.5f);
    *owed -= n;
    return (int)n;
}

static inline void nx_hand_move(nx_hand *h, float have_yaw, float have_pitch, float goal_yaw, float goal_pitch, int mode, float slack, int *left, int *up)
{
    const float moved_yaw = nx_hand_wrap(goal_yaw - h->goal_yaw), moved_pitch = goal_pitch - h->goal_pitch;
    const int jumps = fabsf(moved_yaw) + fabsf(moved_pitch) > 0.12f || mode != h->mode;
    float by_yaw = 0, by_pitch = 0;
    h->goal_yaw = goal_yaw;
    h->goal_pitch = goal_pitch;
    if (jumps) {
        h->mode = mode;
        h->drift_yaw = h->drift_pitch = 0;
        if (h->waits <= 0 && !h->late)
            h->late = 1, h->waits = (int)(mode == NX_HAND_AIM ? nx_hand_any(h, 3, 8) : nx_hand_any(h, 6, 18));
    } else {
        h->drift_yaw += (moved_yaw - h->drift_yaw) * 0.12f;
        h->drift_pitch += (moved_pitch - h->drift_pitch) * 0.12f;
    }
    const float off_yaw = nx_hand_wrap(goal_yaw - have_yaw), off_pitch = goal_pitch - have_pitch;
    if (h->age < h->lasts) {
        const float was = nx_hand_share(h->age, h->lasts), now = nx_hand_share(++h->age, h->lasts);
        const float bend = h->bow * 4 * (now * (1 - now) - was * (1 - was));
        h->rough = h->rough * 0.6f + nx_hand_any(h, -0.16f, 0.16f);
        by_yaw = h->yaw * (now - was) * (1 + h->rough);
        by_pitch = h->pitch * (now - was) * (1 + h->rough) + bend;
    } else if (h->waits > 0)
        --h->waits;
    else if (h->rest > 0)
        --h->rest;
    else if (fabsf(off_yaw) > slack || fabsf(off_pitch) > slack * (mode == NX_HAND_AIM ? 1.0f : 1.6f))
        nx_hand_pull(h, off_yaw, off_pitch);
    else
        h->late = 0;
    if (mode == NX_HAND_AIM && h->waits <= 0) {
        by_yaw += h->drift_yaw * 0.85f;
        by_pitch += h->drift_pitch * 0.85f;
    }
    *left = nx_hand_whole(&h->owed_left, by_yaw);
    *up = nx_hand_whole(&h->owed_up, by_pitch);
}

#endif
