#include "nx_turn.h"
#include "nx_net.h"

#include <stdlib.h>
#include <string.h>

enum {
    LINKS = 64,
    LINKS_PER_SEAT = 10,
    CROWDED = 8,
    SETTLE_MS = 3000,
    EXTRA_MS = 1800,
    LIFE = 600,
    LATE_MS = 1000,
    PROBE_MS = 5000,
    TAKE_MS = 4000,
    SEEK_MS = 12000,
    SEEK_AGAIN_MS = 60000,
    CLOSED_MS = 600000,
    REFRESH_MS = 25000,
    REFRESH_AGAIN_MS = 2000,
    SILENT_MS = 20000,
    BIND_MS = 9000,
    BIND_AGAIN_MS = 240000,
    BOUND_MS = 600000,
    KEPT_MS = 90000,
    MISTAKES = 3
};
enum { ALLOCATE = 0x0003, REFRESH = 0x0004, BIND = 0x0009 };
typedef enum { OFF, PROBE, TAKE, STAND, QUIT } seat_state;
typedef enum { FREE, ASKED, BOUND, REFUSED } link_state;

typedef struct answer {
    uint16_t kind, code;
    uint8_t mark, id[12];
    uint16_t realm_len, nonce_len;
    uint8_t realm[128], nonce[256];
    nx_place relayed;
    uint32_t seconds;
} answer;

typedef struct question {
    uint8_t id[12];
    int open, tries, mistakes;
    uint64_t since, next;
} question;

typedef struct seat {
    nx_place server, relayed;
    seat_state state;
    int uses, cleared;
    question ask;
    uint8_t key[16], realm[128], nonce[256], end[12];
    uint16_t realm_len, nonce_len;
    uint64_t closed, rotate_at;
} seat;

typedef struct link {
    link_state state;
    int seat;
    uint16_t channel;
    nx_place other;
    question ask;
    uint64_t bound, kept;
} link;

struct nx_turn {
    nx_credential who;
    seat seats[NX_NET_RELAY_SLOTS];
    int count, here, seeking, heard, stood, refused, extended;
    uint16_t extras;
    unsigned channels;
    uint64_t seek_since, seek_next;
    nx_turn_state end;
    link links[LINKS];
};

int nxn_turn_key(const nx_credential *who, const uint8_t *realm, size_t len, uint8_t out[16]);
int nxn_turn_sign(const uint8_t key[16], const uint8_t *data, size_t len, uint8_t out[20]);
int nxn_dec_turn(const uint8_t *key, const uint8_t *data, size_t len, answer *out);
int nxn_dec_credential(const uint8_t *data, size_t len, nx_credential *out);

static const unsigned again[] = {250, 500, 1000, 2000};

int nx_credential_read(const uint8_t *data, size_t len, nx_credential *out)
{
    return nxn_dec_credential(data, len, out);
}

static int same(nx_place a, nx_place b)
{
    return a.ip == b.ip && a.port == b.port;
}

static void ask(question *q, uint64_t at)
{
    if (nx_net_random(q->id, sizeof q->id))
        at += again[0];
    q->open = 1;
    q->tries = 0;
    q->since = q->next = at;
}

static int due(question *q, uint64_t now)
{
    if (!q->open || now < q->next)
        return 0;
    q->next = now + again[q->tries < 3 ? q->tries : 3];
    q->tries++;
    return 1;
}

static void put(nx_turn_out *out, uint16_t name, const void *value, size_t len)
{
    uint8_t *at = out->data + out->len;
    size_t whole = (len + 3) & ~(size_t)3;
    at[0] = (uint8_t)(name >> 8);
    at[1] = (uint8_t)name;
    at[2] = (uint8_t)(len >> 8);
    at[3] = (uint8_t)len;
    memset(at + 4, 0, whole);
    memcpy(at + 4, value, len);
    out->len = (uint16_t)(out->len + 4 + whole);
    out->data[2] = (uint8_t)((out->len - 20) >> 8);
    out->data[3] = (uint8_t)(out->len - 20);
}

static void begin(nx_turn_out *out, const seat *s, uint8_t method, const uint8_t id[12])
{
    static const uint8_t cookie[4] = {0x21, 0x12, 0xa4, 0x42};
    out->to = s->server;
    out->len = 20;
    memset(out->data, 0, 4);
    out->data[1] = method;
    memcpy(out->data + 4, cookie, sizeof cookie);
    memcpy(out->data + 8, id, 12);
}

static int finish(const nx_turn *t, const seat *s, nx_turn_out *out)
{
    static const uint8_t none[20];
    size_t head;
    put(out, 0x0006, t->who.name, strlen(t->who.name));
    put(out, 0x0014, s->realm, s->realm_len);
    put(out, 0x0015, s->nonce, s->nonce_len);
    head = out->len;
    put(out, 0x0008, none, sizeof none);
    return nxn_turn_sign(s->key, out->data, head, out->data + head + 4);
}

static int refresh(const nx_turn *t, const seat *s, const uint8_t id[12], uint32_t seconds, nx_turn_out *out)
{
    const uint8_t life[4] = {0, 0, (uint8_t)(seconds >> 8), (uint8_t)seconds};
    begin(out, s, REFRESH, id);
    put(out, 0x000d, life, sizeof life);
    return finish(t, s, out);
}

static int allocate(const nx_turn *t, const seat *s, nx_turn_out *out)
{
    static const uint8_t udp[4] = {17};
    begin(out, s, ALLOCATE, s->ask.id);
    put(out, 0x0019, udp, sizeof udp);
    return s->state == PROBE || finish(t, s, out);
}

static int bind_link(const nx_turn *t, const link *l, nx_turn_out *out)
{
    const seat *s = &t->seats[l->seat];
    const uint8_t channel[4] = {(uint8_t)(l->channel >> 8), (uint8_t)l->channel};
    uint32_t ip = l->other.ip ^ 0x2112a442;
    uint16_t port = l->other.port ^ 0x2112;
    const uint8_t peer[8] = {0, 1, (uint8_t)(port >> 8), (uint8_t)port, (uint8_t)(ip >> 24), (uint8_t)(ip >> 16), (uint8_t)(ip >> 8), (uint8_t)ip};
    begin(out, s, BIND, l->ask.id);
    put(out, 0x000c, channel, sizeof channel);
    put(out, 0x0012, peer, sizeof peer);
    return finish(t, s, out);
}

static void close_seat(seat *s, uint64_t until)
{
    s->state = OFF;
    s->ask.open = 0;
    s->closed = until;
}

static void probe(nx_turn *t, uint64_t now)
{
    for (int i = 0; i < t->count; ++i) {
        seat *s = &t->seats[i];
        if (s->state != OFF || now < s->closed)
            continue;
        s->state = PROBE;
        ask(&s->ask, now + (s->server.port != t->seats[0].server.port ? LATE_MS : 0));
    }
}

static void seek(nx_turn *t, uint64_t now)
{
    t->seeking = 1;
    t->extended = 0;
    t->seek_since = now;
    for (int i = 0; i < t->count; ++i)
        t->seats[i].cleared = 0;
    probe(t, now);
}

static int any(const nx_turn *t, seat_state state)
{
    for (int i = 0; i < t->count; ++i)
        if (t->seats[i].state == state)
            return 1;
    return 0;
}

static void settle(nx_turn *t)
{
    t->seeking = 0;
    for (int i = 0; i < t->count; ++i)
        if (t->seats[i].state == PROBE)
            close_seat(&t->seats[i], 0);
}

static void quit(seat *s, uint64_t now)
{
    s->state = QUIT;
    s->ask.mistakes = 0;
    ask(&s->ask, now);
}

static void give_up(nx_turn *t, uint64_t now)
{
    settle(t);
    for (int i = 0; i < t->count; ++i)
        if (t->seats[i].state == TAKE)
            quit(&t->seats[i], now);
    t->seek_next = now + SEEK_AGAIN_MS;
    if (t->here < 0)
        t->end = t->stood ? NX_TURN_LOST : t->heard ? NX_TURN_REFUSED : NX_TURN_SILENT;
}

static void leave(nx_turn *t, seat *s, seat_state next, uint64_t now)
{
    int at = (int)(s - t->seats);
    for (int i = 0; i < LINKS; ++i)
        if (t->links[i].seat == at)
            t->links[i].state = FREE;
    s->uses = 0;
    if (next == QUIT)
        quit(s, now);
    else
        close_seat(s, 0);
    if (t->here == at) {
        t->here = -1;
        if (t->refused)
            give_up(t, now);
        else if (!t->seeking)
            seek(t, now);
    }
}

nx_turn *nx_turn_start(const nx_place *servers, size_t count, const nx_credential *who, uint64_t now)
{
    nx_turn *t = calloc(1, sizeof *t);
    if (!t)
        return NULL;
    t->who = *who;
    t->here = -1;
    for (size_t i = 0; i < count && t->count < NX_TURN_SERVERS; ++i) {
        int known = 0;
        for (int k = 0; k < t->count; ++k)
            known |= same(t->seats[k].server, servers[i]);
        if (!known)
            t->seats[t->count++].server = servers[i];
    }
    for (int i = 0; i < t->count; ++i)
        if (nx_net_random(t->seats[i].end, sizeof t->seats[i].end))
            t->count = 0;
    if (nx_net_random(&t->channels, sizeof t->channels))
        t->count = 0;
    seek(t, now);
    return t;
}

void nx_turn_stop(nx_turn *t)
{
    if (t)
        memset(&t->who, 0, sizeof t->who);
    free(t);
}

uint16_t nx_turn_bind(nx_turn *t, nx_place other, uint64_t now, nx_place *server)
{
    link *fresh = NULL;
    seat *s;
    if (t->here < 0)
        return 0;
    s = &t->seats[t->here];
    *server = s->server;
    for (int i = 0; i < LINKS; ++i) {
        link *l = &t->links[i];
        if (l->state == FREE && !fresh)
            fresh = l;
        if ((l->state != ASKED && l->state != BOUND) || l->seat != t->here || !same(l->other, other))
            continue;
        l->kept = now;
        return l->channel;
    }
    if (!fresh || s->uses >= LINKS_PER_SEAT)
        return 0;
    if (++s->uses == CROWDED)
        s->rotate_at = now + SETTLE_MS;
    *fresh = (link){.state = ASKED, .seat = t->here, .channel = (uint16_t)(NX_TURN_CHANNEL + t->channels++ % NX_TURN_CHANNELS), .other = other, .kept = now};
    ask(&fresh->ask, now);
    return fresh->channel;
}

static const link *find(const nx_turn *t, uint16_t channel)
{
    for (int i = 0; i < LINKS; ++i)
        if (t->links[i].state != FREE && t->links[i].channel == channel)
            return &t->links[i];
    return NULL;
}

void nx_turn_keep(nx_turn *t, uint16_t channel, uint64_t now)
{
    const link *l = find(t, channel);
    if (l)
        t->links[l - t->links].kept = now;
}

int nx_turn_bound(const nx_turn *t, uint16_t channel)
{
    const link *l = find(t, channel);
    return !l || l->state == REFUSED ? -1 : l->state == BOUND;
}

static void learn(nx_turn *t, seat *s, const answer *a)
{
    if (a->nonce_len) {
        memcpy(s->nonce, a->nonce, a->nonce_len);
        s->nonce_len = a->nonce_len;
    }
    if (a->realm_len && (a->realm_len != s->realm_len || memcmp(a->realm, s->realm, a->realm_len))) {
        memcpy(s->realm, a->realm, a->realm_len);
        s->realm_len = a->realm_len;
        nxn_turn_key(&t->who, s->realm, s->realm_len, s->key);
    }
}

static int once_more(nx_turn *t, seat *s, question *q, const answer *a, uint64_t now)
{
    if ((a->code != 438 && a->code != 401) || !a->nonce_len || ++q->mistakes > (a->code == 401 ? 1 : MISTAKES))
        return 0;
    learn(t, s, a);
    ask(q, now);
    return 1;
}

static void probed(nx_turn *t, seat *s, const answer *a, uint64_t now)
{
    t->heard = 1;
    if (a->code != 401 || !a->nonce_len || !a->realm_len) {
        close_seat(s, now + SEEK_AGAIN_MS);
        return;
    }
    learn(t, s, a);
    if (!nxn_turn_key(&t->who, s->realm, s->realm_len, s->key))
        return;
    s->state = TAKE;
    s->ask.mistakes = 0;
    ask(&s->ask, now);
    for (int i = 0; i < t->count; ++i)
        if (t->seats[i].state == PROBE)
            close_seat(&t->seats[i], 0);
}

static void taken(nx_turn *t, seat *s, const answer *a, uint64_t now)
{
    if (!a->code && nx_place_public(a->relayed)) {
        s->state = STAND;
        s->relayed = a->relayed;
        s->uses = 0;
        s->ask.open = s->ask.mistakes = 0;
        s->ask.next = now + REFRESH_MS;
        t->here = (int)(s - t->seats);
        t->stood = 1;
        t->seek_next = 0;
        settle(t);
        return;
    }
    if (once_more(t, s, &s->ask, a, now))
        return;
    if (a->code == 401) {
        t->refused = 1;
        close_seat(s, now + CLOSED_MS);
        give_up(t, now);
        return;
    }
    if ((a->code == 437 && !s->cleared) || !a->code) {
        s->cleared = 1;
        quit(s, now);
        return;
    }
    close_seat(s, now + (a->code == 437 ? CLOSED_MS : SEEK_AGAIN_MS));
    probe(t, now);
}

static void refreshed(nx_turn *t, seat *s, const answer *a, uint64_t now)
{
    if (!a->code) {
        s->ask.open = s->ask.mistakes = 0;
        s->ask.next = now + REFRESH_MS;
    } else if (!once_more(t, s, &s->ask, a, now)) {
        t->refused |= a->code == 401;
        leave(t, s, a->code == 437 ? OFF : QUIT, now);
    }
}

static void quitted(nx_turn *t, seat *s, const answer *a, uint64_t now)
{
    if (once_more(t, s, &s->ask, a, now))
        return;
    close_seat(s, !a->code || a->code == 437 ? 0 : now + CLOSED_MS);
    if (t->seeking && !any(t, TAKE))
        probe(t, now);
}

static void linked(nx_turn *t, seat *s, link *l, const answer *a, uint64_t now)
{
    if (!a->code) {
        l->state = BOUND;
        l->bound = now;
        l->ask.open = l->ask.mistakes = 0;
        return;
    }
    if (once_more(t, s, &l->ask, a, now))
        return;
    l->state = REFUSED;
    l->ask.open = 0;
    if (a->code == 437 && !s->ask.open)
        s->ask.next = now;
    if (a->code == 400 && s->uses > 1) {
        if (s->uses < CROWDED)
            s->uses = CROWDED;
        s->rotate_at = now;
    }
}

void nx_turn_feed(nx_turn *t, nx_place from, const uint8_t *data, size_t len, uint64_t now)
{
    answer a;
    seat *s = NULL;
    for (int i = 0; i < t->count; ++i)
        if (same(t->seats[i].server, from))
            s = &t->seats[i];
    if (!s || s->state == OFF || !nxn_dec_turn(s->state == PROBE ? NULL : s->key, data, len, &a))
        return;
    if (a.mark == 2 && a.code != 401 && a.code != 438)
        return;
    if (s->ask.open && !memcmp(a.id, s->ask.id, sizeof a.id)) {
        uint16_t kind = a.kind & 0x000f;
        if (kind == ALLOCATE && s->state == PROBE)
            probed(t, s, &a, now);
        else if (kind == ALLOCATE && s->state == TAKE)
            taken(t, s, &a, now);
        else if (kind == REFRESH && s->state == STAND)
            refreshed(t, s, &a, now);
        else if (kind == REFRESH && s->state == QUIT)
            quitted(t, s, &a, now);
        return;
    }
    for (int i = 0; i < LINKS; ++i) {
        link *l = &t->links[i];
        if (l->state != FREE && l->seat == s - t->seats && l->ask.open && (a.kind & 0x000f) == BIND && !memcmp(a.id, l->ask.id, sizeof a.id)) {
            linked(t, s, l, &a, now);
            return;
        }
    }
}

static int living(const nx_turn *t, int at, uint64_t now)
{
    for (int i = 0; i < LINKS; ++i)
        if (t->links[i].seat == at && (t->links[i].state == ASKED || t->links[i].state == BOUND) && now - t->links[i].kept < KEPT_MS)
            return 1;
    return 0;
}

static int seat_next(nx_turn *t, seat *s, uint64_t now, nx_turn_out *out)
{
    question *q = &s->ask;
    switch (s->state) {
    case PROBE:
        return due(q, now) && allocate(t, s, out);
    case TAKE:
        if (now - q->since < TAKE_MS)
            return due(q, now) && allocate(t, s, out);
        s->cleared = 1;
        quit(s, now);
        probe(t, now);
        return 0;
    case STAND:
        if (!q->open && now >= q->next)
            ask(q, now);
        if (q->open && now >= q->since && now - q->since >= SILENT_MS) {
            leave(t, s, QUIT, now);
            return 0;
        }
        if (due(q, now)) {
            q->next = now + REFRESH_AGAIN_MS;
            return refresh(t, s, q->id, LIFE, out);
        }
        if (s - t->seats != t->here && !living(t, (int)(s - t->seats), now))
            leave(t, s, QUIT, now);
        return 0;
    case QUIT:
        if (now < q->since || now - q->since < TAKE_MS)
            return due(q, now) && refresh(t, s, q->id, 0, out);
        close_seat(s, now + CLOSED_MS);
        return 0;
    default:
        return 0;
    }
}

static int link_next(nx_turn *t, link *l, uint64_t now, nx_turn_out *out)
{
    if (l->state == BOUND && now - l->bound >= BOUND_MS)
        l->state = REFUSED;
    if (l->state == REFUSED && now - l->kept >= BOUND_MS)
        l->state = FREE;
    if (l->state != ASKED && l->state != BOUND)
        return 0;
    if (l->state == BOUND && !l->ask.open && now - l->bound >= BIND_AGAIN_MS && now - l->kept < KEPT_MS)
        ask(&l->ask, now);
    if (l->ask.open && now >= l->ask.since && now - l->ask.since >= BIND_MS) {
        l->ask.open = 0;
        if (l->state == ASKED)
            l->state = REFUSED;
        return 0;
    }
    return due(&l->ask, now) && bind_link(t, l, out);
}

uint16_t nx_turn_extra(nx_turn *t, uint64_t now, nx_place *server)
{
    if (!t->seeking || t->here < 0 || t->extended || t->extras >= NX_NET_RELAY_SLOTS - 1 ||
        now - t->seek_since < EXTRA_MS || any(t, TAKE))
        return 0;
    t->extended = 1;
    for (int i = 0; i < NX_NET_RELAY_SLOTS; ++i) {
        seat *s = &t->seats[i];
        if (i < t->count && (!s->server.ip || (s->state != OFF && s->state != PROBE)))
            continue;
        seat fresh = {.state = PROBE};
        if (nx_net_random(fresh.end, sizeof fresh.end))
            return 0;
        *server = t->seats[t->here].server;
        fresh.server.port = ++t->extras;
        ask(&fresh.ask, now);
        *s = fresh;
        if (i == t->count)
            ++t->count;
        return fresh.server.port;
    }
    return 0;
}

int nx_turn_next(nx_turn *t, uint64_t now, nx_turn_out *out)
{
    for (int i = 0; i < t->count; ++i)
        if (seat_next(t, &t->seats[i], now, out))
            return 1;
    for (int i = 0; i < LINKS; ++i)
        if (link_next(t, &t->links[i], now, out))
            return 1;
    if (t->seeking) {
        uint64_t took = now - t->seek_since;
        int busy = any(t, TAKE) || any(t, QUIT);
        if (took >= SEEK_MS || (took >= PROBE_MS && !busy) || (!busy && !any(t, PROBE) && (t->here < 0 || took >= EXTRA_MS)))
            give_up(t, now);
    } else if (t->here >= 0 && !t->refused && t->seats[t->here].uses >= CROWDED && now >= t->seats[t->here].rotate_at) {
        if (now >= t->seek_next)
            seek(t, now);
        else if (!living(t, t->here, now))
            leave(t, &t->seats[t->here], QUIT, now);
    }
    return 0;
}

int nx_turn_end(const nx_turn *t, nx_turn_out *out, int room)
{
    int count = 0;
    for (int i = 0; i < t->count && count < room; ++i) {
        const seat *s = &t->seats[i];
        if (s->state != OFF && s->state != PROBE && refresh(t, s, s->end, 0, &out[count]))
            ++count;
    }
    return count;
}

int nx_turn_servers(const nx_turn *t, nx_place *out, int room)
{
    int count = 0;
    for (int i = 0; i < t->count && count < room; ++i)
        if (t->seats[i].state == TAKE || t->seats[i].state == STAND)
            out[count++] = t->seats[i].server;
    return count;
}

nx_turn_state nx_turn_look(const nx_turn *t, nx_place *relayed)
{
    *relayed = t->here >= 0 ? t->seats[t->here].relayed : (nx_place){0, 0};
    return t->here >= 0 ? NX_TURN_READY : t->seeking ? NX_TURN_ASKING : t->end;
}
