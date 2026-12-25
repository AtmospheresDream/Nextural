#include "mod_coop_view.h"
#include <math.h>

enum { TOO_NEAR = 5, HALF_HEIGHT = 240 };
#define GAP 0.1f

static void to_eye(const coop_view *v, const float at[3], float eye[3])
{
    for (int i = 0; i < 3; ++i)
        eye[i] = v->view[i] * at[0] + v->view[4 + i] * at[1] + v->view[8 + i] * at[2] + v->view[12 + i];
}

float coop_view_point(const coop_view *v, const float at[3], float out[2])
{
    float eye[3], c[4];
    to_eye(v, at, eye);
    for (int i = 0; i < 4; ++i)
        c[i] = v->lens[i] * eye[0] + v->lens[4 + i] * eye[1] + v->lens[8 + i] * eye[2] + v->lens[12 + i];
    if (!(c[3] >= TOO_NEAR) || !isfinite(c[0]) || !isfinite(c[1]))
        return 0;
    out[0] = 0.5f + c[0] / c[3] / 2;
    out[1] = 0.5f - c[1] / c[3] / 2;
    return c[3];
}

float coop_view_size(const coop_view *v, float height, float depth) { return height * v->lens[5] / depth * HALF_HEIGHT; }

int coop_view_side(const coop_view *v, const float at[3], int before, float *along)
{
    float eye[3], point[2];
    to_eye(v, at, eye);
    float flat = sqrtf(eye[0] * eye[0] + eye[2] * eye[2]), aside = atan2f(eye[0], -eye[2]), over = atan2f(eye[1], flat);
    float wide = atanf(1 / fmaxf(v->lens[0], 0.01f)), tall = atanf(1 / fmaxf(v->lens[5], 0.01f));
    float slack = before == COOP_ABOVE || before == COOP_BELOW ? 0.06f : -0.06f;
    if (fabsf(aside) < wide + slack && fabsf(over) > tall / 2) {
        *along = coop_view_point(v, at, point) > 0 ? fminf(1, fmaxf(0, point[0])) : 0.5f + aside / wide / 2;
        return over > 0 ? COOP_ABOVE : COOP_BELOW;
    }
    *along = fminf(1, fmaxf(0, 0.5f - over / tall / 2));
    if (fabsf(aside) > 2.97f && (before == COOP_LEFT || before == COOP_RIGHT))
        return before;
    return aside < 0 ? COOP_LEFT : COOP_RIGHT;
}

static int meets(const coop_box *a, const coop_box *b)
{
    return a->x < b->x + b->w && b->x < a->x + a->w && a->y < b->y + b->h && b->y < a->y + a->h;
}

int coop_view_free(const coop_box *b, const coop_box *taken, int n)
{
    for (int i = 0; i < n; ++i)
        if (meets(b, &taken[i]))
            return 0;
    return 1;
}

static int slide(coop_box *b, const coop_box *taken, int n, float top, float bottom, int down)
{
    for (int tries = 0, i = 0; i < n; ++i)
        if (meets(b, &taken[i])) {
            b->y = down ? taken[i].y + taken[i].h + GAP : taken[i].y - b->h - GAP;
            if (++tries > 2 * n || b->y < top || b->y + b->h > bottom)
                return 0;
            i = -1;
        }
    return 1;
}

void coop_view_place(coop_box *b, const coop_box *taken, int n, float width, float top, float bottom, int down)
{
    static const float aside[] = {0, -0.5f, 0.5f, -1, 1, -2, 2};
    b->y = fmaxf(top, fminf(b->y, bottom - b->h));
    coop_box best = *b;
    best.x = fmaxf(4, fminf(b->x, width - 4 - b->w));
    for (int i = 0; i < 14; ++i) {
        coop_box now = *b;
        now.x = fmaxf(4, fminf(b->x + aside[i / 2] * b->w, width - 4 - b->w));
        if (slide(&now, taken, n, top, bottom, i % 2 ? !down : down)) {
            best = now;
            break;
        }
    }
    *b = best;
}
