#include "nx_online.h"
#include "net_int.h"
#include "nx_call.h"
#include "nx_online_keys.h"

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
    SETTLED = 60000,
    ROUNDS = 3,
    STUNS = 4,
    GONE = -100,
#ifdef NX_ONLINE_TEST
    HOST_PORT = 0
#else
    HOST_PORT = NX_NET_DEFAULT_PORT
#endif
};
typedef enum { NOTHING, PREPARE, PROVEN, ENTER } wish;

typedef struct plan {
    int role, signed_only, direct, retried, renewed, moved;
    char code[NX_CODE_LEN + 1];
    uint8_t key[16];
    nx_place place;
} plan;

static const unsigned back_after[] = {1000, 3000, 8000, 15000, 30000};

static struct {
    nxn_lock *lock;
    nx_net *net;
    int alive, quit, over, renew;
    wish wish;
    uint8_t key[16], nonce[16], pub[NX_PUBLIC_LEN], proof[NX_PROOF_LEN];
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
    uint64_t again_at, joined_at;
} m;

static plan p;
static nx_secrets secrets;
static nx_way *way;
static uint64_t busy_at;
static nx_place stuns[STUNS];
static size_t stun_count;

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

static void fail(nx_online_why why)
{
    show(NX_ONLINE_FAILED, why);
    take();
    s.over = !s.quit;
    drop();
}

static int pump(void)
{
    nx_net_small in;
    nx_way_out out;
    uint64_t now = nx_net_now_ms();
    int quit;
    take();
    for (int i = 0; way && s.net && i < 64 && nx_net_take_small(s.net, &in); ++i) {
        nx_way_feed(way, (nx_place){in.ip, in.port}, in.data, in.len, now);
        if (in.len == NX_OPEN_LEN)
            busy_at = now;
    }
    for (int i = 0; way && s.net && i < 256 && nx_way_next(way, now, &out); ++i)
        nx_net_send_small(s.net, out.to.ip, out.to.port, out.data, out.len);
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
    int status;
    *len = 0;
    if (!nx_call_start(NX_LANE_SHORT, kind, body, size))
        return NX_CALL_NO_TOOL;
    while (!(status = nx_call_look(NX_LANE_SHORT, answer, len))) {
        int stay = pump();
        if (stay && nx_net_now_ms() - start < limit)
            continue;
        nx_call_stop(NX_LANE_SHORT);
        return stay ? NX_CALL_NO_WAY : GONE;
    }
    return status;
}

static nx_online_why why_of(int status)
{
    return status == NX_CALL_NO_TOOL        ? NX_WHY_NO_TOOL
           : status == NX_CALL_TOO_OLD      ? NX_WHY_TOO_OLD
           : status == 429 || status == 503 ? NX_WHY_BUSY
                                            : NX_WHY_NO_SERVICE;
}

static int find_stun(void)
{
    uint8_t answer[NX_CALL_ANSWER_MAX];
    size_t len;
    int status;
    if (stun_count)
        return 200;
    status = call(NX_CALL_STUN_NAME, NULL, 0, answer, &len, CALL_LIMIT);
    for (size_t i = 0; status == 200 && i < len / 4 && i < STUNS; ++i) {
        const uint8_t *ip = answer + 4 * i;
        stuns[i].ip = (uint32_t)ip[0] << 24 | (uint32_t)ip[1] << 16 | (uint32_t)ip[2] << 8 | ip[3];
        stuns[i].port = NX_ONLINE_STUN_PORT;
        stun_count = i + 1;
    }
    return status == 200 && !stun_count ? NX_CALL_BAD : status;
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
    if (status == 429 && role == NX_ROLE_GUEST && !p.direct) {
        show(NX_ONLINE_ADDRESS, NX_WHY_BUSY);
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

static void make_offer(int role, const uint8_t nonce[16], nx_place mine, uint8_t out[NX_OFFER_LEN])
{
    nx_offer offer = {.places = {mine}};
    memcpy(offer.nonce, nonce, sizeof offer.nonce);
    take();
    offer.places[1].port = s.port;
    drop();
    offer.places[1].ip = nx_net_own_ip();
    if (!nx_place_home(offer.places[1]))
        memset(&offer.places[1], 0, sizeof offer.places[1]);
    nx_offer_seal(&secrets, role, &offer, out);
}

static unsigned later(int status, unsigned *fails)
{
    unsigned ms = *fails < 4 ? 2000u << *fails : 30000u;
    ++*fails;
    return status == 429 ? RATE_LIMIT : ms;
}

typedef struct room {
    uint8_t token[32], nonce[16];
    uint32_t after;
    unsigned changes, fails, lost;
    int opened, stale, waiting;
    uint64_t open_at, wait_at;
    nx_online_why why;
} room;

static int open_room(room *r, nx_place mine)
{
    uint8_t body[NX_CALL_BODY_MAX], answer[NX_CALL_ANSWER_MAX];
    size_t len;
    int status;
    if (!r->opened)
        show(NX_ONLINE_SERVICE, r->why);
    if (nx_net_random(r->nonce, sizeof r->nonce))
        return 1;
    memcpy(body, secrets.room, 16);
    memcpy(body + 16, r->token, 32);
    make_offer(NX_ROLE_HOST, r->nonce, mine, body + 48);
    status = call(NX_CALL_OPEN, body, 48 + NX_OFFER_LEN, answer, &len, CALL_LIMIT);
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

static void hear_guests(room *r, const uint8_t *answer, size_t len, uint64_t now)
{
    for (size_t at = 0; at + 4 + NX_OFFER_LEN <= len; at += 4 + NX_OFFER_LEN) {
        nx_offer offer;
        uint32_t number;
        memcpy(&number, answer + at, sizeof number);
        if (number > r->after)
            r->after = number;
        if (nx_offer_open(&secrets, NX_ROLE_GUEST, answer + at + 4, &offer) && nx_way_meet(way, &offer, now))
            busy_at = now;
    }
}

static void wait_room(room *r, uint64_t now)
{
    uint8_t body[52], answer[NX_CALL_ANSWER_MAX];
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
            if (status == 200)
                hear_guests(r, answer, len, now);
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
    if (r->opened && !r->stale && now >= r->wait_at) {
        memcpy(body, secrets.room, 16);
        memcpy(body + 16, r->token, 32);
        memcpy(body + 48, &r->after, 4);
        r->waiting = nx_call_start(NX_LANE_WAIT, NX_CALL_WAIT, body, sizeof body);
        r->wait_at = now + WAIT_GAP;
        if (!r->waiting) {
            r->why = NX_WHY_NO_TOOL;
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
    if (!nx_call_start(NX_LANE_SHORT, NX_CALL_CLOSE, body, sizeof body))
        return;
    while (!nx_call_look(NX_LANE_SHORT, answer, &len))
        if (nx_net_now_ms() - start < CLOSE_LIMIT) {
            nap(NAP);
        } else {
            nx_call_stop(NX_LANE_SHORT);
            break;
        }
}

static void start_anew(room *r, uint64_t now)
{
    nx_call_stop(NX_LANE_WAIT);
    r->waiting = 0;
    r->stale = 1;
    r->open_at = r->wait_at = now;
}

static void host(void)
{
    static const uint8_t zeros[16];
    room r = {.stale = 1};
    if (nx_net_random(r.token, sizeof r.token)) {
        fail(NX_WHY_NO_ADDRESS);
        return;
    }
    if (!ask_main(PREPARE))
        return;
    for (int status; (status = find_stun()) != 200;) {
        if (status == GONE)
            return;
        show(NX_ONLINE_ADDRESS, status == NX_CALL_NO_TOOL ? NX_WHY_NO_TOOL : NX_WHY_NO_ADDRESS);
        if (!rest(AGAIN))
            return;
    }
    way = nx_way_start(NX_ROLE_HOST, &secrets, NULL, stuns, stun_count, nx_net_now_ms());
    for (time_t wall = time(NULL); way && pump(); wall = time(NULL)) {
        uint64_t now = nx_net_now_ms();
        int slept = time(NULL) - wall > SLEPT;
        nx_place mine;
        unsigned changes;
        nx_way_state state = nx_way_look(way, &mine, &changes);
        if (!mine.ip) {
            show(NX_ONLINE_ADDRESS, state == NX_WAY_NO_STUN ? NX_WHY_NO_ADDRESS : NX_WHY_NONE);
            continue;
        }
        if (changes != r.changes || (slept && r.opened)) {
            r.changes = changes;
            start_anew(&r, now);
        }
        take();
        int sign_due = slept || now >= s.sign_at;
        if (!s.quit) {
            s.reached = mine.ip;
            for (int i = 0; i < s.guests.count; ++i)
                if (s.met[i])
                    nx_way_met(way, s.guests.nonces[i]);
            memset(s.met, 0, sizeof s.met);
            nx_way_list(way, now, &s.guests);
        }
        drop();
        if (r.stale && now >= r.open_at && !open_room(&r, mine))
            break;
        wait_room(&r, now);
        show(r.opened ? NX_ONLINE_WAITING : NX_ONLINE_SERVICE, r.why);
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

static int knock(const uint8_t nonce[16], int *waiting, nx_offer *host)
{
    uint8_t body[16 + NX_OFFER_LEN], answer[NX_CALL_ANSWER_MAX];
    uint64_t start = nx_net_now_ms();
    nx_place mine;
    unsigned changes;
    size_t len;
    memcpy(body, secrets.room, 16);
    for (int failures = 0, away = 0;;) {
        int status;
        nx_way_look(way, &mine, &changes);
        make_offer(NX_ROLE_GUEST, nonce, mine, body + 16);
        status = call(NX_CALL_KNOCK, body, sizeof body, answer, &len, CALL_LIMIT);
        if (status == GONE)
            return 0;
        if (status == 200 && len == 1 + NX_OFFER_LEN) {
            *waiting = answer[0];
            if (nx_offer_open(&secrets, NX_ROLE_HOST, answer + 1, host))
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
        if (failures++ || (status > 0 && status != 404 && status != 409 && status != 429 && status != 503) ||
            status == NX_CALL_NO_TOOL || status == NX_CALL_TOO_OLD) {
            fail(status == 404 ? NX_WHY_NO_GAME : status == 409 ? NX_WHY_GAME_FULL : why_of(status));
            return 0;
        }
        if (status == 429)
            show(NX_ONLINE_KNOCKING, NX_WHY_BUSY);
        if (!rest(status == 429 ? RATE_LIMIT : 2000))
            return 0;
        show(NX_ONLINE_KNOCKING, NX_WHY_NONE);
    }
}

static void enter(nx_place place)
{
    take();
    s.place = place;
    drop();
    show(NX_ONLINE_JOINING, NX_WHY_NONE);
    if (ask_main(ENTER))
        while (pump()) {
        }
}

static void guest(void)
{
    uint8_t nonce[16];
    int waiting = 1, status;
    unsigned changes;
    nx_offer host = {.places = {{0, 0}}};
    nx_place place, before;
    for (int round = 0; round < ROUNDS; ++round) {
        nx_way_stop(way);
        way = NULL;
        if (nx_net_random(nonce, sizeof nonce))
            break;
        take();
        memcpy(s.nonce, nonce, sizeof nonce);
        s.has_proof = 0;
        drop();
        if (!ask_main(PREPARE))
            return;
        if (p.direct) {
            status = sign(NX_ROLE_GUEST, nonce);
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
        status = find_stun();
        if (status == GONE)
            return;
        if (status != 200) {
            fail(status == NX_CALL_NO_TOOL ? NX_WHY_NO_TOOL : NX_WHY_NO_ADDRESS);
            return;
        }
        busy_at = nx_net_now_ms();
        way = nx_way_start(NX_ROLE_GUEST, &secrets, nonce, stuns, stun_count, busy_at);
        if (!way)
            break;
        if (sign(NX_ROLE_GUEST, nonce) == GONE)
            return;
        while (nx_way_look(way, &place, &changes) == NX_WAY_ASKING)
            if (!pump())
                return;
        if (!place.ip) {
            stun_count = 0;
            fail(NX_WHY_NO_ADDRESS);
            return;
        }
        show(NX_ONLINE_KNOCKING, NX_WHY_NONE);
        before = host.places[0];
        if (!knock(nonce, &waiting, &host))
            return;
        if ((round == ROUNDS - 1 && before.ip == host.places[0].ip && before.port == host.places[0].port) ||
            !nx_way_meet(way, &host, nx_net_now_ms()))
            break;
        busy_at = nx_net_now_ms();
        show(NX_ONLINE_OPENING, waiting ? NX_WHY_NONE : NX_WHY_HOST_AWAY);
        while (nx_way_look(way, &place, &changes) == NX_WAY_OPENING)
            if (!pump())
                return;
        if (nx_way_look(way, &place, &changes) == NX_WAY_OPEN) {
            enter(place);
            return;
        }
        if (nx_way_look(way, &place, &changes) == NX_WAY_FULL) {
            fail(NX_WHY_GAME_FULL);
            return;
        }
    }
    fail(waiting ? NX_WHY_ROUTERS : NX_WHY_HOST_AWAY);
}

static void work(void)
{
    busy_at = nx_net_now_ms();
    if (!p.direct) {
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
    take();
    s.view.step = NX_ONLINE_ADDRESS;
    s.view.host = next->role == NX_ROLE_HOST;
    drop();
    return 1;
}

static int host_with(int signed_only, int renewed, int moved)
{
    plan next = {.role = NX_ROLE_HOST, .signed_only = signed_only, .renewed = renewed, .moved = moved};
    return nx_online_there() && nx_code_new(next.code) && plan_for(&next);
}

int nx_online_host(int signed_only) { return host_with(signed_only, 0, 0); }

int nx_online_join(const char *text)
{
    plan next = {.role = NX_ROLE_GUEST};
    if (!nx_online_there())
        return 0;
    if (!nx_code_read(text, next.code)) {
        next.code[0] = 0;
        next.direct = 1;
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
    s.quit = s.over = s.renew = s.has_proof = 0;
    s.sign_at = 0;
    s.wish = NOTHING;
    memset(s.met, 0, sizeof s.met);
    memset(&s.guests, 0, sizeof s.guests);
    s.alive = 1;
    s.view.step = NX_ONLINE_ADDRESS;
    s.view.why = NX_WHY_NONE;
    s.view.host = p.role == NX_ROLE_HOST;
    s.view.moved = p.moved;
    s.view.unlinked = 0;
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
    int silent = !strcmp(reason, "timeout"), was_in = m.joined_at != 0;
    uint64_t now;
    if (m.now.direct && !strcmp(reason, "signed") && nx_link_linked()) {
        take();
        if (s.sign_at) {
            m.again_at = s.sign_at;
            m.now.retried = 1;
            m.entered = 0;
            s.quit = 1;
            s.view.step = NX_ONLINE_ADDRESS;
            s.view.why = NX_WHY_BUSY;
            drop();
            return 1;
        }
        drop();
    }
    if (m.now.role != NX_ROLE_GUEST || !silent || m.now.direct) {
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
    if (w == PREPARE && m.now.role == NX_ROLE_HOST)
        return nx_session_open(s.key, HOST_PORT, m.now.signed_only) || nx_session_open(s.key, 0, m.now.signed_only);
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

void nx_online_poll(uint64_t now)
{
    nx_net *net = nx_session_net();
    nx_net_state state = nx_net_state_get(net);
    nx_net_peer peers[2];
    wish w;
    int alive, over, renew;
    if (!s.lock)
        return;
    take();
    s.net = net;
    w = s.quit ? NOTHING : s.wish;
    alive = s.alive;
    over = s.over;
    renew = s.renew && nx_net_peers(net, peers, 2) < 2 ? s.renew : 0;
    s.over = 0;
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
        host_with(old.signed_only, renew == 2 ? 0 : old.renewed + 1, renew == 2 || old.moved);
        return;
    }
    if (over) {
        nx_net_leave(net);
        try_again(now);
    }
    if (m.entered && state == NX_NET_JOINED && !m.joined_at) {
        m.joined_at = now;
        take();
        s.quit = 1;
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
    drop();
}

const char *nx_online_line(void)
{
    static const char *const steps[] = {"",
                                        "Finding your public address...",
                                        "Telling nextural.dev about your game...",
                                        "Your game waits for players.",
                                        "Looking for the game...",
                                        "Opening the way to the host...",
                                        "Joining...",
                                        "",
                                        "Connection lost. Your game tries again...",
                                        ""};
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
                                       "This Windows is too old for games with a code."};
    nx_online_view v;
    nx_online_look(&v);
    if (v.step == NX_ONLINE_OPENING && v.why)
        return "Waiting for the host's game...";
    if (v.step == NX_ONLINE_WAITING && !v.why && v.moved)
        return "The old code stopped working. Use this one.";
    return v.why ? whys[v.why] : steps[v.step];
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
        case NX_WHY_BUSY:
        case NX_WHY_ROUTERS:
            return "The old way still works: the host forwards\nUDP port 27960 and sends the old join code.";
        case NX_WHY_NO_GAME:
            return "Each new game has a new code. Ask your\nfriend for it.";
        default:
            break;
        }
    return "";
}
