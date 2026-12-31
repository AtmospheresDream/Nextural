#include "mod_coop_state.h"
#include "mod_body.h"

enum { STANDS = 128, SHARE_MS = 32, SHARE_IDLE_MS = 100, RELAYED_MS = 40, FALLS = 24, FLASH = 7 };
enum { MOODS = AWAY | SILENT, TOLD = PRESENT | ALIVE | PAUSED | FINISHED | CROUCHED | IN_AIR | AIMING | KICKING | RIDING | PRESSING | QUEUED };
enum { PRESS_MS = 400, GLIDE_MOST = 200, SAY_AGAIN = 3 };
#define BODY "xFemBrute"
#define FAST 90.0f
static const float STANDING = 157, SITTING = 118, LYING = 34;

static uint64_t shared_at;
static int loading;
static float health;
static int health_step;
static unsigned hits, health_in;

uint32_t coop_mood(int id)
{
    const person *p = &people[id];
    int quiet = nx_net_now_ms() - p->spoke >= FRESH_MS;
    return !p->spoke || (quiet && (p->mood || (p->flags & PRESENT))) ? SILENT : p->mood;
}

static int making_body;

int nx_coop_making_body(void) { return making_body; }

int nx_coop_peer(void *ctx, nx_game_ent ent)
{
    int self = coop_me();
    nx_game_ent player;
    if (!self)
        return 0;
    if (nx.api.player_get && nx.api.player_get(ctx, &player) && coop_same_ent(player, ent))
        return self;
    return coop_is_body(ent);
}

int nx_coop_person(uint32_t ent, double *hp)
{
    for (int id = 1; ent && id <= NX_NET_PEERS_MAX; ++id)
        if (people[id].body.gen && people[id].body.index == ent) {
            if (hp)
                *hp = people[id].flags & ALIVE ? people[id].hp : 0;
            return id;
        }
    return 0;
}

size_t nx_coop_people(nx_game_ent *out, size_t cap)
{
    size_t n = 0;
    for (int id = 1; id <= NX_NET_PEERS_MAX && n < cap; ++id)
        if (people[id].body.gen && (people[id].flags & ALIVE))
            out[n++] = people[id].body;
    return n;
}

void coop_drop_body(person *p)
{
    nx_actor a;
    if (nx_engine_actor(p->body, &a))
        nx_engine_actor_set(&a, NX_ACTOR_REMOVE);
    p->body.gen = 0;
}

void nx_coop_people_out(void)
{
    nx_coop_rules(0);
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
        if (people[id].body.gen)
            coop_drop_body(&people[id]);
}

static int left_behind(const char *kind) { return !strcmp(kind, BODY); }

void nx_coop_clean_map(void)
{
    static nx_actor found[NX_NET_PEERS_MAX * 8];
    size_t n = nx_engine_actors(left_behind, 0, 1, found, NX_COUNT(found));
    for (size_t i = 0; i < n; ++i)
        if (found[i].hp == BODY_HP && found[i].hp > found[i].hp_max)
            nx_engine_actor_set(&found[i], NX_ACTOR_REMOVE);
}

static void hear(const coop_told *t, double at)
{
    person *p = &people[t->id];
    float place[COOP_PARTS] = {t->pos[0], t->pos[1], t->pos[2], t->yaw, t->pitch, 0};
    if (p->load && (int32_t)(t->load - p->load) < 0)
        return;
    if (p->ntold && t->load == p->load && coop_here(t->id)) {
        double last_at = p->told_at[p->ntold - 1];
        if (at < last_at || (at == last_at && (t->flags & PRESENT)))
            return;
    }
    if (!(t->flags & SILENT))
        p->spoke = nx_net_now_ms();
    p->mood = t->flags & MOODS;
    int down = (t->flags & AWAY) || ((p->flags & ALIVE) && !(t->flags & (ALIVE | SILENT)));
    if (down || (t->flags & PRESENT && p->load != t->load))
        coop_charges_changed(t->id, t->load, down);
    int uses_end = nx_net_is_host(coop.net) || t->id != NX_NET_HOST_ID;
    if (down && uses_end)
        coop_doors_left(t->id);
    if (!(t->flags & PRESENT)) {
        if (!(t->flags & SILENT))
            p->flags = 0;
        return;
    }
    int here = coop_here(t->id), again = !here || p->load != t->load;
    if (p->load != t->load || !(p->flags & PRESENT)) {
        p->ready = 0;
        p->confirm = 0;
        if (nx_net_is_host(coop.net))
            coop_rows_left(t->id);
        if (uses_end)
            coop_doors_left(t->id);
        coop_uses_restart(t->id);
        if (nx_net_is_host(coop.net))
            coop_break_left(t->id);
        coop_beasts_unmet(t->id);
    }
    if (again || ((p->flags ^ t->flags) & QUEUED)) {
        coop_track_clear(&p->track);
        p->ntold = 0;
    }
    const coop_told *last = p->ntold ? &p->told[p->ntold - 1] : NULL;
    double since = last ? at - p->told_at[p->ntold - 1] : 0;
    int jump = !last || (!last->hp && t->hp) ||
               coop_apart(last->pos, t->pos) > FAST * FAST * (float)fmax(1, since * since / 256);
    coop_track_add(&p->track, at, place, jump);
    if (p->ntold == COOP_KNOWN) {
        memmove(p->told, p->told + 1, (COOP_KNOWN - 1) * sizeof *p->told);
        memmove(p->told_at, p->told_at + 1, (COOP_KNOWN - 1) * sizeof *p->told_at);
        --p->ntold;
    }
    p->told[p->ntold] = *t;
    p->told_at[p->ntold++] = at;
    memcpy(p->pos, t->pos, sizeof p->pos);
    if (again)
        memcpy(p->shown, t->pos, sizeof p->shown);
    p->load = t->load;
    p->flags = t->flags & TOLD;
    p->lift = t->lift;
    p->fell = !t->hp && !(t->flags & FINISHED);
    p->hp = t->hp;
    p->heard = nx_net_now_ms();
}

void coop_hear_people(int from, const uint8_t *in, size_t len)
{
    int host = nx_net_is_host(coop.net);
    uint16_t stamp;
    if (len < 3 || (!host && from != NX_NET_HOST_ID))
        return;
    memcpy(&stamp, in, 2);
    double sent = coop_clock_hear(host ? &people[from].clock : &coop.host, stamp, (double)nx_net_now_ms());
    size_t at = 3, n = in[2];
    if (n > (host ? 1 : NX_NET_PEERS_MAX))
        return;
    unsigned ids = nx_net_members(coop.net) & ~(1u << coop_me());
    for (size_t i = 0; i < n; ++i) {
        coop_told t;
        size_t took = coop_told_person(in + at, len - at, &t);
        if (!took)
            return;
        at += took;
        if (host)
            t.id = from;
        if (ids >> t.id & 1)
            hear(&t, sent - t.age);
    }
    coop_hear_shots(from, in + at, len - at, sent);
}

static float drained(float hp, int steps)
{
    float floor_hp = (float)(200 * nx_gamedata_ratio("player.drain_above"));
    float scale = (float)nx_gamedata_ratio("player.drain");
    for (; steps > 0 && hp > floor_hp && hp < 5000; --steps) {
        float rate = hp > 800 ? 1 : hp > 700 ? 0.5f : hp > 600 ? 0.256f : hp > 500 ? 0.128f :
                     hp > 400 ? 0.064f : hp > 300 ? 0.032f : 0.016f;
        float next = fmaxf(floor_hp, hp - scale * rate);
        if (next == hp)
            break;
        hp = next;
    }
    return hp;
}

static void tell_self(coop_told *t, int same_map)
{
    const int32_t *game = (const int32_t *)(uintptr_t)nx_addr_of("game.state");
    int map_comes = game && (*game == -2 || *game == -3 || *game == -5 || *game == -7 || *game == -8);
    nx_actor a;
    nx_body b = {0};
    float look[3] = {0};
    if (!nx.ctx->in_level && !loading && !map_comes)
        t->flags = AWAY;
    if (!same_map || !nx.ctx->in_level)
        return;
    t->flags = PRESENT | (coop_at_exit() ? FINISHED : 0);
    if (!coop_local_player(&a) || !nx.api.ent_ori(nx.api.ctx, a.ent.index, look))
        return;
    const int32_t *step = nx_engine_gd_global(nx_addr_of("game.map_time"), 4, 0);
    if (health_in == coop.loads && a.hp < drained(health, step ? *step - health_step : 0) - 0.5f)
        ++hits;
    health = a.hp;
    health_step = step ? *step : 0;
    health_in = coop.loads;
    memcpy(t->pos, a.pos, sizeof t->pos);
    t->yaw = look[0] * 0.0174532925f;
    t->pitch = look[1] * 0.0174532925f;
    if (nx_body_read(a.ent, &b)) {
        memcpy(t->pos, b.feet, sizeof t->pos);
        t->pos[1] += STANDS;
    }
    t->gun = b.gun > 0 && b.gun < 16 ? (unsigned)b.gun : 0;
    t->hits = hits & 15;
    t->hp = a.hp > 0 ? (unsigned)fmin(9999, fmax(1, a.hp)) : 0;
    t->flags |= (a.hp > 0 && !coop.down ? ALIVE : 0) | (coop.idle > 20 ? PAUSED : 0) | (b.crouched ? CROUCHED : 0) |
                (b.air ? IN_AIR : 0) | (b.aiming ? AIMING : 0) | (b.kicking ? KICKING : 0) |
                (coop.pressed_at && nx_net_now_ms() - coop.pressed_at < PRESS_MS ? PRESSING : 0);
    if (coop_queued() && (t->flags & ALIVE) && !(t->flags & FINISHED)) {
        coop.placing = WAIT_FOR_PLACE;
        t->flags = PRESENT | QUEUED;
        return;
    }
    nx_actor under;
    if (!nx_engine_ridden(a.ent, &under) || !coop_carrier(under.kind))
        return;
    t->flags |= RIDING;
    t->lift = coop_mark(under.kind, under.start) & 0xffff;
    for (int i = 0; i < 3; ++i)
        t->on[i] = t->pos[i] - under.pos[i];
}

void coop_share_people(int same_map)
{
    uint8_t out[COOP_MESSAGE];
    nx_net_peer peers[NX_NET_PEERS_MAX];
    uint64_t now = nx_net_now_ms();
    int host = nx_net_is_host(coop.net), self = coop_me();
    uint16_t stamp = coop_stamp(coop.now);
    if (now - shared_at < (coop.idle > 20 ? SHARE_IDLE_MS : SHARE_MS) || self < 1 || self > NX_NET_PEERS_MAX)
        return;
    shared_at = now;
    memcpy(out, &stamp, 2);
    out[2] = 0;
    coop.count = nx_net_peers(coop.net, peers, NX_COUNT(peers));
    size_t len = 3;
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id) {
        const person *p = &people[id];
        coop_told t = {.id = id, .load = id == self ? coop.loads : p->load};
        if (id == self)
            tell_self(&t, same_map);
        else if (!host || !p->spoke)
            continue;
        else if (coop_here(id) && p->ntold) {
            t = p->told[p->ntold - 1];
            t.age = (unsigned)fmin(1020, fmax(0, coop.now - coop_clock_mine(&p->clock, p->told_at[p->ntold - 1])));
        } else
            t.flags = coop_mood(id);
        len += coop_tell_person(out + len, &t);
        ++out[2];
    }
    coop_send_people(out, len, peers, coop.count);
}

void coop_share_loading(void)
{
    loading = 1;
    for (int i = 0; i < SAY_AGAIN; ++i) {
        shared_at = 0;
        coop_share_people(0);
        nx_net_flush(coop.net);
    }
    loading = 0;
}

static void stand_clear(float pos[3], const float mine[3], float yaw, int id)
{
    float x = pos[0] - mine[0], z = pos[2] - mine[2], d = sqrtf(x * x + z * z);
    if (d >= ELBOW || fabsf(pos[1] - mine[1]) > 2 * ELBOW)
        return;
    if (d < ELBOW / 2) {
        int slots = id <= 8 && coop_me() <= 8 && coop.count <= 8 ? 8 : NX_NET_PEERS_MAX;
        int index = (id + slots - coop_me() - 1) % slots;
        float angle = yaw + 6.2831853f * (float)index / (slots == 8 ? 7 : index < 8 ? 8 : 16);
        float radius = slots == 8 ? 80 : index < 8 ? 96 : 184;
        pos[0] = mine[0] + sinf(angle) * radius;
        pos[2] = mine[2] + cosf(angle) * radius;
        return;
    }
    pos[0] = mine[0] + x * ELBOW / d;
    pos[2] = mine[2] + z * ELBOW / d;
}

double coop_show_time(int id)
{
    return nx_net_is_host(coop.net) ? people[id].then : id == NX_NET_HOST_ID ? coop.then : coop.then - RELAYED_MS;
}

static const coop_told *look_at(person *p, int id, float v[COOP_PARTS], float on[3])
{
    if (nx_net_is_host(coop.net))
        p->then = coop_clock_show(&p->clock, coop.now);
    double then = coop_show_time(id);
    int i = p->ntold - 1;
    if (!coop_track_look(&p->track, then, v) || i < 0)
        return NULL;
    while (i > 0 && p->told_at[i] > then)
        --i;
    const coop_told *a = &p->told[i], *b = a + 1;
    float share = i + 1 < p->ntold && b->flags & RIDING && a->lift == b->lift
                      ? (float)fmax(0, (then - p->told_at[i]) / (p->told_at[i + 1] - p->told_at[i]))
                      : 0;
    for (int k = 0; k < 3; ++k)
        on[k] = share > 0 ? a->on[k] + share * (b->on[k] - a->on[k]) : a->on[k];
    return a;
}

static void carry(person *p, const coop_told *t, const float on[3])
{
    static nx_actor all[256];
    float was[3], far = 0;
    unsigned lift = t->flags & RIDING ? t->lift : 0;
    nx_actor a;
    memcpy(was, p->shown, sizeof was);
    if (lift && (lift != p->shown_lift || (!p->carrier.gen && coop.ticks % 30 == 0))) {
        size_t n = nx_engine_actors(coop_carrier, 0, 1, all, NX_COUNT(all));
        p->carrier.gen = 0;
        for (size_t i = 0; i < n && !p->carrier.gen; ++i)
            if ((coop_mark(all[i].kind, all[i].start) & 0xffff) == lift)
                p->carrier = all[i].ent;
    }
    int rides = lift && nx_engine_actor(p->carrier, &a);
    for (int i = 0; i < 3; ++i)
        p->shown[i] = rides ? a.pos[i] + on[i] : p->track_at[i];
    for (int i = 0; i < 3; ++i) {
        p->glide[i] = lift != p->shown_lift && p->known ? was[i] - p->shown[i] : p->glide[i] * 0.85f;
        far += p->glide[i] * p->glide[i];
    }
    if (far > GLIDE_MOST * GLIDE_MOST)
        memset(p->glide, 0, sizeof p->glide);
    for (int i = 0; i < 3; ++i)
        p->shown[i] += p->glide[i];
    p->shown_lift = lift;
}

static void dress(int id, person *p, const coop_told *t, const float v[COOP_PARTS], const float before[3], nx_body *b)
{
    static const char *const pains[] = {"fps_pain", "fps_pain2", "fps_pain3"};
    uint32_t rgb = coop_colour(id);
    float x = v[0] - before[0], z = v[2] - before[2], speed = fminf(FAST, sqrtf(x * x + z * z));
    p->speed += (speed - p->speed) * 0.4f;
    *b = (nx_body){.yaw = v[COOP_TURN], .pitch = v[COOP_PITCH], .speed = p->speed, .rise = v[1] - before[1],
                   .crouched = (t->flags & CROUCHED) != 0, .air = (t->flags & IN_AIR) != 0,
                   .aiming = (t->flags & AIMING) != 0, .kicking = (t->flags & KICKING) != 0, .gun = (int)t->gun, .flash = (int)p->flash};
    p->lying = t->flags & (ALIVE | FINISHED) ? 0 : fminf(1, p->lying + 1.0f / FALLS);
    b->lying = p->lying * p->lying;
    b->stroke = sinf(3.14159265f * (float)p->stroke / STROKE);
    p->press = t->flags & PRESSING ? fminf(1, p->press + 1.0f / 6) : fmaxf(0, p->press - 1.0f / 12);
    b->press = p->press;
    if (p->lying > 0) {
        b->speed = b->pitch = 0;
        b->air = b->crouched = b->kicking = b->aiming = 0;
    }
    p->tall = b->lying > 0 ? fmaxf(LYING, STANDING * cosf(1.5359f * b->lying)) : b->crouched ? SITTING : STANDING;
    if (p->known && t->hits != p->hits) {
        p->hurt = FLASH;
        nx_body_sound(t->hp ? pains[t->hits % NX_COUNT(pains)] : "fps_defeat", v, 1);
    }
    if (p->known && b->air && b->rise > 4 && !p->air)
        nx_body_sound("fps_jump", v, 1);
    p->air = b->air;
    p->known = 1;
    p->hits = t->hits;
    for (int i = 0; i < 3; ++i)
        b->colour[i] = (float)(rgb >> (16 - 8 * i) & 255) / 255 * (p->hurt ? (i ? 0.3f : 2) : p->lying > 0 ? 0.6f : 1) + (p->flash ? 0.6f : 0);
    p->hurt -= p->hurt > 0;
    p->flash -= p->flash > 0;
    p->stroke -= p->stroke > 0;
}

void coop_show_people(int same_map)
{
    nx_actor self;
    float look[3] = {0};
    int mine = same_map && coop_local_player(&self) && nx.api.ent_ori(nx.api.ctx, self.ent.index, look);
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id) {
        person *p = &people[id];
        nx_body b;
        float v[COOP_PARTS], before[3], on[3];
        const coop_told *t;
        if (!same_map || id == coop_me() || !coop_here(id) || (p->flags & QUEUED) || !(t = look_at(p, id, v, on))) {
            if (p->body.gen)
                coop_drop_body(p);
            continue;
        }
        memcpy(before, p->track_at, sizeof before);
        memcpy(p->track_at, v, sizeof p->track_at);
        carry(p, t, on);
        if (mine && self.hp > 0 && t->flags & ALIVE)
            stand_clear(p->shown, self.pos, look[0] * 0.0174532925f, id);
        p->yaw = v[COOP_TURN];
        p->pitch = v[COOP_PITCH];
        if (!p->body.gen || nx.api.ent_gen(nx.api.ctx, p->body.index) != p->body.gen) {
            float ori[3] = {p->yaw * 57.2957795f, 0, 0};
            making_body = 1;
            int made = nx.api.spawn && nx.api.spawn(nx.api.ctx, BODY, p->shown, ori, &p->body);
            making_body = 0;
            if (!made || !p->body.gen || nx.api.ent_gen(nx.api.ctx, p->body.index) != p->body.gen)
                continue;
            memcpy(before, v, sizeof before);
            p->known = 0;
        }
        dress(id, p, t, v, before, &b);
        b.distant = coop.count > 4 && mine && coop_apart(p->shown, self.pos) > 2400 * 2400;
        memcpy(b.feet, p->shown, sizeof b.feet);
        b.feet[1] -= STANDS;
        if (!nx_body_wear(id, p->body, &b))
            coop_drop_body(p);
    }
}

int coop_is_body(nx_game_ent ent)
{
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
        if (coop_same_ent(people[id].body, ent))
            return id;
    return 0;
}

uint32_t coop_person_ent(int id)
{
    nx_game_ent ent;
    if (id < 1 || id > NX_NET_PEERS_MAX)
        return 0;
    if (id == coop_me())
        return nx.api.player_get && nx.api.player_get(nx.api.ctx, &ent) ? ent.index : 0;
    return people[id].body.gen ? people[id].body.index : 0;
}

int coop_person_of(uint32_t ent)
{
    for (int id = 1; ent && id <= NX_NET_PEERS_MAX; ++id)
        if (coop_person_ent(id) == ent)
            return id;
    return 0;
}
