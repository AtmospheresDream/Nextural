#include "nx_way.h"
#include "net_decode.h"
#include "net_int.h"

#include <stdlib.h>

enum { SERVERS = 4, REPLIES = NXN_SMALL_BOX, ASK_MS = 5000, AGAIN_MS = 5000, SURE_MS = 1000, TURNED = 8, TURNED_TRIES = 4, SLOTS = NX_WAY_GUESTS + TURNED, MISSED_MS = 60000 };

int nxn_dec_stun(const uint8_t *data, size_t len, const uint8_t id[12], nx_place *out);

typedef struct met {
    int used, done, full, count, try, at, answers;
    uint32_t from;
    unsigned heard;
    uint8_t nonce[16];
    nx_place places[NX_PLACES];
    uint64_t since, seen;
} met;

struct nx_way {
    int role, missed, replies;
    uint8_t key[16], nonce[16];
    nx_place stun[SERVERS], mine, other, way;
    size_t stuns, server;
    struct {
        uint8_t id[12];
        nx_place to;
    } asked[SERVERS];
    unsigned questions, changes, limit;
    uint64_t started, ask_at, hold_at;
    nx_way_state state;
    met mets[SLOTS];
    uint8_t nonces[NX_WAY_NONCES][16];
    unsigned known;
    struct {
        nx_place to;
        uint8_t nonce[16];
    } reply[REPLIES];
};

static const unsigned try_at[NX_WAY_TRIES] = {0, 250, 500, 1000, 1500, 2000, 3000, 4000, 5000, 6000};

static uint64_t try_time(const nx_way *w, int n)
{
    return n < NX_WAY_TRIES ? try_at[n] : w->limit > NX_WAY_LIMIT_MS ? 1000u * (unsigned)(n - 3) : UINT64_MAX;
}

static int same(nx_place a, nx_place b)
{
    return a.ip == b.ip && a.port == b.port;
}

nx_way *nx_way_start(int role, const nx_secrets *s, const uint8_t nonce[16], const nx_place *stun, size_t stuns,
                     unsigned limit, uint64_t now)
{
    nx_way *w = calloc(1, sizeof *w);
    if (!w)
        return NULL;
    w->role = role;
    memcpy(w->key, s->key, sizeof w->key);
    if (nonce)
        memcpy(w->nonce, nonce, sizeof w->nonce);
    w->stuns = stuns < SERVERS ? stuns : SERVERS;
    if (w->stuns)
        memcpy(w->stun, stun, w->stuns * sizeof *stun);
    w->started = w->ask_at = now;
    w->limit = limit;
    w->state = stuns ? NX_WAY_ASKING : NX_WAY_READY;
    return w;
}

void nx_way_stop(nx_way *w)
{
    free(w);
}

static int busy(const met *m, uint64_t now)
{
    return m->used && !m->done && now - m->since < NX_WAY_LIMIT_MS + NX_WAY_PATIENCE_MS &&
           (now - m->since < NX_WAY_LIMIT_MS || (m->seen && now - m->seen < 3 * NX_WAY_HOLD_MS));
}

static void add_place(met *m, nx_place p)
{
    for (int i = 0; i < m->count; ++i)
        if (same(m->places[i], p))
            return;
    m->places[m->count++] = p;
}

int nx_way_knows(const nx_way *w, const uint8_t nonce[16])
{
    for (unsigned i = 0; i < w->known && i < NX_WAY_NONCES; ++i)
        if (!memcmp(w->nonces[i], nonce, sizeof w->nonces[i]))
            return 1;
    return 0;
}

int nx_way_meet(nx_way *w, const nx_offer *other, uint64_t now)
{
    const int hidden = nxn_hidden(other->places[0].ip);
    met fresh = {.used = 1, .since = now, .from = other->places[0].ip};
    int slots = w->role == NX_ROLE_HOST ? SLOTS : 1, at = 0;
    if ((!hidden && !w->mine.ip) || (w->role == NX_ROLE_GUEST && w->state != NX_WAY_READY) || nx_way_knows(w, other->nonce))
        return 0;
    while (at < slots && w->mets[at].used && now - w->mets[at].since < NX_WAY_WINDOW_MS)
        ++at;
    if (at == slots)
        return 0;
    fresh.full = at >= NX_WAY_GUESTS;
    memcpy(fresh.nonce, w->role == NX_ROLE_HOST ? other->nonce : w->nonce, sizeof fresh.nonce);
    if (hidden || nx_place_public(other->places[0]))
        add_place(&fresh, other->places[0]);
    for (int i = 1; i < NX_PLACES; ++i)
        if (other->places[0].ip == w->mine.ip && nx_place_home(other->places[i]))
            add_place(&fresh, other->places[i]);
    if (!fresh.count)
        return 0;
    w->mets[at] = fresh;
    memcpy(w->nonces[w->known++ % NX_WAY_NONCES], other->nonce, sizeof *w->nonces);
    if (w->role == NX_ROLE_GUEST)
        w->state = NX_WAY_OPENING;
    return !fresh.full;
}

static void stun_answer(nx_way *w, nx_place from, const uint8_t *data, size_t len, uint64_t now)
{
    for (size_t i = 0; i < SERVERS; ++i) {
        nx_place place;
        int back = w->missed > 2;
        if (!same(w->asked[i].to, from) || !nxn_dec_stun(data, len, w->asked[i].id, &place))
            continue;
        memset(w->asked, 0, sizeof w->asked);
        for (size_t s = 0; s < w->stuns; ++s)
            if (same(w->stun[s], from))
                w->server = s;
        w->missed = 0;
        w->ask_at = now + NX_STUN_EVERY_MS;
        if (!w->mine.ip || same(place, w->other)) {
            w->changes += w->mine.ip != 0;
            w->mine = place;
            w->other = (nx_place){0, 0};
        } else if (same(place, w->mine)) {
            w->changes += (unsigned)back;
            w->other = (nx_place){0, 0};
        } else {
            w->other = place;
            w->ask_at = now + SURE_MS;
        }
        if (w->state == NX_WAY_ASKING || w->state == NX_WAY_NO_STUN)
            w->state = NX_WAY_READY;
        return;
    }
}

void nx_way_feed(nx_way *w, nx_place from, const uint8_t *data, size_t len, uint64_t now)
{
    nxn_open_p open;
    int known = -1;
    if (!nxn_dec_open(w->key, data, len, &open)) {
        if (from.ip)
            stun_answer(w, from, data, len, now);
        return;
    }
    for (int i = 0; i < SLOTS; ++i) {
        met *m = &w->mets[i];
        if (!m->used || m->full || memcmp(m->nonce, open.nonce, sizeof m->nonce) ||
            now - m->since >= NX_WAY_LIMIT_MS + NX_WAY_PATIENCE_MS)
            continue;
        for (int k = 0; k < m->count; ++k) {
            if (m->places[k].ip == from.ip && known < 0)
                known = NX_PLACES;
            if (same(m->places[k], from))
                known = k;
        }
        if (known < 0)
            return;
        m->seen = now;
        m->heard |= 1u << known;
        if (open.heard && w->role == NX_ROLE_GUEST) {
            if (w->state == NX_WAY_OPENING && open.heard == 2) {
                w->state = NX_WAY_FULL;
            } else if (w->state == NX_WAY_OPENING) {
                w->state = NX_WAY_OPEN;
                w->way = from;
                w->hold_at = now + NX_WAY_HOLD_MS;
            }
            return;
        }
        if (m->answers < NX_WAY_ANSWERS && w->replies < REPLIES) {
            m->answers++;
            w->reply[w->replies].to = from;
            memcpy(w->reply[w->replies++].nonce, open.nonce, 16);
        }
        return;
    }
}

static int pack(const nx_way *w, nx_place to, const uint8_t nonce[16], int heard, nx_way_out *out)
{
    uint8_t body[17], data[NX_NET_DGRAM_MAX];
    nxn_hdr h = {.type = NXN_T_OPEN, .len = sizeof body, .payload = body};
    memcpy(body, nonce, 16);
    body[16] = (uint8_t)heard;
    out->to = to;
    out->len = (uint16_t)nxn_build(w->key, &h, data);
    memcpy(out->data, data, NX_OPEN_LEN);
    return 1;
}

static int ask(nx_way *w, uint64_t now, nx_way_out *out)
{
    static const uint8_t head[8] = {0, 1, 0, 0, 0x21, 0x12, 0xa4, 0x42};
    static const unsigned first[] = {500, 1000, 2000};
    unsigned slot = w->questions++ % SERVERS;
    if (!w->stuns || nx_net_random(w->asked[slot].id, sizeof w->asked[slot].id)) {
        w->ask_at = now + NX_STUN_EVERY_MS;
        return 0;
    }
    w->asked[slot].to = w->stun[(w->server + (size_t)w->missed) % w->stuns];
    out->to = w->asked[slot].to;
    out->len = NX_STUN_LEN;
    memcpy(out->data, head, sizeof head);
    memcpy(out->data + sizeof head, w->asked[slot].id, sizeof w->asked[slot].id);
    if (w->state == NX_WAY_ASKING && w->missed < 3)
        w->ask_at = now + first[w->missed];
    else
        w->ask_at = now + (w->mine.ip && w->missed < 3 ? AGAIN_MS : NX_STUN_EVERY_MS);
    w->missed++;
    return 1;
}

static int try_next(nx_way *w, met *m, uint64_t now, nx_way_out *out)
{
    int at = m->at++;
    if (m->at == m->count) {
        m->at = 0;
        do
            m->try++;
        while (now - m->since >= try_time(w, m->try));
    }
    return pack(w, m->places[at], m->nonce, m->full ? 2 : (int)(m->heard >> at & 1), out);
}

int nx_way_next(nx_way *w, uint64_t now, nx_way_out *out)
{
    int host = w->role == NX_ROLE_HOST;
    if (w->replies) {
        --w->replies;
        return pack(w, w->reply[w->replies].to, w->reply[w->replies].nonce, 1, out);
    }
    if (w->state == NX_WAY_ASKING && now - w->started >= ASK_MS)
        w->state = NX_WAY_NO_STUN;
    if (w->state == NX_WAY_OPENING && now - w->mets[0].since >= w->limit)
        w->state = NX_WAY_CLOSED;
    if ((host || w->state == NX_WAY_ASKING || w->state == NX_WAY_READY) && now >= w->ask_at && ask(w, now, out))
        return 1;
    if (w->state == NX_WAY_OPEN && now >= w->hold_at) {
        w->hold_at = now + NX_WAY_HOLD_MS;
        return pack(w, w->way, w->nonce, 1, out);
    }
    if (!host && w->state != NX_WAY_OPENING)
        return 0;
    for (int i = 0; i < SLOTS; ++i) {
        met *m = &w->mets[i];
        if (m->used && !m->done && (!m->full || m->try < TURNED_TRIES) && now - m->since < w->limit &&
            now - m->since >= try_time(w, m->try))
            return try_next(w, m, now, out);
    }
    return 0;
}

void nx_way_met(nx_way *w, const uint8_t nonce[16])
{
    for (int i = 0; i < SLOTS; ++i)
        if (!memcmp(w->mets[i].nonce, nonce, 16))
            w->mets[i].done = 1;
}

static int came_later(const nx_way *w, const met *m, uint64_t now)
{
    for (int i = 0; i < SLOTS; ++i) {
        const met *o = &w->mets[i];
        if (o != m && o->used && o->from == m->from && o->since >= m->since && (o->done || busy(o, now)))
            return 1;
    }
    return 0;
}

void nx_way_list(const nx_way *w, uint64_t now, nx_way_guests *out)
{
    memset(out, 0, sizeof *out);
    for (int i = 0; i < NX_WAY_GUESTS; ++i) {
        const met *m = &w->mets[i];
        if (!m->used || m->done || now - m->since >= NX_WAY_LIMIT_MS + MISSED_MS)
            continue;
        memcpy(out->nonces[out->count++], m->nonce, 16);
        if (busy(m, now))
            out->coming += m->seen != 0;
        else if (!came_later(w, m, now))
            out->missed = 1;
    }
}

nx_way_state nx_way_look(const nx_way *w, nx_place *where, unsigned *changes)
{
    *where = w->state == NX_WAY_OPEN ? w->way : w->mine;
    *changes = w->changes;
    return w->state;
}
