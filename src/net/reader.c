#include "net_int.h"

#include <stdlib.h>

static int box_for(nxn_reader *r, uint32_t ip, uint16_t port, uint8_t type, size_t len)
{
    uint8_t *slot;
    int i;
    for (i = 0; i < NX_NET_PEERS_MAX; i++)
        if (r->from[i].port && r->from[i].ip == ip && r->from[i].port == port)
            return i;
    if (!r->strangers || len < NXN_MIN || (type != NXN_T_HELLO && type != NXN_T_JOIN)) {
        r->drop_source++;
        return -1;
    }
    slot = &r->asked[nxn_ip_slot(r->salt, ip)];
    if (*slot >= NXN_STRANGER_READS) {
        r->drop_hello_rate++;
        return -1;
    }
    ++*slot;
    return NX_NET_PEERS_MAX;
}

static int is_open(nxn_reader *r, uint32_t ip, size_t len)
{
    nxn_open_p open;
    uint8_t *slot = &r->opened[nxn_ip_slot(r->salt, ip)];
    uint64_t second;
    if (len != NXN_OPEN_LEN || r->rx[3] != NXN_T_OPEN)
        return 0;
    second = nxn_clock_us() / 1000000u;
    if (second != r->opened_s)
        memset(r->opened, 0, sizeof r->opened);
    r->opened_s = second;
    if (*slot >= NXN_OPENS_EACH_S) {
        r->drop_hello_rate++;
        return 0;
    }
    ++*slot;
    if (!nxn_dec_open(r->key, r->rx, len, &open))
        return 0;
    r->opens++;
    return 1;
}

static int is_answer(const nxn_reader *r, uint32_t ip, uint16_t port, size_t len)
{
    static const uint8_t cookie[4] = {0x21, 0x12, 0xa4, 0x42};
    int i;
    if (len < 20 || len > NX_NET_SMALL_MAX || r->rx[0] != 1 || r->rx[1] != 1 || memcmp(r->rx + 4, cookie, 4))
        return 0;
    for (i = 0; i < NXN_ASKED; i++)
        if (r->server[i].port && r->server[i].ip == ip && r->server[i].port == port)
            return 1;
    return 0;
}

static int put_small(nxn_reader *r, uint32_t ip, uint16_t port, size_t len)
{
    nx_net_small *s;
    if (!r->way || (!is_open(r, ip, len) && !is_answer(r, ip, port, len)))
        return 0;
    if (r->small_count == NXN_SMALL_BOX)
        return 1;
    s = &r->small[(r->small_head + r->small_count++) % NXN_SMALL_BOX];
    s->ip = ip;
    s->port = port;
    s->len = (uint16_t)len;
    memcpy(s->data, r->rx, len);
    return 1;
}

static void put(nxn_reader *r, uint32_t ip, uint16_t port, size_t len)
{
    if (put_small(r, ip, port, len)) {
        r->seen++;
        return;
    }
    int i = box_for(r, ip, port, r->rx[3], len);
    nxn_box *b = &r->box[i < 0 ? 0 : i];
    nxn_mail *m;
    r->seen++;
    if (i < 0)
        return;
    if (len > NX_NET_DGRAM_MAX) {
        r->drop_size++;
        return;
    }
    if (b->count == NXN_SHARE) {
        if (i == NX_NET_PEERS_MAX)
            r->drop_hello_rate++;
        else
            r->drop_rate++;
        return;
    }
    m = &b->mail[(b->head + b->count++) % NXN_SHARE];
    m->ip = ip;
    m->port = port;
    m->len = (uint16_t)len;
    memcpy(m->buf, r->rx, len);
}

static void run(nxn_worker *w, void *arg)
{
    nxn_reader *r = (nxn_reader *)arg;
    uint32_t ip;
    uint16_t port;
    long len;
    int errors, open = 1;
    while (nxn_worker_wait(w))
        for (errors = 0; open && errors < NXN_SHARE;) {
            len = nxn_sock_recv(&r->sock, &ip, &port, r->rx, sizeof r->rx);
            if (len == -1)
                break;
            if (len < 0) {
                errors++;
                continue;
            }
            nxn_worker_lock(w);
            put(r, ip, port, (size_t)len);
            open = !r->stop;
            nxn_worker_unlock(w);
        }
}

nxn_reader *nxn_reader_start(const nxn_sock *s, int strangers, uint32_t salt, const uint8_t *way_key)
{
    nxn_reader *r = (nxn_reader *)calloc(1, sizeof *r);
    if (!r)
        return NULL;
    r->sock = *s;
    r->strangers = strangers;
    r->salt = salt;
    r->way = way_key != NULL;
    if (way_key)
        memcpy(r->key, way_key, sizeof r->key);
    r->worker = nxn_worker_start(&r->sock, run, r);
    if (!r->worker) {
        free(r);
        return NULL;
    }
    return r;
}

void nxn_reader_stop(nxn_reader *r)
{
    if (!r)
        return;
    nxn_worker_lock(r->worker);
    r->stop = 1;
    nxn_worker_unlock(r->worker);
    nxn_worker_stop(r->worker);
    free(r);
}

void nxn_reader_from(nxn_reader *r, int slot, uint32_t ip, uint16_t port)
{
    if (!r)
        return;
    nxn_worker_lock(r->worker);
    r->from[slot].ip = ip;
    r->from[slot].port = port;
    r->box[slot].count = 0;
    r->left[slot] = 0;
    nxn_worker_unlock(r->worker);
}

void nxn_reader_asks(nxn_reader *r, uint32_t ip, uint16_t port)
{
    int i;
    nxn_worker_lock(r->worker);
    for (i = 0; i < NXN_ASKED; i++)
        if (r->server[i].ip == ip && r->server[i].port == port)
            break;
    if (i == NXN_ASKED) {
        r->server[r->servers % NXN_ASKED].ip = ip;
        r->server[r->servers++ % NXN_ASKED].port = port;
    }
    nxn_worker_unlock(r->worker);
}

int nxn_reader_small(nxn_reader *r, nx_net_small *out)
{
    int found;
    nxn_worker_lock(r->worker);
    found = r->small_count > 0;
    if (found) {
        *out = r->small[r->small_head];
        r->small_head = (r->small_head + 1) % NXN_SMALL_BOX;
        r->small_count--;
    }
    nxn_worker_unlock(r->worker);
    return found;
}

uint32_t nxn_reader_frame(nxn_reader *r, nx_net_stats *s)
{
    uint32_t opens;
    int i;
    nxn_worker_lock(r->worker);
    for (i = 0; i <= NX_NET_PEERS_MAX; i++)
        r->left[i] = r->box[i].count;
    memset(r->asked, 0, sizeof r->asked);
    s->drop_size += r->drop_size;
    s->drop_source += r->drop_source;
    s->drop_rate += r->drop_rate;
    s->drop_hello_rate += r->drop_hello_rate;
    r->drop_size = r->drop_source = r->drop_rate = r->drop_hello_rate = 0;
    opens = r->opens;
    nxn_worker_unlock(r->worker);
    return opens;
}

int nxn_reader_next(nxn_reader *r, unsigned resting, uint8_t *buf, uint32_t *ip, uint16_t *port, size_t *len)
{
    int i, found = 0;
    nxn_worker_lock(r->worker);
    for (i = 0; i <= NX_NET_PEERS_MAX && !found; i++) {
        int turn = r->turn;
        nxn_box *b = &r->box[turn];
        const nxn_mail *m = &b->mail[b->head];
        r->turn = (turn + 1) % (NX_NET_PEERS_MAX + 1);
        if (!r->left[turn] || (resting >> turn & 1u))
            continue;
        r->left[turn]--;
        *ip = m->ip;
        *port = m->port;
        *len = m->len;
        memcpy(buf, m->buf, m->len);
        b->head = (b->head + 1) % NXN_SHARE;
        b->count--;
        found = 1;
    }
    nxn_worker_unlock(r->worker);
    return found;
}
