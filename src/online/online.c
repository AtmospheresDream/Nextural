#include "nx_online.h"
#include "net_int.h"
#include "nx_call.h"
#include "nx_online_keys.h"
#include "nx_turn.h"

#include <stdio.h>
#include <string.h>
#include <time.h>
#ifdef _WIN32
#include <windows.h>
#else
#include <pthread.h>
#endif

enum {
    NAP = 20,
    LONG_NAP = 100,
    BUSY_FOR = 12000,
    AGAIN = 10000,
    KNOCK_AGAIN = 12000,
    AWAY_LIMIT = 60000,
    NEW_CODES = 2,
    SLEPT = 10,
    CALL_LIMIT = 15000,
    SIGN_LIMIT = 3000,
    SIGN_AGAIN = 60000,
    SIGN_FRESH = 43200000,
    CLOSE_LIMIT = 2000,
    RATE_LIMIT = 12000,
    WAIT_GAP = 2000,
    WAIT_BURST = 20000,
    SETTLED = 60000,
    ROUNDS = 2,
    STUNS = 4,
    GONE = -100,
    MARK = 16,
    ROW = 12 + NX_WAYS_LEN,
    LOOK_EVERY = 250,
    STEAM_WARM = 12000,
    STEAM_GONE = 1000,
    STEAM_LOST = 2000,
    SEAT_GAP = 200,
    RELAY_AGAIN = 300000,
    RELAY_SOON = 60000,
    RELAY_GAP = 10000,
    RELAY_KEEP = 10000,
    RELAY_SPARE = 3600000,
    FLOOD_LOOK = 10000,
    FLOOD_BYTES = 10000000,
    FLOOD_REST = 600000,
    EARLY = NX_NET_PEERS_MAX - 1,
    EARLY_LIMIT = 30000,
    USED_UP = 402,
    OLD_ROOM = 426,
#ifdef NX_ONLINE_TEST
    HOST_PORT = 0
#else
    HOST_PORT = NX_NET_DEFAULT_PORT
#endif
};
typedef enum { NOTHING, PREPARE, PROVEN, ENTER } wish;

typedef struct plan {
    int role, signed_only, direct, old, way, retried, renewed, moved, returning;
    char code[NX_CODE_LEN + 1];
    uint8_t key[16];
    nx_place place;
} plan;

static const uint32_t OLD_GUEST = 1u << 31;
static const unsigned quiet_for[] = {3000, 5000, 9000};
static const unsigned back_after[] = {1000, 3000, 8000, 15000, 30000};

static struct {
    nxn_lock *lock;
    nx_net *net;
    int alive, quit, over, renew, steam, seat, left;
    uint64_t self;
    wish wish;
    uint8_t key[16], nonce[16], older[16], mark[MARK], pub[NX_PUBLIC_LEN], proof[NX_PROOF_LEN];
    int has_proof;
    uint64_t sign_at;
    nx_place place;
    uint32_t reached;
    uint16_t port;
    nx_online_view view;
    nx_way_guests guests;
    uint8_t met[NX_WAY_GUESTS];
} s;

static struct {
    plan now, next;
    int start, entered, tries;
    uint64_t again_at, joined_at, steam_off;
} m;

static struct {
    int on;
    uint64_t look_at;
} warm;

static plan p;
static nx_secrets secrets;
static nx_way *way;
static uint64_t busy_at;
static int slept;
static nx_place stuns[STUNS];
static size_t stun_count;

static struct {
    nx_turn *turn;
    nx_place at, servers[NX_TURN_SERVERS];
    nx_place extra_server;
    uint16_t extra;
    uint64_t retry_at;
    size_t count;
    nx_credential who;
    uint8_t room[16];
    uint64_t ends, keep_at, look_at, thrown;
} relay;

static void take(void) { nxn_lock_take(s.lock); }
static void drop(void) { nxn_lock_drop(s.lock); }

static void nap(unsigned ms)
{
#ifdef _WIN32
    Sleep(ms);
#else
    struct timespec t = {0, (long)ms * 1000000};
    nanosleep(&t, NULL);
#endif
}

static int same(nx_place a, nx_place b) { return a.ip == b.ip && a.port == b.port; }

static void show(nx_online_step step, nx_online_why why)
{
    take();
    if (!s.quit) {
        s.view.step = step;
        s.view.why = why;
        if (step == NX_ONLINE_WAITING || !s.view.host)
            nx_code_show(p.code, s.view.code);
    }
    drop();
}

static void show_way(int kind)
{
    take();
    if (!s.quit)
        s.view.way = kind;
    drop();
    show(NX_ONLINE_OPENING, NX_WHY_NONE);
}

static void lacks(nx_online_lack lack)
{
    take();
    s.view.lack = lack;
    drop();
}

static void fail(nx_online_why why)
{
    show(NX_ONLINE_FAILED, why);
    take();
    s.over = !s.quit;
    drop();
}

static void parting(void)
{
    nx_turn_out out[NX_NET_RELAY_SLOTS];
    int n = nx_turn_end(relay.turn, out, NX_NET_RELAY_SLOTS);
    nx_net_last(s.net, 0, 0, NULL, 0);
    for (int i = 0; i < n; ++i)
        nx_net_last(s.net, out[i].to.ip, out[i].to.port, out[i].data, out[i].len);
}

static void keep(uint64_t now)
{
    uint16_t channels[NX_NET_LINES];
    nx_place servers[NX_NET_RELAY_SLOTS];
    int n = nx_net_channels(s.net, channels, NX_NET_LINES);
    for (int i = 0; i < n; ++i)
        nx_turn_keep(relay.turn, channels[i], now);
    n = nx_turn_servers(relay.turn, servers, NX_NET_RELAY_SLOTS);
    for (int i = 0; i < n; ++i)
        nx_net_relay(s.net, servers[i].ip, servers[i].port);
    parting();
    relay.keep_at = now + RELAY_KEEP;
}

static int pump(void)
{
    static time_t last;
    time_t wall = time(NULL);
    nx_net_small in;
    nx_way_out out;
    nx_turn_out turned;
    uint64_t now = nx_net_now_ms();
    int quit;
    slept |= wall - last > SLEPT;
    last = wall;
    take();
    for (int i = 0; s.net && i < 64 && nx_net_take_small(s.net, &in); ++i) {
        nx_place from = {in.ip, in.port};
        if (relay.turn)
            nx_turn_feed(relay.turn, from, in.data, in.len, now);
        if (way)
            nx_way_feed(way, from, in.data, in.len, now);
        if (in.len == NX_OPEN_LEN)
            busy_at = now;
    }
    for (int i = 0; way && s.net && i < 256 && nx_way_next(way, now, &out); ++i)
        nx_net_send_small(s.net, out.to.ip, out.to.port, out.data, out.len);
    if (relay.turn && s.net && p.role == NX_ROLE_HOST) {
        if (!relay.extra)
            relay.extra = nx_turn_extra(relay.turn, now, &relay.extra_server);
        if (relay.extra && now >= relay.retry_at) {
            if (nxn_relay_extra(s.net, relay.extra, relay.extra_server.ip, relay.extra_server.port))
                relay.extra = 0;
            else
                relay.retry_at = now + LOOK_EVERY;
        }
    }
    for (int i = 0; relay.turn && s.net && i < 256 && nx_turn_next(relay.turn, now, &turned); ++i)
        nx_net_send_small(s.net, turned.to.ip, turned.to.port, turned.data, turned.len);
    if (relay.at.ip && s.net && now >= relay.keep_at)
        keep(now);
    quit = s.quit;
    drop();
    nap(now - busy_at < BUSY_FOR ? NAP : LONG_NAP);
    return !quit;
}

static int rest(unsigned ms)
{
    uint64_t start = nx_net_now_ms();
    while (nx_net_now_ms() - start < ms)
        if (!pump())
            return 0;
    return 1;
}

static int ask_main(wish w)
{
    take();
    s.wish = w;
    drop();
    for (;;) {
        int done;
        take();
        done = s.wish == NOTHING;
        drop();
        if (!pump())
            return 0;
        if (done)
            return 1;
    }
}

static int call(nx_call_kind kind, const void *body, size_t size, uint8_t *answer, size_t *len, unsigned limit)
{
    uint64_t start = nx_net_now_ms();
    int status = nx_call_start(NX_LANE_SHORT, kind, body, size);
    *len = 0;
    if (status <= 0)
        return status ? status : NX_CALL_NO_WAY;
    while (!(status = nx_call_look(NX_LANE_SHORT, answer, len))) {
        int stay = pump();
        if (stay && nx_net_now_ms() - start < limit)
            continue;
        nx_call_stop(NX_LANE_SHORT);
        return stay ? NX_CALL_NO_WAY : GONE;
    }
    return status;
}

static int hopeless(int status) { return status == NX_CALL_NO_TOOL || status == NX_CALL_TOO_OLD || status == NX_CALL_NO_FIT; }

static nx_online_why why_of(int status)
{
    return status == NX_CALL_NO_TOOL        ? NX_WHY_NO_TOOL
           : status == NX_CALL_TOO_OLD      ? NX_WHY_TOO_OLD
           : status == NX_CALL_NO_FIT       ? NX_WHY_NO_FIT
           : status == 429 || status == 503 ? NX_WHY_BUSY
                                            : NX_WHY_NO_SERVICE;
}

static size_t find_places(nx_call_kind kind, nx_place *out, size_t cap, uint16_t port, int *status)
{
    uint8_t answer[NX_CALL_ANSWER_MAX];
    size_t len, n = 0;
    *status = call(kind, NULL, 0, answer, &len, CALL_LIMIT);
    for (; *status == 200 && n < len / 4 && n < cap; ++n) {
        const uint8_t *ip = answer + 4 * n;
        out[n] = (nx_place){(uint32_t)ip[0] << 24 | (uint32_t)ip[1] << 16 | (uint32_t)ip[2] << 8 | ip[3], port};
    }
    if (*status == 200 && !n)
        *status = NX_CALL_BAD;
    return n;
}

static int find_stun(void)
{
    int status = 200;
    if (!stun_count)
        stun_count = find_places(NX_CALL_STUN_NAME, stuns, STUNS, NX_ONLINE_STUN_PORT, &status);
    return status;
}

static void relay_drop(void)
{
    nx_turn_out out[NX_NET_RELAY_SLOTS];
    int n = nx_turn_end(relay.turn, out, NX_NET_RELAY_SLOTS);
    take();
    if (s.net && !s.quit) {
        for (int i = 0; i < n; ++i)
            nx_net_send_small(s.net, out[i].to.ip, out[i].to.port, out[i].data, out[i].len);
        nx_net_relay(s.net, 0, 0);
        nx_net_last(s.net, 0, 0, NULL, 0);
    }
    drop();
    nx_turn_stop(relay.turn);
    relay.turn = NULL;
    relay.extra = 0;
    relay.retry_at = 0;
    relay.at = (nx_place){0, 0};
}

static nx_turn_state relay_look(void)
{
    nx_place at;
    nx_turn_state state = nx_turn_look(relay.turn, &at);
    if (state == NX_TURN_READY)
        relay.at = at;
    if (state == NX_TURN_REFUSED || state == NX_TURN_LOST)
        relay.ends = 0;
    return state;
}

static int relay_opens(void)
{
    nx_turn_state state;
    if (!relay.turn && !(relay.turn = nx_turn_start(relay.servers, relay.count, &relay.who, nx_net_now_ms())))
        return NX_CALL_BAD;
    busy_at = nx_net_now_ms();
    while ((state = relay_look()) == NX_TURN_ASKING)
        if (!pump())
            return GONE;
    if (state == NX_TURN_READY)
        return 200;
    relay_drop();
    return state == NX_TURN_SILENT ? NX_CALL_NO_WAY : NX_CALL_BAD;
}

static int relay_up(const uint8_t *token)
{
    uint8_t body[48] = {0}, answer[NX_CALL_ANSWER_MAX];
    size_t len;
    int status = 200;
    if (memcmp(relay.room, secrets.room, sizeof relay.room)) {
        memcpy(relay.room, secrets.room, sizeof relay.room);
        relay.ends = 0;
    }
    if (!relay.count) {
        relay.count = find_places(NX_CALL_TURN_NAME, relay.servers, NX_TURN_SERVERS / 2, NX_ONLINE_TURN_PORT, &status);
        for (size_t i = 0, n = relay.count; i < n; ++i)
            relay.servers[relay.count++] = (nx_place){relay.servers[i].ip, NX_ONLINE_TURN_PORT_2};
    }
    if (status != 200 || ((relay.turn || nx_net_now_ms() + RELAY_SPARE < relay.ends) && (status = relay_opens()) != NX_CALL_BAD))
        return status;
    relay.ends = 0;
    memcpy(body, secrets.room, 16);
    if (token)
        memcpy(body + 16, token, 32);
    status = call(NX_CALL_RELAY, body, sizeof body, answer, &len, CALL_LIMIT);
    if (status != 200)
        return status;
    if (!nx_credential_read(answer, len, &relay.who))
        return NX_CALL_BAD;
    relay.ends = nx_net_now_ms() + relay.who.seconds * 1000ull;
    relay.look_at = nx_net_now_ms();
    return relay_opens();
}

static int sign(int role, const uint8_t nonce[16])
{
    uint8_t body[NX_TOKEN_LEN + NX_BIND_LEN], answer[NX_CALL_ANSWER_MAX];
    size_t len;
    int status;
    if (!nx_link_token(body))
        return 0;
    take();
    nx_proof_bind(p.key, role, nonce, s.pub, body + NX_TOKEN_LEN);
    drop();
    status = call(NX_CALL_SIGN, body, sizeof body, answer, &len, SIGN_LIMIT);
    if (status == 429 && role == NX_ROLE_GUEST && !p.old) {
        show(NX_ONLINE_KNOCKING, NX_WHY_BUSY);
        status = rest(RATE_LIMIT) ? call(NX_CALL_SIGN, body, sizeof body, answer, &len, SIGN_LIMIT) : GONE;
    }
    memset(body, 0, sizeof body);
    if (status == 410) {
        nx_link_refused();
        take();
        s.view.unlinked = !s.quit;
        drop();
    }
    if (status == 200 && len != NX_PROOF_LEN)
        status = NX_CALL_BAD;
    if (status == 200) {
        take();
        memcpy(s.proof, answer, NX_PROOF_LEN);
        s.has_proof = 1;
        drop();
    }
    return status;
}

static int steam_now(uint64_t *self)
{
    int state;
    take();
    state = s.steam;
    *self = s.self;
    drop();
    return state;
}

static void warming(int on)
{
    take();
    s.view.warming = on && !s.quit;
    drop();
}

static int steam_ready(uint64_t *self)
{
    uint64_t start = nx_net_now_ms();
    int state, stay = 1;
    while (stay && (state = steam_now(self)) == NX_STEAM_WARMING && nx_net_now_ms() - start < STEAM_WARM) {
        warming(1);
        stay = pump();
    }
    warming(0);
    return stay ? state : GONE;
}

static nx_online_lack lack_of(int steam) { return steam == NX_STEAM_OFF ? NX_LACK_STEAM : NX_LACK_READY; }

static nx_place home(void)
{
    nx_place at;
    take();
    at.port = s.port;
    drop();
    at.ip = nx_net_own_ip();
    return nx_place_home(at) ? at : (nx_place){0, 0};
}

static int line_add(int kind, const uint32_t household[2], const uint8_t guest[16], uint64_t steam, nx_place relayed, nx_place *out)
{
    nx_net_line line = {.way = kind, .number = household[0] & ~OLD_GUEST, .before = household[1], .steam = steam};
    uint64_t now = nx_net_now_ms();
    int added;
    memcpy(line.nonce, guest, sizeof line.nonce);
    if (kind == NX_NET_RELAY) {
        nx_place server;
        if (!relay.turn || !(line.channel = nx_turn_bind(relay.turn, relayed, now, &server)))
            return 0;
        line.server_ip = server.ip;
        line.server_port = server.port;
    }
    take();
    if (kind == NX_NET_RELAY && s.net)
        nx_net_relay(s.net, line.server_ip, line.server_port);
    added = s.net && nx_net_line_add(s.net, &line, now, &out->ip, &out->port);
    drop();
    return added;
}

static unsigned later(int status, unsigned *fails)
{
    unsigned ms = *fails < 4 ? 2000u << *fails : 30000u;
    ++*fails;
    return status == 429 ? RATE_LIMIT : ms;
}

typedef struct room {
    uint8_t token[32];
    nx_ways offer;
    uint32_t after;
    unsigned changes, fails, lost;
    int opened, ready, stale, waiting, needs, refused;
    uint64_t open_at, wait_at, waits_due, relay_at, self, steam_at;
    nx_online_why why;
    struct {
        uint32_t household[2];
        uint8_t sealed[NX_WAYS_LEN];
        uint64_t at;
    } early[EARLY];
    unsigned earlies;
} room;

static int open_room(room *r)
{
    uint8_t body[NX_CALL_BODY_MAX] = {0}, answer[NX_CALL_ANSWER_MAX];
    size_t len;
    int status;
    if (!r->opened)
        show(NX_ONLINE_SERVICE, r->why);
    if (nx_net_random(r->offer.nonce, sizeof r->offer.nonce))
        return 1;
    memcpy(body, secrets.room, 16);
    memcpy(body + 16, r->token, 32);
    nx_ways_seal(&secrets, NX_ROLE_HOST, &r->offer, body + 48);
    if (r->offer.ways & NX_WAYS_RELAY) {
        nx_offer old = {.places = {r->offer.relay}};
        memcpy(old.nonce, r->offer.nonce, sizeof old.nonce);
        nx_offer_seal(&secrets, NX_ROLE_HOST, &old, body + 48 + NX_WAYS_LEN);
    }
    status = call(NX_CALL_OPEN, body, 48 + NX_WAYS_LEN + NX_OFFER_LEN, answer, &len, CALL_LIMIT);
    if (status == GONE)
        return 0;
    if (status == 204) {
        r->opened = 1;
        r->stale = 0;
        r->fails = 0;
        r->why = NX_WHY_NONE;
        take();
        s.renew = 0;
        drop();
    } else if (status == 409 && (r->opened || p.renewed < NEW_CODES)) {
        take();
        s.renew = r->opened ? 2 : 1;
        drop();
        r->why = r->opened ? NX_WHY_OLD_CODE : NX_WHY_NONE;
        r->open_at = nx_net_now_ms() + AGAIN;
    } else {
        r->why = why_of(status);
        r->open_at = nx_net_now_ms() + later(status, &r->fails);
    }
    return 1;
}

static void hear_guest(room *r, const uint32_t household[2], const uint8_t *sealed, uint64_t now)
{
    nx_offer offer = {.places = {{0, 0}}}, old;
    nx_ways guest = {.ways = 0};
    if (*household & OLD_GUEST) {
        if (!nx_offer_open(&secrets, NX_ROLE_GUEST, sealed, &old) || !nx_place_public(old.places[0]))
            return;
        memcpy(guest.nonce, old.nonce, sizeof guest.nonce);
        guest.ways = NX_WAYS_RELAY;
        guest.relay = old.places[0];
        take();
        s.view.older += memcmp(s.older, old.nonce, sizeof s.older) != 0;
        memcpy(s.older, old.nonce, sizeof s.older);
        drop();
    } else if (!nx_ways_open(&secrets, NX_ROLE_GUEST, sealed, &guest)) {
        return;
    }
    if (guest.ways == NX_WAYS_RELAY && !relay.turn) {
        r->needs = 1;
        memcpy(r->early[r->earlies % EARLY].household, household, sizeof r->early->household);
        memcpy(r->early[r->earlies % EARLY].sealed, sealed, NX_WAYS_LEN);
        r->early[r->earlies++ % EARLY].at = now;
        return;
    }
    if (nx_way_knows(way, guest.nonce))
        return;
    memcpy(offer.nonce, guest.nonce, sizeof offer.nonce);
    if (guest.ways == NX_WAYS_DIRECT && p.direct) {
        offer.places[0] = guest.open;
        offer.places[1] = guest.home;
        take();
        if (s.net)
            nx_net_household(s.net, guest.nonce, *household, household[1]);
        drop();
    } else if (guest.ways == NX_WAYS_DIRECT || (guest.ways == NX_WAYS_STEAM && (!r->self || guest.steam == r->self)) ||
               !line_add(guest.ways == NX_WAYS_STEAM ? NX_NET_STEAM : NX_NET_RELAY, household, guest.nonce, guest.steam,
                         guest.relay, &offer.places[0])) {
        return;
    }
    if (nx_way_meet(way, &offer, now))
        busy_at = now;
}

static void hear_early(room *r, uint64_t now)
{
    for (unsigned i = r->earlies < EARLY ? 0 : r->earlies - EARLY; i < r->earlies; ++i)
        if (now - r->early[i % EARLY].at < EARLY_LIMIT)
            hear_guest(r, r->early[i % EARLY].household, r->early[i % EARLY].sealed, now);
    r->earlies = 0;
}

static void wait_room(room *r, uint64_t now)
{
    uint8_t body[52 + MARK], answer[NX_CALL_ANSWER_MAX];
    size_t len = 0;
    int status;
    if (r->waiting) {
        status = nx_call_look(NX_LANE_WAIT, answer, &len);
        if (!status)
            return;
        r->waiting = 0;
        if (status == 200 || status == 204) {
            r->fails = r->lost = 0;
            r->why = NX_WHY_NONE;
            for (size_t at = 0; status == 200 && at + ROW <= len; at += ROW) {
                uint32_t row[3];
                memcpy(row, answer + at, sizeof row);
                if (row[0] > r->after)
                    r->after = row[0];
                hear_guest(r, row + 1, answer + at + sizeof row, now);
            }
        } else if (status == 404) {
            r->stale = 1;
            r->open_at = r->lost ? now + later(status, &r->lost) : now;
            r->lost += !r->lost;
        } else {
            r->wait_at = now + later(status, &r->fails);
            if (r->fails > 1)
                r->why = why_of(status);
        }
    }
    if (r->opened && !r->stale && now >= r->wait_at && now + WAIT_BURST >= r->waits_due) {
        memcpy(body, secrets.room, 16);
        memcpy(body + 16, r->token, 32);
        memcpy(body + 48, &r->after, 4);
        take();
        memcpy(body + 52, s.mark, MARK);
        drop();
        status = nx_call_start(NX_LANE_WAIT, NX_CALL_WAIT, body, sizeof body);
        r->waiting = status > 0;
        r->waits_due = (r->waits_due > now ? r->waits_due : now) + WAIT_GAP;
        if (!r->waiting) {
            r->why = why_of(status);
            r->wait_at = now + AGAIN;
        }
    }
}

static void close_room(const room *r)
{
    uint8_t body[48], answer[NX_CALL_ANSWER_MAX];
    uint64_t start = nx_net_now_ms();
    size_t len;
    memcpy(body, secrets.room, 16);
    memcpy(body + 16, r->token, 32);
    if (nx_call_start(NX_LANE_SHORT, NX_CALL_CLOSE, body, sizeof body) <= 0)
        return;
    while (!nx_call_look(NX_LANE_SHORT, answer, &len))
        if (nx_net_now_ms() - start < CLOSE_LIMIT) {
            nap(NAP);
        } else {
            nx_call_stop(NX_LANE_SHORT);
            break;
        }
}

static void watch_steam(room *r, uint64_t now)
{
    uint64_t self;
    if (steam_now(&self) != NX_STEAM_OFF)
        r->steam_at = now;
    if (self || now - r->steam_at >= STEAM_GONE)
        r->self = self;
}

static int watch_relay(room *r, uint64_t now)
{
    int status, flood = 0;
    if (relay.turn && now - relay.look_at >= FLOOD_LOOK) {
        relay.look_at = now;
        take();
        flood = s.net && nx_net_stray(s.net) > FLOOD_BYTES && (!relay.thrown || now - relay.thrown >= FLOOD_REST);
        drop();
    }
    if (relay.turn && (flood || relay_look() > NX_TURN_READY)) {
        relay_drop();
        r->needs = 1;
        if (flood)
            r->relay_at = relay.thrown = now;
    }
    if (!r->self && r->opened)
        r->needs = 1;
    if (!r->needs || relay.turn || now < r->relay_at)
        return 1;
    status = relay_up(r->token);
    if (status == GONE)
        return 0;
    r->needs = 0;
    r->refused = status == 200 ? 0 : status;
    r->relay_at = nx_net_now_ms() + (status == 200 ? RELAY_GAP : status == USED_UP || status == 503 || r->offer.ways & (NX_WAYS_STEAM | NX_WAYS_DIRECT) ? RELAY_AGAIN : RELAY_SOON);
    return 1;
}

static nx_online_why no_way(int status)
{
    return status == USED_UP ? NX_WHY_USED_UP : hopeless(status) || status == 429 ? why_of(status) : NX_WHY_NO_WAY;
}

static void start_anew(room *r, uint64_t now)
{
    nx_call_stop(NX_LANE_WAIT);
    r->waiting = 0;
    r->stale = 1;
    r->open_at = r->wait_at = now;
}

static void write_offer(room *r, nx_place mine, uint64_t now)
{
    nx_ways next = {.steam = r->self, .relay = relay.at};
    next.ways = (uint8_t)((r->self ? NX_WAYS_STEAM : 0) | (relay.at.ip ? NX_WAYS_RELAY : 0));
    if (p.direct && nx_place_public(mine)) {
        next.ways |= NX_WAYS_DIRECT;
        next.open = mine;
        next.home = home();
    }
    if (next.ways && !relay.at.ip && r->refused)
        next.ways |= NX_WAYS_NO_RELAY;
    if (next.ways == r->offer.ways && next.steam == r->offer.steam && same(next.relay, r->offer.relay) &&
        same(next.open, r->offer.open) && same(next.home, r->offer.home))
        return;
    int lost = r->offer.relay.ip && !same(next.relay, r->offer.relay);
    r->offer = next;
    r->stale = 1;
    r->open_at = now;
    if (lost)
        start_anew(r, now);
}

static int prepare_host(void)
{
    uint64_t self;
    int status;
    if (!ask_main(PREPARE))
        return 0;
    if (p.direct) {
        nx_place mine;
        unsigned changes;
        show(NX_ONLINE_ADDRESS, NX_WHY_NONE);
        if ((status = find_stun()) == GONE)
            return 0;
        way = nx_way_start(NX_ROLE_HOST, &secrets, NULL, stuns, stun_count, NX_WAY_LIMIT_MS, nx_net_now_ms());
        while (way && nx_way_look(way, &mine, &changes) == NX_WAY_ASKING)
            if (!pump())
                return 0;
        show(NX_ONLINE_STARTING, NX_WHY_NONE);
    } else {
        way = nx_way_start(NX_ROLE_HOST, &secrets, NULL, NULL, 0, NX_WAY_LIMIT_MS, nx_net_now_ms());
    }
    return way && steam_ready(&self) != GONE;
}

static void host(void)
{
    static const uint8_t zeros[16];
    room r = {.stale = 1};
    if (nx_net_random(r.token, sizeof r.token)) {
        fail(NX_WHY_NO_ADDRESS);
        return;
    }
    if (!prepare_host())
        return;
    slept = 0;
    while (pump()) {
        uint64_t now = nx_net_now_ms();
        int woke = slept;
        nx_place mine;
        unsigned changes;
        slept = 0;
        nx_way_look(way, &mine, &changes);
        watch_steam(&r, now);
        if (!watch_relay(&r, now))
            break;
        write_offer(&r, mine, now);
        if (relay.turn)
            hear_early(&r, now);
        if (changes != r.changes || (woke && r.opened)) {
            r.changes = changes;
            start_anew(&r, now);
        }
        take();
        int sign_due = woke || now >= s.sign_at;
        if (!s.quit) {
            s.reached = p.direct ? mine.ip : 0;
            for (int i = 0; i < s.guests.count; ++i)
                if (s.met[i])
                    nx_way_met(way, s.guests.nonces[i]);
            memset(s.met, 0, sizeof s.met);
            nx_way_list(way, now, &s.guests);
        }
        drop();
        if (r.stale && now >= r.open_at && !open_room(&r))
            break;
        r.ready |= r.opened && !r.stale && r.offer.ways;
        if (r.ready)
            wait_room(&r, now);
        if (r.opened && !r.offer.ways) {
            uint64_t self;
            lacks(lack_of(steam_now(&self)));
            show(r.ready ? NX_ONLINE_WAITING : NX_ONLINE_STARTING, r.why ? r.why : r.refused ? no_way(r.refused) : NX_WHY_NONE);
        } else {
            show(r.ready ? NX_ONLINE_WAITING : r.opened ? NX_ONLINE_STARTING : NX_ONLINE_SERVICE, r.why);
        }
        if (sign_due && nx_link_linked()) {
            int signed_now = sign(NX_ROLE_HOST, zeros) == 200;
            take();
            s.sign_at = now + (signed_now ? SIGN_FRESH : SIGN_AGAIN);
            drop();
            if (signed_now && !ask_main(PROVEN))
                break;
        }
    }
    nx_call_stop(NX_LANE_WAIT);
    if (r.opened)
        close_room(&r);
    memset(&r, 0, sizeof r);
}

static void no_room(int status)
{
    fail(status == 404        ? NX_WHY_NO_GAME
         : status == 409      ? NX_WHY_GAME_FULL
         : status == OLD_ROOM ? NX_WHY_OLD_HOST
                              : why_of(status));
}

static int knock(const nx_ways *mine, int *waiting, nx_ways *host)
{
    uint8_t body[16 + NX_WAYS_LEN], answer[NX_CALL_ANSWER_MAX];
    uint64_t start = nx_net_now_ms();
    size_t len;
    memcpy(body, secrets.room, 16);
    nx_ways_seal(&secrets, NX_ROLE_GUEST, mine, body + 16);
    for (int failures = 0, away = 0;;) {
        int status = call(NX_CALL_KNOCK, body, sizeof body, answer, &len, CALL_LIMIT);
        if (status == GONE)
            return 0;
        if (status == 200 && len == 1 + NX_WAYS_LEN) {
            *waiting = answer[0];
            if (nx_ways_open(&secrets, NX_ROLE_HOST, answer + 1, host))
                return 1;
            away = 1;
        }
        if (away && (status == 200 || status == 429)) {
            if (nx_net_now_ms() - start >= AWAY_LIMIT) {
                fail(NX_WHY_HOST_AWAY);
                return 0;
            }
            show(NX_ONLINE_OPENING, NX_WHY_HOST_AWAY);
            if (!rest(KNOCK_AGAIN))
                return 0;
            continue;
        }
        if (p.returning && (status == 429 || status == 409) && nx_net_now_ms() - start < 65000) {
            show(NX_ONLINE_KNOCKING, NX_WHY_BUSY);
            if (!rest(status == 429 ? RATE_LIMIT : 2500u + 8u * mine->nonce[0]))
                return 0;
            show(NX_ONLINE_KNOCKING, NX_WHY_NONE);
            continue;
        }
        if (failures++ || (status > 0 && status != 404 && status != 409 && status != 429 && status != 503) ||
            hopeless(status)) {
            no_room(status);
            return 0;
        }
        if (status == 429)
            show(NX_ONLINE_KNOCKING, NX_WHY_BUSY);
        if (!rest(status == 429 ? RATE_LIMIT : 2000))
            return 0;
        show(NX_ONLINE_KNOCKING, NX_WHY_NONE);
    }
}

static int host_left_steam(void)
{
    uint8_t body[16 + NX_WAYS_LEN], answer[NX_CALL_ANSWER_MAX];
    nx_ways none = {.ways = 0}, host;
    size_t len;
    if (nx_net_random(none.nonce, sizeof none.nonce))
        return 0;
    memcpy(body, secrets.room, 16);
    nx_ways_seal(&secrets, NX_ROLE_GUEST, &none, body + 16);
    return call(NX_CALL_KNOCK, body, sizeof body, answer, &len, CALL_LIMIT) == 200 && len == 1 + NX_WAYS_LEN &&
           nx_ways_open(&secrets, NX_ROLE_HOST, answer + 1, &host) && !(host.ways & NX_WAYS_STEAM);
}

static void watch_host(unsigned *asked)
{
    uint64_t quiet = 0;
    int seat, left;
    take();
    seat = s.steam == NX_STEAM_READY && s.net ? s.seat : 0;
    if (seat)
        quiet = nx_net_quiet(s.net);
    drop();
    if (seat && way) {
        nx_way_stop(way);
        way = NULL;
    }
    if (quiet < *quiet_for)
        *asked = 0;
    if (*asked == sizeof quiet_for / sizeof *quiet_for || quiet < quiet_for[*asked] + (unsigned)seat * SEAT_GAP)
        return;
    ++*asked;
    left = host_left_steam();
    take();
    s.left = left;
    drop();
}

static void enter(nx_place place)
{
    unsigned asked = 0;
    take();
    s.place = place;
    drop();
    show(NX_ONLINE_JOINING, NX_WHY_NONE);
    if (ask_main(ENTER))
        while (pump())
            watch_host(&asked);
}

typedef struct search {
    nx_ways host;
    int waiting, heard, tried, relay;
    uint64_t self;
} search;

static int fresh_nonce(uint8_t nonce[16])
{
    if (nx_net_random(nonce, 16)) {
        fail(NX_WHY_NO_ADDRESS);
        return 0;
    }
    take();
    memcpy(s.nonce, nonce, 16);
    s.has_proof = 0;
    drop();
    return ask_main(PREPARE);
}

static int ask_first(search *f)
{
    nx_ways none = {.ways = 0};
    if (!f->heard && (!fresh_nonce(none.nonce) || !knock(&none, &f->waiting, &f->host)))
        return 0;
    return f->heard = 1;
}

static int there(search *f, int kind)
{
    uint64_t self;
    if (kind == NX_NET_DIRECT) {
        int status;
        if (!ask_first(f))
            return GONE;
        if (!(f->host.ways & NX_WAYS_DIRECT))
            return 0;
        status = find_stun();
        return status == GONE ? GONE : status == 200;
    }
    if (kind == NX_NET_STEAM) {
        int state = steam_ready(&self);
        if (state == GONE)
            return GONE;
        f->self = self;
        if (state != NX_STEAM_READY)
            lacks(lack_of(state));
        else if (f->heard && !(f->host.ways & NX_WAYS_STEAM))
            lacks(NX_LACK_THEIRS);
        return state == NX_STEAM_READY && (!f->heard || f->host.ways & NX_WAYS_STEAM);
    }
    show_way(NX_NET_RELAY);
    f->relay = relay_up(NULL);
    if (f->relay == 404 && !rest(2000))
        return GONE;
    if (f->relay == 404)
        f->relay = relay_up(NULL);
    if (f->relay == 404 || f->relay == OLD_ROOM) {
        no_room(f->relay);
        return GONE;
    }
    return f->relay == GONE ? GONE : f->relay == 200;
}

static int ask_for(search *f, int kind, const nx_ways *mine)
{
    static const unsigned waits[] = {2000, 4000, 8000};
    for (size_t i = 0;; ++i) {
        if (!knock(mine, &f->waiting, &f->host))
            return GONE;
        f->heard = 1;
        if (kind == NX_NET_STEAM && (!(f->host.ways & NX_WAYS_STEAM) || f->host.steam == f->self)) {
            lacks(f->host.ways & NX_WAYS_STEAM ? NX_LACK_SECOND : NX_LACK_THEIRS);
            return 0;
        }
        if (kind != NX_NET_RELAY || f->host.ways & (NX_WAYS_RELAY | NX_WAYS_NO_RELAY) || i == sizeof waits / sizeof *waits)
            return (f->host.ways & mine->ways) != 0;
        show_way(kind);
        if (!rest(waits[i]))
            return GONE;
    }
}

static int try_way(search *f, int kind)
{
    int could = there(f, kind);
    int rounds = kind == NX_NET_STEAM ? 1 : ROUNDS;
    nx_place previous = {0, 0};
    for (int round = 0; could == 1 && round < rounds; ++round) {
        const int bare = kind != NX_NET_DIRECT;
        nx_ways mine = {.ways = kind == NX_NET_STEAM ? NX_WAYS_STEAM : bare ? NX_WAYS_RELAY : NX_WAYS_DIRECT};
        nx_offer offer = {.places = {{0, 0}}};
        nx_place place;
        unsigned changes;
        nx_way_stop(way);
        way = NULL;
        if (!fresh_nonce(mine.nonce))
            return GONE;
        busy_at = nx_net_now_ms();
        way = nx_way_start(NX_ROLE_GUEST, &secrets, mine.nonce, bare ? NULL : stuns, bare ? 0 : stun_count,
                           kind == NX_NET_STEAM ? NX_WAY_STEAM_MS : NX_WAY_LIMIT_MS, busy_at);
        if (!way)
            fail(NX_WHY_NO_ADDRESS);
        if (!way || sign(NX_ROLE_GUEST, mine.nonce) == GONE)
            return GONE;
        while (nx_way_look(way, &place, &changes) == NX_WAY_ASKING)
            if (!pump())
                return GONE;
        if (kind == NX_NET_STEAM)
            mine.steam = f->self;
        else if (kind == NX_NET_RELAY)
            mine.relay = relay.at;
        else
            mine.home = home();
        mine.open = bare ? mine.open : place;
        if (!bare && !nx_place_public(place)) {
            stun_count = 0;
            return 0;
        }
        show(NX_ONLINE_KNOCKING, NX_WHY_NONE);
        if ((could = ask_for(f, kind, &mine)) != 1)
            break;
        if (kind == NX_NET_RELAY) {
            if (round && !same(previous, f->host.relay) && rounds < NX_TURN_SERVERS)
                ++rounds;
            previous = f->host.relay;
        }
        memcpy(offer.nonce, f->host.nonce, sizeof offer.nonce);
        if (!bare) {
            offer.places[0] = f->host.open;
            offer.places[1] = f->host.home;
        }
        if ((bare && !line_add(kind, (const uint32_t[]){1, 1}, mine.nonce, f->host.steam, f->host.relay, &offer.places[0])) ||
            !nx_way_meet(way, &offer, nx_net_now_ms()))
            return 0;
        f->tried |= 1 << kind;
        busy_at = nx_net_now_ms();
        show_way(kind);
        if (!f->waiting)
            show(NX_ONLINE_OPENING, NX_WHY_HOST_AWAY);
        while (nx_way_look(way, &place, &changes) == NX_WAY_OPENING)
            if (!pump())
                return GONE;
        nx_way_state end = nx_way_look(way, &place, &changes);
        if (end == NX_WAY_OPEN)
            enter(place);
        else if (end == NX_WAY_FULL)
            fail(NX_WHY_GAME_FULL);
        if (end != NX_WAY_CLOSED)
            return GONE;
    }
    if (could != GONE && kind == NX_NET_DIRECT && f->heard && !(f->host.ways & NX_WAYS_DIRECT)) {
        take();
        s.view.hidden_only = 1;
        drop();
    }
    return could == GONE ? GONE : 0;
}

static void guest(void)
{
    search f = {.waiting = 1};
    uint8_t nonce[16];
    int ways[3], n = 0;
    if (!fresh_nonce(nonce))
        return;
    if (p.old) {
        int status = sign(NX_ROLE_GUEST, nonce);
        if (status == 429) {
            if (p.retried) {
                fail(NX_WHY_BUSY);
                return;
            }
            take();
            s.sign_at = nx_net_now_ms() + RATE_LIMIT;
            drop();
        }
        if (status != GONE)
            enter(p.place);
        return;
    }
    if (p.way > NX_NET_DIRECT)
        ways[n++] = p.way;
    if (p.direct)
        ways[n++] = NX_NET_DIRECT;
    for (int kind = NX_NET_STEAM; kind <= NX_NET_RELAY; ++kind)
        if (kind != p.way)
            ways[n++] = kind;
    for (int i = 0; i < n; ++i)
        if (try_way(&f, ways[i]) == GONE)
            return;
    if (!ask_first(&f))
        return;
    fail(!f.waiting                                           ? NX_WHY_HOST_AWAY
         : f.heard && f.host.ways & NX_WAYS_DIRECT && !p.direct ? NX_WHY_ASK_DIRECT
         : f.tried == 1 << NX_NET_DIRECT                        ? NX_WHY_ROUTERS
         : f.tried                                              ? NX_WHY_NOT_THROUGH
                                                                : no_way(f.relay));
}

static void work(void)
{
    busy_at = nx_net_now_ms();
    if (!p.old) {
        nx_code_secrets(p.code, &secrets);
        memcpy(p.key, secrets.key, sizeof p.key);
    }
    take();
    memcpy(s.key, p.key, sizeof s.key);
    drop();
    if (p.role == NX_ROLE_HOST)
        host();
    else
        guest();
    if (relay.turn)
        relay_drop();
    nx_way_stop(way);
    way = NULL;
    memset(&secrets, 0, sizeof secrets);
    memset(&p, 0, sizeof p);
    take();
    memset(&s.guests, 0, sizeof s.guests);
    s.alive = 0;
    drop();
}

#ifdef _WIN32
static __attribute__((force_align_arg_pointer)) DWORD WINAPI begin(LPVOID unused)
{
    (void)unused;
    work();
    return 0;
}

static int spawn(void)
{
    HANDLE h = CreateThread(NULL, 0, begin, NULL, 0, NULL);
    if (h)
        CloseHandle(h);
    return h != NULL;
}
#else
static void *begin(void *unused)
{
    (void)unused;
    work();
    return NULL;
}

static int spawn(void)
{
    pthread_t t;
    return !pthread_create(&t, NULL, begin, NULL) && !pthread_detach(t);
}
#endif

int nx_online_there(void) { return *NX_ONLINE_HOST != 0; }


static int ready(void)
{
    if (!s.lock)
        s.lock = nxn_lock_new();
    return s.lock != NULL;
}

void nx_online_warm(void)
{
    if (nx_online_there() && ready())
        warm.on = 1;
}

static void stop(void)
{
    if (!s.lock)
        return;
    take();
    s.quit = 1;
    s.wish = NOTHING;
    s.over = s.renew = 0;
    s.reached = 0;
    memset(&s.view, 0, sizeof s.view);
    drop();
    memset(&m, 0, sizeof m);
}

static int plan_for(const plan *next)
{
    if (nx_net_state_get(nx_session_net()) != NX_NET_NONE || !ready())
        return 0;
    stop();
    nx_net_leave(nx_session_net());
    m.next = *next;
    m.start = 1;
    warm.on = 1;
    take();
    s.view.host = next->role == NX_ROLE_HOST;
    s.view.step = s.view.host ? NX_ONLINE_STARTING : NX_ONLINE_KNOCKING;
    drop();
    return 1;
}

static int host_with(int signed_only, int direct, int renewed, int moved)
{
    plan next = {.role = NX_ROLE_HOST, .signed_only = signed_only, .direct = direct, .renewed = renewed, .moved = moved};
    return nx_online_there() && nx_code_new(next.code) && plan_for(&next);
}

int nx_online_host(int signed_only, int direct) { return host_with(signed_only, direct, 0, 0); }

int nx_online_join(const char *text, int direct)
{
    plan next = {.role = NX_ROLE_GUEST, .direct = direct};
    if (!nx_online_there())
        return 0;
    nx_net *net = nx_session_net();
    next.returning = net && net->request == 2;
    if (!nx_code_read(text, next.code)) {
        next.code[0] = 0;
        next.old = 1;
        if (!nx_link_linked() || nx_net_join_code_parse(text, strlen(text), &next.place.ip, &next.place.port, next.key))
            return 0;
    }
    return plan_for(&next);
}

void nx_online_leave(void)
{
    stop();
    nx_net_leave(nx_session_net());
}

void nx_online_end(unsigned wait_ms)
{
    uint64_t start = nx_net_now_ms();
    int alive = s.lock != NULL;
    stop();
    while (alive) {
        take();
        s.net = NULL;
        alive = s.alive;
        drop();
        if (!alive || nx_net_now_ms() - start >= wait_ms)
            break;
        nap(NAP);
    }
}

static void begin_plan(void)
{
    m.start = 0;
    m.now = p = m.next;
    take();
    s.quit = s.over = s.renew = s.has_proof = s.seat = s.left = 0;
    s.sign_at = 0;
    s.wish = NOTHING;
    memset(s.met, 0, sizeof s.met);
    memset(&s.guests, 0, sizeof s.guests);
    memset(s.older, 0, sizeof s.older);
    s.alive = 1;
    memset(&s.view, 0, sizeof s.view);
    s.view.host = p.role == NX_ROLE_HOST;
    s.view.step = s.view.host ? NX_ONLINE_STARTING : NX_ONLINE_KNOCKING;
    s.view.moved = p.moved;
    s.view.direct = p.direct;
    drop();
    if (!spawn()) {
        take();
        s.alive = 0;
        s.over = 1;
        s.view.step = NX_ONLINE_FAILED;
        s.view.why = NX_WHY_NO_ADDRESS;
        drop();
    }
}

static void try_again(uint64_t now)
{
    int more = m.tries > 0 && m.tries <= (int)(sizeof back_after / sizeof *back_after);
    if (more) {
        m.again_at = now + back_after[m.tries - 1];
        ++m.tries;
    } else {
        m.tries = 0;
    }
    m.entered = 0;
    take();
    s.quit = 1;
    if (more) {
        s.view.step = NX_ONLINE_LOST;
        s.view.why = NX_WHY_NONE;
    }
    drop();
}

int nx_online_ended(const char *reason)
{
    int silent = !strcmp(reason, "timeout") || (m.tries && !strcmp(reason, "full")), was_in = m.joined_at != 0;
    uint64_t now;
    if (s.lock && !strcmp(reason, "visit")) {
        take();
        memset(&s.view, 0, sizeof s.view);
        drop();
        return 0;
    }
    if (m.now.old && !strcmp(reason, "signed") && nx_link_linked()) {
        take();
        if (s.sign_at) {
            m.again_at = s.sign_at;
            m.now.retried = 1;
            m.entered = 0;
            s.quit = 1;
            s.view.step = NX_ONLINE_KNOCKING;
            s.view.why = NX_WHY_BUSY;
            drop();
            return 1;
        }
        drop();
    }
    if (m.now.role != NX_ROLE_GUEST || !silent || m.now.old) {
        stop();
        return 0;
    }
    now = nx_net_now_ms();
    if (was_in)
        m.tries = now - m.joined_at >= SETTLED || !m.tries ? 1 : m.tries;
    m.joined_at = 0;
    take();
    s.view.step = NX_ONLINE_FAILED;
    s.view.why = NX_WHY_HOST_AWAY;
    drop();
    try_again(now);
    return 1;
}

void nx_online_alone(void)
{
    nx_online_view v;
    nx_online_look(&v);
    if (v.step && !v.host && v.step != NX_ONLINE_JOINED && nx_net_state_get(nx_session_net()) != NX_NET_JOINED)
        nx_online_leave();
}

static int fulfil(wish w, uint64_t now)
{
    nx_net *net = nx_session_net();
    if (w == PREPARE) {
        nx_net_steam(net, nx_steam_get());
        nx_net_direct(net, m.now.direct || m.now.old);
    }
    if (w == PREPARE && m.now.role == NX_ROLE_HOST) {
        if (!(m.now.direct && nx_session_open(s.key, HOST_PORT, m.now.signed_only, 1)) &&
            !nx_session_open(s.key, 0, m.now.signed_only, m.now.direct))
            return 0;
        nx_session_mark(s.mark);
        return 1;
    }
    if (w == PREPARE)
        return !nx_net_prepare(net, 0, 0, s.key, s.nonce, now);
    if (s.has_proof)
        nx_net_proof_set(net, s.proof);
    if (w == ENTER) {
        m.entered = 1;
        return nx_session_enter(s.place, s.key);
    }
    return 1;
}

static void lose_steam(uint64_t now)
{
    if (!m.joined_at || m.now.way != NX_NET_STEAM || s.steam != NX_STEAM_OFF)
        m.steam_off = 0;
    else if (!m.steam_off)
        m.steam_off = now;
    else if (now - m.steam_off >= STEAM_LOST)
        nx_net_lose(nx_session_net(), STEAM_LOST);
}

static void look_at_steam(uint64_t now)
{
    const nx_steam *steam;
    uint64_t self = 0;
    int state = NX_STEAM_OFF;
    if (!warm.on)
        return;
    nx_steam_tick();
    if (now < warm.look_at)
        return;
    warm.look_at = now + LOOK_EVERY;
    steam = nx_steam_get();
    if (steam)
        state = steam->look(&self);
    take();
    s.steam = state;
    s.self = state == NX_STEAM_READY ? self : 0;
    drop();
}

void nx_online_poll(uint64_t now)
{
    nx_net *net = nx_session_net();
    nx_net_state state = nx_net_state_get(net);
    nx_net_peer peers[2];
    wish w;
    int alive, over, renew, used_up, left;
    if (!s.lock)
        return;
    look_at_steam(now);
    lose_steam(now);
    take();
    s.net = net;
    w = s.quit ? NOTHING : s.wish;
    alive = s.alive;
    over = s.over;
    renew = s.renew && nx_net_peers(net, peers, 2) < 2 ? s.renew : 0;
    left = s.left;
    s.over = s.left = 0;
    used_up = s.view.why == NX_WHY_USED_UP;
    if (s.reached)
        nx_session_reached(s.reached);
    if (!s.quit && state != NX_NET_JOINED && !nx_link_linked()) {
        s.sign_at = 0;
        if (s.has_proof) {
            s.has_proof = 0;
            nx_net_proof_set(net, NULL);
        }
    }
    for (int i = 0; i < s.guests.count; ++i)
        s.met[i] |= (uint8_t)nx_net_met(net, s.guests.nonces[i]);
    drop();
    if (w) {
        int done = fulfil(w, now);
        take();
        s.wish = NOTHING;
        s.port = (uint16_t)nx_net_local_port(net);
        nx_net_public(net, s.pub);
        if (!done) {
            s.over = 1;
            s.view.step = NX_ONLINE_FAILED;
            s.view.why = NX_WHY_NO_ADDRESS;
        }
        drop();
    }
    if (renew) {
        plan old = m.now;
        nx_online_leave();
        host_with(old.signed_only, old.direct, renew == 2 ? 0 : old.renewed + 1, renew == 2 || old.moved);
        return;
    }
    if (left && m.joined_at && nx_net_lose(net, STEAM_LOST)) {
        m.now.way = NX_NET_RELAY;
        m.again_at = now;
    }
    if (over) {
        nx_net_leave(net);
        if (used_up)
            m.tries = 0;
        try_again(now);
    }
    if (m.entered && state == NX_NET_JOINED && !m.joined_at) {
        m.joined_at = now;
        take();
        m.now.way = s.view.way;
        s.quit = s.view.way == NX_NET_DIRECT;
        s.seat = s.view.way == NX_NET_STEAM ? nx_net_self(net) : 0;
        s.view.step = NX_ONLINE_JOINED;
        s.view.why = NX_WHY_NONE;
        drop();
    }
    if (m.again_at && now >= m.again_at) {
        m.again_at = 0;
        m.next = m.now;
        m.start = 1;
    }
    if (m.start && !alive && state == NX_NET_NONE)
        begin_plan();
}

void nx_online_look(nx_online_view *out)
{
    memset(out, 0, sizeof *out);
    if (!s.lock)
        return;
    take();
    *out = s.view;
    out->coming = s.guests.coming;
    out->missed = s.guests.missed;
    out->steam = s.steam;
    drop();
    out->warm = warm.on;
    out->returns = m.tries > 0 && !m.joined_at;
}

static int steam_fails(const nx_online_view *v)
{
    return v->lack == NX_LACK_STEAM && v->steam == NX_STEAM_OFF && strcmp(nx_steam_why(), NX_STEAM_CLOSED) != 0;
}

static const char *relay_too(const nx_online_view *v)
{
    static const char *const lines[] = {"The relay does not answer.",
                                        "Steam is not running, and the relay does not answer.",
                                        "Steam is not ready yet, and the relay does not answer.",
                                        "The host has no Steam, and the relay does not answer.",
                                        "You and the host use the same Steam account, and the relay does not answer."};
    return steam_fails(v) ? "Steam does not work now, and the relay does not answer." : lines[v->lack];
}

static const char *steam_out(const nx_online_view *v)
{
    static const char *const guest[] = {"Try again.", "Start Steam, then start the game again.",
                                        "Try again in a moment. If that does not help,\ngo online in Steam.",
                                        "Ask the host to start Steam, then the game\nagain. The host then has a new code.", "Try again."};
    static const char *const host[] = {"", "Your game keeps trying the relay. Or start\nSteam, then start the game again.",
                                       "If that does not help, go online in Steam.", "", ""};
    static char text[300];
    if (!steam_fails(v))
        return v->host ? host[v->lack] : guest[v->lack];
    snprintf(text, sizeof text, "%s\n%s", nx_steam_why(),
             strstr(nx_steam_why(), "signed in") ? v->host ? "Go online in Steam." : "Go online in Steam and try again."
             : v->host                           ? ""
                                                 : "Try again in a moment.");
    return text;
}

const char *nx_online_line(void)
{
    static const char *const steps[] = {"",
                                        "Getting ready...",
                                        "Finding your public address...",
                                        "Telling nextural.dev about your game...",
                                        "Your game waits for players.",
                                        "Looking for the game...",
                                        "",
                                        "Joining...",
                                        "",
                                        "Connection lost. Your game tries again...",
                                        ""};
    static const char *const ways[] = {"Opening the way to the host...", "Connecting through Steam...", "Connecting through the relay..."};
    static const char *const whys[] = {"",
                                       "Your network gives no answer over UDP.",
                                       "nextural.dev does not answer.",
                                       "Online play needs the program curl.",
                                       "The service takes no more requests now.",
                                       "No open game has this code.",
                                       "Too many players are joining. Try again.",
                                       "The host's game does not answer.",
                                       "Your two routers do not let the games meet.",
                                       "This code no longer works.",
                                       "This Windows is too old for games with a code.",
                                       "",
                                       "The relay is used up for now.",
                                       "The two games did not reach each other.",
                                       "The host has an older Nextural.",
                                       "Nextural and Foehn do not fit together.",
                                       "Neither Steam nor the relay led to the host."};
    nx_online_view v;
    nx_online_look(&v);
    if (v.warming)
        return "Steam is getting ready...";
    if (v.step == NX_ONLINE_OPENING && v.why)
        return "Waiting for the host's game...";
    if (v.step == NX_ONLINE_WAITING && !v.why && v.moved)
        return "The old code stopped working. Use this one.";
    if (v.why == NX_WHY_NO_WAY)
        return relay_too(&v);
    return v.why ? whys[v.why] : v.step == NX_ONLINE_OPENING ? ways[v.way] : steps[v.step];
}

static const char *tomorrow(void)
{
    static char text[160];
    char at[8];
    time_t next = (time(NULL) / 86400 + 1) * 86400;
    strftime(at, sizeof at, "%H:%M", localtime(&next));
    snprintf(text, sizeof text, "If trying again does not help, it works\nagain at %s. Or the host forwards UDP\nport 27960 and sends the old join code.", at);
    return text;
}

const char *nx_online_way_out(void)
{
    nx_online_view v;
    nx_online_look(&v);
    if (v.why == NX_WHY_BUSY && !v.host && !*v.code)
        return v.step == NX_ONLINE_FAILED ? "Wait a little and choose Try again."
                                          : "Your game tries again by itself.";
    if (v.step == NX_ONLINE_FAILED || v.host)
        switch (v.why) {
        case NX_WHY_NO_ADDRESS:
            return "Either this computer is offline, or the\nnetwork or a firewall blocks UDP. Another\nnetwork can help.";
        case NX_WHY_NO_SERVICE:
        case NX_WHY_NO_TOOL:
        case NX_WHY_TOO_OLD:
        case NX_WHY_ROUTERS:
            return "The old way still works: the host forwards\nUDP port 27960 and sends the old join code.";
        case NX_WHY_BUSY:
            return tomorrow();
        case NX_WHY_NO_GAME:
            return "Each new game has a new code. Ask your\nfriend for it.";
        case NX_WHY_NO_WAY:
            return steam_out(&v);
        case NX_WHY_USED_UP:
            if (v.lack == NX_LACK_SECOND)
                return "To play through Steam, you need two\ndifferent Steam accounts.";
            return v.lack != NX_LACK_STEAM || steam_fails(&v) ? "It still works if both of you have Steam\nrunning."
                   : v.host ? steam_out(&v)
                            : "It still works if both of you have Steam\nrunning. Start Steam, then start the game\nagain.";
        case NX_WHY_NOT_THROUGH:
            return "Try again. If it stays like this, both of\nyou can allow direct connections.";
        case NX_WHY_OLD_HOST:
            return "Ask the host to update it.";
        case NX_WHY_NO_FIT:
            return "Start the game with tools/play. If that\ndoes not help, load the Linux download\nagain.";
        default:
            break;
        }
    return "";
}
