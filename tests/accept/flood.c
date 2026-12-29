#include "mod_coop.h"
#include "net_int.h"
#include "nx_mods.h"

#include <arpa/inet.h>
#include <dirent.h>
#include <inttypes.h>
#include <pthread.h>
#include <stdarg.h>
#include <stdlib.h>
#include <time.h>
#include <unistd.h>

#define IP(d) (0x7F000000u | (d))
#define BLOCK 16
#define ORDERED 320
#define REPLAYS 4000
#define PAIRS 20
#define KEPT 0.9
#define BUSY 0.1
#define FPS_WINDOW_MS 1000
#define BEATS 64
#define ASKS 1024
#define DREW 60
#define RING 64
#define FLOOD_MS 4000
#define SLACK_MS 100
#define WORST_MS 2000

enum { HIT, BULK, SEQ, BEAT };
enum { HONEST, OTHER, SPAM, TICK, WRONG, BEAT_FIELDS };

typedef struct side {
    nx_net *n;
    char end[32];
    uint32_t beat[BEAT_FIELDS];
    uint32_t sent;
    uint64_t sent_at;
} side;

typedef struct wire {
    nxn_sock sock;
    uint8_t key[NX_NET_KEY_LEN], nonce[16], salt[16];
    uint32_t sid, turn;
    uint16_t port, seq, last;
    uint8_t epoch, linked;
} wire;

typedef struct mark {
    uint32_t tick;
    uint64_t at;
} mark;

typedef struct load {
    uint64_t at, ran, waited;
} load;

typedef struct rate {
    double fps, cpu, wait;
} rate;

typedef struct watch {
    double delay[ASKS], waiting, median, high, worst, mean_frame, worst_frame, cpu, queued, others, others_queued;
    uint64_t start, stop, dropped;
    load game, all;
    int answers, blocks;
    long memory, queue;
} watch;

typedef struct spray {
    pthread_t thread;
    wire from;
    uint8_t buf[RING][NX_NET_DGRAM_MAX], payload[NX_NET_PAYLOAD_MAX];
    size_t size[RING], len;
    unsigned rate;
    int fresh;
    volatile int stop;
    volatile uint64_t sent;
    uint64_t start;
} spray;

static nx_net_config cfg = {.nmods = 2, .bans_path = ""};
static uint32_t host_ip, own_count[BEAT_FIELDS], last_seq[NX_NET_PEERS_MAX + 1];
static uint16_t host_port;
static uint8_t host_key[NX_NET_KEY_LEN];
static nx_net *own_host;
static uint64_t own_step;
static side honest;
static int failures, quiet;
static mark beats[BEATS];
static int nbeats;
static double best;
static rate calm;
static load since;
static char sched_path[64];
static FILE *host_log, *join_log;
static watch seen, usual;
static uint64_t drew_at, late_at;
static long late_frame;
static int lost;
static long first_memory;

static void verdict(int ok, const char *fmt, ...)
{
    va_list ap;
    va_start(ap, fmt);
    printf("%s ", ok ? "ok  " : "FAIL");
    vprintf(fmt, ap);
    va_end(ap);
    putchar('\n');
    fflush(stdout);
    failures += !ok;
}

static void on_end(void *user, const char *reason)
{
    side *s = user;
    snprintf(s->end, sizeof s->end, "%s", reason);
}

static void time_beat(mark m)
{
    beats[nbeats % BEATS] = m;
    for (int i = nbeats - 1; i >= 0 && i > nbeats - BEATS; --i) {
        mark old = beats[i % BEATS];
        double fps = (m.tick - old.tick) * 1000.0 / (double)(m.at - old.at + (m.at == old.at));
        if (m.at - old.at < FPS_WINDOW_MS)
            continue;
        best = fps > best ? fps : best;
        break;
    }
    nbeats++;
}

static void on_message(void *user, int mod, int msg, int from, const nx_net_value *v, int n)
{
    side *s = user;
    if (mod || msg != BEAT || from != NX_NET_HOST_ID || n != BEAT_FIELDS)
        return;
    for (int i = 0; i < BEAT_FIELDS; ++i)
        s->beat[i] = (uint32_t)v[i].num;
    time_beat((mark){s->beat[TICK], nx_net_now_ms()});
}

static int any_map(void *user, const char *map)
{
    (void)user;
    (void)map;
    return 1;
}

static void own_message(void *user, int mod, int msg, int from, const nx_net_value *v, int n)
{
    nx_net_value beat[BEAT_FIELDS] = {{0}};
    (void)user;
    (void)n;
    if (mod)
        return;
    if (msg == HIT || msg == BULK)
        own_count[SPAM]++;
    if (msg != SEQ)
        return;
    own_count[WRONG] += (uint32_t)v[0].num != last_seq[from] + 1;
    last_seq[from] = (uint32_t)v[0].num;
    if (from != 2)
        return;
    own_count[HONEST] = last_seq[2];
    own_count[OTHER] = last_seq[3];
    for (int i = 0; i < BEAT_FIELDS; ++i)
        beat[i].num = own_count[i];
    nx_net_send(own_host, 0, from, BEAT, beat, BEAT_FIELDS);
}

static void own_join(void *user, int peer, const char *name)
{
    (void)user;
    (void)name;
    last_seq[peer] = 0;
}

static nx_net *create(nx_net_callbacks cb)
{
    static const char *const id[] = {"flood_probe", "_coop"};
    static const unsigned char net[] = {1, NX_NET_WIDE};
    const nx_net_field n[] = {{"n", NX_NET_U32}};
    const nx_net_field text[] = {{"a", NX_NET_STR}, {"b", NX_NET_STR}, {"c", NX_NET_STR}, {"d", NX_NET_STR},
                                 {"e", NX_NET_STR}, {"f", NX_NET_STR}, {"g", NX_NET_STR}};
    const nx_net_field beat[] = {{"honest", NX_NET_U32}, {"other", NX_NET_U32}, {"spam", NX_NET_U32},
                                 {"tick", NX_NET_U32},   {"wrong", NX_NET_U32}};
    nx_net *out;
    cfg.mod_ids = id;
    cfg.mod_net = net;
    cfg.cb = cb;
    out = nx_net_create(&cfg);
    if (out)
        nx_net_direct(out, 1);
    if (!out || nx_net_define(out, 0, "hit", n, 1, 0, 0) != HIT ||
        nx_net_define(out, 0, "bulk", text, 7, 0, 0) != BULK || nx_net_define(out, 0, "seq", n, 1, 1, 0) != SEQ ||
        nx_net_define(out, 0, "beat", beat, BEAT_FIELDS, 0, 0) != BEAT || !nx_coop_messages(out, 1)) {
        puts("FAIL cannot create a session");
        exit(1);
    }
    return out;
}

static void own_frame(uint64_t now)
{
    if (!own_host || now - own_step < 16)
        return;
    own_step = now;
    own_count[TICK]++;
    nx_net_poll(own_host, now);
}

static int next_line(FILE *f, char *line, int size)
{
    long at = ftell(f);
    clearerr(f);
    if (fgets(line, size, f) && strchr(line, '\n'))
        return 1;
    fseek(f, at, SEEK_SET);
    return 0;
}

static void late(const char *text, uint64_t at)
{
    long shown, waiting, asked_in, frames;
    int used;
    double ms = 0, sent;
    if (sscanf(text, "%ld %ld%n", &shown, &waiting, &used) != 2)
        return;
    if (late_at && shown > late_frame)
        ms = (double)(at - late_at) / (double)(shown - late_frame);
    late_at = at;
    late_frame = shown;
    seen.waiting = (double)waiting * ms;
    for (text += used; ms > 0 && sscanf(text, " %ld:%ld%n", &asked_in, &frames, &used) == 2; text += used) {
        sent = (double)at - (double)(shown - asked_in) * ms;
        if (sent >= (double)seen.start && (!seen.stop || sent <= (double)seen.stop) && seen.answers < ASKS)
            seen.delay[seen.answers++] = (double)frames * ms;
    }
}

static void socket_queue(void)
{
    char line[256];
    unsigned addr, port;
    unsigned long queue;
    uint64_t drops;
    FILE *f = fopen("/proc/net/udp", "r");
    while (f && fgets(line, sizeof line, f))
        if (sscanf(line, " %*[^:]: %X:%X %*s %*s %*X:%lX", &addr, &port, &queue) == 3 && port == host_port &&
            strrchr(line, ' ') && addr == htonl(host_ip)) {
            char *end = line + strcspn(line, "\n");
            while (end > line && end[-1] == ' ')
                *--end = 0;
            drops = strtoull(strrchr(line, ' ') + 1, NULL, 10);
            seen.queue = (long)queue > seen.queue ? (long)queue : seen.queue;
            seen.dropped = drops;
        }
    if (f)
        fclose(f);
}

static void look(void)
{
    char line[1024];
    const char *text;
    uint64_t at = nx_net_now_ms();
    static uint64_t queue_at;
    if (!host_log)
        return;
    while (next_line(join_log, line, sizeof line)) {
        if (!(text = strstr(line, "] info: ")))
            continue;
        text += 8;
        if (!strncmp(text, "session ended", 13))
            lost = 1;
        else if (!strncmp(text, "late ", 5))
            late(text + 5, at);
    }
    while (next_line(host_log, line, sizeof line)) {
        if (!strstr(line, "] info: drew"))
            continue;
        if (drew_at && seen.start && !seen.stop) {
            double took = (double)(at - drew_at) / DREW;
            seen.worst_frame = took > seen.worst_frame ? took : seen.worst_frame;
            seen.blocks++;
        }
        drew_at = at;
    }
    if (at - queue_at >= 5) {
        queue_at = at;
        if (access(sched_path, F_OK)) {
            verdict(0, "the game ended");
            exit(1);
        }
        if (!seen.stop)
            socket_queue();
    }
}

static void pump(side *s)
{
    const struct timespec ms = {0, 1000000};
    uint64_t now = nx_net_now_ms();
    own_frame(now);
    if (!quiet && now - honest.sent_at >= 100) {
        nx_net_value v = {.num = honest.sent + 1};
        honest.sent_at = now;
        honest.sent += (uint32_t)nx_net_send(honest.n, 0, NX_NET_HOST_ID, SEQ, &v, 1);
    }
    nx_net_poll(honest.n, now);
    if (s)
        nx_net_poll(s->n, now);
    look();
    nanosleep(&ms, NULL);
}

static void idle(side *s, uint64_t ms)
{
    for (uint64_t start = nx_net_now_ms(); nx_net_now_ms() - start < ms;)
        pump(s);
}

static int joined(const side *s) { return nx_net_state_get(s->n) == NX_NET_JOINED; }

static void join(side *s, uint32_t ip, const char *name)
{
    nx_net_callbacks cb = {.user = s, .session_end = on_end, .message = on_message, .map_allowed = any_map};
    memset(s, 0, sizeof *s);
    strcpy(s->end, "yes");
    s->n = create(cb);
    if (nx_net_join(s->n, ip, host_ip, host_port, host_key, name, nx_net_now_ms()))
        snprintf(s->end, sizeof s->end, "socket");
    while (nx_net_state_get(s->n) == NX_NET_JOINING)
        pump(s);
}

static load thread_load(void)
{
    load l = {.at = nx_net_now_ms()};
    char path[320];
    uint64_t ran, waited;
    DIR *d;
    struct dirent *e;
    FILE *f;
    snprintf(path, sizeof path, "%.*s/task", (int)(strrchr(sched_path, '/') - sched_path), sched_path);
    d = opendir(path);
    while (d && (e = readdir(d))) {
        snprintf(path, sizeof path, "%.*s/task/%.20s/schedstat", (int)(strrchr(sched_path, '/') - sched_path),
                 sched_path, e->d_name);
        f = e->d_name[0] == '.' ? NULL : fopen(path, "r");
        if (f && fscanf(f, "%" SCNu64 " %" SCNu64, &ran, &waited) == 2) {
            l.ran += ran;
            l.waited += waited;
        }
        if (f)
            fclose(f);
    }
    if (d)
        closedir(d);
    return l;
}

static load game_load(void)
{
    load l = {.at = nx_net_now_ms()};
    FILE *f = sched_path[0] ? fopen(sched_path, "r") : NULL;
    if (f && fscanf(f, "%" SCNu64 " %" SCNu64, &l.ran, &l.waited) != 2)
        l.ran = l.waited = 0;
    if (f)
        fclose(f);
    return l;
}

static long memory(void)
{
    char path[64], line[128];
    long total = 0, part;
    FILE *f;
    snprintf(path, sizeof path, "%.*s/status", (int)(strrchr(sched_path, '/') - sched_path), sched_path);
    f = fopen(path, "r");
    while (f && fgets(line, sizeof line, f))
        if (sscanf(line, "VmRSS: %ld", &part) == 1 || sscanf(line, "VmSwap: %ld", &part) == 1)
            total += part;
    if (f)
        fclose(f);
    return total;
}

static void open_watch(void)
{
    uint64_t dropped = seen.dropped;
    look();
    memset(&seen, 0, sizeof seen);
    seen.start = nx_net_now_ms();
    seen.game = game_load();
    seen.all = thread_load();
    seen.dropped = usual.dropped = dropped;
}

static int by_size(const void *a, const void *b)
{
    double x = *(const double *)a, y = *(const double *)b;
    return (x > y) - (x < y);
}

static void close_watch(void)
{
    load game = game_load(), all = thread_load();
    look();
    seen.stop = nx_net_now_ms();
    double ns = (double)(seen.stop - seen.start + 1) * 1e6;
    seen.mean_frame = (double)(seen.stop - seen.start) / (seen.blocks ? seen.blocks * DREW : 1);
    seen.cpu = seen.blocks ? (double)(game.ran - seen.game.ran) / 1e6 / (seen.blocks * DREW) : 0;
    game.ran -= seen.game.ran;
    game.waited -= seen.game.waited;
    seen.queued = (double)game.waited / ns;
    seen.others = (double)(all.ran - seen.all.ran - game.ran) / ns;
    seen.others_queued = (double)(all.waited - seen.all.waited - game.waited) / ns;
    seen.memory = memory();
}

static void measure(void)
{
    nbeats = 0;
    best = 0;
    since = game_load();
}

static rate measured(void)
{
    load now = game_load();
    double ns = (double)(now.at - since.at + 1) * 1e6;
    rate r = {best, (double)(now.ran - since.ran) / ns, (double)(now.waited - since.waited) / ns};
    return r;
}

static rate quiet_rate(void)
{
    measure();
    idle(NULL, 4000);
    return measured();
}

static int kept(rate now, double fps, double cpu)
{
    return now.fps >= KEPT * fps || (now.wait >= BUSY && now.cpu - cpu <= 1 - KEPT);
}

static void frame_rate(const char *name, rate during)
{
    rate before = calm;
    double fps, cpu;
    calm = quiet_rate();
    fps = calm.fps < before.fps ? calm.fps : before.fps;
    cpu = calm.cpu < before.cpu ? calm.cpu : before.cpu;
    verdict(kept(during, fps, cpu),
            "%s: %.1f simulation frames/s during the abuse, %.1f before, %.1f after; game thread used %.0f%% CPU, "
            "%.0f%% without abuse, and waited %.0f%% for a free CPU",
            name, during.fps, before.fps, calm.fps, during.cpu * 100, cpu * 100, during.wait * 100);
}

static wire tap(const side *s)
{
    const nxn_peer *p = &s->n->peers[0];
    wire w = {.sock = s->n->sock, .sid = s->n->sid, .epoch = s->n->epoch, .linked = 1};
    memcpy(w.key, p->tx_key, sizeof w.key);
    memcpy(w.nonce, p->nonce, sizeof w.nonce);
    memcpy(w.salt, p->salt, sizeof w.salt);
    w.turn = p->tx_turn;
    w.port = (uint16_t)nx_net_local_port(s->n);
    w.seq = w.last = p->tx_seq;
    return w;
}

static void next_turn(wire *w)
{
    uint8_t msg[37], mac[NX_SHA256_LEN];
    nxn_wr r = {msg, sizeof msg, 0, 0};
    nxn_w8(&r, 0);
    nxn_w32(&r, ++w->turn);
    nxn_wbytes(&r, w->nonce, sizeof w->nonce);
    nxn_wbytes(&r, w->salt, sizeof w->salt);
    nx_hmac_sha256(host_key, sizeof host_key, msg, r.n, mac);
    memcpy(w->key, mac, sizeof w->key);
}

static size_t frame(wire *w, uint8_t type, uint8_t flags, uint16_t seq, const uint8_t *payload, size_t len,
                    uint8_t *out)
{
    nxn_hdr h = {.type = type, .flags = flags, .epoch = w->epoch, .sid = w->sid, .seq = seq};
    h.len = (uint16_t)len;
    h.payload = payload;
    if (w->linked && w->last > seq && w->last - seq > 0x8000)
        next_turn(w);
    w->last = seq;
    return nxn_build(w->key, &h, out);
}

static void put(wire *w, const uint8_t *buf, size_t len)
{
    (void)nxn_sock_send(&w->sock, host_ip, host_port, buf, len);
}

static uint16_t next_seq(side *s) { return ++s->n->peers[0].tx_seq; }

static size_t record(uint8_t *out, int kind, int mod, int msg, const uint8_t *body, size_t len)
{
    nxn_wr w = {out, NX_NET_PAYLOAD_MAX, 0, 0};
    nxn_w8(&w, (uint32_t)kind);
    nxn_w8(&w, (uint32_t)mod);
    nxn_w8(&w, (uint32_t)msg);
    nxn_w16(&w, (uint32_t)len);
    nxn_wbytes(&w, body, len);
    return w.n;
}

static size_t message(side *s, int msg, uint32_t n, uint8_t *out)
{
    static const char text[] = "nextural nextural nextural nextural nextural nextural nextural nextural nextural "
                               "nextural nextural nextural nextural nextural ..";
    nx_net_value v[7] = {{.num = n}};
    uint8_t body[NX_NET_MSG_MAX];
    size_t len = 0;
    if (msg == BULK)
        for (int i = 0; i < 7; ++i) {
            v[i].str = text;
            v[i].len = sizeof text - 1;
        }
    if (!nxn_encode_msg(&s->n->mods[0].msgs[msg], v, msg == BULK ? 7 : 1, body, sizeof body, &len))
        return 0;
    return record(out, NXN_R_MSG, 0, msg, body, len);
}

static void banned(uint32_t ip, const char *name)
{
    side s;
    join(&s, ip, name);
    verdict(!strcmp(s.end, "banned"), "%s: rejoin refused with '%s'", name, s.end);
    nx_net_destroy(s.n);
}

static rate keep_sending(wire w, uint32_t ip, const char *name, const uint8_t *payload, size_t len, int per_ms)
{
    uint8_t buf[NX_NET_DGRAM_MAX];
    uint32_t before;
    rate r = {0};
    if (nxn_sock_open(&w.sock, ip, w.port)) {
        verdict(0, "%s: cannot reopen the kicked endpoint", name);
        return r;
    }
    idle(NULL, 700);
    before = honest.beat[SPAM];
    measure();
    for (uint64_t start = nx_net_now_ms(); nx_net_now_ms() - start < 2000; pump(NULL))
        for (int i = 0; i < per_ms; ++i)
            put(&w, buf, frame(&w, NXN_T_DATA, 0, ++w.seq, payload, len, buf));
    r = measured();
    nxn_sock_close(&w.sock);
    idle(NULL, 700);
    verdict(honest.beat[SPAM] == before, "%s: %u messages accepted from the kicked endpoint", name,
            honest.beat[SPAM] - before);
    return r;
}

static void excess(uint32_t ip, const char *name, int msg, int per_ms)
{
    side s;
    uint8_t payload[NX_NET_PAYLOAD_MAX], buf[NX_NET_DGRAM_MAX];
    size_t len, size = 0;
    uint32_t sent = 0, before = honest.beat[SPAM], got;
    uint64_t start, took;
    double limit;
    rate during, after;
    wire w;
    join(&s, ip, name);
    verdict(joined(&s), "%s: joined: %s", name, s.end);
    if (!joined(&s))
        return;
    w = tap(&s);
    len = message(&s, msg, 1, payload);
    measure();
    start = nx_net_now_ms();
    while (joined(&s) && nx_net_now_ms() - start < 10000) {
        for (int i = 0; i < per_ms && joined(&s); ++i, ++sent) {
            w.seq = next_seq(&s);
            size = frame(&w, NXN_T_DATA, 0, w.seq, payload, len, buf);
            put(&w, buf, size);
        }
        pump(&s);
    }
    took = nx_net_now_ms() - start;
    during = measured();
    nx_net_destroy(s.n);
    verdict(!strcmp(s.end, "flood") && took >= 3000 && took < 5000,
            "%s: dropped with '%s' after %u ms and %u datagrams of %u bytes", name, s.end, (unsigned)took, sent,
            (unsigned)size);
    idle(NULL, 700);
    got = honest.beat[SPAM] - before;
    limit = (msg == BULK ? (double)NXN_IN_BYTES / (double)size : NXN_IN_MSGS) * (1.05 + (double)took / 1000);
    verdict(got <= limit && got >= limit / 2, "%s: host accepted %u messages, limit %.0f", name, got, limit);
    after = keep_sending(w, ip, name, payload, len, per_ms);
    banned(ip, name);
    frame_rate(name, during.fps < after.fps ? during : after);
}

static void oversized(side *s)
{
    static const size_t sizes[] = {NXN_HDR + 1101 + NXN_TAG, NX_NET_DGRAM_MAX, NX_NET_DGRAM_MAX + 1, 1500, 9000, 65507};
    static uint8_t buf[65507];
    wire w = tap(s);
    for (int i = 0; i < 300; ++i) {
        size_t size = sizes[(size_t)i % (sizeof sizes / sizeof sizes[0])], len = size - NXN_HDR - NXN_TAG;
        uint8_t head[NX_NET_DGRAM_MAX];
        frame(&w, NXN_T_DATA, 0, next_seq(s), NULL, 0, head);
        memcpy(buf, head, NXN_HDR);
        buf[18] = (uint8_t)len;
        buf[19] = (uint8_t)(len >> 8);
        nxn_tag(w.key, buf, NXN_HDR + len, buf + NXN_HDR + len);
        put(&w, buf, size);
        pump(s);
    }
}

static void reordered(side *s)
{
    uint8_t buf[BLOCK][NX_NET_DGRAM_MAX], payload[NX_NET_PAYLOAD_MAX];
    size_t size[BLOCK];
    wire w = tap(s);
    for (int at = 0; at < ORDERED && joined(s); at += BLOCK) {
        for (int i = 0; i < BLOCK; ++i) {
            uint16_t rseq = (uint16_t)(at + i);
            payload[0] = (uint8_t)rseq;
            payload[1] = (uint8_t)(rseq >> 8);
            size_t len = 2 + message(s, SEQ, (uint32_t)(at + i + 1), payload + 2);
            size[i] = frame(&w, NXN_T_DATA, 1, next_seq(s), payload, len, buf[i]);
        }
        for (int pass = 0; pass < 2 || (pass < 20 && honest.beat[OTHER] < (uint32_t)(at + BLOCK)); ++pass) {
            for (int i = BLOCK - 1; i >= 0; --i) {
                put(&w, buf[i ^ 5], size[i ^ 5]);
                put(&w, buf[i ^ 5], size[i ^ 5]);
            }
            idle(s, 100);
        }
    }
    idle(s, 700);
}

static void replayed(side *s)
{
    uint8_t a[NX_NET_DGRAM_MAX], b[NX_NET_DGRAM_MAX], payload[NX_NET_PAYLOAD_MAX];
    size_t len = message(s, HIT, 1, payload), an = 0, bn;
    wire w = tap(s);
    for (int i = 0; i < PAIRS; ++i) {
        an = frame(&w, NXN_T_DATA, 0, next_seq(s), payload, len, a);
        bn = frame(&w, NXN_T_DATA, 0, next_seq(s), payload, len, b);
        put(&w, b, bn);
        put(&w, a, an);
        idle(s, 20);
    }
    for (int i = 0; i < REPLAYS && joined(s); ++i) {
        put(&w, i & 1 ? a : b, an);
        if (i % 2)
            pump(s);
    }
    idle(s, 700);
}

static uint32_t malformed(side *s)
{
    uint8_t buf[NX_NET_DGRAM_MAX], payload[NX_NET_PAYLOAD_MAX], body[NX_NET_MSG_MAX];
    uint32_t sent = 0;
    size_t len;
    wire w = tap(s), alien = w;
    alien.sid ^= 1;
    memset(body, 0xFF, sizeof body);
    for (uint64_t start = nx_net_now_ms(); joined(s) && nx_net_now_ms() - start < 8000; ++sent) {
        uint8_t type = NXN_T_DATA, flags = 0;
        wire *from = &w;
        switch (sent % 10) {
        case 0: len = record(payload, 9, 0, HIT, body, 4); break;
        case 1: len = record(payload, NXN_R_MSG, 200, HIT, body, 4); break;
        case 2: len = record(payload, NXN_R_MSG, 0, 15, body, 4); break;
        case 3: len = record(payload, NXN_R_MSG, 0, HIT, body, 3); break;
        case 4: len = record(payload, NXN_R_MSG, 0, BULK, body, 903); break;
        case 5: len = record(payload, NXN_R_MSG, 0, HIT, body, 4) - 1; break;
        case 6: len = record(payload, NXN_R_SYS, 0, NXN_SYS_LEAVE, body, 2); break;
        case 7: len = message(s, SEQ, 1, payload); break;
        case 8: type = NXN_T_PING; memset(payload, 0, 3); len = 3; break;
        default: from = &alien; len = message(s, HIT, 1, payload); break;
        }
        put(from, buf, frame(from, type, flags, next_seq(s), payload, len, buf));
        pump(s);
    }
    return sent;
}

static void hostile(uint32_t ip, const char *name)
{
    side s;
    uint32_t spam, sent;
    rate during;
    measure();
    join(&s, ip, name);
    verdict(joined(&s), "%s: joined: %s", name, s.end);
    if (!joined(&s))
        return;
    oversized(&s);
    verdict(joined(&s), "%s: 300 datagrams of 1129 to 65507 bytes ignored, still joined: %s", name, s.end);
    reordered(&s);
    verdict(joined(&s) && honest.beat[OTHER] == ORDERED && !honest.beat[WRONG],
            "%s: %u of %d reordered reliable messages delivered, %u out of order", name, honest.beat[OTHER], ORDERED,
            honest.beat[WRONG]);
    spam = honest.beat[SPAM];
    replayed(&s);
    verdict(joined(&s) && honest.beat[SPAM] - spam == PAIRS,
            "%s: %u messages accepted from %d late pairs and %d replays", name, honest.beat[SPAM] - spam, PAIRS,
            REPLAYS);
    spam = honest.beat[SPAM];
    sent = malformed(&s);
    during = measured();
    idle(NULL, 700);
    verdict(!strcmp(s.end, "bad_packets") && sent > NXN_BAD_LIMIT && honest.beat[SPAM] == spam,
            "%s: dropped with '%s' after %u malformed datagrams, %u accepted", name, s.end, sent,
            honest.beat[SPAM] - spam);
    nx_net_destroy(s.n);
    banned(ip, name);
    frame_rate(name, during);
}

static void hello(uint32_t ip)
{
    uint8_t payload[NXN_HELLO_MIN - NXN_HDR - NXN_TAG] = {NXN_HANDSHAKE_VERSION}, buf[NX_NET_DGRAM_MAX + 1];
    wire w = {.epoch = 0};
    uint32_t sent = 0, answers = 0, from;
    uint16_t port;
    uint64_t start = nx_net_now_ms(), took;
    memcpy(w.key, host_key, sizeof w.key);
    if (nxn_sock_open(&w.sock, ip, 0)) {
        verdict(0, "hello: no socket");
        return;
    }
    while ((took = nx_net_now_ms() - start) < 3000) {
        if (took < 2000) {
            memcpy(payload + 1, &sent, sizeof sent);
            put(&w, buf, frame(&w, NXN_T_HELLO, 0, 0, payload, sizeof payload, buf));
            sent++;
        }
        pump(NULL);
        while (nxn_sock_recv(&w.sock, &from, &port, buf, sizeof buf) >= 0)
            answers++;
    }
    nxn_sock_close(&w.sock);
    verdict(answers >= NXN_HELLO_RATE && answers <= NXN_HELLO_RATE * 4,
            "hello: %u answers to %u requests in 2 s", answers, sent);
}

static void *spraying(void *arg)
{
    const struct timespec nap = {0, 200000};
    spray *f = arg;
    uint64_t start = nxn_clock_us(), n = 0;
    while (!f->stop) {
        if (f->rate && n * 1000000 >= (nxn_clock_us() - start) * f->rate) {
            nanosleep(&nap, NULL);
            continue;
        }
        size_t i = n++ % RING;
        if (f->fresh)
            f->size[i] = frame(&f->from, NXN_T_DATA, 0, ++f->from.seq, f->payload, f->len, f->buf[i]);
        put(&f->from, f->buf[i], f->size[i]);
        f->sent = n;
    }
    return NULL;
}

static void begin(spray *f, unsigned speed)
{
    f->rate = speed;
    f->stop = 0;
    f->sent = 0;
    f->start = nx_net_now_ms();
    if (pthread_create(&f->thread, NULL, spraying, f)) {
        puts("FAIL cannot start a sender");
        exit(1);
    }
}

static double end(spray *f)
{
    double ms = (double)(nx_net_now_ms() - f->start + 1);
    f->stop = 1;
    pthread_join(f->thread, NULL);
    return (double)f->sent * 1000 / ms;
}

static void told(side *s, const char *who, double speed, int bounded)
{
    int ok;
    idle(s, 2500);
    qsort(seen.delay, (size_t)seen.answers, sizeof seen.delay[0], by_size);
    if (seen.answers) {
        seen.median = seen.delay[seen.answers / 2];
        seen.high = seen.delay[seen.answers * 95 / 100];
        seen.worst = seen.delay[seen.answers - 1];
    }
    seen.worst = seen.waiting > seen.worst ? seen.waiting : seen.worst;
    ok = !lost && seen.answers && seen.blocks && seen.memory - first_memory <= 32768 &&
         (!bounded || (seen.median <= usual.median + SLACK_MS && seen.worst <= usual.worst + WORST_MS));
    verdict(ok,
            "%s, %.0f datagrams/s: second player's delay %.0f ms median, %.0f ms 95th percentile, %.0f ms worst of %d "
            "answers%s; host frame %.1f ms mean, %.1f ms worst of 60 frames, %.2f ms CPU; host memory %+ld KiB; "
            "game thread waited %.0f%% for a free CPU, other threads ran %.0f%% and waited %.0f%%; "
            "receive queue up to %ld KiB, %" PRIu64 " datagrams dropped by the system",
            who, speed, seen.median, seen.high, seen.worst, seen.answers, lost ? ", then lost" : "", seen.mean_frame,
            seen.worst_frame, seen.cpu, seen.memory - first_memory, seen.queued * 100, seen.others * 100,
            seen.others_queued * 100, seen.queue / 1024, seen.dropped - usual.dropped);
}

static void sprayed(spray *f, side *s, const char *who, unsigned speed)
{
    double sent;
    open_watch();
    begin(f, speed);
    idle(s, FLOOD_MS);
    sent = end(f);
    close_watch();
    told(s, who, sent, speed != 0);
}

static wire outsider(uint32_t ip)
{
    wire w = {.epoch = 0};
    memcpy(w.key, host_key, sizeof w.key);
    if (nxn_sock_open(&w.sock, ip, 0)) {
        puts("FAIL no socket for a sender");
        exit(1);
    }
    return w;
}

static void fill(spray *f, uint8_t type, const uint8_t *payload, size_t len)
{
    for (uint32_t i = 0; i < RING; ++i)
        f->size[i] = frame(&f->from, type, 0, type == NXN_T_HELLO ? 0 : ++f->from.seq, payload, len, f->buf[i]);
}

static void abused(side *s, uint32_t ip, unsigned speed, const char *name)
{
    static spray f;
    char who[96];
    double sent;
    uint64_t start;
    memset(&f, 0, sizeof f);
    join(s, ip, name);
    verdict(joined(s), "%s: joined: %s", name, s->end);
    if (!joined(s))
        return;
    f.from = tap(s);
    f.len = message(s, HIT, 1, f.payload);
    f.fresh = 1;
    open_watch();
    begin(&f, speed);
    start = nx_net_now_ms();
    while (joined(s) && nx_net_now_ms() - start < 10000)
        pump(s);
    sent = end(&f);
    snprintf(who, sizeof who, "joined player, dropped with '%s' after %u ms", s->end,
             (unsigned)(nx_net_now_ms() - start));
    close_watch();
    told(s, who, sent, speed != 0);
    verdict(!strcmp(s->end, "flood"), "%s: dropped with '%s'", name, s->end);
    nx_net_destroy(s->n);
    if (nxn_sock_open(&f.from.sock, ip, f.from.port)) {
        verdict(0, "%s: cannot reopen the kicked endpoint", name);
        return;
    }
    idle(NULL, 1000);
    f.fresh = 0;
    fill(&f, NXN_T_DATA, f.payload, f.len);
    sprayed(&f, NULL, "kicked player", speed);
    nxn_sock_close(&f.from.sock);
}

static void latecomer(spray *f, uint32_t ip, unsigned speed, const char *who)
{
    side s;
    uint64_t start;
    double sent, took;
    open_watch();
    begin(f, speed);
    idle(NULL, 1000);
    start = nx_net_now_ms();
    join(&s, ip, "late");
    took = (double)(nx_net_now_ms() - start);
    sent = end(f);
    verdict(joined(&s) || !speed, "a new player tried for %.0f ms during %.0f datagrams/s from %s; joined: %s", took, sent, who, s.end);
    nx_net_leave(s.n);
    nx_net_destroy(s.n);
    idle(NULL, 1000);
}

static void two_games(const char *signals)
{
    static const unsigned rates[] = {2000, 8000, 0};
    static spray data, hellos, repeats;
    uint8_t payload[NXN_HELLO_MIN - NXN_HDR - NXN_TAG] = {NXN_HANDSHAKE_VERSION};
    char path[512];
    side s;
    uint64_t start;
    quiet = 1;
    first_memory = memory();
    idle(NULL, 1000);
    open_watch();
    idle(NULL, 2 * FLOOD_MS);
    close_watch();
    told(NULL, "no flood", 0, 0);
    usual = seen;
    data.from = outsider(IP(7));
    memset(payload + 1, 7, 32);
    fill(&data, NXN_T_DATA, payload, 9);
    hellos.from = outsider(IP(8));
    fill(&hellos, NXN_T_HELLO, payload, sizeof payload);
    for (int i = 0; i < 3; ++i)
        sprayed(&data, NULL, "stranger", rates[i]);
    for (int i = 0; i < 3; ++i)
        sprayed(&hellos, NULL, "stranger asking to join", rates[i]);
    join(&s, IP(9), "again");
    verdict(joined(&s), "again: joined: %s", s.end);
    if (joined(&s)) {
        repeats.from = tap(&s);
        fill(&repeats, NXN_T_DATA, repeats.payload, message(&s, HIT, 1, repeats.payload));
        s.n->peers[0].tx_seq = repeats.from.seq;
        for (int i = 0; i < 3; ++i)
            sprayed(&repeats, &s, "joined player repeating old datagrams", rates[i]);
        nx_net_leave(s.n);
    }
    nx_net_destroy(s.n);
    for (uint32_t i = 0; i < 3; ++i)
        abused(&s, IP(10 + i), rates[i], "loud");
    for (uint32_t i = 1; i < 3; ++i) {
        latecomer(&data, IP(20 + i), rates[i], "a stranger");
        latecomer(&hellos, IP(22 + i), rates[i], "a stranger asking to join");
    }
    verdict(!lost, "the second player stayed through every flood");
    snprintf(path, sizeof path, "%s/flooding", signals);
    begin(&data, rates[1]);
    fclose(fopen(path, "w"));
    snprintf(path, sizeof path, "%s/rejoined", signals);
    for (start = nx_net_now_ms(); access(path, F_OK) && nx_net_now_ms() - start < 240000;)
        pump(NULL);
    verdict(!access(path, F_OK), "the second player left, joined again and played the map during %.0f datagrams/s", end(&data));
}

static int hex(uint8_t out[32], const char *s)
{
    if (strlen(s) != 64 || strspn(s, "0123456789abcdef") != 64)
        return 0;
    for (int i = 0; i < 32; ++i) {
        char byte[] = {s[i * 2], s[i * 2 + 1], 0};
        out[i] = (uint8_t)strtoul(byte, NULL, 16);
    }
    return 1;
}

static int mods_hash(const char *dir)
{
    nx_mod_set set;
    nx_vfs_index *index = NULL;
    char text[65] = "";
    int ok = !nx_mod_discover(&set, dir, 0, NULL, NULL) &&
             !nx_mod_build_index(&set, &index, NULL, NULL) && !nx_mod_set_hash(&set, index, text) &&
             hex(cfg.mod_set_hash, text);
    nx_vfs_index_free(index);
    nx_mod_set_free(&set);
    return ok;
}

int main(int argc, char **argv)
{
    rate start;
    if (argc == 5 || argc == 8) {
        snprintf(sched_path, sizeof sched_path, "/proc/%s/schedstat", argv[4]);
        if (nx_net_join_code_parse(argv[1], strlen(argv[1]), &host_ip, &host_port, host_key) || host_ip != IP(1) ||
            !hex(cfg.game_build, argv[2]) || !mods_hash(argv[3])) {
            puts("FAIL bad join code, executable hash or mods directory");
            return 1;
        }
    } else if (argc == 1) {
        nx_net_callbacks cb = {.message = own_message, .peer_join = own_join};
        own_host = create(cb);
        host_ip = IP(1);
        if (nx_net_host(own_host, host_ip, 0, "Host", "_lobby", nx_net_now_ms()) ||
            nx_net_session_key(own_host, host_key)) {
            puts("FAIL cannot host");
            return 1;
        }
        host_port = (uint16_t)nx_net_local_port(own_host);
    } else {
        puts("usage: flood [join-code exe-sha256 mods-dir game-pid [host-log join-log signals-dir]]");
        return 64;
    }
    setvbuf(stdout, NULL, _IOLBF, 0);
    if (argc == 8) {
        host_log = fopen(argv[5], "r");
        join_log = fopen(argv[6], "r");
        if (!host_log || !join_log) {
            puts("FAIL no probe log");
            return 1;
        }
        two_games(argv[7]);
        printf("%s\n", failures ? "FAILED" : "PASSED");
        return failures != 0;
    }
    join(&honest, IP(2), "honest");
    verdict(joined(&honest), "honest: joined: %s", honest.end);
    if (!joined(&honest))
        return 1;
    idle(NULL, 1000);
    start = calm = quiet_rate();
    verdict(start.fps > 0, "honest: %.1f simulation frames/s with no abuse", start.fps);
    excess(IP(3), "flood", HIT, 2);
    excess(IP(4), "bulk", BULK, 1);
    hostile(IP(5), "hostile");
    hello(IP(6));
    for (int i = 0; i < 5 && !kept(calm, start.fps, start.cpu); ++i)
        calm = quiet_rate();
    verdict(kept(calm, start.fps, start.cpu), "honest: %.1f simulation frames/s after all abuse", calm.fps);
    quiet = 1;
    idle(NULL, 1000);
    verdict(joined(&honest) && honest.beat[HONEST] == honest.sent && !honest.beat[WRONG],
            "honest: still joined: %s, %u of %u messages delivered, %u out of order", honest.end, honest.beat[HONEST],
            honest.sent, honest.beat[WRONG]);
    nx_net_destroy(honest.n);
    nx_net_destroy(own_host);
    printf("%s\n", failures ? "FAILED" : "PASSED");
    return failures != 0;
}
