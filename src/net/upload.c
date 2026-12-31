#include "net_int.h"

enum { HOST_RATE = 468000, REPLY_RATE = 12000, GUEST_RATE = 19500, GAME_RATE = 360000 };

static void resize(nxn_bucket *b, unsigned rate, uint64_t now)
{
    if (!b->rate)
        nxn_bucket_init(b, rate, now);
    else {
        nxn_bucket_has(b, 0, now);
        b->rate = rate;
    }
    uint64_t burst = (uint64_t)rate * 250;
    if (burst < 3000000)
        burst = 3000000;
    if (b->milli > burst)
        b->milli = burst;
}

void nxn_resize_upload(nx_net *n)
{
    if (n->guests <= 3) {
        n->speed = 100;
        n->limited_until = 0;
        return;
    }
    unsigned rate = n->is_host ? HOST_RATE * n->speed / 100u : GUEST_RATE;
    resize(&n->upload, rate, n->now);
    if (!n->replies.rate)
        nxn_bucket_init(&n->replies, REPLY_RATE, n->now);
    for (int i = 0; i < NX_NET_PEERS_MAX; ++i)
        if (n->peers[i].linked)
            resize(&n->peers[i].wire, n->is_host ? rate / n->guests : rate, n->now);
}

unsigned nx_net_budget(const nx_net *n, int to)
{
    if (!n || to < 1 || to > NX_NET_PEERS_MAX || !n->peers[to - 1].linked)
        return 0;
    if (!n->is_host)
        return NXN_GUEST_WIDE_BYTES;
    unsigned budget = n->guests > 3 ? GAME_RATE * n->speed / 100u / n->guests : NXN_HOST_WIDE_BYTES;
    return budget < NXN_HOST_WIDE_BYTES ? budget : NXN_HOST_WIDE_BYTES;
}

int nx_net_throttled(const nx_net *n)
{
    return n && n->is_host && n->guests > 3 && (n->speed < 100 || n->limited_until > n->now);
}

static uint64_t available(nx_net *n, nxn_peer *p)
{
    resize(&p->wire, p->wire.rate, n->now);
    resize(&n->upload, n->upload.rate, n->now);
    return p->wire.milli < n->upload.milli ? p->wire.milli : n->upload.milli;
}

unsigned nx_net_payload(nx_net *n, int to)
{
    nxn_peer *p = n ? nxn_peer_by_id(n, to) : NULL;
    if (!p || !p->linked || p->kick_pending)
        return 0;
    if (n->guests <= 3)
        return NX_NET_BLOB_MAX;
    unsigned bytes = (unsigned)(available(n, p) / 1000);
    unsigned fixed = NXN_RELIABLE_ROOM + NXN_REC_HDR + 2;
    if (bytes <= fixed)
        return 0;
    bytes -= fixed;
    unsigned fresh = bytes > NXN_MIN + 32 ? bytes - NXN_MIN - 32 : 0;
    if (p->ulen && p->ulen + NXN_REC_HDR + 2 < NX_NET_PAYLOAD_MAX) {
        unsigned spare = NX_NET_PAYLOAD_MAX - p->ulen - NXN_REC_HDR - 2;
        if (spare > fresh)
            fresh = spare < bytes ? spare : bytes;
    }
    return fresh < NX_NET_BLOB_MAX ? fresh : NX_NET_BLOB_MAX;
}

int nxn_wire_room(nx_net *n, nxn_peer *p, size_t bytes, unsigned reserve, int spend)
{
    if (n->guests <= 3)
        return 1;
    if (available(n, p) < (bytes + reserve) * 1000) {
        n->limited_until = n->now + 3000;
        return 0;
    }
    if (spend) {
        nxn_bucket_take(&p->wire, bytes);
        nxn_bucket_take(&n->upload, bytes);
    }
    return 1;
}

int nxn_reply_room(nx_net *n, size_t bytes)
{
    if (!n->is_host || n->guests <= 3)
        return 1;
    if (!n->replies.rate)
        nxn_bucket_init(&n->replies, REPLY_RATE, n->now);
    if (!nxn_bucket_has(&n->replies, bytes, n->now))
        return 0;
    nxn_bucket_take(&n->replies, bytes);
    return 1;
}

void nxn_echo(nx_net *n, nxn_peer *p, uint32_t stamp)
{
    uint32_t rtt = (uint32_t)n->now - stamp;
    if (!n->is_host || rtt > NXN_TIMEOUT_MS || rtt >= n->now)
        return;
    uint64_t sent = n->now - rtt;
    uint64_t *ping = &p->pings[sent / NXN_PING_MS % NXN_PINGS];
    if (*ping != sent)
        return;
    *ping = 0;
    if (!p->base_rtt || rtt < p->base_rtt)
        p->base_rtt = rtt ? rtt : 1;
    p->delayed = rtt > p->base_rtt + 100 ? p->delayed + 1 : 0;
    p->last_echo = n->now;
}

void nxn_progress(nx_net *n, nxn_peer *p, uint16_t ack)
{
    uint32_t *stamp = &p->flight[ack % NXN_TIMINGS];
    if (!*stamp || (uint16_t)(p->tx_seq - ack) >= NXN_TIMINGS)
        return;
    uint32_t now = (uint32_t)n->now;
    uint32_t rtt = now - *stamp;
    *stamp = 0;
    if (now == p->last_sample)
        return;
    p->lagging = p->base_rtt && now - p->last_sample < 150 && rtt > p->base_rtt + 100 ? p->lagging + 1 : 0;
    p->last_sample = now;
}

void nxn_review_upload(nx_net *n)
{
    if (!n->is_host || n->guests <= 3 || (n->now < n->sample_at && n->now < n->review))
        return;
    n->sample_at = n->now + 250;
    unsigned slow = 0, busy = 0;
    for (int i = 1; i < NX_NET_PEERS_MAX; ++i) {
        nxn_peer *p = &n->peers[i];
        if (p->linked && (p->delayed >= 2 || n->now - p->last_echo > 3200))
            ++slow;
        if (p->linked && p->lagging >= 4 && (uint32_t)n->now - p->last_sample < 150)
            ++busy;
    }
    int queued = busy * 2 > n->guests;
    if (!queued && n->now < n->review)
        return;
    n->review = n->now + 2000;
    if (queued)
        n->sample_at = n->now + 1000;
    unsigned speed = queued || slow * 2 > n->guests ? n->speed * 4 / 5 : n->speed + 5;
    speed = speed < 25 ? 25 : speed > 100 ? 100 : speed;
    if (speed != n->speed) {
        n->speed = speed;
        nxn_resize_upload(n);
    }
}
