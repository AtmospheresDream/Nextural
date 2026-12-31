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

static int is_open(nxn_reader *r, uint32_t ip, const uint8_t *data, size_t len)
{
    nxn_open_p open;
    uint8_t *slot = &r->opened[nxn_ip_slot(r->salt, ip)];
    uint64_t second;
    if (len != NXN_OPEN_LEN || data[3] != NXN_T_OPEN)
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
    if (!nxn_dec_open(r->key, data, len, &open))
        return 0;
    r->opens++;
    return 1;
}

static int is_answer(const nxn_reader *r, uint32_t ip, uint16_t port, const uint8_t *data, size_t len)
{
    static const uint8_t cookie[4] = {0x21, 0x12, 0xa4, 0x42};
    int i;
    if (len < 20 || len > NX_NET_SMALL_MAX || data[0] != 1 || memcmp(data + 4, cookie, 4))
        return 0;
    for (i = 0; i < NXN_ASKED; i++)
        if (r->server[i].port && r->server[i].ip == ip && r->server[i].port == port)
            return 1;
    return 0;
}

static void put_small(nxn_reader *r, uint32_t ip, uint16_t port, const uint8_t *data, size_t len)
{
    nx_net_small *s;
    r->seen++;
    if (r->small_count == NXN_SMALL_BOX)
        return;
    s = &r->small[(r->small_head + r->small_count++) % NXN_SMALL_BOX];
    s->ip = ip;
    s->port = port;
    s->len = (uint16_t)len;
    memcpy(s->data, data, len);
}

static void put(nxn_reader *r, uint32_t ip, uint16_t port, const uint8_t *data, size_t len)
{
    if (r->way && is_open(r, ip, data, len)) {
        put_small(r, ip, port, data, len);
        return;
    }
    int i = box_for(r, ip, port, len < NXN_MIN ? 0 : data[3], len);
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
    memcpy(m->buf, data, len);
}

static int has(const nxn_reader *r, uint32_t ip, uint16_t port)
{
    int i;
    for (i = 0; i < NX_NET_PEERS_MAX; i++)
        if (r->from[i].port && r->from[i].ip == ip && r->from[i].port == port)
            return 1;
    return 0;
}

static int relays(const nxn_reader *r, uint32_t ip, uint16_t port)
{
    int i;
    for (i = 0; i < NXN_RELAYS; i++)
        if (r->relay[i].port && r->relay[i].ip == ip && r->relay[i].port == port)
            return 1;
    return 0;
}

static void from_relay(nxn_reader *r, uint32_t ip, uint16_t port, const uint8_t *data, size_t len)
{
    size_t size = len < 4 ? 0 : (size_t)(data[2] << 8 | data[3]);
    uint16_t number = (uint16_t)(len < 4 ? 0 : (data[0] << 8 | data[1]));
    nxn_channel *c = r->channel;
    while (c < r->channel + NX_NET_LINES &&
           !(c->number && c->number == number && c->server.ip == ip && c->server.port == port))
        c++;
    if (len < 4 || size > len - 4 || c == r->channel + NX_NET_LINES) {
        r->stray += (uint32_t)len;
        r->drop_source++;
        return;
    }
    c->heard = nx_net_now_ms();
    if (has(r, c->line.ip, c->line.port)) {
        c->bytes = c->before = 0;
    } else {
        c->bytes += (uint32_t)len;
        if (c->bytes > NXN_LINE_STRAY) {
            r->stray += (uint32_t)len;
            r->drop_rate++;
            return;
        }
    }
    if (size)
        put(r, c->line.ip, c->line.port, data + 4, size);
}

static void arrived(nxn_input *input, uint32_t ip, uint16_t port, const uint8_t *data, size_t len)
{
    nxn_reader *r = input->reader;
    if (!ip || (input->slot && (ip != input->server.ip || port != input->server.port))) {
        r->drop_source++;
        return;
    }
    if (input->slot) {
        ip = 0;
        port = input->slot;
    }
    if (r->way && is_answer(r, ip, port, data, len))
        put_small(r, ip, port, data, len);
    else if (input->slot || relays(r, ip, port))
        from_relay(r, ip, port, data, len);
    else if (r->direct && !nxn_hidden(ip))
        put(r, ip, port, data, len);
    else
        r->drop_source++;
}

static void run(nxn_worker *w, void *arg)
{
    nxn_input *input = arg;
    nxn_reader *r = input->reader;
    nxn_worker *lock = input->slot ? r->worker : w;
    uint8_t data[NX_NET_DGRAM_MAX + 8];
    uint32_t ip;
    uint16_t port;
    long len;
    int errors, open = 1;
    while (open && nxn_worker_wait(w))
        for (errors = 0; open && errors < NXN_SHARE;) {
            len = nxn_sock_recv(&input->sock, &ip, &port, data, sizeof data);
            if (len == -1)
                break;
            if (len < 0) {
                errors++;
                continue;
            }
            nxn_worker_lock(lock);
            open = !r->stop && !input->stop;
            if (open)
                arrived(input, ip, port, data, (size_t)len);
            nxn_worker_unlock(lock);
        }
}

nxn_reader *nxn_reader_start(const nxn_sock *s, int strangers, uint32_t salt, const uint8_t *way_key, int direct)
{
    nxn_reader *r = (nxn_reader *)calloc(1, sizeof *r);
    if (!r)
        return NULL;
    r->input[0] = (nxn_input){.reader = r, .sock = *s};
    r->strangers = strangers;
    r->salt = salt;
    r->way = way_key != NULL;
    r->direct = direct;
    if (way_key)
        memcpy(r->key, way_key, sizeof r->key);
    r->worker = nxn_worker_start(s, run, &r->input[0]);
    if (!r->worker) {
        free(r);
        return NULL;
    }
    return r;
}

static void stop_extra(nxn_reader *r)
{
    for (int i = 1; i < NXN_RELAYS; ++i) {
        nxn_input *input = &r->input[i];
        if (!input->worker)
            continue;
        nxn_worker_lock(r->worker);
        input->stop = 1;
        nxn_worker_unlock(r->worker);
        nxn_worker_stop(input->worker);
        nxn_sock_close(&input->sock);
        *input = (nxn_input){0};
    }
}

int nxn_relay_extra(nx_net *n, uint16_t slot, uint32_t ip, uint16_t port)
{
    nxn_lock_take(n->lock);
    nxn_reader *r = n->reader;
    if (n->prepared && r && slot && slot < NXN_RELAYS && !r->input[slot].worker &&
        (ip ? nxn_reader_relays(r, ip, port) : port && port < slot && r->input[port].worker)) {
        nxn_input *input = &r->input[slot];
        nxn_place server = ip ? (nxn_place){ip, port} : r->input[port].server;
        *input = (nxn_input){.reader = r, .server = server, .slot = slot};
        if (!nxn_sock_open(&input->sock, 0, 0)) {
            input->worker = nxn_worker_start(&input->sock, run, input);
            if (!input->worker)
                nxn_sock_close(&input->sock);
        }
    }
    int started = r && slot && slot < NXN_RELAYS && r->input[slot].worker;
    nxn_lock_drop(n->lock);
    return started;
}

int nxn_relay_send(nx_net *n, uint32_t ip, uint16_t port, const void *data, size_t len)
{
    if (ip)
        return nxn_sock_send(&n->sock, ip, port, data, len);
    if (!n->reader || !port || port >= NXN_RELAYS)
        return -1;
    nxn_input *input = &n->reader->input[port];
    if (!input->worker)
        return -1;
    return nxn_sock_send(&input->sock, input->server.ip, input->server.port, data, len);
}

void nxn_reader_stop(nxn_reader *r)
{
    if (!r)
        return;
    nxn_worker_lock(r->worker);
    r->stop = 1;
    nxn_worker_unlock(r->worker);
    stop_extra(r);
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
        found = turn + 1;
    }
    nxn_worker_unlock(r->worker);
    return found;
}

int nxn_reader_open(nxn_reader *r, uint32_t ip, const uint8_t *data, size_t len)
{
    int open;
    nxn_worker_lock(r->worker);
    open = r->way && is_open(r, ip, data, len);
    nxn_worker_unlock(r->worker);
    return open;
}

void nxn_reader_mail(nxn_reader *r, uint32_t ip, uint16_t port, const uint8_t *data, size_t len)
{
    nxn_worker_lock(r->worker);
    put(r, ip, port, data, len);
    nxn_worker_unlock(r->worker);
}

int nxn_reader_has(nxn_reader *r, uint32_t ip, uint16_t port)
{
    int is;
    nxn_worker_lock(r->worker);
    is = has(r, ip, port);
    nxn_worker_unlock(r->worker);
    return is;
}

void nxn_reader_relay(nxn_reader *r, uint32_t ip, uint16_t port)
{
    int i;
    if (!ip) {
        if (port)
            return;
        stop_extra(r);
    }
    nxn_worker_lock(r->worker);
    if (!ip)
        memset(r->relay, 0, sizeof r->relay);
    for (i = 0; ip && i < NXN_RELAYS && !relays(r, ip, port); i++)
        if (!r->relay[i].port) {
            r->relay[i].ip = ip;
            r->relay[i].port = port;
        }
    nxn_worker_unlock(r->worker);
}

int nxn_reader_relays(nxn_reader *r, uint32_t ip, uint16_t port)
{
    int is;
    if (!ip)
        return port && port < NXN_RELAYS && r->input[port].worker;
    nxn_worker_lock(r->worker);
    is = relays(r, ip, port);
    nxn_worker_unlock(r->worker);
    return is;
}

void nxn_reader_channel(nxn_reader *r, int slot, const nxn_channel *c)
{
    nxn_worker_lock(r->worker);
    r->channel[slot] = *c;
    nxn_worker_unlock(r->worker);
}

uint64_t nxn_reader_heard(nxn_reader *r, int slot)
{
    uint64_t at;
    nxn_worker_lock(r->worker);
    at = r->channel[slot].heard;
    nxn_worker_unlock(r->worker);
    return at;
}

uint32_t nxn_reader_unasked(nxn_reader *r, int slot)
{
    uint32_t bytes;
    nxn_worker_lock(r->worker);
    bytes = r->channel[slot].bytes + r->channel[slot].before;
    nxn_worker_unlock(r->worker);
    return bytes;
}

uint32_t nxn_reader_stray(nxn_reader *r)
{
    uint32_t bytes;
    nxn_worker_lock(r->worker);
    bytes = r->stray;
    r->stray = 0;
    nxn_worker_unlock(r->worker);
    return bytes;
}
