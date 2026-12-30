#include "nx_net.h"
#include "nx_turn.h"
#include "relay.inc"

enum { CLIENTS = 25, FLIGHT = 4096, SERVERS = 4, SECOND = 1000, MINUTE = 60000, HOUR = 3600000 };

typedef struct client {
    nx_turn *turn;
    nx_place at, before;
    uint16_t channel;
    nx_place server;
    unsigned got, sent;
    uint8_t last;
} client;

static struct {
    relay relays[SERVERS / 2];
    client clients[CLIENTS];
    uint64_t now;
    uint32_t seed;
    int loss, delay, shut, flying, ports, strict;
    nx_place refused, relayed[SERVERS / 2][RELAY_SLOTS];
    struct {
        uint64_t due;
        nx_place from, to;
        size_t len;
        uint8_t data[RELAY_PACKET + 64];
    } flight[FLIGHT];
} W;

static const nx_place servers[SERVERS] = {{0x08080808, 3478}, {0x09090909, 3478}, {0x08080808, 443}, {0x09090909, 443}};
static const char *part = "";

#define CHECK(c)                                                                                                       \
    do {                                                                                                               \
        if (!(c)) {                                                                                                    \
            printf("FAIL %s:%d %s (%s, %llu ms)\n", __FILE__, __LINE__, #c, part, (unsigned long long)W.now); \
            exit(1);                                                                                                   \
        }                                                                                                              \
    } while (0)

static uint32_t roll(uint32_t below)
{
    W.seed ^= W.seed << 13;
    W.seed ^= W.seed >> 17;
    W.seed ^= W.seed << 5;
    return W.seed % below;
}

static int same(nx_place a, nx_place b)
{
    return a.ip == b.ip && a.port == b.port;
}

static void fly(nx_place from, nx_place to, const uint8_t *data, size_t len)
{
    if ((int)roll(100) < W.loss)
        return;
    CHECK(W.flying < FLIGHT && len <= sizeof W.flight[0].data);
    W.flight[W.flying].due = W.now + (uint64_t)W.delay + (W.delay ? roll((uint32_t)W.delay) : 0);
    W.flight[W.flying].from = from;
    W.flight[W.flying].to = to;
    W.flight[W.flying].len = len;
    memcpy(W.flight[W.flying++].data, data, len);
}

static int number_of(void *user)
{
    return (int)((relay *)user - W.relays);
}

static int open_port(void *user, int slot, nx_place *relayed)
{
    int r = number_of(user);
    *relayed = (nx_place){0x2d000001u + (uint32_t)r, (uint16_t)(20000 + W.ports++)};
    W.relayed[r][slot] = *relayed;
    return 1;
}

static void shut_port(void *user, int slot)
{
    W.relayed[number_of(user)][slot] = (nx_place){0, 0};
}

static void to_client(void *user, int door, nx_place to, const uint8_t *data, size_t len)
{
    fly(servers[number_of(user) + 2 * door], to, data, len);
}

static void to_peer(void *user, int slot, nx_place to, const uint8_t *data, size_t len)
{
    fly(W.relayed[number_of(user)][slot], to, data, len);
}

static int refuses(void *user, nx_place peer)
{
    (void)user;
    return same(peer, W.refused);
}

static void bad(void *user, const char *what)
{
    (void)user;
    printf("the relay says: %s\n", what);
    CHECK(!"a breach of the rules");
}

static void clear(void)
{
    for (int i = 0; i < CLIENTS; ++i)
        nx_turn_stop(W.clients[i].turn);
    memset(&W, 0, sizeof W);
}

static void begin(const char *name, uint32_t seed, int loss, int delay)
{
    clear();
    part = name;
    W.now = 1800000000ull * SECOND;
    W.seed = seed * 2654435761u | 1;
    W.loss = loss;
    W.delay = delay;
    for (int i = 0; i < SERVERS / 2; ++i)
        W.relays[i] = (relay){.user = &W.relays[i], .open = open_port, .shut = shut_port, .to_client = to_client, .to_peer = to_peer, .refuses = refuses, .bad = bad};
    for (int i = 0; i < CLIENTS; ++i)
        W.clients[i].at = (nx_place){0x5db8d800u + (uint32_t)i, (uint16_t)(40000 + i)};
}

static nx_credential credential(int who, unsigned seconds)
{
    nx_credential c = {.seconds = seconds};
    snprintf(c.name, sizeof c.name, "%llu.%d-%.*s", (unsigned long long)(W.now / SECOND + seconds), who, who == 1 ? 126 - 13 : 5,
             "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz");
    relay_password(c.name, c.password);
    return c;
}

static void arrive(nx_place from, nx_place to, const uint8_t *data, size_t len)
{
    for (int i = 0; i < SERVERS; ++i)
        if (same(to, servers[i])) {
            if (!(W.shut >> i & 1))
                relay_client(&W.relays[i % 2], i / 2, from, data, len, W.now);
            return;
        }
    for (int r = 0; r < SERVERS / 2; ++r)
        for (int s = 0; s < RELAY_SLOTS; ++s)
            if (same(to, W.relayed[r][s])) {
                relay_from_peer(&W.relays[r], s, from, data, len, W.now);
                return;
            }
    for (int i = 0; i < CLIENTS; ++i) {
        client *c = &W.clients[i];
        if (!same(to, c->at))
            continue;
        if (data[0] >> 4 == 4) {
            c->got++;
            c->last = data[4];
        } else if (c->turn) {
            nx_turn_feed(c->turn, from, data, len, W.now);
        }
    }
}

static void pass(uint64_t ms)
{
    for (uint64_t end = W.now + ms; W.now < end; W.now += 20) {
        for (int i = 0; i < W.flying;) {
            if (W.flight[i].due > W.now) {
                ++i;
                continue;
            }
            nx_place from = W.flight[i].from, to = W.flight[i].to;
            size_t len = W.flight[i].len;
            uint8_t data[RELAY_PACKET + 64];
            memcpy(data, W.flight[i].data, len);
            W.flight[i] = W.flight[--W.flying];
            arrive(from, to, data, len);
        }
        for (int i = 0; i < CLIENTS; ++i) {
            nx_turn_out out;
            for (int k = 0; W.clients[i].turn && k < 64 && nx_turn_next(W.clients[i].turn, W.now, &out); ++k)
                fly(W.clients[i].at, out.to, out.data, out.len);
        }
    }
}

static void keep(int from, int to, uint64_t ms)
{
    for (uint64_t end = W.now + ms; W.now < end;) {
        for (int i = from; i < to; ++i)
            nx_turn_keep(W.clients[i].turn, W.clients[i].channel, W.now);
        pass(10 * SECOND);
    }
}

static nx_turn_state look(int i, nx_place *relayed)
{
    return nx_turn_look(W.clients[i].turn, relayed);
}

static void stop(int i)
{
    nx_turn_stop(W.clients[i].turn);
    W.clients[i].turn = NULL;
}

static nx_place go(int i, unsigned seconds)
{
    nx_credential c = credential(i, seconds);
    nx_place relayed;
    stop(i);
    W.clients[i].turn = nx_turn_start(servers, SERVERS, &c, W.now);
    pass(8 * SECOND);
    CHECK(look(i, &relayed) == NX_TURN_READY);
    return relayed;
}

static void say(int i, uint8_t what)
{
    uint8_t data[5] = {(uint8_t)(W.clients[i].channel >> 8), (uint8_t)W.clients[i].channel, 0, 1, what};
    W.clients[i].sent++;
    fly(W.clients[i].at, W.clients[i].server, data, sizeof data);
}

static int hears(int from, int to, uint8_t what)
{
    unsigned got = W.clients[to].got;
    say(from, what);
    pass(8 * (unsigned)W.delay + 100);
    return W.clients[to].got == got + 1 && W.clients[to].last == what;
}

static void tie(int i, nx_place other)
{
    client *c = &W.clients[i];
    c->channel = nx_turn_bind(c->turn, other, W.now, &c->server);
    CHECK(c->channel >= NX_TURN_CHANNEL && c->channel < NX_TURN_CHANNEL + NX_TURN_CHANNELS);
}

static unsigned total(int code)
{
    return W.relays[0].codes[code] + W.relays[1].codes[code];
}

static int allocations(void)
{
    int count = 0;
    for (int r = 0; r < SERVERS / 2; ++r) {
        relay_tick(&W.relays[r], W.now);
        for (int i = 0; i < RELAY_SLOTS; ++i)
            count += W.relays[r].slot[i].used;
    }
    return count;
}

static void two_players(void)
{
    begin("two players", 1, 0, 30);
    nx_place a = go(0, 43200), b = go(1, 43200), list[NX_TURN_SERVERS];
    CHECK(a.ip == 0x2d000001 && !same(a, b) && allocations() == 2);
    CHECK(nx_turn_servers(W.clients[0].turn, list, NX_TURN_SERVERS) == 1 && list[0].port == 3478);
    tie(0, b);
    tie(1, a);
    CHECK(nx_turn_bound(W.clients[0].turn, W.clients[0].channel) == 0);
    pass(SECOND);
    CHECK(nx_turn_bound(W.clients[0].turn, W.clients[0].channel) == 1);
    CHECK(nx_turn_bound(W.clients[0].turn, 0x4fff & (W.clients[0].channel + 1)) == -1);
    CHECK(hears(0, 1, 7) && hears(1, 0, 8));
    uint16_t before = W.clients[0].channel;
    tie(0, b);
    CHECK(W.clients[0].channel == before);
    CHECK(total(401) == 4 && total(400) == 0 && total(438) == 0);

    nx_turn_out ends[NX_TURN_SERVERS];
    CHECK(nx_turn_end(W.clients[0].turn, ends, NX_TURN_SERVERS) == 1 && nx_turn_end(W.clients[0].turn, ends, 0) == 0);
    keep(0, 2, 2 * MINUTE);
    CHECK(hears(0, 1, 9) && allocations() == 2);
    CHECK(nx_turn_end(W.clients[0].turn, ends, NX_TURN_SERVERS) == 1);
    fly(W.clients[0].at, ends[0].to, ends[0].data, ends[0].len);
    stop(0);
    pass(SECOND);
    CHECK(allocations() == 1);
}

static void a_day(uint32_t seed, int loss)
{
    unsigned missed = 0;
    begin("a day", seed, loss, 60);
    nx_place a = go(0, 172800), b = go(1, 172800), now_a, now_b;
    tie(0, b);
    tie(1, a);
    pass(5 * SECOND);
    for (int i = 0; i < 24 * 60; ++i) {
        keep(0, 2, MINUTE);
        missed += !hears(0, 1, (uint8_t)i);
        missed += !hears(1, 0, (uint8_t)i);
        CHECK(look(0, &now_a) == NX_TURN_READY && look(1, &now_b) == NX_TURN_READY && same(a, now_a) && same(b, now_b));
    }
    CHECK(missed <= (unsigned)(2 * 24 * 60 * loss / 20) && allocations() == 2);
    CHECK(total(438) > 100 && !total(400) && !total(437) && !total(441));
    printf("  24 hours at %d %% loss: %u of %d packets missed, %u new nonces\n", loss, missed, 2 * 24 * 60, total(438));
}

static void ports(void)
{
    nx_place where, list[NX_TURN_SERVERS];
    begin("3478 closed", 3, 0, 40);
    W.shut = 3;
    go(0, 43200);
    CHECK(nx_turn_servers(W.clients[0].turn, list, NX_TURN_SERVERS) == 1 && list[0].port == 443);
    begin("one address closed", 4, 0, 40);
    W.shut = 5;
    go(0, 43200);
    CHECK(nx_turn_servers(W.clients[0].turn, list, NX_TURN_SERVERS) == 1 && list[0].ip == 0x09090909 && list[0].port == 3478);
    begin("all closed", 5, 0, 40);
    W.shut = 15;
    nx_credential c = credential(0, 43200);
    W.clients[0].turn = nx_turn_start(servers, SERVERS, &c, W.now);
    pass(4 * SECOND);
    CHECK(look(0, &where) == NX_TURN_ASKING);
    pass(1200);
    CHECK(look(0, &where) == NX_TURN_SILENT && !where.ip);
    begin("no server", 5, 0, 40);
    W.clients[0].turn = nx_turn_start(servers, 0, &c, W.now);
    pass(40);
    CHECK(look(0, &where) == NX_TURN_SILENT);
}

static nx_turn_state ends_as(int fault, uint64_t ms)
{
    nx_credential c = credential(0, 43200);
    nx_place where;
    c.password[3] ^= (char)fault;
    W.clients[0].turn = nx_turn_start(servers, SERVERS, &c, W.now);
    pass(ms);
    return look(0, &where);
}

static void refusals(void)
{
    nx_place where;
    begin("wrong password", 6, 0, 30);
    CHECK(ends_as(1, SECOND) == NX_TURN_REFUSED && total(401) <= 5);
    begin("quota", 7, 0, 30);
    W.relays[0].quota = W.relays[1].quota = -1;
    CHECK(ends_as(0, 6 * SECOND) == NX_TURN_REFUSED && total(486) >= 2);
    for (int plain = 0; plain < 2; ++plain) {
        begin("revoked", 8, 0, 30);
        W.relays[0].plain_errors = W.relays[1].plain_errors = plain;
        W.relays[0].plain_success = W.relays[1].plain_success = plain;
        go(0, 43200);
        char name[256];
        snprintf(name, sizeof name, "%s", W.relays[0].slot[0].used ? W.relays[0].slot[0].name : W.relays[1].slot[0].name);
        relay_revoke(&W.relays[0], name);
        relay_revoke(&W.relays[1], name);
        pass(30 * SECOND);
        CHECK(look(0, &where) == NX_TURN_LOST && !where.ip);
        stop(0);
        W.now += 2000;
        go(0, 43200);
    }
}

static void own_end(void)
{
    static const int codes[] = {0, 400, 403, 437, 441};
    for (size_t i = 0; i < sizeof codes / sizeof *codes; ++i) {
        nx_place where;
        begin("the credential runs out", 9 + (uint32_t)i, 0, 30);
        nx_place a = go(0, 3600);
        for (int k = 0; k < 2; ++k)
            W.relays[k].gone_code = codes[i];
        pass(3500 * SECOND);
        CHECK(look(0, &where) == NX_TURN_READY && same(where, a));
        pass(140 * SECOND);
        CHECK(look(0, &where) == NX_TURN_LOST && !allocations());
        CHECK(!same(go(0, 3600), a));
    }
}

static void lost(void)
{
    nx_place where;
    begin("the relay forgets", 20, 0, 30);
    nx_place a = go(0, 43200);
    relay_forget(&W.relays[0]);
    relay_forget(&W.relays[1]);
    pass(27 * SECOND);
    CHECK(look(0, &where) == NX_TURN_READY && !same(where, a) && allocations() == 1);

    begin("the network is gone for a minute", 21, 0, 30);
    go(0, 43200);
    nx_credential c = credential(0, 43200);
    stop(0);
    W.clients[0].turn = nx_turn_start(servers, SERVERS, &c, W.now);
    pass(8 * SECOND);
    CHECK(look(0, &where) == NX_TURN_READY);
    W.shut = 15;
    pass(MINUTE);
    CHECK(look(0, &where) == NX_TURN_LOST);
    W.shut = 0;
    stop(0);
    W.clients[0].turn = nx_turn_start(servers, SERVERS, &c, W.now);
    pass(3 * SECOND);
    CHECK(look(0, &where) == NX_TURN_READY);

    begin("four old places of another name", 22, 0, 30);
    c = credential(3, 43200);
    for (int i = 0; i < SERVERS; ++i) {
        W.clients[0].turn = nx_turn_start(&servers[i], 1, &c, W.now);
        pass(SECOND);
        CHECK(look(0, &where) == NX_TURN_READY);
        stop(0);
    }
    CHECK(allocations() == 4);
    CHECK(ends_as(0, 13 * SECOND) == NX_TURN_REFUSED);
    stop(0);
    pass(10 * MINUTE);
    CHECK(ends_as(0, 2 * SECOND) == NX_TURN_READY);

    begin("the computer slept", 23, 0, 30);
    a = go(0, 43200);
    W.now += HOUR;
    pass(5 * SECOND);
    CHECK(look(0, &where) == NX_TURN_READY && !same(where, a));
}

static void refused_address(void)
{
    begin("one refused address beside seven good ones", 30, 0, 30);
    nx_place host = go(0, 43200), guests[8], where, server;
    uint16_t channels[8];
    for (int i = 1; i < 8; ++i)
        guests[i] = go(i, 43200);
    W.refused = guests[0] = (nx_place){0x0b0b0b0b, 9999};
    for (int i = 0; i < 8; ++i)
        channels[i] = nx_turn_bind(W.clients[0].turn, guests[i], W.now, &server);
    pass(SECOND);
    CHECK(nx_turn_bound(W.clients[0].turn, channels[0]) == -1 && total(403) == 1);
    for (int i = 1; i < 8; ++i) {
        CHECK(nx_turn_bound(W.clients[0].turn, channels[i]) == 1);
        tie(i, host);
    }
    pass(SECOND);
    for (int i = 1; i < 8; ++i) {
        W.clients[0].channel = channels[i];
        W.clients[0].server = server;
        CHECK(hears(0, i, (uint8_t)i) && hears(i, 0, (uint8_t)i));
    }
    CHECK(look(0, &where) == NX_TURN_READY);
}

static uint16_t stays;
static nx_place home;

static void host_and_friend(void)
{
    nx_place host = go(0, 43200), friend = go(1, 43200);
    stays = nx_turn_bind(W.clients[0].turn, friend, W.now, &home);
    tie(1, host);
    pass(SECOND);
}

static void friend_stays(uint64_t ms)
{
    for (uint64_t end = W.now + ms; W.now < end;) {
        nx_turn_keep(W.clients[0].turn, stays, W.now);
        nx_turn_keep(W.clients[1].turn, W.clients[1].channel, W.now);
        W.clients[0].channel = stays;
        W.clients[0].server = home;
        CHECK(hears(0, 1, 5) && hears(1, 0, 6));
        pass(9 * SECOND);
    }
}

static int guest_comes(int number)
{
    nx_place server;
    uint16_t channel = nx_turn_bind(W.clients[0].turn, (nx_place){0x2d000009, (uint16_t)(30000 + number)}, W.now, &server);
    pass(SECOND);
    return channel && nx_turn_bound(W.clients[0].turn, channel) == 1;
}

static void many_guests(int no_limit)
{
    int moves = 0;
    nx_place host, where;
    begin("sixty guests, one after the other", 40, 0, 30);
    W.relays[0].no_limit = W.relays[1].no_limit = no_limit;
    host_and_friend();
    look(0, &host);
    for (int i = 0; i < 60; ++i) {
        CHECK(guest_comes(i));
        friend_stays(20 * SECOND);
        CHECK(look(0, &where) == NX_TURN_READY && allocations() <= 4);
        moves += !same(where, host);
        host = where;
    }
    CHECK(moves >= 6 && moves <= 8 && !total(400));
    friend_stays(3 * MINUTE);
    CHECK(allocations() <= 3);
}

static void full_game(void)
{
    nx_place guests[CLIENTS], home_at[CLIENTS], host;
    uint16_t lines[CLIENTS];
    begin("24 guests through three allocations", 42, 0, 30);
    for (int i = 0; i < CLIENTS; ++i) {
        nx_credential c = credential(i, 43200);
        W.clients[i].turn = nx_turn_start(servers, SERVERS, &c, W.now);
    }
    pass(SECOND);
    for (int i = 1; i < CLIENTS; ++i)
        CHECK(look(i, &guests[i]) == NX_TURN_READY);
    for (int i = 1; i < CLIENTS; ++i) {
        CHECK(look(0, &host) == NX_TURN_READY);
        tie(i, host);
        lines[i] = nx_turn_bind(W.clients[0].turn, guests[i], W.now, &home_at[i]);
        CHECK(lines[i]);
        for (int j = 1; j < i; ++j)
            CHECK(lines[j] != lines[i]);
        if (i % 10 == 0) {
            nx_place server;
            CHECK(!nx_turn_bind(W.clients[0].turn, guests[i + 1], W.now, &server));
            pass(5 * SECOND);
        }
    }
    pass(SECOND);
    CHECK(allocations() == CLIENTS + 2 && !total(400));
    for (int tick = 0; tick <= 72; ++tick) {
        for (int i = 1; i < CLIENTS; ++i) {
            nx_turn_keep(W.clients[0].turn, lines[i], W.now);
            nx_turn_keep(W.clients[i].turn, W.clients[i].channel, W.now);
            if (tick % 6 == 0) {
                W.clients[0].channel = lines[i];
                W.clients[0].server = home_at[i];
                CHECK(hears(0, i, (uint8_t)i) && hears(i, 0, (uint8_t)i));
            }
        }
        pass(10 * SECOND);
    }
    nx_turn_out ends[NX_TURN_SERVERS];
    CHECK(nx_turn_end(W.clients[0].turn, ends, NX_TURN_SERVERS) == 3 && !total(400));
    for (int i = 0; i < 3; ++i)
        fly(W.clients[0].at, ends[i].to, ends[i].data, ends[i].len);
    stop(0);
    pass(SECOND);
    CHECK(allocations() == CLIENTS - 1);
}

static void two_servers(void)
{
    int came = 0;
    begin("many guests with two servers", 41, 0, 30);
    W.shut = 10;
    host_and_friend();
    while (guest_comes(came)) {
        ++came;
        friend_stays(10 * SECOND);
    }
    CHECK(came == 17);
    friend_stays(3 * MINUTE);
    for (int i = 0; i < 8; ++i)
        CHECK(guest_comes(100 + i));
}

static void a_full_seat(void)
{
    begin("the limit comes early", 50, 0, 30);
    nx_place host = go(0, 43200), where, server;
    relay_slot *s = W.relays[0].slot[0].used ? &W.relays[0].slot[0] : &W.relays[1].slot[0];
    for (int i = 0; i < 9; ++i)
        s->peer[s->peers++].at = (nx_place){0x2d000009, (uint16_t)(100 + i)};
    uint16_t first = nx_turn_bind(W.clients[0].turn, (nx_place){0x2d000009, 30000}, W.now, &server);
    uint16_t second = nx_turn_bind(W.clients[0].turn, (nx_place){0x2d000009, 30001}, W.now, &server);
    pass(3 * SECOND);
    CHECK(nx_turn_bound(W.clients[0].turn, first) == 1 && nx_turn_bound(W.clients[0].turn, second) == -1);
    CHECK(look(0, &where) == NX_TURN_READY && !same(where, host) && allocations() == 2);
    second = nx_turn_bind(W.clients[0].turn, (nx_place){0x2d000009, 30001}, W.now, &server);
    pass(SECOND);
    CHECK(nx_turn_bound(W.clients[0].turn, second) == 1 && nx_turn_bound(W.clients[0].turn, first) == 1);
}

static void somebody_with_the_code(void)
{
    begin("a thousand made up addresses", 60, 0, 30);
    nx_place where, server;
    unsigned before = 0;
    host_and_friend();
    for (int i = 0; i < 1000; ++i) {
        nx_turn_bind(W.clients[0].turn, (nx_place){0x2e000000u + (uint32_t)i, 5000}, W.now, &server);
        if (i % 8 == 0)
            friend_stays(20);
        pass(SECOND);
        CHECK(allocations() <= 5);
    }
    for (int r = 0; r < 2; ++r)
        for (int k = 0; k < 16; ++k)
            before += W.relays[r].asked[k];
    CHECK(before < 6000);
    friend_stays(2 * MINUTE);
    CHECK(look(0, &where) == NX_TURN_READY && guest_comes(1));
}

static void forged(void)
{
    begin("forged answers", 70, 0, 30);
    nx_place host = go(0, 43200), where;
    for (int i = 0; i < 200000; ++i) {
        uint8_t data[200];
        size_t len = 20 + 4 * roll(40);
        for (size_t k = 0; k < len; ++k)
            data[k] = (uint8_t)roll(256);
        memcpy(data, (uint8_t[]){1, (uint8_t)(i % 2 ? 0x14 : 0x04), 0, (uint8_t)(len - 20), 0x21, 0x12, 0xa4, 0x42}, 8);
        nx_turn_feed(W.clients[0].turn, servers[roll(4)], data, len, W.now);
    }
    pass(MINUTE);
    CHECK(look(0, &where) == NX_TURN_READY && same(where, host) && allocations() == 1);
}

static void starts(uint32_t seeds)
{
    unsigned slow = 0;
    for (uint32_t seed = 1; seed <= seeds; ++seed) {
        begin("starts with loss", seed, 20, 150);
        nx_place where;
        slow += ends_as(0, 13 * SECOND) != NX_TURN_READY;
        CHECK(look(0, &where) != NX_TURN_ASKING);
    }
    printf("  %u of %u starts at 20 %% loss found no relay\n", slow, seeds);
    CHECK(slow * 50 <= seeds);
}

int main(void)
{
    two_players();
    ports();
    refusals();
    own_end();
    lost();
    refused_address();
    many_guests(0);
    many_guests(1);
    full_game();
    two_servers();
    a_full_seat();
    somebody_with_the_code();
    forged();
    starts(1000);
    a_day(80, 0);
    a_day(81, 5);
    clear();
    puts("turn: all good");
    return 0;
}
