#include "net_int.h"
#include "nx_call.h"
#include "nx_online.h"
#include "nx_online_keys.h"
#include "nx_sha256.h"
#include "nx_turn.h"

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

enum { PLAYERS = NX_NET_PEERS_MAX + 1, ROOMS = 4, KNOCKS = 256, HOUR = 3600, POST = 64, TURN_DOORS = 2 };
typedef enum { NONE, HOST, JOIN, OLD, LEAVE, KICK, FORGET_SESSION, LINKED, UNLINKED } command;

typedef struct player {
    int getting;
    int command, signed_only, direct, cut, slept, ahead, state, peers, host_known, guest_known, alive, opened, account, steam, twin, ways[3], strays, leaks, port, loads, moved;
    char text[80], ended[24], line[100], out[120], old[65];
    nx_online_view view;
} player;

static struct {
    pthread_mutex_t lock;
    uint64_t accepted[60];
    int admitted, limited;
    int status, stun_dead, host_away, closes, opens, knocks, busy, moved, sign, signs, clock, relays, hosts, relay[PLAYERS], old_room, deaf, steam_sent, flood, slow, fails, period, one;
    uint8_t old[NX_WAYS_LEN], mark[16];
    struct {
        int used, count, after;
        uint8_t room[16], token[32], offer[NX_WAYS_LEN], old[NX_OFFER_LEN];
        struct {
            uint32_t number, household, before;
            uint8_t offer[NX_WAYS_LEN];
        } knock[KNOCKS];
    } rooms[ROOMS];
    player players[PLAYERS];
    int retried;
    pthread_mutex_t post;
    int wants[PLAYERS][PLAYERS];
    uint64_t hung, wanted[PLAYERS][PLAYERS];
    struct {
        int head, count;
        struct {
            uint16_t len;
            uint8_t data[NX_STEAM_LONGEST];
        } mail[POST];
    } boxes[PLAYERS][PLAYERS][NX_STEAM_BOXES];
} *w;

int stun_port, turn_port;
static int failed, linked;
static pid_t pids[PLAYERS];
static int participants = 9;
static int visiting;
static uint64_t held;
static player *me;
static nx_net *net;
static uint32_t reached;
static FILE *turn_orders;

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

static void leaks(const void *data, size_t len)
{
    const uint8_t *at = data;
    int port = __atomic_load_n(&me->port, __ATOMIC_RELAXED);
    const uint8_t mine[2][6] = {{127, 0, 0, 1, (uint8_t)port, (uint8_t)(port >> 8)}, {127, 0, 0, 1, (uint8_t)(port >> 8), (uint8_t)port}};
    for (size_t i = 0; port && !me->direct && i + 6 <= len; ++i)
        if (!memcmp(at + i, mine[0], 6) || !memcmp(at + i, mine[1], 6) || !memcmp(at + i, "127.0.", 6))
            __atomic_store_n(&me->leaks, 1, __ATOMIC_RELAXED);
}

int nx_call_start(nx_call_lane lane, nx_call_kind kind, const void *body, size_t len)
{
    if (lanes[lane].kind)
        return 0;
    if (__atomic_load_n(&w->status, __ATOMIC_RELAXED) == NX_CALL_NO_FIT && len)
        return NX_CALL_NO_FIT;
    leaks(body, len);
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

static int credential(uint8_t *answer, size_t *len)
{
    uint8_t sum[32];
    char name[64], hex[65];
    int n = snprintf(name, sizeof name, "%lld.p%d.%d", (long long)__real_time(NULL) + 43200, (int)(me - w->players), w->relays);
    uint32_t seconds = 43200;
    nx_hmac_sha256((const uint8_t *)"pretend", 7, name, (size_t)n, sum);
    nx_sha256_hex(sum, hex);
    memset(answer, 0, *len = NX_CREDENTIAL_LEN);
    memcpy(answer, &seconds, 4);
    answer[4] = (uint8_t)n;
    memcpy(answer + 5, name, (size_t)n);
    answer[260] = 32;
    memcpy(answer + 261, hex, 32);
    return 200;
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
    int r = room_of(body), mine = r >= 0 && !memcmp(w->rooms[r].token, body + 16, 32), again = 0;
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
        memcpy(w->rooms[r].offer, body + 48, NX_WAYS_LEN);
        memcpy(w->rooms[r].old, body + 48 + NX_WAYS_LEN, NX_OFFER_LEN);
        return 204;
    case NX_CALL_WAIT:
        if (!mine)
            return 404;
        memcpy(&after, body + 48, 4);
        memcpy(w->mark, body + 52, 16);
        while (w->rooms[r].after < w->rooms[r].count && w->rooms[r].knock[w->rooms[r].after].number <= after)
            ++w->rooms[r].after;
        for (int i = 0; i < w->rooms[r].count && *len + 12 + NX_WAYS_LEN <= NX_CALL_ANSWER_MAX; ++i)
            if (w->rooms[r].knock[i].number > after) {
                memcpy(answer + *len, &w->rooms[r].knock[i], 12 + NX_WAYS_LEN);
                *len += 12 + NX_WAYS_LEN;
            }
        return *len ? 200 : since > 2000 ? 204 : 0;
    case NX_CALL_KNOCK:
        if (visiting) {
            uint64_t now = __real_nx_net_now_ms();
            uint64_t *slot = &w->accepted[w->admitted % 60];
            if (*slot && now - *slot < 60000) {
                ++w->limited;
                return 429;
            }
            *slot = now;
            ++w->admitted;
        }
        ++w->knocks;
        if (w->old_room)
            return 426;
        if (r < 0)
            return 404;
        if (w->host_away) {
            memset(answer, 0, *len = 1 + NX_WAYS_LEN);
            return 200;
        }
        for (int i = w->rooms[r].after; i < w->rooms[r].count; ++i)
            again |= !memcmp(w->rooms[r].knock[i].offer, body + 16, NX_WAYS_LEN);
        if (!again) {
            if (w->rooms[r].count == KNOCKS || w->rooms[r].count - w->rooms[r].after >= (visiting ? 16 : 48))
                return 409;
            w->rooms[r].knock[w->rooms[r].count].number = 1766620800u + (uint32_t)w->knocks;
            w->rooms[r].knock[w->rooms[r].count].household = 77u + (uint32_t)(me - w->players) + 100u * (uint32_t)(me->moved + w->period);
            w->rooms[r].knock[w->rooms[r].count].before = w->rooms[r].knock[w->rooms[r].count].household - 100u;
            memcpy(w->rooms[r].knock[w->rooms[r].count++].offer, body + 16, NX_WAYS_LEN);
        }
        answer[0] = 1;
        memcpy(answer + 1, w->moved ? w->old : w->rooms[r].offer, NX_WAYS_LEN);
        w->moved -= w->moved > 0;
        *len = 1 + NX_WAYS_LEN;
        return 200;
    case NX_CALL_RELAY:
        ++w->relays;
        w->hosts += mine;
        if (w->old_room)
            return 426;
        return w->relay[me - w->players] ? w->relay[me - w->players] : credential(answer, len);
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
    if (since < 30 || (lanes[lane].kind == NX_CALL_WAIT && lanes[lane].start < __atomic_load_n(&w->hung, __ATOMIC_RELAXED) && since < 60000))
        return 0;
    if (lanes[lane].kind == NX_CALL_STUN_NAME || lanes[lane].kind == NX_CALL_TURN_NAME) {
        memcpy(answer, "\x7f\0\0\1\x7f\0\0\3", *len = lanes[lane].kind == NX_CALL_STUN_NAME || w->one ? 4 : 4 * TURN_DOORS);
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

int __real_nxn_sock_open(nxn_sock *s, uint32_t ip, uint16_t port);
int __wrap_nxn_sock_open(nxn_sock *s, uint32_t ip, uint16_t port);
int __wrap_nxn_sock_open(nxn_sock *s, uint32_t ip, uint16_t port)
{
    static nxn_sock *missed;
    if (w->one && me == w->players && net && s != &net->sock && !missed) {
        missed = s;
        return -1;
    }
    if (s == missed)
        __atomic_store_n(&w->retried, 1, __ATOMIC_RELAXED);
    return __real_nxn_sock_open(s, ip, port);
}

int __real_nxn_sock_send(nxn_sock *s, uint32_t ip, uint16_t port, const void *buf, size_t len);
int __wrap_nxn_sock_send(nxn_sock *s, uint32_t ip, uint16_t port, const void *buf, size_t len);
int __wrap_nxn_sock_send(nxn_sock *s, uint32_t ip, uint16_t port, const void *buf, size_t len)
{
    int turn = port == turn_port || port == turn_port + 1, cut = __atomic_load_n(&me->cut, __ATOMIC_RELAXED);
    leaks(buf, len);
    if (!turn && !me->direct)
        __atomic_store_n(&me->strays, 1, __ATOMIC_RELAXED);
    return cut == 1 || (cut == 2 && !turn) ? 0 : __real_nxn_sock_send(s, ip, port, buf, len);
}

static uint64_t steam_id(int i) { return 76561198000000001u + (uint64_t)(w->players[i].twin ? w->players[i].twin : i); }

static int steam_player(uint64_t id)
{
    for (int i = 0; i < participants; ++i)
        if (steam_id(i) == id)
            return i;
    return -1;
}

static int steam_look(uint64_t *self)
{
    *self = steam_id((int)(me - w->players));
    return __atomic_load_n(&me->steam, __ATOMIC_RELAXED);
}

const char *__wrap_nx_steam_why(void);
const char *__wrap_nx_steam_why(void)
{
    return __atomic_load_n(&w->fails, __ATOMIC_RELAXED) ? "Steam does not reach its relays." : NX_STEAM_CLOSED;
}

static int stands(int a, int b)
{
    uint64_t since = w->wanted[a][b] > w->wanted[b][a] ? w->wanted[a][b] : w->wanted[b][a];
    return w->wants[a][b] && w->wants[b][a] && __real_nx_net_now_ms() - since >= (uint64_t)__atomic_load_n(&w->slow, __ATOMIC_RELAXED);
}

static int steam_send(uint64_t to, int box, const void *data, size_t len)
{
    int mine = (int)(me - w->players), other = steam_player(to);
    leaks(data, len);
    CHECK(other >= 0 && len && len <= NX_STEAM_LONGEST);
    if (other < 0 || __atomic_load_n(&me->cut, __ATOMIC_RELAXED) == 1 || __atomic_load_n(&w->deaf, __ATOMIC_RELAXED) ||
        __atomic_load_n(&me->steam, __ATOMIC_RELAXED) == NX_STEAM_OFF)
        return 0;
    pthread_mutex_lock(&w->post);
    ++w->steam_sent;
    if (!w->wants[mine][other])
        w->wanted[mine][other] = __real_nx_net_now_ms();
    w->wants[mine][other] = 1;
    if ((!w->slow || stands(mine, other)) && w->boxes[other][mine][box].count < POST) {
        int at = (w->boxes[other][mine][box].head + w->boxes[other][mine][box].count++) % POST;
        w->boxes[other][mine][box].mail[at].len = (uint16_t)len;
        memcpy(w->boxes[other][mine][box].mail[at].data, data, len);
    }
    pthread_mutex_unlock(&w->post);
    return 1;
}

static long steam_take(int box, uint64_t *from, void *data, size_t room)
{
    int mine = (int)(me - w->players);
    long len = -1;
    pthread_mutex_lock(&w->post);
    for (int i = 0; i < participants && len < 0 && __atomic_load_n(&me->steam, __ATOMIC_RELAXED) != NX_STEAM_OFF; ++i)
        if (w->wants[mine][i] && w->boxes[mine][i][box].count) {
            int at = w->boxes[mine][i][box].head;
            len = w->boxes[mine][i][box].mail[at].len;
            CHECK((size_t)len <= room);
            memcpy(data, w->boxes[mine][i][box].mail[at].data, (size_t)len);
            w->boxes[mine][i][box].head = (at + 1) % POST;
            --w->boxes[mine][i][box].count;
            *from = steam_id(i);
        }
    pthread_mutex_unlock(&w->post);
    return len;
}

static void steam_drop(uint64_t who)
{
    int mine = (int)(me - w->players), other = steam_player(who);
    if (other < 0)
        return;
    pthread_mutex_lock(&w->post);
    w->wants[mine][other] = 0;
    for (int box = 0; box < NX_STEAM_BOXES; ++box)
        w->boxes[mine][other][box].count = 0;
    pthread_mutex_unlock(&w->post);
}

static int steam_about(uint64_t who, int *ping)
{
    int mine = (int)(me - w->players), other = steam_player(who), both;
    *ping = 20;
    pthread_mutex_lock(&w->post);
    both = other >= 0 && stands(mine, other);
    pthread_mutex_unlock(&w->post);
    return both ? NX_STEAM_HIDDEN : NX_STEAM_CONNECTING;
}

const nx_steam *__wrap_nx_steam_get(void);
const nx_steam *__wrap_nx_steam_get(void)
{
    static const nx_steam table = {steam_look, steam_send, steam_take, steam_drop, steam_about};
    return &table;
}

nx_net *nx_session_net(void) { return net; }

void nx_session_mark(uint8_t mark[16]) { memset(mark, 0x4d, 16); }

int nx_session_open(const uint8_t key[16], uint16_t port, int signed_only, int direct)
{
    CHECK(direct == me->direct);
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
    if (visiting && !strcmp(reason, "visit")) {
        nx_visit offer;
        CHECK(nx_net_visit(net, &offer) && offer.count == 1 && !strcmp(offer.mods[0].id, "yard"));
        held = offer.place;
    }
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
        reached = 0;
        CHECK(nx_online_host(me->signed_only, me->direct));
        break;
    case JOIN:
        reached = 0;
        CHECK(nx_online_join(me->text, me->direct));
        break;
    case OLD:
        nx_net_direct(net, 1);
        if (!linked && !nx_online_join(me->text, 1) && !nx_net_join_code_parse(me->text, strlen(me->text), &ip, &port, key))
            CHECK(!nx_net_join(net, 0, ip, port, key, "Old", nx_net_now_ms()));
        break;
    case KICK:
        CHECK(nx_net_kick(net, atoi(me->text)));
        break;
    case LEAVE:
        if (visiting && held) {
            nx_net_cancel_visit(net);
            held = 0;
        }
        nx_online_leave();
        reached = 0;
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
    nx_net_config cfg = {.max_peers = participants - 1, .cb = {.session_end = ended, .map_allowed = any_map, .proven = proven}};
    prctl(PR_SET_PDEATHSIG, SIGKILL);
    me = &w->players[i];
    static const char *const ids[] = {"yard"};
    if (visiting && !i) {
        cfg.nmods = 1;
        cfg.mod_ids = ids;
        cfg.mod_set_hash[0] = 1;
    }
    net = nx_net_create(&cfg);
    if (visiting && !i) {
        nx_visit_mod yard = {"yard", {1, 0, 1}, {1}};
        nx_net_offer(net, &yard, 1);
    }
    nx_online_warm();
    uint64_t longest = 0, late = 0, restart = 0;
    for (int left = 0; !left;) {
        nx_net_peer peers[NX_NET_PEERS_MAX];
        uint8_t key[16];
        uint64_t now = nx_net_now_ms(), begun = __real_nx_net_now_ms(), took;
        command c = (command)__atomic_load_n(&me->command, __ATOMIC_ACQUIRE);
        if (visiting && c == JOIN && held && !cfg.nmods) {
            nx_online_end(1500);
            nx_net_destroy(net);
            cfg.nmods = 1;
            cfg.mod_ids = ids;
            cfg.mod_set_hash[0] = 1;
            net = nx_net_create(&cfg);
            nx_online_warm();
            restart = __real_nx_net_now_ms() - begun;
            now = nx_net_now_ms();
            begun = __real_nx_net_now_ms();
        }
        if (visiting && c == JOIN)
            nx_net_request(net, held, held != 0);
        obey(c);
        nx_online_poll(now);
        nx_net_poll(net, now);
        nx_net_flush(net);
        took = __real_nx_net_now_ms() - begun;
        if (took > longest)
            longest = took;
        pthread_mutex_lock(&w->lock);
        nx_online_look(&me->view);
        snprintf(me->line, sizeof me->line, "%s", nx_online_line());
        snprintf(me->out, sizeof me->out, "%s", nx_online_way_out());
        me->state = (int)nx_net_state_get(net);
        me->peers = nx_net_peers(net, peers, NX_NET_PEERS_MAX);
        me->getting = nx_net_getting(net, -1, NULL);
        me->host_known = me->peers && peers[0].id == NX_NET_HOST_ID && peers[0].known;
        me->guest_known = me->peers > 1 && peers[1].known;
        me->old[0] = 0;
        if (reached && !nx_net_session_key(net, key))
            nx_net_join_code_format(reached, (uint16_t)nx_net_local_port(net), key, me->old);
        __atomic_store_n(&me->port, nx_net_local_port(net), __ATOMIC_RELAXED);
        memset(me->ways, 0, sizeof me->ways);
        for (int k = 0; k < me->peers; ++k)
            if (peers[k].id != nx_net_self(net) && nx_net_way(net, peers[k].id) >= 0)
                ++me->ways[nx_net_way(net, peers[k].id)];
        CHECK(!strstr(me->line, "127.") && !strstr(me->out, "127.") && !strstr(me->line, "240.") && (me->direct || !reached));
        left = me->alive < 0;
        if (c != NONE)
            __atomic_store_n(&me->command, NONE, __ATOMIC_RELEASE);
        pthread_mutex_unlock(&w->lock);
        int rest = 8 + __atomic_exchange_n(&me->loads, 0, __ATOMIC_RELAXED);
        begun = __real_nx_net_now_ms() + (uint64_t)rest;
        nap(rest);
        took = __real_nx_net_now_ms();
        if (took > begun + late)
            late = took - begun;
    }
    if (restart) {
        fprintf(stderr, "player %d: restart took %llu ms\n", i, (unsigned long long)restart);
        CHECK(restart < 2000 + late);
    }
    CHECK(longest < 300 + late);
    fprintf(stderr, "player %d: the longest frame took %llu ms\n", i, (unsigned long long)longest);
    nx_online_end(1500);
    nx_net_destroy(net);
    CHECK(!me->leaks && !me->strays);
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

static int says(int i, const char *line, int ms)
{
    for (int t = 0; t < ms; t += 10, nap(10))
        if (!strcmp(look(i).line, line))
            return 1;
    printf("player %d: '%s', wanted '%s'\n", i, look(i).line, line);
    return 0;
}

static int named_places(const char *shown)
{
    char code[NX_CODE_LEN + 1];
    nx_secrets key;
    nx_ways seen;
    int knocks = 0, named = 0;
    CHECK(nx_code_read(shown, code));
    nx_code_secrets(code, &key);
    pthread_mutex_lock(&w->lock);
    for (int r = 0; r < ROOMS; ++r)
        for (int i = 0; w->rooms[r].used && !memcmp(w->rooms[r].room, key.room, sizeof key.room) && i < w->rooms[r].count; ++i) {
            ++knocks;
            named += nx_ways_open(&key, NX_ROLE_GUEST, w->rooms[r].knock[i].offer, &seen) && (seen.open.ip || seen.home.ip);
        }
    pthread_mutex_unlock(&w->lock);
    CHECK(knocks > 0);
    return named;
}

static void leave_all(void)
{
    for (int i = 0; i < participants; ++i)
        order(i, LEAVE, NULL);
    for (int i = 0; i < participants; ++i)
        CHECK(until(i, NX_ONLINE_OFF, NX_WHY_NONE, 1000) && look(i).state == NX_NET_NONE);
}

static void sessions(void)
{
    char code[16], link[64];
    player p;
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 60000));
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

    CHECK(!*look(0).old && look(0).ways[NX_NET_STEAM] == 7 && !w->relays && w->steam_sent);
    for (int i = 1; i < 8; ++i)
        CHECK(look(i).view.way == NX_NET_STEAM && look(i).ways[NX_NET_STEAM] == 1);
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
    CHECK(!w->relays);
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
    for (int i = 0; i < 4; ++i)
        set(&w->players[i].direct, 1);
    for (int i = 0; i < 4; ++i)
        set(&w->players[i].steam, NX_STEAM_OFF);
    for (int i = 0; i < 4; ++i)
        set(&w->relay[i], 503);
    set(&w->status, 503);
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_SERVICE, NX_WHY_BUSY, 15000) && look(0).state == NX_NET_HOSTING && !*look(0).view.code);
    time_t day = (__real_time(NULL) / 86400 + 1) * 86400;
    strftime(code, sizeof code, "at %H:%M.", localtime(&day));
    CHECK(strstr(look(0).out, code) && strstr(look(0).out, "UDP") && strlen(look(0).old) > 40);
    set(&w->status, NX_CALL_NO_WAY);
    CHECK(until(0, NX_ONLINE_SERVICE, NX_WHY_NO_SERVICE, 15000));
    order(1, JOIN, "0000-0000-0000");
    CHECK(until(1, NX_ONLINE_FAILED, NX_WHY_NO_SERVICE, 15000));
    set(&w->status, NX_CALL_TOO_OLD);
    order(1, JOIN, "0000-0000-0000");
    CHECK(until(1, NX_ONLINE_FAILED, NX_WHY_TOO_OLD, 15000) && strstr(look(1).line, "too old") && strstr(look(1).out, "old way"));
    CHECK(until(0, NX_ONLINE_SERVICE, NX_WHY_TOO_OLD, 35000) && look(0).state == NX_NET_HOSTING && strlen(look(0).old) > 40);
    set(&w->status, NX_CALL_NO_FIT);
    order(1, JOIN, "0000-0000-0000");
    CHECK(until(1, NX_ONLINE_FAILED, NX_WHY_NO_FIT, 15000) && strstr(look(1).line, "Foehn do not fit") && strstr(look(1).out, "tools/play"));
    CHECK(until(0, NX_ONLINE_SERVICE, NX_WHY_NO_FIT, 35000) && look(0).state == NX_NET_HOSTING && strstr(look(0).out, "tools/play"));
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
    CHECK(!w->signs);
    order(1, UNLINKED, NULL);
    int asked = w->knocks;
    nap(3000);
    CHECK(look(1).view.why == NX_WHY_HOST_AWAY && w->knocks == asked);
    set(&w->host_away, 0);
    CHECK(until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && w->knocks == asked + 2);
    CHECK(together(0, 2, 3000) && !look(0).guest_known);
    order(1, LEAVE, NULL);
    CHECK(until(1, NX_ONLINE_OFF, NX_WHY_NONE, 1000));

    set(&w->players[1].cut, 1);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_FAILED, NX_WHY_NO_WAY, 15000) && look(1).state == NX_NET_NONE);
    CHECK(!strcmp(look(1).line, "Steam is not running, and the relay does not answer.") && !strcmp(look(1).out, "Start Steam, then start the game again."));
    set(&w->players[1].cut, 0);
    set(&w->players[0].cut, 1);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_OPENING, NX_WHY_NONE, 15000));
    asked = w->knocks;
    CHECK(until(1, NX_ONLINE_FAILED, NX_WHY_ROUTERS, 30000) && w->knocks == asked + 1);
    CHECK(hears(1, 0));
    set(&w->players[0].cut, 0);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 15000));
    CHECK(hears(0, 0));
    order(1, LEAVE, NULL);

    nx_ways old = {.nonce = {7}, .ways = NX_WAYS_DIRECT, .open = {0x7f000001, 1024}};
    nx_secrets secrets;
    char plain[NX_CODE_LEN + 1];
    CHECK(nx_code_read(code, plain));
    nx_code_secrets(plain, &secrets);
    nx_ways_seal(&secrets, NX_ROLE_HOST, &old, w->old);
    set(&w->moved, 1);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 40000) && !w->moved);
    order(1, LEAVE, NULL);

    set(&w->busy, 1);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_KNOCKING, NX_WHY_BUSY, 15000) && until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 15000));
    leave_all();

    set(&w->stun_dead, 1);
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_STARTING, NX_WHY_NO_WAY, 15000) && look(0).state == NX_NET_HOSTING);
    set(&w->stun_dead, 0);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 25000));
    leave_all();

    w->players[0].signed_only = 1;
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 60000));
    order(1, JOIN, look(0).view.code);
    for (int t = 0; t < 1500 && strcmp(look(1).ended, "signed"); ++t)
        nap(10);
    CHECK(!strcmp(look(1).ended, "signed") && look(1).view.step == NX_ONLINE_OFF);
    int before = w->signs;
    set(&w->players[2].account, 9);
    order(2, LINKED, NULL);
    set(&w->busy, 1);
    order(2, JOIN, look(0).old);
    CHECK(until(2, NX_ONLINE_KNOCKING, NX_WHY_BUSY, 3000));
    order(2, LEAVE, NULL);
    set(&w->players[3].account, 8);
    order(3, LINKED, NULL);
    set(&w->busy, 1);
    uint64_t started = __real_nx_net_now_ms();
    order(3, JOIN, look(0).old);
    CHECK(until(3, NX_ONLINE_KNOCKING, NX_WHY_BUSY, 3000));
    CHECK(strstr(look(3).out, "tries again"));
    CHECK(until(3, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && w->signs == before + 1);
    CHECK(__real_nx_net_now_ms() - started >= 12000 && look(2).view.step == NX_ONLINE_OFF);
    CHECK(together(0, 2, 3000) && look(0).guest_known);
    set(&w->busy, 2);
    order(2, JOIN, look(0).old);
    CHECK(until(2, NX_ONLINE_KNOCKING, NX_WHY_BUSY, 3000));
    CHECK(until(2, NX_ONLINE_FAILED, NX_WHY_BUSY, 15000) && !w->busy);
    CHECK(strstr(look(2).out, "Try again") && !strstr(look(2).out, "old join code"));
    w->players[0].signed_only = 0;
    leave_all();
}

static void new_codes(void)
{
    char code[16];
    set(&w->players[0].direct, 1);
    set(&w->players[2].direct, 1);
    set(&w->status, 409);
    set(&w->opens, 0);
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_SERVICE, NX_WHY_NO_SERVICE, 60000) && w->opens == 3);
    nap(1500);
    CHECK(w->opens == 3 && look(0).view.step == NX_ONLINE_SERVICE);
    set(&w->status, 0);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 60000) && !strcmp(look(0).line, "Your game waits for players."));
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
    CHECK(until(2, NX_ONLINE_KNOCKING, NX_WHY_BUSY, 15000));
    CHECK(until(2, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && look(2).view.unlinked && !look(0).view.unlinked);
    pthread_mutex_lock(&w->lock);
    w->rooms[0].token[0] ^= 1;
    pthread_mutex_unlock(&w->lock);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_OLD_CODE, 15000) && !strcmp(look(0).line, "This code no longer works."));
    nap(1000);
    CHECK(!strcmp(look(0).view.code, code) && look(2).state == NX_NET_JOINED);
    order(2, LEAVE, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 60000) && strcmp(look(0).view.code, code));
    CHECK(!strcmp(look(0).line, "The old code stopped working. Use this one."));
    snprintf(code, sizeof code, "%s", look(0).view.code);
    order(2, JOIN, code);
    CHECK(until(2, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && !look(2).view.unlinked);
    leave_all();
    memset(w->rooms, 0, sizeof w->rooms);
}

static void turn_say(const char *what)
{
    fprintf(turn_orders, "%s\n", what);
    fflush(turn_orders);
}

static void relay_only(int i)
{
    set(&w->players[i].steam, NX_STEAM_OFF);
}

static void cancel_visit(int relay)
{
    if (relay) {
        relay_only(0);
        relay_only(1);
    }
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 15000));
    order(1, JOIN, look(0).view.code);
    for (int i = 0; i < 2000 && (strcmp(look(1).ended, "visit") || look(0).getting != 1); ++i)
        nap(10);
    CHECK(!strcmp(look(1).ended, "visit") && look(0).getting == 1);
    nap(1000);
    order(1, LEAVE, NULL);
    for (int i = 0; i < 150 && look(0).getting; ++i)
        nap(10);
    CHECK(!look(0).getting && look(0).peers == 1);
}

static void crowd(int route, int cold, int wait_for_site)
{
    char code[16];
    const int guests = NX_NET_PEERS_MAX - 1;
    if (route == NX_NET_RELAY) {
        if (w->one)
            turn_say("shut 1");
        turn_say("delay 60");
        turn_say("loss 1.51");
        for (int i = cold; i < participants; ++i)
            relay_only(i);
    }
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 15000));
    snprintf(code, sizeof code, "%s", look(0).view.code);
    uint64_t start = __real_nx_net_now_ms();
    for (int i = 1; i <= guests; ++i)
        order(i, JOIN, code);
    if (visiting) {
        for (int k = 0; k < 3000; ++k) {
            int offers = 0;
            for (int i = 1; i <= guests; ++i)
                offers += !strcmp(look(i).ended, "visit");
            if (offers == guests && look(0).getting == guests)
                break;
            nap(10);
        }
        CHECK(look(0).getting == guests && look(0).peers == 1);
        for (int i = 1; i <= guests; ++i)
            CHECK(!strcmp(look(i).ended, "visit"));
        order(guests + 1, JOIN, code);
        for (int i = 0; i < 1500 && strcmp(look(guests + 1).ended, "full"); ++i)
            nap(10);
        CHECK(!strcmp(look(guests + 1).ended, "full"));
        printf("%d held places, %d knocks\n", look(0).getting, w->knocks);
        fflush(stdout);
        if (wait_for_site)
            CHECK(getchar() == '1');
        for (int i = 1; i <= guests; ++i)
            order(i, JOIN, code);
    }
    int ready = 0;
    uint64_t joining = wait_for_site ? __real_nx_net_now_ms() : start;
    for (; __real_nx_net_now_ms() - joining < (visiting ? 150000u : 60000u); nap(20)) {
        ready = 0;
        for (int i = 1; i <= guests; ++i) {
            player p = look(i);
            ready += p.view.step == NX_ONLINE_JOINED && p.view.way == route && p.peers == guests + 1;
        }
        if (ready == guests)
            break;
    }
    printf("%d guests on %s after %llu ms, %d knocks, %d opens, %d credentials\n", ready, route == NX_NET_STEAM ? "Steam" : "TURN",
           (unsigned long long)(__real_nx_net_now_ms() - start), w->knocks, w->opens, w->relays);
    CHECK(ready == guests && look(0).ways[route] == guests);
    CHECK(w->knocks <= (visiting ? 120 : 80) && w->opens <= 10);
    CHECK(w->relays == (route == NX_NET_STEAM ? 0 : guests + 1 + visiting));
    CHECK(!look(0).getting);
    if (w->one)
        CHECK(__atomic_load_n(&w->retried, __ATOMIC_RELAXED));
    if (visiting) {
        printf("%d limited knocks, %d still fetching\n", w->limited, look(0).getting);
        for (int i = 1; i <= guests; ++i) {
            player p = look(i);
            if (p.state != NX_NET_JOINED)
                printf("player %d, %d peers, '%s', '%s'\n", i, p.peers, p.line, p.ended);
        }
        CHECK(look(0).peers == guests + 1);
    } else if (ready == guests) {
        order(guests + 1, JOIN, code);
        for (int i = 0; i < 1500 && strcmp(look(guests + 1).ended, "full"); ++i)
            nap(10);
        CHECK(!strcmp(look(guests + 1).ended, "full"));
        order(guests, LEAVE, NULL);
        CHECK(together(0, guests, 3000));
        order(guests, JOIN, code);
        CHECK(until(guests, NX_ONLINE_JOINED, NX_WHY_NONE, 20000));
        for (int i = 0; i <= guests; ++i)
            CHECK(together(i, guests + 1, 3000));
    } else {
        for (int i = 1; i <= guests; ++i)
            if (look(i).peers != guests + 1)
                printf("player %d has %d peers, '%s', '%s'\n", i, look(i).peers, look(i).line, look(i).ended);
    }
    leave_all();
}

static void mixed(void)
{
    char code[16];
    uint64_t start = __real_nx_net_now_ms(), slow;
    set(&w->players[0].direct, 1);
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 60000) && !w->relays);
    slow = __real_nx_net_now_ms() - start;
    snprintf(code, sizeof code, "%s", look(0).view.code);
    for (int i = 3; i < 8; ++i)
        relay_only(i);
    for (int i = 6; i < 8; ++i)
        set(&w->players[i].direct, 1);
    start = __real_nx_net_now_ms();
    order(3, JOIN, code);
    CHECK(until(3, NX_ONLINE_JOINED, NX_WHY_NONE, 60000));
    start = __real_nx_net_now_ms() - start;
    printf("the host was ready after %d ms, the first guest on the relay after %d\n", (int)slow, (int)start);
    CHECK(start < slow + 8000);
    printf("the first guest on the relay does not need a second try\n");
    for (int i = 1; i < 8; ++i)
        if (i != 3)
            order(i, JOIN, code);
    for (int i = 1; i < 8; ++i)
        CHECK(until(i, NX_ONLINE_JOINED, NX_WHY_NONE, 30000));
    for (int i = 1; i < 8; ++i) {
        CHECK(together(i, 8, 5000));
        CHECK(look(i).view.way == (i < 3 ? NX_NET_STEAM : i < 6 ? NX_NET_RELAY : NX_NET_DIRECT));
    }
    player p = look(0);
    CHECK(p.ways[NX_NET_STEAM] == 2 && p.ways[NX_NET_RELAY] == 3 && p.ways[NX_NET_DIRECT] == 2 && w->relays == 4);
    printf("eight players, two through Steam, three through the relay, two directly\n");

    set(&w->players[4].cut, 1);
    CHECK(until(4, NX_ONLINE_LOST, NX_WHY_NONE, 26000));
    set(&w->players[4].cut, 0);
    CHECK(until(4, NX_ONLINE_JOINED, NX_WHY_NONE, 40000) && look(4).view.way == NX_NET_RELAY && w->relays == 4 && together(0, 8, 5000));
    printf("back over the relay with the same credential\n");
    leave_all();
}

static void moves(void)
{
    char code[16];
    for (int i = 0; i < 3; ++i)
        relay_only(i);
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 60000) && w->relays == 1 && w->hosts == 1);
    order(0, LEAVE, NULL);
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 60000) && w->relays == 2 && w->hosts == 2);
    printf("another game asks for another credential, because the service takes the old one back\n");
    set(&w->relays, 1);
    snprintf(code, sizeof code, "%s", look(0).view.code);
    order(1, JOIN, code);
    order(3, JOIN, code);
    CHECK(until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && until(3, NX_ONLINE_JOINED, NX_WHY_NONE, 30000));
    CHECK(look(1).view.way == NX_NET_RELAY && look(3).view.way == NX_NET_RELAY && look(3).view.lack == NX_LACK_THEIRS && w->relays == 3);
    int opens = w->opens;
    turn_say("forget");
    CHECK(until(1, NX_ONLINE_LOST, NX_WHY_NONE, 60000) && until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 60000) && until(3, NX_ONLINE_JOINED, NX_WHY_NONE, 60000));
    CHECK(together(0, 3, 5000) && w->opens > opens && w->opens <= opens + 2);
    printf("the relay forgets everybody, and everybody comes back\n");
    uint64_t start = __real_nx_net_now_ms();
    __atomic_store_n(&w->hung, start, __ATOMIC_RELAXED);
    turn_say("forget");
    CHECK(until(1, NX_ONLINE_LOST, NX_WHY_NONE, 60000) && until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 60000) && until(3, NX_ONLINE_JOINED, NX_WHY_NONE, 60000));
    printf("back %u ms after the host's address changed, while his long call hangs on the old one\n", (unsigned)(__real_nx_net_now_ms() - start));
    CHECK(__real_nx_net_now_ms() - start < 40000 && together(0, 3, 5000));
    opens = w->opens;
    set(&w->host_away, 1);
    set(&w->players[2].account, 9);
    order(2, LINKED, NULL);
    order(2, JOIN, code);
    CHECK(until(2, NX_ONLINE_OPENING, NX_WHY_HOST_AWAY, 15000) && w->signs == 1);
    order(2, UNLINKED, NULL);
    int asked = w->knocks;
    nap(3000);
    CHECK(look(2).view.why == NX_WHY_HOST_AWAY && w->knocks == asked);
    set(&w->host_away, 0);
    CHECK(until(2, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && w->knocks == asked + 1 && w->signs == 1);
    CHECK(together(0, 4, 3000) && !look(0).guest_known);
    order(2, LEAVE, NULL);
    CHECK(until(2, NX_ONLINE_OFF, NX_WHY_NONE, 1000) && together(0, 3, 5000));
    printf("a guest signs once, however long the host is away\n");
    set(&w->players[0].steam, NX_STEAM_READY);
    nap(1500);
    CHECK(w->opens <= opens + 3 && !strcmp(look(0).view.code, code));
    order(4, JOIN, code);
    CHECK(until(4, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && look(4).view.way == NX_NET_STEAM && together(0, 4, 3000) && look(0).ways[NX_NET_STEAM] == 1);
    printf("a host who starts Steam later gets guests through Steam too\n");
    leave_all();
}

static void turn_out(nx_turn *t, int door)
{
    uint8_t in[2048];
    struct sockaddr_in at;
    socklen_t size = sizeof at;
    nx_turn_out out;
    ssize_t n;
    for (; (n = recvfrom(door, in, sizeof in, MSG_DONTWAIT, (struct sockaddr *)&at, &size)) >= 0; size = sizeof at)
        nx_turn_feed(t, (nx_place){ntohl(at.sin_addr.s_addr), ntohs(at.sin_port)}, in, (size_t)n, nx_net_now_ms());
    while (nx_turn_next(t, nx_net_now_ms(), &out)) {
        at = (struct sockaddr_in){.sin_family = AF_INET, .sin_port = htons(out.to.port), .sin_addr.s_addr = htonl(out.to.ip)};
        sendto(door, out.data, out.len, 0, (struct sockaddr *)&at, sizeof at);
    }
}

static void flooder(const char *shown, const int *kilobytes)
{
    const nx_place servers[] = {{0x7f000001, (uint16_t)turn_port}, {0x7f000003, (uint16_t)turn_port}};
    uint8_t answer[NX_CALL_ANSWER_MAX], body[16 + NX_WAYS_LEN], junk[1104] = {0};
    int door = socket(AF_INET, SOCK_DGRAM, 0);
    struct sockaddr_in at = {.sin_family = AF_INET, .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    nx_ways offer = {.ways = NX_WAYS_RELAY}, host;
    nx_place server = {0, 0};
    nx_credential who;
    nx_secrets key;
    char code[NX_CODE_LEN + 1];
    size_t len;
    prctl(PR_SET_PDEATHSIG, SIGKILL);
    me = &w->players[8];
    if (bind(door, (struct sockaddr *)&at, sizeof at) || !nx_code_read(shown, code) || credential(answer, &len) != 200 || !nx_credential_read(answer, len, &who))
        _exit(9);
    nx_code_secrets(code, &key);
    nx_turn *t = nx_turn_start(servers, 2, &who, nx_net_now_ms());
    uint64_t last = nx_net_now_ms(), knock_at = 0, owed = 0;
    for (uint16_t channel = 0;; nap(5)) {
        if (!__atomic_load_n(kilobytes, __ATOMIC_RELAXED))
            _exit(0);
        uint64_t now = nx_net_now_ms();
        turn_out(t, door);
        if (nx_turn_look(t, &offer.relay) == NX_TURN_READY && now >= knock_at) {
            knock_at = now + 5000;
            nx_net_random(offer.nonce, sizeof offer.nonce);
            memcpy(body, key.room, 16);
            nx_ways_seal(&key, NX_ROLE_GUEST, &offer, body + 16);
            pthread_mutex_lock(&w->lock);
            len = 0;
            if (serve(NX_CALL_KNOCK, body, 0, answer, &len) == 200 && nx_ways_open(&key, NX_ROLE_HOST, answer + 1, &host) && host.ways & NX_WAYS_RELAY)
                channel = nx_turn_bind(t, host.relay, now, &server);
            pthread_mutex_unlock(&w->lock);
        }
        owed += channel ? (now - last) * (uint64_t)__atomic_load_n(kilobytes, __ATOMIC_RELAXED) : 0;
        last = now;
        for (at.sin_addr.s_addr = htonl(server.ip), at.sin_port = htons(server.port); channel && owed >= sizeof junk; owed -= sizeof junk) {
            nx_turn_keep(t, channel, now);
            memcpy(junk, (uint8_t[]){(uint8_t)(channel >> 8), (uint8_t)channel, 1100 >> 8, 1100 & 255}, 4);
            sendto(door, junk, sizeof junk, 0, (struct sockaddr *)&at, sizeof at);
        }
    }
}

static int stays(int seconds)
{
    for (int i = 0; i < seconds * 100; ++i, nap(10))
        if (look(1).peers != 3 || look(2).peers != 3)
            return 0;
    return 1;
}

static void floods(void)
{
    char code[16];
    pid_t bad;
    for (int i = 0; i < 3; ++i)
        relay_only(i);
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 60000));
    snprintf(code, sizeof code, "%s", look(0).view.code);
    order(1, JOIN, code);
    order(2, JOIN, code);
    CHECK(until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && until(2, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && together(1, 3, 3000) && together(2, 3, 3000));
    int opens = w->opens;
    set(&w->flood, 500);
    if (!(bad = fork()))
        flooder(code, &w->flood);
    CHECK(stays(30) && w->opens == opens);
    printf("half a megabyte a second of rubbish throws nobody out\n");
    set(&w->flood, 6000);
    for (int i = 0; i < 3000 && w->opens == opens; ++i)
        nap(10);
    CHECK(w->opens == opens + 1);
    set(&w->flood, 3000);
    CHECK(until(1, NX_ONLINE_LOST, NX_WHY_NONE, 30000) && until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 40000));
    nap(5000);
    CHECK(together(1, 3, 20000) && together(2, 3, 20000));
    CHECK(stays(12));
    CHECK(w->opens <= opens + 2 && !look(0).view.why);
    printf("a flood of megabytes costs the host one relay address, and no second one soon after\n");
    set(&w->flood, 0);
    CHECK(bad > 1 && waitpid(bad, NULL, 0) == bad);
    leave_all();
}

static void old_guest(const char *code)
{
    int s = socket(AF_INET, SOCK_DGRAM, 0), r = -1, opened = 0;
    struct sockaddr_in at = {.sin_family = AF_INET, .sin_addr.s_addr = htonl(INADDR_LOOPBACK)}, from;
    socklen_t size = sizeof at;
    static const uint8_t none[NX_OFFER_LEN];
    char plain[NX_CODE_LEN + 1];
    nx_secrets secrets;
    nx_offer mine = {{42}, {{0x7f000001, 0}, {0, 0}, {0, 0}}}, host;
    uint8_t sealed[NX_WAYS_LEN] = {0}, data[1300];
    struct timeval wait = {0, 100000};
    CHECK(!bind(s, (struct sockaddr *)&at, sizeof at) && !getsockname(s, (struct sockaddr *)&at, &size) && !setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, &wait, sizeof wait));
    mine.places[0].port = ntohs(at.sin_port);
    CHECK(nx_code_read(code, plain));
    nx_code_secrets(plain, &secrets);
    nx_offer_seal(&secrets, NX_ROLE_GUEST, &mine, sealed);
    for (int again = 0; again < 2; ++again) {
        pthread_mutex_lock(&w->lock);
        r = room_of(secrets.room);
        CHECK(r >= 0 && again == !!memcmp(w->rooms[r].old, none, sizeof none));
        w->rooms[r].knock[w->rooms[r].count].number = 1766620800u + (uint32_t)++w->knocks;
        w->rooms[r].knock[w->rooms[r].count].household = 1u << 31 | 5;
        memcpy(w->rooms[r].knock[w->rooms[r].count++].offer, sealed, sizeof sealed);
        CHECK(!again || nx_offer_open(&secrets, NX_ROLE_HOST, w->rooms[r].old, &host));
        pthread_mutex_unlock(&w->lock);
        if (!again)
            nap(4000);
    }
    CHECK(host.places[0].ip == 0x7f000002 && !host.places[1].ip);
    for (int i = 0; i < 50 && !opened; ++i) {
        size = sizeof from;
        ssize_t n = recvfrom(s, data, sizeof data, 0, (struct sockaddr *)&from, &size);
        opened = n == NX_OPEN_LEN && ntohl(from.sin_addr.s_addr) == host.places[0].ip && ntohs(from.sin_port) == host.places[0].port;
    }
    CHECK(opened && look(0).view.older == 1);
    close(s);
    printf("a guest with an older version meets only the relay of the host\n");
}

static void hidden_troubles(void)
{
    char code[16];
    relay_only(0);
    set(&w->relay[0], 402);
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_STARTING, NX_WHY_USED_UP, 15000) && !strcmp(look(0).line, "The relay is used up for now.") && !*look(0).view.code);
    CHECK(!strcmp(look(0).out, "Your game keeps trying the relay. Or start\nSteam, then start the game again."));
    set(&w->fails, 1);
    nap(50);
    CHECK(says(0, "The relay is used up for now.", 100) && strstr(look(0).out, "both of you have Steam"));
    set(&w->fails, 0);
    set(&w->players[0].steam, NX_STEAM_READY);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 5000) && w->relays == 1);
    leave_all();

    set(&w->relay[0], 503);
    set(&w->players[0].steam, NX_STEAM_WARMING);
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_STARTING, NX_WHY_NONE, 3000) && says(0, "Steam is getting ready...", 9000));
    CHECK(until(0, NX_ONLINE_STARTING, NX_WHY_NO_WAY, 20000) && !strcmp(look(0).line, "Steam is not ready yet, and the relay does not answer."));
    CHECK(!strcmp(look(0).out, "If that does not help, go online in Steam."));
    set(&w->players[0].steam, NX_STEAM_READY);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 5000));
    snprintf(code, sizeof code, "%s", look(0).view.code);

    relay_only(1);
    set(&w->relay[1], 402);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_FAILED, NX_WHY_USED_UP, 15000) && strstr(look(1).out, "both of you have Steam") && strstr(look(1).out, "Start Steam, then"));
    set(&w->relay[1], 503);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_FAILED, NX_WHY_NO_WAY, 15000) && !strcmp(look(1).out, "Start Steam, then start the game again."));
    set(&w->fails, 1);
    CHECK(says(1, "Steam does not work now, and the relay does not answer.", 1000));
    nap(50);
    CHECK(!strcmp(look(1).out, "Steam does not reach its relays.\nTry again in a moment."));
    set(&w->fails, 0);
    set(&w->relay[1], 404);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_FAILED, NX_WHY_NO_GAME, 15000));
    set(&w->relay[1], 429);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_FAILED, NX_WHY_BUSY, 15000));
    set(&w->relay[1], 0);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_FAILED, NX_WHY_NO_WAY, 40000));
    set(&w->old_room, 1);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_FAILED, NX_WHY_OLD_HOST, 15000) && !strcmp(look(1).line, "The host has an older Nextural."));
    order(2, JOIN, code);
    CHECK(until(2, NX_ONLINE_FAILED, NX_WHY_OLD_HOST, 15000) && !strcmp(look(2).out, "Ask the host to update it."));
    set(&w->old_room, 0);
    leave_all();
    printf("each way that is missing has its sentence\n");

    set(&w->relay[0], 0);
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 5000));
    snprintf(code, sizeof code, "%s", look(0).view.code);
    old_guest(code);
    leave_all();
}

static void falls(void)
{
    char code[16];
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 60000));
    snprintf(code, sizeof code, "%s", look(0).view.code);
    set(&w->deaf, 1);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_OPENING, NX_WHY_NONE, 15000) && !strcmp(look(1).line, "Connecting through Steam..."));
    CHECK(until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 40000) && look(1).view.way == NX_NET_RELAY && w->relays == 2);
    printf("Steam lets nothing through: the relay does\n");
    turn_say("revoke all");
    CHECK(until(1, NX_ONLINE_LOST, NX_WHY_NONE, 60000) && until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 90000) && look(1).view.way == NX_NET_RELAY && w->relays == 4);
    printf("a host with Steam gets a new relay as soon as the old one is gone\n");
    set(&w->relay[2], 503);
    order(2, JOIN, code);
    CHECK(until(2, NX_ONLINE_FAILED, NX_WHY_NOT_THROUGH, 40000) && !strcmp(look(2).line, "The two games did not reach each other."));
    leave_all();
    set(&w->deaf, 0);

    set(&w->players[2].direct, 1);
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 60000));
    order(2, JOIN, look(0).view.code);
    CHECK(until(2, NX_ONLINE_JOINED, NX_WHY_NONE, 20000) && look(2).view.way == NX_NET_STEAM && look(2).view.hidden_only);
    CHECK(!named_places(look(0).view.code));
    printf("a yes of the guest alone opens nothing direct\n");
    leave_all();
    set(&w->players[2].direct, 0);

    set(&w->players[0].direct, 1);
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 60000));
    snprintf(code, sizeof code, "%s", look(0).view.code);
    set(&w->relay[2], 402);
    set(&w->players[2].steam, NX_STEAM_READY);
    set(&w->deaf, 1);
    order(2, JOIN, code);
    CHECK(until(2, NX_ONLINE_FAILED, NX_WHY_ASK_DIRECT, 40000) && look(2).state == NX_NET_NONE && look(0).peers == 1);
    order(2, LEAVE, NULL);
    set(&w->players[2].steam, NX_STEAM_OFF);
    order(2, JOIN, code);
    CHECK(until(2, NX_ONLINE_FAILED, NX_WHY_ASK_DIRECT, 40000) && look(2).state == NX_NET_NONE && look(0).peers == 1);
    order(2, LEAVE, NULL);
    set(&w->players[2].steam, NX_STEAM_READY);
    printf("a yes of the host alone opens nothing direct, the guest is asked\n");
    set(&w->players[2].direct, 1);
    order(2, JOIN, code);
    CHECK(until(2, NX_ONLINE_JOINED, NX_WHY_NONE, 20000) && look(2).view.way == NX_NET_DIRECT);
    CHECK(named_places(code) == 1);
    order(2, LEAVE, NULL);
    set(&w->deaf, 0);
    set(&w->players[0].cut, 2);
    order(2, JOIN, code);
    CHECK(until(2, NX_ONLINE_JOINED, NX_WHY_NONE, 40000) && look(2).view.way == NX_NET_STEAM);
    set(&w->players[0].cut, 0);
    printf("both said yes: direct first, and Steam when the routers do not let it through\n");
    leave_all();
    set(&w->players[2].direct, 0);
    set(&w->players[0].direct, 0);

    set(&w->players[4].twin, 5);
    order(4, HOST, NULL);
    CHECK(until(4, NX_ONLINE_WAITING, NX_WHY_NONE, 15000));
    set(&w->relay[5], 402);
    order(5, JOIN, look(4).view.code);
    CHECK(until(5, NX_ONLINE_FAILED, NX_WHY_USED_UP, 15000) && strstr(look(5).out, "different Steam accounts"));
    set(&w->relay[5], 0);
    order(5, JOIN, look(4).view.code);
    CHECK(until(5, NX_ONLINE_JOINED, NX_WHY_NONE, 30000) && look(5).view.way == NX_NET_RELAY && look(5).view.lack == NX_LACK_SECOND);
    printf("two computers with one Steam account meet through the relay\n");
    leave_all();
}

static int comes_only_through(int i, int ready_at, int ms)
{
    int seen = 0;
    for (int t = 0; t < ms; t += 10, nap(10)) {
        player p = look(i);
        if (t >= ready_at)
            set(&w->players[i].steam, NX_STEAM_READY);
        seen |= p.view.why || p.view.step == NX_ONLINE_FAILED || p.view.way == NX_NET_RELAY;
        if (p.view.step == (p.view.host ? NX_ONLINE_WAITING : NX_ONLINE_JOINED))
            return !seen && t >= ready_at;
    }
    printf("player %d: step %d '%s'\n", i, look(i).view.step, look(i).line);
    return 0;
}

static void slow_steam(void)
{
    char code[16];
    int knocks;
    for (int i = 0; i < PLAYERS; ++i)
        set(&w->relay[i], 503);
    set(&w->players[0].steam, NX_STEAM_WARMING);
    order(0, HOST, NULL);
    CHECK(says(0, "Steam is getting ready...", 9000) && comes_only_through(0, 9000, 20000));
    snprintf(code, sizeof code, "%s", look(0).view.code);
    set(&w->players[1].steam, NX_STEAM_WARMING);
    order(1, JOIN, code);
    CHECK(says(1, "Steam is getting ready...", 9000) && comes_only_through(1, 6000, 20000));
    set(&w->players[2].steam, NX_STEAM_WARMING);
    order(2, JOIN, code);
    CHECK(comes_only_through(2, 9000, 20000));
    printf("a Steam that needs six or nine seconds is waited for\n");

    set(&w->slow, 9000);
    order(3, JOIN, code);
    CHECK(until(3, NX_ONLINE_JOINED, NX_WHY_NONE, 25000) && look(3).view.way == NX_NET_STEAM);
    set(&w->slow, 0);
    printf("a session of Steam that needs nine seconds is waited for\n");

    for (int i = 0; i < PLAYERS; ++i)
        set(&w->relay[i], 0);
    set(&w->players[1].steam, NX_STEAM_OFF);
    CHECK(until(1, NX_ONLINE_LOST, NX_WHY_NONE, 5000));
    CHECK(until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && look(1).view.way == NX_NET_RELAY && together(0, 4, 3000));
    CHECK(look(2).view.step == NX_ONLINE_JOINED && look(3).view.step == NX_ONLINE_JOINED);
    printf("Steam closes in the game: the guest comes back through the relay at once\n");

    set(&w->relay[2], 402);
    set(&w->players[2].steam, NX_STEAM_OFF);
    CHECK(until(2, NX_ONLINE_LOST, NX_WHY_NONE, 5000) && look(2).view.returns);
    CHECK(until(2, NX_ONLINE_FAILED, NX_WHY_USED_UP, 15000));
    nap(200);
    knocks = w->knocks;
    nap(5000);
    CHECK(until(2, NX_ONLINE_FAILED, NX_WHY_USED_UP, 100) && !look(2).view.returns && w->knocks == knocks);
    printf("a relay that is used up ends the way back at once\n");
    leave_all();
}

static int all_play(int guests, int ms)
{
    for (int t = 0; t < ms; t += 10, nap(10))
        for (int i = 1; i <= guests; ++i)
            if (look(i).view.step != NX_ONLINE_JOINED) {
                printf("player %d is out after %d ms: '%s'\n", i, t, look(i).line);
                return 0;
            }
    return 1;
}

static void host_steam_ends(int guests)
{
    int lost[PLAYERS] = {0}, back[PLAYERS] = {0}, left = guests, last = 0, knocks;
    char code[16];
    uint64_t start;
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 60000));
    snprintf(code, sizeof code, "%s", look(0).view.code);
    for (int i = 1; i <= guests; ++i)
        order(i, JOIN, code);
    for (int i = 1; i <= guests; ++i)
        CHECK(until(i, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && look(i).view.way == NX_NET_STEAM);
    CHECK(together(0, guests + 1, 3000) && w->relays == 0 && all_play(guests, 5000));

    knocks = w->knocks;
    set(&w->players[0].loads, 9000);
    CHECK(all_play(guests, 12000));
    if (w->knocks != knocks)
        printf("%d questions while the host loads a map\n", w->knocks - knocks);
    CHECK(w->knocks == knocks && !w->relays);
    set(&w->players[0].cut, 1);
    CHECK(all_play(guests, 7000));
    set(&w->players[0].cut, 0);
    CHECK(all_play(guests, 3000) && w->knocks <= knocks + 2 * guests && !w->relays);
    knocks = w->knocks;
    CHECK(all_play(guests, 8000) && w->knocks == knocks);
    printf("the host loads for 9 seconds and is cut off for 7, and %d guests stay\n", guests);

    if (guests == 7)
        set(&w->players[7].moved, 1);
    start = __real_nx_net_now_ms();
    set(&w->players[0].steam, NX_STEAM_OFF);
    for (int ms = 0; left && ms < 60000; nap(5)) {
        ms = (int)(__real_nx_net_now_ms() - start);
        for (int i = 1; i <= guests; ++i) {
            player p = look(i);
            if (!lost[i] && p.view.step != NX_ONLINE_JOINED)
                lost[i] = ms;
            if (lost[i] && !back[i] && p.view.step == NX_ONLINE_JOINED)
                back[i] = ms, last = i < 7 ? ms : last, --left;
        }
    }
    printf("Steam of the host ends, %d guests:", guests);
    for (int i = 1; i <= guests; ++i)
        printf(" %d.%d to %d.%d s", lost[i] / 1000, lost[i] / 100 % 10, back[i] / 1000, back[i] / 100 % 10);
    printf(", %d questions, %d credentials\n", w->knocks - knocks, w->relays);
    CHECK(!left && last < 15000 && back[7] < 35000);
    for (int i = 1; i <= guests; ++i)
        CHECK(look(i).view.way == NX_NET_RELAY);
    CHECK(together(0, guests + 1, 3000) && all_play(guests, 5000) && w->relays == guests + 1);
    leave_all();
}

static void cancels(void)
{
    char code[16];
    relay_only(1);
    for (int ms = 0; ms < 2600; ms += 130) {
        order(0, HOST, NULL);
        nap(ms);
        order(0, ms % 260 ? LEAVE : FORGET_SESSION, NULL);
        CHECK(look(0).view.step == NX_ONLINE_OFF && look(0).state == NX_NET_NONE);
    }
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 60000));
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
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 60000));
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

static void kicked(void)
{
    char code[16];
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 60000));
    snprintf(code, sizeof code, "%s", look(0).view.code);
    for (int i = 1; i < 3; ++i) {
        set(&w->players[i].steam, NX_STEAM_OFF);
        order(i, JOIN, code);
        CHECK(until(i, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && look(i).view.way == NX_NET_RELAY);
    }
    CHECK(together(0, 3, 3000));
    order(0, KICK, "2");
    CHECK(until(1, NX_ONLINE_OFF, NX_WHY_NONE, 5000) && !strcmp(look(1).ended, "kicked"));
    set(&w->period, 1);
    order(1, JOIN, code);
    for (int t = 0; t < 1500 && strcmp(look(1).ended, "banned"); ++t)
        nap(10);
    CHECK(!strcmp(look(1).ended, "banned"));
    order(2, LEAVE, NULL);
    order(2, JOIN, code);
    CHECK(until(2, NX_ONLINE_JOINED, NX_WHY_NONE, 15000) && together(0, 2, 3000));
    set(&w->period, 0);
    leave_all();
}

static void visit(const char *code, int hours, int known)
{
    set(&w->players[1].slept, hours * HOUR);
    order(1, JOIN, code);
    CHECK(until(1, NX_ONLINE_JOINED, NX_WHY_NONE, 60000) && together(1, 2, 3000));
    nap(500);
    if (look(1).host_known != known)
        printf("a guest whose clock is %d hours ahead sees the host %s\n", hours, known ? "without a tick" : "with a tick");
    CHECK(look(1).host_known == known);
    order(1, LEAVE, NULL);
    CHECK(together(0, 1, 3000));
}

static int signed_times(int count)
{
    pthread_mutex_lock(&w->lock);
    count = w->signs == count && !w->busy;
    pthread_mutex_unlock(&w->lock);
    return count;
}

static int signs(int count)
{
    for (int t = 0; t < 15000 && !signed_times(count); t += 10)
        nap(10);
    nap(1500);
    return signed_times(count);
}

static void days(void)
{
    char code[16];
    w->players[0].account = 5;
    order(0, LINKED, NULL);
    order(0, HOST, NULL);
    CHECK(until(0, NX_ONLINE_WAITING, NX_WHY_NONE, 60000) && signs(1));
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
    for (int t = 0; t < 15000 && !look(0).view.unlinked; t += 10)
        nap(10);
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

static pid_t start_turnd(const char *self)
{
    char path[512], line[64];
    int in[2], out[2];
    const char *slash = strrchr(self, '/');
    snprintf(path, sizeof path, "%.*sturnd", (int)(slash ? slash + 1 - self : 0), self);
    if (pipe(in) || pipe(out))
        return 0;
    pid_t pid = fork();
    if (!pid) {
        prctl(PR_SET_PDEATHSIG, SIGKILL);
        dup2(in[0], 0);
        dup2(out[1], 1);
        execl(path, "turnd", "0", (char *)NULL);
        _exit(127);
    }
    close(in[0]);
    close(out[1]);
    turn_orders = fdopen(in[1], "w");
    FILE *said = fdopen(out[0], "r");
    return said && fgets(line, sizeof line, said) && sscanf(line, "ready %d", &turn_port) == 1 ? pid : 0;
}

int main(int argc, char **argv)
{
    struct sockaddr_in at = {.sin_family = AF_INET, .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    socklen_t size = sizeof at;
    pthread_mutexattr_t shared;
    pthread_t thread;
    int s = socket(AF_INET, SOCK_DGRAM, 0), status;
    const char *part = argc > 1 ? argv[1] : "";
    int cancelling = !strcmp(part, "cancel-visit") || !strcmp(part, "cancel-relay");
    visiting = cancelling || !strcmp(part, "visits") || !strcmp(part, "visit-relay");
    if ((visiting && !cancelling) || !strcmp(part, "crowd") || !strcmp(part, "relay") || !strcmp(part, "cold") || !strcmp(part, "single"))
        participants = PLAYERS;
    w = mmap(NULL, sizeof *w, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
    if (w == MAP_FAILED || bind(s, (struct sockaddr *)&at, sizeof at) || getsockname(s, (struct sockaddr *)&at, &size))
        return 2;
    stun_port = ntohs(at.sin_port);
    w->one = !strcmp(part, "single");
    pthread_mutexattr_init(&shared);
    pthread_mutexattr_setpshared(&shared, PTHREAD_PROCESS_SHARED);
    pthread_mutex_init(&w->lock, &shared);
    pthread_mutex_init(&w->post, &shared);
    pid_t turnd = start_turnd(argv[0]);
    if (!turnd)
        return 2;
    for (int i = 0; i < participants; ++i)
        w->players[i].steam = NX_STEAM_READY;
    for (int i = 0; i < participants; ++i)
        if (!(pids[i] = fork()))
            live(i);
    pthread_create(&thread, NULL, stun, &s);
    if (cancelling)
        cancel_visit(!strcmp(part, "cancel-relay"));
    if (participants == PLAYERS)
        crowd(!strcmp(part, "crowd") || !strcmp(part, "visits") ? NX_NET_STEAM : NX_NET_RELAY,
              !strcmp(part, "cold"), argc > 2 && !strcmp(argv[2], "--wait-for-site"));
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
    if (!*part || !strcmp(part, "mixed"))
        mixed();
    if (!*part || !strcmp(part, "moves"))
        moves();
    if (!*part || !strcmp(part, "floods"))
        floods();
    if (!*part || !strcmp(part, "hidden"))
        hidden_troubles();
    if (!*part || !strcmp(part, "falls"))
        falls();
    if (!*part || !strcmp(part, "steam"))
        slow_steam();
    if (!*part || !strcmp(part, "kicked"))
        kicked();
    if (!*part || !strcmp(part, "two"))
        host_steam_ends(2);
    if (!*part || !strcmp(part, "seven"))
        host_steam_ends(7);
    for (int i = 0; i < participants; ++i)
        set(&w->players[i].alive, -1);
    for (int i = 0; i < participants; ++i)
        CHECK(waitpid(pids[i], &status, 0) == pids[i] && WIFEXITED(status) && !WEXITSTATUS(status));
    fclose(turn_orders);
    CHECK(!waitpid(turnd, &status, WNOHANG));
    printf("online play %s: %d failed\n", part, failed);
    return failed != 0;
}
