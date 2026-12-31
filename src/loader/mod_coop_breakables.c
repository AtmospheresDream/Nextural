#include "mod_coop_beasts.h"
#include "mod_body.h"

enum { PLAYERS = NX_NET_PEERS_MAX + 1, HEADER = COOP_HEADER, BATCH = 110, PER_SECOND = 96, TRAIL = 48, PERIOD = 250 };
enum { NO_SHOT = NX_SHOT_BLAST + 1, TURNS = 8 };
enum { SHARED = 1, LINKED = 2, LOOK = 30, ASTRAY = 3, CALLS = 16, LOOSE = PROP_UP | PROP_STOP | PROP_GONE };
typedef struct {
    float paid;
    uint64_t at, sent_at;
    uint16_t sent, refused, decided;
} account;
typedef struct {
    coop_placement place;
    coop_change state, event, turns[TURNS], correction;
    account peer[PLAYERS];
    float total, credit;
    uint64_t fired_at, repeat_at, received_at, fuse_until;
    unsigned muted_at;
    uint16_t confirmed, stamp, delivered, issued, sample;
    uint32_t repairs, health;
    uint8_t owner, awarded, tracked, changed, echo, counted, fuse, blocked, trap, mine, astray;
} object;
typedef struct {
    coop_change c;
    uint8_t op, from, aimed, held;
    uint16_t stamp;
    uint64_t until;
} incoming;
typedef struct {
    coop_fired f;
    uint64_t at;
} ray;
typedef struct {
    uint8_t bits[COOP_BITS];
    coop_change saved[COOP_ROWS];
    int saving, next, count;
    unsigned waiting, used, shots;
    uint16_t stamp;
    uint64_t since;
    ray trail[TRAIL];
} partner;

coop_scenery coop_props;
void (*coop_switch_log)(const coop_change *, int);
void (*coop_launch_log)(const coop_fired *);
void (*coop_impact_log)(const coop_change *, float, int);
static uint16_t launched, firing;
static uint64_t spent[PER_SECOND];
static unsigned total_sent;
static object objects[COOP_ROWS];
static uint16_t rows[COOP_ROWS];
static unsigned nrows;
static int replay, blast, staging, install;
enum { JOINING, MATCHED, LOCAL };
static int mode, reload;
static unsigned staged_round;
static partner peers[PLAYERS];
static struct {
    uint8_t page[NX_NET_BLOB_MAX];
    size_t len;
    unsigned step, groups;
} lights;
static incoming inbox[2 * COOP_ROWS + BATCH];
static unsigned waiting;
static const char *const drops[] = {
    NULL, "food_burger", "food_soda", "food_sixpack", "ammo_shell3", "gun_remote", "ammo_pistol",
    "ammo_grenade", "ammo_flame", "ammo_bloop", "candy", "armorbonus", "ammo_shell", "ammo_mach",
    "ammo_grenade3", "item_healthkit"
};

static int lever(int k) { return k >= PROP_SWITCH && k <= PROP_DOOR; }
static int receiver(int k) { return (k >= PROP_EXIT && k <= PROP_TIMER) || (k >= PROP_COUNTER && k <= PROP_TRIG); }
static int opener(int k) { return k == PROP_GLASS || k == PROP_WALL || k == PROP_POWER; }
static int removable(int k) { return k == PROP_TIMER || (k >= PROP_COUNTER && k <= PROP_TRIG && k != PROP_GATE); }
static int explosive(int k) { return k >= PROP_BARREL && k <= PROP_EXTINGUISHER; }
static uint32_t bit(int id) { return 1u << (id - 1); }
static int broken(const object *o) { return (o->state.flags & PROP_GONE) != 0; }
static int live(const object *o) { return o->place.ent.gen && nx.api.ent_gen(nx.api.ctx, o->place.ent.index) == o->place.ent.gen; }

int coop_drop_number(const char *name)
{
    for (unsigned i = 1; i < NX_COUNT(drops); ++i)
        if (!strcmp(name, drops[i]))
            return (int)i;
    return 0;
}

int coop_replaying(void) { return replay; }
int coop_prop_guest(void) { return coop.joined && !nx_net_is_host(coop.net); }
int coop_prop_shared(void) { return coop_prop_guest() && mode != LOCAL; }
int coop_break_reload(void) { return reload; }
void coop_request_reload(void) { reload = 1; }

uint16_t coop_prop_launch(void)
{
    uint16_t shot = launched;
    launched = 0;
    return shot;
}

uint16_t coop_prop_source(uint16_t shot)
{
    uint16_t old = firing;
    firing = shot;
    return old;
}

void coop_prop_roll(unsigned row, const float pos[3])
{
    if (row < COOP_ROWS)
        memcpy(objects[row].state.pos, pos, sizeof objects[row].state.pos);
}

int coop_hold_fuse(unsigned index)
{
    object *o = &objects[index];
    if (!coop.joined || mode == LOCAL || o->fuse == coop_me())
        return 0;
    if (coop_prop_guest())
        return 1;
    if (!o->fuse)
        return 0;
    if (!o->fuse_until)
        o->fuse_until = nx_net_now_ms() + 1000;
    return nx_net_now_ms() < o->fuse_until;
}

int coop_prop_blast(int source)
{
    int old = blast;
    if (source >= 0)
        blast = source;
    return old;
}

int coop_blast_ok(int from, unsigned source)
{
    if (coop_prop_guest() && mode == LOCAL)
        return -1;
    if (!source || source > COOP_ROWS)
        return 0;
    object *o = &objects[source - 1];
    if (!explosive(o->place.kind) || !broken(o))
        return 0;
    if (coop_prop_guest())
        return o->owner == from ? 1 : o->owner || o->confirmed ? -1 : 0;
    if (o->owner != from || o->counted)
        return 0;
    o->counted = 1;
    return 1;
}

int coop_ignore_prop(uint32_t by)
{
    if (!coop.joined)
        return 0;
    if (replay || nx_body_showing())
        return 1;
    int who = coop_person_of(by);
    return (who && who != coop_me()) || (mode != LOCAL && coop_prop_guest() && !blast && by && !who && by <= INT32_MAX);
}

static int personal(int kind)
{
    return kind == PROP_FIELD || kind == PROP_TIMER || kind == PROP_COUNTER ||
           (kind == PROP_EXIT && coop.joined && !nx_net_is_host(coop.net));
}

void coop_bind_prop(unsigned index, const coop_placement *p)
{
    if (index >= COOP_ROWS || !p->kind || p->kind >= PROP_COUNT || !p->ent.gen || !isfinite(p->hp))
        return;
    object *o = &objects[index];
    if (o->place.kind) {
        o->place.ent.gen = 0;
        return;
    }
    for (int i = 0; i < 3; ++i)
        if (!(fabsf(p->start[i]) < 1e6f))
            return;
    o->place = *p;
    o->awarded = placements.at[index].granted;
    o->state = (coop_change){.row = (uint16_t)index, .kind = p->kind, .value = p->hp};
    if (!coop_props.read(p->ent, &o->state)) {
        o->place.ent.gen = 0;
        return;
    }
    if (broken(o) && !receiver(p->kind))
        o->state.turn = o->changed = 1;
    o->tracked = receiver(p->kind) && !(placements.at[index].own && personal(p->kind)) ? SHARED : 0;
    rows[nrows++] = (uint16_t)index;
}

void coop_break_private(int tag)
{
    for (unsigned i = 0; tag > 0 && i < COOP_ROWS; ++i)
        if (receiver(objects[i].place.kind) && objects[i].place.tag == tag && objects[i].tracked & SHARED) {
            objects[i].tracked &= LINKED;
            if (objects[i].place.kind == PROP_TIMER || objects[i].place.kind == PROP_COUNTER)
                coop_break_private(objects[i].place.sends);
        }
}

static int loose(const object *o)
{
    return placements.at[o->state.row].own && !(o->tracked & LINKED) && personal(o->place.kind);
}

static void let_go(object *o, int follows)
{
    coop_row *r = &placements.at[o->state.row];
    if (!personal(o->place.kind) || r->own)
        return;
    r->own = 1;
    o->tracked &= LINKED;
    o->mine = 0;
    o->repairs = UINT32_MAX;
    if (!follows || o->place.sends <= 0 || (o->place.kind != PROP_TIMER && o->place.kind != PROP_COUNTER))
        return;
    for (unsigned i = 0; i < nrows; ++i)
        if (objects[rows[i]].place.tag == o->place.sends)
            let_go(&objects[rows[i]], 1);
}

int coop_prop_listens(unsigned index, const char *used, int scripted)
{
    object *o = &objects[index];
    if (index >= COOP_ROWS || !receiver(o->place.kind))
        return 1;
    if (scripted && !coop_relaying()) {
        let_go(o, 1);
        return 1;
    }
    if (!coop.joined || !coop_prop_shared() || !o->tracked)
        return 1;
    if (o->place.kind == PROP_FIELD && used && !coop_relaying() && !replay &&
        (!strncmp(used, "xTrig", 5) || strstr(used, "Item") || !strcmp(used, "xKeyCard")))
        o->mine = 1;
    return o->mine;
}

int coop_prop_covered(unsigned index)
{
    return coop_prop_shared() && index < COOP_ROWS && receiver(objects[index].place.kind) && objects[index].tracked;
}

void coop_break_reset(void)
{
    memset(objects, 0, sizeof objects);
    memset(peers, 0, sizeof peers);
    lights.groups = 0;
    nrows = waiting = 0;
    staging = install = replay = blast = reload = 0;
    mode = JOINING;
    launched = firing = 0;
    total_sent = 0;
    if (coop_props.bind)
        coop_props.bind();
    for (unsigned i = 0; placements.valid && i < placements.count; ++i) {
        const coop_row *r = &placements.at[i];
        if (!r->removed || r->roots != 1 || !r->kind || r->kind >= PROP_COUNT ||
            lever(r->kind) || objects[i].place.kind || (receiver(r->kind) && !removable(r->kind)) ||
            (r->kind >= PROP_GATE && r->kind <= PROP_TRIG && r->tag <= 0))
            continue;
        int called = receiver(r->kind);
        objects[i] = (object){.place.kind = r->kind, .awarded = r->granted, .changed = 1,
                              .tracked = called ? SHARED : 0,
                              .state = {.row = (uint16_t)i, .kind = r->kind, .turn = !called,
                                        .flags = r->kind == PROP_TRIG ? PROP_UP : PROP_GONE}};
        rows[nrows++] = (uint16_t)i;
    }
}

static void listen(object *o)
{
    nx_wire w;
    if (nx_engine_wire(o->place.ent, &w, 0) && w.tag == INT32_MIN) {
        w.tag = o->place.tag;
        nx_engine_wire(o->place.ent, &w, 1);
    }
    o->muted_at = 0;
}

void coop_break_history(int sends, int past)
{
    if (sends <= 0 || !coop_prop_guest())
        return;
    for (unsigned i = 0; i < nrows; ++i) {
        object *o = &objects[rows[i]];
        if (!o->tracked || o->place.tag != sends || broken(o) || receiver(o->place.kind))
            continue;
        if (o->muted_at && !past)
            listen(o);
        if (!past)
            continue;
        nx_wire w;
        if (nx_engine_wire(o->place.ent, &w, 0) && (w.tag == sends || (o->muted_at && w.tag == INT32_MIN))) {
            w.tag = INT32_MIN;
            if (nx_engine_wire(o->place.ent, &w, 1))
                o->muted_at = coop.ticks ? coop.ticks : 1;
        }
    }
}

static void award(object *o, const coop_change *c)
{
    if (c->drop && !o->awarded && coop_props.drop(c->pos, drops[c->drop]))
        o->awarded = placements.at[c->row].granted = 1;
}

void coop_break_left(int id)
{
    unsigned kept = 0;
    for (unsigned i = 0; i < waiting; ++i)
        if (inbox[i].from != id)
            inbox[kept++] = inbox[i];
    waiting = kept;
    memset(&peers[id], 0, sizeof peers[id]);
    for (unsigned i = 0; i < nrows; ++i) {
        object *o = &objects[rows[i]];
        if (id == NX_NET_HOST_ID && o->muted_at)
            listen(o);
        if (id == NX_NET_HOST_ID && coop_prop_guest() && !coop.moves && nx.ctx->in_level)
            award(o, &o->state);
        o->peer[id] = (account){0};
        if (o->owner == id)
            o->owner = 0;
        if (o->fuse == id)
            o->fuse = 0;
    }
    if (id == NX_NET_HOST_ID) {
        staging = install = reload = 0;
        mode = JOINING;
    }
}

static int plausible(int id, const object *o, const coop_change *c);

void coop_break_shot(const coop_fired *f)
{
    if (f->id == coop_me()) {
        launched = (uint16_t)(((f->kind + 1) << 8) | (uint8_t)f->seq);
        if (coop_launch_log && f->n == 1)
            coop_launch_log(f);
    }
    partner *p = &peers[f->id];
    ray *r = &p->trail[p->shots % TRAIL];
    if (!p->shots || r->f.seq != f->seq)
        r = &p->trail[++p->shots % TRAIL];
    r->f = *f;
    r->at = nx_net_now_ms();
    if (p->waiting && nx_net_is_host(coop.net))
        for (unsigned i = 0; i < waiting; ++i) {
            incoming *in = &inbox[i];
            if (in->from == f->id && !in->aimed && in->c.shot == f->seq && in->c.weapon == f->kind)
                in->aimed = (uint8_t)plausible(f->id, &objects[in->c.row], &in->c);
        }
}

static int aimed(const object *o, const float start[3], float yaw, float pitch, const float target[3], float radius)
{
    float x = target[0] - start[0], y = target[1] - start[1], z = target[2] - start[2];
    float dir[] = {sinf(yaw) * cosf(pitch), sinf(pitch), cosf(yaw) * cosf(pitch)};
    float d = x * x + y * y + z * z, along = x * dir[0] + y * dir[1] + z * dir[2];
    if (d < radius * radius || (d < 32768.f * 32768.f && along > 0 && d - along * along < radius * radius))
        return 1;
    float centre[3], half[3], near_at = 0, far_at = 32768;
    if (o->place.kind != PROP_GLASS || !coop_props.bounds || !coop_props.bounds(o->place.ent, centre, half))
        return 0;
    for (int i = 0; i < 3; ++i) {
        float gap = centre[i] - start[i];
        if (!isfinite(gap) || !isfinite(dir[i]) || !(half[i] > 0 && half[i] <= 32768))
            return 0;
        if (fabsf(dir[i]) < 1e-6f) {
            if (fabsf(gap) > half[i])
                return 0;
        } else {
            float a = (gap - half[i]) / dir[i], b = (gap + half[i]) / dir[i];
            near_at = fmaxf(near_at, fminf(a, b));
            far_at = fminf(far_at, fmaxf(a, b));
        }
    }
    return near_at <= far_at;
}

static int matches(unsigned gun, unsigned weapon)
{
    static const uint16_t guns[] = {1 << 2, (1 << 3) | (1 << 4), 1 << 6, 1 << 6, 1 << 7, 1 << 7,
                                    1 << 9, 1 << 9, 1 << 1, 1 << 1, 1 << 5, 1 << 7, 1 << 5};
    return gun && gun <= 9 && (weapon == NO_SHOT || (weapon < NX_COUNT(guns) && (guns[weapon] >> gun & 1)));
}

static float allowance(int weapon)
{
    return weapon == NX_SHOT_ROCKET || weapon == NX_SHOT_GRENADE || weapon == NX_SHOT_BLAST ? 1050 : 320;
}

static void shot_for(const partner *p, const float target[3], coop_change *c)
{
    if (firing) {
        c->shot = (uint8_t)firing;
        c->weapon = (uint8_t)((firing >> 8) - 1);
        return;
    }
    uint64_t now = nx_net_now_ms();
    float best = INFINITY;
    for (unsigned i = 0; i < TRAIL; ++i) {
        const ray *r = &p->trail[i];
        if (!r->at || now - r->at > 5000)
            continue;
        float d = sqrtf(coop_apart(r->f.pos, target));
        float travelled = (float)(now - r->at) * .06f * r->f.speed;
        float score = fabsf(d - travelled);
        for (int j = 0; j < r->f.n && score < best; ++j)
            if (aimed(&objects[c->row], r->f.pos, r->f.way[j][0], r->f.way[j][1], target, allowance(r->f.kind))) {
                c->shot = (uint8_t)r->f.seq;
                c->weapon = (uint8_t)r->f.kind;
                best = score;
            }
    }
}

static int plausible(int id, const object *o, const coop_change *c)
{
    const partner *p = &peers[id];
    nx_actor a;
    const float *target = o->place.start;
    if (o->place.loot) {
        if (!nx_engine_actor(o->place.ent, &a) || (c->drop && !(coop_apart(a.pos, c->pos) <= 1024 * 1024)))
            return 0;
        target = c->drop ? c->pos : a.pos;
    }
    uint64_t now = nx_net_now_ms();
    float radius = allowance(c->weapon);
    if (o->place.kind == PROP_BARREL && o->peer[id].paid && o->state.value <= 15)
        return 1;
    if (coop_apart(people[id].pos, target) < 320 * 320)
        return 1;
    for (unsigned i = 0; i < TRAIL; ++i) {
        const ray *r = &p->trail[i];
        if (!r->at || now - r->at > 5000 || r->f.kind != c->weapon || r->f.seq != c->shot)
            continue;
        for (int j = 0; j < r->f.n; ++j)
            if (aimed(o, r->f.pos, r->f.way[j][0], r->f.way[j][1], target, radius))
                return 1;
    }
    for (int i = 0; i < people[id].ntold; ++i) {
        const coop_told *t = &people[id].told[i];
        if (matches(t->gun, c->weapon) && (t->flags & ALIVE) &&
            coop.now - coop_clock_mine(&people[id].clock, people[id].told_at[i]) <= 1500 &&
            aimed(o, t->pos, t->yaw + 3.14159265f, t->pitch, target, radius))
            return 1;
    }
    for (unsigned i = 0; i < nrows; ++i) {
        const object *b = &objects[rows[i]];
        if (explosive(b->place.kind) && b->owner == id && now - b->fired_at < 1500 &&
            coop_apart(b->place.start, target) < 1100 * 1100)
            return 1;
        if (o->place.kind == PROP_WALL && b->place.kind == PROP_POWER && broken(b))
            return 1;
    }
    return 0;
}

static void link_receivers(int32_t tag, int depth, uint32_t repairs)
{
    if (tag <= 0 || depth >= 8)
        return;
    for (unsigned i = 0; i < nrows; ++i) {
        object *o = &objects[rows[i]];
        if (o->place.tag == tag && (repairs ? !(o->tracked & LINKED) || (repairs & ~o->repairs) : !o->blocked) &&
            (receiver(o->place.kind) || lever(o->place.kind))) {
            if (repairs) {
                o->tracked |= LINKED;
                o->repairs |= repairs;
            } else
                o->blocked = 1;
            if (o->place.kind == PROP_TIMER || o->place.kind == PROP_COUNTER)
                link_receivers(o->place.sends, depth + 1, repairs);
        }
    }
}

void coop_break_receivers(int sends)
{
    link_receivers(sends, 0, UINT32_MAX);
}

static void trap(int tag, int depth)
{
    for (unsigned i = 0; tag > 0 && depth < 8 && i < nrows; ++i) {
        object *o = &objects[rows[i]];
        if (o->place.tag != tag || !o->tracked)
            continue;
        if (o->place.kind == PROP_FIELD && (o->state.flags & PROP_UP)) {
            o->trap = 1;
            o->mine |= depth && coop_prop_guest();
        } else if (o->place.kind == PROP_TIMER)
            trap(o->place.sends, depth + 1);
    }
}

void coop_break_trap(int sends)
{
    trap(sends, 0);
}

static void changed(object *o, const coop_change *c)
{
    o->event = *c;
    o->state.turn = c->turn;
    o->changed = 1;
    o->fired_at = nx_net_now_ms();
    o->repeat_at = o->fired_at + 120;
    o->echo = 2;
    if (lever(o->place.kind)) {
        o->turns[c->turn % TURNS] = *c;
        if (coop_switch_log && c->kind != PROP_DOOR && o->place.sends)
            coop_switch_log(c, o->place.sends);
        if (!coop_prop_guest()) {
            o->tracked |= LINKED;
            o->repairs = UINT32_MAX;
        }
    } else {
        o->state.flags = PROP_GONE;
        o->state.value = 0;
        o->state.drop = c->drop;
        memcpy(o->state.pos, c->pos, sizeof c->pos);
        o->health = 0;
    }
    if (!coop_prop_guest()) {
        o->owner = c->who;
        coop_break_receivers(o->place.sends);
    }
}

void coop_prop_hit(unsigned index, float damage, int action, int drop)
{
    if (index >= COOP_ROWS || replay || coop.moves || (coop_prop_guest() && mode == LOCAL))
        return;
    object *o = &objects[index];
    if (!o->place.ent.gen || broken(o) || receiver(o->place.kind))
        return;
    int id = coop_prop_guest() ? coop_me() : NX_NET_HOST_ID;
    partner *p = &peers[id];
    coop_change c = {.row = (uint16_t)index, .who = (uint8_t)id, .kind = o->place.kind,
                     .weapon = NO_SHOT};
    shot_for(p, drop ? o->state.pos : o->place.start, &c);
    if (coop_impact_log)
        coop_impact_log(&c, damage, action);
    if (action) {
        c.turn = (uint16_t)(o->state.turn + 1);
        c.drop = (uint8_t)drop;
        if (drop)
            memcpy(c.pos, o->state.pos, sizeof c.pos);
        if (lever(c.kind)) {
            if (!++o->issued)
                ++o->issued;
            c.ticket = o->issued;
            o->delivered = c.turn;
        }
        changed(o, &c);
        if (drop && id == NX_NET_HOST_ID)
            o->awarded = placements.at[index].granted = 1;
    } else if (damage > 0 && isfinite(damage) && !lever(c.kind)) {
        o->total = fminf(o->total + damage, 10000);
        o->event = c;
        if (c.kind == PROP_BARREL && o->state.value > 15 && o->state.value - damage <= 15)
            o->fuse = c.who;
        o->state.value = fmaxf(0.5f, o->state.value - damage);
        o->health = UINT32_MAX;
        o->changed = 1;
    }
}

static int good(const coop_change *c, int op)
{
    const object *o = &objects[c->row];
    if (c->kind != o->place.kind || (c->drop && !o->place.loot))
        return 0;
    if (!o->place.ent.gen && !(op == MAP_SAVE && placements.restored && o->state.kind))
        return 0;
    if (op == MAP_SAVE || op == MAP_FIX) {
        if (lever(c->kind))
            return c->flags <= 3 && !c->drop && c->wait <= 60 && c->extra >= 0 && c->extra <= UINT16_MAX;
        if (receiver(c->kind)) {
            if (c->flags == LOOSE)
                return personal(c->kind) && !c->drop && !c->turn && !c->delay && !c->value && !c->wait && !c->extra;
            if (c->drop || c->turn || c->delay || (c->value && c->kind != PROP_GATE))
                return 0;
            if (c->kind == PROP_GATE)
                return !c->wait && !c->extra && (c->flags == 0 || c->flags == PROP_STOP);
            if (c->kind == PROP_HARD || c->kind == PROP_TRIG)
                return !c->wait && !c->extra && (!c->flags || c->flags == (c->kind == PROP_HARD ? PROP_GONE : PROP_UP));
            if (c->kind == PROP_TIMER)
                return c->flags == 0 || c->flags == PROP_STOP || c->flags == PROP_GONE;
            if (c->kind == PROP_COUNTER)
                return !c->extra && (!c->flags || (c->flags == PROP_GONE && !c->wait));
            return c->flags <= PROP_UP && !c->extra && c->wait <= (c->kind == PROP_EXIT ? 20 : 0);
        }
        if (c->flags == PROP_GONE)
            return c->turn == 1;
        return !c->turn && !c->flags && !c->drop && c->value > 0 && c->value <= o->place.hp;
    }
    if (receiver(c->kind))
        return 0;
    if (op == MAP_EVENT || op == MAP_ECHO)
        return lever(c->kind) || c->turn == 1;
    return !lever(c->kind) && c->value <= o->place.hp;
}

static int change_size(int op, const coop_change *c)
{
    if (op == MAP_DAMAGE || op == MAP_HEALTH)
        return op == MAP_DAMAGE ? 9 : 11;
    int base = op == MAP_SAVE || op == MAP_FIX ? 20 : lever(c->kind) ? 11 : 9;
    return base + (c->drop ? 12 : 0);
}

static int write_change(uint8_t *b, int op, const coop_change *c)
{
    memcpy(b, &c->row, 2);
    b[2] = c->kind;
    if (op == MAP_DAMAGE || op == MAP_HEALTH) {
        memcpy(b + 3, &c->value, 4);
        if (op == MAP_HEALTH) {
            memcpy(b + 7, &c->credit, 4);
            return 11;
        }
        b[7] = c->shot;
        b[8] = c->weapon;
        return 9;
    }
    memcpy(b + 3, &c->turn, 2);
    if (op == MAP_SAVE || op == MAP_FIX) {
        b[5] = c->flags;
        b[6] = c->delay;
        memcpy(b + 7, &c->value, 4);
        memcpy(b + 11, &c->wait, 4);
        memcpy(b + 15, &c->extra, 4);
        b[19] = c->drop;
    } else {
        b[5] = c->who;
        b[6] = c->drop;
        b[7] = c->shot;
        b[8] = c->weapon;
        if (lever(c->kind))
            memcpy(b + 9, &c->ticket, 2);
    }
    int size = change_size(op, c);
    if (c->drop)
        memcpy(b + size - 12, c->pos, 12);
    return size;
}

static void watch_state(object *o);

static coop_change let_loose(const object *o)
{
    return (coop_change){.row = o->state.row, .kind = o->place.kind, .flags = LOOSE};
}

int coop_break_intro(int id)
{
    partner *p = &peers[id];
    uint8_t b[NX_NET_BLOB_MAX];
    if (!nrows)
        return 0;
    if (!p->saving) {
        p->saving = 1;
        p->stamp = coop_stamp(coop.now);
        for (unsigned i = 0; i < nrows; ++i) {
            object *o = &objects[rows[i]];
            watch_state(o);
            o->peer[id].sent = o->state.turn;
            o->repairs &= ~bit(id);
            if (loose(o)) {
                p->saved[p->count++] = let_loose(o);
                continue;
            }
            if (!o->changed && !(o->tracked && receiver(o->place.kind)))
                continue;
            if (broken(o) && !o->state.drop && !receiver(o->place.kind))
                p->bits[rows[i] / 8] |= (uint8_t)(1u << (rows[i] % 8));
            else
                p->saved[p->count++] = o->state;
        }
    }
    if (p->saving == 1) {
        int used = coop_page_start(b, id, MAP_BITS);
        memcpy(b + 13, &p->stamp, 2);
        memcpy(b + used, p->bits, COOP_BITS);
        if (!nx_net_spare(coop.net, coop.wire, id, 50) || !coop_mail(id, WORLD_PAGE, b, HEADER + COOP_BITS))
            return 1;
        p->saving = 2;
    }
    for (int pages = 0; p->next < p->count && pages < 12; ++pages) {
        int used = coop_page_start(b, id, MAP_SAVE), next = p->next;
        memcpy(b + 13, &p->stamp, 2);
        while (next < p->count && used + change_size(MAP_SAVE, &p->saved[next]) <= NX_NET_BLOB_MAX)
            used += write_change(b + used, MAP_SAVE, &p->saved[next++]);
        if (!nx_net_spare(coop.net, coop.wire, id, 50) || !coop_mail(id, WORLD_PAGE, b, (size_t)used))
            break;
        p->next = next;
    }
    return p->next < p->count;
}

static int repeats(const incoming *in, const incoming *old)
{
    return in->from == old->from && in->c.row == old->c.row && in->c.ticket == old->c.ticket &&
           (in->op == MAP_DAMAGE) == (old->op == MAP_DAMAGE) && in->c.value <= old->c.value;
}

void coop_hear_map(int from, int msg, const uint8_t *data, size_t len)
{
    static coop_change read[BATCH];
    int host = nx_net_is_host(coop.net);
    if (!nx.ctx->in_level || len < HEADER)
        return;
    partner *p = &peers[from];
    coop_page page = {.round = coop.round, .from = (uint8_t)from, .to = (uint8_t)coop_me(),
                      .channel = (uint8_t)msg, .load = host ? people[from].load : coop.loads};
    int n = nxc_map(data, len, &page, read, NX_COUNT(read));
    if (n < 0) {
        if (!host && msg == WORLD_PAGE && len >= HEADER && (data[0] == MAP_BITS || data[0] == MAP_SAVE))
            staging = 0;
        return;
    }
    if (page.op == MAP_LIGHT) {
        if (!host && from == NX_NET_HOST_ID && coop_exact(from) && coop.ready_at && placements.read_lights)
            placements.read_lights(data + HEADER, page.step);
        return;
    }
    if (page.op == MAP_GEAR || page.op == MAP_FLIGHT) {
        if (people[from].proof >= 2 && (!host || people[from].ready))
            coop_charge_hear(&page, data + HEADER);
        return;
    }
    if (coop_rows_hear(from, &page, data + HEADER) || !coop_exact(from) || !nrows ||
        (host && (!people[from].ready || !(people[from].flags & PRESENT) || (people[from].flags & QUEUED))))
        return;
    for (int i = 0; i < n; ++i)
        if (!good(&read[i], page.op) || (host && page.op == MAP_ECHO && lever(read[i].kind))) {
            if (page.op == MAP_SAVE)
                staging = 0;
            return;
        }
    if (page.op == MAP_BITS) {
        staging = 0;
        for (unsigned i = 0; i < COOP_ROWS; ++i) {
            int k = objects[i].place.kind;
            if ((data[HEADER + i / 8] >> (i % 8) & 1) && (lever(k) || receiver(k)))
                return;
        }
        memcpy(p->bits, data + HEADER, COOP_BITS);
        p->count = 0;
        staged_round = page.round;
        p->stamp = page.stamp;
        staging = 1;
        return;
    }
    if (page.op == MAP_SAVE) {
        if (staging && p->stamp == page.stamp && n <= COOP_ROWS - p->count) {
            memcpy(p->saved + p->count, read, (size_t)n * sizeof *read);
            p->count += n;
        } else
            staging = 0;
        return;
    }
    if (!host && (!coop.ready_at || mode != MATCHED))
        return;
    uint64_t now = nx_net_now_ms();
    if (now - p->since >= 1000) {
        p->used = 0;
        p->since = now;
    }
    if (waiting + (unsigned)n > NX_COUNT(inbox) ||
        (host && (p->used + (unsigned)n > PER_SECOND || p->waiting + (unsigned)n > 2 * PER_SECOND)))
        return;
    p->used += (unsigned)n;
    for (int i = 0; i < n; ++i) {
        incoming in = {read[i], page.op, (uint8_t)from, 0, 0, page.stamp, now + 750};
        if (host && !broken(&objects[in.c.row]))
            in.aimed = (uint8_t)plausible(from, &objects[in.c.row], &in.c);
        if (host) {
            unsigned j = 0;
            while (j < waiting && !repeats(&in, &inbox[j]))
                ++j;
            if (j < waiting) {
                inbox[j].aimed |= in.aimed;
                continue;
            }
            in.held = lever(in.c.kind) && (int16_t)(in.c.turn - objects[in.c.row].state.turn) > 1;
        }
        if (in.op == MAP_HEALTH) {
            object *o = &objects[in.c.row];
            if (o->received_at && now - o->received_at < 30000 && (int16_t)(page.stamp - o->stamp) <= 0)
                continue;
            o->received_at = now;
            o->stamp = page.stamp;
        }
        inbox[waiting++] = in;
        ++p->waiting;
    }
}

void coop_break_ready(unsigned round)
{
    if (!staging && mode == MATCHED)
        return;
    install = staging && round == staged_round;
    mode = install ? MATCHED : LOCAL;
    staging = 0;
}

static int age_steps(uint16_t sample);

static void restore(object *o, const coop_change *told)
{
    coop_change aged = *told, *c = &aged;
    if (broken(o) && !(c->flags & PROP_GONE)) {
        if (c->kind == PROP_COUNTER)
            reload = 1;
        return;
    }
    if (c->kind == PROP_TIMER && !c->flags) {
        int steps = age_steps(o->sample);
        c->wait = c->wait > steps ? c->wait - steps : c->wait ? 1 : 0;
    }
    if (!broken(o)) {
        ++replay;
        int done = live(o) && coop_props.apply(o->place.ent, c, 0);
        --replay;
        if (!done && !(receiver(c->kind) && (c->flags & PROP_GONE))) {
            if (c->kind == PROP_EXIT || c->kind == PROP_COUNTER)
                reload = 1;
            return;
        }
    }
    o->state = *c;
    o->confirmed = c->turn;
    o->changed = 1;
    award(o, c);
}

static int astray(const object *o, const coop_change *c)
{
    coop_change here = o->state;
    int k = o->place.kind, alive = live(o) && coop_props.read(o->place.ent, &here) && !(here.flags & PROP_GONE);
    if (!alive || (c->flags & PROP_GONE))
        return alive;
    switch (k) {
    case PROP_EXIT:
    case PROP_TRIG:
        return (here.flags ^ c->flags) & PROP_UP;
    case PROP_FIELD:
        return !o->mine && (here.flags ^ c->flags) & PROP_UP;
    case PROP_TIMER:
        return here.flags != c->flags;
    case PROP_COUNTER:
        return here.wait != c->wait;
    case PROP_GATE:
        return here.value <= 0 && (here.flags & PROP_STOP) && (c->value > 0 || !(c->flags & PROP_STOP));
    default:
        return 0;
    }
}

static int say(object *o)
{
    ++replay;
    int done = coop_props.say && live(o) && coop_props.say(o->place.ent, o->place.kind, "open");
    --replay;
    return done;
}

static int apart(object *o, const coop_change *c)
{
    if (c->flags == LOOSE && receiver(c->kind))
        let_go(o, 0);
    return loose(o);
}

static void hear_receiver(object *o, const coop_change *c)
{
    coop_change here = o->state;
    int k = c->kind, alive = !broken(o) && live(o) && coop_props.read(o->place.ent, &here) && !(here.flags & PROP_GONE);
    if (k == PROP_FIELD && o->mine && !(c->flags & PROP_UP))
        return;
    if (k == PROP_COUNTER && alive && coop_props.say)
        for (int i = 0; alive && here.wait > c->wait && i < CALLS && say(o); ++i) {
            int before = here.wait;
            alive = live(o) && coop_props.read(o->place.ent, &here) && !(here.flags & PROP_GONE);
            if (alive && here.wait >= before)
                break;
        }
    else if (alive && ((k == PROP_GATE && c->value < 30 && astray(o, c)) || (k == PROP_HARD && c->flags) ||
                       (k == PROP_TRIG && astray(o, c))) && say(o)) {
        o->state = *c;
        o->changed = 1;
        return;
    } else if (k == PROP_TIMER && alive && (c->flags & PROP_GONE))
        coop_call(o->place.sends);
    if (k == PROP_GATE && !astray(o, c)) {
        o->state = *c;
        o->changed = 1;
        return;
    }
    if (k == PROP_COUNTER && (c->flags & PROP_GONE) && alive)
        coop_call(o->place.sends);
    restore(o, c);
}

static void look_after(void)
{
    for (unsigned i = 0; i < nrows; ++i) {
        object *o = &objects[rows[i]];
        if ((coop.ticks + rows[i]) % LOOK || !o->tracked || !o->changed || !receiver(o->place.kind))
            continue;
        if (coop.down)
            o->mine = 0;
        if (!astray(o, &o->state))
            o->astray = 0;
        else if (++o->astray >= ASTRAY) {
            coop_change c = o->state;
            o->astray = 0;
            o->state.flags &= (uint8_t)~PROP_GONE;
            restore(o, &c);
        }
    }
}

static int ahead(const object *o, const coop_change *c)
{
    if (c->flags & PROP_GONE)
        return 0;
    switch (c->kind) {
    case PROP_COUNTER:
    case PROP_HARD:
        return broken(o);
    case PROP_TRIG:
        return (o->state.flags & PROP_UP) && !(c->flags & PROP_UP);
    case PROP_GATE:
        return o->state.value > 0 && c->value <= 0;
    default:
        return 0;
    }
}

static void wake(int sends)
{
    static const char *const starts[] = {"xBoxMover", "xConTurret", "xFireGen", "xMoveRotate", "xSetBgm"};
    for (unsigned i = 0; sends > 0 && coop_props.pass && i < placements.count; ++i) {
        const coop_row *r = &placements.at[i];
        nx_wire w;
        if (!r->kind && !r->removed && coop_listed(r->name, starts, NX_COUNT(starts)) &&
            nx_engine_wire(r->ent, &w, 0) && w.tag == sends)
            coop_props.pass(r->ent, 1);
    }
}

static void install_page(void)
{
    partner *p = &peers[NX_NET_HOST_ID];
    for (unsigned i = 0; i < nrows; ++i) {
        unsigned k = rows[i];
        object *o = &objects[k];
        if (p->bits[k / 8] >> (k % 8) & 1 && !lever(o->place.kind) && !receiver(o->place.kind)) {
            coop_change c = {.row = (uint16_t)k, .kind = o->place.kind, .flags = PROP_GONE, .turn = 1};
            restore(o, &c);
        }
    }
    for (int i = 0; i < p->count; ++i) {
        object *o = &objects[p->saved[i].row];
        o->sample = p->stamp;
        o->mine = 0;
        if (apart(o, &p->saved[i]))
            continue;
        if (placements.restored && ahead(o, &p->saved[i]))
            reload = 1;
        if ((o->place.kind == PROP_COUNTER || o->place.kind == PROP_TIMER) && !broken(o) &&
            (p->saved[i].flags & PROP_GONE))
            wake(o->place.sends);
        restore(o, &p->saved[i]);
        o->delivered = o->confirmed;
        if (lever(o->place.kind))
            o->tracked |= LINKED;
    }
    install = 0;
}

static int run_action(object *o, const coop_change *c)
{
    if (!live(o))
        return 0;
    coop_relay_prop(o->place.sends, 1, 1);
    ++replay;
    int done = coop_props.apply(o->place.ent, c, 1);
    --replay;
    coop_relay_prop(o->place.sends, 1, 0);
    if (done) {
        changed(o, c);
        award(o, c);
    }
    return done;
}

static int request(int id, const incoming *in)
{
    const coop_change *c = &in->c;
    object *o = &objects[c->row];
    account *a = &o->peer[id];
    uint64_t now = nx_net_now_ms();
    if (broken(o)) {
        if (now - o->fired_at >= 500 && now - a->at >= 500) {
            a->sent = 0;
            a->at = now;
        }
        return 1;
    }
    if (in->op == MAP_DAMAGE) {
        if (a->at && now - a->at < PERIOD)
            return 1;
        a->at = now;
        if (c->value <= a->paid) {
            o->health |= bit(id);
            return 1;
        }
        if (!live(o) || (!in->aimed && !plausible(id, o, c)))
            return 1;
        coop_change hp = o->state;
        if (!coop_props.read(o->place.ent, &hp))
            return 1;
        hp.value -= c->value - a->paid;
        if (c->kind == PROP_BARREL)
            hp.value = fmaxf(0.5f, hp.value);
        if (hp.value <= 0) {
            coop_change end = {.kind = c->kind, .row = c->row, .turn = 1, .who = NX_NET_HOST_ID};
            coop_props.apply(o->place.ent, &end, 1);
        } else if (coop_props.apply(o->place.ent, &hp, 0)) {
            if (c->kind == PROP_BARREL && o->state.value > 15 && hp.value <= 15)
                o->fuse = (uint8_t)id;
            o->state = hp;
            o->changed = 1;
            o->health = UINT32_MAX;
            a->paid = c->value;
        }
        return 1;
    }
    int seen = a->decided && (int16_t)(c->ticket - a->decided) <= 0;
    if (!seen && in->held) {
        uint16_t next = a->decided == UINT16_MAX ? 1 : (uint16_t)(a->decided + 1);
        if ((int16_t)(c->turn - o->state.turn) > 1 && c->ticket != next)
            return now >= in->until;
        coop_change current = o->state;
        if ((uint16_t)(o->state.turn + 1) == c->turn && live(o) &&
            coop_props.read(o->place.ent, &current) && current.delay)
            return now >= in->until + PERIOD;
    }
    int ok = in->aimed || plausible(id, o, c);
    if (!seen && !ok && now < in->until)
        return 0;
    if (!seen) {
        a->decided = c->ticket;
        if ((uint16_t)(o->state.turn + 1) == c->turn && ok &&
            !(c->kind == PROP_ONCE && o->state.turn) && run_action(o, c))
            return 1;
    }
    if (lever(c->kind)) {
        if (c->turn != o->state.turn && c->ticket == a->decided)
            a->refused = c->ticket;
        link_receivers(o->place.sends, 0, bit(id));
    }
    o->repairs |= bit(id);
    return 1;
}

static void follow(const incoming *in)
{
    const coop_change *c = &in->c;
    object *o = &objects[c->row];
    account *a = &o->peer[NX_NET_HOST_ID];
    if (in->op == MAP_FIX) {
        if (!lever(c->kind) && !receiver(c->kind)) {
            if (broken(o) && !o->confirmed && !c->turn) {
                o->event = (coop_change){0};
                o->state.drop = 0;
                if (explosive(c->kind))
                    o->confirmed = 1;
                if (o->place.sends > 0 && opener(c->kind))
                    reload = 1;
            }
            return;
        }
        if ((int16_t)(c->turn - o->confirmed) < 0 ||
            (o->received_at && nx_net_now_ms() - o->received_at < 30000 && (int16_t)(in->stamp - o->sample) < 0))
            return;
        o->correction = *c;
        o->sample = in->stamp;
        o->received_at = nx_net_now_ms();
        return;
    }
    if (in->op == MAP_HEALTH) {
        if (broken(o) || c->credit < o->credit || c->credit > o->total)
            return;
        o->credit = c->credit;
        coop_change hp = *c;
        hp.wait = -1;
        hp.value = fmaxf(0.5f, c->value - (o->total - o->credit));
        if (hp.value <= o->state.value && live(o) && coop_props.apply(o->place.ent, &hp, 0))
            o->state.value = hp.value;
        return;
    }
    if ((int16_t)(c->turn - o->confirmed) <= 0)
        return;
    if (lever(c->kind)) {
        if (in->op == MAP_ECHO && (uint16_t)(o->confirmed + 1) != c->turn)
            return;
        if ((int16_t)(c->turn - o->delivered) > 0) {
            coop_change *local = &o->turns[c->turn % TURNS];
            if (c->who == coop_me() && local->who == c->who && local->turn == c->turn && local->ticket == c->ticket)
                o->state.turn = o->delivered = c->turn;
            else
                *local = *c;
        }
        if ((int16_t)(c->turn - a->sent) > 0)
            a->sent = c->turn;
    } else if (!broken(o) && !run_action(o, c))
        return;
    o->owner = c->who;
    o->confirmed = c->turn;
    o->state.drop = c->drop;
    memcpy(o->state.pos, c->pos, sizeof c->pos);
    if (o->event.turn == c->turn)
        o->event = (coop_change){0};
    award(o, c);
}

static int deliver(object *o)
{
    if ((int16_t)(o->confirmed - o->delivered) <= 0)
        return 0;
    uint16_t next = (uint16_t)(o->delivered + 1);
    if ((uint16_t)(o->confirmed - o->delivered) > TURNS || o->turns[next % TURNS].turn != next)
        next = o->confirmed;
    coop_change c = o->turns[next % TURNS];
    if (!live(o) || c.turn != next)
        return 0;
    if (!run_action(o, &c) && c.kind == PROP_SWITCH)
        return 1;
    o->delivered = next;
    o->event = (coop_change){0};
    return next != o->confirmed;
}

static int age_steps(uint16_t sample)
{
    double at = coop.host.on ? coop_clock_mine(&coop.host, coop.host.sent) : coop.now;
    uint16_t stamp = coop_stamp(coop.host.on ? coop.host.sent : coop.now);
    double elapsed = coop.now - at + (int16_t)(stamp - sample);
    if (coop.host.on) {
        nx_net_peer list[NX_NET_PEERS_MAX];
        int n = nx_net_peers(coop.net, list, NX_NET_PEERS_MAX);
        for (int i = 0; i < n; ++i)
            if (list[i].id == NX_NET_HOST_ID)
                elapsed += fmin(400, fmax(0, list[i].ping)) / 2;
    }
    return (int)(fmin(30000, fmax(0, elapsed)) * .06);
}

static void correct(object *o)
{
    coop_change c = o->correction;
    o->correction.kind = 0;
    if (lever(c.kind)) {
        int refused = c.extra && c.extra == o->event.ticket;
        if (c.extra && !refused)
            for (unsigned i = 0; i < TURNS; ++i)
                if (o->turns[i].who == coop_me() && o->turns[i].ticket == c.extra)
                    o->turns[i].ticket = 0;
        if ((int16_t)(c.turn - o->confirmed) < 0 ||
            (!refused && (int16_t)(c.turn - o->delivered) < 0))
            return;
        if (refused) {
            o->event = (coop_change){0};
            o->peer[NX_NET_HOST_ID].sent = o->delivered = c.turn;
        }
        c.extra = 0;
        int steps = age_steps(o->sample);
        c.delay = (uint8_t)(c.delay > steps ? c.delay - steps : 0);
        coop_change here = o->state;
        if (!coop_props.read(o->place.ent, &here))
            return;
        if (c.kind == PROP_SWITCH && (c.flags & PROP_UP)) {
            if (steps + c.wait > 60) {
                c.flags = 0;
                c.wait = 0;
                c.value = here.value;
            } else
                c.wait += steps;
        }
        if (!refused && !((here.flags ^ c.flags) & PROP_UP)) {
            int ahead = (c.flags & PROP_UP) ? here.value > c.value : here.value < c.value;
            if (c.flags & PROP_UP) {
                c.value = fmaxf(here.value, c.value);
                if (here.wait > c.wait)
                    c.wait = here.wait;
            } else
                c.value = fminf(here.value, c.value);
            if (ahead && (here.flags & PROP_STOP))
                c.flags |= PROP_STOP;
            if (c.delay > here.delay)
                c.delay = here.delay;
        }
    } else if (receiver(c.kind)) {
        if (!apart(o, &c))
            hear_receiver(o, &c);
        return;
    }
    restore(o, &c);
}

static void settle(void)
{
    for (unsigned i = 0; i < nrows; ++i) {
        object *o = &objects[rows[i]];
        if (!lever(o->place.kind))
            continue;
        if (deliver(o)) {
            o->blocked = 1;
            link_receivers(o->place.sends, 0, 0);
        } else if (o->event.ticket && o->correction.extra != o->event.ticket)
            link_receivers(o->place.sends, 0, 0);
    }
    for (unsigned i = 0; i < nrows; ++i) {
        object *o = &objects[rows[i]];
        if (o->correction.kind && !o->blocked)
            correct(o);
        o->blocked = 0;
    }
}

static void watch_state(object *o)
{
    if (broken(o) || !(o->tracked || (o->changed && o->place.kind == PROP_BARREL)))
        return;
    coop_change c = o->state;
    if (!coop_props.read(o->place.ent, &c)) {
        if (!removable(c.kind))
            return;
        c.flags = PROP_GONE;
        c.wait = c.extra = 0;
    }
    if (receiver(c.kind) && c.kind != PROP_GATE)
        c.value = 0;
    if (c.kind == PROP_TRIG && c.flags)
        c.flags = PROP_UP;
    if (o->trap)
        c.flags |= PROP_UP;
    if (o->state.flags != c.flags || o->state.turn != c.turn ||
        (c.kind == PROP_TIMER && !o->changed && (o->tracked & LINKED)) ||
        (c.kind == PROP_GATE && (o->state.value > 0) != (c.value > 0)) ||
        (c.kind == PROP_COUNTER && o->state.wait != c.wait)) {
        o->changed = 1;
        o->repairs = UINT32_MAX;
    }
    if (c.kind == PROP_BARREL && o->state.value != c.value)
        o->health = UINT32_MAX;
    o->state = c;
}

static void send_changes(int id, int op, uint64_t now, const uint16_t *list, unsigned count)
{
    if (!count)
        return;
    int retry = op == 0;
    if (retry)
        op = MAP_EVENT;
    uint8_t b[NX_NET_BLOB_MAX];
    int used = coop_page_start(b, id, op), msg = PHASE;
    int host = id != NX_NET_HOST_ID;
    uint16_t batch[BATCH], turns[BATCH];
    unsigned n = 0;
    unsigned limit = BATCH;
    if (!host) {
        unsigned occupied = 0;
        while (occupied < PER_SECOND && occupied < total_sent &&
               now - spent[(total_sent - occupied - 1) % PER_SECOND] < 1000)
            ++occupied;
        unsigned budget = op == MAP_EVENT && !retry ? PER_SECOND : PER_SECOND * 3 / 4;
        if (occupied >= budget)
            return;
        limit = budget - occupied;
    }
    for (unsigned i = 0; i < count && n < limit; ++i) {
        object *o = &objects[list[i]];
        account *a = &o->peer[id];
        coop_change c = o->event;
        if (op == MAP_EVENT) {
            if (!c.kind || (!host && o->confirmed == c.turn) ||
                (retry ? a->sent == o->confirmed || now - a->at < 500 : c.turn == a->sent))
                continue;
            if (lever(c.kind)) {
                uint16_t next = (uint16_t)((retry ? o->confirmed : a->sent) + 1);
                const coop_change *prior = &o->turns[next % TURNS];
                while (retry && prior->turn == next && !prior->ticket && next != a->sent)
                    prior = &o->turns[++next % TURNS];
                if (retry && prior->turn == next && !prior->ticket)
                    continue;
                if (prior->kind && prior->turn == next)
                    c = *prior;
            }
            msg = host ? WORLD_PAGE : IMPACT;
        } else if (op == MAP_ECHO) {
            if (!o->echo || !c.kind || a->sent != c.turn || now < o->repeat_at ||
                (!host && (!broken(o) || o->confirmed == c.turn)))
                continue;
        } else if (op == MAP_FIX) {
            if (!(o->repairs & bit(id)) || a->sent != o->state.turn)
                continue;
            msg = WORLD_PAGE;
            c = loose(o) ? let_loose(o) : o->state;
            if (lever(c.kind))
                c.extra = a->refused;
        } else {
            if (broken(o) || (host ? !(o->health & bit(id)) : o->total <= o->credit) ||
                (a->sent_at && now - a->sent_at < PERIOD))
                continue;
            if (host) {
                c = o->state;
                c.credit = a->paid;
            } else
                c.value = o->total;
        }
        if (used + change_size(op, &c) > NX_NET_BLOB_MAX)
            break;
        used += write_change(b + used, op, &c);
        turns[n] = c.turn;
        batch[n++] = list[i];
    }
    if (!n || (host && !nx_net_spare(coop.net, coop.wire, id, 50)) || !coop_mail(id, msg, b, (size_t)used))
        return;
    for (unsigned i = 0; i < n; ++i) {
        object *o = &objects[batch[i]];
        if (!host)
            spent[total_sent++ % PER_SECOND] = now;
        if (op == MAP_EVENT) {
            if (!retry)
                o->peer[id].sent = turns[i];
            if (host)
                link_receivers(o->place.sends, 0, bit(id));
            else if (retry || (uint16_t)(o->confirmed + 1) == turns[i])
                o->peer[id].at = now;
        } else if (op == MAP_FIX) {
            o->peer[id].refused = 0;
            o->repairs &= ~bit(id);
        } else if (op == MAP_HEALTH || op == MAP_DAMAGE) {
            o->peer[id].sent_at = now;
            o->health &= ~bit(id);
        }
    }
}

static void share_lights(void)
{
    unsigned age = coop.ticks - lights.step;
    if (coop.ticks % 6 == 0 && age >= 6 * lights.groups) {
        lights.groups = 0;
        for (int id = 2; id <= NX_NET_PEERS_MAX; ++id) {
            if (!people[id].ready || !coop_here(id) || !coop_exact(id))
                continue;
            unsigned budget = coop.count > 4 ? nx_net_budget(coop.net, id) : 0;
            if (coop.count > 4 && !budget)
                continue;
            size_t n = placements.light_page(lights.page + COOP_HEADER, coop.ticks);
            if (!n || n > sizeof lights.page - COOP_HEADER)
                return;
            lights.len = COOP_HEADER + n;
            lights.groups = 1;
            if (budget)
                lights.groups += (unsigned)lights.len * 100 / (budget + 1);
            lights.step = coop.ticks;
            age = 0;
            break;
        }
    }
    if (age >= lights.groups)
        return;
    for (int id = 2; id <= NX_NET_PEERS_MAX; ++id) {
        if ((unsigned)id % lights.groups != age || !people[id].ready || !coop_here(id) || !coop_exact(id))
            continue;
        coop_page_start(lights.page, id, MAP_LIGHT);
        coop_mail(id, PHASE, lights.page, lights.len);
    }
}

void coop_break_frame(void)
{
    if (coop.joined && placements.light_page && nx_net_is_host(coop.net))
        share_lights();
    if (!nrows || !coop.joined)
        return;
    int host = nx_net_is_host(coop.net);
    uint64_t now = nx_net_now_ms();
    if (install)
        install_page();
    if (!host && !coop.ready_at)
        return;
    if (!host && mode != MATCHED) {
        for (unsigned i = 0; i < nrows; ++i) {
            object *o = &objects[rows[i]];
            award(o, &o->state);
        }
        return;
    }
    unsigned kept = 0;
    for (unsigned i = 0; i < waiting; ++i) {
        int from = inbox[i].from;
        if (host && !request(from, &inbox[i])) {
            inbox[kept++] = inbox[i];
            continue;
        }
        if (!host)
            follow(&inbox[i]);
        --peers[from].waiting;
    }
    waiting = kept;
    if (!host) {
        settle();
        look_after();
    }
    if (host) {
        static uint16_t events[COOP_ROWS], fixes[COOP_ROWS], health[COOP_ROWS], echoes[COOP_ROWS];
        unsigned nevents = 0, nfixes = 0, nhealth = 0, nechoes = 0;
        uint32_t active = 0;
        for (int id = 2; id <= NX_NET_PEERS_MAX; ++id)
            if (people[id].ready && coop_here(id) && coop_exact(id))
                active |= bit(id);
        for (unsigned i = 0; i < nrows; ++i)
            watch_state(&objects[rows[i]]);
        for (unsigned i = 0; i < nrows && active; ++i) {
            uint16_t k = rows[i];
            const object *o = &objects[k];
            if (o->event.kind)
                events[nevents++] = k;
            if ((o->repairs & active) || (o->place.tag > 0 && (receiver(o->place.kind) || lever(o->place.kind))))
                fixes[nfixes++] = k;
            if (o->health & active)
                health[nhealth++] = k;
            if (o->echo && now >= o->repeat_at)
                echoes[nechoes++] = k;
        }
        for (int id = 2; id <= NX_NET_PEERS_MAX; ++id) {
            if (!(active & bit(id)))
                continue;
            send_changes(id, MAP_EVENT, now, events, nevents);
            send_changes(id, MAP_FIX, now, fixes, nfixes);
            send_changes(id, MAP_HEALTH, now, health, nhealth);
            send_changes(id, MAP_ECHO, now, echoes, nechoes);
        }
    } else {
        send_changes(NX_NET_HOST_ID, MAP_EVENT, now, rows, nrows);
        send_changes(NX_NET_HOST_ID, 0, now, rows, nrows);
        send_changes(NX_NET_HOST_ID, MAP_DAMAGE, now, rows, nrows);
        send_changes(NX_NET_HOST_ID, MAP_ECHO, now, rows, nrows);
    }
    for (unsigned i = 0; i < nrows; ++i) {
        object *o = &objects[rows[i]];
        if (o->muted_at && coop.ticks - o->muted_at >= 60)
            listen(o);
        if (o->echo && now >= o->repeat_at) {
            int gate = broken(o) && o->place.sends > 0 && opener(o->place.kind);
            if ((!gate && (host || !broken(o) || now - o->fired_at > 20000)) || o->confirmed)
                --o->echo;
            o->repeat_at = now + (gate && now - o->fired_at > 500 ? 500 : PERIOD);
        }
    }
}
