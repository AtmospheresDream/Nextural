#include "net_int.h"
#include "nx_call.h"
#include "nx_online.h"
#include "nx_online_keys.h"

#include <arpa/inet.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/prctl.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

enum { PLAYERS = 9, ROOMS = 4, KNOCKS = 64, HOUR = 3600 };
typedef enum { NONE, HOST, JOIN, OLD, LEAVE, FORGET_SESSION, LINKED, UNLINKED } command;

typedef struct player {
    int command, signed_only, cut, slept, ahead, state, peers, host_known, guest_known, alive, opened, account;
    char text[80], ended[24], line[80], out[120], old[65];
    nx_online_view view;
} player;

static struct {
    pthread_mutex_t lock;
    int status, stun_dead, host_away, closes, opens, knocks, busy, moved, sign, signs, clock;
    uint8_t old[NX_OFFER_LEN];
    struct {
        int used, count;
        uint8_t room[16], token[32], offer[NX_OFFER_LEN];
        struct {
            uint32_t number;
            uint8_t offer[NX_OFFER_LEN];
        } knock[KNOCKS];
    } rooms[ROOMS];
    player players[PLAYERS];
} *w;

int stun_port;
static int failed, linked;
static pid_t pids[PLAYERS];
static player *me;
static nx_net *net;
static uint32_t reached;

#define CHECK(x) (void)((x) || (printf("FAIL %s:%d %s\n", __FILE__, __LINE__, #x), ++failed))

static void nap(int ms)
{
    struct timespec t = {ms / 1000, ms % 1000 * 1000000L};
    nanosleep(&t, NULL);
}

static struct {
    nx_call_kind kind;
    uint8_t body[NX_CALL_BODY_MAX];
    uint64_t start;
} lanes[NX_LANES];

int nx_call_start(nx_call_lane lane, nx_call_kind kind, const void *body, size_t len)
{
    if (lanes[lane].kind)
        return 0;
    lanes[lane].kind = kind;
    lanes[lane].start = nx_net_now_ms();
    if (len)
        memcpy(lanes[lane].body, body, len);
    pthread_mutex_lock(&w->lock);
    w->opens += kind == NX_CALL_OPEN;
    pthread_mutex_unlock(&w->lock);
    return 1;
}

time_t __real_time(time_t *out);
time_t __wrap_time(time_t *out);
time_t __wrap_time(time_t *out) { return __real_time(out) + __atomic_load_n(&me->slept, __ATOMIC_RELAXED); }

uint64_t __real_nx_net_now_ms(void);
uint64_t __wrap_nx_net_now_ms(void);
uint64_t __wrap_nx_net_now_ms(void) { return __real_nx_net_now_ms() + (uint64_t)__atomic_load_n(&me->ahead, __ATOMIC_RELAXED) * 1000; }

int __real_nxo_signed(const uint8_t *message, size_t len, const uint8_t signature[64], const uint8_t (*keys)[32], size_t count);
int __wrap_nxo_signed(const uint8_t *message, size_t len, const uint8_t signature[64], const uint8_t (*keys)[32], size_t count);
int __wrap_nxo_signed(const uint8_t *message, size_t len, const uint8_t signature[64], const uint8_t (*keys)[32], size_t count)
{
    return !memcmp(message, "nextural player 1\n", 18) || __real_nxo_signed(message, len, signature, keys, count);
}

static int room_of(const uint8_t *body)
{
    for (int i = 0; i < ROOMS; ++i)
        if (w->rooms[i].used && !memcmp(w->rooms[i].room, body, 16))
            return i;
    return -1;
}

static int serve(nx_call_kind kind, const uint8_t *body, uint64_t since, uint8_t *answer, size_t *len)
{
    int r = room_of(body), mine = r >= 0 && !memcmp(w->rooms[r].token, body + 16, 32);
    uint32_t after, end;
    if (w->busy && (kind == NX_CALL_KNOCK || kind == NX_CALL_SIGN)) {
        --w->busy;
        return 429;
    }
    switch (kind) {
    case NX_CALL_OPEN:
        if (r >= 0 && !mine)
            return 409;
        for (int i = 0; r < 0 && i < ROOMS; ++i)
            if (!w->rooms[i].used) {
                r = i;
                memset(&w->rooms[r], 0, sizeof w->rooms[r]);
            }
        w->rooms[r].used = 1;
        memcpy(w->rooms[r].room, body, 16);
        memcpy(w->rooms[r].token, body + 16, 32);
        memcpy(w->rooms[r].offer, body + 48, NX_OFFER_LEN);
        return 204;
    case NX_CALL_WAIT:
        if (!mine)
            return 404;
        memcpy(&after, body + 48, 4);
        for (int i = 0; i < w->rooms[r].count; ++i)
            if (w->rooms[r].knock[i].number > after) {
                memcpy(answer + *len, &w->rooms[r].knock[i], 4 + NX_OFFER_LEN);
                *len += 4 + NX_OFFER_LEN;
            }
        return *len ? 200 : since > 2000 ? 204 : 0;
    case NX_CALL_KNOCK:
        ++w->knocks;
        if (r < 0)
            return 404;
        if (w->host_away) {
            memset(answer, 0, *len = 53);
            return 200;
        }
        w->rooms[r].knock[w->rooms[r].count].number = 1766620800u + (uint32_t)w->knocks;
        memcpy(w->rooms[r].knock[w->rooms[r].count++].offer, body + 16, NX_OFFER_LEN);
        answer[0] = 1;
        memcpy(answer + 1, w->moved ? w->old : w->rooms[r].offer, NX_OFFER_LEN);
        w->moved -= w->moved > 0;
        *len = 53;
        return 200;
    case NX_CALL_SIGN:
        if (!*body)
            return w->sign;
        ++w->signs;
        end = (uint32_t)(__real_time(NULL) + w->clock + 24 * HOUR);
        memset(answer, 0, *len = NX_PROOF_LEN);
        answer[0] = 1;
        memcpy(answer + 1, &end, 4);
        memset(answer + 5, *body, NX_PLAYER_LEN);
        memcpy(answer + 21, "\3Kim", 4);
        return 200;
    case NX_CALL_CLOSE:
        ++w->closes;
        if (mine)
            w->rooms[r].used = 0;
        return 204;
    default:
        return 404;
    }
}

int nx_call_look(nx_call_lane lane, uint8_t answer[NX_CALL_ANSWER_MAX], size_t *len)
{
    uint64_t since = nx_net_now_ms() - lanes[lane].start;
    int status;
    *len = 0;
    if (!lanes[lane].kind)
        return NX_CALL_BAD;
    if (since < 30)
        return 0;
    if (lanes[lane].kind == NX_CALL_STUN_NAME) {
        memcpy(answer, "\x7f\0\0\1", *len = 4);
        status = 200;
    } else {
        pthread_mutex_lock(&w->lock);
        status = w->status ? w->status : serve(lanes[lane].kind, lanes[lane].body, since, answer, len);
        pthread_mutex_unlock(&w->lock);
    }
    if (status)
        lanes[lane].kind = NX_CALL_NONE;
    return status;
}

void nx_call_stop(nx_call_lane lane) { lanes[lane].kind = NX_CALL_NONE; }

int nx_link_linked(void) { return __atomic_load_n(&linked, __ATOMIC_ACQUIRE); }
int nx_link_token(uint8_t token[NX_TOKEN_LEN])
{
    memset(token, me->account, NX_TOKEN_LEN);
    return nx_link_linked();
}
void nx_link_refused(void) { __atomic_store_n(&linked, 0, __ATOMIC_RELEASE); }

int __real_nxn_sock_send(nxn_sock *s, uint32_t ip, uint16_t port, const void *buf, size_t len);
int __wrap_nxn_sock_send(nxn_sock *s, uint32_t ip, uint16_t port, const void *buf, size_t len);
int __wrap_nxn_sock_send(nxn_sock *s, uint32_t ip, uint16_t port, const void *buf, size_t len)
{
    return __atomic_load_n(&me->cut, __ATOMIC_RELAXED) ? 0 : __real_nxn_sock_send(s, ip, port, buf, len);
}

nx_net *nx_session_net(void) { return net; }

int nx_session_open(const uint8_t key[16], uint16_t port, int signed_only)
{
    uint64_t now = nx_net_now_ms();
    ++me->opened;
    if (nx_net_prepare(net, 0, port, key, NULL, now))
        return 0;
    nx_net_signed_only(net, signed_only);
    return !nx_net_host(net, 0, 0, "Host", "_lobby", now);
}

int nx_session_enter(nx_place at, const uint8_t key[16])
{
    return !nx_net_join(net, 0, at.ip, at.port, key, "Kim", nx_net_now_ms());
}

void nx_session_reached(uint32_t ip) { reached = ip; }

static void ended(void *user, const char *reason)
{
    (void)user;
    snprintf(me->ended, sizeof me->ended, "%s%s", nx_online_ended(reason) ? "online: " : "", reason);
}

static int proven(void *user, const uint8_t key[16], int role, const uint8_t nonce[16], const uint8_t pub[NX_NET_PUBLIC_LEN],
                  const uint8_t proof[NX_NET_PROOF_LEN], uint8_t account[NX_NET_ACCOUNT_LEN], char name[NX_NET_PEER_NAME_MAX + 1])
{
    uint8_t bind[NX_BIND_LEN];
    nx_player who;
    (void)user;
    nx_proof_bind(key, role, nonce, pub, bind);
    if (!nx_proof_check(proof, bind, (uint64_t)time(NULL), &who))
        return 0;
    memcpy(account, who.id, NX_NET_ACCOUNT_LEN);
    memcpy(name, who.name, sizeof who.name);
    return 1;
}

static int any_map(void *user, const char *map)
{
    (void)user;
    (void)map;
    return 1;
}

static void obey(command c)
{
    uint8_t key[16];
    uint32_t ip;
    uint16_t port;
    switch (c) {
    case HOST:
        CHECK(nx_online_host(me->signed_only));
        break;
    case JOIN:
        CHECK(nx_online_join(me->text));
        break;
    case OLD:
        if (!linked && !nx_online_join(me->text) && !nx_net_join_code_parse(me->text, strlen(me->text), &ip, &port, key))
            CHECK(!nx_net_join(net, 0, ip, port, key, "Old", nx_net_now_ms()));
        break;
    case LEAVE:
        nx_online_leave();
        break;
    case FORGET_SESSION:
        nx_online_end(0);
        nx_net_leave(net);
        break;
    case LINKED:
    case UNLINKED:
        __atomic_store_n(&linked, c == LINKED, __ATOMIC_RELEASE);
        break;
    default:
        break;
    }
}

static void live(int i)
{
    nx_net_config cfg = {.max_peers = NX_NET_PEERS_MAX, .cb = {.session_end = ended, .map_allowed = any_map, .proven = proven}};
    prctl(PR_SET_PDEATHSIG, SIGKILL);
    me = &w->players[i];
    net = nx_net_create(&cfg);
    uint64_t longest = 0;
    for (int left = 0; !left;) {
        nx_net_peer peers[NX_NET_PEERS_MAX];
        uint8_t key[16];
        uint64_t now = nx_net_now_ms(), took;
        command c = (command)__atomic_load_n(&me->command, __ATOMIC_ACQUIRE);
        obey(c);
        nx_online_poll(now);
        nx_net_poll(net, now);
        nx_net_flush(net);
        took = nx_net_now_ms() - now;
        if (took > longest)
            longest = took;
        pthread_mutex_lock(&w->lock);
        nx_online_look(&me->view);
        snprintf(me->line, sizeof me->line, "%s", nx_online_line());
        snprintf(me->out, sizeof me->out, "%s", nx_online_way_out());
        me->state = (int)nx_net_state_get(net);
        me->peers = nx_net_peers(net, peers, NX_NET_PEERS_MAX);
        me->host_known = me->peers && peers[0].id == NX_NET_HOST_ID && peers[0].known;
        me->guest_known = me->peers > 1 && peers[1].known;
        if (!nx_net_session_key(net, key))
            nx_net_join_code_format(reached, (uint16_t)nx_net_local_port(net), key, me->old);
        left = me->alive < 0;
        if (c != NONE)
            __atomic_store_n(&me->command, NONE, __ATOMIC_RELEASE);
        pthread_mutex_unlock(&w->lock);
        nap(8);
    }
    CHECK(longest < 300);
    fprintf(stderr, "player %d: the longest frame took %llu ms\n", i, (unsigned long long)longest);
    nx_online_end(1500);
    nx_net_destroy(net);
    exit(failed != 0);
}

static void *stun(void *arg)
{
    int s = *(int *)arg;
    uint8_t in[64], out[32] = {1, 1, 0, 12, 0x21, 0x12, 0xa4, 0x42, [20] = 0, 0x20, 0, 8, 0, 1};
    struct sockaddr_in from;
    socklen_t size = sizeof from;
    while (recvfrom(s, in, sizeof in, 0, (struct sockaddr *)&from, &size) > 0) {
        uint32_t ip = ntohl(from.sin_addr.s_addr) ^ 0x2112a442u;
        uint16_t port = (uint16_t)(ntohs(from.sin_port) ^ 0x2112u);
        memcpy(out + 8, in + 8, 12);
        out[26] = (uint8_t)(port >> 8);
        out[27] = (uint8_t)port;
        for (int i = 0; i < 4; ++i)
            out[28 + i] = (uint8_t)(ip >> (24 - 8 * i));
        if (!__atomic_load_n(&w->stun_dead, __ATOMIC_RELAXED))
            sendto(s, out, sizeof out, 0, (struct sockaddr *)&from, size);
        size = sizeof from;
    }
    return NULL;
}

static void order(int i, command c, const char *text)
{
    if (text)
        snprintf(w->players[i].text, sizeof w->players[i].text, "%s", text);
    __atomic_store_n(&w->players[i].command, c, __ATOMIC_RELEASE);
    while (__atomic_load_n(&w->players[i].command, __ATOMIC_ACQUIRE))
        nap(2);
}

static player look(int i)
{
    player p;
    pthread_mutex_lock(&w->lock);
    p = w->players[i];
    pthread_mutex_unlock(&w->lock);
    return p;
}

static void set(int *what, int value)
{
    pthread_mutex_lock(&w->lock);
    __atomic_store_n(what, value, __ATOMIC_RELAXED);
    pthread_mutex_unlock(&w->lock);
}

static int until(int i, nx_online_step step, nx_online_why why, int ms)
{
    player p;
    for (int t = 0; t < ms; t += 10, nap(10)) {
        p = look(i);
        if (p.view.step == step && p.view.why == why)
            return 1;
    }
    printf("player %d: step %d why %d state %d '%s', wanted %d %d\n", i, p.view.step, p.view.why, p.state, p.line, step, why);
    return 0;
}

static int together(int i, int peers, int ms)
{
    for (int t = 0; t < ms; t += 10, nap(10))
        if (look(i).peers == peers)
            return 1;
    printf("player %d: %d peers, wanted %d\n", i, look(i).peers, peers);
    return 0;
}

static void leave_all(void)
{
    for (int i = 0; i < PLAYERS; ++i)
        order(i, LEAVE, NULL);
    for (int i = 0; i < PLAYERS; ++i)
        CHECK(until(i, NX_ONLINE_OFF, NX_WHY_NONE, 1000) && look(i).state == NX_NET_NONE);
}

static void sessions(void)
{
    char code[16], old[65], link[64];
    player p;
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 15000));
    p = look(0);
    snprintf(code, sizeof code, "%s", p.view.code);
    CHECK(p.view.host && strlen(code) == 14 && p.state == NX_NET_HOSTING && !strcmp(p.line, "Your game waits for players."));
    for (int i = 1; i < 8; ++i) {
        snprintf(link, sizeof link, i & 1 ? "%s" : "https://nextural.dev/join#%s", code);
        order(i, JOIN, link);
        if (i % 3 == 0)
            CHECK(until(i, NX_ONLINE_JOINED, NX_WHY_NONE, 15000));
    }
    for (int i = 1; i < 8; ++i)
        CHECK(until(i, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && together(i, 8, 5000));
    order(8, JOIN, code);
    for (int t = 0; t < 1500 && strcmp(look(8).ended, "full"); ++t)
        nap(10);
    CHECK(!strcmp(look(8).ended, "full") && until(8, NX_ONLINE_OFF, NX_WHY_NONE, 1000));

    order(3, LEAVE, NULL);
    CHECK(together(0, 7, 3000));
    order(3, JOIN, code);
    CHECK(until(3, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && together(0, 8, 3000));
    for (int t = 0; t < 1500 && look(0).view.coming; ++t)
        nap(10);
    CHECK(!look(0).view.coming);

    p = look(0);
    snprintf(old, sizeof old, "%s", p.old);
    order(5, LEAVE, NULL);
    CHECK(together(0, 7, 3000));
    order(5, OLD, old);
    CHECK(together(5, 8, 5000));
    order(5, LEAVE, NULL);

    set(&w->players[1].cut, 1);
    CHECK(until(1, NX_ONLINE_LOST, NX_WHY_NONE, 26000));
    set(&w->players[1].cut, 0);
    CHECK(until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 40000) && together(1, 7, 5000));

    memset(w->rooms, 0, sizeof w->rooms);
    nap(3000);
    CHECK(w->rooms[0].used && !strcmp(look(0).view.code, code));
    order(5, JOIN, code);
    CHECK(until(5, NX_ONLINE_JOINED, NX_WHY_NONE, 15000));

    int closes = w->closes;
    order(0, LEAVE, NULL);
    for (int i = 1; i < 8; ++i)
        CHECK(until(i, NX_ONLINE_OFF, NX_WHY_NONE, 5000) && !strcmp(look(i).ended, "host_left"));
    nap(300);
    CHECK(w->closes == closes + 1 && !w->rooms[0].used);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_FAILED, NX_WHY_NO_GAME, 15000) && !strcmp(look(1).line, "No open game has this code.") && strstr(look(1).out, "new code"));
    leave_all();
}

static int hears(int missed, int coming)
{
    for (int t = 0; t < 1000; ++t) {
        nx_online_view v = look(0).view;
        if (v.missed == missed && v.coming == coming)
            return 1;
        nap(10);
    }
    return 0;
}

static void troubles(void)
{
    char code[16];
    set(&w->status, 503);
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_SERVICE, NX_WHY_BUSY, 15000) && look(0).state == NX_NET_HOSTING && !*look(0).view.code);
    CHECK(strstr(look(0).out, "old way") && strlen(look(0).old) > 40);
    set(&w->status, NX_CALL_NO_WAY);
    CHECK(until(0, NX_ONLINE_SERVICE, NX_WHY_NO_SERVICE, 15000));
    order(1, JOIN, "0000-0000-0000");
    CHECK(until(1, NX_ONLINE_FAILED, NX_WHY_NO_SERVICE, 15000));
    set(&w->status, NX_CALL_TOO_OLD);
    order(1, JOIN, "0000-0000-0000");
    CHECK(until(1, NX_ONLINE_FAILED, NX_WHY_TOO_OLD, 15000) && strstr(look(1).line, "too old") && strstr(look(1).out, "old way"));
    CHECK(until(0, NX_ONLINE_SERVICE, NX_WHY_TOO_OLD, 35000) && look(0).state == NX_NET_HOSTING && strlen(look(0).old) > 40);
    set(&w->status, 0);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 35000));
    snprintf(code, sizeof code, "%s", look(0).view.code);

    set(&w->status, 404);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_KNOCKING, NX_WHY_NONE, 15000));
    nap(500);
    CHECK(look(1).view.step == NX_ONLINE_KNOCKING);
    set(&w->status, 0);
    CHECK(until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 15000));
    order(1, LEAVE, NULL);
    CHECK(until(1, NX_ONLINE_OFF, NX_WHY_NONE, 1000));

    set(&w->host_away, 1);
    set(&w->players[1].account, 9);
    order(1, LINKED, NULL);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_OPENING, NX_WHY_HOST_AWAY, 15000) && !strcmp(look(1).line, "Waiting for the host's game..."));
    CHECK(w->signs == 1);
    order(1, UNLINKED, NULL);
    int asked = w->knocks;
    nap(3000);
    CHECK(look(1).view.why == NX_WHY_HOST_AWAY && w->knocks == asked);
    set(&w->host_away, 0);
    CHECK(until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && w->knocks == asked + 1);
    CHECK(together(0, 2, 3000) && !look(0).guest_known);
    order(1, LEAVE, NULL);
    CHECK(until(1, NX_ONLINE_OFF, NX_WHY_NONE, 1000));

    set(&w->players[1].cut, 1);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_FAILED, NX_WHY_NO_ADDRESS, 15000) && look(1).state == NX_NET_NONE);
    set(&w->players[1].cut, 0);
    set(&w->players[0].cut, 1);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_OPENING, NX_WHY_NONE, 15000));
    asked = w->knocks;
    CHECK(until(1, NX_ONLINE_FAILED, NX_WHY_ROUTERS, 30000) && w->knocks == asked + 2);
    CHECK(hears(1, 0));
    set(&w->players[0].cut, 0);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 15000));
    CHECK(hears(0, 0));
    order(1, LEAVE, NULL);

    nx_offer old = {{7}, {{0x7f000002, 1024}, {0, 0}, {0, 0}}};
    nx_secrets secrets;
    char plain[NX_CODE_LEN + 1];
    CHECK(nx_code_read(code, plain));
    nx_code_secrets(plain, &secrets);
    nx_offer_seal(&secrets, NX_ROLE_HOST, &old, w->old);
    set(&w->moved, 2);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 40000) && !w->moved);
    order(1, LEAVE, NULL);

    set(&w->busy, 1);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_KNOCKING, NX_WHY_BUSY, 15000) && until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 15000));
    leave_all();

    set(&w->stun_dead, 1);
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_ADDRESS, NX_WHY_NO_ADDRESS, 15000) && look(0).state == NX_NET_HOSTING);
    set(&w->stun_dead, 0);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 25000));
    leave_all();

    w->players[0].signed_only = 1;
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 15000));
    order(1, JOIN, look(0).view.code);
    for (int t = 0; t < 1500 && strcmp(look(1).ended, "signed"); ++t)
        nap(10);
    CHECK(!strcmp(look(1).ended, "signed") && look(1).view.step == NX_ONLINE_OFF);
    int before = w->signs;
    set(&w->players[2].account, 9);
    order(2, LINKED, NULL);
    set(&w->busy, 1);
    order(2, JOIN, look(0).old);
    CHECK(until(2, NX_ONLINE_ADDRESS, NX_WHY_BUSY, 3000));
    order(2, LEAVE, NULL);
    set(&w->players[3].account, 8);
    order(3, LINKED, NULL);
    set(&w->busy, 1);
    uint64_t started = __real_nx_net_now_ms();
    order(3, JOIN, look(0).old);
    CHECK(until(3, NX_ONLINE_ADDRESS, NX_WHY_BUSY, 3000));
    CHECK(strstr(look(3).out, "tries again"));
    CHECK(until(3, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && w->signs == before + 1);
    CHECK(__real_nx_net_now_ms() - started >= 12000 && look(2).view.step == NX_ONLINE_OFF);
    CHECK(together(0, 2, 3000) && look(0).guest_known);
    set(&w->busy, 2);
    order(2, JOIN, look(0).old);
    CHECK(until(2, NX_ONLINE_ADDRESS, NX_WHY_BUSY, 3000));
    CHECK(until(2, NX_ONLINE_FAILED, NX_WHY_BUSY, 15000) && !w->busy);
    CHECK(strstr(look(2).out, "Try again") && !strstr(look(2).out, "old join code"));
    w->players[0].signed_only = 0;
    leave_all();
}

static void new_codes(void)
{
    char code[16];
    set(&w->status, 409);
    set(&w->opens, 0);
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_SERVICE, NX_WHY_NO_SERVICE, 15000) && w->opens == 3);
    nap(1500);
    CHECK(w->opens == 3 && look(0).view.step == NX_ONLINE_SERVICE);
    set(&w->status, 0);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 15000) && !strcmp(look(0).line, "Your game waits for players."));
    snprintf(code, sizeof code, "%s", look(0).view.code);

    set(&w->opens, 0);
    set(&w->players[0].slept, 60);
    nap(700);
    CHECK(w->opens == 1 && !strcmp(look(0).view.code, code) && look(0).view.step == NX_ONLINE_WAITING);

    order(2, LINKED, NULL);
    set(&w->sign, 403);
    set(&w->busy, 1);
    order(2, JOIN, look(0).old);
    CHECK(until(2, NX_ONLINE_JOINED, NX_WHY_NONE, 5000) && !w->busy);
    order(2, LEAVE, NULL);
    order(2, JOIN, code);
    CHECK(until(2, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && !look(2).view.unlinked);
    order(2, LEAVE, NULL);
    set(&w->sign, 410);
    set(&w->busy, 1);
    order(2, JOIN, code);
    CHECK(until(2, NX_ONLINE_ADDRESS, NX_WHY_BUSY, 15000));
    CHECK(until(2, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && look(2).view.unlinked && !look(0).view.unlinked);
    pthread_mutex_lock(&w->lock);
    w->rooms[0].token[0] ^= 1;
    pthread_mutex_unlock(&w->lock);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_OLD_CODE, 15000) && !strcmp(look(0).line, "This code no longer works."));
    nap(1000);
    CHECK(!strcmp(look(0).view.code, code) && look(2).state == NX_NET_JOINED);
    order(2, LEAVE, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 15000) && strcmp(look(0).view.code, code));
    CHECK(!strcmp(look(0).line, "The old code stopped working. Use this one."));
    snprintf(code, sizeof code, "%s", look(0).view.code);
    order(2, JOIN, code);
    CHECK(until(2, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && !look(2).view.unlinked);
    leave_all();
    memset(w->rooms, 0, sizeof w->rooms);
}

static void cancels(void)
{
    char code[16];
    for (int ms = 0; ms < 2600; ms += 130) {
        order(0, HOST, NULL);
        nap(ms);
        order(0, ms % 260 ? LEAVE : FORGET_SESSION, NULL);
        CHECK(look(0).view.step == NX_ONLINE_OFF && look(0).state == NX_NET_NONE);
    }
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 15000));
    snprintf(code, sizeof code, "%s", look(0).view.code);
    for (int ms = 0; ms < 2600; ms += 130) {
        order(1, JOIN, code);
        nap(ms);
        order(1, ms % 260 ? LEAVE : FORGET_SESSION, NULL);
        CHECK(look(1).view.step == NX_ONLINE_OFF && look(1).state == NX_NET_NONE);
    }
    order(1, JOIN, "K7QM-2XRA-90TF");
    order(1, HOST, NULL);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 25000));
    leave_all();
    nap(2500);
    for (int i = 0; i < ROOMS; ++i)
        CHECK(!w->rooms[i].used);
}

static void twins(void)
{
    char code[16];
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 15000));
    snprintf(code, sizeof code, "%s", look(0).view.code);
    for (int i = 1; i < 3; ++i) {
        w->players[i].account = 7;
        order(i, LINKED, NULL);
        order(i, JOIN, code);
        CHECK(until(i, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && together(0, 2, 3000));
    }
    CHECK(until(1, NX_ONLINE_OFF, NX_WHY_NONE, 3000) && !strcmp(look(1).ended, "elsewhere"));

    set(&w->players[2].cut, 1);
    CHECK(until(2, NX_ONLINE_LOST, NX_WHY_NONE, 26000) && !strcmp(look(2).ended, "online: timeout"));
    set(&w->players[2].cut, 0);
    CHECK(until(2, NX_ONLINE_JOINED, NX_WHY_NONE, 40000) && together(0, 2, 3000));
    nap(5000);
    CHECK(look(1).view.step == NX_ONLINE_OFF && look(1).state == NX_NET_NONE && look(2).view.step == NX_ONLINE_JOINED && look(0).peers == 2);
    leave_all();
}

static void visit(const char *code, int hours, int known)
{
    set(&w->players[1].slept, hours * HOUR);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && together(1, 2, 3000));
    nap(500);
    if (look(1).host_known != known)
        printf("a guest whose clock is %d hours ahead sees the host %s\n", hours, known ? "without a tick" : "with a tick");
    CHECK(look(1).host_known == known);
    order(1, LEAVE, NULL);
    CHECK(together(0, 1, 3000));
}

static int signs(int count)
{
    nap(1500);
    pthread_mutex_lock(&w->lock);
    count = w->signs == count && !w->busy;
    pthread_mutex_unlock(&w->lock);
    return count;
}

static void days(void)
{
    char code[16];
    w->players[0].account = 5;
    order(0, LINKED, NULL);
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 15000) && signs(1));
    snprintf(code, sizeof code, "%s", look(0).view.code);
    visit(code, 0, 1);
    visit(code, 47, 1);
    visit(code, 49, 0);

    set(&w->clock, 13 * HOUR);
    set(&w->busy, 1);
    set(&w->players[0].ahead, 13 * HOUR);
    CHECK(signs(1));
    visit(code, 47, 1);
    set(&w->players[0].ahead, 13 * HOUR + 61);
    CHECK(signs(2));
    visit(code, 49, 1);
    visit(code, 62, 0);

    set(&w->clock, 60 * HOUR);
    set(&w->players[0].slept, 47 * HOUR);
    CHECK(signs(3));
    visit(code, 62, 1);
    set(&w->sign, 410);
    set(&w->players[0].account, 0);
    set(&w->players[0].ahead, 26 * HOUR);
    CHECK(signs(3) && look(0).view.unlinked);
    visit(code, 62, 0);
    set(&w->players[0].account, 5);
    order(0, LINKED, NULL);
    CHECK(signs(4));
    visit(code, 62, 1);
    order(0, UNLINKED, NULL);
    visit(code, 62, 0);
    order(0, LINKED, NULL);
    CHECK(signs(5));
    visit(code, 62, 1);
    CHECK(!strcmp(look(0).view.code, code) && look(0).opened == 1);
    leave_all();
}

int main(int argc, char **argv)
{
    struct sockaddr_in at = {.sin_family = AF_INET, .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    socklen_t size = sizeof at;
    pthread_mutexattr_t shared;
    pthread_t thread;
    int s = socket(AF_INET, SOCK_DGRAM, 0), status;
    const char *part = argc > 1 ? argv[1] : "";
    w = mmap(NULL, sizeof *w, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
    if (w == MAP_FAILED || bind(s, (struct sockaddr *)&at, sizeof at) || getsockname(s, (struct sockaddr *)&at, &size))
        return 2;
    stun_port = ntohs(at.sin_port);
    pthread_mutexattr_init(&shared);
    pthread_mutexattr_setpshared(&shared, PTHREAD_PROCESS_SHARED);
    pthread_mutex_init(&w->lock, &shared);
    for (int i = 0; i < PLAYERS; ++i)
        if (!(pids[i] = fork()))
            live(i);
    pthread_create(&thread, NULL, stun, &s);
    if (!*part || !strcmp(part, "sessions"))
        sessions();
    if (!*part || !strcmp(part, "troubles"))
        troubles();
    if (!*part || !strcmp(part, "codes"))
        new_codes();
    if (!*part || !strcmp(part, "cancels"))
        cancels();
    if (!*part || !strcmp(part, "twins"))
        twins();
    if (!*part || !strcmp(part, "days"))
        days();
    for (int i = 0; i < PLAYERS; ++i)
        set(&w->players[i].alive, -1);
    for (int i = 0; i < PLAYERS; ++i)
        CHECK(waitpid(pids[i], &status, 0) == pids[i] && WIFEXITED(status) && !WEXITSTATUS(status));
    printf("online play %s: %d failed\n", part, failed);
    return failed != 0;
}
