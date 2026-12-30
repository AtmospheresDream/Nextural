#ifndef NX_NET_TEST_HARNESS_H
#define NX_NET_TEST_HARNESS_H

#include "net_int.h"

#include <stdio.h>
#include <stdlib.h>

#define LOOPBACK 0x7F000001u

typedef struct rng_t {
    uint64_t s;
} rng_t;

static inline uint64_t rng_next(rng_t *r)
{
    uint64_t z = (r->s += UINT64_C(0x9E3779B97F4A7C15));
    z = (z ^ (z >> 30)) * UINT64_C(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)) * UINT64_C(0x94D049BB133111EB);
    return z ^ (z >> 31);
}

static inline uint32_t rng_below(rng_t *r, uint32_t n)
{
    return n ? (uint32_t)(rng_next(r) % n) : 0;
}

static inline int rng_fill(void *user, void *buf, size_t len)
{
    rng_t *r = (rng_t *)user;
    uint8_t *p = (uint8_t *)buf;
    size_t i;
    for (i = 0; i < len; i++)
        p[i] = (uint8_t)rng_next(r);
    return 0;
}

typedef struct hq {
    uint32_t sip, dip;
    uint16_t sport, dport;
    uint16_t len;
    uint8_t buf[NX_NET_DGRAM_MAX];
} hq;

struct harness;

typedef struct hep {
    nx_net *n;
    uint32_t ip;
    uint16_t port;
    struct harness *h;
    rng_t rng;
} hep;

typedef int (*hfilter)(void *ctx, hq *p);

typedef struct harness {
    hep ep[NX_NET_PEERS_MAX + 1];
    int nep;
    hq *q, *tmp;
    int qn, qcap;
    hfilter filter;
    void *fctx;
    uint64_t now;
    uint64_t delivered;
} harness;

typedef struct evlog {
    int starts, ends, joins, leaves, maps, vars, spawns, updates, removes, msgs, refusals;
    char end_reason[32], leave_reason[32], refused_name[32], refused_reason[32];
    uint16_t refused_version[4];
    int last_join, last_leave, is_host;
    int last_mod, last_msg, last_from, last_n;
    nx_net_value vals[NX_NET_FIELDS_MAX];
    char strs[NX_NET_FIELDS_MAX][NX_NET_STR_MAX + 1];
    uint32_t rel[4096];
    int nrel;
    uint32_t unrel[4096];
    int nunrel;
    char map[NX_NET_MAP_MAX + 1];
    int epoch;
    uint64_t seed;
    char var_name[NX_NET_NAME_MAX + 1];
    nx_net_var var;
    int ent_id;
    unsigned ent_fields;
    char kind[NX_NET_KIND_MAX + 1];
    nx_net_entity ent;
    int deny_map;
} evlog;

static inline void ev_start(void *u, int is_host)
{
    evlog *e = (evlog *)u;
    e->starts++;
    e->is_host = is_host;
}

static inline void ev_end(void *u, const char *reason)
{
    evlog *e = (evlog *)u;
    e->ends++;
    snprintf(e->end_reason, sizeof e->end_reason, "%s", reason);
}

static inline void ev_join(void *u, int peer, const char *name)
{
    evlog *e = (evlog *)u;
    (void)name;
    e->joins++;
    e->last_join = peer;
}

static inline void ev_leave(void *u, int peer, const char *reason)
{
    evlog *e = (evlog *)u;
    e->leaves++;
    e->last_leave = peer;
    snprintf(e->leave_reason, sizeof e->leave_reason, "%s", reason);
}

static inline void ev_refused(void *u, const char *name, const char *reason, const uint16_t version[4])
{
    evlog *e = (evlog *)u;
    memcpy(e->refused_version, version, sizeof e->refused_version);
    e->refusals++;
    snprintf(e->refused_name, sizeof e->refused_name, "%s", name);
    snprintf(e->refused_reason, sizeof e->refused_reason, "%s", reason);
}

static inline void ev_msg(void *u, int mod, int msg, int from, const nx_net_value *vals, int n)
{
    evlog *e = (evlog *)u;
    int i;
    e->msgs++;
    e->last_mod = mod;
    e->last_msg = msg;
    e->last_from = from;
    e->last_n = n;
    for (i = 0; i < n && i < NX_NET_FIELDS_MAX; i++) {
        e->vals[i] = vals[i];
        if (vals[i].str && vals[i].len <= NX_NET_STR_MAX) {
            memcpy(e->strs[i], vals[i].str, vals[i].len);
            e->strs[i][vals[i].len] = 0;
            e->vals[i].str = e->strs[i];
        }
    }
    if (mod == 0 && msg == 1 && n == 1 && e->nrel < 4096)
        e->rel[e->nrel++] = (uint32_t)vals[0].num;
    if (mod == 0 && msg == 2 && n == 1 && e->nunrel < 4096)
        e->unrel[e->nunrel++] = (uint32_t)vals[0].num;
}

static inline int ev_map_allowed(void *u, const char *map)
{
    evlog *e = (evlog *)u;
    return !(e->deny_map && strstr(map, "forbidden"));
}

static inline void ev_map(void *u, const char *map, int epoch, uint64_t seed)
{
    evlog *e = (evlog *)u;
    e->maps++;
    snprintf(e->map, sizeof e->map, "%s", map);
    e->epoch = epoch;
    e->seed = seed;
}

static inline void ev_var(void *u, int mod, const char *name, const nx_net_var *v)
{
    evlog *e = (evlog *)u;
    (void)mod;
    e->vars++;
    snprintf(e->var_name, sizeof e->var_name, "%s", name);
    e->var = *v;
}

static inline void ev_spawn(void *u, int mod, int id, const char *kind, unsigned fields, const nx_net_entity *s)
{
    evlog *e = (evlog *)u;
    (void)mod;
    e->spawns++;
    e->ent_id = id;
    e->ent_fields = fields;
    snprintf(e->kind, sizeof e->kind, "%s", kind);
    e->ent = *s;
}

static inline void ev_update(void *u, int id, unsigned fields, const nx_net_entity *s)
{
    evlog *e = (evlog *)u;
    e->updates++;
    e->ent_id = id;
    e->ent_fields = fields;
    e->ent = *s;
}

static inline void ev_remove(void *u, int id)
{
    evlog *e = (evlog *)u;
    e->removes++;
    e->ent_id = id;
}

static inline void hash_str(const char *s, uint8_t out[32])
{
    nx_sha256(s, strlen(s), out);
}

static int h_wide, h_abouts = 4;
static const nx_net_about h_about[] = {{"alpha", "Alpha Pack", {1, 2, 3}, {1, 2, 3, 4}, 0},
                                       {"beta", "", {0, 9, 0}, {5, 6, 7, 8}, 1},
                                       {"delta", "Delta", {65535, 65535, 65535}, {0}, 0},
                                       {"gamma", "12345678901234567890123456789012", {2, 0, 0}, {9}, 0}};

static inline nx_net *mk_net_at(evlog *ev, const char *modset, const char *build, int max_peers, int variant,
                                const char *path)
{
    static const char *const ids[] = {"alpha", "beta", "gamma", "delta"};
    const unsigned char net[] = {(unsigned char)(h_wide ? NX_NET_WIDE : 1), 0, 1, 1};
    nx_net_config cfg;
    nx_net *n;
    nx_net_field all[8] = {{"v", NX_NET_VEC3}, {"s", NX_NET_STR},  {"f", NX_NET_F32}, {"i", NX_NET_I32},
                           {"a32", NX_NET_U32}, {"a16", NX_NET_U16}, {"a8", NX_NET_U8}, {"b", NX_NET_BOOL}};
    nx_net_field seq[2] = {{"seq", NX_NET_U32}, {"extra", NX_NET_U8}};
    nx_net_field blob[7] = {{"s1", NX_NET_STR}, {"s2", NX_NET_STR}, {"s3", NX_NET_STR}, {"s4", NX_NET_STR},
                            {"s5", NX_NET_STR}, {"s6", NX_NET_STR}, {"s7", NX_NET_STR}};
    nx_net_field q[1] = {{"q", NX_NET_U16}};
    nx_net_field x[1] = {{"x", NX_NET_U8}};
    memset(&cfg, 0, sizeof cfg);
    cfg.nmods = 4;
    cfg.bans_path = path;
    cfg.mod_ids = ids;
    cfg.mod_net = net;
    hash_str(build, cfg.game_build);
    hash_str(modset, cfg.mod_set_hash);
    cfg.max_peers = max_peers;
    cfg.about = h_about;
    cfg.nabout = h_abouts;
    memcpy(cfg.version, (const uint16_t[4]){1, 1, 0, 4}, sizeof cfg.version);
    cfg.cb.user = ev;
    cfg.cb.session_start = ev_start;
    cfg.cb.session_end = ev_end;
    cfg.cb.peer_join = ev_join;
    cfg.cb.peer_leave = ev_leave;
    cfg.cb.refused = ev_refused;
    cfg.cb.message = ev_msg;
    cfg.cb.map_allowed = ev_map_allowed;
    cfg.cb.map_change = ev_map;
    cfg.cb.var_changed = ev_var;
    cfg.cb.entity_spawn = ev_spawn;
    cfg.cb.entity_update = ev_update;
    cfg.cb.entity_remove = ev_remove;
    n = nx_net_create(&cfg);
    if (!n)
        return NULL;
    nx_net_direct(n, 1);
    if (nx_net_define(n, 0, "all", all, 8, 0, 0) != 0 || nx_net_define(n, 0, "rel", seq, variant ? 2 : 1, 1, 0) != 1 ||
        nx_net_define(n, 0, "unrel", seq, 1, 0, 0) != 2 || nx_net_define(n, 0, "blob", blob, 7, 0, 0) != 3 ||
        nx_net_define(n, 0, "ask", q, 1, 0, 1) != 4 || nx_net_define(n, 2, "tick", x, 1, 0, 0) != 0 ||
        nx_net_define(n, 3, "tick", x, 1, 0, 0) != 0) {
        nx_net_destroy(n);
        return NULL;
    }
    return n;
}

static inline nx_net *mk_net(evlog *ev, const char *modset, const char *build, int max_peers, int variant)
{
    return mk_net_at(ev, modset, build, max_peers, variant, "");
}

static inline void h_tap(void *user, uint32_t ip, uint16_t port, const uint8_t *buf, size_t len)
{
    hep *e = (hep *)user;
    harness *h = e->h;
    hq *p;
    if (h->qn >= h->qcap || len > NX_NET_DGRAM_MAX)
        return;
    p = &h->q[h->qn++];
    p->sip = e->ip;
    p->sport = e->port;
    p->dip = ip;
    p->dport = port;
    p->len = (uint16_t)len;
    memcpy(p->buf, buf, len);
}

static inline void h_init(harness *h)
{
    memset(h, 0, sizeof *h);
    h->qcap = 4096;
    h->q = (hq *)calloc((size_t)h->qcap, sizeof(hq));
    h->tmp = (hq *)calloc((size_t)h->qcap, sizeof(hq));
    h->now = 1000000;
    if (!h->q || !h->tmp) {
        fprintf(stderr, "out of memory\n");
        exit(2);
    }
}

static inline void h_free(harness *h)
{
    int i;
    for (i = 0; i < h->nep; i++)
        nx_net_destroy(h->ep[i].n);
    free(h->q);
    free(h->tmp);
    memset(h, 0, sizeof *h);
}

static inline hep *h_add(harness *h, nx_net *n, uint16_t port, uint64_t seed)
{
    hep *e = &h->ep[h->nep++];
    e->n = n;
    e->ip = LOOPBACK;
    e->port = port;
    e->h = h;
    e->rng.s = seed;
    nxn_set_tap(n, h_tap, e, 1);
    nxn_set_rand(n, rng_fill, &e->rng);
    return e;
}

static inline hep *h_find(harness *h, uint32_t ip, uint16_t port)
{
    int i;
    for (i = 0; i < h->nep; i++)
        if (h->ep[i].ip == ip && h->ep[i].port == port)
            return &h->ep[i];
    return NULL;
}

static inline void h_deliver(harness *h)
{
    int i, m = h->qn;
    memcpy(h->tmp, h->q, (size_t)m * sizeof(hq));
    h->qn = 0;
    for (i = 0; i < m; i++) {
        hq *p = &h->tmp[i];
        hep *e = h_find(h, p->dip, p->dport);
        if (!e || (h->filter && !h->filter(h->fctx, p)))
            continue;
        h->delivered++;
        nxn_receive(e->n, p->sip, p->sport, p->buf, p->len);
    }
}

static inline void h_step(harness *h, uint64_t dt)
{
    int i;
    h->now += dt;
    for (i = 0; i < h->nep; i++)
        nx_net_poll(h->ep[i].n, h->now);
    h_deliver(h);
}

static inline int h_host(harness *h, hep *host)
{
    return nx_net_host(host->n, LOOPBACK, 0, "host", "map01", h->now);
}

static inline int h_join(harness *h, hep *host, hep *cli, const char *name)
{
    uint8_t key[NX_NET_KEY_LEN];
    int i;
    if (nx_net_session_key(host->n, key) ||
        nx_net_join(cli->n, LOOPBACK, host->ip, host->port, key, name, h->now))
        return 0;
    for (i = 0; i < 300 && nx_net_state_get(cli->n) == NX_NET_JOINING; i++)
        h_step(h, 10);
    h_step(h, 10);
    return nx_net_state_get(cli->n) == NX_NET_JOINED;
}

static inline size_t craft(const uint8_t key[16], uint8_t type, uint8_t flags, uint8_t epoch, uint32_t sid,
                           uint16_t seq, const uint8_t *payload, size_t len, uint8_t *out)
{
    nxn_hdr hd;
    memset(&hd, 0, sizeof hd);
    hd.type = type;
    hd.flags = flags;
    hd.epoch = epoch;
    hd.sid = sid;
    hd.seq = seq;
    hd.len = (uint16_t)len;
    hd.payload = payload;
    return nxn_build(key, &hd, out);
}

static inline size_t put_rec(uint8_t *dst, int kind, int mod, int msg, const uint8_t *body, size_t len)
{
    dst[0] = (uint8_t)kind;
    dst[1] = (uint8_t)mod;
    dst[2] = (uint8_t)msg;
    dst[3] = (uint8_t)len;
    dst[4] = (uint8_t)(len >> 8);
    if (len)
        memcpy(dst + 5, body, len);
    return 5 + len;
}

#endif
