#include "net_int.h"
#include "nx_way.h"
#include "vectors.h"

#include <stdio.h>
#include <stdlib.h>

enum { MACHINES = 12, MAPPINGS = 64, ALLOWED = 160, FLIGHT = 512, SENT = 256, SILENT = 6 };
enum { PUBLIC_STUN = 0x08080808, STUN_PORT = 3478 };
#define CHECK(c)                                                                  \
    do {                                                                          \
        if (!(c)) {                                                               \
            printf("FAIL %s:%d %s (seed %u)\n", __FILE__, __LINE__, #c, W.first); \
            exit(1);                                                              \
        }                                                                         \
    } while (0)

typedef struct mapping {
    nx_place in, to, allowed[ALLOWED];
    uint16_t port;
    int many;
} mapping;

typedef struct router {
    char kind;
    int hairpin, used;
    uint32_t ip;
    uint16_t next;
    mapping maps[MAPPINGS];
} router;

typedef struct machine {
    nx_way *way;
    router *behind;
    nx_place home, probe;
    int role, step;
    struct {
        nx_place to;
        unsigned count;
        int answered;
    } sent[SENT];
    int sents;
} machine;

static struct {
    uint32_t seed, first;
    uint64_t now;
    int loss, stun_dead, slow;
    router routers[MACHINES];
    machine machines[MACHINES];
    struct {
        uint64_t due;
        nx_place from, to;
        size_t len;
        uint8_t data[64];
    } flight[FLIGHT];
    int in_flight;
    nx_secrets secrets;
} W;

static uint32_t roll(uint32_t below)
{
    W.seed ^= W.seed << 13;
    W.seed ^= W.seed >> 17;
    W.seed ^= W.seed << 5;
    return W.seed % below;
}

static void begin(uint32_t seed, int loss)
{
    for (int i = 0; i < MACHINES; ++i)
        nx_way_stop(W.machines[i].way);
    memset(&W, 0, sizeof W);
    W.seed = seed * 2654435761u | 1;
    W.first = seed;
    W.now = 1000;
    W.loss = loss;
    for (int i = 0; i < 3; ++i)
        roll(2);
    memcpy(W.secrets.key, V_KEY, 16);
    memcpy(W.secrets.room, V_ROOM, 16);
    memcpy(W.secrets.seal, V_SEAL, 32);
}

static int same(nx_place a, nx_place b)
{
    return a.ip == b.ip && a.port == b.port;
}

static void fly(nx_place from, nx_place to, const uint8_t *data, size_t len, int home)
{
    if (!home && (int)roll(100) < W.loss)
        return;
    CHECK(W.in_flight < FLIGHT);
    int i = W.in_flight++;
    W.flight[i].due = W.now + (home ? 1 : 20 + roll(280));
    W.flight[i].from = from;
    W.flight[i].to = to;
    W.flight[i].len = len;
    memcpy(W.flight[i].data, data, len);
}

static mapping *through(router *r, nx_place in, nx_place to)
{
    mapping *m = NULL;
    for (int i = 0; i < r->used && !m; ++i)
        if (same(r->maps[i].in, in) && (r->kind != 'S' || same(r->maps[i].to, to)))
            m = &r->maps[i];
    if (!m) {
        CHECK(r->used < MAPPINGS);
        m = &r->maps[r->used++];
        *m = (mapping){.in = in, .to = to, .port = r->next};
        r->next = (uint16_t)(r->next + 1 + roll(30));
    }
    for (int i = 0; i < m->many; ++i)
        if (same(m->allowed[i], to))
            return m;
    CHECK(m->many < ALLOWED);
    m->allowed[m->many++] = to;
    return m;
}

static int private_ip(uint32_t ip)
{
    return ip >> 24 == 10 || ip >> 16 == 0xc0a8;
}

static void send_from(machine *m, nx_place to, const uint8_t *data, size_t len)
{
    router *r = m->behind;
    if (r && private_ip(to.ip)) {
        fly(m->home, to, data, len, 1);
        return;
    }
    if (!r) {
        fly(m->home, to, data, len, 0);
        return;
    }
    nx_place from = {r->ip, through(r, m->home, to)->port};
    if (to.ip == r->ip && !r->hairpin)
        return;
    fly(from, to, data, len, 0);
}

static void hand(machine *m, nx_place from, const uint8_t *data, size_t len)
{
    if (len == 5 && !memcmp(data, "probe", 5)) {
        m->probe = from;
        return;
    }
    for (int i = 0; i < m->sents; ++i)
        m->sent[i].answered |= same(m->sent[i].to, from);
    if (m->way)
        nx_way_feed(m->way, from, data, len, W.now);
}

static void arrive(nx_place from, nx_place to, const uint8_t *data, size_t len)
{
    if (to.ip == PUBLIC_STUN) {
        uint8_t b[32] = {1, 1, 0, 12, 0x21, 0x12, 0xa4, 0x42};
        if (W.stun_dead || to.port != STUN_PORT || len != 20)
            return;
        memcpy(b + 8, data + 8, 12);
        b[21] = 0x20;
        b[23] = 8;
        b[25] = 1;
        b[26] = (uint8_t)(from.port >> 8 ^ 0x21);
        b[27] = (uint8_t)(from.port ^ 0x12);
        for (int i = 0; i < 4; ++i)
            b[28 + i] = (uint8_t)(from.ip >> (24 - 8 * i) ^ b[4 + i]);
        fly(to, from, b, sizeof b, 0);
        return;
    }
    for (int i = 0; i < MACHINES; ++i) {
        machine *m = &W.machines[i];
        if (m->home.ip && same(m->home, to) && (!m->behind || !private_ip(to.ip) || private_ip(from.ip))) {
            hand(m, from, data, len);
            return;
        }
    }
    for (int i = 0; i < MACHINES; ++i) {
        router *r = &W.routers[i];
        for (int k = 0; r->ip == to.ip && k < r->used; ++k) {
            mapping *map = &r->maps[k];
            int open = r->kind == 'F';
            if (map->port != to.port)
                continue;
            for (int a = 0; a < map->many; ++a)
                open |= map->allowed[a].ip == from.ip && (r->kind == 'A' || map->allowed[a].port == from.port);
            for (int a = 0; open && a < MACHINES; ++a)
                if (same(W.machines[a].home, map->in))
                    hand(&W.machines[a], from, data, len);
            return;
        }
    }
}

static void note(machine *m, const nx_way_out *out)
{
    for (int i = 0; i < m->sents; ++i)
        if (same(m->sent[i].to, out->to)) {
            m->sent[i].count++;
            return;
        }
    CHECK(m->sents < SENT);
    m->sent[m->sents].to = out->to;
    m->sent[m->sents++].count = 1;
}

static void run_for(unsigned ms)
{
    for (uint64_t end = W.now + ms; W.now < end; W.now += 5) {
        for (int i = 0; i < W.in_flight;) {
            if (W.flight[i].due > W.now) {
                ++i;
                continue;
            }
            nx_place from = W.flight[i].from, to = W.flight[i].to;
            uint8_t data[64];
            size_t len = W.flight[i].len;
            memcpy(data, W.flight[i].data, len);
            W.flight[i] = W.flight[--W.in_flight];
            arrive(from, to, data, len);
        }
        for (int i = 0; i < MACHINES; ++i) {
            machine *m = &W.machines[i];
            nx_way_out out;
            if (!m->way || W.now % (unsigned)m->step)
                continue;
            for (int k = 0; nx_way_next(m->way, W.now, &out); ++k) {
                CHECK(k < NX_WAY_GUESTS + 16 && out.to.ip && out.to.port);
                CHECK(out.len == (out.to.ip == PUBLIC_STUN ? NX_STUN_LEN : NX_OPEN_LEN));
                if (out.to.ip != PUBLIC_STUN)
                    note(m, &out);
                send_from(m, out.to, out.data, out.len);
            }
        }
    }
}

static void place(int i, int role, char kind, int router_at, int hairpin)
{
    machine *m = &W.machines[i];
    m->role = role;
    m->step = role == NX_ROLE_HOST ? 20 : 5;
    if (kind == 'N') {
        m->home = (nx_place){0x51020300u + (uint32_t)i, 27961};
        return;
    }
    m->behind = &W.routers[router_at];
    m->behind->kind = kind;
    m->behind->hairpin = hairpin;
    if (!m->behind->ip) {
        m->behind->ip = 0x52000001u + ((uint32_t)router_at << 16);
        m->behind->next = (uint16_t)(20000 + roll(20000));
    }
    m->home = (nx_place){0xc0a80102u + (uint32_t)i, (uint16_t)(27961 + i)};
}

static nx_way_state look(int i, nx_place *where, unsigned *changes)
{
    nx_place ignored;
    unsigned none;
    return nx_way_look(W.machines[i].way, where ? where : &ignored, changes ? changes : &none);
}

static void start(int i, uint8_t nonce)
{
    static const nx_place stun[2] = {{PUBLIC_STUN, STUN_PORT}, {PUBLIC_STUN, STUN_PORT}};
    uint8_t n[16];
    memset(n, nonce, sizeof n);
    nx_way_stop(W.machines[i].way);
    W.machines[i].way = nx_way_start(W.machines[i].role, &W.secrets, n, stun, 2, NX_WAY_LIMIT_MS, W.now);
    W.machines[i].sents = 0;
    CHECK(W.machines[i].way);
}

static nx_offer offer_of(int i, uint8_t nonce)
{
    machine *m = &W.machines[i];
    uint8_t sealed[NX_OFFER_LEN];
    nx_offer o = {{0}, {{0, 0}, {0, 0}, {0, 0}}}, back;
    memset(o.nonce, nonce, sizeof o.nonce);
    CHECK(look(i, &o.places[0], NULL) == NX_WAY_READY);
    if (private_ip(m->home.ip))
        o.places[1] = m->home;
    nx_offer_seal(&W.secrets, m->role, &o, sealed);
    CHECK(nx_offer_open(&W.secrets, m->role, sealed, &back) && !nx_offer_open(&W.secrets, 3 - m->role, sealed, &o));
    return back;
}

static int ready(int i)
{
    for (int t = 0; t < 6000 && look(i, NULL, NULL) == NX_WAY_ASKING; t += 5)
        run_for(5);
    return look(i, NULL, NULL) == NX_WAY_READY;
}

static void silent_ones(int i)
{
    machine *m = &W.machines[i];
    for (int k = 0; k < m->sents; ++k)
        CHECK(m->sent[k].answered || m->sent[k].count <= NX_WAY_TRIES);
}

static int knock(int guest, uint8_t nonce)
{
    nx_place where;
    start(guest, nonce);
    if (!ready(guest))
        return 0;
    nx_offer mine = offer_of(guest, nonce), host = offer_of(0, 0);
    W.machines[0].sents = 0;
    run_for(20 + roll(280));
    CHECK(nx_way_meet(W.machines[0].way, &mine, W.now));
    CHECK(!nx_way_meet(W.machines[0].way, &mine, W.now));
    run_for(20 + roll(280));
    CHECK(nx_way_meet(W.machines[guest].way, &host, W.now));
    for (int t = 0; t < 9000 && look(guest, NULL, NULL) == NX_WAY_OPENING; t += 5)
        run_for(5);
    for (int k = 0; k < W.machines[guest].sents; ++k)
        CHECK(W.machines[guest].sent[k].to.ip == host.places[0].ip ||
              (W.machines[guest].sent[k].to.ip == host.places[1].ip && host.places[0].ip == mine.places[0].ip));
    silent_ones(guest);
    silent_ones(0);
    if (look(guest, &where, NULL) != NX_WAY_OPEN) {
        CHECK(look(guest, NULL, NULL) == NX_WAY_CLOSED);
        run_for(1000);
        return 0;
    }
    int loss = W.loss;
    W.loss = 0;
    W.machines[0].probe.ip = W.machines[guest].probe.ip = 0;
    send_from(&W.machines[guest], where, (const uint8_t *)"probe", 5);
    run_for(400);
    CHECK(W.machines[0].probe.ip);
    send_from(&W.machines[0], W.machines[0].probe, (const uint8_t *)"probe", 5);
    run_for(400);
    CHECK(same(W.machines[guest].probe, where));
    W.loss = loss;
    return 1;
}

static int pair(char host, char guest, int one_router, int hairpin, int loss, uint32_t seed, int rounds)
{
    begin(seed, loss);
    place(0, NX_ROLE_HOST, host, 0, hairpin);
    place(1, NX_ROLE_GUEST, guest, one_router ? 0 : 1, hairpin);
    start(0, 0);
    if (!ready(0))
        return -1;
    for (int i = 1; i <= rounds; ++i)
        if (knock(1, (uint8_t)i))
            return i;
    return 0;
}

static int never(char a, char b)
{
    return (a == 'S' && (b == 'S' || b == 'P')) || (b == 'S' && a == 'P');
}

static void pairs(uint32_t seeds)
{
    static const char kinds[] = "NFAPS";
    printf("%u seeds each; clean: opened, 20 %% loss: opened in two tries\nhost guest  clean   loss\n", seeds);
    for (int h = 0; h < 5; ++h)
        for (int g = 0; g < 5; ++g) {
            unsigned clean = 0, lossy = 0, asked = 0;
            for (uint32_t seed = 1; seed <= seeds; ++seed) {
                clean += pair(kinds[h], kinds[g], 0, 0, 0, seed, 1) > 0;
                int r = pair(kinds[h], kinds[g], 0, 0, 20, seed, 2);
                asked += r >= 0;
                lossy += r > 0;
            }
            printf("   %c     %c  %5u  %5u of %u\n", kinds[h], kinds[g], clean, lossy, asked);
            if (never(kinds[h], kinds[g]))
                CHECK(!clean && !lossy);
            else
                CHECK(clean == seeds && lossy * 100 >= asked * 99);
        }
    for (int k = 1; k < 5; ++k)
        for (int hairpin = 0; hairpin < 2; ++hairpin)
            for (uint32_t seed = 1; seed <= seeds / 10; ++seed)
                CHECK(pair(kinds[k], kinds[k], 1, hairpin, 0, seed, 1) == 1);
    printf("two players behind one router, with and without hairpin: open\n");
}

static int stranger(uint32_t ip, unsigned number)
{
    nx_offer o = {{(uint8_t)number, (uint8_t)(number >> 8), 1}, {{ip, 5000}, {0, 0}, {0, 0}}};
    return nx_way_meet(W.machines[0].way, &o, W.now);
}

static nx_way_guests guests(void)
{
    nx_way_guests g;
    nx_way_list(W.machines[0].way, W.now, &g);
    return g;
}

static unsigned opens(void)
{
    unsigned sum = 0;
    for (int i = 0; i < W.machines[0].sents; ++i)
        sum += W.machines[0].sent[i].count;
    return sum;
}

static void crowd(void)
{
    static const uint32_t home = 0x5a5a5a5a;
    unsigned number = 0, taken = 0, before;
    begin(12, 0);
    place(0, NX_ROLE_HOST, 'P', 0, 0);
    place(1, NX_ROLE_GUEST, 'P', 1, 0);
    start(0, 0);
    CHECK(ready(0));
    for (int k = 0; k < 40; ++k) {
        CHECK(stranger(0x50000000u + (uint32_t)k, ++number));
        run_for(3100);
    }
    CHECK(!guests().coming && guests().missed && knock(1, 1));
    printf("forty offers of forty addresses that never answer, one every 3 s: the next guest gets in\n");
    run_for(NX_WAY_WINDOW_MS);
    for (int k = 0; k < 40; ++k) {
        CHECK(stranger(home, ++number));
        run_for(200);
    }
    CHECK(stranger(home, ++number) && knock(1, 2));
    printf("forty-one offers of one address in 8 s: all are taken, and the next guest gets in\n");

    run_for(NX_WAY_WINDOW_MS);
    W.machines[0].sents = 0;
    before = number;
    for (int k = 0; k < 100; ++k)
        taken += (unsigned)stranger(home, ++number);
    run_for(NX_WAY_LIMIT_MS);
    CHECK(taken == NX_WAY_GUESTS && opens() == NX_WAY_GUESTS * NX_WAY_TRIES + 8 * 4);
    for (int k = 0; k < 1000; ++k) {
        CHECK(!stranger(home, before + 1 + (unsigned)k % (NX_WAY_GUESTS + 8)));
        run_for(20);
    }
    CHECK(opens() == NX_WAY_GUESTS * NX_WAY_TRIES + 8 * 4);
    run_for(NX_WAY_WINDOW_MS);
    for (unsigned k = 0; k < NX_WAY_GUESTS + 8; ++k)
        CHECK(!stranger(home, before + 1 + k));
    run_for(NX_WAY_LIMIT_MS);
    CHECK(opens() == NX_WAY_GUESTS * NX_WAY_TRIES + 8 * 4 && stranger(home, ++number));
    printf("a hundred offers at once: %u packets, and repeating them for a minute and after it adds none\n",
           NX_WAY_GUESTS * NX_WAY_TRIES + 8 * 4);

    run_for(NX_WAY_WINDOW_MS);
    for (int k = 0; k < NX_WAY_GUESTS; ++k)
        CHECK(stranger(home, ++number));
    start(1, 3);
    CHECK(ready(1));
    nx_offer mine = offer_of(1, 3), host = offer_of(0, 0);
    CHECK(!nx_way_meet(W.machines[0].way, &mine, W.now) && nx_way_meet(W.machines[1].way, &host, W.now));
    run_for(2000);
    CHECK(look(1, NULL, NULL) == NX_WAY_FULL);
    printf("whoever comes after eighty others in a minute hears that he has to wait\n");

    begin(13, 0);
    place(0, NX_ROLE_HOST, 'P', 0, 0);
    place(1, NX_ROLE_GUEST, 'S', 1, 0);
    start(0, 0);
    CHECK(ready(0) && !knock(1, 1) && guests().missed && !guests().coming);
    nx_offer again = {{9}, {{W.routers[1].ip, 5000}, {0, 0}, {0, 0}}};
    CHECK(nx_way_meet(W.machines[0].way, &again, W.now) && !guests().missed);
    nx_way_met(W.machines[0].way, again.nonce);
    CHECK(!guests().missed && !guests().coming);
    printf("a host hears of a guest who could not reach him, unless the guest got in after that\n");
}

static void party(void)
{
    static const char kinds[] = "PAFPAFPN";
    nx_place where;
    unsigned changes;
    begin(7, 10);
    place(0, NX_ROLE_HOST, 'P', 0, 0);
    start(0, 0);
    CHECK(ready(0));
    for (int i = 1; i <= 8; ++i) {
        place(i, NX_ROLE_GUEST, kinds[i - 1], i, 0);
        start(i, (uint8_t)i);
        CHECK(ready(i));
    }
    nx_offer host = offer_of(0, 0);
    for (int i = 1; i <= 8; ++i) {
        nx_offer o = offer_of(i, (uint8_t)i);
        CHECK(nx_way_meet(W.machines[0].way, &o, W.now) && nx_way_meet(W.machines[i].way, &host, W.now));
    }
    run_for(2000);
    CHECK(guests().coming == 8);
    run_for(7000);
    for (int i = 1; i <= 8; ++i)
        CHECK(look(i, &where, NULL) == NX_WAY_OPEN && where.ip == W.routers[0].ip);
    printf("eight guests at once: open\n");
    for (int i = 1; i <= 8; ++i) {
        nx_way_stop(W.machines[i].way);
        W.machines[i].way = NULL;
    }
    crowd();
    begin(8, 0);
    place(0, NX_ROLE_HOST, 'P', 0, 0);
    place(1, NX_ROLE_GUEST, 'P', 1, 0);
    start(0, 0);
    CHECK(ready(0) && look(0, &where, &changes) == NX_WAY_READY && !changes);
    W.routers[0].ip += 77;
    run_for(23000);
    nx_place later;
    CHECK(look(0, &later, &changes) == NX_WAY_READY && changes == 1 && later.ip == where.ip + 77);
    CHECK(knock(1, 1));
    run_for(60000);
    CHECK(look(0, &later, &changes) == NX_WAY_READY && changes == 1);
    printf("a new public address is noticed within 23 s, and the next guest gets in\n");
    begin(9, 0);
    W.stun_dead = 1;
    place(0, NX_ROLE_HOST, 'P', 0, 0);
    start(0, 0);
    CHECK(!ready(0) && look(0, NULL, NULL) == NX_WAY_NO_STUN);
    W.stun_dead = 0;
    run_for(25000);
    CHECK(look(0, NULL, NULL) == NX_WAY_READY);
    printf("no answer from STUN is told after 5 s, and a host goes on asking\n");
    CHECK(look(0, NULL, &changes) == NX_WAY_READY && !changes);
    for (int i = 0; i < 10; ++i) {
        W.stun_dead = 1;
        run_for(4000);
        W.stun_dead = 0;
        run_for(12000);
    }
    CHECK(look(0, NULL, &changes) == NX_WAY_READY && !changes);
    W.stun_dead = 1;
    run_for(50000);
    W.stun_dead = 0;
    run_for(25000);
    CHECK(look(0, NULL, &changes) == NX_WAY_READY && changes == 1);
    printf("the same address after a pause of the network counts as a change, a lost packet does not\n");
    begin(10, 0);
    place(0, NX_ROLE_HOST, 'P', 0, 0);
    place(1, NX_ROLE_GUEST, 'P', 1, 0);
    start(0, 0);
    CHECK(ready(0) && knock(1, 1));
    unsigned answers = 0;
    for (int t = 0; t < 40; ++t) {
        W.machines[0].sents = 0;
        run_for(1000);
        for (int k = 0; k < W.machines[0].sents; ++k)
            answers += W.machines[0].sent[k].count;
    }
    CHECK(answers >= 16 && answers <= NX_WAY_ANSWERS + NX_WAY_TRIES);
    printf("a guest who waits for a loading host gets %u more packets in 40 s\n", answers);
    begin(11, 0);
    place(1, NX_ROLE_GUEST, 'P', 1, 0);
    start(1, 1);
    CHECK(ready(1) && look(1, &where, NULL) == NX_WAY_READY);
    W.routers[1].ip += 77;
    run_for(23000);
    CHECK(look(1, &later, &changes) == NX_WAY_READY && changes == 1 && later.ip == where.ip + 77);
    printf("a guest who waits for his host goes on asking for his own address\n");
}

static void hidden_ways(void)
{
    enum { GUESTS = 7 };
    static const uint32_t line = 0xf1234567;
    nx_place where;
    unsigned changes;
    for (int late = 0; late < 2; ++late) {
        nx_way *host = nx_way_start(NX_ROLE_HOST, &W.secrets, NULL, NULL, 0, NX_WAY_LIMIT_MS, 1000), *guest[GUESTS];
        nx_way_out out;
        int open = 0;
        CHECK(host && nx_way_look(host, &where, &changes) == NX_WAY_READY && !where.ip && !nx_way_next(host, 1000, &out));
        for (int i = 0; i < GUESTS; ++i) {
            nx_offer here = {{0}, {{0xf0000001, (uint16_t)(1 + i)}, {0, 0}, {0, 0}}}, there = {{0}, {{line + (uint32_t)i, (uint16_t)(9 + i)}, {0, 0}, {0, 0}}};
            memset(here.nonce, 100 + i, 16);
            memset(there.nonce, i + 1, 16);
            guest[i] = nx_way_start(NX_ROLE_GUEST, &W.secrets, there.nonce, NULL, 0, NX_WAY_STEAM_MS, 1000);
            CHECK(guest[i] && !nx_way_knows(host, there.nonce) && nx_way_meet(host, &there, 1000) && nx_way_knows(host, there.nonce));
            CHECK(!nx_way_meet(host, &there, 1000) && nx_way_meet(guest[i], &here, 1000));
        }
        for (uint64_t now = 1000; now < 1000 + NX_WAY_STEAM_MS; now += 20) {
            int through = !late || now >= 11000;
            while (nx_way_next(host, now, &out)) {
                CHECK(out.len == NX_OPEN_LEN && nxn_hidden(out.to.ip));
                if (through)
                    nx_way_feed(guest[out.to.ip - line], (nx_place){0xf0000001, (uint16_t)(1 + out.to.ip - line)}, out.data, out.len, now);
            }
            for (int i = 0; i < GUESTS; ++i)
                while (nx_way_next(guest[i], now, &out))
                    if (through || now < 1100)
                        nx_way_feed(host, (nx_place){line + (uint32_t)i, (uint16_t)(9 + i)}, out.data, out.len, now);
            if (late && now == 11000)
                for (int i = 0; i < GUESTS; ++i) {
                    nxn_hdr h = {.type = NXN_T_OPEN, .len = 17};
                    uint8_t body[17] = {0}, data[NX_NET_DGRAM_MAX];
                    memset(body, i + 1, 16);
                    h.payload = body;
                    nx_way_feed(host, (nx_place){line + (uint32_t)i, (uint16_t)(9 + i)}, data, nxn_build(W.secrets.key, &h, data), now);
                }
        }
        for (int i = 0; i < GUESTS; ++i) {
            open += nx_way_look(guest[i], &where, &changes) == NX_WAY_OPEN && where.ip == 0xf0000001 && where.port == 1 + i;
            nx_way_stop(guest[i]);
        }
        CHECK(open == GUESTS);
        nx_way_stop(host);
    }
    printf("seven guests on lines without STUN: open, also when nothing gets through for ten seconds\n");
}

static void slow_steam(void)
{
    nx_offer here = {{9}, {{0xf0000001, 1}, {0, 0}, {0, 0}}};
    uint8_t nonce[16] = {7};
    int sent = 0, late = 0;
    nx_way *guest = nx_way_start(NX_ROLE_GUEST, &W.secrets, nonce, NULL, 0, NX_WAY_STEAM_MS, 1000);
    CHECK(guest && nx_way_meet(guest, &here, 1000));
    for (uint64_t now = 1000; now < 1000 + NX_WAY_STEAM_MS; now += 20)
        for (nx_way_out out; nx_way_next(guest, now, &out); ++sent)
            late += now > 7100;
    CHECK(sent == 15 && late == 5);
    nx_way_stop(guest);
    printf("Steam may take twelve seconds: the guest sends once a second until then\n");
}

static void addresses(void)
{
    static const struct {
        uint32_t ip;
        int open, home;
    } t[] = {{0x00000001, 0, 0}, {0x01000000, 1, 0}, {0x09ffffff, 1, 0}, {0x0a000000, 0, 1}, {0x0affffff, 0, 1},
             {0x0b000000, 1, 0}, {0x643fffff, 1, 0}, {0x64400000, 0, 0}, {0x647fffff, 0, 0}, {0x64800000, 1, 0},
             {0x7effffff, 1, 0}, {0x7f000001, 0, 0}, {0x80000000, 1, 0}, {0xa9fdffff, 1, 0}, {0xa9fe0001, 0, 0},
             {0xa9ff0000, 1, 0}, {0xac0fffff, 1, 0}, {0xac100000, 0, 1}, {0xac1fffff, 0, 1}, {0xac200000, 1, 0},
             {0xbfffffff, 1, 0}, {0xc0000001, 0, 0}, {0xc0000100, 1, 0}, {0xc0000201, 0, 0}, {0xc0000300, 1, 0},
             {0xc0a7ffff, 1, 0}, {0xc0a80000, 0, 1}, {0xc0a8ffff, 0, 1}, {0xc0a90000, 1, 0}, {0xc611ffff, 1, 0},
             {0xc6120000, 0, 0}, {0xc613ffff, 0, 0}, {0xc6140000, 1, 0}, {0xc6336401, 0, 0}, {0xc6336500, 1, 0},
             {0xcb007101, 0, 0}, {0xcb007200, 1, 0}, {0xdfffffff, 1, 0}, {0xe0000001, 0, 0}, {0xefffffff, 0, 0},
             {0xf0000000, 0, 0}, {0xffffffff, 0, 0}};
    for (size_t i = 0; i < sizeof t / sizeof *t; ++i) {
        nx_place p = {t[i].ip, 1024}, low = {t[i].ip, 1023};
        CHECK(nx_place_public(p) == t[i].open && nx_place_home(p) == t[i].home);
        CHECK(!nx_place_public(low) && !nx_place_home(low));
    }
    printf("address table: %u lines\n", (unsigned)(sizeof t / sizeof *t));
}

static void fuzz(unsigned rounds)
{
    uint8_t good[NX_OPEN_LEN], sealed[NX_OFFER_LEN], b[128];
    unsigned moved = 0, opened = 0;
    begin(11, 0);
    memcpy(good, V_OPEN, sizeof good);
    memcpy(sealed, V_GUEST_OFFER, sizeof sealed);
    place(0, NX_ROLE_HOST, 'P', 0, 0);
    start(0, 0);
    CHECK(ready(0));
    nx_offer o = {{0}, {{0x50000001, 5000}, {0, 0}, {0, 0}}};
    memcpy(o.nonce, V_NONCE, 16);
    CHECK(nx_way_meet(W.machines[0].way, &o, W.now));
    for (unsigned i = 0; i < rounds; ++i) {
        nx_way_out out;
        size_t len = roll(sizeof b + 1);
        nx_offer got;
        for (size_t k = 0; k < sizeof b; ++k)
            b[k] = (uint8_t)roll(256);
        switch (roll(4)) {
        case 0:
            break;
        case 1:
            len = 20 + roll(40);
            memcpy(b, "\1\1\0\0\x21\x12\xa4\x42", 8);
            b[3] = (uint8_t)(len - 20);
            break;
        case 2:
            len = NX_OPEN_LEN;
            memcpy(b, good, len);
            b[roll(NX_OPEN_LEN)] ^= (uint8_t)(1 + roll(255));
            break;
        default:
            len = NX_OFFER_LEN;
            memcpy(b, sealed, len);
            b[roll(NX_OFFER_LEN)] ^= (uint8_t)(1 + roll(255));
        }
        uint8_t *exact = malloc(len ? len : 1);
        CHECK(exact);
        memcpy(exact, b, len);
        nx_place from = roll(2) ? (nx_place){0x50000001, 5000} : (nx_place){PUBLIC_STUN, STUN_PORT};
        nx_way_feed(W.machines[0].way, from, exact, len, W.now);
        if (len == NX_OFFER_LEN)
            opened += (unsigned)nx_offer_open(&W.secrets, NX_ROLE_GUEST, exact, &got);
        free(exact);
        while (nx_way_next(W.machines[0].way, W.now, &out))
            moved += out.len == NX_OPEN_LEN && out.data[36] == 1;
        W.now += roll(3);
    }
    CHECK(!moved && !opened && look(0, NULL, NULL) == NX_WAY_READY);
    printf("%u broken packets and offers: nothing got through\n", rounds);
}

int main(int argc, char **argv)
{
    uint32_t seeds = argc > 1 ? (uint32_t)strtoul(argv[1], NULL, 10) : 1000;
    addresses();
    begin(1, 0);
    hidden_ways();
    slow_steam();
    fuzz(argc > 2 ? (unsigned)strtoul(argv[2], NULL, 10) : 300000);
    party();
    pairs(seeds);
    begin(1, 0);
    printf("the way opens where it should\n");
    return 0;
}
