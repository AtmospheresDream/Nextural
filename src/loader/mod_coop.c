#include "mod_coop_state.h"
#include "mod_body.h"

enum { STRAY = 1000 };

coop_session coop = {.wire = -1};
person people[NX_NET_PEERS_MAX + 1];
static int arrived;
static int32_t *finish;
static struct {
    char name[NX_NET_PEER_NAME_MAX + 1];
    int id;
    unsigned at;
} presser;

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
int nx_coop_follows(void) { return coop.joined && coop_here(NX_NET_HOST_ID); }

uint32_t coop_yaw_bits(float yaw)
{
    return (uint32_t)lround(remainder((double)yaw, 2 * 3.14159265358979) * 128 / 3.14159265358979) & 255;
}

float coop_yaw_of(uint32_t word) { return (float)((int8_t)(word & 255) * 3.14159265358979 / 128); }

void nx_coop_round(void)
{
    for (int i = 1; i <= NX_NET_PEERS_MAX; ++i)
        people[i].body.gen = people[i].ready = 0;
    coop_beasts_reset();
    coop_doors_reset();
    coop_shots_reset();
    ++coop.loads;
    coop.round = (coop.round + 1) & 255;
    coop.ready_at = 0;
    coop.level_end = coop.moves = arrived = 0;
    if (coop.joined) {
        coop_share_loading();
        nx_net_flush(coop.net);
    }
}

void nx_coop_left(int peer)
{
    if (peer < 1 || peer > NX_NET_PEERS_MAX)
        return;
    coop_drop_body(&people[peer]);
    memset(&people[peer], 0, sizeof people[peer]);
    coop_doors_left(peer);
    coop_charges_left(peer);
    coop_beasts_left(peer);
}

static void introduce(int id)
{
    person *p = &people[id];
    if (coop_introduce_beasts(id))
        return;
    if (!p->ready) {
        nx_net_value r[2] = {{.num = p->load}, {.num = coop.round}};
        p->ready = nx_net_send(coop.net, coop.wire, id, READY, r, 2);
    } else
        coop_uses_introduce(id);
}

static void catch_up(void)
{
    nx_actor self;
    const person *host = &people[NX_NET_HOST_ID];
    if (arrived || !coop.ready_at || coop.ticks - coop.ready_at < 30 || !coop_here(NX_NET_HOST_ID) ||
        !(host->flags & ALIVE) || !coop_local_player(&self) || self.hp <= 0)
        return;
    arrived = 1;
    if (coop_apart(self.pos, host->pos) < STRAY * (float)STRAY)
        return;
    memcpy(self.pos, host->pos, sizeof self.pos);
    nx_engine_actor_set(&self, NX_ACTOR_POS);
}

void nx_coop_moves(int away) { coop.moves = away; }

void coop_pressed(int id, const char *name)
{
    presser.id = finish && !*finish ? id : 0;
    presser.at = coop.ticks;
    strcpy(presser.name, name);
}

static void ended_by(int id, const char *name)
{
    presser.id = 0;
    if (!nx_net_is_host(coop.net))
        return;
    nx_log("Player %d ended the level.", id);
    coop_say_ended(name);
}

void nx_coop_message(int from, int msg, const nx_net_value *v, int n)
{
    int host = nx_net_is_host(coop.net);
    (void)n;
    if (!coop.net || from < 1 || from > NX_NET_PEERS_MAX || (coop.moves && msg != PEOPLE))
        return;
    if (msg == PEOPLE) {
        coop_hear_people(from, (const uint8_t *)v[0].str, v[0].len);
    } else if (msg == HIT && host)
        coop_strike(from, (const uint8_t *)v[0].str, v[0].len);
    else if (msg == HEARD && host)
        coop_heard(from, v);
    else if (msg == MEET && !host)
        coop_meet((const uint8_t *)v[0].str, v[0].len);
    else if (msg == BEASTS && !host)
        coop_hear_beasts((const uint8_t *)v[0].str, v[0].len);
    else if (msg == ACTS_NOW && !host)
        coop_hear_acts((const uint8_t *)v[0].str, v[0].len);
    else if (msg == TOUCH && !host)
        coop_hear_touches((const uint8_t *)v[0].str, v[0].len);
    else if (msg == READY && !host && (unsigned)v[0].num == (coop.loads & 31)) {
        coop_enter_round((unsigned)v[1].num);
        coop.ready_at = coop.ticks ? coop.ticks : 1;
    } else if (msg == ENDED && (unsigned)v[1].num == coop.round && finish && !*finish && coop.idle <= 20 &&
               (people[from].flags & PRESENT) && (v[0].num == 1 || v[0].num == 3 || v[0].num == 5)) {
        *finish = (int32_t)v[0].num;
        ended_by(from, coop_name_of(from));
    } else if (msg == USE && (host || from == NX_NET_HOST_ID))
        coop_hear_use(from, v);
    else if (msg == RIDE && (host || from == NX_NET_HOST_ID))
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
    finish = nx_engine_gd_global(nx_addr_of("level.end"), sizeof *finish, 1);
    coop.idle = tick ? 0 : coop.idle < 1000 ? coop.idle + 1 : coop.idle;
    if (coop.wire < 0 || (state != NX_NET_HOSTING && state != NX_NET_JOINED)) {
        if (coop.joined) {
            for (int i = 1; i <= NX_NET_PEERS_MAX; ++i)
                nx_coop_left(i);
            coop_beasts_release();
            coop_doors_release();
            memset(&coop.host, 0, sizeof coop.host);
            coop.joined = coop.moves = 0;
        }
        return;
    }
    coop.joined = 1;
    if (same_map && finish && *finish != coop.level_end) {
        if (*finish && presser.id && coop.ticks - presser.at < 3)
            ended_by(presser.id, presser.name);
        nx_net_value ending[2] = {{.num = *finish & 255}, {.num = coop.round}};
        if (!*finish || nx_net_send(coop.net, coop.wire, host ? NX_NET_TO_ALL : NX_NET_HOST_ID, ENDED, ending, 2))
            coop.level_end = *finish;
    }
    coop_share_people(same_map);
    if (!tick || !same_map)
        return;
    ++coop.ticks;
    coop_show_people(same_map);
    coop_show_shots();
    coop_doors_frame();
    size_t n = nx_engine_actors(known, coop.ticks % SLICES, SLICES, seen, NX_COUNT(seen));
    for (size_t i = 0; i < n; ++i) {
        nx_actor self;
        if (coop_door(seen[i].kind) && coop_local_player(&self) && coop_apart(self.pos, seen[i].start) < 320 * 320)
            coop_tell_ride(&seen[i]);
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
