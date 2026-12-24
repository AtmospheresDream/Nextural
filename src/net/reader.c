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

static void put(nxn_reader *r, uint32_t ip, uint16_t port, size_t len)
{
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

nxn_reader *nxn_reader_start(const nxn_sock *s, int strangers, uint32_t salt)
{
    nxn_reader *r = (nxn_reader *)calloc(1, sizeof *r);
    if (!r)
        return NULL;
    r->sock = *s;
    r->strangers = strangers;
    r->salt = salt;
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

void nxn_reader_frame(nxn_reader *r, nx_net_stats *s)
{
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
    nxn_worker_unlock(r->worker);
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
