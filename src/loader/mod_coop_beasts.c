#include "mod_coop_beasts.h"
#include "mod_body.h"

enum { ACTS = 256, NEAR = 1200, FAR = 2600, HEARING = 2600, TOUCHES = 16, BIRTHS = 128, FULL = NX_NET_BLOB_MAX };
enum { PARCELS = 64, PARTS = 80, REST = 8, ROOM_FOR_USES = 55 };
enum { NEAR_MS = 28, MIDDLE_MS = 45, FAR_MS = 62, STILL_MS = 1500 };

typedef struct {
    nx_game_ent ent;
    char kind[NX_NET_KIND_MAX + 1];
    uint32_t reference;
    int32_t sends;
    nx_look look;
    nx_pose now;
    uint16_t turnover;
    uint8_t used, over, by, late, calls;
    uint32_t met, tell, blocked;
    uint8_t target;
    unsigned checked[NX_NET_PEERS_MAX + 1];
    double over_at, sent[NX_NET_PEERS_MAX + 1];
    unsigned over_tick, changed[BEAT_PLACE + 1], known[NX_NET_PEERS_MAX + 1][BEAT_PLACE + 1];
} beast;

typedef struct {
    unsigned turn;
    uint16_t number;
    int n;
    struct {
        uint16_t id, generation;
        uint8_t has;
    } part[PARTS];
} parcel;

typedef struct {
    coop_act a;
    double at;
    uint8_t left[NX_NET_PEERS_MAX + 1];
} doing;

coop_tally tally;
static beast herd[HERD];
static doing acts[ACTS];
static coop_touch touches[NX_NET_PEERS_MAX + 1][TOUCHES];
static uint8_t ntouches[NX_NET_PEERS_MAX + 1];
static parcel parcels[NX_NET_PEERS_MAX + 1][PARCELS];
static uint16_t numbers[NX_NET_PEERS_MAX + 1];
static unsigned cursor[NX_NET_PEERS_MAX + 1], next_slot, next_act, turn = 1;
static unsigned sight_cursor[NX_NET_PEERS_MAX + 1];
static int extent;
static double credit[NX_NET_PEERS_MAX + 1], updated[NX_NET_PEERS_MAX + 1];
static uint16_t act_number;
static uint32_t birth;
static int scanned, hitter, guests;
static uint32_t introductions, endings, performing;
static nx_game_ent births[BIRTHS];
static size_t nbirths;

int coop_monster(const char *kind) { return nx_engine_is_beast(kind); }
int nx_coop_ordinary(const char *kind) { return nx_engine_is_beast(kind) == 1; }

int coop_mail(int to, int msg, const uint8_t *data, size_t len)
{
    if (to == NX_NET_HOST_ID && coop.placing &&
        (msg == HIT || msg == GEAR || (msg == IMPACT && len && data[0] == MAP_EVENT)))
        return 0;
    nx_net_value v = {.str = (const char *)data, .len = len};
    int sent = nx_net_send(coop.net, coop.wire, to, msg, &v, 1);
    if (sent)
        tally.bytes += len;
    return sent;
}

static coop_head head_now(int id) { return (coop_head){.round = coop.round, .load = people[id].load, .stamp = coop_stamp(coop.now)}; }

void coop_watch_line(void)
{
    nx_net_peer peers[NX_NET_PEERS_MAX];
    int n = coop.ticks % 60 ? 0 : nx_net_peers(coop.net, peers, NX_NET_PEERS_MAX);
    for (int i = 0; i < n; ++i) {
        if (peers[i].id == coop_me() || peers[i].ping <= 0)
            continue;
        tally.ping[0] = tally.ping[1] && tally.ping[0] < peers[i].ping ? tally.ping[0] : peers[i].ping;
        tally.ping[1] = tally.ping[1] > peers[i].ping ? tally.ping[1] : peers[i].ping;
        tally.others = n - 1;
    }
}

void nx_coop_log(void)
{
    double span = (coop.now - tally.since) / 1000;
    if (tally.known && tally.others && span >= 5) {
        nx_log("co-op: %.0f s on this map as %s, %d others, round trip %d to %d ms", span, tally.host ? "host" : "guest",
               tally.others, tally.ping[0], tally.ping[1]);
        if (tally.host)
            nx_log("co-op: %u monsters, %u deaths, %u shots, %.1f kB/s sent for them, %u hits of guests taken, %u refused",
                   tally.known, tally.deaths, tally.shots, (double)tally.bytes / span / 1000, tally.hits, tally.refused);
        else {
            nx_log("co-op: %u updates, %u lost, %u parts for unknown monsters, largest correction %.0f units, %u hits sent",
                   tally.beats, tally.lost, tally.unknown, (double)tally.worst, tally.hits);
            nx_log("co-op: %u monsters of the host, %u made here, %u not possible here, %u only here and removed",
                   tally.known, tally.made, tally.unmade, tally.strays);
            nx_log("co-op: %u deaths, %u shown late, %u did not agree, %u of %u shots shown", tally.deaths, tally.late,
                   tally.split, tally.fired, tally.shots);
        }
        if (tally.shed)
            nx_log("co-op: too many shots at once, %u of them left out", tally.shed);
    }
    tally = (coop_tally){.since = coop.now, .host = tally.host};
}

void coop_beasts_reset(void)
{
    nx_coop_log();
    memset(herd, 0, sizeof herd);
    memset(acts, 0, sizeof acts);
    memset(ntouches, 0, sizeof ntouches);
    memset(parcels, 0, sizeof parcels);
    extent = 0;
    next_slot = 0;
    introductions = endings = performing = 0;
    memset(cursor, 0, sizeof cursor);
    memset(sight_cursor, 0, sizeof sight_cursor);
    memset(credit, 0, sizeof credit);
    memset(updated, 0, sizeof updated);
    birth = COOP_BIRTH;
    nbirths = 0;
    scanned = 0;
    puppets_reset();
}

void coop_beasts_release(void)
{
    puppets_release();
    coop_beasts_reset();
    nx_engine_beast_watch(NULL);
}

static void forget_acts(int id)
{
    for (int i = 0; i < ACTS; ++i)
        acts[i].left[id] = 0;
    ntouches[id] = 0;
}

void coop_beasts_unmet(int id)
{
    sight_cursor[id] = 0;
    uint32_t bit = 1u << (id - 1);
    introductions |= bit;
    for (int i = 0; i < extent; ++i) {
        herd[i].met &= ~bit;
        herd[i].blocked &= ~bit;
        herd[i].checked[id] = 0;
        herd[i].tell &= ~bit;
    }
    memset(parcels[id], 0, sizeof parcels[id]);
    forget_acts(id);
}

void coop_beasts_left(int id) { coop_beasts_unmet(id); }

static int number_of(nx_game_ent ent)
{
    for (int i = 0; i < HERD; ++i)
        if (herd[i].used && coop_same_ent(herd[i].ent, ent))
            return i;
    return -1;
}

int coop_beast_number(nx_game_ent ent) { return nx_net_is_host(coop.net) ? number_of(ent) : puppet_number(ent); }

static int gone(const beast *b) { return b->over > NX_BEAST_FALL; }

static int older(const beast *a, const beast *b)
{
    return gone(a) != gone(b) ? gone(a) : a->over_tick < b->over_tick;
}

static int free_slot(void)
{
    int oldest = -1;
    for (unsigned i = 0; i < HERD; ++i) {
        unsigned slot = (next_slot + i) % HERD;
        const beast *b = &herd[slot];
        if (b->turnover == UINT16_MAX)
            continue;
        if (!b->used) {
            next_slot = slot + 1;
            return (int)slot;
        }
        if (b->over && !b->tell && (oldest < 0 || older(b, &herd[oldest])))
            oldest = (int)slot;
    }
    return oldest;
}

static void all_changed(beast *b)
{
    for (int g = 0; g <= BEAT_PLACE; ++g)
        b->changed[g] = turn;
}

static void meet_beast(nx_game_ent ent, int late)
{
    nx_actor a;
    int slot;
    uint16_t turnover;
    beast *b;
    if (!nx_engine_actor(ent, &a) || !a.kind || strlen(a.kind) > NX_NET_KIND_MAX || coop_is_body(ent) ||
        number_of(ent) >= 0 || (slot = free_slot()) < 0)
        return;
    b = &herd[slot];
    uint16_t index = coop_row_of(ent);
    if (index == COOP_NONE && !birth)
        return;
    if (b->used && b->over && b->reference < COOP_ROWS)
        placements.gone[b->reference / 8] |= (uint8_t)(1u << (b->reference % 8));
    turnover = (uint16_t)(b->turnover + 1);
    for (int i = 0; i < ACTS; ++i)
        if (acts[i].a.id == slot)
            memset(acts[i].left, 0, sizeof acts[i].left);
    memset(b, 0, sizeof *b);
    b->turnover = turnover;
    b->ent = ent;
    if (!nx_engine_pose(ent, &b->now) || !nx_engine_look(ent, &b->look, 0))
        return;
    strcpy(b->kind, a.kind);
    b->reference = index == COOP_NONE ? birth++ : index;
    nx_wire wire;
    if (nx_engine_wire(ent, &wire, 0))
        b->sends = wire.sends;
    if (slot >= extent)
        extent = slot + 1;
    b->used = 1;
    introductions = UINT32_MAX;
    b->late = (uint8_t)late;
    all_changed(b);
    if (b->now.state < 0 && b->now.state > STATE_RISING) {
        b->over = NX_BEAST_FALL;
        b->over_tick = coop.ticks;
        b->over_at = coop.now;
    }
    if (coop_row_log)
        coop_row_log("meet", b->reference, b->turnover, turn, b->over);
    ++tally.known;
}

static void finish(beast *b, int how)
{
    tally.deaths += !b->over && how != NX_BEAST_GONE;
    if (coop_row_log)
        coop_row_log("end", b->reference, b->turnover, turn, how);
    if (how > NX_BEAST_FALL && b->reference < COOP_ROWS)
        placements.gone[b->reference / 8] |= (uint8_t)(1u << (b->reference % 8));
    b->over = (uint8_t)how;
    b->over_at = coop.now;
    b->over_tick = coop.ticks;
    b->tell = b->met;
    endings |= b->tell;
    b->by = (uint8_t)(hitter ? hitter : 0);
    b->changed[BEAT_VITAL] = b->changed[BEAT_PLACE] = turn;
    memset(b->sent, 0, sizeof b->sent);
}

static int fell(beast *b, const nx_pose *p)
{
    if (p->state >= 0 || p->state <= STATE_RISING || p->hp > 0)
        return 0;
    memcpy(&b->now, p, sizeof *p);
    coop_break_receivers(b->sends);
    b->calls = b->sends > 0 ? END_CALLS : 0;
    finish(b, NX_BEAST_FALL);
    return 1;
}

static int differs(float a, float b, float by) { return fabsf(a - b) > by; }

static float next_frame(const nx_pose *p)
{
    float f = p->frame + p->row[2];
    return p->row[2] > 0 && f > p->row[1] ? p->row[0] : f;
}

static int target_of(uint32_t ent, const nx_actor *player)
{
    if (!ent || ent > INT32_MAX)
        return 0;
    if (player->ent.index == ent)
        return NX_NET_HOST_ID;
    for (int id = 2; id <= NX_NET_PEERS_MAX; ++id)
        if (people[id].body.gen && people[id].body.index == ent)
            return id;
    return 0;
}

static void hunt(beast *b, const nx_actor *player)
{
    int now = target_of(b->now.target, player), best = 0;
    float nearest = 0;
    if (b->now.target && b->now.target <= INT32_MAX && !now && nx.api.ent_gen(nx.api.ctx, b->now.target))
        return;
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id) {
        float d;
        if (id == NX_NET_HOST_ID) {
            if (coop.down || player->hp <= 0)
                continue;
            d = coop_apart(player->pos, b->now.pos);
        } else if (people[id].body.gen && (people[id].flags & ALIVE) && (coop_exact(id) || (b->met >> (id - 1) & 1)))
            d = coop_apart(people[id].pos, b->now.pos);
        else
            continue;
        if (id == now)
            d *= 0.5f;
        if (!best || d < nearest) {
            best = id;
            nearest = d;
        }
    }
    if (best && best != now && nx_engine_retarget(b->ent, coop_person_ent(best))) {
        b->now.target = coop_person_ent(best);
        b->changed[BEAT_VITAL] = b->changed[BEAT_PLACE] = turn;
    }
}

static void look_at(beast *b, int i, const nx_actor *player)
{
    nx_pose p;
    int changed[BEAT_PLACE + 1];
    const nx_pose *was = &b->now;
    if (gone(b)) {
        if (b->late && !b->tell && coop.now - b->over_at > 2 * STILL_MS)
            b->used = 0;
        return;
    }
    if (!nx_engine_pose(b->ent, &p)) {
        finish(b, NX_BEAST_GONE);
        return;
    }
    if (b->over) {
        if (p.state != STATE_RISING && (p.hp <= 0 || p.state < 0)) {
            if (coop_apart(p.pos, was->pos) > 0.25f || differs(p.turn, was->turn, 0.02f))
                b->changed[BEAT_PLACE] = turn;
            memcpy(&b->now, &p, sizeof p);
            return;
        }
        if (b->reference < COOP_ROWS)
            placements.gone[b->reference / 8] &= (uint8_t)~(1u << (b->reference % 8));
        b->over = 0;
        b->tell = 0;
        all_changed(b);
    } else if (fell(b, &p))
        return;
    changed[BEAT_PLACE] = differs(p.pos[0], was->pos[0], 0.02f) || differs(p.pos[1], was->pos[1], 0.02f) ||
                          differs(p.pos[2], was->pos[2], 0.02f) || differs(p.turn, was->turn, 0.002f) ||
                          differs(p.frame, next_frame(was), 1);
    changed[BEAT_ROW] = memcmp(p.row, was->row, sizeof p.row) || p.state != was->state || p.done != was->done;
    changed[BEAT_AIM] = differs(p.pitch, was->pitch, 0.001f);
    changed[BEAT_ROTATION] = differs(p.rotation[0], was->rotation[0], 0.001f) ||
                             differs(p.rotation[1], was->rotation[1], 0.001f) ||
                             differs(p.rotation[2], was->rotation[2], 0.001f) ||
                             differs(p.rotation[3], was->rotation[3], 0.001f);
    changed[BEAT_PARTS] = differs(p.roll, was->roll, 0.001f) || differs(p.pulse, was->pulse, 0.001f) ||
                          memcmp(p.parts, was->parts, sizeof p.parts);
    changed[BEAT_VITAL] = p.hp != was->hp || differs(p.rise, was->rise, 0.1f) || p.target != was->target ||
                          p.shown != was->shown || p.gun_gone != was->gun_gone || p.head_gone != was->head_gone ||
                          p.aims != was->aims || p.asleep != was->asleep ||
                          (p.shot_rest > 0 && p.shot_rest != was->shot_rest - 1) ||
                          (p.hit_rest > 0 && p.hit_rest != was->hit_rest - 1);
    memcpy(&b->now, &p, sizeof p);
    for (int g = 0; g <= BEAT_PLACE; ++g)
        if (changed[g])
            b->changed[g] = b->changed[BEAT_PLACE] = turn;
    if (guests && !p.asleep && p.state >= 0 && p.state < STATE_DORMANT && (coop.ticks + (unsigned)i) % 6 == 0)
        hunt(b, player);
}

static unsigned owes(const beast *b, int id)
{
    unsigned has = 0;
    for (int g = b->over ? BEAT_VITAL : 0; g <= BEAT_PLACE; ++g)
        if (b->known[id][g] < b->changed[g] + (g == BEAT_PLACE ? REST : 0))
            has |= 1u << g;
    return has;
}

static void describe(const beast *b, int i, unsigned has, coop_beat_state *r)
{
    const nx_pose *p = &b->now;
    memset(r, 0, sizeof *r);
    r->id = (uint16_t)i;
    r->turnover = b->turnover;
    r->has = (uint8_t)(has ? has & ~(1u << BEAT_PLACE) : 1u << BEAT_ROW | 1u << BEAT_AIM | 1u << BEAT_VITAL);
    memcpy(r->pos, p->pos, sizeof r->pos);
    r->turn = p->turn;
    r->frame = p->frame;
    memcpy(r->row, p->row, sizeof r->row);
    r->state = p->state;
    r->pitch = p->pitch;
    memcpy(r->rotation, p->rotation, sizeof r->rotation);
    r->roll = p->roll;
    r->pulse = p->pulse;
    memcpy(r->parts, p->parts, sizeof r->parts);
    r->hp = p->hp;
    r->rise = p->rise;
    r->done = p->done;
    r->flags = (uint8_t)((p->shown ? FLAG_SHOWN : 0) | (p->gun_gone ? FLAG_GUN_GONE : 0) |
                         (p->head_gone ? FLAG_HEAD_GONE : 0) | (p->aims ? FLAG_AIMS : 0) |
                         (p->asleep ? FLAG_ASLEEP : 0));
    r->target = b->target;
    r->shot = (uint8_t)(p->shot_rest < 0 ? 0 : p->shot_rest > 255 ? 255 : p->shot_rest);
    r->hit = (uint8_t)(p->hit_rest < 0 ? 0 : p->hit_rest > 255 ? 255 : p->hit_rest);
    r->over = b->over;
}

static double pause_for(const beast *b, int id, unsigned has)
{
    float d = coop_apart(b->now.pos, people[id].pos);
    if (!has)
        return b->over || coop.count > 4 ? INFINITY : STILL_MS;
    if (coop.count > 4 && b->target != id && !b->over) {
        if (d > 600 * 600 && (b->blocked >> (id - 1) & 1) && coop.ticks - b->checked[id] < 240)
            return 650;
        if (d >= FAR * (float)FAR || b->now.asleep)
            return 250;
        return d < NEAR * (float)NEAR ? 45 : 95;
    }
    return d < NEAR * (float)NEAR || b->target == id ? NEAR_MS
           : d < FAR * (float)FAR ? MIDDLE_MS : FAR_MS;
}

static void check_sight(int id)
{
    if (coop.ticks % 5 || (unsigned)id != 2 + coop.ticks / 5 % (NX_NET_PEERS_MAX - 1))
        return;
    for (unsigned k = 0; k < (unsigned)extent; ++k) {
        unsigned i = (sight_cursor[id] + k) % (unsigned)extent;
        beast *b = &herd[i];
        if (!b->used || !(b->met & (1u << (id - 1))) || b->target == id || b->over || b->now.asleep ||
            coop.ticks - b->checked[id] < 120 || coop_apart(b->now.pos, people[id].pos) <= 600 * 600 || !owes(b, id))
            continue;
        int blocked = coop_sight(people[id].pos, b->now.pos) == 0;
        for (int j = 2; j <= NX_NET_PEERS_MAX; ++j) {
            if (j != id && (!people[j].ready || coop_apart(people[j].pos, people[id].pos) > 160 * 160))
                continue;
            uint32_t other = 1u << (j - 1);
            sight_cursor[j] = i + 1;
            b->checked[j] = coop.ticks;
            if (blocked)
                b->blocked |= other;
            else
                b->blocked &= ~other;
        }
        break;
    }
}

static void share_with(int id)
{
    if (!extent)
        return;
    size_t max = FULL;
    int crowd = coop.count > 4;
    if (crowd) {
        unsigned budget = nx_net_budget(coop.net, id);
        double elapsed = fmax(0, coop.now - updated[id]);
        updated[id] = coop.now;
        credit[id] = fmin(FULL, credit[id] + elapsed * budget * 0.00038);
        if (credit[id] < 130 || (coop.ticks + (unsigned)id) % 2)
            return;
        max = nx_net_payload(coop.net, id);
        if (max < 80)
            return;
        if (max > (size_t)credit[id])
            max = (size_t)credit[id];
    }
    uint8_t room[FULL];
    coop_head head = head_now(id);
    size_t used, more;
    uint32_t bit = 1u << (id - 1);
    unsigned from = cursor[id];
    parcel *p = &parcels[id][numbers[id] % PARCELS];
    head.number = numbers[id];
    *p = (parcel){.turn = turn, .number = head.number};
    used = nxc_put_head(room, sizeof room, &head);
    if (crowd)
        check_sight(id);
    for (unsigned k = 0; k < (unsigned)extent; ++k) {
        unsigned i = (from + k) % (unsigned)extent;
        beast *b = &herd[i];
        coop_beat_state r;
        if (!b->used || !(b->met & bit))
            continue;
        unsigned has = owes(b, id);
        if (crowd && !has)
            continue;
        if (coop.now - b->sent[id] < pause_for(b, id, has))
            continue;
        describe(b, (int)i, has, &r);
        if (p->n == PARTS || !(more = nxc_put_beat(room, max, used, &r))) {
            cursor[id] = i;
            break;
        }
        used = more;
        p->part[p->n].id = (uint16_t)i;
        p->part[p->n].generation = b->turnover;
        p->part[p->n++].has = (uint8_t)(r.has | 1u << BEAT_PLACE);
    }
    if (p->n && coop_mail(id, BEASTS, room, used)) {
        for (int k = 0; k < p->n; ++k)
            herd[p->part[k].id].sent[id] = coop.now;
        if (crowd)
            credit[id] -= (double)used;
        ++numbers[id];
    } else {
        cursor[id] = from;
        p->n = 0;
    }
}

void coop_heard(int from, const nx_net_value *v)
{
    uint64_t bits = (uint64_t)v[0].num << 1 | 1;
    if ((unsigned)v[1].num != people[from].load)
        return;
    uint16_t number = (uint16_t)v[2].num;
    for (; (unsigned)v[3].num == coop.round && bits; bits >>= 1, --number) {
        parcel *p = &parcels[from][number % PARCELS];
        if (!(bits & 1) || p->number != number)
            continue;
        for (int k = 0; k < p->n; ++k)
            for (int g = 0; g <= BEAT_PLACE; ++g) {
                unsigned *known = &herd[p->part[k].id].known[from][g];
                if (p->part[k].generation == herd[p->part[k].id].turnover && p->part[k].has >> g & 1 && *known < p->turn)
                    *known = p->turn;
            }
        p->n = 0;
    }
}

static void share_acts(int id)
{
    uint32_t bit = 1u << (id - 1);
    if (!(performing & bit))
        return;
    uint8_t room[FULL];
    coop_head head = head_now(id);
    size_t used = nxc_put_head(room, sizeof room, &head), more;
    int fresh = coop.ticks % 2 == 0, n = 0;
    doing *picked[ACTS];
    for (unsigned k = 0; k < ACTS && !fresh; ++k)
        fresh = acts[k].left[id] >= (coop.count > 4 ? 2 : KEEP);
    for (unsigned k = 0; k < ACTS && fresh; ++k) {
        doing *d = &acts[(next_act + k) % ACTS];
        if (!d->left[id])
            continue;
        if (coop.now - d->at > 700) {
            d->left[id] = 0;
            continue;
        }
        if (!(more = nxc_put_act(room, sizeof room, used, &d->a)))
            break;
        used = more;
        picked[n++] = d;
    }
    if (fresh && !n)
        performing &= ~bit;
    if (n && coop_mail(id, ACTS_NOW, room, used))
        while (n)
            --picked[--n]->left[id];
}

static void share_ends(int id)
{
    uint8_t room[FULL];
    coop_head head = head_now(id);
    size_t used = nxc_put_head(room, sizeof room, &head), more;
    uint32_t bit = 1u << (id - 1);
    static int picked[HERD];
    int n = 0;
    for (int i = 0; i < extent; ++i) {
        beast *b = &herd[i];
        if (!b->used || !(b->tell & bit))
            continue;
        coop_end e = {(uint16_t)i, b->turnover, (uint8_t)(b->over | b->calls), b->by, coop_stamp(b->over_at)};
        if (!(more = nxc_put_end(room, sizeof room, used, &e)))
            break;
        used = more;
        picked[n++] = i;
    }
    if (!n)
        endings &= ~bit;
    if (n && coop_mail(id, GONE, room, used))
        while (n)
            herd[picked[--n]].tell &= ~bit;
    if (ntouches[id]) {
        used = nxc_put_head(room, sizeof room, &head);
        for (int i = 0; i < ntouches[id]; ++i)
            used = nxc_put_touch(room, sizeof room, used, &touches[id][i]);
        if (coop_mail(id, TOUCH, room, used))
            ntouches[id] = 0;
    }
}

static int introduce(int id)
{
    uint8_t room[FULL];
    coop_head head = head_now(id);
    size_t used = nxc_put_head(room, sizeof room, &head), more;
    uint32_t bit = 1u << (id - 1);
    static int picked[HERD];
    int n = 0;
    for (int i = 0; i < extent; ++i) {
        const beast *b = &herd[i];
        coop_meeting m = {.id = (uint16_t)i, .turnover = b->turnover, .over = b->over, .reference = b->reference};
        if (!b->used || (b->late && gone(b)) || (b->met & bit) ||
            (!coop_exact(id) && (b->reference < COOP_BIRTH || (!placements.valid && !b->late))))
            continue;
        strcpy(m.kind, b->kind);
        memcpy(m.pos, b->now.pos, sizeof m.pos);
        m.turn = b->now.turn;
        m.hp_max = b->look.hp_max;
        m.scale = b->look.scale;
        memcpy(m.tint, b->look.tint, sizeof m.tint);
        if (!(more = nxc_put_meet(room, sizeof room, used, &m)))
            break;
        used = more;
        picked[n++] = i;
    }
    if (!n) {
        if (coop_exact(id))
            introductions &= ~bit;
        return 0;
    }
    if (coop_mail(id, MEET, room, used))
        while (n) {
            beast *b = &herd[picked[--n]];
            b->met |= bit;
            memset(b->known[id], 0, sizeof b->known[id]);
            b->sent[id] = 0;
        }
    return 1;
}

int coop_introduce_beasts(int id)
{
    return !scanned || ((introductions & (1u << (id - 1))) && introduce(id));
}

static void do_act(coop_act *a, int i, const float at[3], int times, int except)
{
    doing *d = &acts[next_act++ % ACTS];
    int here = 0;
    a->id = (uint16_t)i;
    a->turnover = herd[i].turnover;
    a->number = act_number++;
    a->stamp = coop_stamp(coop.now);
    d->a = *a;
    d->at = coop.now;
    if (coop.count > 4 && times > 1)
        --times;
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id) {
        d->left[id] = (uint8_t)(id != except && (herd[i].met >> (id - 1) & 1) &&
                                        (a->what == ACT_SHOT ||
                                         coop_apart(people[id].pos, at) < HEARING * (float)HEARING)
                                    ? times : 0);
        if (d->left[id])
            performing |= 1u << (id - 1);
        here |= d->left[id];
    }
    if (!here)
        --next_act;
}

static void on_born(nx_game_ent ent)
{
    if (scanned && nbirths < BIRTHS)
        births[nbirths++] = ent;
}

static float strength(float damage, uint32_t who)
{
    if (guests <= 3 || damage <= 0.11f || !who || !coop_person_of(who))
        return damage;
    return damage / sqrtf((float)(guests + 1) * 0.25f);
}

static int on_hurt(nx_game_ent ent, float damage, uint32_t who, int part)
{
    int i = scanned ? number_of(ent) : -1;
    coop_act a = {.what = ACT_BLOOD, .damage = fminf(damage, 1000)};
    (void)part;
    if (coop_replaying())
        return 1;
    if (damage > 0 && who && who == nx_body_showing())
        return 1;
    if (i >= 0 && damage > 1)
        do_act(&a, i, herd[i].now.pos, 2, hitter);
    return 0;
}

static int on_kill(nx_game_ent ent, int blown)
{
    int i = scanned ? number_of(ent) : -1;
    if (i >= 0 && !gone(&herd[i])) {
        nx_pose p;
        if (!herd[i].over && herd[i].sends > 0 && nx_engine_pose(ent, &p) && p.hp <= 0) {
            coop_break_receivers(herd[i].sends);
            herd[i].calls = END_CALLS;
        }
        finish(&herd[i], blown ? NX_BEAST_BLOWN : NX_BEAST_BURST);
    }
    return 0;
}

static int on_shot(const nx_shot *s)
{
    coop_act a = {.what = ACT_SHOT, .damage = s->damage, .life = s->life, .special = s->special};
    for (int i = 0; scanned && i < HERD; ++i)
        if (herd[i].used && herd[i].ent.index == s->owner) {
            strcpy(a.name, s->kind);
            a.target = (uint8_t)(s->target <= INT32_MAX ? coop_person_of(s->target) : 0);
            a.pellet = (uint8_t)(s->pellet > 0 && s->pellet < 16 ? s->pellet : 0);
            memcpy(a.pos, s->pos, sizeof a.pos);
            memcpy(a.speed, s->speed, sizeof a.speed);
            memcpy(a.rotation, s->rotation, sizeof a.rotation);
            do_act(&a, i, s->pos, KEEP, 0);
            ++tally.shots;
            break;
        }
    return 0;
}

static int voice(const beast *b)
{
    nx_pose p;
    return !b->over && nx_engine_pose(b->ent, &p) && p.hp > 0;
}

static void on_sound(nx_game_ent ent, const char *name, const float pos[3], float volume)
{
    coop_act a = {.what = ACT_SOUND, .special = volume};
    int found = ent.gen ? number_of(ent) : -1;
    nx_pose p;
    if (!scanned)
        return;
    for (int i = 0; i < HERD && found < 0; ++i)
        if (herd[i].used && !herd[i].over && !memcmp(herd[i].now.place, pos, 3 * sizeof *pos))
            found = i;
    for (int i = 0; i < HERD && found < 0; ++i)
        if (herd[i].used && !herd[i].over && coop_apart(herd[i].now.place, pos) < 64 * 64 &&
            nx_engine_pose(herd[i].ent, &p) && !memcmp(p.place, pos, sizeof p.place))
            found = i;
    if (found < 0 || !voice(&herd[found]))
        return;
    snprintf(a.name, sizeof a.name, "%s", name);
    do_act(&a, found, pos, 2, ent.gen ? hitter : 0);
}

void coop_strike(int from, const uint8_t *data, size_t len)
{
    static coop_hit hits[96];
    coop_head head;
    int n = nxc_take_hits(data, len, &head, hits, NX_COUNT(hits));
    if (n <= 0 || head.load != people[from].load || head.round != coop.round || (head.number && (head.round != coop.round || !(people[from].flags & PRESENT) ||
                                   !coop_blast_ok(from, head.number))))
        return;
    for (int k = 0; k < n; ++k) {
        const coop_hit *h = &hits[k];
        beast *b = &herd[h->id];
        coop_act a = {.what = ACT_BLOOD, .damage = fminf(h->damage, 1000)};
        if (!(people[from].flags & PRESENT) || head.round != coop.round || !b->used || gone(b) ||
            b->turnover != h->turnover || !(b->met & (1u << (from - 1)))) {
            ++tally.refused;
            continue;
        }
        ++tally.hits;
        nx_pose p;
        if (!b->over && nx_engine_pose(b->ent, &p))
            fell(b, &p);
        hitter = from;
        if (h->damage > 1)
            do_act(&a, h->id, b->now.pos, 2, from);
        uint32_t who = coop_person_ent(from);
        nx_engine_beast_hurt(b->ent, strength(h->damage, who), who, h->part);
        if (!b->over && nx_engine_pose(b->ent, &p))
            fell(b, &p);
        hitter = 0;
    }
}

static int by_friend;

static coop_touch *touch_for(int id)
{
    if (coop_prop_blast(-1) || coop_replaying())
        return NULL;
    if (!nx_net_is_host(coop.net) || id < 1 || id > NX_NET_PEERS_MAX || id == coop_me() || !coop_here(id) ||
        ntouches[id] == TOUCHES)
        return NULL;
    coop_touch *t = &touches[id][ntouches[id]++];
    *t = (coop_touch){.id = NOBODY};
    return t;
}

void coop_touched(int id, float damage, uint32_t by)
{
    by_friend = coop_person_of(by);
    coop_touch *t = isfinite(damage) && damage > 0 && !by_friend ? touch_for(id) : NULL;
    if (!t)
        return;
    t->damage = fminf(damage, 10000);
    for (int i = 0; i < HERD; ++i)
        if (herd[i].used && herd[i].ent.index == by) {
            if (!coop_exact(id) && !(herd[i].met >> (id - 1) & 1)) {
                --ntouches[id];
                by_friend = 1;
                return;
            }
            t->id = (uint16_t)i;
        }
}

void coop_pushed(int id, float x, float y, float z)
{
    coop_touch *t = isfinite(x) && isfinite(y) && isfinite(z) && !by_friend ? touch_for(id) : NULL;
    by_friend = 0;
    if (t)
        memcpy(t->push, (const float[3]){x, y, z}, sizeof t->push);
}

void coop_share_beasts(void)
{
    static const nx_beast_watch host = {
        .born = on_born, .hurt = on_hurt, .strength = strength, .kill = on_kill, .shot = on_shot, .sound = on_sound};
    static nx_game_ent all[HERD + NX_NET_PEERS_MAX - 1];
    guests = 0;
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
        guests += id != NX_NET_HOST_ID && coop_here(id) && !(people[id].flags & QUEUED);
    if (!scanned) {
        size_t n = nx_engine_beasts(all, NX_COUNT(all));
        nx_engine_beast_watch(&host);
        tally = (coop_tally){.since = coop.now, .host = 1};
        scanned = 1;
        for (size_t i = 0; i < n; ++i)
            meet_beast(all[i], 0);
    }
    while (nbirths)
        meet_beast(births[--nbirths], 1);
    coop_watch_line();
    nx_actor player = {0};
    if (extent && !coop_local_player(&player))
        player = (nx_actor){0};
    for (int i = 0; i < extent; ++i)
        if (herd[i].used) {
            beast *b = &herd[i];
            if (coop.count > 4 && !b->over && b->now.asleep && (coop.ticks + (unsigned)i) % 4)
                continue;
            look_at(b, i, &player);
            b->target = (uint8_t)target_of(b->now.target, &player);
        }
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id) {
        if (id == coop_me())
            continue;
        if (!coop_here(id) || people[id].proof < 2) {
            if (people[id].spoke)
                forget_acts(id);
            continue;
        }
        if (ntouches[id] || (endings & (1u << (id - 1))))
            share_ends(id);
        share_acts(id);
        if (nx_net_spare(coop.net, coop.wire, id, ROOM_FOR_USES))
            share_with(id);
    }
    ++turn;
}
