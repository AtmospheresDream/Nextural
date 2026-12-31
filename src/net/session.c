#include "net_int.h"

#include <stdio.h>
#include <stdlib.h>

static const char *const bye_str[NXN_BYE_COUNT] = {"left",        "kicked",    "timeout", "flood",
                                                   "bad_packets", "host_left", "map",     "elsewhere"};
static const char *const rej_str[NXN_REJ_COUNT] = {"", "full", "build", "mods", "schema", "version", "banned", "busy", "signed", "order", "visit"};

#define VISIT_REQUEST 0x4e585631u
#define VISIT_RETURN 0x8000u
#define VISIT_RETRY 0x4000u
#define VISIT_CANCEL (VISIT_RETURN | VISIT_RETRY)

static void drop_peer(nx_net *n, nxn_peer *p, int code);
static void end_session(nx_net *n, const char *reason, int bye);
static void run_deferred(nx_net *n);

static size_t bounded_len(const char *s, size_t max)
{
    size_t i = 0;
    if (!s)
        return 0;
    while (i <= max && s[i])
        i++;
    return i;
}

static int rnd(nx_net *n, void *buf, size_t len)
{
    return n->rand_fn ? n->rand_fn(n->rand_user, buf, len) : nx_net_random(buf, len);
}

static void raw_send(nx_net *n, uint32_t ip, uint16_t port, const uint8_t *buf, size_t len)
{
    if (len < NXN_MIN || ((buf[3] <= NXN_T_REJECT || buf[3] == NXN_T_BYE) && !nxn_reply_room(n, len + 32)))
        return;
    n->stats.tx++;
    if (n->tap)
        n->tap(n->tap_user, ip, port, buf, len);
    if (n->tap_only || !n->sock.open)
        return;
    int sent = 0;
    if (nxn_hidden(ip)) {
        nxn_lock_take(n->lock);
        sent = nxn_line_send(n, NX_STEAM_PLAY, ip, port, buf, len);
        nxn_lock_drop(n->lock);
    } else if (n->direct)
        sent = !nxn_sock_send(&n->sock, ip, port, buf, len);
    if (!sent && n->is_host && n->guests > 3)
        n->limited_until = n->now + 3000;
}

static void send_raw(nx_net *n, uint32_t ip, uint16_t port, uint8_t type, uint32_t sid, const uint8_t *payload,
                     size_t len, uint16_t ack)
{
    uint8_t buf[NX_NET_DGRAM_MAX];
    nxn_hdr h;
    memset(&h, 0, sizeof h);
    h.type = type;
    h.ack = ack;
    if (type == NXN_T_JOIN && n->request) {
        if (n->return_place) {
            h.ack = (uint16_t)((n->request == 2 ? VISIT_RETURN : VISIT_RETRY) | (n->return_place >> 32));
            h.ack_bits = (uint32_t)n->return_place;
        } else
            h.ack_bits = VISIT_REQUEST;
    }
    h.sid = sid;
    h.epoch = n->epoch;
    h.len = (uint16_t)len;
    h.payload = payload;
    raw_send(n, ip, port, buf, nxn_build(n->key, &h, buf));
}

static void link_key(const nxn_peer *p, int from_host, uint32_t turn, uint8_t out[NX_NET_KEY_LEN])
{
    uint8_t msg[37], mac[NX_SHA256_LEN];
    nxn_wr w = {msg, sizeof msg, 0, 0};
    nxn_w8(&w, from_host != 0);
    nxn_w32(&w, turn);
    nxn_wbytes(&w, p->nonce, sizeof p->nonce);
    nxn_wbytes(&w, p->salt, sizeof p->salt);
    nx_hmac_sha256(p->shared, sizeof p->shared, msg, w.n, mac);
    memcpy(out, mac, NX_NET_KEY_LEN);
}

static void welcome_key(const uint8_t shared[32], uint8_t out[NX_NET_KEY_LEN])
{
    uint8_t mac[NX_SHA256_LEN];
    nx_hmac_sha256(shared, 32, "nextural welcome", 16, mac);
    memcpy(out, mac, NX_NET_KEY_LEN);
}

static int share(const nx_net *n, const uint8_t *host, const uint8_t *guest, uint8_t out[32])
{
    uint8_t msg[112];
    memcpy(msg, "nextural pair 1\n", 16);
    if (!nxo_shared(n->secret, n->is_host ? guest : host, msg + 16))
        return 0;
    memcpy(msg + 48, host, NX_NET_PUBLIC_LEN);
    memcpy(msg + 80, guest, NX_NET_PUBLIC_LEN);
    nx_hmac_sha256(n->key, sizeof n->key, msg, sizeof msg, out);
    memset(msg, 0, sizeof msg);
    return 1;
}

static void seat_text(const uint8_t *host, const uint8_t *nonce, const uint8_t *cookie, uint8_t out[80])
{
    memcpy(out, "nextural seat 1\n", 16);
    memcpy(out + 16, host, NX_NET_PUBLIC_LEN);
    memcpy(out + 48, nonce, 16);
    memcpy(out + 64, cookie, 16);
}

static size_t make_pkt(nx_net *n, nxn_peer *p, uint8_t type, uint8_t flags, uint8_t epoch,
                       const uint8_t *payload, size_t len, uint8_t *buf)
{
    uint8_t key[NX_NET_KEY_LEN];
    nxn_hdr h;
    p->tx_seq = (uint16_t)(p->tx_seq + 1);
    if (!p->tx_seq)
        link_key(p, n->is_host, ++p->tx_turn, p->tx_key);
    h.type = type;
    h.flags = flags;
    h.epoch = epoch;
    h.sid = n->sid;
    h.seq = p->tx_seq;
    h.ack = p->acked.max;
    h.ack_bits = p->acked.bits;
    h.len = (uint16_t)len;
    h.payload = payload;
    memcpy(key, p->tx_key, sizeof key);
    if (type == NXN_T_WELCOME)
        welcome_key(p->shared, key);
    p->ack_due = 0;
    return nxn_build(key, &h, buf);
}

static uint16_t send_pkt(nx_net *n, nxn_peer *p, uint8_t type, uint8_t flags, uint8_t epoch,
                         const uint8_t *payload, size_t len)
{
    uint8_t buf[NX_NET_DGRAM_MAX];
    raw_send(n, p->ip, p->port, buf, make_pkt(n, p, type, flags, epoch, payload, len, buf));
    if (n->is_host && n->guests > 3)
        p->flight[p->tx_seq % NXN_TIMINGS] = type == NXN_T_DATA ? (uint32_t)n->now : 0;
    return p->tx_seq;
}

static void repeat_byes(nx_net *n)
{
    for (int i = 0; i < NXN_BYES; i++) {
        nxn_bye *b = &n->byes[i];
        if (!b->left || n->now < b->at)
            continue;
        raw_send(n, b->ip, b->port, b->packet, b->len);
        b->at = n->now + (NXN_BYE_GAP_MS << (NXN_BYE_REPEATS - b->left--));
        if (!b->left)
            nxn_line_let_go(n, b->ip, b->port);
    }
}

static void close_socket(nx_net *n)
{
    n->cancel_len = 0;
    n->proven = 0;
    memset(n->proof, 0, sizeof n->proof);
    memset(n->secret, 0, sizeof n->secret);
    memset(n->shared, 0, sizeof n->shared);
    memset(n->byes, 0, sizeof n->byes);
    nxn_lock_take(n->lock);
    nxn_lines_end(n);
    n->prepared = 0;
    nxn_reader_stop(n->reader);
    n->reader = NULL;
    nxn_sock_close(&n->sock);
    nxn_lock_drop(n->lock);
}

static void peer_reset(nx_net *n, nxn_peer *p)
{
    nxn_bucket *m = p->mod_m, *b = p->mod_b;
    if (n->is_host)
        nxn_reader_from(n->reader, (int)(p - n->peers), 0, 0);
    if (p->steam_id)
        n->steam.end(n->steam.user, p->steam_id);
    memset(p, 0, sizeof *p);
    p->mod_m = m;
    p->mod_b = b;
}

static void peer_link(nx_net *n, nxn_peer *p, int id, uint32_t ip, uint16_t port, uint16_t first_seq,
                      const uint8_t nonce[16], const uint8_t salt[16], const uint8_t shared[32])
{
    int i, wide = 0;
    peer_reset(n, p);
    p->used = 1;
    p->linked = 1;
    p->id = (uint8_t)id;
    p->ip = ip;
    p->port = port;
    p->way = nxn_line_about(n, ip, port, &p->person);
    memcpy(p->nonce, nonce, sizeof p->nonce);
    memcpy(p->salt, salt, sizeof p->salt);
    memcpy(p->shared, shared, sizeof p->shared);
    link_key(p, n->is_host, 0, p->tx_key);
    link_key(p, !n->is_host, 0, p->rx_key);
    if (n->is_host)
        nxn_reader_from(n->reader, (int)(p - n->peers), ip, port);
    p->last_rx = n->now;
    p->last_ping = n->now;
    p->last_echo = n->now;
    p->srtt = NXN_RTT_INIT;
    nxn_win_mark(&p->replay, first_seq);
    nxn_win_mark(&p->acked, first_seq);
    for (i = 0; i < n->nmods; i++) {
        int w = n->mods[i].net == NX_NET_WIDE;
        wide |= w;
        nxn_bucket_init(&p->mod_m[i], !w ? NXN_OUT_MOD_MSGS : n->is_host ? NXN_HOST_WIDE_MSGS : NXN_GUEST_WIDE_MSGS, n->now);
        nxn_bucket_init(&p->mod_b[i], !w ? NXN_OUT_MOD_BYTES : n->is_host ? NXN_HOST_WIDE_BYTES : NXN_GUEST_WIDE_BYTES, n->now);
    }
    int out = wide && n->is_host, in = wide && !n->is_host;
    nxn_bucket_init(&p->in_m, NXN_IN_MSGS + (in ? NXN_HOST_WIDE_MSGS : 0), n->now);
    nxn_bucket_init(&p->in_b, NXN_IN_BYTES + (in ? NXN_HOST_WIDE_BYTES : 0), n->now);
    nxn_bucket_init(&p->out_m, NXN_OUT_PEER_MSGS + (out ? NXN_HOST_WIDE_MSGS : 0), n->now);
    nxn_bucket_init(&p->out_b, NXN_OUT_PEER_BYTES + (out ? NXN_HOST_WIDE_BYTES : 0), n->now);
}

nxn_peer *nxn_peer_by_id(nx_net *n, int id)
{
    nxn_peer *p;
    if (id < 1 || id > NX_NET_PEERS_MAX)
        return NULL;
    p = &n->peers[id - 1];
    return p->used ? p : NULL;
}

static nxn_peer *peer_by_addr(nx_net *n, uint32_t ip, uint16_t port)
{
    int i;
    for (i = 0; i < NX_NET_PEERS_MAX; i++) {
        nxn_peer *p = &n->peers[i];
        if (p->used && p->linked && p->ip == ip && p->port == port)
            return p;
    }
    return NULL;
}

void nxn_kick(nx_net *n, nxn_peer *p, int code)
{
    (void)n;
    if (!p->used || !p->linked || p->kick_pending)
        return;
    p->kick_pending = 1;
    p->kick_reason = (uint8_t)code;
}

static void bad_packet(nx_net *n, nxn_peer *p)
{
    if (p->bad_count < NXN_BAD_LIMIT)
        p->bad_count++;
    else if (n->now - p->bad_times[p->bad_next] < NXN_BAD_WINDOW_S * 1000u)
        nxn_kick(n, p, NXN_BYE_BAD);
    p->bad_times[p->bad_next] = n->now;
    p->bad_next = (p->bad_next + 1) % NXN_BAD_LIMIT;
}

static void bad_message(nx_net *n, nxn_peer *p)
{
    n->stats.bad_messages++;
    bad_packet(n, p);
}

static void excess(nx_net *n, nxn_peer *p)
{
    n->stats.drop_rate++;
    if (!p->over || n->now - p->over_last > NXN_EXCESS_GAP_MS) {
        p->over = 1;
        p->over_start = n->now;
    }
    p->over_last = n->now;
    if (n->now - p->over_start >= NXN_EXCESS_KICK_MS)
        nxn_kick(n, p, NXN_BYE_FLOOD);
}

static uint32_t rto(const nxn_peer *p)
{
    uint32_t r = p->srtt * 3u / 2u;
    return r < NXN_RTO_MIN ? NXN_RTO_MIN : r;
}

static void rtt_sample(nxn_peer *p, uint64_t ms)
{
    if (ms > NXN_RTT_CAP)
        ms = NXN_RTT_CAP;
    p->srtt = (uint32_t)(((uint64_t)p->srtt * 7u + ms) / 8u);
}

int nxn_rel_inflight(const nxn_peer *p)
{
    int c = 0;
    for (uint16_t i = p->rel_base; i != p->rel_next; ++i)
        c += p->out[i % NXN_OUT_RING].state != NXN_OUT_FREE;
    return c;
}

static nxn_out *rel_current(nxn_peer *p)
{
    uint16_t last = (uint16_t)(p->rel_next - 1);
    nxn_out *o = &p->out[last % NXN_OUT_RING];
    return o->state == NXN_OUT_OPEN && o->rseq == last ? o : NULL;
}

static void rel_close(nxn_peer *p)
{
    nxn_out *o = rel_current(p);
    if (o)
        o->state = NXN_OUT_QUEUED;
}

static int send_rel(nx_net *n, nxn_peer *p, nxn_out *o)
{
    if (n->guests > 3 && !nxn_wire_room(n, p, o->len + NXN_MIN + 32u, 128, 1))
        return 0;
    uint16_t seq = send_pkt(n, p, NXN_T_DATA, 1, o->epoch, o->buf, o->len);
    nxn_sent *e = &p->sent[seq % NXN_SENT_RING];
    e->valid = 1;
    e->seq = seq;
    e->rseq = o->rseq;
    e->ms = n->now;
    if (o->state != NXN_OUT_SENT) {
        p->waiting -= o->len;
        o->state = NXN_OUT_SENT;
        o->first_ms = n->now;
    }
    o->last_ms = n->now;
    return 1;
}

static void flush_unrel(nx_net *n, nxn_peer *p)
{
    if (!p->ulen)
        return;
    send_pkt(n, p, NXN_T_DATA, 0, n->epoch, p->ubuf, p->ulen);
    p->ulen = 0;
}

static void flush_peer(nx_net *n, nxn_peer *p)
{
    uint16_t rs;
    for (rs = p->rel_base; rs != p->rel_next && (uint16_t)(rs - p->rel_base) < NXN_REL_WINDOW; rs++) {
        nxn_out *o = &p->out[rs % NXN_OUT_RING];
        if (o->rseq == rs && (o->state == NXN_OUT_OPEN || o->state == NXN_OUT_QUEUED) && !send_rel(n, p, o))
            break;
    }
    flush_unrel(n, p);
    if (p->ack_due && nxn_wire_room(n, p, NXN_MIN + 32, 0, 1))
        send_pkt(n, p, NXN_T_ACK, 0, n->epoch, NULL, 0);
}

int nxn_can_queue(nx_net *n, nxn_peer *p, int mod, size_t len, int flags)
{
    if (!p || !p->used || !p->linked || p->kick_pending || len > NX_NET_PAYLOAD_MAX - NXN_REC_HDR - 2)
        return 0;
    size_t need = NXN_REC_HDR + len;
    if (flags & NXN_Q_REL) {
        nxn_out *o = rel_current(p);
        if (!(o && o->len + need <= NX_NET_PAYLOAD_MAX) &&
            (uint16_t)(p->rel_next - p->rel_base) >= (flags & NXN_Q_FORCE ? NXN_OUT_RING : NXN_REL_WINDOW))
            return 0;
    }
    if (flags & NXN_Q_FORCE)
        return 1;
    if (n->guests > 3) {
        if (flags & NXN_Q_REL) {
            if (p->waiting >= 3 * NX_NET_PAYLOAD_MAX) {
                n->limited_until = n->now + 3000;
                return 0;
            }
        } else {
            size_t cost = need + (!p->ulen || p->ulen + need > NX_NET_PAYLOAD_MAX ? NXN_MIN + 32 : 0);
            if (!nxn_wire_room(n, p, cost, NXN_RELIABLE_ROOM, 0))
                return 0;
        }
    }
    if ((flags & NXN_Q_MODB) &&
        (!nxn_bucket_has(&p->mod_m[mod], 1, n->now) || !nxn_bucket_has(&p->mod_b[mod], need, n->now)))
        return 0;
    return nxn_bucket_has(&p->out_m, 1, n->now) && nxn_bucket_has(&p->out_b, need, n->now);
}

int nxn_queue(nx_net *n, nxn_peer *p, int kind, int mod, int msg, const uint8_t *body, size_t len, int flags)
{
    uint8_t *dst;
    if (!nxn_can_queue(n, p, mod, len, flags))
        return 0;
    size_t need = NXN_REC_HDR + len;
    if (flags & NXN_Q_MODB) {
        nxn_bucket_take(&p->mod_m[mod], 1);
        nxn_bucket_take(&p->mod_b[mod], need);
    }
    nxn_bucket_take(&p->out_m, 1);
    nxn_bucket_take(&p->out_b, need);
    if (flags & NXN_Q_REL) {
        nxn_out *o = rel_current(p);
        if (!o || o->len + need > NX_NET_PAYLOAD_MAX) {
            if (o)
                o->state = NXN_OUT_QUEUED;
            o = &p->out[p->rel_next % NXN_OUT_RING];
            o->state = NXN_OUT_OPEN;
            o->rseq = p->rel_next;
            o->epoch = n->epoch;
            o->buf[0] = (uint8_t)o->rseq;
            o->buf[1] = (uint8_t)(o->rseq >> 8);
            o->len = 2;
            p->waiting += 2;
            o->first_ms = o->last_ms = 0;
            p->rel_next = (uint16_t)(p->rel_next + 1);
        }
        dst = o->buf + o->len;
        o->len = (uint16_t)(o->len + need);
        p->waiting += (uint32_t)need;
    } else {
        if (p->ulen + need > NX_NET_PAYLOAD_MAX)
            flush_unrel(n, p);
        if (n->guests > 3)
            nxn_wire_room(n, p, need + (p->ulen ? 0 : NXN_MIN + 32), 0, 1);
        dst = p->ubuf + p->ulen;
        p->ulen = (uint16_t)(p->ulen + need);
    }
    dst[0] = (uint8_t)kind;
    dst[1] = (uint8_t)mod;
    dst[2] = (uint8_t)msg;
    dst[3] = (uint8_t)len;
    dst[4] = (uint8_t)(len >> 8);
    if (len)
        memcpy(dst + NXN_REC_HDR, body, len);
    return 1;
}

int nxn_queue_all(nx_net *n, int kind, int mod, int msg, const uint8_t *body, size_t len, int flags)
{
    int i, any = 0, room = flags & NXN_Q_FORCE;
    for (i = 0; i < NX_NET_PEERS_MAX; i++) {
        nxn_peer *p = &n->peers[i];
        if (!p->used || !p->linked || p->kick_pending)
            continue;
        any = 1;
        room |= nxn_can_queue(n, p, mod, len, flags);
    }
    if (any && !room)
        return 0;
    for (i = 0; i < NX_NET_PEERS_MAX; i++) {
        nxn_peer *p = &n->peers[i];
        if (!p->used || !p->linked || p->kick_pending || nxn_queue(n, p, kind, mod, msg, body, len, flags))
            continue;
        if ((flags & NXN_Q_REL) && !nxn_queue(n, p, kind, mod, msg, body, len, flags | NXN_Q_FORCE))
            nxn_kick(n, p, NXN_BYE_TIMEOUT);
    }
    return 1;
}

static void ack_one(nx_net *n, nxn_peer *p, uint16_t s)
{
    nxn_sent *e = &p->sent[s % NXN_SENT_RING];
    nxn_out *o;
    if (!e->valid || e->seq != s)
        return;
    e->valid = 0;
    o = &p->out[e->rseq % NXN_OUT_RING];
    if (o->state == NXN_OUT_SENT && o->rseq == e->rseq) {
        o->state = NXN_OUT_FREE;
        while (p->rel_base != p->rel_next && p->out[p->rel_base % NXN_OUT_RING].state == NXN_OUT_FREE)
            p->rel_base++;
        rtt_sample(p, n->now - e->ms);
    }
}

static void on_acks(nx_net *n, nxn_peer *p, uint16_t ack, uint32_t bits)
{
    int i;
    if (n->is_host && n->guests > 3)
        nxn_progress(n, p, ack);
    ack_one(n, p, ack);
    for (i = 0; i < 32; i++)
        if ((bits >> i) & 1u)
            ack_one(n, p, (uint16_t)(ack - 1 - i));
}

static void cookie(const nx_net *n, uint32_t ip, uint16_t port, uint64_t slot, uint8_t out[16])
{
    uint8_t msg[10], mac[NX_SHA256_LEN];
    nxn_wr w;
    w.p = msg;
    w.cap = sizeof msg;
    w.n = 0;
    w.bad = 0;
    nxn_w32(&w, ip);
    nxn_w16(&w, port);
    nxn_w32(&w, (uint32_t)slot);
    nx_hmac_sha256(n->cookie_key, sizeof n->cookie_key, msg, sizeof msg, mac);
    memcpy(out, mac, 16);
}

static nxn_hello *caller(nx_net *n, uint32_t ip)
{
    uint32_t slot = nxn_ip_slot(n->hello_salt, ip);
    nxn_hello *available = NULL;
    for (unsigned i = 0; i < NXN_HELLO_SLOTS; i++) {
        nxn_hello *e = &n->hello[(slot + i) % NXN_HELLO_SLOTS];
        if (e->used && e->ip == ip)
            return e;
        if (!e->used) {
            if (!available)
                available = e;
            break;
        }
        if (!available && n->now - e->b.last >= 1000 && e->joins <= n->now && e->offers <= n->now && e->returns <= n->now)
            available = e;
    }
    if (!available)
        return NULL;
    available->used = 1;
    available->ip = ip;
    available->joins = available->offers = available->returns = 0;
    nxn_bucket_init(&available->b, NXN_HELLO_RATE, n->now);
    return available;
}

static int hello_allow(nx_net *n, uint32_t ip)
{
    nxn_hello *e = caller(n, ip);
    if (!e || !nxn_bucket_has(&e->b, 1, n->now))
        return 0;
    nxn_bucket_take(&e->b, 1);
    return 1;
}

static uint64_t next_due(uint64_t due, uint64_t now, unsigned burst, uint64_t each)
{
    if (due < now)
        due = now;
    return due - now > (burst - 1) * each ? 0 : due + each;
}

static int join_allow(nx_net *n, uint32_t ip, int offer, uint64_t place)
{
    nxn_hello *e = caller(n, ip);
    if (place && e && !offer) {
        for (int i = 0; i < NX_NET_PEERS_MAX - 1; ++i)
            if (n->getting[i].until > n->now && n->getting[i].place == place) {
                uint64_t when = next_due(e->returns, n->now, NX_NET_PEERS_MAX, 500);
                if (when)
                    e->returns = when;
                return when != 0;
            }
    }
    if (offer && e) {
        uint64_t when = next_due(e->offers, n->now, NX_NET_PEERS_MAX, 500);
        if (when)
            e->offers = when;
        return when != 0;
    }
    uint64_t due = e ? next_due(e->joins, n->now, NXN_JOIN_BURST, NXN_JOIN_EACH_MS) : 0;
    if (due)
        e->joins = due;
    return due != 0;
}

static void write_version(const nx_net *n, nxn_wr *w)
{
    for (int k = 0; k < 4; k++)
        nxn_w16(w, n->version[k]);
}

static void send_reject(nx_net *n, uint32_t ip, uint16_t port, const uint8_t nonce[16], int code, int wants_order)
{
    uint16_t count = 0;
    uint8_t buf[17 + NX_NET_DETAIL_MAX];
    nxn_wr w = {buf, sizeof buf, 0, 0};
    nxn_wbytes(&w, nonce, 16);
    nxn_w8(&w, (uint32_t)code);
    if (code == NXN_REJ_FULL)
        nxn_w8(&w, (unsigned)n->max_peers);
    else if (code == NXN_REJ_MODS) {
        nxn_wbytes(&w, n->rows, n->nrows);
        if (wants_order && n->row_order == n->norder) {
            count = (uint16_t)n->norder;
            nxn_wbytes(&w, n->order, count);
        }
    } else if (code == NXN_REJ_ORDER)
        nxn_wbytes(&w, n->order, (size_t)n->norder);
    else if (code == NXN_REJ_VERSION)
        write_version(n, &w);
    send_raw(n, ip, port, NXN_T_REJECT, n->sid, buf, w.n, count);
}

static nxn_told *told_row(nxn_told *rows, uint32_t ip, int banned)
{
    nxn_told *oldest = rows;
    for (int i = 0; i < NXN_TOLD; i++) {
        if (rows[i].ip == ip && rows[i].banned == banned)
            return &rows[i];
        if (rows[i].due < oldest->due)
            oldest = &rows[i];
    }
    *oldest = (nxn_told){.ip = ip, .banned = (uint8_t)banned};
    return oldest;
}

static void tell_refused(nx_net *n, uint32_t ip, const char *name, int reason, const uint16_t version[4])
{
    int early = reason == NXN_REJ_VERSION, banned = reason == NXN_REJ_BANNED;
    nxn_told *row = told_row(n->told[early], ip, banned);
    uint64_t own = next_due(row->due, n->now, banned ? NXN_TOLD_BANNED : NXN_TOLD_BURST, banned ? NXN_TOLD_BANNED_MS : NXN_TOLD_ONE_MS);
    uint64_t all = next_due(n->told_due[early], n->now, NXN_TOLD_BURST, early ? NXN_TOLD_EARLY_MS : NXN_TOLD_EACH_MS);
    if (!n->cb.refused || !own || !all || (n->now < row->same && row->reason == reason && !strcmp(row->name, name)))
        return;
    n->told_due[early] = all;
    row->due = own;
    row->same = n->now + (banned ? NXN_TOLD_BANNED_MS : NXN_TOLD_SAME_MS);
    row->reason = (uint8_t)reason;
    snprintf(row->name, sizeof row->name, "%s", name);
    n->cb.refused(n->cb.user, name, rej_str[reason], version);
}

static void on_hello(nx_net *n, uint32_t ip, uint16_t port, const nxn_hdr *h, size_t dlen)
{
    nxn_hello_p hp;
    uint8_t buf[44 + NX_NET_PUBLIC_LEN], ck[16];
    nxn_wr w = {buf, sizeof buf, 0, 0};
    if (!nxn_dec_hello(h, dlen, &hp)) {
        n->stats.drop_decode++;
        return;
    }
    if (!hello_allow(n, ip)) {
        n->stats.drop_hello_rate++;
        return;
    }
    if (hp.version != NXN_HANDSHAKE_VERSION) {
        char name[NX_NET_PEER_NAME_MAX + 1] = "";
        if (!nx_net_met(n, hp.nonce))
            memcpy(n->refused[n->nrefused++ % NXN_REFUSED], hp.nonce, 16);
        if (hp.version >= NXN_HELLO_NAMED) {
            nxn_sanitize_name(hp.name, hp.name_len, name);
            send_reject(n, ip, port, hp.nonce, NXN_REJ_VERSION, 0);
        } else {
            uint8_t bare[17];
            memcpy(bare, hp.nonce, 16);
            bare[16] = NXN_REJ_VERSION;
            send_raw(n, ip, port, NXN_T_REJECT, n->sid, bare, sizeof bare, 0);
        }
        if (!nxn_banned(n, 0, ip, NULL))
            tell_refused(n, ip, name, NXN_REJ_VERSION, hp.build);
        return;
    }
    cookie(n, ip, port, n->now / NXN_COOKIE_SLOT_MS, ck);
    nxn_wbytes(&w, hp.nonce, 16);
    nxn_w32(&w, n->sid);
    nxn_wbytes(&w, ck, sizeof ck);
    nxn_w64(&w, nxn_hidden(ip) ? 0 : nxn_steam_id(&n->steam));
    nxn_wbytes(&w, n->pub, sizeof n->pub);
    send_raw(n, ip, port, NXN_T_CHALLENGE, n->sid, buf, w.n, 0);
}

static void send_welcome(nx_net *n, nxn_peer *p)
{
    uint8_t buf[NX_NET_PAYLOAD_MAX];
    nxn_wr w;
    int i, count = 0;
    size_t ml = strlen(n->map);
    w.p = buf;
    w.cap = sizeof buf;
    w.n = 0;
    w.bad = 0;
    nxn_wbytes(&w, p->nonce, 16);
    nxn_wbytes(&w, p->salt, 16);
    nxn_w8(&w, p->id);
    for (i = 0; i < NX_NET_PEERS_MAX; i++)
        count += n->peers[i].used;
    nxn_w8(&w, (uint32_t)count);
    for (i = 0; i < NX_NET_PEERS_MAX; i++) {
        nxn_peer *q = &n->peers[i];
        size_t nl = strlen(q->name);
        if (!q->used)
            continue;
        nxn_w8(&w, q->id);
        nxn_w8(&w, (uint32_t)nl);
        nxn_wbytes(&w, q->name, nl);
    }
    nxn_w8(&w, (uint32_t)ml);
    nxn_wbytes(&w, n->map, ml);
    nxn_w8(&w, n->epoch);
    nxn_w64(&w, n->seed);
    if (w.bad)
        return;
    send_pkt(n, p, NXN_T_WELCOME, 0, n->epoch, buf, w.n);
    p->last_welcome = n->now;
}

static void send_proof(nx_net *n, nxn_peer *to, int id, const nxn_seat *seat)
{
    uint8_t body[1 + sizeof *seat];
    body[0] = (uint8_t)id;
    memcpy(body + 1, seat, sizeof *seat);
    if (!nxn_queue(n, to, NXN_R_SYS, 0, NXN_SYS_PROOF, body, sizeof body, NXN_Q_REL | NXN_Q_FORCE))
        nxn_kick(n, to, NXN_BYE_TIMEOUT);
}

static int prove(nx_net *n, int role, const uint8_t *host, const nxn_seat *seat,
                 uint8_t account[NX_NET_ACCOUNT_LEN], char name[NX_NET_PEER_NAME_MAX + 1])
{
    char told[NX_NET_PEER_NAME_MAX + 1] = {0};
    uint8_t text[80];
    seat_text(host, seat->nonce, seat->cookie, text);
    if (role == 1 ? memcmp(seat->pub, host, sizeof seat->pub)
                  : !nxo_signed(text, sizeof text, seat->signature, (const uint8_t(*)[32]) & seat->pub, 1))
        return 0;
    if (!n->cb.proven || !n->cb.proven(n->cb.user, n->key, role, seat->nonce, seat->pub, seat->proof, account, told))
        return 0;
    nxn_sanitize_name((const uint8_t *)told, bounded_len(told, NX_NET_PEER_NAME_MAX), name);
    return 1;
}

uint64_t nxn_proven_id(const nxn_peer *p) { return p->person ? p->person : p->steam_id ? p->steam_id : p->was; }

static uint64_t take_seat(nx_net *n, nxn_peer *old)
{
    uint64_t was = nxn_proven_id(old);
    drop_peer(n, old, NXN_BYE_ELSEWHERE);
    return was;
}

static uint64_t replace_known(nx_net *n, const nxn_pending *join)
{
    for (int i = 1; i < n->max_peers; i++) {
        nxn_peer *old = &n->peers[i];
        if (old->used && old->known && !old->kick_pending && !memcmp(old->account, join->account, sizeof old->account))
            return take_seat(n, old);
    }
    return 0;
}

static char seen_as(char c)
{
    if (c >= 'A' && c <= 'Z')
        c = (char)(c - 'A' + 'a');
    return c == '0' ? 'o' : c == '1' || c == 'i' || c == '|' ? 'l' : c;
}

static int look_alike(const char *a, const char *b)
{
    for (;;) {
        a += strspn(a, " ");
        b += strspn(b, " ");
        if (seen_as(*a) != seen_as(*b))
            return 0;
        if (!*a)
            return 1;
        a++;
        b++;
    }
}

static void number_name(char out[NX_NET_PEER_NAME_MAX + 1], const char *wish, int number)
{
    int room = NX_NET_PEER_NAME_MAX - (number < 10 ? 4 : 5);
    snprintf(out, NX_NET_PEER_NAME_MAX + 1, "%.*s (%d)", room, wish, number);
}

static int goes_by(const char *name, const char *wish)
{
    char given[NX_NET_PEER_NAME_MAX + 1];
    int is = look_alike(name, wish);
    for (int number = 2; !is && number <= NX_NET_PEERS_MAX; number++) {
        number_name(given, wish, number);
        is = look_alike(name, given);
    }
    return is;
}

static int in_use(const nx_net *n, const char *name)
{
    for (int i = 0; i < NX_NET_PEERS_MAX; i++)
        if (n->peers[i].used && look_alike(n->peers[i].name, name))
            return 1;
    return 0;
}

static uint64_t silent_for(nx_net *n, const nxn_peer *p)
{
    uint64_t heard = nxn_line_heard(n, p->ip, p->port);
    if (heard < p->last_rx)
        heard = p->last_rx;
    return n->now > heard ? n->now - heard : 0;
}

static uint64_t replace_silent(nx_net *n, const nxn_pending *join, uint64_t person, uint64_t proven)
{
    nxn_peer *gone = NULL;
    uint64_t longest = NXN_GONE_MS;
    int taken = in_use(n, join->name);
    for (int i = 1; i < n->max_peers; i++) {
        nxn_peer *old = &n->peers[i];
        uint64_t was = nxn_proven_id(old), silent;
        if (!old->used || old->known || old->kick_pending)
            continue;
        if (person && old->person == person)
            return take_seat(n, old);
        if (old->ip != join->ip || (proven && was && was != proven) || !goes_by(old->name, join->name) || !taken)
            continue;
        silent = silent_for(n, old);
        if (silent >= longest) {
            gone = old;
            longest = silent + 1;
        }
    }
    return gone ? take_seat(n, gone) : 0;
}

static void own_name(const nx_net *n, const char *wish, char name[NX_NET_PEER_NAME_MAX + 1])
{
    int number = 1;
    snprintf(name, NX_NET_PEER_NAME_MAX + 1, "%s", wish);
    for (int i = 0; i < NX_NET_PEERS_MAX; i++)
        if (n->peers[i].used && look_alike(n->peers[i].name, name)) {
            number_name(name, wish, ++number);
            i = -1;
        }
}

static int kept_out(const nx_net *n, uint64_t id, const uint32_t from[3], const uint8_t *account)
{
    return nxn_banned(n, id, from[0], account) || nxn_banned(n, id, from[1], account) || nxn_banned(n, id, from[2], account);
}

void nx_net_offer(nx_net *n, const nx_visit_mod *mods, int count)
{
    n->offering = mods && count == n->norder && count > 0 && count <= NX_VISIT_MAX;
    if (n->offering)
        memcpy(n->offer, mods, (size_t)count * sizeof *mods);
}

void nx_net_request(nx_net *n, uint64_t place, int returning)
{
    n->request = returning ? 2 : 1;
    n->return_place = place;
}

int nx_net_visit(const nx_net *n, nx_visit *visit)
{
    if (!n || !visit || n->host_code != NXN_REJ_VISIT)
        return 0;
    nxn_rd r;
    nxn_rd_init(&r, n->host_detail, n->nhost_detail);
    *visit = (nx_visit){.place = nxn_r64(&r)};
    size_t len = nxn_r8(&r);
    const uint8_t *text = nxn_rbytes(&r, len);
    if (r.bad || len >= sizeof visit->host)
        return 0;
    memcpy(visit->host, text, len);
    visit->count = nxn_r8(&r);
    if (visit->count > NX_VISIT_MAX)
        return 0;
    for (int i = 0; i < visit->count; ++i) {
        nx_visit_mod *mod = &visit->mods[i];
        len = nxn_r8(&r);
        text = nxn_rbytes(&r, len);
        if (r.bad || len >= sizeof mod->id)
            return 0;
        memcpy(mod->id, text, len);
        for (int k = 0; k < 3; k++)
            mod->version[k] = nxn_r16(&r);
        text = nxn_rbytes(&r, 32);
        if (r.bad)
            return 0;
        memcpy(mod->tree, text, 32);
    }
    return !r.bad && r.i == r.n;
}

int nx_net_getting(const nx_net *n, int index, char name[NX_NET_PEER_NAME_MAX + 1])
{
    int total = 0;
    for (int i = 0; n && n->state == NX_NET_HOSTING && i < NX_NET_PEERS_MAX - 1; i++)
        if (n->getting[i].until > n->now && total++ == index && name)
            strcpy(name, n->getting[i].name);
    return total;
}

static void release_place(nx_net *n, nxn_reservation *p)
{
    memcpy(n->spent[n->nspent++ % NXN_SPENT], p->nonce, sizeof p->nonce);
    p->until = 0;
}

void nx_net_cancel_visit(nx_net *n)
{
    if (!n || !n->cancel_len)
        return;
    for (int i = 0; i < 3; ++i)
        raw_send(n, n->host_ip, n->host_port, n->cancel, n->cancel_len);
    close_socket(n);
}

uint64_t nx_net_place(const nx_net *n, int index)
{
    for (int i = 0; n && i < NX_NET_PEERS_MAX - 1; i++)
        if (n->getting[i].until > n->now && !index--)
            return n->getting[i].place;
    return 0;
}

void nx_net_release(nx_net *n, int index)
{
    for (int i = 0; n && i < NX_NET_PEERS_MAX - 1; i++)
        if (n->getting[i].until > n->now && !index--) {
            release_place(n, &n->getting[i]);
            return;
        }
}

static void send_visit(nx_net *n, const nxn_pending *join, uint64_t place)
{
    uint8_t buf[17 + NX_NET_DETAIL_MAX];
    nxn_wr w = {buf, sizeof buf, 0, 0};
    nxn_wbytes(&w, join->seat.nonce, 16);
    nxn_w8(&w, NXN_REJ_VISIT);
    nxn_w64(&w, place);
    size_t len = strlen(n->self_name);
    nxn_w8(&w, (uint32_t)len);
    nxn_wbytes(&w, n->self_name, len);
    nxn_w8(&w, (uint32_t)n->norder);
    for (int i = 0; i < n->norder; ++i) {
        const nx_visit_mod *mod = &n->offer[i];
        len = bounded_len(mod->id, NX_NET_NAME_MAX);
        if (len > NX_NET_NAME_MAX)
            return;
        nxn_w8(&w, (uint32_t)len);
        nxn_wbytes(&w, mod->id, len);
        for (int k = 0; k < 3; k++)
            nxn_w16(&w, mod->version[k]);
        nxn_wbytes(&w, mod->tree, 32);
    }
    if (!w.bad)
        send_raw(n, join->ip, join->port, NXN_T_REJECT, n->sid, buf, w.n, 0);
}

static int reserve(nx_net *n, const nxn_pending *join, uint64_t steam, const char *name, int offer,
                   nxn_reservation **claimed)
{
    int free_slots = 0;
    nxn_reservation *mine = NULL, *empty = NULL;
    for (int i = 1; i < n->max_peers; i++)
        free_slots += !n->peers[i].used;
    for (int i = 0; i < NX_NET_PEERS_MAX - 1; ++i) {
        nxn_reservation *p = &n->getting[i];
        if (p->until <= n->now) {
            empty = p;
            continue;
        }
        --free_slots;
        if ((join->place && p->place == join->place) ||
            (steam && p->steam == steam) ||
            (join->known && !memcmp(p->account, join->account, sizeof p->account)) ||
            (offer && p->ip == join->ip && !memcmp(p->nonce, join->seat.nonce, 16)))
            mine = p;
    }
    if (!mine && free_slots <= 0)
        return NXN_REJ_FULL;
    if (!offer) {
        *claimed = mine;
        return 0;
    }
    if (!mine) {
        uint64_t place;
        if (!empty || rnd(n, &place, sizeof place))
            return NXN_REJ_BUSY;
        mine = empty;
        *mine = (nxn_reservation){.place = (place & 0x3fffffffffffULL) | 1, .until = n->now + 600000,
                                  .ip = join->ip, .steam = steam};
        memcpy(mine->account, join->account, sizeof mine->account);
        strcpy(mine->name, name);
    }
    mine->ip = join->ip;
    memcpy(mine->nonce, join->seat.nonce, 16);
    send_visit(n, join, mine->place);
    return NXN_REJ_VISIT;
}

static void admit(nx_net *n, const nxn_pending *join, uint64_t verified_id)
{
    char name[NX_NET_PEER_NAME_MAX + 1];
    uint8_t body[2 + NX_NET_PEER_NAME_MAX], salt[16];
    nxn_peer *p = NULL;
    uint64_t person, was = 0;
    (void)nxn_line_about(n, join->ip, join->port, &person);
    uint64_t proven = person ? person : verified_id;
    const uint8_t *account = join->known ? join->account : NULL;
    uint32_t before, household = nxn_household(n, join->ip, join->port, join->seat.nonce, &before);
    int reason = kept_out(n, proven, (uint32_t[]){join->ip, household, before}, account) ? NXN_REJ_BANNED : join->mismatch;
    if (!reason) {
        was = join->known ? replace_known(n, join) : replace_silent(n, join, person, proven);
        if (n->leave_pending || n->state != NX_NET_HOSTING) {
            if (verified_id)
                n->steam.end(n->steam.user, verified_id);
            return;
        }
    }
    for (int i = 1; i < n->max_peers; i++)
        if (!n->peers[i].used) {
            p = &n->peers[i];
            break;
        }
    if (join->known)
        memcpy(name, join->name, sizeof name);
    else
        own_name(n, join->name, name);
    int offer = join->wants_visit && (reason == NXN_REJ_MODS || reason == NXN_REJ_ORDER);
    nxn_reservation *claimed = NULL;
    if (offer || !reason)
        reason = reserve(n, join, proven, name, offer, &claimed);
    if (!reason && !p)
        reason = NXN_REJ_FULL;
    else if (!reason && rnd(n, salt, sizeof salt))
        reason = NXN_REJ_BUSY;
    if (reason) {
        if (verified_id)
            n->steam.end(n->steam.user, verified_id);
        memcpy(n->refused[n->nrefused++ % NXN_REFUSED], join->seat.nonce, sizeof join->seat.nonce);
        if (reason == NXN_REJ_VISIT)
            return;
        send_reject(n, join->ip, join->port, join->seat.nonce, reason, join->wants_order);
        tell_refused(n, join->ip, name, reason, n->version);
        return;
    }
    if (claimed)
        claimed->until = 0;
    memcpy(n->spent[n->nspent++ % NXN_SPENT], join->seat.nonce, sizeof join->seat.nonce);
    peer_link(n, p, (int)(p - n->peers) + 1, join->ip, join->port, join->seq, join->seat.nonce, salt, join->shared);
    p->auth_claim = join->steam_id;
    p->steam_id = verified_id;
    p->was = was;
    p->household = household;
    p->before = before;
    memcpy(p->name, name, sizeof p->name);
    p->known = join->known;
    memcpy(p->account, join->account, sizeof p->account);
    p->seat = join->seat;
    nxn_refresh_roster(n);
    send_welcome(n, p);
    nxn_sync_snapshot_begin(n, p);
    if (n->cb.peer_join)
        n->cb.peer_join(n->cb.user, p->id, p->name);
    if (n->leave_pending || !p->used)
        return;
    size_t nl = strlen(p->name);
    body[0] = p->id;
    body[1] = (uint8_t)nl;
    memcpy(body + 2, p->name, nl);
    for (int i = 1; i < NX_NET_PEERS_MAX; i++) {
        nxn_peer *q = &n->peers[i];
        if (q != p && q->used && q->linked && !q->kick_pending &&
            !nxn_queue(n, q, NXN_R_SYS, 0, NXN_SYS_JOIN, body, 2 + nl, NXN_Q_REL | NXN_Q_FORCE))
            nxn_kick(n, q, NXN_BYE_TIMEOUT);
    }
    if (n->proven) {
        nxn_seat own = {{0}, {0}, {0}, {0}, {0}};
        memcpy(own.pub, n->pub, sizeof own.pub);
        memcpy(own.proof, n->proof, sizeof own.proof);
        send_proof(n, p, NX_NET_HOST_ID, &own);
    }
    for (int i = 1; i < NX_NET_PEERS_MAX; i++) {
        nxn_peer *q = &n->peers[i];
        if (q == p || !q->used || !q->linked || q->kick_pending)
            continue;
        if (q->known)
            send_proof(n, p, q->id, &q->seat);
        if (p->known)
            send_proof(n, q, p->id, &p->seat);
    }
}

static void on_join(nx_net *n, uint32_t ip, uint16_t port, const nxn_hdr *h)
{
    nxn_join_p jp;
    uint8_t c1[16], c2[16];
    uint64_t slot = n->now / NXN_COOKIE_SLOT_MS;
    if (h->sid != n->sid) {
        n->stats.drop_session++;
        return;
    }
    if (h->ack == VISIT_CANCEL && h->len == 24) {
        nxn_rd r;
        nxn_rd_init(&r, h->payload, h->len);
        uint64_t place = nxn_r64(&r);
        for (int i = 0; i < NX_NET_PEERS_MAX - 1; ++i) {
            nxn_reservation *p = &n->getting[i];
            if (p->until > n->now && p->place == place && p->ip == ip && !memcmp(p->nonce, h->payload + 8, 16)) {
                release_place(n, p);
                break;
            }
        }
        return;
    }
    if (!nxn_dec_join(h, &jp)) {
        n->stats.drop_decode++;
        return;
    }
    cookie(n, ip, port, slot, c1);
    cookie(n, ip, port, slot - 1, c2);
    if (!(nx_ct_equal(jp.cookie, c1, 16) | nx_ct_equal(jp.cookie, c2, 16))) {
        n->stats.drop_decode++;
        return;
    }
    nxn_peer *p = peer_by_addr(n, ip, port);
    if (p) {
        if (!memcmp(p->nonce, jp.nonce, 16) && !p->kick_pending && n->now - p->last_welcome >= NXN_WELCOME_GAP_MS)
            send_welcome(n, p);
        return;
    }
    for (int i = 0; i < NXN_SPENT; i++)
        if (n->nspent > (unsigned)i && !memcmp(n->spent[i], jp.nonce, 16)) {
            n->stats.drop_replay++;
            send_reject(n, ip, port, jp.nonce, NXN_REJ_BUSY, 0);
            return;
        }
    for (int i = 1; i < n->max_peers; i++)
        if (n->peers[i].linked && !memcmp(n->peers[i].nonce, jp.nonce, 16)) {
            n->stats.drop_replay++;
            return;
        }
    nxn_pending *available = NULL;
    int count = 0, duplicate = 0;
    for (int i = 0; i < NXN_PENDING_MAX; i++) {
        nxn_pending *held = &n->pending[i];
        if (!held->steam_id) {
            available = held;
            continue;
        }
        if (held->ip == ip && held->port == port) {
            if (memcmp(held->seat.nonce, jp.nonce, sizeof held->seat.nonce))
                send_reject(n, ip, port, jp.nonce, NXN_REJ_BUSY, 0);
            return;
        }
        count++;
        duplicate |= jp.steam_id == held->steam_id;
    }
    for (int i = 1; i < n->max_peers; i++) {
        const nxn_peer *peer = &n->peers[i];
        count += peer->linked && !peer->confirmed;
        duplicate |= peer->linked && peer->auth_claim == jp.steam_id;
    }
    if (count >= NXN_PENDING_MAX) {
        char name[NX_NET_PEER_NAME_MAX + 1];
        nxn_sanitize_name(jp.name, jp.name_len, name);
        send_reject(n, ip, port, jp.nonce, NXN_REJ_BUSY, 0);
        tell_refused(n, ip, name, NXN_REJ_BUSY, n->version);
        return;
    }
    int retry = (h->ack & (VISIT_RETURN | VISIT_RETRY)) == VISIT_RETRY;
    int wants = n->offering && (retry || (h->ack == 1 && h->ack_bits == VISIT_REQUEST));
    uint64_t place = retry || (h->ack & VISIT_RETURN) ? (uint64_t)(h->ack & 0x3fffu) << 32 | h->ack_bits : 0;
    int order = memcmp(jp.order, n->tags, NX_NET_TAG_LEN) &&
                (wants || (n->offering && place) || memcmp(jp.clash, n->tags + NX_NET_TAG_LEN, NX_NET_TAG_LEN));
    int differs = memcmp(jp.mods, n->modset, NX_NET_HASH_LEN) || order;
    if (!join_allow(n, ip, wants && differs, place)) {
        n->stats.drop_hello_rate++;
        return;
    }
    nxn_pending join = {.start = n->now, .ip = ip, .port = port, .seq = h->seq, .wants_order = h->ack == 1,
                        .wants_visit = wants, .place = place};
    if (!share(n, n->pub, jp.pub, join.shared)) {
        n->stats.drop_decode++;
        return;
    }
    memcpy(join.seat.nonce, jp.nonce, sizeof join.seat.nonce);
    memcpy(join.seat.pub, jp.pub, sizeof join.seat.pub);
    memcpy(join.seat.cookie, jp.cookie, sizeof join.seat.cookie);
    nxn_sanitize_name(jp.name, jp.name_len, join.name);
    if (jp.proof) {
        memcpy(join.seat.proof, jp.proof, sizeof join.seat.proof);
        memcpy(join.seat.signature, jp.signature, sizeof join.seat.signature);
        join.known = (uint8_t)prove(n, 2, n->pub, &join.seat, join.account, join.name);
    }
    if (n->signed_only && !join.known) {
        join.mismatch = NXN_REJ_SIGNED;
        admit(n, &join, 0);
        return;
    }
    if (memcmp(jp.build, n->build, NX_NET_HASH_LEN))
        join.mismatch = NXN_REJ_BUILD;
    else if (memcmp(jp.mods, n->modset, NX_NET_HASH_LEN))
        join.mismatch = NXN_REJ_MODS;
    else if (memcmp(jp.schema, n->schema, NX_NET_SCHEMA_LEN))
        join.mismatch = NXN_REJ_SCHEMA;
    else if (order)
        join.mismatch = NXN_REJ_ORDER;
    if (jp.steam_id && jp.ticket_len && !duplicate && n->callback.session && !nxn_hidden(ip)) {
        uint64_t host = nxn_steam_id(&n->steam);
        if (host && host != jp.steam_id &&
            n->steam.begin(n->steam.user, jp.ticket, (int)jp.ticket_len, jp.steam_id) == NXN_STEAM_BEGIN_OK) {
            join.steam_id = jp.steam_id;
            *available = join;
            return;
        }
    }
    admit(n, &join, 0);
}

void nxn_auth_response_received(nx_net *n, uint64_t id, int valid)
{
    if (!id || !n->is_host)
        return;
    for (int i = 0; i < NXN_PENDING_MAX; i++) {
        nxn_pending *held = &n->pending[i];
        if (held->steam_id == id) {
            if (held->validation >= 0)
                held->validation = valid ? 1 : -1;
            return;
        }
    }
    if (!valid)
        for (int i = 1; i < n->max_peers; i++)
            if (n->peers[i].steam_id == id)
                n->peers[i].revoked = 1;
}

static void finish_validations(nx_net *n)
{
    for (int i = 1; i < n->max_peers; i++) {
        nxn_peer *p = &n->peers[i];
        if (!p->revoked)
            continue;
        n->steam.end(n->steam.user, p->steam_id);
        p->steam_id = 0;
        p->revoked = 0;
        if (kept_out(n, 0, (uint32_t[]){p->ip, p->household, p->before}, p->known ? p->account : NULL)) {
            p->skip_ban = 1;
            nxn_kick(n, p, NXN_BYE_KICKED);
        }
    }
    for (int i = 0; i < NXN_PENDING_MAX && !n->leave_pending; i++) {
        nxn_pending *held = &n->pending[i];
        if (!held->steam_id)
            continue;
        int expired = n->now - held->start >= NXN_AUTH_WAIT_MS;
        if (!held->validation && !expired)
            continue;
        uint64_t verified = held->steam_id;
        if (expired || held->validation < 0) {
            n->steam.end(n->steam.user, verified);
            verified = 0;
        }
        nxn_pending join = *held;
        held->steam_id = 0;
        admit(n, &join, verified);
    }
}

static void send_hello(nx_net *n)
{
    uint8_t buf[NXN_HELLO_MIN - NXN_HDR - NXN_TAG] = {0};
    nxn_wr w = {buf, sizeof buf, 0, 0};
    size_t nl = strlen(n->self_name);
    nxn_w8(&w, NXN_HANDSHAKE_VERSION);
    nxn_wbytes(&w, n->nonce, 16);
    write_version(n, &w);
    nxn_w8(&w, (uint32_t)nl);
    nxn_wbytes(&w, n->self_name, nl);
    send_raw(n, n->host_ip, n->host_port, NXN_T_HELLO, 0, buf, sizeof buf, 0);
    n->join_tx = n->now;
}

static void cancel_ticket(nx_net *n)
{
    if (n->ticket_handle)
        n->steam.cancel(n->steam.user, n->ticket_handle);
    n->ticket_handle = 0;
    n->ticket_owner = 0;
    n->ticket_len = 0;
    memset(n->ticket, 0, sizeof n->ticket);
}

static void acquire_ticket(nx_net *n, uint64_t host_id)
{
    nxn_steam_identity host = {NXN_STEAM_IDENTITY_STEAM_ID, sizeof host_id, host_id, {0}};
    if (!host_id)
        return;
    n->ticket_owner = nxn_steam_id(&n->steam);
    if (!n->ticket_owner)
        return;
    n->ticket_handle = n->steam.get_ticket(n->steam.user, n->ticket, sizeof n->ticket, &n->ticket_len, &host);
    if (!n->ticket_handle || !n->ticket_len || n->ticket_len > sizeof n->ticket)
        cancel_ticket(n);
}

static void send_join(nx_net *n)
{
    uint8_t buf[NX_NET_PAYLOAD_MAX];
    nxn_wr w;
    size_t nl = strlen(n->self_name);
    w.p = buf;
    w.cap = sizeof buf;
    w.n = 0;
    w.bad = 0;
    nxn_wbytes(&w, n->cookie, 16);
    nxn_wbytes(&w, n->nonce, 16);
    nxn_wbytes(&w, n->pub, sizeof n->pub);
    nxn_w8(&w, (uint32_t)nl);
    nxn_wbytes(&w, n->self_name, nl);
    nxn_wbytes(&w, n->build, NX_NET_HASH_LEN);
    nxn_wbytes(&w, n->modset, NX_NET_HASH_LEN);
    nxn_wbytes(&w, n->schema, NX_NET_SCHEMA_LEN);
    nxn_wbytes(&w, n->tags, sizeof n->tags);
    nxn_w64(&w, n->ticket_owner);
    nxn_w16(&w, n->ticket_len);
    nxn_wbytes(&w, n->ticket, n->ticket_len);
    nxn_w8(&w, n->proven);
    if (n->proven) {
        nxn_wbytes(&w, n->proof, sizeof n->proof);
        nxn_wbytes(&w, n->signature, sizeof n->signature);
    }
    if (!w.bad)
        send_raw(n, n->host_ip, n->host_port, NXN_T_JOIN, n->sid, buf, w.n, 1);
    n->join_tx = n->now;
}

static int on_welcome(nx_net *n, const nxn_hdr *h)
{
    nxn_welcome_p wp;
    int i;
    if (!nxn_dec_welcome(h, &wp) || memcmp(wp.nonce, n->nonce, 16))
        return 0;
    peer_link(n, &n->peers[0], NX_NET_HOST_ID, n->host_ip, n->host_port, h->seq, wp.nonce, wp.salt, n->shared);
    for (i = 0; i < wp.count; i++) {
        nxn_peer *q = &n->peers[wp.ids[i] - 1];
        q->used = 1;
        q->id = wp.ids[i];
        memcpy(q->name, wp.names[i], sizeof q->name);
    }
    n->self_id = wp.self;
    n->epoch = wp.epoch;
    n->seed = wp.seed;
    memcpy(n->map, wp.map, sizeof n->map);
    if (!n->cb.map_allowed || !n->cb.map_allowed(n->cb.user, n->map)) {
        end_session(n, bye_str[NXN_BYE_MAP], NXN_BYE_MAP);
        return 1;
    }
    if (n->leave_pending)
        return 1;
    n->state = NX_NET_JOINED;
    nxn_refresh_roster(n);
    n->phase = 0;
    if (n->cb.session_start)
        n->cb.session_start(n->cb.user, 0);
    for (i = 0; i < NX_NET_PEERS_MAX && !n->leave_pending; i++)
        if (n->peers[i].used && n->peers[i].id != wp.self && n->cb.peer_join)
            n->cb.peer_join(n->cb.user, n->peers[i].id, n->peers[i].name);
    if (!n->leave_pending && n->cb.map_change)
        n->cb.map_change(n->cb.user, n->map, n->epoch, n->seed);
    return 1;
}

static void on_handshake(nx_net *n, uint32_t ip, uint16_t port, const nxn_hdr *h)
{
    nxn_reject_p rp;
    nxn_challenge_p challenge;
    uint64_t person;
    if (ip != n->host_ip || port != n->host_port) {
        n->stats.drop_source++;
        return;
    }
    if (n->state != NX_NET_JOINING)
        return;
    if (h->type == NXN_T_CHALLENGE) {
        int refresh = n->phase == 2;
        if (refresh && n->now - n->challenged < NXN_REFRESH_MS)
            return;
        if (!nxn_dec_challenge(h, &challenge) || memcmp(challenge.nonce, n->nonce, 16) ||
            (refresh ? challenge.sid != n->sid || memcmp(challenge.pub, n->host_pub, sizeof n->host_pub)
                     : !share(n, challenge.pub, n->pub, n->shared))) {
            n->stats.drop_decode++;
            return;
        }
        memcpy(n->host_pub, challenge.pub, sizeof n->host_pub);
        if (n->proven) {
            uint8_t text[80];
            seat_text(n->host_pub, n->nonce, challenge.cookie, text);
            nxo_sign(n->secret, text, sizeof text, n->signature);
        }
        n->sid = challenge.sid;
        memcpy(n->cookie, challenge.cookie, 16);
        if (!refresh && !nxn_hidden(ip))
            acquire_ticket(n, challenge.host_id);
        n->phase = 2;
        if (!refresh)
            n->join_start = n->now;
        n->challenged = n->now;
        send_join(n);
        return;
    }
    if (h->type == NXN_T_REJECT) {
        if (!nxn_dec_reject(h, &rp) || (rp.code == NXN_REJ_VISIT && (n->request != 1 || n->phase != 2)) ||
            memcmp(rp.nonce, n->nonce, 16) || (n->phase == 2 && h->sid != n->sid)) {
            n->stats.drop_decode++;
            return;
        }
        n->host_code = rp.code;
        n->unproven = !n->proven && !n->ticket_owner && nxn_line_about(n, ip, port, &person) != NX_NET_STEAM;
        n->host_order = rp.code == NXN_REJ_MODS ? h->ack : 0;
        n->nhost_detail = rp.detail_len - (size_t)n->host_order;
        memcpy(n->host_detail, rp.detail, rp.detail_len);
        if (rp.code == NXN_REJ_VISIT) {
            uint8_t data[24];
            memcpy(data, rp.detail, 8);
            memcpy(data + 8, n->nonce, 16);
            nxn_hdr cancel = {.type = NXN_T_JOIN, .sid = n->sid, .ack = VISIT_CANCEL, .payload = data, .len = sizeof data};
            n->cancel_len = nxn_build(n->key, &cancel, n->cancel);
        }
        end_session(n, rej_str[rp.code], -1);
        return;
    }
    if (n->phase != 2 || h->sid != n->sid || !on_welcome(n, h))
        n->stats.drop_decode++;
}

static int apply_sys(nx_net *n, const nxn_record *rec, int current_epoch)
{
    nxn_sys_p sp;
    nxn_peer *p;
    if (!nxn_dec_sys(rec->msg, rec->body, rec->len, &sp))
        return 0;
    if (sp.sub == NXN_SYS_MAP) {
        if (!current_epoch)
            return 1;
        if (!n->cb.map_allowed || !n->cb.map_allowed(n->cb.user, sp.map)) {
            nxn_kick(n, &n->peers[0], NXN_BYE_MAP);
            return 1;
        }
        if (n->leave_pending)
            return 1;
        n->epoch = sp.epoch;
        n->seed = sp.seed;
        memcpy(n->map, sp.map, sizeof n->map);
        nxn_sync_reset(n, 0);
        if (n->cb.map_change)
            n->cb.map_change(n->cb.user, n->map, sp.epoch, sp.seed);
        return 1;
    }
    p = &n->peers[sp.id - 1];
    if (sp.sub == NXN_SYS_PROOF) {
        if (sp.id != n->self_id && p->used &&
            prove(n, sp.id == NX_NET_HOST_ID ? 1 : 2, n->host_pub, sp.seat, p->account, p->name)) {
            p->known = 1;
            nxn_refresh_roster(n);
        }
        return 1;
    }
    if (sp.id == n->self_id)
        return 0;
    if (sp.sub == NXN_SYS_JOIN) {
        if (p->used)
            return 1;
        p->used = 1;
        p->id = sp.id;
        memcpy(p->name, sp.name, sizeof p->name);
        nxn_refresh_roster(n);
        if (n->cb.peer_join)
            n->cb.peer_join(n->cb.user, sp.id, p->name);
        return 1;
    }
    if (!p->used)
        return 1;
    peer_reset(n, p);
    nxn_refresh_roster(n);
    if (n->cb.peer_leave)
        n->cb.peer_leave(n->cb.user, sp.id, bye_str[sp.code]);
    return 1;
}

static int alive(const nx_net *n, const nxn_peer *p)
{
    return p->used && !p->kick_pending && n->state != NX_NET_NONE && !n->leave_pending;
}

static int bodies_valid(const nx_net *n, const nxn_data_p *data, uint8_t epoch)
{
    nxn_rd r;
    nxn_record rec;
    nxn_rd_init(&r, data->body, data->len);
    while (r.i < r.n) {
        if (!nxn_next_record(&r, &rec))
            return 0;
        switch (rec.kind) {
        case NXN_R_MSG:
        case NXN_R_RPC: {
            const nxn_msg *m = &n->mods[rec.mod].msgs[rec.msg];
            nx_net_value values[NX_NET_FIELDS_MAX];
            if (data->reliable != (m->reliable || m->rpc) || !nxn_decode_msg(m, rec.body, rec.len, values))
                return 0;
            break;
        }
        case NXN_R_SNAP: {
            nxn_snap_p snap;
            if (!nxn_dec_snap(rec.body, rec.len, &snap))
                return 0;
            break;
        }
        case NXN_R_DELTA: {
            nxn_delta_p delta;
            if (!nxn_dec_delta(rec.body, rec.len, &delta))
                return 0;
            break;
        }
        case NXN_R_VAR: {
            nxn_var_p var;
            if (!data->reliable || !nxn_dec_var(rec.body, rec.len, &var))
                return 0;
            break;
        }
        case NXN_R_SYS: {
            nxn_sys_p sys;
            if (!nxn_dec_sys(rec.msg, rec.body, rec.len, &sys) ||
                (sys.sub == NXN_SYS_MAP && (!data->reliable || sys.epoch != (uint8_t)(epoch + 1))))
                return 0;
            break;
        }
        default:
            return 0;
        }
    }
    return 1;
}

static int script_ready(const nx_net *n, const nxn_record *rec)
{
    if (n->cb.ready && rec->kind == NXN_R_SYS && rec->msg != NXN_SYS_MAP) {
        int mod = 0;
        while (mod < n->nmods && n->cb.ready(n->cb.user, mod))
            mod++;
        return mod == n->nmods;
    }
    return !n->cb.ready || (rec->kind != NXN_R_MSG && rec->kind != NXN_R_RPC && rec->kind != NXN_R_VAR) ||
           n->cb.ready(n->cb.user, rec->mod);
}

static void deliver(nx_net *n, nxn_peer *p, const uint8_t *buf, size_t len, uint8_t epoch)
{
    nxn_rd r;
    nxn_record rec;
    nx_net_value vals[NX_NET_FIELDS_MAX];
    nxn_rd_init(&r, buf, len);
    while (r.i < r.n && alive(n, p)) {
        size_t at = r.i;
        if (!nxn_next_record(&r, &rec) || !nxn_record_ok(n->mods, n->nmods, n->is_host, &rec))
            return;
        if (!script_ready(n, &rec)) {
            p->rest_epoch = epoch;
            p->rest_len = (uint16_t)(len - at);
            memmove(p->rest, buf + at, p->rest_len);
            return;
        }
        if (rec.kind == NXN_R_MSG || rec.kind == NXN_R_RPC) {
            const nxn_msg *m = &n->mods[rec.mod].msgs[rec.msg];
            if (!nxn_decode_msg(m, rec.body, rec.len, vals))
                bad_message(n, p);
            else if (n->cb.message)
                n->cb.message(n->cb.user, rec.mod, rec.msg, p->id, vals, m->nfields);
        } else if (rec.kind == NXN_R_SYS) {
            if (!apply_sys(n, &rec, epoch == n->epoch))
                bad_message(n, p);
        } else if (nxn_sync_record(n, &rec, epoch == n->epoch) < 0) {
            bad_message(n, p);
        }
    }
}

static void deliver_held(nx_net *n, nxn_peer *p)
{
    while (alive(n, p) && !p->rest_len) {
        nxn_held *e = &p->held[p->rel_expect % NXN_REL_WINDOW];
        if (!e->used || e->rseq != p->rel_expect)
            return;
        e->used = 0;
        p->rel_expect = (uint16_t)(p->rel_expect + 1);
        deliver(n, p, e->buf, e->len, e->epoch);
    }
}

static unsigned resume(nx_net *n)
{
    unsigned resting = 0, first = n->rest_turn++;
    unsigned count = n->is_host ? NX_NET_PEERS_MAX : 1;
    for (unsigned k = 0; k < count; k++) {
        nxn_peer *p = &n->peers[(first + k) % count];
        uint16_t len = p->rest_len;
        if (!len || !alive(n, p))
            continue;
        p->rest_len = 0;
        p->last_rx = n->now;
        deliver(n, p, p->rest, len, p->rest_epoch);
        deliver_held(n, p);
        if (p->rest_len)
            resting |= 1u << (p - n->peers);
    }
    return resting;
}

static int parse_linked(const nx_net *n, const nxn_peer *p, const uint8_t *buf, size_t len, nxn_hdr *h, uint32_t *turn)
{
    uint8_t key[NX_NET_KEY_LEN];
    int r;
    uint16_t seq = (uint16_t)(len < NXN_MIN ? p->replay.max : buf[8] | buf[9] << 8);
    int newer = nxn_win_newer(&p->replay, seq);
    *turn = p->rx_turn;
    if (newer && seq < p->replay.max)
        ++*turn;
    else if (!newer && seq > p->replay.max)
        --*turn;
    memcpy(key, p->rx_key, sizeof key);
    if (*turn != p->rx_turn)
        link_key(p, !n->is_host, *turn, key);
    r = nxn_parse(key, buf, len, h);
    if (r > 3) {
        link_key(p, !n->is_host, ++*turn, key);
        r = nxn_parse(key, buf, len, h);
    }
    return r;
}

static void receive_one(nx_net *n, uint32_t ip, uint16_t port, const uint8_t *buf, size_t len)
{
    nxn_hdr h;
    nxn_data_p dp;
    nxn_peer *p = NULL;
    int r, ok, current, dup = 0, has = 0, linked = len > 3 && buf[3] >= NXN_T_DATA;
    uint8_t key[NX_NET_KEY_LEN];
    uint32_t val = 0, turn = 0;
    uint16_t d = 0;
    uint64_t records = 0;
    n->stats.rx++;
    if (n->state == NX_NET_NONE || n->leave_pending)
        return;
    if (linked) {
        if (n->is_host)
            p = peer_by_addr(n, ip, port);
        else if (n->state == NX_NET_JOINED && ip == n->host_ip && port == n->host_port)
            p = &n->peers[0];
        if (!p || p->kick_pending) {
            n->stats.drop_source++;
            return;
        }
        if (p->rest_len) {
            n->stats.drop_rate++;
            return;
        }
    }
    memcpy(key, n->key, sizeof key);
    if (n->phase == 2 && len > 3 && buf[3] == NXN_T_WELCOME)
        welcome_key(n->shared, key);
    r = linked ? parse_linked(n, p, buf, len, &h, &turn) : nxn_parse(key, buf, len, &h);
    if (r) {
        if (r == 1)
            n->stats.drop_size++;
        else if (r == 2)
            n->stats.drop_header++;
        else if (r == 3)
            n->stats.drop_length++;
        else
            n->stats.drop_tag++;
        return;
    }
    if (h.type == NXN_T_HELLO || h.type == NXN_T_JOIN) {
        if (n->state == NX_NET_HOSTING) {
            if (h.type == NXN_T_HELLO)
                on_hello(n, ip, port, &h, len);
            else
                on_join(n, ip, port, &h);
        }
        return;
    }
    if (!linked) {
        if (!n->is_host)
            on_handshake(n, ip, port, &h);
        return;
    }
    if (h.sid != n->sid) {
        n->stats.drop_session++;
        bad_packet(n, p);
        return;
    }
    current = h.epoch == n->epoch || h.epoch == (uint8_t)(n->epoch - 1);
    if (n->is_host && (uint8_t)(n->epoch - h.epoch) >= 128) {
        n->stats.drop_session++;
        return;
    }
    if (!nxn_win_ok(&p->replay, h.seq, NXN_REPLAY) ||
        (h.type == NXN_T_DATA && !(h.flags & 1u) && !nxn_win_newer(&p->replay, h.seq))) {
        n->stats.drop_replay++;
        return;
    }
    if (turn != p->rx_turn && nxn_win_newer(&p->replay, h.seq)) {
        p->rx_turn = turn;
        link_key(p, !n->is_host, turn, p->rx_key);
    }
    nxn_win_mark(&p->replay, h.seq);
    memset(&dp, 0, sizeof dp);
    if (h.type == NXN_T_DATA)
        ok = nxn_dec_data(n->mods, n->nmods, n->is_host, &h, &dp);
    else
        ok = nxn_dec_ctl(&h, &has, &val);
    if (!ok) {
        n->stats.drop_decode++;
        bad_packet(n, p);
        return;
    }
    if (dp.reliable) {
        d = (uint16_t)(dp.rseq - p->rel_expect);
        if (d >= NXN_REL_WINDOW && d < 0x8000u) {
            n->stats.drop_decode++;
            bad_packet(n, p);
            return;
        }
        dup = d >= 0x8000u || (d > 0 && p->held[dp.rseq % NXN_REL_WINDOW].used &&
                               p->held[dp.rseq % NXN_REL_WINDOW].rseq == dp.rseq);
    }
    if (h.type == NXN_T_DATA && !dup)
        records = (uint64_t)dp.records;
    if (!nxn_bucket_has(&p->in_m, records, n->now) || !nxn_bucket_has(&p->in_b, len, n->now)) {
        excess(n, p);
        return;
    }
    nxn_bucket_take(&p->in_m, records);
    nxn_bucket_take(&p->in_b, len);
    if (h.type == NXN_T_DATA && !bodies_valid(n, &dp, h.epoch)) {
        bad_message(n, p);
        return;
    }
    p->last_rx = n->now;
    p->confirmed = 1;
    on_acks(n, p, h.ack, h.ack_bits);
    switch (h.type) {
    case NXN_T_DATA:
        nxn_win_mark(&p->acked, h.seq);
        if (!dp.reliable) {
            if (current)
                deliver(n, p, dp.body, dp.len, h.epoch);
            else
                n->stats.drop_session++;
            return;
        }
        p->ack_due = 1;
        if (dup)
            return;
        if (d == 0) {
            p->rel_expect = (uint16_t)(p->rel_expect + 1);
            deliver(n, p, dp.body, dp.len, h.epoch);
            deliver_held(n, p);
        } else {
            nxn_held *e = &p->held[dp.rseq % NXN_REL_WINDOW];
            e->used = 1;
            e->rseq = dp.rseq;
            e->epoch = h.epoch;
            e->len = (uint16_t)dp.len;
            memcpy(e->buf, dp.body, dp.len);
        }
        return;
    case NXN_T_ACK:
        if (has && (uint32_t)n->now - val <= NXN_TIMEOUT_MS) {
            rtt_sample(p, (uint32_t)n->now - val);
            nxn_echo(n, p, val);
        }
        return;
    case NXN_T_PING:
        if (nxn_wire_room(n, p, NXN_MIN + 36, NX_NET_DGRAM_MAX, 1))
            send_pkt(n, p, NXN_T_ACK, 0, n->epoch, h.payload, 4);
        return;
    default:
        p->kick_quiet = 1;
        if (n->is_host)
            nxn_kick(n, p, val == NXN_BYE_MAP ? NXN_BYE_MAP : NXN_BYE_LEFT);
        else
            nxn_kick(n, p, val == NXN_BYE_LEFT ? NXN_BYE_HOST_LEFT : (int)val);
        return;
    }
}

void nxn_receive(nx_net *n, uint32_t ip, uint16_t port, const uint8_t *buf, size_t len)
{
    int outer = !n->in_poll;
    n->in_poll = 1;
    receive_one(n, ip, port, buf, len);
    if (outer) {
        run_deferred(n);
        n->in_poll = 0;
    }
}

static void drop_peer(nx_net *n, nxn_peer *p, int code)
{
    uint8_t c = (uint8_t)code, body[2];
    int id = p->id;
    if (!n->is_host) {
        end_session(n, p->kick_quiet           ? bye_str[code]
                       : code == NXN_BYE_FLOOD ? "host_flood"
                       : code == NXN_BYE_BAD   ? "host_bad_packets"
                                               : bye_str[code],
                    p->kick_quiet ? -1 : code);
        return;
    }
    if (!p->kick_quiet) {
        nxn_bye *b = &n->byes[n->nbyes++ % NXN_BYES];
        b->ip = p->ip;
        b->port = p->port;
        b->len = (uint8_t)make_pkt(n, p, NXN_T_BYE, 0, n->epoch, &c, 1, b->packet);
        b->left = NXN_BYE_REPEATS;
        b->at = n->now + NXN_BYE_GAP_MS;
        raw_send(n, b->ip, b->port, b->packet, b->len);
    }
    if (code == NXN_BYE_ELSEWHERE)
        code = c = NXN_BYE_TIMEOUT;
    if (code == NXN_BYE_KICKED || code == NXN_BYE_FLOOD || code == NXN_BYE_BAD) {
        if (!p->skip_ban)
            nxn_ban_peer(n, p, bye_str[code]);
        if (code == NXN_BYE_FLOOD)
            nxn_line_flood(n, p);
        n->stats.kicks++;
    }
    peer_reset(n, p);
    nxn_refresh_roster(n);
    if (n->cb.peer_leave)
        n->cb.peer_leave(n->cb.user, id, bye_str[code]);
    if (n->state != NX_NET_HOSTING)
        return;
    body[0] = (uint8_t)id;
    body[1] = code == NXN_BYE_MAP ? NXN_BYE_LEFT : c;
    nxn_queue_all(n, NXN_R_SYS, 0, NXN_SYS_LEAVE, body, 2, NXN_Q_REL | NXN_Q_FORCE);
}

static void end_session(nx_net *n, const char *reason, int bye)
{
    int i;
    uint8_t c = (uint8_t)bye;
    if (n->state == NX_NET_NONE)
        return;
    if (bye >= 0)
        for (i = 0; i < NX_NET_PEERS_MAX; i++)
            if (n->peers[i].used && n->peers[i].linked) {
                uint8_t buf[NX_NET_DGRAM_MAX];
                size_t len = make_pkt(n, &n->peers[i], NXN_T_BYE, 0, n->epoch, &c, 1, buf);
                for (int k = 0; k < 3; k++)
                    raw_send(n, n->peers[i].ip, n->peers[i].port, buf, len);
            }
    if (!n->cancel_len)
        close_socket(n);
    nxn_steam_unlisten(n);
    for (i = 0; i < NXN_PENDING_MAX; i++)
        if (n->pending[i].steam_id)
            n->steam.end(n->steam.user, n->pending[i].steam_id);
    memset(n->pending, 0, sizeof n->pending);
    cancel_ticket(n);
    for (i = 0; i < NX_NET_PEERS_MAX; i++)
        peer_reset(n, &n->peers[i]);
    n->state = NX_NET_NONE;
    n->is_host = 0;
    n->self_id = 0;
    n->phase = 0;
    n->leave_pending = 0;
    n->sid = 0;
    n->epoch = 0;
    n->map[0] = 0;
    n->signed_only = 0;
    memset(n->key, 0, sizeof n->key);
    memset(n->cookie_key, 0, sizeof n->cookie_key);
    memset(n->hello, 0, sizeof n->hello);
    memset(n->told, 0, sizeof n->told);
    memset(n->told_due, 0, sizeof n->told_due);
    memset(n->bans, 0, sizeof n->bans);
    memset(n->retained, 0, n->retained_size);
    n->retained_size = 0;
    n->nbans = 0;
    nxn_sync_reset(n, 1);
    if (n->cb.session_end)
        n->cb.session_end(n->cb.user, reason);
}

static void leave_now(nx_net *n)
{
    end_session(n, "left", n->is_host ? NXN_BYE_HOST_LEFT : NXN_BYE_LEFT);
}

static void run_deferred(nx_net *n)
{
    int i, again = 1;
    uint8_t was = n->in_poll;
    n->in_poll = 1;
    while (again && n->state != NX_NET_NONE) {
        again = 0;
        for (i = 0; i < NX_NET_PEERS_MAX && n->state != NX_NET_NONE; i++) {
            nxn_peer *p = &n->peers[i];
            if (p->used && p->kick_pending) {
                drop_peer(n, p, p->kick_reason);
                again = 1;
            }
        }
        if (n->leave_pending && n->state != NX_NET_NONE) {
            leave_now(n);
            again = 1;
        }
    }
    n->leave_pending = 0;
    n->in_poll = was;
}

static void timers(nx_net *n)
{
    int i;
    uint8_t ping[4];
    if (n->state == NX_NET_JOINING) {
        uint64_t timeout = n->phase == 2 ? NXN_JOIN_WAIT_MS : NXN_TIMEOUT_MS;
        int patient = n->prepared && n->phase == 1 && n->now - n->join_start < NXN_PATIENCE_MS;
        if (n->now - (patient ? n->open_at : n->join_start) >= timeout) {
            end_session(n, "timeout", -1);
            return;
        }
        unsigned retry = NXN_RETRY_MS;
        if (n->now - n->join_start > 1000)
            retry += n->nonce[(n->join_tx / NXN_RETRY_MS) % sizeof n->nonce];
        if (n->now - n->join_tx >= retry) {
            if (n->phase == 1 || n->now - n->challenged >= NXN_REFRESH_MS)
                send_hello(n);
            else
                send_join(n);
        }
        return;
    }
    repeat_byes(n);
    nxn_review_upload(n);
    for (i = 0; i < NX_NET_PEERS_MAX; i++) {
        nxn_peer *p = &n->peers[i];
        if (!p->used || !p->linked || p->kick_pending)
            continue;
        if (n->now - p->last_rx >= NXN_SILENCE_MS) {
            nxn_kick(n, p, NXN_BYE_TIMEOUT);
            continue;
        }
        for (uint16_t rs = p->rel_base; rs != p->rel_next && (uint16_t)(rs - p->rel_base) < NXN_REL_WINDOW; ++rs) {
            nxn_out *o = &p->out[rs % NXN_OUT_RING];
            uint64_t sz = (uint64_t)o->len + NXN_HDR + NXN_TAG;
            if (o->state != NXN_OUT_SENT)
                continue;
            if (n->now - o->first_ms >= NXN_SILENCE_MS) {
                nxn_kick(n, p, NXN_BYE_TIMEOUT);
                break;
            }
            if (n->now - o->last_ms >= rto(p) && nxn_bucket_has(&p->out_b, sz, n->now) && send_rel(n, p, o))
                nxn_bucket_take(&p->out_b, sz);
        }
        if (!p->kick_pending && n->now - p->last_ping >= NXN_PING_MS && nxn_wire_room(n, p, NXN_MIN + 36, 0, 1)) {
            ping[0] = (uint8_t)n->now;
            ping[1] = (uint8_t)(n->now >> 8);
            ping[2] = (uint8_t)(n->now >> 16);
            ping[3] = (uint8_t)(n->now >> 24);
            send_pkt(n, p, NXN_T_PING, 0, n->epoch, ping, 4);
            p->last_ping = n->now;
            p->pings[n->now / NXN_PING_MS % NXN_PINGS] = n->now;
        }
    }
}

nx_net *nx_net_create(const nx_net_config *cfg)
{
    nx_net *n;
    int i, mp;
    if (!cfg || cfg->nmods < 0 || cfg->nmods > NX_NET_MODS_MAX || (cfg->nmods && !cfg->mod_ids))
        return NULL;
    mp = cfg->max_peers ? cfg->max_peers : NX_NET_PEERS_DEFAULT;
    if (mp < 2 || mp > NX_NET_PEERS_MAX)
        return NULL;
    n = (nx_net *)calloc(1, sizeof *n);
    if (!n)
        return NULL;
    n->lock = nxn_lock_new();
    if (!n->lock) {
        free(n);
        return NULL;
    }
    n->max_peers = mp;
    n->read_us = NXN_READ_US;
    n->nmods = cfg->nmods;
    n->cb = cfg->cb;
    const char *path = cfg->bans_path ? cfg->bans_path : NX_NET_BANS_PATH;
    size_t path_len = strlen(path);
    if (path_len > SIZE_MAX - sizeof ".tmp-XXXXXXXX")
        goto fail;
    n->bans_path = malloc(path_len + 1);
    if (!n->bans_path)
        goto fail;
    memcpy(n->bans_path, path, path_len + 1);
    nxn_prepare_rows(n, cfg->about, cfg->nabout);
    memcpy(n->version, cfg->version, sizeof n->version);
    uint8_t plain[NX_NET_MODS_MAX];
    int own = cfg->nmods;
    while (own && cfg->mod_ids[own - 1] && cfg->mod_ids[own - 1][0] == '_')
        own--;
    for (i = 0; i < own; i++)
        plain[i] = (uint8_t)i;
    nx_net_order_set(n, plain, own, (const uint8_t[NX_NET_TAG_LEN]){0});
    memcpy(n->build, cfg->game_build, NX_NET_HASH_LEN);
    memcpy(n->modset, cfg->mod_set_hash, NX_NET_HASH_LEN);
    n->mods = (nxn_mod *)calloc(cfg->nmods ? (size_t)cfg->nmods : 1, sizeof *n->mods);
    n->peers = (nxn_peer *)calloc(NX_NET_PEERS_MAX, sizeof *n->peers);
    n->ents = (nxn_ent *)calloc(NX_NET_ENTITIES_MAX + 1, sizeof *n->ents);
    if (!n->mods || !n->peers || !n->ents)
        goto fail;
    for (i = 0; i < NX_NET_PEERS_MAX; i++) {
        n->peers[i].mod_m = (nxn_bucket *)calloc(cfg->nmods ? (size_t)cfg->nmods : 1, sizeof(nxn_bucket));
        n->peers[i].mod_b = (nxn_bucket *)calloc(cfg->nmods ? (size_t)cfg->nmods : 1, sizeof(nxn_bucket));
        if (!n->peers[i].mod_m || !n->peers[i].mod_b)
            goto fail;
    }
    for (i = 0; i < cfg->nmods; i++) {
        size_t l = bounded_len(cfg->mod_ids[i], NX_NET_NAME_MAX);
        if (l == 0 || l > NX_NET_NAME_MAX)
            goto fail;
        memcpy(n->mods[i].id, cfg->mod_ids[i], l);
        n->mods[i].net = cfg->mod_net ? cfg->mod_net[i] : 0;
        if (n->mods[i].net) {
            n->mods[i].msgs = (nxn_msg *)calloc(nxn_message_limit(&n->mods[i]), sizeof(nxn_msg));
            n->mods[i].vars = (nxn_var *)calloc(NX_NET_VARS_PER_MOD, sizeof(nxn_var));
            if (!n->mods[i].msgs || !n->mods[i].vars)
                goto fail;
        }
    }
    return n;
fail:
    nx_net_destroy(n);
    return NULL;
}

void nx_net_destroy(nx_net *n)
{
    int i;
    if (!n)
        return;
    memset(&n->cb, 0, sizeof n->cb);
    if (n->peers && n->mods && n->ents) {
        n->in_poll = 0;
        end_session(n, "left", n->is_host ? NXN_BYE_HOST_LEFT : NXN_BYE_LEFT);
    }
    close_socket(n);
    nxn_lines_wait(n);
    if (n->mods)
        for (i = 0; i < n->nmods; i++) {
            free(n->mods[i].msgs);
            free(n->mods[i].vars);
        }
    if (n->peers)
        for (i = 0; i < NX_NET_PEERS_MAX; i++) {
            free(n->peers[i].mod_m);
            free(n->peers[i].mod_b);
        }
    free(n->mods);
    free(n->peers);
    free(n->ents);
    free(n->bans_path);
    nxn_lock_free(n->lock);
    free(n);
}

static int session_begin(nx_net *n, uint32_t bind_ip, uint16_t port, const char *name, uint64_t now)
{
    size_t nl = bounded_len(name, 255);
    if (n->cancel_len)
        close_socket(n);
    if (!n->frozen) {
        n->frozen = 1;
        nxn_schema_compute(n);
    }
    if (now > n->now)
        n->now = now;
    nxn_sanitize_name((const uint8_t *)(name ? name : ""), nl, n->self_name);
    n->members = n->guests = n->next_send = 0;
    n->speed = 100;
    n->limited_until = n->review = n->sample_at = 0;
    n->upload = n->replies = (nxn_bucket){0};
    if (!n->prepared && (rnd(n, n->secret, sizeof n->secret) || !nxo_public(n->secret, n->pub)))
        return NX_NET_E_SOCKET;
    if (!n->prepared && !n->tap_only && nxn_sock_open(&n->sock, bind_ip, port))
        return NX_NET_E_SOCKET;
    if (!n->steam.user)
        nxn_steam_resolve(&n->steam);
    return NX_NET_OK;
}

static int start_reader(nx_net *n, int strangers, const uint8_t *way_key)
{
    if (n->tap_only || n->prepared)
        return 0;
    n->opens = 0;
    n->reader = nxn_reader_start(&n->sock, strangers, n->hello_salt, way_key, n->direct);
    return !n->reader;
}

int nx_net_prepare(nx_net *n, uint32_t bind_ip, uint16_t port, const uint8_t key[NX_NET_KEY_LEN],
                   const uint8_t *nonce, uint64_t now)
{
    if (!n || n->state != NX_NET_NONE || n->in_poll)
        return NX_NET_E_STATE;
    if (!key)
        return NX_NET_E_ARG;
    if (n->cancel_len)
        close_socket(n);
    if (n->prepared && memcmp(n->key, key, sizeof n->key))
        return NX_NET_E_STATE;
    if (!n->prepared) {
        int r = session_begin(n, bind_ip, port, "", now);
        if (r)
            return r;
        if (rnd(n, &n->hello_salt, sizeof n->hello_salt) || start_reader(n, !nonce, key)) {
            close_socket(n);
            return NX_NET_E_SOCKET;
        }
    }
    memcpy(n->key, key, sizeof n->key);
    if (nonce)
        memcpy(n->nonce, nonce, sizeof n->nonce);
    nxn_lock_take(n->lock);
    n->prepared = 1;
    nxn_lock_drop(n->lock);
    return NX_NET_OK;
}

int nx_net_send_small(nx_net *n, uint32_t ip, uint16_t port, const void *data, size_t len)
{
    int sent = 0;
    nxn_lock_take(n->lock);
    if (n->prepared && n->reader && len && len <= NXN_SMALL_SEND) {
        int question = !*(const uint8_t *)data;
        if (nxn_hidden(ip))
            sent = nxn_line_send(n, NX_STEAM_OPEN, ip, port, data, len);
        else {
            if (question)
                nxn_reader_asks(n->reader, ip, port);
            sent = (question || (ip && n->direct)) && !nxn_relay_send(n, ip, port, data, len);
        }
    }
    nxn_lock_drop(n->lock);
    return sent;
}

int nx_net_take_small(nx_net *n, nx_net_small *out)
{
    int found;
    nxn_lock_take(n->lock);
    found = n->prepared && n->reader && (nxn_reader_small(n->reader, out) || nxn_line_small(n, out));
    nxn_lock_drop(n->lock);
    return found;
}

void nx_net_public(const nx_net *n, uint8_t out[NX_NET_PUBLIC_LEN])
{
    memcpy(out, n->pub, sizeof n->pub);
}

void nx_net_proof_set(nx_net *n, const uint8_t *proof)
{
    n->proven = proof != NULL;
    if (proof)
        memcpy(n->proof, proof, sizeof n->proof);
    if (nx_net_self(n))
        nxn_refresh_roster(n);
}

void nx_net_signed_only(nx_net *n, int on)
{
    n->signed_only = on != 0;
}

void nx_net_set_limit(nx_net *n, int limit)
{
    if (n && n->state == NX_NET_NONE && limit >= 2 && limit <= NX_NET_PEERS_MAX)
        n->max_peers = limit;
}

int nx_net_limit(const nx_net *n)
{
    if (n && n->is_host)
        return n->max_peers;
    return n && n->host_code == NXN_REJ_FULL && n->nhost_detail == 1 ? n->host_detail[0] : 0;
}

int nx_net_host(nx_net *n, uint32_t bind_ip, uint16_t port, const char *name, const char *map, uint64_t now)
{
    size_t ml = bounded_len(map, NX_NET_MAP_MAX);
    int r;
    if (!n || n->state != NX_NET_NONE || n->in_poll)
        return NX_NET_E_STATE;
    if (!nxn_map_ok(map, ml))
        return NX_NET_E_ARG;
    r = session_begin(n, bind_ip, port, name, now);
    if (r)
        return r;
    if ((!n->prepared && rnd(n, n->key, sizeof n->key)) || rnd(n, n->cookie_key, sizeof n->cookie_key) ||
        rnd(n, &n->sid, sizeof n->sid) || rnd(n, &n->seed, sizeof n->seed) ||
        (!n->prepared && rnd(n, &n->hello_salt, sizeof n->hello_salt)) || start_reader(n, 1, NULL)) {
        close_socket(n);
        return NX_NET_E_SOCKET;
    }
    if (n->sid == 0)
        n->sid = 1;
    memcpy(n->map, map, ml);
    n->map[ml] = 0;
    n->epoch = 0;
    memset(n->hello, 0, sizeof n->hello);
    memset(n->spent, 0, sizeof n->spent);
    n->nspent = 0;
    n->nrefused = 0;
    memset(n->getting, 0, sizeof n->getting);
    n->host_code = 0;
    n->peers[0].used = 1;
    n->peers[0].id = NX_NET_HOST_ID;
    memcpy(n->peers[0].name, n->self_name, sizeof n->self_name);
    n->state = NX_NET_HOSTING;
    n->is_host = 1;
    n->self_id = NX_NET_HOST_ID;
    nxn_refresh_roster(n);
    nxn_steam_listen(n);
    n->in_poll = 1;
    nxn_bans_load(n);
    run_deferred(n);
    n->in_poll = 0;
    if (n->state == NX_NET_HOSTING) {
        nxn_sync_reset(n, 1);
        if (n->cb.session_start)
            n->cb.session_start(n->cb.user, 1);
    }
    return NX_NET_OK;
}

int nx_net_join(nx_net *n, uint32_t bind_ip, uint32_t host_ip, uint16_t host_port,
                const uint8_t key[NX_NET_KEY_LEN], const char *name, uint64_t now)
{
    int r;
    if (!n || n->state != NX_NET_NONE || n->in_poll)
        return NX_NET_E_STATE;
    if (!key || host_ip == 0 || host_port == 0 || (!nxn_hidden(host_ip) && !n->direct))
        return NX_NET_E_ARG;
    r = session_begin(n, bind_ip, 0, name, now);
    if (r)
        return r;
    if ((!n->prepared && rnd(n, n->nonce, sizeof n->nonce)) || start_reader(n, 0, NULL)) {
        close_socket(n);
        return NX_NET_E_SOCKET;
    }
    memcpy(n->key, key, NX_NET_KEY_LEN);
    n->host_ip = host_ip;
    n->host_port = host_port;
    nxn_reader_from(n->reader, 0, host_ip, host_port);
    n->sid = 0;
    n->epoch = 0;
    n->phase = 1;
    n->host_code = 0;
    n->join_start = n->open_at = n->now;
    n->state = NX_NET_JOINING;
    n->is_host = 0;
    nxn_steam_listen(n);
    nxn_sync_reset(n, 1);
    send_hello(n);
    return NX_NET_OK;
}

int nx_net_session_key(const nx_net *n, uint8_t key[NX_NET_KEY_LEN])
{
    if (!n || !key || n->state == NX_NET_NONE)
        return NX_NET_E_STATE;
    memcpy(key, n->key, NX_NET_KEY_LEN);
    return NX_NET_OK;
}

int nx_net_local_port(const nx_net *n)
{
    return n && n->sock.open ? nxn_sock_port(&n->sock) : 0;
}

void nx_net_leave(nx_net *n)
{
    if (!n)
        return;
    if (n->state == NX_NET_NONE) {
        if (n->prepared || n->cancel_len)
            close_socket(n);
        return;
    }
    if (n->in_poll) {
        n->leave_pending = 1;
        return;
    }
    leave_now(n);
}

int nx_net_lose(nx_net *n, unsigned quiet_ms)
{
    const nxn_peer *host = n && n->state == NX_NET_JOINED && !n->in_poll ? nxn_peer_by_id(n, NX_NET_HOST_ID) : NULL;
    if (!host || n->now - host->last_rx < quiet_ms)
        return 0;
    end_session(n, "timeout", -1);
    return 1;
}

static int remove_guest(nx_net *n, int peer, int ban)
{
    nxn_peer *p;
    if (!n || n->state != NX_NET_HOSTING || peer == NX_NET_HOST_ID)
        return 0;
    p = nxn_peer_by_id(n, peer);
    if (!p || !p->linked || p->kick_pending)
        return 0;
    p->skip_ban = (uint8_t)!ban;
    nxn_kick(n, p, NXN_BYE_KICKED);
    if (!n->in_poll)
        run_deferred(n);
    return 1;
}

int nx_net_kick(nx_net *n, int peer) { return remove_guest(n, peer, 1); }
int nx_net_dismiss(nx_net *n, int peer) { return remove_guest(n, peer, 0); }

static void read_mail(nx_net *n)
{
    uint64_t start = nxn_clock_us();
    uint32_t ip;
    uint16_t port;
    size_t len;
    unsigned resting = resume(n);
    if (!n->reader)
        return;
    nxn_lines_mail(n);
    uint32_t opens = nxn_reader_frame(n->reader, &n->stats);
    if (opens != n->opens)
        n->open_at = n->now;
    n->opens = opens;
    while (n->state != NX_NET_NONE && !n->leave_pending) {
        int box = nxn_reader_next(n->reader, resting, n->rx, &ip, &port, &len);
        if (!box)
            break;
        receive_one(n, ip, port, n->rx, len);
        if (box <= NX_NET_PEERS_MAX && n->peers[box - 1].rest_len)
            resting |= 1u << (box - 1);
        if (nxn_clock_us() - start >= n->read_us)
            break;
    }
}

void nx_net_poll(nx_net *n, uint64_t now)
{
    if (!n || n->in_poll)
        return;
    if (now > n->now)
        n->now = now;
    nxn_lines_frame(n);
    if (n->state == NX_NET_NONE)
        return;
    n->in_poll = 1;
    if (n->callback.session)
        n->steam.run_callbacks();
    if (n->is_host)
        finish_validations(n);
    read_mail(n);
    if (n->state != NX_NET_NONE && !n->leave_pending)
        timers(n);
    run_deferred(n);
    n->in_poll = 0;
    nx_net_flush(n);
}

void nx_net_flush(nx_net *n)
{
    int i;
    if (!n || n->in_poll || (n->state != NX_NET_HOSTING && n->state != NX_NET_JOINED))
        return;
    nxn_sync_flush(n);
    if (!n->is_host) {
        if (!n->peers[0].kick_pending)
            flush_peer(n, &n->peers[0]);
        return;
    }
    unsigned first = n->guests > 3 ? n->next_send++ % NX_NET_PEERS_MAX : 0;
    for (i = 0; i < NX_NET_PEERS_MAX; i++) {
        nxn_peer *p = &n->peers[(first + (unsigned)i) % NX_NET_PEERS_MAX];
        if (p->used && p->linked && !p->kick_pending)
            flush_peer(n, p);
    }
}

nx_net_state nx_net_state_get(const nx_net *n)
{
    return n ? n->state : NX_NET_NONE;
}

int nx_net_is_host(const nx_net *n)
{
    return n && n->state == NX_NET_HOSTING;
}

int nx_net_met(const nx_net *n, const uint8_t nonce[16])
{
    for (unsigned i = 0; n && n->is_host && i < NXN_SPENT && i < n->nspent; i++)
        if (!memcmp(n->spent[i], nonce, 16))
            return 1;
    for (unsigned i = 0; n && n->is_host && i < NXN_REFUSED && i < n->nrefused; i++)
        if (!memcmp(n->refused[i], nonce, 16))
            return 1;
    return 0;
}

int nx_net_self(const nx_net *n)
{
    return n && (n->state == NX_NET_HOSTING || n->state == NX_NET_JOINED) ? n->self_id : 0;
}

static int numbered(const nx_net *n, const nxn_peer *p)
{
    for (int i = 0; p->known && i < NX_NET_PEERS_MAX; i++) {
        const nxn_peer *q = &n->peers[i];
        if (q->used && (q->known || (q->id == n->self_id && n->proven)) && nx_net_alike(q->name, p->name) &&
            memcmp(q->account, p->account, sizeof q->account))
            return 1;
    }
    return p->known && nxn_like_number(p->name);
}

void nxn_refresh_roster(nx_net *n)
{
    unsigned members = 0;
    n->numbered = n->guests = 0;
    for (int i = 0; i < NX_NET_PEERS_MAX; ++i) {
        const nxn_peer *p = &n->peers[i];
        if (!p->used)
            continue;
        n->guests += p->id != NX_NET_HOST_ID;
        members |= 1u << p->id;
        if (numbered(n, p))
            n->numbered |= 1u << p->id;
    }
    if (members != n->members)
        nxn_resize_upload(n);
    n->members = members;
}

unsigned nx_net_members(const nx_net *n)
{
    return nx_net_self(n) ? n->members : 0;
}

int nx_net_ping(const nx_net *n, int id)
{
    if (id < 1 || id > NX_NET_PEERS_MAX || !(nx_net_members(n) & (1u << id)))
        return 0;
    const nxn_peer *p = &n->peers[id - 1];
    return p->linked ? (int)p->srtt : 0;
}

void nxn_number_name(char out[NX_NET_PEER_NAME_MAX + 1], const uint8_t *account, const char *name)
{
    snprintf(out, NX_NET_PEER_NAME_MAX + 1, "%02X%02X %.*s", account[0], account[1],
             NX_NET_PEER_NAME_MAX - NX_NET_NUMBER_LEN, name);
}

int nxn_like_number(const char *name)
{
    return strspn(name, "0123456789ABCDEFOIl") >= 4 && name[4] == ' ';
}

int nx_net_shown_name(char out[NX_NET_PEER_NAME_MAX + 1], const uint8_t *account, const char *name)
{
    int like = nxn_like_number(name);
    if (like)
        nxn_number_name(out, account, name);
    else
        snprintf(out, NX_NET_PEER_NAME_MAX + 1, "%s", name);
    return like;
}

int nx_net_peers(const nx_net *n, nx_net_peer *out, int max)
{
    int i, c = 0;
    if (!n || !out || (n->state != NX_NET_HOSTING && n->state != NX_NET_JOINED))
        return 0;
    for (i = 0; i < NX_NET_PEERS_MAX && c < max; i++) {
        const nxn_peer *p = &n->peers[i];
        if (!p->used)
            continue;
        out[c].id = p->id;
        memcpy(out[c].name, p->name, sizeof out[c].name);
        memcpy(out[c].original, p->name, sizeof out[c].original);
        out[c].ping = p->linked ? (int)p->srtt : 0;
        out[c].known = p->known || (p->id == n->self_id && n->proven);
        memcpy(out[c].account, p->account, sizeof out[c].account);
        out[c].person = p->person ? p->person : p->steam_id;
        out[c].numbered = !!(n->numbered & (1u << p->id));
        if (out[c].numbered)
            nxn_number_name(out[c].name, p->account, p->name);
        c++;
    }
    return c;
}

void nx_net_stats_get(const nx_net *n, nx_net_stats *out)
{
    if (n && out)
        *out = n->stats;
}

int nx_net_send(nx_net *n, int mod, int to, int msg, const nx_net_value *vals, int nvals)
{
    uint8_t body[NX_NET_MSG_MAX];
    size_t blen;
    const nxn_msg *m;
    int kind, flags;
    if (!n || (n->state != NX_NET_HOSTING && n->state != NX_NET_JOINED))
        return 0;
    if (mod < 0 || mod >= n->nmods || !n->mods[mod].net || msg < 0 || msg >= n->mods[mod].nmsgs)
        return 0;
    m = &n->mods[mod].msgs[msg];
    if (!nxn_encode_msg(m, vals, nvals, body, sizeof body, &blen))
        return 0;
    kind = m->rpc ? NXN_R_RPC : NXN_R_MSG;
    flags = NXN_Q_MODB | (m->reliable || m->rpc ? NXN_Q_REL : 0);
    if (!n->is_host)
        return to == NX_NET_HOST_ID && nxn_queue(n, &n->peers[0], kind, mod, msg, body, blen, flags);
    if (m->rpc)
        return 0;
    if (to == NX_NET_TO_ALL)
        return nxn_queue_all(n, kind, mod, msg, body, blen, flags);
    if (to == NX_NET_HOST_ID)
        return 0;
    return nxn_queue(n, nxn_peer_by_id(n, to), kind, mod, msg, body, blen, flags);
}

int nx_net_spare(nx_net *n, int mod, int to, unsigned percent)
{
    nxn_peer *p = n ? nxn_peer_by_id(n, to) : NULL;
    return p && mod >= 0 && mod < n->nmods &&
           nxn_bucket_has(&p->mod_m[mod], (uint64_t)p->mod_m[mod].rate * percent / 100, n->now) &&
           nxn_bucket_has(&p->mod_b[mod], (uint64_t)p->mod_b[mod].rate * percent / 100, n->now);
}

int nx_net_map_change(nx_net *n, const char *map, uint64_t seed)
{
    uint8_t body[11 + NX_NET_MAP_MAX];
    size_t ml = bounded_len(map, NX_NET_MAP_MAX);
    int i;
    if (!n || n->state != NX_NET_HOSTING || !nxn_map_ok(map, ml))
        return 0;
    body[0] = (uint8_t)(n->epoch + 1);
    for (i = 0; i < 8; i++)
        body[1 + i] = (uint8_t)(seed >> (8 * i));
    body[9] = (uint8_t)ml;
    memcpy(body + 10, map, ml);
    for (i = 0; i < NX_NET_PEERS_MAX; i++)
        if (n->peers[i].linked) {
            flush_unrel(n, &n->peers[i]);
            rel_close(&n->peers[i]);
        }
    nxn_queue_all(n, NXN_R_SYS, 0, NXN_SYS_MAP, body, 10 + ml, NXN_Q_REL | NXN_Q_FORCE);
    for (i = 0; i < NX_NET_PEERS_MAX; i++)
        if (n->peers[i].linked)
            rel_close(&n->peers[i]);
    n->epoch = (uint8_t)(n->epoch + 1);
    n->seed = seed;
    memcpy(n->map, map, ml);
    n->map[ml] = 0;
    nxn_sync_reset(n, 0);
    if (!n->in_poll)
        run_deferred(n);
    return 1;
}

void nxn_set_tap(nx_net *n, nxn_tap_fn fn, void *user, int tap_only)
{
    n->tap = fn;
    n->tap_user = user;
    n->tap_only = tap_only;
}

void nxn_set_rand(nx_net *n, nxn_rand_fn fn, void *user)
{
    n->rand_fn = fn;
    n->rand_user = user;
}
