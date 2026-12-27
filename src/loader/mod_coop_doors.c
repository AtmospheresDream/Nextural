#include "mod_coop_state.h"

enum { SETS = 24, SLOTS = 16, AGAIN = 30, LEVERS = 512, REPLAY = 128, BEHIND = 24, NUDGE = 6 };
enum { WAITING = SETS * NX_NET_PEERS_MAX, PAST = 1024, REPEATS = 4 };
enum { NOBODY = INT32_MAX, EVERY_ONE = INT32_MIN, HOPS = 8, DEAF = 60 };
#define FIELD "xEnergyDoor"
#define TIMER "xTimeTrig"
#define FOR_ONE "own"
#define PAD "xNumPad"
enum { PADS = 16, PAD_STEPS = 8 };
enum { RIDES = 12, PASSED_MS = 1000, OWN = 50, MOST = 90 };

typedef struct {
    char kind[NX_NET_KIND_MAX + 1];
    float start[3];
    unsigned at;
    int from;
    uint8_t met, turn;
} use;

typedef struct {
    uint64_t passing;
    int rides, passed, turn, fresh;
} guest;

static guest guests[NX_NET_PEERS_MAX + 1];
static use waiting[WAITING], done[SLOTS], past[PAST + 1];
static int npast, repeated;
static struct {
    nx_game_ent door;
    unsigned until;
    int up;
} followed[SLOTS];
static struct {
    nx_game_ent ent;
    int ready;
} pads[PADS];
static int nwaiting, relaying;
static struct {
    uint32_t mark;
    uint8_t turn;
} counted[LEVERS];
static unsigned deaf_at, done_at, uses[NX_NET_PEERS_MAX + 1];

static const char *const levers[] = {"xSwitch",   "xSwitchUse",  "xActivator",  "xNumPad",
                                     "xLiftCall", "xTargButton", "xPathButton", "xPathUse",
                                     "xDoorUse",  "xDoorUseStay", "xTrig",      "xTrigMulti"};
static const char *const items[] = {"xItem", "xWalkItem", "xFixedItem", "xKeyCard"};

static int lever(const char *kind) { return coop_listed(kind, levers, NX_COUNT(levers)); }
static int item(const char *kind) { return coop_listed(kind, items, NX_COUNT(items)); }
int coop_usable(const char *kind) { return lever(kind) || item(kind); }
int coop_door(const char *kind) { return !strncmp(kind, "xDoorKey", 8) || !strncmp(kind, "xDoorUse", 8); }
int coop_mover(const char *kind) { return !strcmp(kind, LIFT) || coop_door(kind); }

static uint8_t *turn_of(const char *kind, const float start[3])
{
    uint32_t mark = coop_mark(kind, start);
    if (!strncmp(kind, "xTrig", 5) || item(kind))
        return NULL;
    for (unsigned i = 0; i < LEVERS; ++i) {
        unsigned at = (mark + i) % LEVERS;
        if (!counted[at].mark)
            counted[at].mark = mark;
        if (counted[at].mark == mark)
            return &counted[at].turn;
    }
    return NULL;
}

static int in_turn(const char *kind, const float start[3], unsigned turn, int replay)
{
    uint8_t *now = turn_of(kind, start);
    if (!now)
        return 1;
    if (!replay && ((turn - *now) & (REPLAY - 1)) >= REPLAY / 2)
        return 0;
    *now = (uint8_t)((turn + !replay) & (REPLAY - 1));
    return 1;
}

static int room(int to, int from)
{
    guest *g = &guests[from];
    uint64_t now = nx_net_now_ms();
    if (now - g->passing >= PASSED_MS) {
        g->passing = now;
        g->rides = g->passed = 0;
    }
    return nx_net_spare(coop.net, coop.wire, to, (unsigned)(OWN + (g->passed < MOST - OWN ? g->passed : MOST - OWN)));
}

static int send_use(int to, const char *kind, const float start[3], unsigned turn)
{
    nx_net_value v[4] = {{0}};
    for (int i = 0; i < 3; ++i)
        v[0].vec[i] = start[i];
    v[1].str = kind;
    v[1].len = strlen(kind);
    v[2].num = coop.round;
    v[3].num = turn;
    return nx_net_send(coop.net, coop.wire, to, USE, v, 4);
}

static int turns(int lane, int last) { return (lane - last + NX_NET_PEERS_MAX) % (NX_NET_PEERS_MAX + 1); }

static int lane(int id, int i) { return i < guests[id].fresh ? 0 : past[i].from; }

static int next_use(int id)
{
    int best = -1, last = guests[id].turn;
    unsigned full = 0;
    for (int i = 0; i < npast; ++i) {
        int from = lane(id, i);
        if (past[i].met >> (id - 1) & 1 || full >> from & 1 ||
            (best >= 0 && turns(from, last) >= turns(lane(id, best), last)))
            continue;
        if (room(id, from ? from : coop_me()))
            best = i;
        else
            full |= 1u << from;
    }
    return best;
}

static int find_twin(int (*want)(const char *), const char *kind, const float start[3], nx_actor *out)
{
    static nx_actor all[128];
    float best = 64;
    int found = 0;
    for (unsigned part = 0; part < SLICES; ++part) {
        size_t n = nx_engine_actors(want, part, SLICES, all, NX_COUNT(all));
        for (size_t i = 0; i < n; ++i) {
            float off[3], d;
            for (int j = 0; j < 3; ++j)
                off[j] = all[i].start[j] - start[j];
            d = off[0] * off[0] + off[2] * off[2] + off[1] * off[1] * (kind ? 1 : 1e-5f);
            if ((!kind || !strcmp(all[i].kind, kind)) && d < best) {
                best = d;
                *out = all[i];
                found = 1;
            }
        }
    }
    return found;
}

static int lately(const char *kind, const float start[3])
{
    for (int i = 0; i < SLOTS; ++i)
        if (done[i].at && coop.ticks - done[i].at < AGAIN && !strcmp(done[i].kind, kind) &&
            coop_apart(done[i].start, start) < 1)
            return 1;
    return 0;
}

static void note(const char *kind, const float start[3])
{
    use *u = &done[done_at++ % SLOTS];
    strcpy(u->kind, kind);
    memcpy(u->start, start, sizeof u->start);
    u->at = coop.ticks ? coop.ticks : 1;
}

static void forget(int i)
{
    memmove(&past[i], &past[i + 1], (size_t)(--npast - i) * sizeof *past);
    for (int id = 0; id <= NX_NET_PEERS_MAX; ++id)
        guests[id].fresh -= guests[id].fresh > i;
}

void coop_uses_restart(int id)
{
    guests[id].fresh = npast;
    for (int i = 0; i < npast; ++i)
        past[i].met &= (uint8_t)~(1u << (id - 1));
}

void coop_uses_introduce(int id)
{
    int i = next_use(id);
    if (i < 0)
        return;
    const uint8_t *now = i < guests[id].fresh ? turn_of(past[i].kind, past[i].start) : NULL;
    if (!send_use(id, past[i].kind, past[i].start, now ? *now | REPLAY : past[i].turn))
        return;
    past[i].met |= (uint8_t)(1u << (id - 1));
    guests[id].turn = lane(id, i);
}

static int remember(int from, const char *kind, const float start[3], unsigned turn)
{
    int most = npast < PAST / 2 ? REPEATS : 2;
    use *u = &past[npast++];
    strcpy(u->kind, kind);
    memcpy(u->start, start, sizeof u->start);
    u->from = from;
    u->turn = (uint8_t)turn;
    u->met = (uint8_t)(1u << (from - 1));
    for (;;) {
        int same[REPEATS + 1], n = 0, first = 0, second = 1, keep;
        for (int i = 0; i < npast && n <= REPEATS; ++i)
            if (!strcmp(past[i].kind, kind) && coop_apart(past[i].start, start) < 1)
                same[n++] = i;
        if (n <= most)
            break;
        for (int i = 0, found = 0; i < n && !found; ++i)
            for (int j = i + 1; j < n && !found; ++j)
                if (past[same[i]].from == past[same[j]].from)
                    first = i, second = j, found = 1;
        for (keep = n - 1; keep == first || keep == second;)
            --keep;
        past[same[keep]].met ^= past[same[first]].met ^ past[same[second]].met;
        forget(same[second]);
        forget(same[first]);
    }
    if (npast <= PAST)
        return 1;
    --npast;
    return 0;
}

static void tell_use(int from, const char *kind, const float start[3], unsigned turn)
{
    if (!nx_net_is_host(coop.net))
        send_use(NX_NET_HOST_ID, kind, start, turn);
    else if (!strcmp(kind, "xTrigMulti") || !remember(from, kind, start, turn))
        for (int id = 2; id <= NX_NET_PEERS_MAX; ++id)
            if (id != from && people[id].ready && coop_here(id) && room(id, from))
                send_use(id, kind, start, turn);
    if (nx_net_is_host(coop.net))
        ++guests[from].passed;
}

static int timer(const char *kind) { return !strcmp(kind, TIMER); }

static void own_timers(int sends, int mine)
{
    static nx_actor all[128];
    nx_wire w;
    if (sends <= 0 && sends != EVERY_ONE)
        return;
    size_t n = nx_engine_actors(timer, 0, 1, all, NX_COUNT(all));
    for (size_t i = 0; i < n; ++i)
        if (nx_engine_wire(all[i].ent, &w, 0) && !strcmp(w.name, FOR_ONE) &&
            (mine ? w.tag < 0 && (sends == EVERY_ONE || w.tag == ~sends) : w.tag == sends)) {
            w.tag = ~w.tag;
            nx_engine_wire(all[i].ent, &w, 1);
            deaf_at = coop.ticks;
        }
}

static int key(const char *param) { return strstr(param, "key") != NULL; }

static void on_use(const nx_used *u)
{
    nx_actor self, left;
    if (relaying || !coop.joined || !coop_local_player(&self) || u->who != self.ent.index ||
        strlen(u->kind) > NX_NET_KIND_MAX ||
        (item(u->kind) && !key(u->param) && (u->sends <= 0 || nx_engine_actor(u->ent, &left))) ||
        (!strncmp(u->kind, "xTrig", 5) && lately(u->kind, u->start)))
        return;
    uint8_t *turn = turn_of(u->kind, u->start);
    own_timers(u->sends, 1);
    note(u->kind, u->start);
    coop_pressed(coop_me());
    tell_use(coop_me(), u->kind, u->start, turn ? *turn : 0);
    if (!turn)
        return;
    *turn = (*turn + 1) & (REPLAY - 1);
    coop.pressed_at = nx_net_now_ms();
}

static int pad(const char *kind) { return !strcmp(kind, PAD); }

static void watch_pads(void)
{
    static nx_actor all[PADS];
    nx_actor self;
    size_t n = nx_engine_actors(pad, 0, 1, all, PADS);
    for (size_t i = 0; i < n; ++i) {
        nx_wire w;
        if (!nx_engine_wire(all[i].ent, &w, 0))
            continue;
        int typed = pads[i].ready && !w.ready && coop_same_ent(pads[i].ent, all[i].ent);
        pads[i].ent = all[i].ent;
        pads[i].ready = w.ready;
        if (!typed || w.sends <= 0 || !coop.joined || !coop_local_player(&self))
            continue;
        nx_used u = {.ent = all[i].ent, .kind = PAD, .sends = w.sends, .who = self.ent.index};
        memcpy(u.start, all[i].start, sizeof u.start);
        on_use(&u);
        w.sends = 0;
        nx_engine_wire(all[i].ent, &w, 1);
    }
}

static int shared(const nx_actor *a)
{
    char param[65];
    nx_wire w;
    return !item(a->kind) || (nx_engine_param(a->ent, param) && key(param)) || (nx_engine_wire(a->ent, &w, 0) && w.sends > 0);
}

void coop_hear_use(int from, const nx_net_value *v)
{
    use *u = &waiting[nwaiting];
    int queued = 0, host = nx_net_is_host(coop.net), most = host ? SETS : WAITING;
    unsigned turn = (unsigned)v[3].num;
    nx_actor twin;
    if ((unsigned)v[2].num != coop.round || !v[1].len || v[1].len > NX_NET_KIND_MAX || nwaiting == WAITING ||
        ++uses[from] > (unsigned)most)
        return;
    for (int i = 0; i < nwaiting; ++i)
        queued += waiting[i].from == from;
    if (queued >= most)
        return;
    memcpy(u->kind, v[1].str, v[1].len);
    u->kind[v[1].len] = 0;
    u->from = from;
    for (int i = 0; i < 3; ++i)
        u->start[i] = (float)v[0].vec[i];
    if (!coop_usable(u->kind))
        return;
    if (host) {
        if (!nx.ctx->in_level || !find_twin(coop_usable, u->kind, u->start, &twin) || !shared(&twin))
            return;
        memcpy(u->start, twin.start, sizeof u->start);
    }
    if (!in_turn(u->kind, u->start, turn & (REPLAY - 1), !host && turn & REPLAY))
        return;
    if (host) {
        tell_use(from, u->kind, u->start, turn & (REPLAY - 1));
    }
    ++nwaiting;
}

static int wired(const char *kind) { return !strcmp(kind, FIELD) || !strcmp(kind, TIMER); }

static void leave_fields_open(int sends)
{
    static nx_actor all[128];
    int32_t tags[HOPS] = {sends};
    int hops = 1;
    nx_wire w;
    size_t n = nx_engine_actors(wired, 0, 1, all, NX_COUNT(all));
    for (int i = 0; i < hops; ++i)
        for (size_t j = 0; tags[i] && j < n; ++j) {
            if (!nx_engine_wire(all[j].ent, &w, 0) || w.tag != tags[i])
                continue;
            if (!strcmp(all[j].kind, TIMER)) {
                if (hops < HOPS)
                    tags[hops++] = w.sends;
            } else if (w.off) {
                w.tag = NOBODY;
                nx_engine_wire(all[j].ent, &w, 1);
            }
        }
}

static void send_for(const nx_actor *thing, nx_wire *w)
{
    char tag[16];
    snprintf(tag, sizeof tag, "%d", w->sends);
    nx.api.trigger(nx.api.ctx, tag);
    w->sends = 0;
    nx_engine_wire(thing->ent, w, 1);
}

static void repeat_uses(void)
{
    nx_actor self, twin;
    nx_wire w = {0};
    char param[65];
    if (coop.ticks % 60 == 0)
        memset(uses, 0, sizeof uses);
    if (!nwaiting || !coop_local_player(&self))
        return;
    int next = 0;
    for (int i = 1; i < nwaiting; ++i)
        if (turns(waiting[i].from, repeated) < turns(waiting[next].from, repeated))
            next = i;
    use u = waiting[next];
    repeated = u.from;
    memmove(&waiting[next], &waiting[next + 1], (size_t)(--nwaiting - next) * sizeof *waiting);
    if (!find_twin(coop_usable, u.kind, u.start, &twin) || !shared(&twin))
        return;
    note(u.kind, u.start);
    nx_engine_wire(twin.ent, &w, 0);
    if (pad(u.kind) && (!w.ready || w.sends <= 0))
        return;
    if (item(u.kind) || !strcmp(u.kind, "xTrig"))
        leave_fields_open(w.sends);
    own_timers(w.sends, 0);
    relaying = 1;
    if (item(u.kind) && nx_engine_param(twin.ent, param) && key(param)) {
        memcpy(twin.pos, self.pos, sizeof twin.pos);
        nx_engine_actor_set(&twin, NX_ACTOR_POS);
    } else {
        int32_t *end = nx_engine_gd_global(nx_addr_of("level.end"), sizeof *end, 1), ends = end ? *end : 0;
        coop_pressed(u.from);
        if (item(u.kind) || pad(u.kind))
            send_for(&twin, &w);
        else
            nx_engine_use(twin.ent, self.ent.index);
        if (end && !ends && *end) {
            ends = *end;
            *end = 0;
            if (u.from)
                coop_exit(u.from, ends);
        }
    }
    relaying = 0;
}

static int echoed(nx_game_ent door, int up)
{
    for (int i = 0; i < SLOTS; ++i)
        if (coop_same_ent(followed[i].door, door))
            return !up || followed[i].up;
    return 0;
}

void coop_tell_ride(const nx_actor *a)
{
    nx_lift l;
    if (!nx_engine_lift(a->ent, &l, 0) || (l.still && !l.up) || echoed(a->ent, l.up))
        return;
    nx_net_value v[4] = {{0}, {.num = l.frame}, {.num = coop.round}, {.num = (l.still ? STILL : 0) | (l.up ? UP : 0)}};
    for (int i = 0; i < 3; ++i)
        v[0].vec[i] = a->start[i];
    nx_net_send(coop.net, coop.wire, nx_net_is_host(coop.net) ? NX_NET_TO_ALL : NX_NET_HOST_ID, RIDE, v, 4);
}

static void follow(nx_actor *door, int still, int up)
{
    int slot = -1;
    for (int i = 0; i < SLOTS; ++i) {
        if (coop_same_ent(followed[i].door, door->ent)) {
            slot = i;
            break;
        }
        if (slot < 0 && !followed[i].door.gen)
            slot = i;
    }
    if (slot < 0)
        return;
    followed[slot].door = door->ent;
    followed[slot].until = coop.ticks + (still ? 40 : 0);
    followed[slot].up = up;
    door->asleep = still;
    nx_engine_actor_set(door, NX_ACTOR_SLEEP);
}

static void let_go(int all)
{
    nx_actor door;
    nx_lift l;
    for (int i = 0; i < SLOTS; ++i) {
        if (!followed[i].door.gen || (!all && (int)(followed[i].until - coop.ticks) > 0))
            continue;
        if (nx_engine_actor(followed[i].door, &door)) {
            door.asleep = 0;
            nx_engine_actor_set(&door, NX_ACTOR_SLEEP);
        }
        if (all || !nx_engine_lift(followed[i].door, &l, 0) || (l.still && !l.up))
            followed[i].door.gen = 0;
    }
}

static void pass_ride(int from, const nx_net_value *v)
{
    guest *g = &guests[from];
    for (int id = 2; id <= NX_NET_PEERS_MAX; ++id)
        if (id != from && coop_here(id) && room(id, from) && g->rides < RIDES)
            nx_net_send(coop.net, coop.wire, id, RIDE, v, 4);
    ++g->rides;
    ++g->passed;
}

void coop_hear_ride(int from, const nx_net_value *v)
{
    nx_actor self, under, twin;
    nx_lift l;
    float start[3], off;
    int state = (int)v[3].num, still = state & STILL, up = (state & UP) != 0;
    if ((unsigned)v[2].num != coop.round || !(v[1].num >= 0 && v[1].num < 100000) || !nx.ctx->in_level)
        return;
    for (int i = 0; i < 3; ++i)
        start[i] = (float)v[0].vec[i];
    if (coop_hear_lift(from, start, (float)v[1].num, state) || !find_twin(coop_door, NULL, start, &twin) || !nx_engine_lift(twin.ent, &l, 0))
        return;
    if (nx_net_is_host(coop.net))
        pass_ride(from, v);
    if (coop.idle > 20 ||
        (coop_local_player(&self) && nx_engine_ridden(self.ent, &under) && coop_same_ent(under.ent, twin.ent)))
        return;
    if (still && !up)
        return;
    follow(&twin, still != 0, up);
    off = (float)v[1].num - l.frame;
    if (l.up != up || (l.still && !still) || fabsf(off) > 8)
        l = (nx_lift){still || fabsf(off) > BEHIND ? (float)v[1].num : l.frame + fmaxf(-NUDGE, fminf(NUDGE, off)), still ? HELD : HELD + 1, still != 0, up};
    else if (l.still)
        l.wait = HELD;
    else
        return;
    nx_engine_lift(twin.ent, &l, 1);
}

void coop_doors_left(int id)
{
    memset(&guests[id], 0, sizeof guests[id]);
    uses[id] = 0;
    for (int i = 0; i < nwaiting; ++i)
        if (waiting[i].from == id)
            waiting[i].from = 0;
}

void coop_doors_reset(void)
{
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
        guests[id].fresh = 0;
    nwaiting = npast = 0;
    memset(done, 0, sizeof done);
    memset(counted, 0, sizeof counted);
    memset(followed, 0, sizeof followed);
}

void coop_doors_release(void)
{
    let_go(1);
    own_timers(EVERY_ONE, 1);
    nwaiting = 0;
    nx_engine_watch_use(coop_usable, NULL);
}

void coop_doors_frame(void)
{
    if (coop.ticks % 60 == 1)
        nx_engine_watch_use(coop_usable, on_use);
    if (coop.ticks % PAD_STEPS == 0)
        watch_pads();
    if (coop.ticks - deaf_at == DEAF)
        own_timers(EVERY_ONE, 1);
    repeat_uses();
    let_go(0);
}
