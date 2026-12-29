#include "net_int.h"

enum { SLOTS = NX_NET_LINES - 1, TURNS = 256 };

static uint64_t since(uint64_t now, uint64_t at) { return now > at ? now - at : 0; }

static uint64_t heard(const nxn_line *l) { return l->last > l->born ? l->last : l->born; }

static uint16_t tag_of(const nxn_line *l)
{
    uint16_t tag = (uint16_t)(l->is.nonce[0] | l->is.nonce[1] << 8);
    return tag ? tag : 1;
}

static nxn_line *line_at(nx_net *n, uint32_t ip, uint16_t port)
{
    nxn_line *l = &n->lines[(port - 1) & SLOTS];
    return l->used && l->ip == ip && l->port == port ? l : NULL;
}

static nxn_line *line_from(nx_net *n, uint64_t who, const uint8_t *data)
{
    uint16_t tag = (uint16_t)(data[0] | data[1] << 8);
    nxn_line *best = NULL;
    for (int i = 0; i < NX_NET_LINES; i++) {
        nxn_line *l = &n->lines[i];
        if (l->used && l->is.way == NX_NET_STEAM && l->is.steam == who && tag_of(l) == tag &&
            (!best || l->born > best->born))
            best = l;
    }
    return best;
}

static int taken(nx_net *n, const nxn_line *l)
{
    return l->used && nxn_reader_has(n->reader, l->ip, l->port);
}

static int others(nx_net *n, const nxn_line *but, int in_use)
{
    for (int i = 0; i < NX_NET_LINES; i++) {
        const nxn_line *l = &n->lines[i];
        if (l != but && l->used && l->is.way == NX_NET_STEAM && l->is.steam == but->is.steam &&
            (!in_use || l->born > but->born || taken(n, l)))
            return 1;
    }
    return 0;
}

static void clear(nx_net *n, nxn_line *l)
{
    static const nxn_channel none;
    if (l->used && l->is.way == NX_NET_STEAM && n->via && !others(n, l, 0))
        n->via->drop(l->is.steam);
    l->used = 0;
    nxn_reader_channel(n->reader, (int)(l - n->lines), &none);
}

static void close_all(nx_net *n)
{
    for (unsigned i = 0; n->via && i < n->nclosing; i++)
        n->via->drop(n->closing[i]);
    n->nclosing = 0;
}

static int flooded(const nx_net *n, const nx_net_line *line)
{
    uint64_t who = line->way == NX_NET_STEAM ? line->steam : 0xF0000000u | line->number;
    for (unsigned i = 0; i < NXN_FLOODED && i < n->nflooded; i++)
        if (n->flooded[i] == who)
            return 1;
    return 0;
}

static uint32_t unasked(nx_net *n, uint32_t ip, uint64_t now)
{
    uint32_t most = 0;
    for (int i = 0; i < NX_NET_LINES; i++) {
        const nxn_line *l = &n->lines[i];
        if (l->used && l->is.way == NX_NET_RELAY && l->ip == ip && since(now, nxn_reader_heard(n->reader, i)) < NXN_LINE_REST_MS) {
            uint32_t bytes = nxn_reader_unasked(n->reader, i);
            most = bytes > most ? bytes : most;
        }
    }
    return most;
}

static int open_steam(nx_net *n, const nx_net_line *line, uint64_t now)
{
    int known = 0;
    if (!n->via || !line->steam)
        return 0;
    for (unsigned i = 0; i < n->nclosing; i++)
        if (n->closing[i] == line->steam) {
            n->via->drop(line->steam);
            n->closing[i] = n->closing[--n->nclosing];
            break;
        }
    for (int i = 0; i < NX_NET_LINES; i++) {
        const nxn_line *l = &n->lines[i];
        if (!l->used || l->is.way != NX_NET_STEAM || l->is.steam != line->steam)
            continue;
        if (since(now, heard(l)) < NXN_GONE_MS || since(now, n->polled) >= NXN_GONE_MS)
            return 1;
        known = 1;
    }
    if (known)
        n->via->drop(line->steam);
    return 1;
}

static int open_relay(nx_net *n, const nx_net_line *line, uint64_t now)
{
    if (line->channel >> 12 != 4 || !nxn_reader_relays(n->reader, line->server_ip, line->server_port))
        return 0;
    for (int i = 0; i < NX_NET_LINES; i++) {
        nxn_line *l = &n->lines[i];
        if (!l->used || l->is.way != NX_NET_RELAY || l->is.channel != line->channel)
            continue;
        if (taken(n, l) && since(now, nxn_reader_heard(n->reader, i)) < NXN_GONE_MS)
            return 0;
        clear(n, l);
    }
    return 1;
}

static nxn_line *free_slot(nx_net *n, uint64_t now)
{
    nxn_line *best = NULL;
    for (int i = 0; i < NX_NET_LINES; i++) {
        nxn_line *l = &n->lines[i];
        if (l->used && (since(now, l->born) < NXN_LINE_REST_MS || taken(n, l)))
            continue;
        if (!best || l->used < best->used || (l->used == best->used && l->born < best->born))
            best = l;
    }
    return best;
}

int nx_net_line_add(nx_net *n, const nx_net_line *line, uint64_t now, uint32_t *ip, uint16_t *port)
{
    nxn_line *l = NULL;
    uint32_t before;
    nxn_lock_take(n->lock);
    if (!n->prepared || !n->reader || line->number >> 28 || flooded(n, line))
        goto done;
    for (int i = 0; i < NX_NET_LINES && !l; i++)
        if (n->lines[i].used && !memcmp(&n->lines[i].is.nonce, line->nonce, sizeof line->nonce) &&
            n->lines[i].is.way == line->way && n->lines[i].is.number == line->number &&
            n->lines[i].is.steam == line->steam && n->lines[i].is.channel == line->channel)
            l = &n->lines[i];
    if (l)
        goto done;
    before = unasked(n, 0xF0000000u | line->number, now);
    if (line->way == NX_NET_STEAM ? !open_steam(n, line, now) : line->way != NX_NET_RELAY || !open_relay(n, line, now))
        goto done;
    l = free_slot(n, now);
    if (!l)
        goto done;
    int slot = (int)(l - n->lines);
    clear(n, l);
    l->is = *line;
    l->ip = 0xF0000000u | line->number;
    l->port = (uint16_t)(1 + slot + NX_NET_LINES * l->turn++);
    l->used = 1;
    l->born = now;
    l->last = l->looked = l->held = 0;
    if (line->way == NX_NET_RELAY) {
        nxn_channel c = {line->channel, {line->server_ip, line->server_port}, {l->ip, l->port}, 0, before, 0};
        nxn_reader_channel(n->reader, slot, &c);
    }
done:
    if (l) {
        *ip = l->ip;
        *port = l->port;
    }
    nxn_lock_drop(n->lock);
    return l != NULL;
}

int nxn_line_send(nx_net *n, int box, uint32_t ip, uint16_t port, const uint8_t *data, size_t len)
{
    uint8_t buf[4 + NX_NET_DGRAM_MAX];
    const nxn_line *l = line_at(n, ip, port);
    int head = 2;
    if (!l || !n->prepared || len > NX_NET_DGRAM_MAX)
        return 0;
    if (l->is.way == NX_NET_STEAM) {
        uint16_t tag = tag_of(l);
        uint64_t now = nx_net_now_ms();
        if (!n->via)
            return 0;
        if (now - l->looked >= NXN_LINE_LOOK_MS) {
            int ping;
            n->lines[l - n->lines].looked = now;
            if (n->via->about(l->is.steam, &ping) == NX_STEAM_SEEN) {
                n->via->drop(l->is.steam);
                return 0;
            }
        }
        buf[0] = (uint8_t)tag;
        buf[1] = (uint8_t)(tag >> 8);
    } else {
        head = 4;
        buf[0] = (uint8_t)(l->is.channel >> 8);
        buf[1] = (uint8_t)l->is.channel;
        buf[2] = (uint8_t)(len >> 8);
        buf[3] = (uint8_t)len;
    }
    memcpy(buf + head, data, len);
    if (l->is.way == NX_NET_STEAM)
        return n->via->send(l->is.steam, box, buf, len + 2);
    return !nxn_sock_send(&n->sock, l->is.server_ip, l->is.server_port, buf, len + 4);
}

static int any_steam(const nx_net *n)
{
    for (int i = 0; n->via && i < NX_NET_LINES; i++)
        if (n->lines[i].used && n->lines[i].is.way == NX_NET_STEAM)
            return 1;
    return 0;
}

static nxn_line *take(nx_net *n, int box, uint8_t *data, size_t room, size_t *len)
{
    uint64_t from;
    long got;
    for (int i = 0; i < NXN_TAKE_MOST && (got = n->via->take(box, &from, data, room)) >= 0; i++) {
        nxn_line *l = got >= 2 ? line_from(n, from, data) : NULL;
        if (l)
            l->last = nx_net_now_ms();
        if (!l || got == 2)
            continue;
        *len = (size_t)got - 2;
        return l;
    }
    return NULL;
}

static void mail(nx_net *n)
{
    uint8_t data[2 + NX_NET_DGRAM_MAX];
    size_t len;
    const nxn_line *l;
    for (int i = 0; i < NXN_TAKE_MOST && n->reader && any_steam(n) &&
                    (l = take(n, NX_STEAM_PLAY, data, sizeof data, &len)); i++)
        nxn_reader_mail(n->reader, l->ip, l->port, data + 2, len);
}

static void hold(nx_net *n, uint64_t now)
{
    for (int i = 0; i < NX_NET_LINES; i++) {
        nxn_line *l = &n->lines[i];
        if (!taken(n, l) || since(now, l->held) < NXN_LOADS_MS)
            continue;
        l->held = now;
        (void)nxn_line_send(n, NX_STEAM_PLAY, l->ip, l->port, (const uint8_t *)"", 0);
    }
}

int nxn_line_small(nx_net *n, nx_net_small *out)
{
    uint8_t data[2 + NX_NET_DGRAM_MAX];
    size_t len;
    const nxn_line *l;
    uint64_t now = nx_net_now_ms();
    if (since(now, n->polled) >= NXN_LOADS_MS) {
        mail(n);
        hold(n, now);
    }
    for (int i = 0; i < NXN_SHARE && any_steam(n) && (l = take(n, NX_STEAM_OPEN, data, sizeof data, &len)); i++)
        if (nxn_reader_open(n->reader, l->ip, data + 2, len)) {
            out->ip = l->ip;
            out->port = l->port;
            out->len = (uint16_t)len;
            memcpy(out->data, data + 2, len);
            return 1;
        }
    return 0;
}

void nxn_lines_mail(nx_net *n)
{
    nxn_lock_take(n->lock);
    mail(n);
    nxn_lock_drop(n->lock);
}

void nx_net_household(nx_net *n, const uint8_t nonce[16], uint32_t number, uint32_t before)
{
    nxn_lock_take(n->lock);
    memcpy(n->knocked[n->nknocked % NX_NET_LINES].nonce, nonce, 16);
    n->knocked[n->nknocked % NX_NET_LINES].before = 0xF0000000u | before;
    n->knocked[n->nknocked++ % NX_NET_LINES].ip = 0xF0000000u | number;
    nxn_lock_drop(n->lock);
}

uint32_t nxn_household(nx_net *n, uint32_t ip, uint16_t port, const uint8_t nonce[16], uint32_t *before)
{
    const nxn_line *l;
    nxn_lock_take(n->lock);
    l = nxn_hidden(ip) ? line_at(n, ip, port) : NULL;
    *before = l ? 0xF0000000u | l->is.before : ip;
    for (unsigned i = 0; !nxn_hidden(ip) && i < NX_NET_LINES && i < n->nknocked; i++)
        if (!memcmp(n->knocked[i].nonce, nonce, 16)) {
            *before = n->knocked[i].before;
            ip = n->knocked[i].ip;
        }
    nxn_lock_drop(n->lock);
    return ip;
}

uint64_t nxn_line_heard(nx_net *n, uint32_t ip, uint16_t port)
{
    const nxn_line *l;
    uint64_t at = 0;
    if (!nxn_hidden(ip))
        return at;
    nxn_lock_take(n->lock);
    l = line_at(n, ip, port);
    if (l)
        at = l->is.way == NX_NET_STEAM ? l->last : nxn_reader_heard(n->reader, (int)(l - n->lines));
    nxn_lock_drop(n->lock);
    return at;
}

int nxn_line_about(nx_net *n, uint32_t ip, uint16_t port, uint64_t *person)
{
    const nxn_line *l;
    int way = NX_NET_DIRECT;
    *person = 0;
    if (!nxn_hidden(ip))
        return way;
    nxn_lock_take(n->lock);
    l = line_at(n, ip, port);
    if (l) {
        way = l->is.way;
        *person = way == NX_NET_STEAM ? l->is.steam : 0;
    }
    nxn_lock_drop(n->lock);
    return way;
}

uint64_t nx_net_quiet(nx_net *n)
{
    uint64_t now = nx_net_now_ms(), quiet = 0;
    nxn_lock_take(n->lock);
    for (int i = 0; n->prepared && n->reader && i < NX_NET_LINES; i++)
        if (n->lines[i].is.way == NX_NET_STEAM && taken(n, &n->lines[i]))
            quiet = since(now, heard(&n->lines[i]));
    nxn_lock_drop(n->lock);
    return quiet;
}

void nxn_line_flood(nx_net *n, const nxn_peer *p)
{
    if (!nxn_hidden(p->ip))
        return;
    nxn_lock_take(n->lock);
    n->flooded[n->nflooded++ % NXN_FLOODED] = p->person ? p->person : p->ip;
    nxn_lock_drop(n->lock);
}

void nxn_line_let_go(nx_net *n, uint32_t ip, uint16_t port)
{
    const nxn_line *l;
    if (!nxn_hidden(ip))
        return;
    nxn_lock_take(n->lock);
    l = line_at(n, ip, port);
    if (l && l->is.way == NX_NET_STEAM && n->via && !taken(n, l) && !others(n, l, 1))
        n->via->drop(l->is.steam);
    nxn_lock_drop(n->lock);
}

void nxn_lines_frame(nx_net *n)
{
    uint64_t now = nx_net_now_ms();
    nxn_lock_take(n->lock);
    n->polled = now;
    if (n->nclosing && now >= n->closing_at)
        close_all(n);
    nxn_lock_drop(n->lock);
}

void nxn_lines_end(nx_net *n)
{
    for (unsigned i = 0; n->sock.open && i < n->nlast; i++)
        nxn_sock_send(&n->sock, n->last[i].to.ip, n->last[i].to.port, n->last[i].data, n->last[i].len);
    n->nlast = 0;
    if (n->nclosing && any_steam(n))
        close_all(n);
    for (int i = 0; i < NX_NET_LINES; i++) {
        nxn_line *l = &n->lines[i];
        if (l->used && l->is.way == NX_NET_STEAM && !others(n, l, 0)) {
            n->closing[n->nclosing++] = l->is.steam;
            n->closing_at = nx_net_now_ms() + NXN_CLOSE_MS;
        }
        l->used = 0;
    }
    n->nflooded = 0;
}

void nxn_lines_wait(nx_net *n)
{
    uint64_t now = nx_net_now_ms();
    if (n->nclosing && now < n->closing_at)
        nxn_nap((unsigned)(n->closing_at - now));
    close_all(n);
}

void nx_net_steam(nx_net *n, const nx_steam *steam)
{
    nxn_lock_take(n->lock);
    if (n->via != steam)
        close_all(n);
    n->via = steam;
    nxn_lock_drop(n->lock);
}

void nx_net_relay(nx_net *n, uint32_t ip, uint16_t port)
{
    nxn_lock_take(n->lock);
    if (n->prepared && n->reader)
        nxn_reader_relay(n->reader, ip, port);
    nxn_lock_drop(n->lock);
}

void nx_net_direct(nx_net *n, int on)
{
    n->direct = on != 0;
}

int nx_net_way(const nx_net *n, int peer)
{
    if (!n || peer < 1 || peer > NX_NET_PEERS_MAX || !n->peers[peer - 1].linked)
        return -1;
    return n->peers[peer - 1].way;
}

uint32_t nx_net_stray(nx_net *n)
{
    uint32_t bytes = 0;
    nxn_lock_take(n->lock);
    for (int i = 0; n->prepared && n->reader && i < NX_NET_LINES; i++) {
        nxn_line *l = &n->lines[i];
        if (!l->used || l->is.way != NX_NET_RELAY || taken(n, l) || nxn_reader_unasked(n->reader, i) < NXN_LINE_FLOOD)
            continue;
        n->flooded[n->nflooded++ % NXN_FLOODED] = l->ip;
        clear(n, l);
    }
    if (n->prepared && n->reader)
        bytes = nxn_reader_stray(n->reader);
    nxn_lock_drop(n->lock);
    return bytes;
}

int nx_net_channels(nx_net *n, uint16_t *out, int room)
{
    uint64_t now = nx_net_now_ms();
    int count = 0;
    nxn_lock_take(n->lock);
    for (int i = 0; n->prepared && n->reader && i < NX_NET_LINES && count < room; i++) {
        const nxn_line *l = &n->lines[i];
        if (l->used && l->is.way == NX_NET_RELAY &&
            (taken(n, l) || since(now, nxn_reader_heard(n->reader, i)) < NXN_LINE_REST_MS))
            out[count++] = l->is.channel;
    }
    nxn_lock_drop(n->lock);
    return count;
}

void nx_net_last(nx_net *n, uint32_t ip, uint16_t port, const void *data, size_t len)
{
    nxn_lock_take(n->lock);
    if (!len)
        n->nlast = 0;
    else if (n->prepared && n->nlast < NXN_LAST && len <= sizeof n->last->data) {
        n->last[n->nlast].to.ip = ip;
        n->last[n->nlast].to.port = port;
        n->last[n->nlast].len = len;
        memcpy(n->last[n->nlast++].data, data, len);
    }
    nxn_lock_drop(n->lock);
}
