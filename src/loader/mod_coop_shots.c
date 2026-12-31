#include "mod_coop_beasts.h"
#include "mod_body.h"

enum { WAITING = 64, TWICE = 2, LATE_MS = 600, SOON_MS = 1500, FAR = 1024, STEP_MOST = 60, LIT = 3 };
enum { FAR_FIRE = 8192, MOST_OF_ONE = 160, MOST_OF_ALL = 480, MOST_OF_BEASTS = 256, EVERYBODY = NX_NET_PEERS_MAX + 1 };

typedef struct {
    coop_fired f;
    double at;
    uint8_t copies[NX_NET_PEERS_MAX + 1];
} shot;
typedef struct {
    shot s[WAITING];
    int n;
} line;

static line telling, coming;

typedef struct {
    uint64_t at, checked;
    uint8_t data[COOP_PERSON_BYTES + COOP_RIDING_BYTES];
    int blocked;
} update;

typedef struct {
    update last[NX_NET_PEERS_MAX + 1];
    unsigned cursor;
} audience;

static audience watchers[NX_NET_PEERS_MAX + 1];
static unsigned counted;
static struct {
    unsigned seq;
    uint64_t heard, seen, sounded[NX_SHOTS + 1];
} from_whom[NX_NET_PEERS_MAX + 1];
static struct {
    nx_game_ent ent;
    int who, weight;
} living[2 * (MOST_OF_ALL + MOST_OF_BEASTS)];
static size_t nliving;
static int load[EVERYBODY + 1];
static struct {
    double left, at;
} purse[EVERYBODY + 1];

static const struct {
    const char *name, *many;
    unsigned rest;
} sounds[NX_SHOTS + 1] = {
    [NX_SHOT_PLASMA] = {"pistol_7x", NULL, 0},      [NX_SHOT_SHELL] = {"mini_fire", "shot_single", 0},
    [NX_SHOT_GRENADE] = {"launcher", NULL, 0},      [NX_SHOT_ROCKET] = {"launcher", NULL, 0},
    [NX_SHOT_FLAME] = {"flame_loop", NULL, 3500},   [NX_SHOT_FIREBOMB] = {"launcher", NULL, 0},
    [NX_SHOT_FLOW] = {"minibloop_fire", NULL, 300}, [NX_SHOT_BOLT] = {"bloop_alt", NULL, 0},
    [NX_SHOT_TOOL] = {"tool_throw", NULL, 0},       [NX_SHOT_SWING] = {"swing", NULL, 0},
};

static const struct {
    float slowest;
    int weight;
} fair[NX_SHOTS + 1] = {
    [NX_SHOT_PLASMA] = {18, 3}, [NX_SHOT_SHELL] = {150, 1},   [NX_SHOT_GRENADE] = {10, 8}, [NX_SHOT_ROCKET] = {22, 8},
    [NX_SHOT_FLAME] = {19, 1},  [NX_SHOT_FIREBOMB] = {22, 8}, [NX_SHOT_FLOW] = {40, 1},    [NX_SHOT_BOLT] = {64, 16},
    [NX_SHOT_TOOL] = {32, 1},   [NX_SHOT_SWING] = {15, 1},    [NX_SHOT_FIRE] = {1, 16},
};

static double slowest(int kind)
{
    static const char *const speed[NX_SHOTS + 1][3] = {
        [NX_SHOT_PLASMA] = {"gun_pistol.speed", "gun_pistol.first_speed"},
        [NX_SHOT_SHELL] = {"gun_shotgun.speed", "gun_subgun.speed", "gun_subgun.aim_speed"},
        [NX_SHOT_GRENADE] = {"gun_launcher.speed"},
        [NX_SHOT_ROCKET] = {"gun_launcher.rocket_speed"},
        [NX_SHOT_FLAME] = {"gun_flame.speed"},
        [NX_SHOT_FIREBOMB] = {"gun_flame.bomb_speed"},
        [NX_SHOT_FLOW] = {"gun_bloop.speed"},
        [NX_SHOT_BOLT] = {"gun_bloop.big_speed"},
        [NX_SHOT_TOOL] = {"gun_tool.throw_speed"},
        [NX_SHOT_SWING] = {"gun_tool.reach"},
    };
    double ratio = 1;
    for (size_t i = 0; i < NX_COUNT(speed[kind]) && speed[kind][i]; ++i)
        ratio = fmin(ratio, nx_gamedata_ratio(speed[kind][i]));
    return fair[kind].slowest * ratio;
}

static int most_of(int who) { return who == EVERYBODY ? MOST_OF_ALL : who ? MOST_OF_ONE : MOST_OF_BEASTS; }

static int pay(int who, int weight)
{
    double most = who ? most_of(who) : 4 * MOST_OF_BEASTS, left = fmin(most, purse[who].left + (coop.now - purse[who].at) * most / 1000);
    purse[who].at = coop.now;
    purse[who].left = left < weight ? left : left - weight;
    return left >= weight;
}

int coop_shot_paid(int who, int weight)
{
    int paid = pay(who, weight) && (!who || pay(EVERYBODY, weight));
    tally.shed += !paid;
    return paid;
}

static void take_away(nx_game_ent ent)
{
    nx_actor a;
    if (nx_engine_actor(ent, &a))
        nx_engine_actor_set(&a, NX_ACTOR_REMOVE);
}

static void thin_out(void)
{
    size_t kept = 0;
    memset(load, 0, sizeof load);
    for (size_t i = nliving; i-- > 0;) {
        int who = living[i].who, all = who ? EVERYBODY : 0, weight = living[i].weight;
        int full = load[who] + weight > most_of(who) || load[all] + weight > most_of(all);
        if (nx.api.ent_gen(nx.api.ctx, living[i].ent.index) == living[i].ent.gen && !full) {
            load[who] += weight;
            load[all] += who ? weight : 0;
            continue;
        }
        if (full) {
            take_away(living[i].ent);
            ++tally.shed;
        }
        living[i].weight = 0;
    }
    for (size_t i = 0; i < nliving; ++i)
        if (living[i].weight)
            living[kept++] = living[i];
    nliving = kept;
}

void coop_shot_lives(int who, int weight, nx_game_ent ent)
{
    if (!ent.gen)
        return;
    if (4 * load[who] > 5 * most_of(who) || 4 * load[EVERYBODY] > 5 * MOST_OF_ALL)
        thin_out();
    living[nliving].ent = ent;
    living[nliving].who = who;
    living[nliving++].weight = weight;
    load[who] += weight;
    load[EVERYBODY] += who ? weight : 0;
}

static shot *join(line *l, const shot *s)
{
    if (l->n == WAITING)
        memmove(l->s, l->s + 1, (size_t)--l->n * sizeof *l->s);
    l->s[l->n] = *s;
    return &l->s[l->n++];
}

void coop_fired_shot(const nx_body_shot *b)
{
    shot *s = telling.n ? &telling.s[telling.n - 1] : NULL;
    float speed = sqrtf(b->speed[0] * b->speed[0] + b->speed[1] * b->speed[1] + b->speed[2] * b->speed[2]);
    if (coop_queued() || b->kind < 0 || b->kind >= NX_SHOTS || b->kind == NX_SHOT_CHARGE || !coop.joined || !(speed > 0 && speed < 1000))
        return;
    if (!s || s->f.id != coop_me() || s->f.kind != b->kind || s->at < coop.now || s->f.n == COOP_PELLETS ||
        coop_apart(s->f.pos, b->pos) > 1) {
        shot first = {.f = {.id = coop_me(), .kind = b->kind, .seq = ++counted & 255, .speed = speed},
                      .at = coop.now};
        memcpy(first.f.pos, b->pos, sizeof first.f.pos);
        s = join(&telling, &first);
    }
    s->f.way[s->f.n][0] = atan2f(b->speed[0], b->speed[2]);
    s->f.way[s->f.n++][1] = asinf(fmaxf(-1, fminf(1, b->speed[1] / speed)));
    coop_break_shot(&s->f);
}

static void forget_shots(line *l, int id)
{
    int kept = 0;
    for (int i = 0; i < l->n; ++i)
        if (l->s[i].f.id != id)
            l->s[kept++] = l->s[i];
    l->n = kept;
}

void coop_shots_left(int id)
{
    memset(&watchers[id], 0, sizeof watchers[id]);
    for (int i = 1; i <= NX_NET_PEERS_MAX; ++i)
        watchers[i].last[id].at = 0;
    coop_charges_left(id);
    forget_shots(&telling, id);
    for (int i = 0; i < telling.n; ++i)
        telling.s[i].copies[id] = TWICE;
    forget_shots(&coming, id);
    memset(&from_whom[id], 0, sizeof from_whom[id]);
    for (size_t i = 0; i < nliving; ++i)
        if (living[i].who == id)
            take_away(living[i].ent);
}

static int send_to(int id, uint8_t *out, size_t len, size_t room)
{
    uint8_t *count = out + len++;
    shot *picked[WAITING];
    *count = 0;
    for (int i = 0; i < telling.n; ++i) {
        shot *s = &telling.s[i];
        if (s->f.id == id || s->copies[id] == TWICE || coop.now - s->at >= LATE_MS)
            continue;
        if (len + COOP_FIRED_BYTES + 4 * (size_t)s->f.n > room)
            break;
        s->f.age = (unsigned)fmax(0, coop.now - s->at);
        len += coop_tell_fired(out + len, &s->f);
        picked[(*count)++] = s;
    }
    if (!out[2] && !*count)
        return 0;
    nx_net_value v = {.str = (const char *)out, .len = len};
    if (!nx_net_send(coop.net, coop.wire, id, PEOPLE, &v, 1))
        return 0;
    for (int i = 0; i < *count; ++i)
        ++picked[i]->copies[id];
    return 1;
}

typedef struct {
    const uint8_t *data;
    size_t len;
    float pos[3];
    unsigned flags;
} pose;

static void relay(int to, const uint8_t *source, const pose *all, int check)
{
    audience *viewer = &watchers[to];
    uint8_t out[COOP_MESSAGE] = {source[0], source[1], 0};
    unsigned budget = nx_net_budget(coop.net, to);
    size_t len = 3, limit = budget / 80, room = budget / 58;
    uint64_t now = nx_net_now_ms();
    int loading = all[NX_NET_HOST_ID].data && !all[NX_NET_HOST_ID].flags;
    size_t minimum = loading ? len + COOP_AWAY_BYTES + 2 * (COOP_PERSON_BYTES + COOP_RIDING_BYTES) : 76;
    unsigned first = viewer->cursor, next = first, picked = 0;
    int checked = !check;
    if (limit < minimum)
        limit = minimum;
    if (room < limit + COOP_FIRED_BYTES + 4 * COOP_PELLETS + 1)
        room = limit + COOP_FIRED_BYTES + 4 * COOP_PELLETS + 1;
    if (room > sizeof out)
        room = sizeof out;
    if (limit >= room)
        limit = room - 1;
    if (loading) {
        memcpy(out + len, all[NX_NET_HOST_ID].data, COOP_AWAY_BYTES);
        len += COOP_AWAY_BYTES;
        ++out[2];
        picked = 1u << NX_NET_HOST_ID;
    }
    for (int pass = 0; pass < 3; ++pass) {
        for (unsigned i = 0; i < NX_NET_PEERS_MAX; ++i) {
            int id = (int)((first + i) % NX_NET_PEERS_MAX) + 1;
            const pose *p = &all[id];
            update *u = &viewer->last[id];
            if (id == to || !p->data || (picked >> id & 1) || len + p->len > limit)
                continue;
            uint64_t age = now - u->at;
            int urgent = !u->at || age >= 420 ||
                         memcmp(u->data + 4, p->data + 4, 4) || ((p->flags ^ u->data[2]) & (PRESENT | ALIVE | FINISHED)) ||
                         ((p->flags ^ ((unsigned)u->data[3] << 8)) & QUEUED);
            if (!urgent && !memcmp(u->data + 2, p->data + 2, p->len - 2))
                continue;
            float d = coop_apart(people[to].pos, p->pos);
            if (!pass && !checked && !urgent && d > 600 * 600 && now - u->checked >= 500 && (p->flags & PRESENT)) {
                u->blocked = coop_sight(people[to].pos, p->pos) == 0;
                u->checked = now;
                checked = 1;
            }
            if (now - u->checked > 4000)
                u->blocked = 0;
            int far = d > 2400 * 2400 || (d > 600 * 600 && u->blocked);
            if (pass != (urgent ? 0 : far ? 2 : 1) || (!urgent && far && age < (u->blocked ? 300u : 132u)))
                continue;
            memcpy(out + len, p->data, p->len);
            len += p->len;
            ++out[2];
            picked |= 1u << id;
            next = (unsigned)id % NX_NET_PEERS_MAX;
        }
    }
    if (send_to(to, out, len, room)) {
        viewer->cursor = next;
        for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
            if (picked >> id & 1) {
                viewer->last[id].at = now;
                memcpy(viewer->last[id].data, all[id].data, all[id].len);
            }
    }
}

void coop_send_people(uint8_t *out, size_t len, const nx_net_peer *peers, int n)
{
    int host = nx_net_is_host(coop.net);
    nx_net_peer owner = {.id = NX_NET_HOST_ID};
    if (!host) {
        peers = &owner;
        n = 1;
    }
    if (n > 4) {
        pose all[NX_NET_PEERS_MAX + 1] = {0};
        for (size_t at = 3; at < len;) {
            pose *p = &all[out[at]];
            p->data = out + at;
            p->flags = out[at + 2] | (unsigned)out[at + 3] << 8;
            p->len = !(p->flags & PRESENT) ? COOP_AWAY_BYTES : COOP_PERSON_BYTES + ((p->flags & RIDING) ? COOP_RIDING_BYTES : 0);
            if (p->flags & PRESENT)
                memcpy(p->pos, out + at + 8, sizeof p->pos);
            at += p->len;
        }
        static unsigned viewer;
        static uint64_t next_check;
        uint64_t now = nx_net_now_ms();
        int check = 0;
        if (now >= next_check) {
            do {
                check = peers[viewer++ % (unsigned)n].id;
            } while (check == NX_NET_HOST_ID);
            next_check = now + 80;
        }
        for (int j = 0; j < n; ++j)
            if (peers[j].id != coop_me())
                relay(peers[j].id, out, all, peers[j].id == check);
    } else if (!telling.n) {
        send_to(host ? NX_NET_TO_ALL : NX_NET_HOST_ID, out, len, COOP_MESSAGE);
        return;
    } else {
        for (int j = 0; j < n; ++j)
            if (peers[j].id != coop_me())
                send_to(peers[j].id, out, len, COOP_MESSAGE);
    }
    int kept = 0;
    for (int i = 0; i < telling.n; ++i) {
        const shot *s = &telling.s[i];
        if (coop.now - s->at >= LATE_MS)
            continue;
        for (int j = 0; j < n; ++j) {
            int id = peers[j].id;
            if (id != coop_me() && id != s->f.id && s->copies[id] < TWICE) {
                telling.s[kept++] = *s;
                break;
            }
        }
    }
    telling.n = kept;
}

void coop_hear_shots(int from, const uint8_t *in, size_t len, double sent)
{
    int host = nx_net_is_host(coop.net);
    uint64_t now = nx_net_now_ms();
    size_t at = 1, took;
    for (int i = 0; len && i < in[0]; ++i, at += took) {
        shot s = {0};
        if (!(took = coop_told_fired(in + at, len - at, &s.f)))
            return;
        int id = s.f.id = host ? from : s.f.id;
        if (id == coop_me() || !people[id].spoke || (people[id].flags & QUEUED) || s.f.kind == NX_SHOT_CHARGE || s.f.kind >= NX_SHOTS)
            continue;
        unsigned ahead = (uint8_t)(s.f.seq - from_whom[id].seq);
        int current = from_whom[id].seen && now - from_whom[id].heard < SOON_MS;
        int late = current && (!ahead || ahead >= 128);
        if (late) {
            unsigned ago = (uint8_t)(from_whom[id].seq - s.f.seq);
            if (!host || ago >= 64 || (from_whom[id].seen >> ago & 1))
                continue;
            from_whom[id].seen |= UINT64_C(1) << ago;
        } else {
            from_whom[id].seen = 1 | (current && ahead < 64 ? from_whom[id].seen << ahead : 0);
            from_whom[id].seq = s.f.seq;
            from_whom[id].heard = now;
        }
        int slow = s.f.speed < slowest(s.f.kind);
        tally.shed += slow;
        int weight = fair[s.f.kind].weight * s.f.n;
        if (slow || !pay(id, weight)) {
            tally.shed += !slow;
            continue;
        }
        if (host && coop_apart(s.f.pos, people[id].pos) < FAR * FAR)
            coop_break_shot(&s.f);
        if (!pay(EVERYBODY, weight)) {
            ++tally.shed;
            continue;
        }
        s.at = sent - s.f.age;
        if (!late)
            join(&coming, &s);
        if (host) {
            if (late)
                continue;
            s.at = coop_clock_mine(&people[id].clock, s.at);
            join(&telling, &s);
        }
    }
}

static int fire(const coop_fired *f, int most)
{
    person *p = &people[f->id];
    uint64_t now = nx_net_now_ms(), *last = &from_whom[f->id].sounded[f->kind];
    int n = f->n < most ? f->n : most;
    float far = f->kind == NX_SHOT_FIRE ? FAR_FIRE : FAR;
    if (coop_apart(f->pos, p->shown) > far * far)
        return 0;
    if (sounds[f->kind].name && sounds[f->kind].rest <= now - *last) {
        *last = now;
        nx_body_sound(f->n > 1 && sounds[f->kind].many ? sounds[f->kind].many : sounds[f->kind].name, f->pos, 1);
    }
    if (f->kind < NX_SHOT_TOOL)
        p->flash = LIT;
    else if (f->kind <= NX_SHOT_SWING)
        p->stroke = STROKE;
    for (int i = 0; i < n && f->kind != NX_SHOT_SWING; ++i) {
        float yaw = f->way[i][0], tilt = f->way[i][1], flat = f->speed * cosf(tilt);
        nx_body_shot b = {.kind = f->kind, .speed = {flat * sinf(yaw), f->speed * sinf(tilt), flat * cosf(yaw)}};
        memcpy(b.pos, f->pos, sizeof b.pos);
        nx_game_ent made;
        if (!nx_body_shoot(f->id, &b, &made))
            continue;
        coop_shot_lives(f->id, fair[f->kind].weight, made);
    }
    return n;
}

void coop_show_shots(void)
{
    int kept = 0, most = STEP_MOST;
    coop_charges_frame();
    for (int i = 0; i < coming.n; ++i) {
        const shot *s = &coming.s[i];
        double late = coop_show_time(s->f.id) - s->at;
        if (late > -SOON_MS && late < LATE_MS && (late < 0 || s->f.n > most))
            coming.s[kept++] = *s;
        else if (late >= 0 && late < LATE_MS && coop_here(s->f.id) && people[s->f.id].body.gen)
            most -= fire(&s->f, most);
    }
    coming.n = kept;
}

void coop_shots_reset(void)
{
    memset(watchers, 0, sizeof watchers);
    telling.n = coming.n = 0;
    coop_charges_reset();
    nliving = 0;
    memset(purse, 0, sizeof purse);
    memset(load, 0, sizeof load);
}
