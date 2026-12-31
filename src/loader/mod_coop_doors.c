#include "mod_coop_state.h"

enum { SETS = 24, SLOTS = 16, AGAIN = 30, REPLAY = 128, BEHIND = 24, NUDGE = 6 };
enum { WAITING = SETS * NX_NET_PEERS_MAX, PAST = 1024, REPEATS = 4 };
enum { NOBODY = INT32_MAX, EVERY_ONE = INT32_MIN, HOPS = 8, DEAF = 60 };
#define FIELD "xEnergyDoor"
#define TIMER "xTimeTrig"
#define FOR_ONE "own"
#define PAD "xNumPad"
enum { PADS = 16, PAD_STEPS = 8, OWED_STEPS = 15 };
enum { RIDES = 12, PASSED_MS = 1000, OWN = 50, MOST = 90 };

typedef struct {
    uint16_t row, turn;
    uint8_t action;
    uint32_t met;
    int from;
} use;

typedef struct {
    uint64_t passing;
    int rides, passed, turn, fresh;
} guest;

typedef struct {
    uint16_t row;
    unsigned due, count;
} request;

static guest guests[NX_NET_PEERS_MAX + 1];
static use waiting[WAITING], past[PAST + 1];
static request pending[COOP_ROWS];
static int npast, repeated, npending;
static struct {
    nx_game_ent door;
    unsigned until;
    int up;
} followed[SLOTS];
static struct {
    nx_game_ent ent;
    int ready;
} pads[PADS];
static int pad_scan;
static int nwaiting, relaying, watching;
static uint16_t revision[COOP_ROWS], sent_turn[NX_NET_PEERS_MAX + 1][COOP_ROWS];
static uint8_t predicted[COOP_ROWS], owed[COOP_BITS];
static unsigned last_trigger[COOP_ROWS];
static unsigned deaf_at, uses[NX_NET_PEERS_MAX + 1];

static const char *const levers[] = {"xSwitch",   "xSwitchUse",  "xActivator",  "xNumPad",
                                     "xLiftCall", "xTargButton", "xPathButton", "xPathUse",
                                     "xDoorUse",  "xDoorUseStay", "xTrig",      "xTrigMulti"};
static const char *const items[] = {"xItem", "xWalkItem", "xFixedItem", "xKeyCard"};

static int lever(const char *kind) { return coop_listed(kind, levers, NX_COUNT(levers)); }
static int item(const char *kind) { return coop_listed(kind, items, NX_COUNT(items)); }
int coop_usable(const char *kind) { return lever(kind) || item(kind); }
static int near_door(const char *kind) { return !strcmp(kind, "xDoorClose") || !strcmp(kind, "xDoorFast") || !strcmp(kind, "xDoorKeep"); }
int coop_door(const char *kind) { return !strncmp(kind, "xDoorKey", 8) || !strncmp(kind, "xDoorUse", 8) || near_door(kind); }
int coop_mover(const char *kind) { return !strcmp(kind, LIFT) || coop_door(kind); }

static uint8_t action(const char *kind)
{
    return item(kind) ? 3 : !strncmp(kind, "xTrig", 5) && lever(kind) ? 2 : (uint8_t)lever(kind);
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

static int send_use(int to, use u)
{
    uint32_t load = to == NX_NET_HOST_ID ? coop.loads : people[to].load;
    uint8_t b[13];
    memcpy(b, &coop.round, 4);
    memcpy(b + 4, &load, 4);
    memcpy(b + 8, &u.row, 2);
    b[10] = u.action;
    memcpy(b + 11, &u.turn, 2);
    nx_net_value v = {.str = (const char *)b, .len = sizeof b};
    return nx_net_send(coop.net, coop.wire, to, USE, &v, 1);
}

static int turns(int lane, int last) { return (lane - last + NX_NET_PEERS_MAX) % (NX_NET_PEERS_MAX + 1); }

static int lane(int id, int i) { return i < guests[id].fresh ? 0 : past[i].from; }

static int next_use(int id)
{
    int best = -1, last = guests[id].turn;
    unsigned full = 0;
    uint8_t seen[COOP_BITS] = {0};
    for (int i = 0; i < npast; ++i) {
        unsigned row = past[i].row;
        if ((past[i].met >> (id - 1) & 1) || (seen[row / 8] >> (row % 8) & 1))
            continue;
        seen[row / 8] |= (uint8_t)(1u << (row % 8));
        int from = lane(id, i);
        if (full >> from & 1 ||
            (best >= 0 && turns(from, last) >= turns(lane(id, best), last)))
            continue;
        if (room(id, from ? from : coop_me()))
            best = i;
        else
            full |= 1u << from;
    }
    return best;
}

static int ride_door(const float start[3], nx_actor *out)
{
    static nx_actor all[128];
    float best = 64;
    int found = 0;
    for (unsigned part = 0; part < SLICES; ++part) {
        size_t n = nx_engine_actors(coop_door, part, SLICES, all, NX_COUNT(all));
        for (size_t i = 0; i < n; ++i) {
            float off[3], d;
            for (int j = 0; j < 3; ++j)
                off[j] = all[i].start[j] - start[j];
            d = off[0] * off[0] + off[2] * off[2] + off[1] * off[1] * 1e-5f;
            if (d < best) {
                best = d;
                *out = all[i];
                found = 1;
            }
        }
    }
    return found;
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
    memset(sent_turn[id], 0, sizeof sent_turn[id]);
    for (int i = 0; i < npast; ++i)
        past[i].met &= ~(1u << (id - 1));
}

void coop_uses_introduce(int id)
{
    int i = next_use(id);
    if (i < 0)
        return;
    use u = past[i];
    int replay = i < guests[id].fresh;
    if (replay) {
        ++u.turn;
        u.action |= REPLAY;
    } else
        u.turn = sent_turn[id][u.row];
    if (!send_use(id, u))
        return;
    sent_turn[id][u.row] = (uint16_t)(u.turn + !replay);
    if (replay || u.turn == past[i].turn)
        past[i].met |= (1u << (id - 1));
    guests[id].turn = lane(id, i);
}

static void remove_request(int i)
{
    memmove(pending + i, pending + i + 1, (size_t)(--npending - i) * sizeof *pending);
}

static void tell_use(use u)
{
    if (!nx_net_is_host(coop.net)) {
        predicted[u.row] = u.action;
        int waiting_for_place = coop.placing || coop_queued();
        if (!waiting_for_place && !coop_exact(NX_NET_HOST_ID))
            return;
        for (int i = 0; i < npending; ++i)
            if (pending[i].row == u.row) {
                ++pending[i].count;
                return;
            }
        int sent = !waiting_for_place && !npending && send_use(NX_NET_HOST_ID, u);
        if (!sent || coop.count > 4)
            pending[npending++] = (request){u.row, coop.ticks + (sent ? 60u : 0u), 1};
        return;
    }
    ++guests[u.from].passed;
    int same[REPEATS], n = 0;
    for (int i = 0; i < npast && n < REPEATS; ++i)
        if (past[i].row == u.row)
            same[n++] = i;
    if (n == REPEATS) {
        forget(same[1]);
        forget(same[0]);
    }
    if (npast == PAST)
        forget(0);
    past[npast++] = u;
}

void coop_uses_recall(void)
{
    static const char *const stay[] = {"xSwitch", "xSwitchUse", "xDoorUseStay"};
    for (unsigned i = 0; placements.valid && i < placements.count && npast < PAST; ++i) {
        const coop_row *r = &placements.at[i];
        nx_actor a;
        nx_lift l;
        int there = coop_actor_at(i, &a), pressed = there && coop_listed(r->name, stay, NX_COUNT(stay)) &&
                    nx_engine_lift(a.ent, &l, 0) && l.up;
        if (revision[i] || r->roots != 1 || !(pressed || (!there && !strcmp(r->name, "xTrig"))))
            continue;
        revision[i] = 1;
        past[npast++] = (use){(uint16_t)i, 0, action(r->name), 0, NX_NET_HOST_ID};
    }
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
        guests[id].fresh = npast;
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

static int is_key(const nx_actor *a)
{
    char param[65];
    return item(a->kind) && nx_engine_param(a->ent, param) && key(param);
}

static void hand_over(unsigned row)
{
    nx_actor self, thing;
    int done = !coop_actor_at(row, &thing);
    if (!done) {
        if (!coop_local_player(&self) || self.hp <= 0)
            return;
        memcpy(thing.pos, self.pos, sizeof thing.pos);
        nx_engine_actor_set(&thing, NX_ACTOR_POS);
        ++relaying;
        done = nx_engine_take(thing.ent);
        --relaying;
    }
    if (done)
        owed[row / 8] &= (uint8_t)~(1u << (row % 8));
}

static void on_use(const nx_used *u)
{
    nx_actor self, left;
    if (relaying || !coop.joined || !coop_local_player(&self) || u->who != self.ent.index ||
        (item(u->kind) && !key(u->param) && (u->sends <= 0 || nx_engine_actor(u->ent, &left))))
        return;
    unsigned i = coop_row_of(u->ent);
    uint8_t what = action(u->kind);
    if (!what || i >= COOP_ROWS || (owed[i / 8] >> (i % 8) & 1) || (what == 2 && last_trigger[i] && coop.ticks - last_trigger[i] < AGAIN))
        return;
    coop_break_history(u->sends, 0);
    if (item(u->kind) || !strcmp(u->kind, "xTrig"))
        coop_break_trap(u->sends);
    own_timers(u->sends, 1);
    coop_pressed(coop_me());
    last_trigger[i] = coop.ticks;
    if (coop_row_log)
        coop_row_log("use", i, 0, revision[i], u->sends);
    uint16_t turn = revision[i];
    if (nx_net_is_host(coop.net))
        ++revision[i];
    tell_use((use){.row = (uint16_t)i, .turn = turn, .action = what, .from = coop_me()});
    if (what == 1)
        coop.pressed_at = nx_net_now_ms();
}

static int pad(const char *kind) { return !strcmp(kind, PAD); }

void coop_pad_seen(const nx_actor *actor)
{
    int slot = -1;
    for (int i = 0; i < PADS; ++i) {
        if (coop_same_ent(pads[i].ent, actor->ent))
            return;
        if (!pads[i].ent.gen)
            slot = i;
    }
    nx_wire w;
    if (slot >= 0 && nx_engine_wire(actor->ent, &w, 0)) {
        pads[slot].ent = actor->ent;
        pads[slot].ready = w.ready;
    }
}

static void watch_pads(void)
{
    static nx_actor all[PADS];
    if (!pad_scan || coop.count <= 4) {
        size_t n = nx_engine_actors(pad, 0, 1, all, PADS);
        for (size_t i = 0; i < n; ++i)
            coop_pad_seen(&all[i]);
        pad_scan = 1;
    }
    for (int i = 0; i < PADS; ++i) {
        nx_game_ent ent = pads[i].ent;
        nx_wire w;
        if (!ent.gen)
            continue;
        if (!nx_engine_wire(ent, &w, 0)) {
            pads[i].ent.gen = 0;
            continue;
        }
        int typed = pads[i].ready && !w.ready;
        pads[i].ready = w.ready;
        nx_actor self, a;
        if (!typed || w.sends <= 0 || !coop.joined || !coop_local_player(&self) || !nx_engine_actor(ent, &a))
            continue;
        nx_used u = {.ent = ent, .kind = PAD, .sends = w.sends, .who = self.ent.index};
        memcpy(u.start, a.start, sizeof u.start);
        on_use(&u);
        w.sends = 0;
        nx_engine_wire(ent, &w, 1);
    }
}

static int shared(const nx_actor *a)
{
    nx_wire w;
    return !item(a->kind) || is_key(a) || (nx_engine_wire(a->ent, &w, 0) && w.sends > 0);
}

int nxc_use(const uint8_t *data, size_t len, uint32_t round, uint32_t load, int host);

void coop_hear_use(int from, const nx_net_value *v)
{
    int host = nx_net_is_host(coop.net), most = host ? SETS : WAITING, queued = 0;
    const uint8_t *b = (const uint8_t *)v->str;
    if (!nx.ctx->in_level || nwaiting == WAITING || ++uses[from] > (unsigned)most ||
        !nxc_use(b, v->len, coop.round, host ? people[from].load : coop.loads, host))
        return;
    use u = {.from = from, .action = b[10]};
    memcpy(&u.row, b + 8, 2);
    memcpy(&u.turn, b + 11, 2);
    for (int i = 0; i < nwaiting; ++i) {
        if (host && waiting[i].row == u.row && waiting[i].turn == u.turn && waiting[i].from == from)
            return;
        queued += waiting[i].from == from;
    }
    if (queued < most)
        waiting[nwaiting++] = u;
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
            } else if (w.off && !coop_prop_covered(coop_row_of(all[j].ent))) {
                w.tag = NOBODY;
                nx_engine_wire(all[j].ent, &w, 1);
            }
        }
}

static void send_for(const nx_actor *thing, nx_wire *w)
{
    coop_call(w->sends);
    w->sends = 0;
    nx_engine_wire(thing->ent, w, 1);
}

static int spent(const nx_actor *thing, const nx_wire *w, unsigned turn)
{
    nx_lift l;
    return nx_engine_lift(thing->ent, &l, 0) ? (l.up != 0) == (turn & 1) : !w->ready;
}

static void repeat_uses(void)
{
    nx_actor self, twin;
    nx_wire w = {0};
    if (coop.ticks % 60 == 0)
        memset(uses, 0, sizeof uses);
    for (unsigned row = 0; coop.ticks % OWED_STEPS == 0 && row < placements.count; ++row)
        if (owed[row / 8] >> (row % 8) & 1)
            hand_over(row);
    if (!nwaiting || !coop_local_player(&self))
        return;
    int next = 0;
    for (int i = 1; i < nwaiting; ++i)
        if (turns(waiting[i].from, repeated) < turns(waiting[next].from, repeated))
            next = i;
    use u = waiting[next];
    repeated = u.from;
    memmove(&waiting[next], &waiting[next + 1], (size_t)(--nwaiting - next) * sizeof *waiting);
    int host = nx_net_is_host(coop.net), replay = u.action & REPLAY;
    if (!host && predicted[u.row] == (u.action & ~REPLAY) && (replay || u.turn == revision[u.row])) {
        predicted[u.row] = 0;
        for (int i = 0; i < npending; ++i)
            if (pending[i].row == u.row) {
                unsigned more = pending[i].count - 1;
                remove_request(i);
                if (more) {
                    predicted[u.row] = (uint8_t)(u.action & ~REPLAY);
                    pending[npending++] = (request){u.row, coop.ticks, more};
                }
                break;
            }
        revision[u.row] = (uint16_t)(u.turn + !replay);
        return;
    }
    if (!coop_actor_at(u.row, &twin) || !shared(&twin) || action(twin.kind) != (u.action & ~REPLAY) ||
        (!replay && u.turn != revision[u.row]) || !nx_engine_wire(twin.ent, &w, 0) ||
        (pad(twin.kind) && (!w.ready || w.sends <= 0)))
        return;
    if (host && ((u.action == 1 && !w.ready) || !people[u.from].ready || (!is_key(&twin) && !(people[u.from].flags & ALIVE))))
        return;
    revision[u.row] = (uint16_t)(u.turn + !replay);
    if (replay && placements.restored && u.action == (1 | REPLAY) && spent(&twin, &w, u.turn))
        return;
    last_trigger[u.row] = coop.ticks;
    if (coop_row_log)
        coop_row_log("use", u.row, 0, u.turn, w.sends);
    if (item(twin.kind) || !strcmp(twin.kind, "xTrig"))
        leave_fields_open(w.sends);
    coop_break_history(w.sends, replay);
    own_timers(w.sends, 0);
    relaying = 1;
    if (is_key(&twin)) {
        owed[u.row / 8] |= (uint8_t)(1u << (u.row % 8));
        hand_over(u.row);
    } else {
        int32_t *end = nx_engine_gd_global(nx_addr_of("level.end"), sizeof *end, 1), ends = end ? *end : 0;
        coop_pressed(u.from);
        if (item(twin.kind) || pad(twin.kind))
            send_for(&twin, &w);
        else if (!nx_engine_use(twin.ent, self.ent.index)) {
            relaying = 0;
            revision[u.row] = u.turn;
            return;
        }
        if (end && !ends && *end) {
            ends = *end;
            *end = 0;
            if (u.from)
                coop_exit(u.from, ends);
        }
    }
    relaying = 0;
    if (host) {
        int keep = 0;
        for (int i = 0; i < nwaiting; ++i)
            if (waiting[i].row != u.row || waiting[i].turn != u.turn)
                waiting[keep++] = waiting[i];
        nwaiting = keep;
        tell_use(u);
    }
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
    if (!nx_engine_lift(a->ent, &l, 0) || (near_door(a->kind) ? !l.up : (l.still && !l.up) || echoed(a->ent, l.up)))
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
    if (coop_hear_lift(from, start, (float)v[1].num, state) || !ride_door(start, &twin) || !nx_engine_lift(twin.ent, &l, 0))
        return;
    int frames = nx_engine_frames(twin.ent);
    if (nx_net_is_host(coop.net) && frames > 0 && v[1].num > frames)
        return;
    if (nx_net_is_host(coop.net))
        pass_ride(from, v);
    if (coop.idle > 20 ||
        (coop_local_player(&self) && nx_engine_ridden(self.ent, &under) && coop_same_ent(under.ent, twin.ent)))
        return;
    if (still && !up)
        return;
    if (near_door(twin.kind)) {
        if (up && (!l.up || l.still)) {
            l = (nx_lift){l.up ? l.frame : fmaxf(1, l.frame), 0, l.up && l.still, 1};
            nx_engine_lift(twin.ent, &l, 1);
        }
        return;
    }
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
    if (id == NX_NET_HOST_ID)
        npending = 0;
    guests[id] = (guest){.fresh = guests[id].fresh};
    uses[id] = 0;
    for (int i = nwaiting; i-- > 0;)
        if (waiting[i].from == id)
            memmove(&waiting[i], &waiting[i + 1], (size_t)(--nwaiting - i) * sizeof *waiting);
}

void coop_doors_reset(void)
{
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
        guests[id].fresh = 0;
    nwaiting = npast = npending = 0;
    memset(uses, 0, sizeof uses);
    memset(last_trigger, 0, sizeof last_trigger);
    memset(revision, 0, sizeof revision);
    memset(sent_turn, 0, sizeof sent_turn);
    memset(predicted, 0, sizeof predicted);
    memset(owed, 0, sizeof owed);
    memset(followed, 0, sizeof followed);
    memset(pads, 0, sizeof pads);
    pad_scan = 0;
    if (coop.joined && nx_net_is_host(coop.net) && placements.restored)
        coop_uses_recall();
}

void coop_doors_release(void)
{
    let_go(1);
    own_timers(EVERY_ONE, 1);
    nwaiting = watching = 0;
    nx_engine_watch_use(coop_usable, NULL);
}

static void retry_use(void)
{
    if (!npending || coop.placing || coop_queued() || !coop_exact(NX_NET_HOST_ID) || coop.ticks % 3)
        return;
    for (int i = 0; i < npending; ++i) {
        if ((int32_t)(coop.ticks - pending[i].due) < 0)
            continue;
        uint16_t row = pending[i].row;
        use u = {.row = row, .turn = revision[row], .action = predicted[row], .from = coop_me()};
        if (send_use(NX_NET_HOST_ID, u)) {
            unsigned count = pending[i].count;
            remove_request(i);
            pending[npending++] = (request){row, coop.ticks + 60, count};
        }
        return;
    }
}

void coop_doors_frame(void)
{
    if (!watching || coop.ticks % 60 == 1) {
        nx_engine_watch_use(coop_usable, on_use);
        watching = 1;
    }
    if (coop.ticks % PAD_STEPS == 0)
        watch_pads();
    if (coop.ticks - deaf_at == DEAF)
        own_timers(EVERY_ONE, 1);
    repeat_uses();
    retry_use();
    let_go(0);
}

int coop_relaying(void) { return relaying; }

void coop_call(int sends)
{
    char tag[16];
    if (sends <= 0)
        return;
    snprintf(tag, sizeof tag, "%d", sends);
    ++relaying;
    nx.api.trigger(nx.api.ctx, tag);
    --relaying;
}

void coop_relay_prop(int sends, int remote, int begin)
{
    if (begin) {
        ++relaying;
        coop_break_history(sends, 0);
        if (coop.joined)
            own_timers(sends, !remote);
    } else
        --relaying;
}
