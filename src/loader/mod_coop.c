#include "mod_coop_state.h"
#include "mod_body.h"

enum { STRAY = 1000 };

coop_session coop = {.wire = -1};
person people[NX_NET_PEERS_MAX + 1];
static int arrived, started, stay;
static uint64_t retry_at;
static float start[3];
static unsigned char down_by[NX_MODS_DISCOVERY_MAX];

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
    coop.chat.pending = 0;
    coop_chat_frame(0);
    nx_coop_reset_down();
    for (int i = 1; i <= NX_NET_PEERS_MAX; ++i)
        people[i].body.gen = people[i].ready = 0;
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
    coop.ready_at = 0;
    coop.moves = arrived = started = stay = 0;
    retry_at = 0;
    if (coop.joined)
        coop_share_loading();
}

void nx_coop_left(int peer)
{
    if (peer < 1 || peer > NX_NET_PEERS_MAX)
        return;
    coop_drop_body(&people[peer]);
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

static void introduce(int id)
{
    person *p = &people[id];
    if (!coop_prove(id) || coop_introduce_beasts(id))
        return;
    if (!p->ready) {
        if (coop_exact(id) && coop_break_intro(id))
            return;
        nx_net_value r[3] = {{.num = p->load}, {.num = coop.round}};
        p->ready = nx_net_send(coop.net, coop.wire, id, READY, r, 3);
    }
    if (p->ready == 1)
        p->ready += coop_exit_introduce(id);
    else if (p->ready && coop_exact(id))
        coop_uses_introduce(id);
}

static int sight(const float a[3], const float b[3])
{
    uint32_t line[6];
    uint64_t clear = 0;
    memcpy(line, a, 12);
    memcpy(line + 3, b, 12);
    return nx_game_call("world.sight", line, 6, &clear) ? -1 : (int)(uint32_t)clear;
}

static int can_stand(const float anchor[3], const float at[3])
{
    static const float corners[][2] = {{0, 0}, {-32, -32}, {-32, 32}, {32, -32}, {32, 32}};
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
        if (id != coop_me() && coop_here(id) && (people[id].flags & ALIVE) && coop_apart(at, people[id].pos) < 68 * 68)
            return 0;
    float middle[3] = {anchor[0], anchor[1] - 64, anchor[2]};
    for (size_t i = 0; i < NX_COUNT(corners); ++i) {
        float high[3] = {at[0] + corners[i][0], at[1] + 24, at[2] + corners[i][1]};
        float low[3] = {high[0], at[1] - 124, high[2]};
        if (sight(middle, high) != 1 || sight(middle, low) != 1 || sight(high, low) != 1)
            return 0;
        low[1] -= 20;
        if (sight(high, low) != 0)
            return 0;
    }
    return 1;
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
    if (coop_at_exit() || dx * dx + dz * dz >= 32 * 32) {
        arrived = 1;
        return;
    }
    if (!coop.ready_at || coop.ticks - coop.ready_at < 30 || !coop_here(NX_NET_HOST_ID) || host->heard < retry_at)
        return;
    if (!(host->flags & ALIVE))
        return;
    float gap = coop_apart(self.pos, host->pos);
    if (gap >= 64 * 64 && gap < STRAY * (float)STRAY)
        stay = 1;
    if (!stay && (host->flags & (RIDING | IN_AIR | CROUCHED)))
        return;
    nx_net_peer peers[NX_NET_PEERS_MAX];
    int count = nx_net_peers(coop.net, peers, NX_NET_PEERS_MAX), sharing = 0, loading = 0;
    for (int i = 0; i < count; ++i) {
        int id = peers[i].id;
        if (id <= NX_NET_HOST_ID || id >= coop_me())
            continue;
        if (!coop_here(id))
            ++loading;
        else if ((people[id].flags & ALIVE) && coop_apart(people[id].pos, self.pos) < 64 * 64)
            ++sharing;
    }
    if (stay && !sharing) {
        arrived = !loading;
        return;
    }
    nx_body body;
    if (!nx_body_read(self.ent, &body) || body.air || body.crouched)
        return;
    const float *anchor = stay ? self.pos : host->pos;
    int skip = retry_at ? 0 : stay ? sharing - 1 : sharing + loading;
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
        memcpy(self.pos, at, sizeof at);
        nx_engine_actor_set(&self, NX_ACTOR_POS);
        arrived = 1;
        return;
    }
    if (skipped)
        retry_at = nx_net_now_ms() + 500;
    else
        arrived = 1;
}

void nx_coop_moves(int away) { coop.moves = away; }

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
    else if (msg == READY && !host && n == 3 && !v[2].num && !coop_break_reload() && (unsigned)v[0].num == coop.loads &&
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

static int known(const char *kind) { return coop_usable(kind) || coop_mover(kind); }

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
    coop_show_shots();
    coop_break_frame();
    coop_doors_frame();
    coop_lifts_frame();
    size_t n = nx_engine_actors(known, coop.ticks % SLICES, SLICES, seen, NX_COUNT(seen));
    for (size_t i = 0; i < n; ++i) {
        nx_actor self;
        if (coop_door(seen[i].kind) && coop_local_player(&self) && coop_apart(self.pos, seen[i].start) < 320 * 320)
            coop_tell_ride(&seen[i]);
        else if (!strcmp(seen[i].kind, LIFT))
            coop_lift_seen(&seen[i]);
    }
    if (host) {
        coop_share_beasts();
        for (int id = 2; id <= NX_NET_PEERS_MAX; ++id)
            if (coop_here(id))
                introduce(id);
    } else {
        catch_up();
        coop_follow_beasts();
    }
}
