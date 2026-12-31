#include "mod_coop_state.h"
#include "mod_body.h"

enum { STRAY = 1000 };

coop_session coop = {.wire = -1};
person people[NX_NET_PEERS_MAX + 1];
static int arrived, started, stay, trial, reserve;
static float anchor_spot[3];
static uint64_t retry_at;
static float start[3];
static unsigned char down_by[NX_MODS_DISCOVERY_MAX];
typedef struct {
    unsigned load, count, used;
    struct {
        int msg;
        size_t len;
    } actions[32];
    char data[8 * NX_NET_BLOB_MAX];
} arrival;
static arrival arrivals[NX_NET_PEERS_MAX + 1];

void nx_coop_reset_down(void)
{
    memset(down_by, 0, sizeof down_by);
    coop.down = 0;
}

void nx_coop_set_down(void *ctx, int mod, int on)
{
    (void)ctx;
    if (mod < 0 || mod >= NX_MODS_DISCOVERY_MAX)
        return;
    coop.down -= down_by[mod];
    down_by[mod] = on != 0;
    coop.down += down_by[mod];
}

int nx_coop_define(nx_net *session, int slot)
{
    coop.net = session;
    coop.wire = slot;
    nx_body_touched(coop_touched, coop_pushed);
    nx_body_watch_shots(coop_fired_shot);
    return nx_coop_messages(session, slot);
}

int coop_same_ent(nx_game_ent a, nx_game_ent b) { return a.gen && a.gen == b.gen && a.index == b.index; }

float coop_apart(const float a[3], const float b[3])
{
    float x = a[0] - b[0], y = a[1] - b[1], z = a[2] - b[2];
    return x * x + y * y + z * z;
}

int coop_listed(const char *kind, const char *const *list, size_t n)
{
    for (size_t i = 0; i < n; ++i)
        if (!strcmp(kind, list[i]))
            return 1;
    return 0;
}

int coop_me(void) { return nx_net_self(coop.net); }

int coop_local_player(nx_actor *out)
{
    nx_game_ent ent;
    return nx.api.player_get && nx.api.player_get(nx.api.ctx, &ent) && nx_engine_actor(ent, out);
}

int coop_here(int id)
{
    const person *p = &people[id];
    return (p->flags & PRESENT) && nx_net_now_ms() - p->heard < FRESH_MS;
}

int nx_coop_down(int peer) { return coop.joined && people[peer].fell; }
int nx_coop_follows(void) { return coop.joined && people[NX_NET_HOST_ID].flags & PRESENT; }

void nx_coop_round(void)
{
    memset(arrivals, 0, sizeof arrivals);
    coop.chat.pending = coop.scroll = 0;
    coop_chat_frame(0);
    nx_coop_reset_down();
    for (int i = 1; i <= NX_NET_PEERS_MAX; ++i)
        people[i].body.gen = people[i].confirm = people[i].ready = 0;
    coop_rows_reset();
    coop_beasts_reset();
    coop_break_reset();
    coop_doors_reset();
    coop_lifts_reset();
    coop_exit_reset();
    coop_news_round();
    ++coop.loads;
    ++coop.round;
    coop_shots_reset();
    coop.ready_at = coop.placing = 0;
    coop.moves = arrived = started = stay = 0;
    trial = reserve = 0;
    retry_at = 0;
    if (coop.joined)
        coop_share_loading();
}

void nx_coop_left(int peer)
{
    if (peer < 1 || peer > NX_NET_PEERS_MAX)
        return;
    coop_drop_body(&people[peer]);
    if (peer == NX_NET_HOST_ID)
        coop.placing = 0;
    arrivals[peer].count = arrivals[peer].used = 0;
    memset(&people[peer], 0, sizeof people[peer]);
    coop_chat_left(peer);
    coop_text_left(peer);
    coop_doors_left(peer);
    coop_lifts_left(peer);
    coop_shots_left(peer);
    coop_rows_left(peer);
    coop_break_left(peer);
    coop_beasts_left(peer);
    coop_exit_left(peer);
}

static int placement(int id, unsigned load, unsigned sequence)
{
    nx_net_value v[3] = {{.num = load}, {.num = coop.round}, {.num = sequence}};
    return nx_net_send(coop.net, coop.wire, id, READY, v, 3);
}

static void introduce(int id)
{
    person *p = &people[id];
    if (!coop_prove(id) || coop_introduce_beasts(id))
        return;
    if (!p->ready) {
        if (coop_exact(id) && coop_break_intro(id))
            return;
        p->ready = placement(id, p->load, 0);
    }
    if (p->ready && p->confirm && !(p->flags & QUEUED) && p->ntold &&
        (int16_t)(coop_stamp(p->told_at[p->ntold - 1]) - (p->confirm - PLACE_SEQUENCE)) >= 0 &&
        placement(id, p->load, p->confirm))
        p->confirm = 0;
    if (p->ready == 1)
        p->ready += coop_exit_introduce(id);
    else if (p->ready && coop_exact(id))
        coop_uses_introduce(id);
}

int coop_sight(const float a[3], const float b[3])
{
    uint32_t line[6];
    uint64_t clear = 0;
    memcpy(line, a, 12);
    memcpy(line + 3, b, 12);
    return nx_game_call("world.sight", line, 6, &clear) ? -1 : (int)(uint32_t)clear;
}

int coop_queued(void)
{
    return !arrived && coop.count > 4 && !nx_net_is_host(coop.net) && !coop.down;
}

static int occupied(const float pos[3], const float other[3], float radius, float height)
{
    float dx = pos[0] - other[0], dz = pos[2] - other[2], dy = pos[1] - other[1];
    return dy < 128 + height && dy > -32 - height && dx * dx + dz * dz < radius * radius;
}

static int monsters_clear(const float pos[3], size_t *count)
{
    static nx_actor beasts[544];
    if (*count == SIZE_MAX)
        *count = nx_engine_actors(coop_monster, 0, 1, beasts, NX_COUNT(beasts));
    for (size_t i = 0; i < *count; ++i) {
        const nx_actor *a = &beasts[i];
        if (a->hp > 0 && occupied(pos, a->pos, 96, fmaxf(64, a->half_height)) && !coop_is_body(a->ent))
            return 0;
    }
    return *count < NX_COUNT(beasts);
}

static int can_stand(const float anchor[3], const float at[3])
{
    static const float corners[][2] = {{0, 0}, {-32, -32}, {-32, 32}, {32, -32}, {32, 32}};
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
        if (id != coop_me() && coop_here(id) && (people[id].flags & ALIVE) && occupied(at, people[id].pos, 68, 128))
            return 0;
    float middle[3] = {anchor[0], anchor[1] - 64, anchor[2]};
    for (size_t i = 0; i < NX_COUNT(corners); ++i) {
        float high[3] = {at[0] + corners[i][0], at[1] + 32, at[2] + corners[i][1]};
        float low[3] = {high[0], at[1] - 124, high[2]};
        if (coop_sight(middle, high) != 1 || coop_sight(middle, low) != 1 || coop_sight(high, low) != 1)
            return 0;
        low[1] -= 20;
        if (coop_sight(high, low) != 0)
            return 0;
    }
    return 1;
}

static int choose_spot(nx_actor *self, const float anchor[3], int skip, size_t *count)
{
    enum { RINGS = 4, CANDIDATES = 80, PER_STEP = 5 };
    if (!trial || coop_apart(anchor, anchor_spot) > 100 * 100) {
        trial = 0;
        reserve = retry_at ? 0 : skip;
        memcpy(anchor_spot, anchor, sizeof anchor_spot);
    }
    for (int j = 0; j < PER_STEP; ++j) {
        int i = trial++, radius = 1;
        while (radius < RINGS && i >= 8 * radius) {
            i -= 8 * radius;
            ++radius;
        }
        int side = i / (2 * radius), offset = i % (2 * radius) - radius;
        int x = side == 0 ? offset : side == 1 ? radius : side == 2 ? -offset : -radius;
        int z = side == 0 ? radius : side == 1 ? -offset : side == 2 ? -radius : offset;
        float at[3] = {anchor_spot[0] + 80 * (float)x, anchor_spot[1], anchor_spot[2] + 80 * (float)z};
        if (can_stand(anchor_spot, at) && monsters_clear(at, count)) {
            if (reserve)
                --reserve;
            else {
                memcpy(self->pos, at, sizeof at);
                trial = 0;
                return nx_engine_actor_set(self, NX_ACTOR_POS);
            }
        }
        if (trial >= CANDIDATES) {
            trial = 0;
            retry_at = nx_net_now_ms() + 250 + (unsigned)coop_me() * 35;
            break;
        }
    }
    return 0;
}

static void catch_up(void)
{
    nx_actor self;
    const person *host = &people[NX_NET_HOST_ID];
    if (coop.down)
        arrived = 1;
    if (arrived || !coop_local_player(&self) || self.hp <= 0)
        return;
    if (!started) {
        memcpy(start, self.pos, sizeof start);
        started = 1;
    }
    float dx = self.pos[0] - start[0], dz = self.pos[2] - start[2];
    int moved = dx * dx + dz * dz >= 32 * 32;
    if (coop_at_exit() || (moved && coop.count <= 4)) {
        arrived = 1;
        return;
    }
    if (!coop.ready_at || coop.ticks - coop.ready_at < (coop.count > 4 ? 6u : 30u) ||
        !coop_here(NX_NET_HOST_ID) || nx_net_now_ms() < retry_at)
        return;
    if (!(host->flags & ALIVE))
        return;
    float gap = coop_apart(self.pos, host->pos);
    if (coop.count > 4)
        stay = gap >= 64 * 64 && (moved || gap < STRAY * (float)STRAY);
    else if (gap >= 64 * 64 && gap < STRAY * (float)STRAY)
        stay = 1;
    if (!stay && (host->flags & (RIDING | IN_AIR | CROUCHED)))
        return;
    nx_net_peer peers[NX_NET_PEERS_MAX];
    int count = nx_net_peers(coop.net, peers, NX_NET_PEERS_MAX), sharing = 0, loading = 0;
    for (int i = 0; i < count; ++i) {
        int id = peers[i].id;
        if (id <= NX_NET_HOST_ID || id >= coop_me())
            continue;
        if (!coop_here(id) || people[id].flags & QUEUED)
            ++loading;
        else if ((people[id].flags & ALIVE) && coop_apart(people[id].pos, self.pos) < 64 * 64)
            ++sharing;
    }
    if (stay && !sharing && count <= 4) {
        arrived = !loading;
        return;
    }
    nx_body body;
    if (!nx_body_read(self.ent, &body) || body.air || body.crouched)
        return;
    const float *anchor = stay ? self.pos : host->pos;
    size_t beasts = SIZE_MAX;
    int skip = retry_at ? 0 : stay ? sharing - 1 : sharing + loading;
    if (count > 4) {
        int ahead = sharing + loading;
        if (stay && !sharing && (retry_at || !ahead) && monsters_clear(self.pos, &beasts)) {
            arrived = 1;
            return;
        }
        arrived = choose_spot(&self, anchor, stay && sharing ? ahead - 1 : ahead, &beasts);
        return;
    }
    int skipped = 0;
    for (int i = 0; i < 16; ++i) {
        float angle = (float)(i % 8) * 0.78539816f;
        float distance = i < 8 ? 96 : 176;
        float at[3] = {anchor[0] + sinf(angle) * distance, anchor[1], anchor[2] + cosf(angle) * distance};
        if (!can_stand(anchor, at))
            continue;
        if (skip) {
            --skip;
            skipped = 1;
            continue;
        }
        if (!monsters_clear(at, &beasts))
            continue;
        memcpy(self.pos, at, sizeof at);
        arrived = nx_engine_actor_set(&self, NX_ACTOR_POS);
        return;
    }
    if (skipped)
        retry_at = nx_net_now_ms() + 500;
    else
        arrived = 1;
}

void nx_coop_moves(int away) { coop.moves = away; }

static void hold_action(int from, int msg, const nx_net_value *v, int n)
{
    arrival *a = &arrivals[from];
    double end[4];
    const void *data = v->str;
    size_t len = v->len;
    if (msg == ENDED && n == 4) {
        for (int i = 0; i < 4; ++i)
            end[i] = v[i].num;
        data = end;
        len = sizeof end;
    } else if (msg == ENDED || n != 1 || !data || !len || len > NX_NET_BLOB_MAX)
        return;
    if (a->load != people[from].load)
        a->count = a->used = 0;
    if (a->count == NX_COUNT(a->actions) || len > sizeof a->data - a->used)
        return;
    a->load = people[from].load;
    a->actions[a->count].msg = msg;
    a->actions[a->count++].len = len;
    memcpy(a->data + a->used, data, len);
    a->used += (unsigned)len;
}

static void apply_actions(int from)
{
    arrival *a = &arrivals[from];
    if (!a->count)
        return;
    if (a->load != people[from].load || !(people[from].flags & PRESENT))
        a->count = a->used = 0;
    if (people[from].flags & QUEUED)
        return;
    unsigned count = a->count;
    a->count = a->used = 0;
    size_t at = 0;
    for (unsigned i = 0; i < count; ++i) {
        int msg = a->actions[i].msg;
        size_t len = a->actions[i].len;
        nx_net_value v[4] = {{.str = a->data + at, .len = len}};
        if (msg == ENDED)
            for (int j = 0; j < 4; ++j)
                memcpy(&v[j].num, a->data + at + (size_t)j * sizeof(double), sizeof(double));
        nx_coop_message(from, msg, v, msg == ENDED ? 4 : 1);
        at += len;
    }
}

void nx_coop_message(int from, int msg, const nx_net_value *v, int n)
{
    int host = nx_net_is_host(coop.net);
    if (!v || n < 1)
        return;
    if (!coop.net || from < 1 || from > NX_NET_PEERS_MAX || (coop.moves && msg != PEOPLE))
        return;
    if (msg == CHAT) {
        if (n == 1)
            coop_hear_chat(from, (const uint8_t *)v[0].str, v[0].len);
        return;
    }
    if (host && ((people[from].flags & QUEUED) || arrivals[from].count)) {
        if (msg == HIT || msg == USE || msg == GEAR || msg == ENDED ||
            (msg == IMPACT && v->str && v->len && v->str[0] == MAP_EVENT)) {
            hold_action(from, msg, v, n);
            return;
        }
        if ((people[from].flags & QUEUED) && (msg == RIDE || msg == PHASE))
            return;
    }
    if (msg >= IMPACT && msg <= GEAR) {
        if (n == 1 && v && v[0].str && v[0].len <= NX_NET_BLOB_MAX)
            coop_hear_map(from, msg, (const uint8_t *)v[0].str, v[0].len);
        return;
    }
    if ((!host && from != NX_NET_HOST_ID) || (host && from == NX_NET_HOST_ID) ||
        ((msg == MEET || msg == HIT || msg == ACTS_NOW || msg == TOUCH || msg == GONE || msg == BEASTS ||
          msg == HEARD) && people[from].proof < 2) || (msg == USE && !coop_exact(from)))
        return;
    if (msg == PEOPLE) {
        coop_hear_people(from, (const uint8_t *)v[0].str, v[0].len);
    } else if (msg == HIT && host)
        coop_strike(from, (const uint8_t *)v[0].str, v[0].len);
    else if (msg == HEARD && host && n == 4)
        coop_heard(from, v);
    else if (msg == MEET && !host)
        coop_meet((const uint8_t *)v[0].str, v[0].len);
    else if (msg == BEASTS && !host)
        coop_hear_beasts((const uint8_t *)v[0].str, v[0].len);
    else if (msg == ACTS_NOW && !host)
        coop_hear_acts((const uint8_t *)v[0].str, v[0].len);
    else if (msg == TOUCH && !host)
        coop_hear_touches((const uint8_t *)v[0].str, v[0].len);
    else if (msg == READY && n == 3 && v[2].num >= PLACE_SEQUENCE && v[2].num <= UINT16_MAX + PLACE_SEQUENCE &&
             (unsigned)v[1].num == coop.round) {
        if (host && people[from].ready && (unsigned)v[0].num == people[from].load)
            people[from].confirm = (unsigned)v[2].num;
        else if (!host && (unsigned)v[0].num == coop.loads && (unsigned)v[2].num == coop.placing)
            coop.placing = 0;
    } else if (msg == READY && !host && n == 3 && !v[2].num && !coop_break_reload() && (unsigned)v[0].num == coop.loads &&
             (unsigned)v[1].num == coop.round && people[from].proof >= 2) {
        coop_rows_frame();
        if (!coop.ready_at)
            coop_exit_ready();
        coop_break_ready(coop.round);
        coop.ready_at = coop.ticks ? coop.ticks : 1;
    } else if (msg == ENDED)
        coop_hear_end(from, v);
    else if (msg == USE && n == 1 && (host || from == NX_NET_HOST_ID))
        coop_hear_use(from, v);
    else if (msg == RIDE && n == 4 && (host || from == NX_NET_HOST_ID))
        coop_hear_ride(from, v);
    else if (msg == GONE && !host)
        coop_hear_ends((const uint8_t *)v[0].str, v[0].len);
}

static int known(const char *kind) { return coop_mover(kind) || !strcmp(kind, "xNumPad"); }

void nx_coop_frame(nx_net *session, int tick, int same_map)
{
    static nx_actor seen[64];
    static coop_beat beat;
    int state = nx_net_state_get(session), host = nx_net_is_host(session);
    coop.now = tick ? coop_steady(&beat, (double)nx_net_now_ms()) : (double)nx_net_now_ms();
    if (tick)
        coop.then = host || !coop.host.on ? 0 : coop_clock_show(&coop.host, coop.now);
    coop.net = session;
    same_map = same_map && nx.ctx->in_level;
    coop.finish = nx_engine_gd_global(nx_addr_of("level.end"), sizeof *coop.finish, 1);
    coop.idle = tick ? 0 : coop.idle < 1000 ? coop.idle + 1 : coop.idle;
    if (coop.wire < 0 || (state != NX_NET_HOSTING && state != NX_NET_JOINED)) {
        if (coop.down)
            nx_coop_reset_down();
        if (coop.joined) {
            nx_chat_reset();
            coop_exit_alone();
            for (int i = 1; i <= NX_NET_PEERS_MAX; ++i)
                nx_coop_left(i);
            coop_beasts_release();
            coop_doors_release();
            memset(&coop.host, 0, sizeof coop.host);
            coop.joined = coop.moves = 0;
        }
        return;
    }
    if (!coop.joined && host && nx.ctx->in_level)
        coop_uses_recall();
    coop.joined = 1;
    if (coop.down) {
        nx_game_ent self;
        if (!nx.api.player_get || !nx.api.player_get(nx.api.ctx, &self) ||
            !nx.api.ent_alive || !nx.api.ent_alive(nx.api.ctx, self.index))
            nx_coop_reset_down();
    }
    if (same_map)
        coop_exit_frame(tick);
    coop_chat_frame(same_map);
    coop_share_people(same_map);
    if (same_map)
        coop_rows_frame();
    if (host && !tick && same_map)
        for (int id = 2; id <= NX_NET_PEERS_MAX; ++id)
            if (people[id].ready < 2 && coop_here(id))
                introduce(id);
    if (!tick || !same_map)
        return;
    ++coop.ticks;
    coop_show_people(same_map);
    if (host)
        for (int id = 2; id <= NX_NET_PEERS_MAX; ++id)
            apply_actions(id);
    coop_show_shots();
    coop_break_frame();
    coop_doors_frame();
    coop_lifts_frame();
    size_t n = nx_engine_actors(known, coop.ticks % SLICES, SLICES, seen, NX_COUNT(seen));
    nx_actor self;
    int present = n && coop_local_player(&self);
    for (size_t i = 0; i < n; ++i) {
        if (!strcmp(seen[i].kind, LIFT))
            coop_lift_seen(&seen[i]);
        else if (!strcmp(seen[i].kind, "xNumPad"))
            coop_pad_seen(&seen[i]);
        else if (present && coop_apart(self.pos, seen[i].start) < 320 * 320)
            coop_tell_ride(&seen[i]);
    }
    if (host) {
        coop_share_beasts();
        for (int id = 2; id <= NX_NET_PEERS_MAX; ++id)
            if (coop_here(id))
                introduce(id);
    } else {
        catch_up();
        if (coop.placing && !coop_queued() && coop.ready_at &&
            (coop.placing == WAIT_FOR_PLACE || coop.ticks - coop.asked_at >= 120)) {
            unsigned sequence = coop.placing == WAIT_FOR_PLACE ? (unsigned)PLACE_SEQUENCE + coop_stamp(coop.now) : coop.placing;
            if (placement(NX_NET_HOST_ID, coop.loads, sequence)) {
                coop.placing = sequence;
                coop.asked_at = coop.ticks;
            }
        }
        coop_follow_beasts();
    }
}
