#include "mod_coop_time.h"

#include <math.h>
#include <string.h>

enum { BUCKET_MS = 3000, FORGET_MS = 20000, SNAP_MS = 250, SLIP_MS = 80, SLIP_MAX = 200, STEADY_MS = 60, PACE_MS = 250 };

float coop_turned(float angle) { return (float)remainder((double)angle, 2 * 3.14159265358979); }

double coop_steady(coop_beat *b, double now)
{
    double gap = now - b->real;
    if (!b->on || gap < 0 || gap > STEADY_MS || fabs(now - b->at) > 2 * STEADY_MS) {
        *b = (coop_beat){now, now, 1000.0 / 60, 1};
        return now;
    }
    b->pace += (gap - b->pace) * 0.1;
    b->real = now;
    b->at += b->pace;
    return b->at += fmax(-0.9 * b->pace, (now - b->at) * 0.2);
}

uint16_t coop_stamp(double now) { return (uint16_t)(uint64_t)fmax(0, now); }

double coop_clock_hear(coop_clock *c, uint16_t sent, double now)
{
    double late;
    if (!c->on || now - c->heard > FORGET_MS || now < c->heard) {
        memset(c, 0, sizeof *c);
        c->sent = sent;
        c->since = now;
        c->low[0] = c->low[1] = c->shift = now - sent;
        c->on = 1;
    } else {
        double at = c->sent + (int16_t)(uint16_t)(sent - (uint16_t)(uint64_t)c->sent);
        late = now - at;
        if (now - c->since > BUCKET_MS) {
            c->low[1] = c->low[0];
            c->low[0] = late;
            c->since = now;
        }
        c->low[0] = fmin(c->low[0], late);
        c->heard = now;
        if (at < c->sent)
            return at;
        c->sent = at;
    }
    c->heard = now;
    return c->sent;
}

double coop_clock_show(coop_clock *c, double now)
{
    double off = fmin(c->low[0], c->low[1]) - c->shift, most = fmax(0, now - c->looked) * 0.05;
    c->shift += fabs(off) > SNAP_MS || !c->looked ? off : fmax(-most, fmin(off, most));
    c->looked = now;
    return now - c->shift - COOP_PAST;
}

double coop_clock_mine(const coop_clock *c, double sent) { return sent + fmin(c->low[0], c->low[1]); }

void coop_track_clear(coop_track *t) { memset(t, 0, sizeof *t); }

double coop_track_last(const coop_track *t) { return t->n ? t->known[t->n - 1].at : 0; }

static float apart(int part, float from, float to)
{
    return part == COOP_TURN || part == COOP_PITCH ? coop_turned(to - from) : to - from;
}

static int plain(const coop_track *t, double at, float v[COOP_PARTS])
{
    const coop_known *a = t->known, *end = t->known + t->n - 1, *b;
    double share = 0;
    if (!t->n)
        return 0;
    while (a < end && a[1].at <= at)
        ++a;
    memcpy(v, a->v, sizeof a->v);
    b = a + 1;
    if (a < end && at > a->at && !b->jump)
        share = (at - a->at) / (b->at - a->at);
    else if (a == end && a > t->known && !a->jump && at > a->at && a->at - a[-1].at < PACE_MS) {
        share = fmin(at - a->at, COOP_AHEAD) / (a->at - a[-1].at);
        b = a--;
    }
    for (int i = 0; share > 0 && i < COOP_PARTS; ++i)
        v[i] += (float)(share * (double)apart(i, a->v[i], b->v[i]));
    return 1;
}

void coop_track_add(coop_track *t, double at, const float v[COOP_PARTS], int jump)
{
    float before[COOP_PARTS], after[COOP_PARTS], far = 0;
    int i = t->n, shown = t->looked > 0 && plain(t, t->looked, before);
    while (i && t->known[i - 1].at > at)
        --i;
    if ((i && t->known[i - 1].at == at) || (!i && t->n == COOP_KNOWN))
        return;
    if (t->n == COOP_KNOWN) {
        memmove(t->known, t->known + 1, (COOP_KNOWN - 1) * sizeof *t->known);
        --t->n;
        --i;
    }
    memmove(t->known + i + 1, t->known + i, (size_t)(t->n - i) * sizeof *t->known);
    t->known[i].at = at;
    t->known[i].jump = jump;
    memcpy(t->known[i].v, v, sizeof t->known[i].v);
    ++t->n;
    if (!shown || !plain(t, t->looked, after))
        return;
    for (int k = 0; k < COOP_PARTS; ++k)
        t->slip[k] += apart(k, after[k], before[k]);
    for (int k = 0; k < 3; ++k)
        far += t->slip[k] * t->slip[k];
    if (jump || far > SLIP_MAX * (float)SLIP_MAX)
        memset(t->slip, 0, sizeof t->slip);
}

int coop_track_look(coop_track *t, double at, float v[COOP_PARTS])
{
    float fade = (float)exp(-fmax(0, at - t->looked) / SLIP_MS);
    if (!plain(t, at, v))
        return 0;
    for (int i = 0; i < COOP_PARTS; ++i)
        v[i] += t->slip[i] *= fade;
    t->looked = at;
    return 1;
}
