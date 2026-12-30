#include "harness.h"

#include <time.h>
#include <unistd.h>

enum { PLAYERS = 9, MAIL = 4096 };

static int g_checks, g_fails;
#define CHECK(what) (g_checks++, (what) ? (void)0 : (void)(g_fails++, fprintf(stderr, "%s:%d: check failed: %s\n", __FILE__, __LINE__, #what)))

typedef struct mail {
    int from, box;
    size_t len;
    uint8_t data[NX_STEAM_LONGEST];
} mail;

static struct {
    mail post[MAIL];
    int count;
    int wants[PLAYERS], stale[PLAYERS], drops[PLAYERS], seen, looks;
} steam[PLAYERS];

static uint8_t key[16];
static uint64_t claimed;
static int joins, tickets, asked;
static uint32_t last_number;

static size_t changed_host(uint8_t *data, size_t len)
{
    nxn_hdr h;
    nxn_join_p join;
    uint8_t body[NX_NET_DGRAM_MAX];
    if (!claimed || nxn_parse(key, data, len, &h))
        return len;
    if (h.type == NXN_T_JOIN && nxn_dec_join(&h, &join)) {
        joins++;
        tickets += join.ticket_len || join.steam_id;
    }
    if (h.type != NXN_T_CHALLENGE)
        return len;
    memcpy(body, h.payload, h.len);
    for (int i = 0; i < 8; i++)
        body[36 + i] = (uint8_t)(claimed >> 8 * i);
    h.payload = body;
    return nxn_build(key, &h, data);
}

static uint64_t id_of(int who) { return UINT64_C(0x0110000100000100) + (uint64_t)who; }

static int whom(uint64_t id)
{
    CHECK(id >= id_of(0) && id < id_of(PLAYERS));
    return (int)(id - id_of(0));
}

static int s_send(int me, uint64_t to, int box, const void *data, size_t len)
{
    int you = whom(to);
    mail *m = &steam[you].post[steam[you].count];
    CHECK(me != you && len >= 2 && len <= NX_STEAM_LONGEST && box >= 0 && box < NX_STEAM_BOXES);
    steam[me].wants[you] = 1;
    if (!steam[you].wants[me] || steam[you].stale[me] || steam[you].count == MAIL)
        return 1;
    m->from = me;
    m->box = box;
    memcpy(m->data, data, len);
    m->len = 2 + changed_host(m->data + 2, len - 2);
    steam[you].count++;
    return 1;
}

static long s_take(int me, int box, uint64_t *from, void *data, size_t room)
{
    for (int i = 0; i < steam[me].count; i++) {
        mail *m = &steam[me].post[i];
        long len = (long)m->len;
        if (m->box != box)
            continue;
        CHECK(m->len <= room);
        *from = id_of(m->from);
        memcpy(data, m->data, m->len);
        steam[me].count--;
        memmove(m, m + 1, (size_t)(steam[me].count - i) * sizeof *m);
        return len;
    }
    return -1;
}

static void s_drop(int me, uint64_t who)
{
    int you = whom(who);
    steam[me].drops[you]++;
    steam[me].wants[you] = steam[me].stale[you] = 0;
    steam[you].wants[me] = 0;
}

static int s_about(int me, uint64_t who, int *ping)
{
    int you = whom(who);
    steam[me].looks++;
    *ping = 41;
    return steam[me].seen ? NX_STEAM_SEEN : steam[me].wants[you] && steam[you].wants[me] ? NX_STEAM_HIDDEN : NX_STEAM_CONNECTING;
}

#define TABLE(k)                                                                                                       \
    static int look_##k(uint64_t *self) { *self = id_of(k); return NX_STEAM_READY; }                                    \
    static int send_##k(uint64_t to, int box, const void *data, size_t len) { return s_send(k, to, box, data, len); }  \
    static long take_##k(int box, uint64_t *from, void *data, size_t room) { return s_take(k, box, from, data, room); } \
    static void drop_##k(uint64_t who) { s_drop(k, who); }                                                             \
    static int about_##k(uint64_t who, int *ping) { return s_about(k, who, ping); }
TABLE(0) TABLE(1) TABLE(2) TABLE(3) TABLE(4) TABLE(5) TABLE(6) TABLE(7) TABLE(8)
#define ROW(k) {look_##k, send_##k, take_##k, drop_##k, about_##k}
static const nx_steam tables[PLAYERS] = {ROW(0), ROW(1), ROW(2), ROW(3), ROW(4), ROW(5), ROW(6), ROW(7), ROW(8)};

typedef struct game {
    evlog ev;
    nx_net *n;
    uint32_t ip;
    uint16_t port;
    uint32_t seen_ip;
    uint16_t seen_port;
    uint8_t nonce[16];
} game;

static game all[PLAYERS];
static uint8_t opening[NX_NET_SMALL_MAX];
static size_t opening_len;
static nxn_sock turn;
static struct {
    uint16_t left, right, left_port, right_port;
} wires[PLAYERS];
static int relayed, refreshed;

static void nap(void)
{
    const struct timespec t = {0, 1000000};
    nanosleep(&t, NULL);
}

static void turn_work(void)
{
    uint8_t buf[2048];
    uint32_t ip;
    uint16_t port;
    long len;
    while (turn.open && (len = nxn_sock_recv(&turn, &ip, &port, buf, sizeof buf)) >= 0) {
        uint16_t channel = (uint16_t)(buf[0] << 8 | buf[1]), to = 0, as = 0;
        refreshed += len == 20 && !buf[0] && buf[1] == 4;
        for (int i = 0; i < PLAYERS && !to; i++) {
            if (wires[i].left_port == port && wires[i].left == channel)
                to = wires[i].right_port, as = wires[i].right;
            else if (wires[i].right_port == port && wires[i].right == channel)
                to = wires[i].left_port, as = wires[i].left;
        }
        if (!to || len < 4)
            continue;
        buf[0] = (uint8_t)(as >> 8);
        buf[1] = (uint8_t)as;
        changed_host(buf + 4, (size_t)(buf[2] << 8 | buf[3]));
        relayed++;
        nxn_sock_send(&turn, LOOPBACK, to, buf, (size_t)len);
    }
}

static void run(unsigned ms)
{
    uint64_t start = nx_net_now_ms();
    nx_net_small in;
    do {
        turn_work();
        for (int i = 0; i < PLAYERS; i++) {
            if (!all[i].n)
                continue;
            while (nx_net_take_small(all[i].n, &in))
                continue;
            nx_net_poll(all[i].n, nx_net_now_ms());
        }
        nap();
    } while (nx_net_now_ms() - start < ms);
}

static int until(int who, nx_net_state state)
{
    for (int i = 0; i < 100 && nx_net_state_get(all[who].n) != state; i++)
        run(20);
    return nx_net_state_get(all[who].n) == state;
}

static void open_games(int count, const char *bans)
{
    uint8_t body[NXN_OPEN_LEN] = {0};
    nxn_hdr h = {0};
    memset(steam, 0, sizeof steam);
    memset(all, 0, sizeof all);
    memset(key, 3, sizeof key);
    h.type = NXN_T_OPEN;
    h.len = NXN_OPEN_LEN - NXN_HDR - NXN_TAG;
    CHECK(h.len <= sizeof body);
    h.payload = body;
    opening_len = nxn_build(key, &h, opening);
    CHECK(opening_len == NXN_OPEN_LEN);
    for (int i = 0; i < count; i++) {
        all[i].n = mk_net_at(&all[i].ev, "mods", "build", 8, 0, i ? "" : bans);
        nx_net_direct(all[i].n, 0);
        nx_net_steam(all[i].n, &tables[i]);
    }
}

static void close_games(void)
{
    for (int i = 0; i < PLAYERS; i++) {
        nx_net_destroy(all[i].n);
        all[i].n = NULL;
    }
}

static int start_host(void)
{
    return !nx_net_prepare(all[0].n, LOOPBACK, 0, key, NULL, nx_net_now_ms()) &&
           !nx_net_host(all[0].n, LOOPBACK, 0, "host", "map01", nx_net_now_ms());
}

static nx_net_line line_for(int who, int way, uint32_t number, int from_host)
{
    nx_net_line l = {0};
    l.way = way;
    l.number = from_host ? number : 1;
    l.before = last_number;
    memcpy(l.nonce, all[who].nonce, sizeof l.nonce);
    if (way == NX_NET_STEAM)
        l.steam = from_host ? id_of(who) : id_of(0);
    else {
        l.channel = (uint16_t)(from_host ? wires[who].left : wires[who].right);
        l.server_ip = LOOPBACK;
        l.server_port = (uint16_t)nxn_sock_port(&turn);
    }
    return l;
}

static int meet(int who, int way, uint32_t number, const char *name)
{
    game *g = &all[who];
    nx_net_line line;
    CHECK(!nx_net_random(g->nonce, sizeof g->nonce));
    if (nx_net_prepare(g->n, LOOPBACK, 0, key, g->nonce, nx_net_now_ms()))
        return 0;
    if (way == NX_NET_RELAY) {
        nx_net_relay(all[0].n, LOOPBACK, (uint16_t)nxn_sock_port(&turn));
        nx_net_relay(g->n, LOOPBACK, (uint16_t)nxn_sock_port(&turn));
        wires[who].left = (uint16_t)(0x4000 + who);
        wires[who].right = (uint16_t)(0x4800 + who);
        wires[who].left_port = (uint16_t)nx_net_local_port(all[0].n);
        wires[who].right_port = (uint16_t)nx_net_local_port(g->n);
    }
    line = line_for(who, way, number, 1);
    if (!nx_net_line_add(all[0].n, &line, nx_net_now_ms(), &g->ip, &g->port))
        return 0;
    line = line_for(who, way, number, 0);
    if (!nx_net_line_add(g->n, &line, nx_net_now_ms(), &g->seen_ip, &g->seen_port))
        return 0;
    nx_net_send_small(all[0].n, g->ip, g->port, opening, opening_len);
    return !nx_net_join(g->n, LOOPBACK, g->seen_ip, g->seen_port, key, name, nx_net_now_ms());
}

static int come(int who, int way, uint32_t number, const char *name)
{
    return meet(who, way, number, name) && until(who, NX_NET_JOINED);
}

static int come_directly(int who, uint32_t number, const char *name)
{
    game *g = &all[who];
    CHECK(!nx_net_random(g->nonce, sizeof g->nonce));
    if (nx_net_prepare(g->n, LOOPBACK, 0, key, g->nonce, nx_net_now_ms()))
        return 0;
    nx_net_household(all[0].n, g->nonce, number, last_number);
    return !nx_net_join(g->n, LOOPBACK, LOOPBACK, (uint16_t)nx_net_local_port(all[0].n), key, name, nx_net_now_ms());
}

static int say(int from, int to, uint32_t what)
{
    nx_net_value v = {.num = what};
    return nx_net_send(all[from].n, 0, to, 1, &v, 1);
}

static void test_playing(void)
{
    nx_net_peer list[4];
    nx_net_stats was;
    nxn_sock stranger = {0};
    nxn_hdr h = {0};
    uint8_t hello[NXN_HELLO_MIN - NXN_HDR - NXN_TAG] = {NXN_HANDSHAKE_VERSION}, buf[NX_NET_DGRAM_MAX];
    uint32_t ip;
    uint16_t port;
    uint64_t host;
    open_games(4, "");
    CHECK(start_host());
    CHECK(come(1, NX_NET_STEAM, 77, "one") && come(2, NX_NET_RELAY, 78, "two") && come(3, NX_NET_RELAY, 0xFFFFFFF, "three"));
    CHECK(all[1].ip == 0xF000004Du && all[3].ip == 0xFFFFFFFFu && nxn_hidden(all[2].ip));
    CHECK(nx_net_way(all[0].n, 2) == NX_NET_STEAM && nx_net_way(all[0].n, 3) == NX_NET_RELAY);
    CHECK(nx_net_way(all[1].n, 1) == NX_NET_STEAM && nx_net_way(all[2].n, 1) == NX_NET_RELAY);
    CHECK(nx_net_way(all[1].n, 3) == -1 && nx_net_way(all[0].n, 1) == -1 && nx_net_way(all[0].n, 9) == -1);
    for (uint32_t i = 0; i < 50; i++) {
        CHECK(say(1, 1, i) && say(2, 1, i) && say(0, 0, i));
        run(5);
    }
    run(300);
    CHECK(all[0].ev.nrel == 100 && all[1].ev.nrel == 50 && all[2].ev.nrel == 50 && all[3].ev.nrel == 50);
    CHECK(nx_net_peers(all[0].n, list, 4) == 4 && list[1].person == id_of(1) && !list[0].person && !list[2].person);
    CHECK(nx_net_peers(all[1].n, list, 4) == 4 && list[0].person == id_of(0) && !list[1].person && !list[2].person);
    CHECK(relayed > 100 && all[0].n->peers[1].person == id_of(1) && !all[0].n->peers[1].steam_id && !all[0].n->peers[2].person);

    CHECK(!nxn_sock_open(&stranger, LOOPBACK, 0));
    hello[25] = 1;
    hello[26] = 'x';
    h.type = NXN_T_HELLO;
    h.len = sizeof hello;
    h.payload = hello;
    host = nxn_build(key, &h, buf);
    nx_net_stats_get(all[0].n, &was);
    CHECK(!nxn_sock_send(&stranger, LOOPBACK, (uint16_t)nx_net_local_port(all[0].n), buf, (size_t)host));
    CHECK(!nxn_sock_send(&stranger, LOOPBACK, (uint16_t)nx_net_local_port(all[0].n), opening, opening_len));
    run(200);
    nx_net_stats now;
    nx_net_stats_get(all[0].n, &now);
    CHECK(now.drop_source == was.drop_source + 2 && nxn_sock_recv(&stranger, &ip, &port, buf, sizeof buf) == -1);
    CHECK(!nx_net_send_small(all[0].n, LOOPBACK, (uint16_t)nxn_sock_port(&stranger), opening, opening_len));
    CHECK(nx_net_join(all[0].n, 0, LOOPBACK, 5, key, "x", 0) == NX_NET_E_STATE);
    nxn_sock_close(&stranger);

    uint8_t last[20] = {0, 4};
    nx_net_last(all[2].n, LOOPBACK, (uint16_t)nxn_sock_port(&turn), last, sizeof last);
    refreshed = 0;
    nx_net_leave(all[2].n);
    CHECK(nx_net_join(all[2].n, 0, LOOPBACK, 5, key, "x", 0) == NX_NET_E_ARG);
    run(200);
    CHECK(refreshed == 1 && all[0].ev.leaves == 1 && !strcmp(all[0].ev.leave_reason, "left"));
    nx_net_leave(all[0].n);
    CHECK(!steam[0].drops[1]);
    run(200);
    CHECK(steam[0].drops[1] == 1 && !steam[0].wants[1] && nx_net_state_get(all[1].n) == NX_NET_NONE);
    CHECK(!strcmp(all[1].ev.end_reason, "host_left") && !strcmp(all[3].ev.end_reason, "host_left"));
    CHECK(steam[1].drops[0] >= 1 && !steam[1].wants[0]);
    close_games();
}

static bool steam_on(void *u) { return u != NULL; }
static uint64_t steam_self(void *u) { return u ? id_of(2) : 0; }
static uint32_t steam_ticket(void *u, void *out, int cap, uint32_t *len, const nxn_steam_identity *who)
{
    CHECK(u && who->steam_id == id_of(0) && cap >= 234);
    memset(out, 0x5a, *len = 234);
    asked++;
    return 1;
}
static void steam_cancel(void *u, uint32_t ticket) { CHECK(u && ticket == 1); }

static void test_ticket(void)
{
    static const int ways[] = {NX_NET_RELAY, NX_NET_STEAM};
    joins = tickets = asked = 0;
    for (int i = 0; i < 2; i++) {
        open_games(3, "");
        all[2].n->steam = (nxn_steam){all, steam_on, steam_self, steam_ticket, NULL, NULL, steam_cancel, NULL, NULL, NULL};
        claimed = id_of(0);
        CHECK(start_host() && come(2, ways[i], 78, "two") && nx_net_way(all[2].n, 1) == ways[i]);
        claimed = 0;
        close_games();
    }
    CHECK(joins >= 2 && !tickets && !asked);
}

static void test_strangers(void)
{
    nx_net_stats was, now;
    uint8_t buf[2 + NX_NET_DGRAM_MAX] = {0}, tag[2];
    open_games(3, "");
    CHECK(start_host() && come(1, NX_NET_STEAM, 5, "one"));
    memcpy(tag, all[1].nonce, 2);
    run(100);
    memcpy(buf + 2, opening, opening_len);
    steam[0].wants[2] = 1;
    nx_net_stats_get(all[0].n, &was);
    uint32_t opens = all[0].n->opens;
    memcpy(buf, tag, 2);
    s_send(2, id_of(0), 0, buf, opening_len + 2);
    s_send(2, id_of(0), 1, buf, opening_len + 2);
    buf[0] ^= 1;
    s_send(1, id_of(0), 0, buf, opening_len + 2);
    s_send(1, id_of(0), 1, buf, opening_len + 2);
    run(100);
    nx_net_stats_get(all[0].n, &now);
    CHECK(all[0].n->opens == opens && !steam[0].count && now.drop_tag == was.drop_tag);
    buf[0] ^= 1;
    s_send(1, id_of(0), 1, buf, opening_len + 2);
    run(100);
    CHECK(all[0].n->opens == opens + 1);
    CHECK(nx_net_state_get(all[1].n) == NX_NET_JOINED);
    steam[0].seen = 1;
    run(1200);
    CHECK(steam[0].drops[1] >= 1);
    close_games();
}

static void test_slots(void)
{
    uint64_t now = nx_net_now_ms();
    uint32_t ip, first_ip = 0;
    uint16_t port, first = 0, again;
    nx_net_line l = {0};
    open_games(2, "");
    l.way = NX_NET_STEAM;
    l.steam = id_of(1);
    CHECK(!nx_net_line_add(all[0].n, &l, now, &ip, &port));
    CHECK(start_host() && come(1, NX_NET_STEAM, 5, "one"));
    for (int i = 0; i < NX_NET_LINES - 1; i++) {
        l.nonce[0] = (uint8_t)i;
        l.nonce[1] = 9;
        l.number = (uint32_t)i;
        CHECK(nx_net_line_add(all[0].n, &l, now + 100, &ip, &port) && port != all[1].port && (port - 1) / 128 == 0);
        if (!i) {
            first = port;
            first_ip = ip;
        }
    }
    l.nonce[1] = 10;
    CHECK(!nx_net_line_add(all[0].n, &l, now + 59000, &ip, &port));
    CHECK(nx_net_line_add(all[0].n, &l, now + 60200, &ip, &port) && port == first + 128);
    CHECK(nx_net_line_add(all[0].n, &l, now + 60200, &ip, &again) && again == port);
    CHECK(!nx_net_send_small(all[0].n, first_ip, first, opening, opening_len));
    CHECK(nx_net_send_small(all[0].n, ip, port, opening, opening_len));
    for (int i = 0; i < 300; i++) {
        l.nonce[2] = (uint8_t)i;
        l.nonce[3] = (uint8_t)(1 + i / 256);
        CHECK(nx_net_line_add(all[0].n, &l, now + 200000 + (uint64_t)i * 1000, &ip, &port) && port != all[1].port);
    }
    CHECK(!steam[0].drops[1] && nx_net_state_get(all[1].n) == NX_NET_JOINED);
    l.number = 1u << 28;
    l.nonce[4] = 1;
    CHECK(!nx_net_line_add(all[0].n, &l, now + 900000, &ip, &port));
    l.number = 1;
    l.way = NX_NET_DIRECT;
    CHECK(!nx_net_line_add(all[0].n, &l, now + 900000, &ip, &port));
    close_games();
}

static void test_load(void)
{
    uint8_t junk[3] = {0};
    nx_net_small small;
    open_games(2, "");
    CHECK(start_host() && come(1, NX_NET_STEAM, 5, "one"));
    for (int i = 0; i < 1500; i++)
        s_send(1, id_of(0), NX_STEAM_PLAY, junk, sizeof junk);
    (void)nx_net_take_small(all[0].n, &small);
    CHECK(steam[0].count >= 1500);
    for (int i = 0; i < 1100; i++)
        nap();
    (void)nx_net_take_small(all[0].n, &small);
    CHECK(!steam[0].count);
    run(100);
    CHECK(nx_net_state_get(all[1].n) == NX_NET_JOINED && !all[0].ev.leaves);
    for (int i = 0; i < 2600; i++) {
        nx_net_poll(all[1].n, nx_net_now_ms());
        if (i % 20 == 0)
            (void)nx_net_take_small(all[0].n, &small);
        CHECK(nx_net_quiet(all[1].n) < 1500);
        nap();
    }
    CHECK(all[1].n->now - all[1].n->peers[0].last_rx > 2000);
    run(100);
    CHECK(!nx_net_lose(all[0].n, 0) && !nx_net_lose(all[1].n, 1000) && nx_net_state_get(all[1].n) == NX_NET_JOINED);
    for (int i = 0; i < 1100; i++)
        nap();
    nx_net_poll(all[1].n, nx_net_now_ms());
    CHECK(nx_net_quiet(all[1].n) >= 1000);
    CHECK(nx_net_lose(all[1].n, 1000) && nx_net_state_get(all[1].n) == NX_NET_NONE && !strcmp(all[1].ev.end_reason, "timeout"));
    close_games();
}

static void flood(int way)
{
    nx_net_line l;
    uint32_t ip;
    uint16_t port;
    int worst = 0;
    open_games(8, "");
    CHECK(start_host());
    for (int i = 1; i < 8; i++)
        CHECK(come(i, way, (uint32_t)i * 10, "guest"));
    for (int round = 0; round < 800 && !all[0].ev.leaves; round++) {
        uint8_t buf[NX_NET_DGRAM_MAX];
        nxn_peer *p = &all[7].n->peers[0];
        for (int k = 0; k < 40 && p->used; k++) {
            nxn_hdr h = {0};
            uint8_t rec[2000];
            size_t len = put_rec(rec, NXN_R_MSG, 0, 2, (const uint8_t *)"\0\0\0\0", 4);
            for (int many = 1; many < 30; many++)
                len += put_rec(rec + len, NXN_R_MSG, 0, 2, (const uint8_t *)"\0\0\0\0", 4);
            h.type = NXN_T_DATA;
            h.sid = all[7].n->sid;
            p->tx_seq = (uint16_t)(p->tx_seq + 1);
            h.seq = p->tx_seq;
            h.len = (uint16_t)len;
            h.payload = rec;
            nxn_lock_take(all[7].n->lock);
            nxn_line_send(all[7].n, NX_STEAM_PLAY, p->ip, p->port, buf, nxn_build(p->tx_key, &h, buf));
            nxn_lock_drop(all[7].n->lock);
        }
        if (round % 20 == 0)
            for (int i = 1; i < 7; i++)
                CHECK(say(i, 1, (uint32_t)round));
        run(5);
    }
    run(200);
    CHECK(all[0].ev.leaves == 1 && all[0].ev.last_leave == 8 && !strcmp(all[0].ev.leave_reason, "flood"));
    for (int i = 1; i < 7; i++) {
        CHECK(nx_net_state_get(all[i].n) == NX_NET_JOINED);
        worst = all[i].n->peers[0].srtt > 300 ? i : worst;
    }
    CHECK(!worst);
    l = line_for(7, way, 70, 1);
    l.nonce[0] ^= 1;
    CHECK(!nx_net_line_add(all[0].n, &l, nx_net_now_ms(), &ip, &port));
    l.number = 71;
    l.channel = 0x4100;
    CHECK(nx_net_line_add(all[0].n, &l, nx_net_now_ms(), &ip, &port) == (way == NX_NET_RELAY));
    if (way == NX_NET_RELAY) {
        uint8_t junk[1204] = {(uint8_t)(wires[7].left >> 8), (uint8_t)wires[7].left, 0x04, 0xB0};
        (void)nx_net_stray(all[0].n);
        for (int i = 0; i < 100; i++) {
            CHECK(!nxn_sock_send(&turn, LOOPBACK, wires[7].left_port, junk, sizeof junk));
            nap();
        }
        run(50);
        CHECK(nx_net_stray(all[0].n) >= 40 * sizeof junk);
        junk[0] = 0x4F;
        CHECK(!nx_net_stray(all[0].n) && !nxn_sock_send(&turn, LOOPBACK, wires[7].left_port, junk, sizeof junk));
        run(50);
        CHECK(nx_net_stray(all[0].n) == sizeof junk);
    } else {
        run(3500);
        CHECK(steam[0].drops[7] == 1);
    }
    close_games();
}

static void test_loud_stranger(void)
{
    enum { ROUNDS = 400, LOUD = 100 };
    uint8_t hello[NXN_HELLO_MIN - NXN_HDR - NXN_TAG] = {NXN_HANDSHAKE_VERSION}, good[2 + NX_NET_DGRAM_MAX], mess[NX_STEAM_LONGEST];
    nxn_hdr h = {.type = NXN_T_HELLO, .len = sizeof hello, .payload = hello};
    nx_net_line l;
    uint32_t ip;
    uint16_t port;
    open_games(4, "");
    CHECK(start_host() && come(1, NX_NET_STEAM, 10, "one") && come(2, NX_NET_STEAM, 20, "two"));
    CHECK(!nx_net_random(all[3].nonce, sizeof all[3].nonce) && !nx_net_random(mess, sizeof mess));
    l = line_for(3, NX_NET_STEAM, 30, 1);
    CHECK(nx_net_line_add(all[0].n, &l, nx_net_now_ms(), &ip, &port));
    nx_net_send_small(all[0].n, ip, port, opening, opening_len);
    memcpy(good, all[3].nonce, 2);
    memcpy(mess, all[3].nonce, 2);
    for (int round = 0; round < ROUNDS; round++) {
        for (int k = 0; k < LOUD; k++) {
            hello[1] = (uint8_t)k;
            hello[2] = (uint8_t)round;
            size_t len = 2 + nxn_build(key, &h, good + 2);
            s_send(3, id_of(0), k % 5 ? NX_STEAM_PLAY : NX_STEAM_OPEN, k % 2 ? good : mess, k % 2 ? len : 3 + (size_t)(k * 11));
        }
        if (round % 20 == 0)
            CHECK(say(1, 1, (uint32_t)round) && say(2, 1, (uint32_t)round) && say(0, 0, (uint32_t)round));
        run(5);
    }
    run(200);
    CHECK(!all[0].ev.leaves && all[0].ev.nrel == 2 * ROUNDS / 20 && all[1].ev.nrel == ROUNDS / 20 && all[2].ev.nrel == ROUNDS / 20);
    CHECK(all[1].n->peers[0].srtt < 300 && all[2].n->peers[0].srtt < 300 && steam[0].count < LOUD);
    CHECK(come(3, NX_NET_STEAM, 40, "three"));
    close_games();
}

static void test_old_session(void)
{
    nx_net_line l;
    uint32_t ip;
    uint16_t port;
    open_games(3, "");
    CHECK(start_host() && come(1, NX_NET_STEAM, 5, "one"));
    run(500);
    l = line_for(1, NX_NET_STEAM, 5, 1);
    l.nonce[0] ^= 1;
    CHECK(nx_net_line_add(all[0].n, &l, nx_net_now_ms(), &ip, &port) && !steam[0].drops[1]);
    CHECK(nx_net_state_get(all[1].n) == NX_NET_JOINED);

    nx_net_destroy(all[1].n);
    steam[0].drops[1] = steam[1].drops[0] = 0;
    steam[0].wants[1] = steam[0].stale[1] = 1;
    steam[0].count = 0;
    memset(&all[1].ev, 0, sizeof all[1].ev);
    all[1].n = mk_net(&all[1].ev, "mods", "build", 8, 0);
    nx_net_direct(all[1].n, 0);
    nx_net_steam(all[1].n, &tables[1]);
    all[0].n->peers[1].kick_pending = 0;
    run(3200);
    CHECK(come(1, NX_NET_STEAM, 5, "one") && steam[0].drops[1] == 1);
    CHECK(nx_net_state_get(all[1].n) == NX_NET_JOINED && nx_net_self(all[1].n) > 1);
    close_games();
}

static void test_bans(const char *path)
{
    char text[512] = "";
    nx_net_ban list[4];
    FILE *f;
    remove(path);
    open_games(4, path);
    CHECK(!nx_net_marked(all[0].n) && start_host() && come(1, NX_NET_RELAY, 0x31207AB, "Rita") && come(2, NX_NET_STEAM, 9, "Sam"));
    CHECK(nx_net_kick(all[0].n, 3));
    run(100);
    nx_net_leave(all[0].n);
    run(200);
    CHECK(nx_net_marked(all[0].n) && !strcmp(all[2].ev.end_reason, "kicked"));
    CHECK(start_host() && come(1, NX_NET_RELAY, 0x31207AB, "Rita"));
    CHECK(meet(2, NX_NET_RELAY, 9, "Sam") && until(2, NX_NET_NONE) && !strcmp(all[2].ev.end_reason, "banned"));
    CHECK(come(3, NX_NET_STEAM, 9, "Tom") && nx_net_bans(all[0].n, list, 4) == 1 && all[0].n->nbans == 2);
    nx_net_leave(all[3].n);
    run(100);
    CHECK(meet(2, NX_NET_STEAM, 10, "Sam") && until(2, NX_NET_NONE) && !strcmp(all[2].ev.end_reason, "banned"));
    CHECK(nx_net_kick(all[0].n, 2));
    run(100);
    nx_net_leave(all[0].n);
    run(200);
    CHECK(nx_net_marked(all[0].n));
    f = fopen(path, "rb");
    if (f) {
        text[fread(text, 1, sizeof text - 1, f)] = 0;
        fclose(f);
    }
    CHECK(strstr(text, "ip 243.18.7.171 ") && strstr(text, "steam 76561197960265986 "));
    CHECK(start_host() && meet(1, NX_NET_RELAY, 0x31207AB, "Rita") && until(1, NX_NET_NONE) &&
          !strcmp(all[1].ev.end_reason, "banned"));
    CHECK(come(1, NX_NET_RELAY, 0x31207AC, "Rita") && come(3, NX_NET_STEAM, 0x31207AB, "Tom"));
    CHECK(nx_net_bans(all[0].n, list, 4) == 2 && list[0].kind == NX_NET_BAN_STEAM && nx_net_remove_ban(all[0].n, list[0].index));
    CHECK(nx_net_bans(all[0].n, list, 4) == 1 && come(2, NX_NET_RELAY, 9, "Sam"));
    close_games();
    remove(path);
}

static void test_households(const char *path)
{
    nx_net_ban list[4];
    remove(path);
    open_games(3, path);
    nx_net_direct(all[0].n, 1);
    nx_net_direct(all[1].n, 1);
    CHECK(start_host() && come_directly(1, 0x555, "Dora") && until(1, NX_NET_JOINED) && nx_net_way(all[0].n, 2) == NX_NET_DIRECT);
    CHECK(nx_net_kick(all[0].n, 2));
    run(100);
    CHECK(all[0].n->nbans == 2 && nx_net_bans(all[0].n, list, 4) == 1 && nx_net_marked(all[0].n));
    CHECK(meet(1, NX_NET_RELAY, 0x555, "Dora") && until(1, NX_NET_NONE) && !strcmp(all[1].ev.end_reason, "banned"));
    CHECK(come(2, NX_NET_RELAY, 0x556, "Rita"));
    CHECK(nx_net_remove_ban(all[0].n, list[0].index) && !all[0].n->nbans && come(1, NX_NET_RELAY, 0x555, "Dora"));
    CHECK(nx_net_kick(all[0].n, 3) && all[0].n->nbans == 1);
    run(100);
    CHECK(come_directly(1, 0x555, "Dora") && until(1, NX_NET_NONE) && !strcmp(all[1].ev.end_reason, "banned"));
    CHECK(come_directly(1, 0x557, "Dora") && until(1, NX_NET_JOINED));
    CHECK(nx_net_kick(all[0].n, nx_net_self(all[1].n)));
    run(100);
    last_number = 0x557;
    CHECK(meet(1, NX_NET_RELAY, 0x601, "Dora") && until(1, NX_NET_NONE) && !strcmp(all[1].ev.end_reason, "banned"));
    CHECK(come_directly(1, 0x602, "Dora") && until(1, NX_NET_NONE) && !strcmp(all[1].ev.end_reason, "banned"));
    CHECK(come(1, NX_NET_STEAM, 0x603, "Dora"));
    nx_net_leave(all[1].n);
    run(100);
    last_number = 0x558;
    CHECK(come(1, NX_NET_RELAY, 0x604, "Dora"));
    last_number = 0;
    close_games();
    remove(path);
}

static void test_channels(void)
{
    nx_net_line l;
    uint32_t ip, other_ip;
    uint16_t port, other, list[8];
    open_games(3, "");
    CHECK(start_host() && come(1, NX_NET_RELAY, 5, "one"));
    l = line_for(1, NX_NET_RELAY, 5, 1);
    l.nonce[0] ^= 1;
    CHECK(!nx_net_line_add(all[0].n, &l, nx_net_now_ms(), &ip, &port));
    CHECK(nx_net_channels(all[0].n, list, 8) == 1 && list[0] == 0x4001);
    CHECK(nx_net_line_add(all[0].n, &l, nx_net_now_ms() + 4000, &ip, &port) && port != all[1].port);
    CHECK(!nx_net_send_small(all[0].n, all[1].ip, all[1].port, opening, opening_len));
    CHECK(nx_net_channels(all[0].n, list, 8) == 0);
    l.channel = 0x4050;
    l.nonce[0] ^= 2;
    CHECK(nx_net_line_add(all[0].n, &l, nx_net_now_ms(), &ip, &port));
    l.nonce[0] ^= 4;
    CHECK(nx_net_line_add(all[0].n, &l, nx_net_now_ms(), &other_ip, &other) && other != port);
    l.nonce[0] ^= 8;
    l.server_port ^= 1;
    CHECK(!nx_net_line_add(all[0].n, &l, nx_net_now_ms(), &ip, &port));
    l.server_port ^= 1;
    l.channel = 0x5000;
    CHECK(!nx_net_line_add(all[0].n, &l, nx_net_now_ms(), &ip, &port));
    l.channel = 0x4051;
    nx_net_relay(all[0].n, 0, 0);
    CHECK(!nx_net_line_add(all[0].n, &l, nx_net_now_ms(), &ip, &port));
    close_games();
}

static void rubbish(uint16_t channel, size_t bytes)
{
    uint8_t junk[1204] = {(uint8_t)(channel >> 8), (uint8_t)channel, 0x04, 0xB0};
    for (size_t sent = 0; sent < bytes; sent += sizeof junk) {
        CHECK(!nxn_sock_send(&turn, LOOPBACK, (uint16_t)nx_net_local_port(all[0].n), junk, sizeof junk));
        if (sent / sizeof junk % 40 == 39)
            nap();
    }
    run(50);
    (void)nx_net_stray(all[0].n);
}

static void test_rubbish(void)
{
    nx_net_line bad = {.way = NX_NET_RELAY, .number = 90, .channel = 0x4100, .server_ip = LOOPBACK, .server_port = (uint16_t)nxn_sock_port(&turn)}, good = bad;
    uint32_t ip;
    uint16_t port;
    int knocks = 0;
    good.number = 91;
    good.channel = 0x4101;
    open_games(2, "");
    CHECK(start_host() && come(1, NX_NET_RELAY, 5, "one"));
    CHECK(nx_net_line_add(all[0].n, &good, nx_net_now_ms(), &ip, &port));
    rubbish(good.channel, 1000000);
    for (; knocks < 9; knocks++) {
        bad.nonce[0] = (uint8_t)knocks;
        if (!nx_net_line_add(all[0].n, &bad, nx_net_now_ms(), &ip, &port))
            break;
        rubbish(bad.channel, 1000000);
    }
    CHECK(knocks >= 4 && knocks <= 5);
    bad.channel = 0x4102;
    CHECK(!nx_net_line_add(all[0].n, &bad, nx_net_now_ms(), &ip, &port));
    good.nonce[0] = 1;
    CHECK(nx_net_line_add(all[0].n, &good, nx_net_now_ms(), &ip, &port));
    CHECK(nx_net_state_get(all[1].n) == NX_NET_JOINED && !all[0].ev.leaves);
    close_games();
}

static void leave_alone(int who, int thread, unsigned ms)
{
    uint64_t start = nx_net_now_ms();
    nx_net_small in;
    while (nx_net_now_ms() - start < ms) {
        turn_work();
        for (int i = 0; i < PLAYERS; i++) {
            while (all[i].n && (i != who || thread) && nx_net_take_small(all[i].n, &in))
                continue;
            if (all[i].n && i != who)
                nx_net_poll(all[i].n, nx_net_now_ms());
        }
        nap();
    }
}

static void crash(int who)
{
    all[who].n->peers[0].linked = 0;
    nx_net_destroy(all[who].n);
    memset(&all[who].ev, 0, sizeof all[who].ev);
    all[who].n = mk_net(&all[who].ev, "mods", "build", 8, 0);
    nx_net_direct(all[who].n, 0);
    nx_net_steam(all[who].n, &tables[who]);
}

static int at_home(const char *a, const char *b)
{
    nx_net_peer list[8];
    int n = nx_net_peers(all[0].n, list, 8), seen = 0;
    for (int i = 0; i < n; i++)
        seen += !strcmp(list[i].name, a) || !strcmp(list[i].name, b);
    return n == 3 && seen == 2;
}

static void test_one_home(int first, int second)
{
    for (int thread = 0; thread < 2; thread++) {
        int loads = 2 - thread, comes = 1 + thread;
        open_games(3, "");
        CHECK(start_host() && come(1, first, 500, "Player") && come(2, second, 500, "Player"));
        nx_net_leave(all[comes].n);
        run(100);
        leave_alone(loads, thread, NXN_GONE_MS + 500);
        CHECK(meet(comes, comes == 1 ? first : second, 500, "Player"));
        for (int i = 0; i < 100 && nx_net_state_get(all[comes].n) != NX_NET_JOINED; i++)
            leave_alone(loads, thread, 20);
        run(300);
        CHECK(nx_net_state_get(all[loads].n) == NX_NET_JOINED && nx_net_state_get(all[comes].n) == NX_NET_JOINED);
        CHECK(at_home("Player", "Player (2)"));
        close_games();
    }
}

static void test_silent_longest(int way)
{
    open_games(3, "");
    CHECK(start_host() && come(1, way, 500, "Player") && come(2, way, 500, "Player"));
    crash(2);
    run(1500);
    leave_alone(1, 0, NXN_GONE_MS + 300);
    CHECK(all[0].n->peers[2].used && meet(2, way, 500, "Player"));
    for (int i = 0; i < 100 && nx_net_state_get(all[2].n) != NX_NET_JOINED; i++)
        leave_alone(1, 0, 20);
    run(300);
    CHECK(nx_net_state_get(all[1].n) == NX_NET_JOINED && nx_net_state_get(all[2].n) == NX_NET_JOINED);
    CHECK(at_home("Player", "Player (2)"));
    close_games();
}

static void test_steam_ends(const char *path)
{
    nx_net_ban list[4];
    remove(path);
    open_games(3, path);
    CHECK(start_host() && come(1, NX_NET_STEAM, 9, "Ada"));
    for (int i = 0; i < 2; i++) {
        crash(1);
        run(NXN_GONE_MS + 300);
        CHECK(come(1, NX_NET_RELAY, 9, "Ada") && nx_net_way(all[0].n, nx_net_self(all[1].n)) == NX_NET_RELAY);
        CHECK(nx_net_peers(all[0].n, (nx_net_peer[4]){{0}}, 4) == 2);
    }
    CHECK(nx_net_kick(all[0].n, nx_net_self(all[1].n)));
    run(100);
    CHECK(nx_net_bans(all[0].n, list, 4) == 1 && list[0].kind == NX_NET_BAN_STEAM && !strcmp(list[0].name, "Ada"));
    CHECK(meet(1, NX_NET_RELAY, 9, "Ada") && until(1, NX_NET_NONE) && !strcmp(all[1].ev.end_reason, "banned") && nx_net_unproven(all[1].n));
    CHECK(meet(1, NX_NET_STEAM, 9, "Ada") && until(1, NX_NET_NONE) && !strcmp(all[1].ev.end_reason, "banned") && !nx_net_unproven(all[1].n));
    CHECK(come(2, NX_NET_STEAM, 9, "Cy"));
    close_games();
    remove(path);
}

static void test_two_of_a_home(const char *path)
{
    nx_net_ban list[4];
    remove(path);
    open_games(4, path);
    CHECK(start_host() && come(1, NX_NET_RELAY, 9, "Bob") && come(2, NX_NET_STEAM, 9, "Ann"));
    CHECK(nx_net_kick(all[0].n, 2) && nx_net_kick(all[0].n, 3));
    run(100);
    CHECK(nx_net_bans(all[0].n, list, 4) == 2);
    nx_net_leave(all[0].n);
    run(200);
    CHECK(start_host() && nx_net_bans(all[0].n, list, 4) == 2 && !strcmp(list[0].name, "Bob") && !strcmp(list[1].name, "Ann"));
    CHECK(nx_net_remove_ban(all[0].n, list[1].index) && come(2, NX_NET_STEAM, 9, "Ann"));
    CHECK(meet(1, NX_NET_RELAY, 9, "Bob") && until(1, NX_NET_NONE) && !strcmp(all[1].ev.end_reason, "banned"));
    CHECK(nx_net_bans(all[0].n, list, 4) == 1 && nx_net_remove_ban(all[0].n, list[0].index) && come(1, NX_NET_RELAY, 9, "Bob"));
    close_games();
    remove(path);
}

static void test_flood_home(void)
{
    nx_net_line l;
    uint32_t ip;
    uint16_t port;
    open_games(4, "");
    CHECK(start_host() && come(1, NX_NET_STEAM, 70, "Loud") && come(2, NX_NET_RELAY, 71, "Loud too"));
    nxn_kick(all[0].n, &all[0].n->peers[1], NXN_BYE_FLOOD);
    nxn_kick(all[0].n, &all[0].n->peers[2], NXN_BYE_FLOOD);
    run(200);
    CHECK(!nx_net_random(all[3].nonce, sizeof all[3].nonce));
    for (uint32_t home = 70; home < 72; home++) {
        l = line_for(3, NX_NET_STEAM, home, 1);
        CHECK(nx_net_line_add(all[0].n, &l, nx_net_now_ms(), &ip, &port));
    }
    l = line_for(1, NX_NET_STEAM, 80, 1);
    CHECK(!nx_net_line_add(all[0].n, &l, nx_net_now_ms(), &ip, &port));
    l = line_for(2, NX_NET_RELAY, 71, 1);
    l.channel = 0x4100;
    CHECK(!nx_net_line_add(all[0].n, &l, nx_net_now_ms(), &ip, &port));
    close_games();
}

int main(void)
{
    char dir[1024], path[1040];
    const char *tmp = getenv("TMPDIR");
    int len = snprintf(dir, sizeof dir, "%s/nx-lines-XXXXXX", tmp && *tmp ? tmp : "/tmp");
    if (len <= 0 || (size_t)len >= sizeof dir || !mkdtemp(dir))
        return 1;
    snprintf(path, sizeof path, "%s/bans.txt", dir);
    CHECK(!nxn_sock_open(&turn, LOOPBACK, 0));
    test_playing();
    test_ticket();
    test_load();
    test_strangers();
    test_slots();
    test_loud_stranger();
    flood(NX_NET_STEAM);
    flood(NX_NET_RELAY);
    test_old_session();
    test_bans(path);
    test_households(path);
    test_channels();
    test_rubbish();
    test_one_home(NX_NET_RELAY, NX_NET_RELAY);
    test_one_home(NX_NET_STEAM, NX_NET_STEAM);
    test_one_home(NX_NET_STEAM, NX_NET_RELAY);
    test_silent_longest(NX_NET_RELAY);
    test_silent_longest(NX_NET_STEAM);
    test_steam_ends(path);
    test_two_of_a_home(path);
    test_flood_home();
    nxn_sock_close(&turn);
    CHECK(!rmdir(dir));
    printf("lines: %d checks, %d failed\n", g_checks, g_fails);
    return g_fails ? 1 : 0;
}
