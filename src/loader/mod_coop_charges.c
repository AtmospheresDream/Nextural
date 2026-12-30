#include "mod_coop_beasts.h"
#include "mod_body.h"

enum { SHARE = 3 * COOP_CHARGES, RECORDS = SHARE * NX_NET_PEERS_MAX, FRAME = 6, FLASH = 12, SETTLE = 12 };

typedef struct {
    nx_game_ent ent;
    uint32_t incarnation, serial, ptr, step, order;
    uint32_t moved[NX_NET_PEERS_MAX + 1];
    float start[3], pos[3], speed[3];
    uint32_t audience, seen, stopped, done;
    uint8_t owner, resting, end, still, flash, active, hidden;
} charge;

static charge records[RECORDS];
static struct {
    uint32_t load, serial;
    unsigned restored;
} last[NX_NET_PEERS_MAX + 1];
static uint32_t serial, order;
static int occupied;
static unsigned cursor[NX_NET_PEERS_MAX + 1];

static unsigned bit(int id) { return 1u << (id - 1); }
static int local(const charge *c) { return c->owner == coop_me(); }

static unsigned listeners(int owner)
{
    if (!nx_net_is_host(coop.net))
        return owner == coop_me() ? bit(NX_NET_HOST_ID) : 0;
    unsigned mask = 0;
    for (int i = 2; i <= NX_NET_PEERS_MAX; ++i)
        if (i != owner && people[i].ready && (people[i].flags & PRESENT))
            mask |= bit(i);
    return mask;
}

static void event(charge *c, int op)
{
    if (coop_row_log)
        coop_row_log("charge", c->owner, c->incarnation, c->serial, op);
}

static charge *create(int owner, uint32_t incarnation, uint32_t number, const float *at, const float *speed, int active)
{
    charge *own = &records[(owner - 1) * SHARE], *c = NULL, *old = NULL;
    int live = 0;
    for (unsigned i = 0; i < SHARE; ++i) {
        if (own[i].hidden && !own[i].end) {
            if (!old || (int32_t)(own[i].order - old->order) < 0)
                old = &own[i];
        } else
            live += own[i].owner && !own[i].end;
        if (!own[i].owner && !c)
            c = &own[i];
    }
    if (!c)
        c = old;
    if (!c || live >= COOP_CHARGES)
        return NULL;
    occupied = 1;
    *c = (charge){.owner = (uint8_t)owner, .serial = number, .incarnation = incarnation,
                  .order = ++order, .active = (uint8_t)active, .audience = listeners(owner)};
    memcpy(c->start, at, 12);
    memcpy(c->pos, at, 12);
    memcpy(c->speed, speed, 12);
    event(c, active ? CHARGE_ACTIVE : CHARGE_NEW);
    if (!local(c)) {
        const person *p = &people[owner];
        c->hidden = p->load && (int32_t)(p->load - incarnation) > 0;
        if (!active && !c->hidden)
            nx_body_sound("tnt_throw", at, 1);
    }
    return c;
}

static uint16_t finish(charge *c, int op, const float *at)
{
    c->end = (uint8_t)op;
    if (c->ptr && c->ent.gen)
        for (unsigned i = 0; i < COOP_CHARGES; ++i)
            if (placements.charges[i] == c->ent.index)
                placements.charges[i] = 0;
    c->ptr = 0;
    c->audience |= c->seen;
    if (at != c->pos)
        memcpy(c->pos, at, 12);
    event(c, op);
    if (op != CHARGE_BLAST)
        return 0;
    if (!local(c))
        c->flash = FLASH;
    coop_fired shot = {.id = c->owner, .kind = NX_SHOT_BLAST, .seq = c->serial & 255, .n = 1, .speed = 1};
    memcpy(shot.pos, at, 12);
    coop_break_shot(&shot);
    return local(c) ? coop_prop_launch() : 0;
}

void coop_charge_start(uint32_t ptr, const float pos[3], const float speed[3])
{
    if (!coop.joined || !coop_me() || !placements.arm || !ptr || !placements.arm(ptr, NULL, NULL) || serial == UINT32_MAX)
        return;
    for (unsigned i = 0; i < RECORDS; ++i)
        if (records[i].ptr == ptr)
            finish(&records[i], CHARGE_CLEAR, records[i].pos);
    charge *c = create(coop_me(), coop.loads, ++serial, pos, speed, 0);
    if (c)
        c->ptr = ptr;
}

void coop_charge_bound(uint32_t ptr, nx_game_ent ent)
{
    for (unsigned i = 0; i < RECORDS; ++i)
        if (ptr && records[i].ptr == ptr) {
            records[i].ent = ent;
            for (unsigned j = 0; j < COOP_CHARGES; ++j)
                if (!placements.charges[j]) {
                    placements.charges[j] = ent.index;
                    return;
                }
        }
}

uint16_t coop_charge_result(uint32_t ptr, int how, const float pos[3])
{
    for (unsigned i = 0; ptr && i < RECORDS; ++i)
        if (records[i].ptr == ptr)
            return finish(&records[i], how, pos);
    return 0;
}

static int send_result(int to, const charge *c, int op)
{
    uint8_t b[COOP_HEADER + 34];
    int moving = op == CHARGE_MOVE;
    int size = coop_page_start(b, to, moving ? MAP_FLIGHT : MAP_GEAR);
    memcpy(b + 13, &coop.ticks, 4);
    uint8_t *d = b + size;
    d[0] = (uint8_t)op;
    d[1] = c->owner;
    memcpy(d + 2, &c->incarnation, 4);
    memcpy(d + 6, &c->serial, 4);
    memcpy(d + 10, op == CHARGE_NEW ? c->start : c->pos, 12);
    int start = op == CHARGE_NEW || op == CHARGE_ACTIVE;
    if (start)
        memcpy(d + 22, op == CHARGE_ACTIVE && c->resting ? (float[3]){0} : c->speed, 12);
    return coop_mail(to, moving ? PHASE : GEAR, b, (size_t)size + (start ? 34 : 22));
}

static void publish(int to, charge **live, unsigned count)
{
    unsigned mask = bit(to);
    if (!coop_here(to) || (to == NX_NET_HOST_ID ? !coop.ready_at : !people[to].ready))
        return;
    for (int budget = 0; budget < (to == NX_NET_HOST_ID ? 1 : 2); ++budget) {
        charge *first = NULL;
        int op = 0;
        for (unsigned i = 0; i < count; ++i) {
            charge *c = live[i];
            if ((c->hidden && !c->end) || c->owner == to || (to == NX_NET_HOST_ID && !local(c)) ||
                (c->end && (!(c->audience & mask) || (c->done & mask))))
                continue;
            int next = !(c->seen & mask) ? (!c->active && (c->audience & mask) ? CHARGE_NEW : CHARGE_ACTIVE)
                       : c->end ? c->end : c->resting && !(c->stopped & mask) ? CHARGE_SETTLE : 0;
            if (next && (!first || (int32_t)(c->order - first->order) < 0)) {
                first = c;
                op = next;
            }
        }
        if (!first)
            break;
        if ((to != NX_NET_HOST_ID && !nx_net_spare(coop.net, coop.wire, to, 50)) || !send_result(to, first, op))
            return;
        if (op == CHARGE_NEW || op == CHARGE_ACTIVE) {
            first->seen |= mask;
            first->moved[to] = coop.ticks;
        } else if (op == CHARGE_SETTLE)
            first->stopped |= mask;
        else
            first->done |= mask;
    }
    for (unsigned j = 0; j < count; ++j) {
        unsigned i = (cursor[to] + j) % count;
        charge *c = live[i];
        if (c->owner && !c->hidden && !c->end && !c->resting && (c->seen & mask) && coop.ticks - c->moved[to] >= FRAME) {
            if (send_result(to, c, CHARGE_MOVE)) {
                c->moved[to] = coop.ticks;
                cursor[to] = (i + 1) % count;
            }
            return;
        }
    }
}

void coop_charge_hear(const coop_page *p, const uint8_t *b)
{
    int op = b[0], owner = b[1], host = nx_net_is_host(coop.net);
    uint32_t incarnation, number;
    float pos[3], velocity[3];
    memcpy(&incarnation, b + 2, 4);
    memcpy(&number, b + 6, 4);
    memcpy(pos, b + 10, 12);
    if (op == CHARGE_NEW || op == CHARGE_ACTIVE) {
        memcpy(velocity, b + 22, 12);
        int same = last[owner].load == incarnation;
        if (same && number <= last[owner].serial)
            return;
        if (host) {
            const person *peer = &people[owner];
            double min = 14 * fmin(1, nx_gamedata_ratio("gun_remote.speed"));
            if (!coop_here(owner) || !(peer->flags & ALIVE) || (peer->flags & PAUSED) ||
                (op == CHARGE_ACTIVE ? !coop_exact(owner) || (same && last[owner].restored >= COOP_CHARGES)
                                     : coop_apart(pos, peer->pos) >= 1024 * 1024 ||
                                       coop_apart(velocity, (float[3]){0}) < min * min) ||
                !coop_shot_paid(owner, 9))
                return;
        }
        charge *c = create(owner, incarnation, number, pos, velocity, op == CHARGE_ACTIVE);
        if (c) {
            c->step = p->step;
            last[owner].restored = op == CHARGE_NEW ? COOP_CHARGES : same ? last[owner].restored + 1 : 1;
            last[owner].load = incarnation;
            last[owner].serial = number;
        }
        return;
    }
    for (unsigned i = 0; i < RECORDS; ++i) {
        charge *c = &records[i];
        if (c->owner != owner || c->incarnation != incarnation || c->serial != number || c->end)
            continue;
        if (op == CHARGE_MOVE && (c->resting || (int32_t)(p->step - c->step) <= 0))
            return;
        if (host && coop_apart(pos, c->pos) > 4096 * 4096 && op != CHARGE_CLEAR && op != CHARGE_RETURN)
            return;
        c->step = p->step;
        memcpy(c->pos, pos, 12);
        if (op == CHARGE_SETTLE) {
            if (!c->resting)
                event(c, op);
            c->resting = 1;
        } else if (op != CHARGE_MOVE)
            finish(c, op, pos);
        return;
    }
}

void coop_charge_draw(int who, void (*draw)(const float *, unsigned))
{
    if (who < 1 || who > NX_NET_PEERS_MAX)
        return;
    const charge *own = &records[(who - 1) * SHARE];
    for (unsigned i = 0; i < SHARE; ++i) {
        const charge *c = &own[i];
        if (c->owner == who && ((!c->hidden && !c->end) || c->flash))
            draw(c->pos, c->flash);
    }
}

void coop_charges_frame(void)
{
    static charge *live[RECORDS];
    if (!occupied)
        return;
    unsigned count = 0;
    int host = nx_net_is_host(coop.net);
    for (unsigned i = 0; i < RECORDS; ++i) {
        charge *c = &records[i];
        nx_actor a;
        if (!c->owner)
            continue;
        live[count++] = c;
        if (c->end) {
            if (c->flash == FLASH)
                nx_body_sound("launcher", c->pos, 1);
            if (c->flash)
                --c->flash;
            if (!c->flash && !(c->audience & ~c->done)) {
                memset(c, 0, sizeof *c);
                --count;
            }
        } else if (local(c)) {
            if (coop.down || !c->ent.gen || !nx_engine_actor(c->ent, &a) || strcmp(a.kind, "xRemote")) {
                finish(c, CHARGE_CLEAR, c->pos);
                continue;
            }
            if (!c->resting && coop_apart(a.pos, c->pos) < 0.001f) {
                if (++c->still == SETTLE) {
                    c->resting = 1;
                    event(c, CHARGE_SETTLE);
                }
            } else
                c->still = 0;
            memcpy(c->pos, a.pos, 12);
        }
    }
    occupied = count != 0;
    if (!occupied)
        return;
    for (int id = host ? 2 : 1; id <= (host ? NX_NET_PEERS_MAX : 1); ++id)
        publish(id, live, count);
}

static void forget_listener(charge *c, int id)
{
    uint32_t keep = ~bit(id);
    c->audience &= keep;
    c->seen &= keep;
    c->stopped &= keep;
    c->done &= keep;
}

void coop_charges_changed(int id, unsigned load, int down)
{
    int reload = nx_net_is_host(coop.net) && people[id].load && people[id].load != load;
    for (unsigned i = 0; i < RECORDS; ++i) {
        charge *c = &records[i];
        if (c->owner == id && !c->end && ((int32_t)(load - c->incarnation) > 0 || (down && load == c->incarnation)))
            c->hidden = 1;
        if (reload)
            forget_listener(c, id);
    }
}

void coop_charges_left(int id)
{
    for (unsigned i = 0; i < RECORDS; ++i) {
        charge *c = &records[i];
        if ((c->owner == id && !c->end) || (id == NX_NET_HOST_ID && !nx_net_is_host(coop.net)))
            memset(c, 0, sizeof *c);
        else
            forget_listener(c, id);
    }
    memset(&last[id], 0, sizeof last[id]);
}

void coop_charges_reset(void)
{
    occupied = 0;
    memset(records, 0, sizeof records);
    memset(last, 0, sizeof last);
    if (!placements.valid || !placements.arm || !coop_me())
        return;
    for (unsigned i = 0; i < COOP_CHARGES && serial != UINT32_MAX; ++i) {
        nx_game_ent ent = {.index = placements.charges[i]};
        nx_actor a;
        float speed[3];
        uint32_t ptr = ent.index ? placements.arm(0, &ent, speed) : 0;
        if (!ptr || !nx_engine_actor(ent, &a) || strcmp(a.kind, "xRemote"))
            continue;
        charge *c = create(coop_me(), coop.loads, ++serial, a.pos, speed, 1);
        if (c) {
            c->ptr = ptr;
            c->ent = ent;
        }
    }
}
