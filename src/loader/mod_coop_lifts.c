#include "mod_coop_state.h"

enum { LIFTS = 32, EVERY = 6, BOARDING = 12, RESTS = 60, STUCK_AFTER = 4, STUCK_FOR = 20, SILENCE = 30, FAR_FRAMES = 30, CLOSE = 6, NEAR = 512, HANGS = 30 };
#define STEP_MS (1000.0 / 60)
#define MOST_EXTRA 0.75f
#define RIDERS_EXTRA 0.25f

typedef struct {
    nx_game_ent ent;
    float start[3], told, pace, top, stopped;
    nx_lift was;
    uint32_t mark, aboard;
    int state;
    unsigned heard, own, moved, busy, boarding;
    unsigned until[NX_NET_PEERS_MAX + 1];
    float below[NX_NET_PEERS_MAX + 1];
} lift;

static lift lifts[LIFTS];
static int nlifts;
static int hangs;

int coop_carrier(const char *kind) { return strstr(kind, "Vator") || !strncmp(kind, "xPath", 5); }

uint32_t coop_mark(const char *kind, const float start[3])
{
    uint32_t mark = 2166136261u;
    for (; *kind; ++kind)
        mark = (mark ^ (uint8_t)*kind) * 16777619u;
    for (int i = 0; i < 3; ++i)
        mark = (mark ^ (uint32_t)lroundf(start[i])) * 16777619u;
    mark ^= mark >> 16;
    return mark & 0xffff ? mark : 1;
}

static int steps_to(int id)
{
    nx_net_peer list[NX_NET_PEERS_MAX];
    int n = nx_net_peers(coop.net, list, NX_NET_PEERS_MAX);
    while (n && list[n - 1].id != id)
        --n;
    return n ? (int)(fmin(400, fmax(0, list[n - 1].ping)) / 2 / STEP_MS) : 0;
}

void coop_lift_seen(const nx_actor *a)
{
    nx_lift now;
    for (int i = 0; i < nlifts; ++i)
        if (coop_same_ent(lifts[i].ent, a->ent))
            return;
    if (nlifts == LIFTS || !nx_engine_lift(a->ent, &now, 0))
        return;
    lifts[nlifts] = (lift){.ent = a->ent, .mark = coop_mark(a->kind, a->start) & 0xffff, .was = now, .pace = 1, .moved = coop.ticks,
                           .own = coop.ticks - 1000, .heard = coop.ticks - 1000, .busy = coop.ticks - 1000};
    memcpy(lifts[nlifts++].start, a->start, sizeof a->start);
}

static void tell(const lift *l, const nx_lift *now, int stuck)
{
    int state = (now->still ? STILL : 0) | (now->up && (now->frame > 0 || !now->still) ? UP : 0) | (stuck ? STUCK : 0);
    nx_net_value v[4] = {{0}, {.num = stuck > 1 ? l->stopped : now->frame}, {.num = coop.round}, {.num = state}};
    for (int i = 0; i < 3; ++i)
        v[0].vec[i] = l->start[i];
    nx_net_send(coop.net, coop.wire, nx_net_is_host(coop.net) ? NX_NET_TO_ALL : NX_NET_HOST_ID, RIDE, v, 4);
}

static int hold(const lift *l, nx_lift *now, float at)
{
    float most = (1 + MOST_EXTRA) * l->pace;
    now->frame += fmaxf(-most, fminf(most, at - now->frame)) + (now->up ? -l->pace : l->pace);
    return 1;
}

static int go(nx_lift *now, int up)
{
    *now = (nx_lift){up ? fmaxf(1, now->frame) : now->frame, HELD + 1, 0, up};
    return 1;
}

static int lead(lift *l, nx_lift *now, int rides, int stuck)
{
    uint32_t aboard = 0;
    int set = 0, late = 0, rest = now->still && !now->up, news = l->own == coop.ticks;
    for (int id = 2; id <= NX_NET_PEERS_MAX; ++id)
        if (coop_here(id) && people[id].hp && (people[id].flags & RIDING) && people[id].lift == l->mark) {
            aboard |= 1u << id;
            if (!(l->aboard >> id & 1)) {
                int delay = steps_to(id);
                if (delay > late)
                    late = delay;
            }
        }
    if (!aboard || !rest)
        l->boarding = 0;
    else if (aboard & ~l->aboard && !l->boarding)
        l->boarding = coop.ticks + (unsigned)(late < BOARDING ? BOARDING - late : 1);
    l->aboard = aboard;
    if (l->boarding && (int)(coop.ticks - l->boarding) >= 0) {
        l->boarding = 0;
        set = news = go(now, 1);
    }
    if ((aboard || rides) && now->still && now->up && now->frame > 0) {
        now->wait = HELD;
        set = 1;
    }
    if (!now->still && !now->up) {
        l->stopped = -1;
        for (int id = 2; id <= NX_NET_PEERS_MAX; ++id)
            if (l->until[id] && (int)(l->until[id] - coop.ticks) > 0)
                l->stopped = fmaxf(l->stopped, l->below[id]);
        if (l->stopped >= 0 && (!stuck || l->stopped > now->frame)) {
            set = hold(l, now, l->stopped);
            stuck = 2;
        }
    }
    if (!now->still || now->up)
        l->busy = coop.ticks;
    if (coop.ticks - l->busy < RESTS && (news || coop.ticks % EVERY == 0))
        tell(l, now, stuck);
    return set;
}

static int follow(lift *l, nx_lift *now, int rides, int stuck, int below)
{
    int up = (l->state & UP) != 0, still = (l->state & STILL) != 0, late = steps_to(NX_NET_HOST_ID);
    int alone = coop.ticks - l->heard > SILENCE, waits = now->still && now->up && now->frame <= 0;
    if (coop.ticks % EVERY == 0 && !now->still && (now->up ? rides && alone : stuck && below))
        tell(l, now, stuck);
    if (alone || stuck || waits ||
        ((now->up != up || now->still != still) && coop.ticks - l->own < (unsigned)(2 * late + BOARDING)))
        return 0;
    if (now->up != up)
        return go(now, up);
    if (now->still) {
        now->wait = HELD;
        return up;
    }
    if (l->state & STUCK)
        return hold(l, now, l->told);
    float extra = (rides ? RIDERS_EXTRA : MOST_EXTRA) * l->pace, want = l->told, most = l->top > 0 ? l->top : fmaxf(l->told, now->frame), off;
    if (!(l->state & STILL))
        want += (up ? l->pace : -l->pace) * (float)(coop.ticks - l->heard + (unsigned)late);
    off = fmaxf(0, up ? fminf(want, most) : want) - now->frame;
    if (fabsf(off) > FAR_FRAMES * l->pace && !rides && !below) {
        now->frame += off;
        return 1;
    }
    off -= fmaxf(-CLOSE * l->pace, fminf(CLOSE * l->pace, off));
    if (off != 0)
        now->frame += fmaxf(-extra, fminf(extra, off * 0.1f));
    return off != 0;
}

void coop_lifts_frame(void)
{
    nx_actor self, under = {0}, a;
    int here = coop_local_player(&self) && self.hp > 0, on = here && nx_engine_ridden(self.ent, &under);
    hangs -= hangs > 0;
    for (int i = 0; i < nlifts; ++i) {
        lift *l = &lifts[i];
        nx_lift now;
        if (!nx_engine_actor(l->ent, &a) || !nx_engine_lift(l->ent, &now, 0)) {
            *l = lifts[--nlifts];
            --i;
            continue;
        }
        float step = now.up ? now.frame - l->was.frame : l->was.frame - now.frame;
        if (now.still && now.up)
            l->top = now.frame;
        if (step > 0 || now.still)
            l->moved = coop.ticks;
        if (step > 0 && step < 8 && !now.still)
            l->pace = step;
        if (now.up != l->was.up || now.still != l->was.still)
            l->own = coop.ticks;
        int rides = on && coop_same_ent(under.ent, l->ent), stuck = coop.ticks - l->moved > STUCK_AFTER;
        int below = here && !rides && self.pos[1] < a.pos[1] && fabsf(self.pos[0] - a.pos[0]) < NEAR && fabsf(self.pos[2] - a.pos[2]) < NEAR;
        if (below && !now.still && !now.up && coop.ticks - l->moved > HANGS)
            hangs = 3;
        if (nx_net_is_host(coop.net) ? lead(l, &now, rides, stuck) : follow(l, &now, rides, stuck, below))
            nx_engine_lift(l->ent, &now, 1);
        l->was = now;
    }
}

void coop_lifts_left(int id)
{
    for (int i = 0; i < nlifts; ++i) {
        lifts[i].until[id] = 0;
        lifts[i].aboard &= ~(1u << id);
    }
}

int coop_hear_lift(int from, const float start[3], float frame, int state)
{
    for (int i = 0; i < nlifts; ++i) {
        lift *l = &lifts[i];
        if (coop_apart(l->start, start) >= 1)
            continue;
        if (nx_net_is_host(coop.net)) {
            if (state & STUCK) {
                if (!l->until[from] || (int)(l->until[from] - coop.ticks) <= 0)
                    l->below[from] = fmaxf(0, fminf(frame, l->top));
                l->until[from] = coop.ticks + STUCK_FOR;
            } else if (state == UP && l->was.still && !l->was.up)
                l->boarding = coop.ticks ? coop.ticks : 1;
            return 1;
        }
        l->told = frame;
        l->state = state;
        l->heard = coop.ticks;
        if (state == (STILL | UP))
            l->top = frame;
        return 1;
    }
    return 0;
}

int coop_lift_hangs(void) { return nx.ctx->in_level && hangs; }

void coop_lifts_reset(void)
{
    nlifts = hangs = 0;
}
