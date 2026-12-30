#include "harness.h"
#include "../../src/loader/mod_coop_wire.h"

#define CORPUS_CAP 8192
#define SCRATCH 1400

typedef struct fworld {
    harness h;
    evlog ev[5];
    hep *host, *c1, *c2, *sh;
    int ent;
    uint32_t tick;
} fworld;

typedef struct fstats {
    uint64_t iters, delivered, rebuilds, rand_pkts, struct_pkts, mut_pkts, raw_pkts, retagged;
    uint64_t rx, drop_size, drop_header, drop_length, drop_tag, drop_source, drop_session, drop_replay, drop_decode,
        drop_rate, drop_hello_rate, bad_messages, kicks;
    uint64_t msgs, spawns, vars, maps, shadow_joins;
    uint64_t dec_ok[12];
    uint64_t codes, codes_ok;
} fstats;

static fworld F;
static fstats S;
static hq *corpus;
static int ncorpus, capturing;
static int types_seen[10];

static void die(const char *what)
{
    fprintf(stderr, "net_fuzz: %s\n", what);
    exit(1);
}

static int fw_filter(void *ctx, hq *p)
{
    fworld *w = (fworld *)ctx;
    if (capturing && ncorpus < CORPUS_CAP) {
        corpus[ncorpus++] = *p;
        if (p->len >= NXN_MIN && p->buf[3] >= 1 && p->buf[3] <= 9)
            types_seen[p->buf[3]]++;
    }
    return !(w->sh && p->sport == w->sh->port);
}

static nxn_peer *link_to(nx_net *from, const hep *to)
{
    int i;
    for (i = 0; i < NX_NET_PEERS_MAX; i++) {
        nxn_peer *p = &from->peers[i];
        if (p->used && p->linked && p->ip == to->ip && p->port == to->port)
            return p;
    }
    return NULL;
}

static int proven(void *user, const uint8_t key[16], int role, const uint8_t nonce[16],
                  const uint8_t pub[NX_NET_PUBLIC_LEN], const uint8_t proof[NX_NET_PROOF_LEN],
                  uint8_t account[NX_NET_ACCOUNT_LEN], char name[NX_NET_PEER_NAME_MAX + 1])
{
    (void)user;
    (void)key;
    (void)role;
    (void)pub;
    (void)nonce;
    memset(account, proof[0] & 3, NX_NET_ACCOUNT_LEN);
    memcpy(name, proof + 1, NX_NET_PEER_NAME_MAX);
    return proof[0] & 1;
}

static int sometimes(void *user, int mod)
{
    static unsigned asked;
    (void)user;
    (void)mod;
    return ++asked % 5 != 0;
}

static hep *fw_ep(fworld *w, int slot, const char *mods, uint64_t seed, uint16_t port)
{
    nx_net *n = mk_net(&w->ev[slot], mods, "build-1", NX_NET_PEERS_MAX, 0);
    hep *e;
    if (!n)
        die("mk_net");
    n->cb.ready = sometimes;
    n->cb.proven = proven;
    nx_net_proof_set(n, slot & 1 ? (const uint8_t[NX_NET_PROOF_LEN]){(uint8_t)(slot * 2 + 1), 'f', 'z'} : NULL);
    e = h_add(&w->h, n, port, seed);
    e->ip = LOOPBACK + (uint32_t)slot;
    return e;
}

static void shadow_join(fworld *w)
{
    uint8_t key[16];
    if (nx_net_state_get(w->sh->n) != NX_NET_NONE)
        nx_net_leave(w->sh->n);
    w->sh->rng.s = 1001;
    if (nx_net_session_key(w->host->n, key) == NX_NET_OK)
        (void)nx_net_join(w->sh->n, LOOPBACK, w->host->ip, w->host->port, key, "shadow", w->h.now);
}

static void fw_build(fworld *w)
{
    nx_net_var v;
    nx_net_entity st;
    memset(w, 0, sizeof *w);
    h_init(&w->h);
    w->h.filter = fw_filter;
    w->h.fctx = w;
    w->host = fw_ep(w, 0, "mods-a", 7, 42000);
    if (h_host(&w->h, w->host) != NX_NET_OK)
        die("host");
    w->c1 = fw_ep(w, 1, "mods-a", 1001, 42001);
    w->c2 = fw_ep(w, 2, "mods-a", 1002, 42002);
    if (!h_join(&w->h, w->host, w->c1, "c1") || !h_join(&w->h, w->host, w->c2, "c2"))
        die("join");
    memset(&v, 0, sizeof v);
    v.type = NX_NET_VAR_NUM;
    v.num = 1;
    (void)nx_net_var_set(w->host->n, 0, "score", &v);
    memset(&st, 0, sizeof st);
    st.hp = 10;
    w->ent = nx_net_entity_add(w->host->n, 0, "crate", 0, 0, &st);
    h_step(&w->h, 10);
    h_step(&w->h, 10);
    w->sh = fw_ep(w, 3, "mods-a", 1001, 42003);
    shadow_join(w);
}

static void acc(nx_net_stats *s)
{
    S.rx += s->rx;
    S.drop_size += s->drop_size;
    S.drop_header += s->drop_header;
    S.drop_length += s->drop_length;
    S.drop_tag += s->drop_tag;
    S.drop_source += s->drop_source;
    S.drop_session += s->drop_session;
    S.drop_replay += s->drop_replay;
    S.drop_decode += s->drop_decode;
    S.drop_rate += s->drop_rate;
    S.drop_hello_rate += s->drop_hello_rate;
    S.bad_messages += s->bad_messages;
    S.kicks += s->kicks;
}

static void fw_free(fworld *w)
{
    nx_net_stats s;
    int i;
    for (i = 0; i < w->h.nep; i++) {
        nx_net_stats_get(w->h.ep[i].n, &s);
        acc(&s);
    }
    for (i = 0; i < 5; i++) {
        S.msgs += (uint64_t)w->ev[i].msgs;
        S.spawns += (uint64_t)w->ev[i].spawns;
        S.vars += (uint64_t)w->ev[i].vars;
        S.maps += (uint64_t)w->ev[i].maps;
    }
    S.shadow_joins += (uint64_t)w->ev[3].starts;
    h_free(&w->h);
}

static void fill_vals(const nx_net *n, int mod, int msg, nx_net_value *v, rng_t *r, int sane)
{
    static const char *const strs[] = {"", "abc", "h\xC3\xA9llo", "\xF0\x9F\x98\x80", "\xC3", "a\0b"};
    static const size_t slen[] = {0, 3, 6, 4, 1, 3};
    nx_net_msg_info mi;
    int i, k, s;
    memset(v, 0, sizeof(nx_net_value) * NX_NET_FIELDS_MAX);
    if (nx_net_msg_info_get(n, mod, msg, &mi) != NX_NET_OK)
        return;
    for (i = 0; i < mi.nfields; i++) {
        switch (mi.fields[i].type) {
        case NX_NET_BOOL:
            v[i].num = (double)rng_below(r, sane ? 2 : 3);
            break;
        case NX_NET_U8:
            v[i].num = (double)rng_below(r, sane ? 256 : 300);
            break;
        case NX_NET_U16:
            v[i].num = (double)rng_below(r, 65536);
            break;
        case NX_NET_U32:
            v[i].num = (double)(uint32_t)rng_next(r);
            break;
        case NX_NET_I32:
            v[i].num = (double)(int32_t)(uint32_t)rng_next(r);
            break;
        case NX_NET_F32:
            v[i].num = (double)(int32_t)rng_below(r, 20000) / 8.0 - 1000.0;
            break;
        case NX_NET_VEC3:
            for (k = 0; k < 3; k++)
                v[i].vec[k] = (double)rng_below(r, 4096) / 16.0;
            break;
        default:
            s = (int)rng_below(r, sane ? 4 : 6);
            v[i].str = strs[s];
            v[i].len = slen[s];
            break;
        }
    }
}

static void capture(void)
{
    nx_net_value v[NX_NET_FIELDS_MAX];
    nx_net_entity st;
    nx_net_var var;
    rng_t r;
    hep *m;
    int i, id2 = 0;
    r.s = 77;
    capturing = 1;
    fw_build(&F);
    memset(&st, 0, sizeof st);
    st.pos[0] = 3.5f;
    st.hp = 20.0f;
    for (i = 0; i < 300; i++) {
        if (i % 10 == 0) {
            fill_vals(F.host->n, 0, 0, v, &r, 1);
            (void)nx_net_send(F.host->n, 0, NX_NET_TO_ALL, 0, v, 8);
            (void)nx_net_send(F.c1->n, 0, NX_NET_HOST_ID, 0, v, 8);
        }
        if (i % 50 == 25) {
            fill_vals(F.host->n, 0, 3, v, &r, 1);
            (void)nx_net_send(F.host->n, 0, NX_NET_TO_ALL, 3, v, 7);
            (void)nx_net_send(F.c2->n, 0, NX_NET_HOST_ID, 3, v, 7);
        }
        if (i % 13 == 0) {
            v[0].num = 1;
            (void)nx_net_send(F.host->n, 2, NX_NET_TO_ALL, 0, v, 1);
            (void)nx_net_send(F.c2->n, 3, NX_NET_HOST_ID, 0, v, 1);
        }
        if (i == 30) {
            memset(&var, 0, sizeof var);
            var.type = NX_NET_VAR_STR;
            memcpy(var.str, "hello", 6);
            var.len = 5;
            (void)nx_net_var_set(F.host->n, 2, "motd", &var);
        }
        if (i == 40) {
            memset(&var, 0, sizeof var);
            var.type = NX_NET_VAR_BOOL;
            var.num = 1;
            (void)nx_net_var_set(F.host->n, 0, "open", &var);
        }
        if (i == 50)
            id2 = nx_net_entity_add(F.host->n, 2, "barrel", NX_NET_SYNC_POS | NX_NET_SYNC_HP, 30, &st);
        if (i == 120 && id2 > 0)
            (void)nx_net_entity_remove(F.host->n, id2);
        if (i == 150)
            (void)nx_net_map_change(F.host->n, "map02", 1234);
        if (i == 200)
            F.ent = nx_net_entity_add(F.host->n, 0, "crate", 0, 0, &st);
        h_step(&F.h, 10);
        F.tick++;
        v[0].num = F.tick;
        (void)nx_net_send(F.host->n, 0, NX_NET_TO_ALL, 2, v, 1);
        if (F.tick % 3 == 0)
            (void)nx_net_send(F.host->n, 0, 2, 1, v, 1);
        if (F.tick % 2 == 0)
            (void)nx_net_send(F.c1->n, 0, NX_NET_HOST_ID, 2, v, 1);
        if (F.tick % 5 == 0)
            (void)nx_net_send(F.c2->n, 0, NX_NET_HOST_ID, 1, v, 1);
        if (F.tick % 7 == 0) {
            v[0].num = F.tick & 0xFFFFu;
            (void)nx_net_send(F.c1->n, 0, NX_NET_HOST_ID, 4, v, 1);
        }
        if (F.ent > 0) {
            st.pos[1] = (float)(i % 50);
            (void)nx_net_entity_update(F.host->n, F.ent, &st);
        }
    }
    m = fw_ep(&F, 4, "mods-b", 1003, 42004);
    (void)h_join(&F.h, F.host, m, "m");
    nx_net_leave(F.c2->n);
    h_step(&F.h, 10);
    h_step(&F.h, 10);
    (void)nx_net_kick(F.host->n, 2);
    h_step(&F.h, 10);
    h_step(&F.h, 10);
    capturing = 0;
    fw_free(&F);
    memset(&S, 0, sizeof S);
}

static void fw_tick(fworld *w, rng_t *r)
{
    nx_net_value v[NX_NET_FIELDS_MAX];
    nx_net_entity st;
    nx_net_var var;
    uint32_t t = ++w->tick;
    memset(v, 0, sizeof v);
    v[0].num = t;
    (void)nx_net_send(w->host->n, 0, NX_NET_TO_ALL, 2, v, 1);
    if (t % 3 == 0)
        (void)nx_net_send(w->host->n, 0, 2, 1, v, 1);
    if (t % 2 == 0)
        (void)nx_net_send(w->c1->n, 0, NX_NET_HOST_ID, 2, v, 1);
    if (t % 5 == 0)
        (void)nx_net_send(w->c2->n, 0, NX_NET_HOST_ID, 1, v, 1);
    if (t % 7 == 0) {
        fill_vals(w->c1->n, 0, 4, v, r, 1);
        (void)nx_net_send(w->c1->n, 0, NX_NET_HOST_ID, 4, v, 1);
    }
    if (t % 9 == 0) {
        fill_vals(w->host->n, 0, 0, v, r, rng_below(r, 4) != 0);
        (void)nx_net_send(w->host->n, 0, NX_NET_TO_ALL, 0, v, 8);
    }
    if (t % 11 == 0) {
        memset(&var, 0, sizeof var);
        var.type = NX_NET_VAR_NUM;
        var.num = t;
        (void)nx_net_var_set(w->host->n, 0, "score", &var);
    }
    if (w->ent > 0) {
        memset(&st, 0, sizeof st);
        st.pos[0] = (float)(t % 100);
        st.hp = 10;
        (void)nx_net_entity_update(w->host->n, w->ent, &st);
    }
    if (nx_net_state_get(w->sh->n) != NX_NET_JOINING)
        shadow_join(w);
    h_step(&w->h, 5);
}

static int healthy(fworld *w)
{
    return nx_net_state_get(w->host->n) == NX_NET_HOSTING && nx_net_state_get(w->c1->n) == NX_NET_JOINED &&
           nx_net_state_get(w->c2->n) == NX_NET_JOINED && link_to(w->host->n, w->c1) && link_to(w->host->n, w->c2);
}

static hep *ep_at(fworld *w, uint32_t ip, uint16_t port)
{
    return h_find(&w->h, ip, port);
}

static hep *rand_ep(fworld *w, rng_t *r)
{
    return &w->h.ep[rng_below(r, (uint32_t)w->h.nep)];
}

static void put16(uint8_t *p, uint32_t v)
{
    p[0] = (uint8_t)v;
    p[1] = (uint8_t)(v >> 8);
}

static void put32(uint8_t *p, uint32_t v)
{
    put16(p, v);
    put16(p + 2, v >> 16);
}

static void retag(fworld *w, rng_t *r, uint8_t *b, size_t len, hep *src, hep *dst, int force)
{
    nxn_peer *p = src && dst ? link_to(src->n, dst) : NULL;
    uint32_t pct = force ? 100 : 85;
    if (len < NXN_MIN || len > NX_NET_DGRAM_MAX)
        return;
    if (rng_below(r, 100) < pct && len - NXN_MIN <= NX_NET_PAYLOAD_MAX)
        put16(b + 18, (uint32_t)(len - NXN_MIN));
    if (rng_below(r, 100) < pct) {
        b[0] = 0x5A;
        b[1] = 0x54;
        b[2] = NXN_VERSION;
    }
    if (rng_below(r, 100) < (force ? 95 : 70))
        put32(b + 4, b[3] == NXN_T_HELLO ? 0 : w->host->n->sid);
    if (rng_below(r, 100) < (force ? 95 : 60))
        b[17] = dst ? dst->n->epoch : 0;
    if (rng_below(r, 100) < pct && p) {
        p->tx_seq = (uint16_t)(p->tx_seq + 1);
        put16(b + 8, p->tx_seq);
    }
    uint8_t welcome[NX_SHA256_LEN];
    if (dst)
        nx_hmac_sha256(dst->n->shared, sizeof dst->n->shared, "nextural welcome", 16, welcome);
    nxn_tag(dst && b[3] == NXN_T_WELCOME ? welcome : p && b[3] >= NXN_T_DATA ? p->tx_key : w->host->n->key, b,
            len - NXN_TAG, b + len - NXN_TAG);
    S.retagged++;
}

static void mutate_record(rng_t *r, uint8_t *b, size_t len)
{
    size_t off = NXN_HDR, end, starts[64], rl;
    uint32_t n = 0, v;
    if (len < NXN_MIN || b[3] != NXN_T_DATA)
        return;
    end = len - NXN_TAG;
    if (b[16] & 1u)
        off += 2;
    while (off + NXN_REC_HDR <= end && n < 64) {
        rl = (size_t)b[off + 3] | ((size_t)b[off + 4] << 8);
        starts[n++] = off;
        off += NXN_REC_HDR + rl;
    }
    if (!n)
        return;
    off = starts[rng_below(r, n)];
    rl = (size_t)b[off + 3] | ((size_t)b[off + 4] << 8);
    switch (rng_below(r, 7)) {
    case 0:
        b[off] = (uint8_t)rng_below(r, 8);
        break;
    case 1:
        b[off + 1] = (uint8_t)rng_below(r, 6);
        break;
    case 2:
        b[off + 2] = (uint8_t)rng_below(r, 18);
        break;
    case 3:
        v = (uint32_t)rl;
        switch (rng_below(r, 5)) {
        case 0:
            v++;
            break;
        case 1:
            v--;
            break;
        case 2:
            v = 0;
            break;
        case 3:
            v = 0xFFFFu;
            break;
        default:
            v = rng_below(r, 1200);
            break;
        }
        put16(b + off + 3, v);
        break;
    default:
        if (rl && off + NXN_REC_HDR + rl <= end) {
            size_t at = off + NXN_REC_HDR + rng_below(r, (uint32_t)rl);
            static const uint8_t interesting[] = {0, 1, 2, 0x7F, 0x80, 0xC3, 0xFF, 128, 129, 0x80, 0x7F};
            b[at] = rng_below(r, 2) ? (uint8_t)rng_next(r) : interesting[rng_below(r, sizeof interesting)];
        }
        break;
    }
}

static size_t mutate(rng_t *r, uint8_t *b, size_t len)
{
    static const uint8_t ib[] = {0, 1, 2, 9, 10, 0x1F, 0x20, 0x7F, 0x80, 0x81, 0xFE, 0xFF};
    static const uint32_t iw[] = {0, 1, 2, 0x7F, 0x80, 0xFF, 0x100, 0x7FFF, 0x8000, 0xFFFF, 1024, 1025, 1100, 1101, 1172, 1200};
    uint32_t k, rounds = 1 + rng_below(r, 4);
    size_t at, n, i;
    for (k = 0; k < rounds; k++) {
        switch (rng_below(r, 13)) {
        case 0:
            if (len)
                b[rng_below(r, (uint32_t)len)] ^= (uint8_t)(1u << rng_below(r, 8));
            break;
        case 1:
            if (len)
                b[rng_below(r, (uint32_t)len)] = (uint8_t)rng_next(r);
            break;
        case 2:
            if (len)
                b[rng_below(r, (uint32_t)len)] = ib[rng_below(r, sizeof ib)];
            break;
        case 3:
            if (len >= 2)
                put16(b + rng_below(r, (uint32_t)len - 1), iw[rng_below(r, sizeof iw / sizeof iw[0])]);
            break;
        case 4:
            n = 1 + rng_below(r, 16);
            if (len + n <= SCRATCH) {
                at = rng_below(r, (uint32_t)len + 1);
                memmove(b + at + n, b + at, len - at);
                for (i = 0; i < n; i++)
                    b[at + i] = (uint8_t)rng_next(r);
                len += n;
            }
            break;
        case 5:
            if (len) {
                at = rng_below(r, (uint32_t)len);
                n = 1 + rng_below(r, (uint32_t)(len - at));
                memmove(b + at, b + at + n, len - at - n);
                len -= n;
            }
            break;
        case 6:
            len = rng_below(r, (uint32_t)len + 1);
            break;
        case 7:
            n = rng_below(r, 64);
            for (i = 0; i < n && len < SCRATCH; i++)
                b[len++] = (uint8_t)rng_next(r);
            break;
        case 8: {
            const hq *o = &corpus[rng_below(r, (uint32_t)ncorpus)];
            size_t cut = rng_below(r, (uint32_t)len + 1), from = rng_below(r, (uint32_t)o->len + 1);
            n = o->len - from;
            if (cut + n > SCRATCH)
                n = SCRATCH - cut;
            memcpy(b + cut, o->buf + from, n);
            len = cut + n;
            break;
        }
        case 9:
            if (len >= NXN_HDR) {
                switch (rng_below(r, 7)) {
                case 0:
                    b[3] = (uint8_t)(rng_below(r, 4) ? 1 + rng_below(r, 9) : rng_next(r));
                    break;
                case 1:
                    b[16] = (uint8_t)(rng_below(r, 3) ? rng_below(r, 2) : rng_next(r));
                    break;
                case 2:
                    b[17] = (uint8_t)(b[17] + rng_below(r, 3) - 1);
                    break;
                case 3:
                    put32(b + 4, rng_below(r, 2) ? 0 : (uint32_t)rng_next(r));
                    break;
                case 4:
                    put16(b + 8, (uint32_t)rng_next(r));
                    break;
                case 5:
                    put16(b + 10, (uint32_t)rng_next(r));
                    put32(b + 12, (uint32_t)rng_next(r));
                    break;
                default:
                    put16(b + 18, iw[rng_below(r, sizeof iw / sizeof iw[0])]);
                    break;
                }
            }
            break;
        case 10:
        case 11:
            mutate_record(r, b, len);
            break;
        default:
            if (len >= 4) {
                at = rng_below(r, (uint32_t)len);
                n = 1 + rng_below(r, (uint32_t)(len - at));
                i = rng_below(r, (uint32_t)len);
                if (i + n <= SCRATCH && len - at >= n) {
                    memmove(b + i, b + at, n);
                    if (i + n > len)
                        len = i + n;
                }
            }
            break;
        }
    }
    return len;
}

static size_t rand_body(fworld *w, rng_t *r, int kind, int mod, int msg, uint8_t *out, size_t cap)
{
    nx_net_value v[NX_NET_FIELDS_MAX];
    nxn_wr wr;
    size_t n = 0, i;
    int k;
    const nx_net *net = w->host->n;
    wr.p = out;
    wr.cap = cap;
    wr.n = 0;
    wr.bad = 0;
    if (rng_below(r, 5) == 0) {
        n = rng_below(r, 48);
        for (i = 0; i < n && i < cap; i++)
            out[i] = (uint8_t)rng_next(r);
        return i;
    }
    switch (kind) {
    case NXN_R_MSG:
    case NXN_R_RPC:
        if (mod < net->nmods && net->mods[mod].net && msg < net->mods[mod].nmsgs) {
            fill_vals(net, mod, msg, v, r, 1);
            if (nxn_encode_msg(&net->mods[mod].msgs[msg], v, net->mods[mod].msgs[msg].nfields, out, cap, &n))
                return n;
        }
        return 0;
    case NXN_R_VAR: {
        nx_net_var var;
        char name[4] = {'v', (char)('a' + rng_below(r, 26)), 0, 0};
        memset(&var, 0, sizeof var);
        var.type = (nx_net_var_type)(1 + rng_below(r, 3));
        var.num = var.type == NX_NET_VAR_BOOL ? (double)rng_below(r, 2) : (double)(int32_t)rng_next(r) / 3.0;
        if (var.type == NX_NET_VAR_STR) {
            var.len = rng_below(r, 20);
            memset(var.str, 'x', var.len);
        }
        nxn_w8(&wr, 2);
        nxn_wbytes(&wr, name, 2);
        nxn_encode_var(&wr, &var);
        return wr.bad ? 0 : wr.n;
    }
    case NXN_R_SNAP:
    case NXN_R_DELTA: {
        uint32_t f = 1 + rng_below(r, 7);
        nxn_w16(&wr, rng_below(r, 4) ? 1 + rng_below(r, 8) : rng_below(r, 1100));
        if (kind == NXN_R_SNAP) {
            const char *kd = rng_below(r, 2) ? "crate" : "barrel";
            nxn_w8(&wr, (uint32_t)strlen(kd));
            nxn_wbytes(&wr, kd, strlen(kd));
            nxn_w8(&wr, f);
        } else if (rng_below(r, 5) == 0) {
            nxn_w8(&wr, NXN_DELTA_REMOVED);
            return wr.n;
        } else {
            nxn_w8(&wr, f);
        }
        if (f & NX_NET_SYNC_POS)
            for (k = 0; k < 3; k++)
                nxn_w32(&wr, (uint32_t)rng_next(r));
        if (f & NX_NET_SYNC_ORI)
            for (k = 0; k < 3; k++)
                nxn_w16(&wr, (uint32_t)rng_next(r));
        if (f & NX_NET_SYNC_HP)
            nxn_w32(&wr, rng_below(r, 8) ? 0x41200000u : (uint32_t)rng_next(r));
        return wr.n;
    }
    case NXN_R_SYS:
        if (msg == NXN_SYS_MAP) {
            nxn_w8(&wr, rng_below(r, 3));
            nxn_w64(&wr, rng_next(r));
            nxn_w8(&wr, 5);
            nxn_wbytes(&wr, rng_below(r, 2) ? "map03" : "map01", 5);
        } else if (msg == NXN_SYS_JOIN) {
            nxn_w8(&wr, 1 + rng_below(r, NX_NET_PEERS_MAX + 1));
            nxn_w8(&wr, 3);
            nxn_wbytes(&wr, "zed", 3);
        } else if (msg == NXN_SYS_PROOF) {
            nxn_w8(&wr, 1 + rng_below(r, NX_NET_PEERS_MAX + 1));
            for (i = 0; i < (int)sizeof(nxn_seat); i++)
                nxn_w8(&wr, (uint32_t)rng_next(r) & 0xff);
        } else {
            nxn_w8(&wr, 1 + rng_below(r, NX_NET_PEERS_MAX + 1));
            nxn_w8(&wr, rng_below(r, 8));
        }
        return wr.n;
    default:
        return 0;
    }
}

static size_t structured(fworld *w, rng_t *r, uint8_t *b, hep **src, hep **dst)
{
    uint32_t pick = rng_below(r, 8), type, plen = 0, maxp;
    uint8_t *pl = b + NXN_HDR;
    size_t n;
    switch (pick) {
    case 0:
    case 1:
        *src = w->c1;
        *dst = w->host;
        break;
    case 2:
        *src = w->c2;
        *dst = w->host;
        break;
    case 3:
    case 4:
        *src = w->host;
        *dst = w->c1;
        break;
    case 5:
        *src = w->host;
        *dst = w->c2;
        break;
    case 6:
        *src = w->host;
        *dst = w->sh;
        break;
    default:
        *src = rand_ep(w, r);
        *dst = rand_ep(w, r);
        break;
    }
    type = rng_below(r, 3) ? NXN_T_DATA : 1 + rng_below(r, 10);
    memset(b, 0, NXN_HDR);
    b[3] = (uint8_t)type;
    b[16] = (uint8_t)(type == NXN_T_DATA && rng_below(r, 3) == 0);
    maxp = rng_below(r, 4) ? 200 : NX_NET_PAYLOAD_MAX;
    if (type == NXN_T_DATA && rng_below(r, 5)) {
        if (b[16]) {
            nxn_peer *p = link_to((*dst)->n, *src);
            uint32_t rs = p ? p->rel_expect + rng_below(r, 4) : (uint32_t)rng_next(r);
            if (rng_below(r, 8) == 0)
                rs = (uint32_t)rng_next(r);
            put16(pl, rs);
            plen = 2;
        }
        while (plen + NXN_REC_HDR < maxp && rng_below(r, 4)) {
            int kind = (int)rng_below(r, 7), mod = (int)rng_below(r, 5), msg = (int)rng_below(r, 6);
            if (kind == NXN_R_SYS)
                mod = 0, msg = (int)rng_below(r, 4);
            if (kind == NXN_R_SNAP || kind == NXN_R_DELTA || kind == NXN_R_VAR)
                msg = rng_below(r, 6) ? 0 : msg;
            n = rand_body(w, r, kind, mod, msg, pl + plen + NXN_REC_HDR, maxp - plen - NXN_REC_HDR);
            if (plen + NXN_REC_HDR + n > maxp)
                break;
            pl[plen] = (uint8_t)kind;
            pl[plen + 1] = (uint8_t)mod;
            pl[plen + 2] = (uint8_t)msg;
            put16(pl + plen + 3, (uint32_t)n);
            plen += (uint32_t)(NXN_REC_HDR + n);
        }
    } else {
        plen = rng_below(r, maxp + 1);
        for (n = 0; n < plen; n++)
            pl[n] = (uint8_t)rng_next(r);
        if (type == NXN_T_BYE && rng_below(r, 2)) {
            plen = 1;
            pl[0] = (uint8_t)rng_below(r, 8);
        } else if ((type == NXN_T_PING || type == NXN_T_ACK) && rng_below(r, 2)) {
            plen = rng_below(r, 3) ? 4 : 0;
        } else if (type == NXN_T_HELLO && rng_below(r, 2)) {
            plen = 484 + rng_below(r, 32);
            pl[0] = (uint8_t)(rng_below(r, 4) ? NXN_HANDSHAKE_VERSION : rng_next(r));
        }
    }
    retag(w, r, b, NXN_MIN + plen, *src, *dst, 1);
    return NXN_MIN + plen;
}

static void check_msg_roundtrip(const nxn_msg *m, const uint8_t *b, size_t len)
{
    nx_net_value v[NX_NET_FIELDS_MAX];
    uint8_t out[NX_NET_MSG_MAX + 8];
    size_t ol = 0;
    if (!nxn_decode_msg(m, b, len, v))
        return;
    S.dec_ok[9]++;
    if (!nxn_encode_msg(m, v, m->nfields, out, sizeof out, &ol) || ol != len || memcmp(out, b, len))
        die("message decode/encode round trip mismatch");
}

static void direct(fworld *w, const uint8_t *b, size_t len)
{
    const nx_net *n = w->host->n;
    nxn_hdr h;
    nxn_hello_p hp;
    nxn_join_p jp;
    nxn_welcome_p wp;
    nxn_reject_p rp;
    nxn_data_p dp;
    nxn_var_p vp;
    nxn_snap_p sp;
    nxn_delta_p de;
    nxn_sys_p sy;
    nxn_rd rd;
    nxn_record rec;
    nxn_challenge_p challenge;
    uint32_t val;
    int has, t, at, i, k;
    size_t off = len < NXN_HDR ? len : NXN_HDR;
    nxn_open_p open;
    S.dec_ok[5] += (uint64_t)nxn_dec_open(n->key, b, len, &open);
    memset(&h, 0, sizeof h);
    h.payload = b + off;
    h.len = (uint16_t)(len >= NXN_MIN ? len - NXN_MIN : len - off);
    h.sid = len >= 8 ? (uint32_t)b[4] | ((uint32_t)b[5] << 8) | ((uint32_t)b[6] << 16) | ((uint32_t)b[7] << 24) : 0;
    h.flags = len > 16 ? b[16] : 0;
    for (t = NXN_T_HELLO; t <= NXN_T_BYE; t++) {
        h.type = (uint8_t)t;
        S.dec_ok[0] += (uint64_t)nxn_dec_hello(&h, len, &hp);
        S.dec_ok[1] += (uint64_t)nxn_dec_challenge(&h, &challenge);
        S.dec_ok[2] += (uint64_t)nxn_dec_join(&h, &jp);
        S.dec_ok[3] += (uint64_t)nxn_dec_welcome(&h, &wp);
        S.dec_ok[4] += (uint64_t)nxn_dec_reject(&h, &rp);
        S.dec_ok[5] += (uint64_t)nxn_dec_ctl(&h, &has, &val);
    }
    h.type = NXN_T_DATA;
    for (at = 0; at < 2; at++) {
        if (!nxn_dec_data(n->mods, n->nmods, at, &h, &dp))
            continue;
        S.dec_ok[6]++;
        nxn_rd_init(&rd, dp.body, dp.len);
        while (rd.i < rd.n && nxn_next_record(&rd, &rec)) {
            if (!nxn_record_ok(n->mods, n->nmods, at, &rec))
                die("record accepted by nxn_dec_data rejected by nxn_record_ok");
            if (rec.kind == NXN_R_MSG || rec.kind == NXN_R_RPC)
                check_msg_roundtrip(&n->mods[rec.mod].msgs[rec.msg], rec.body, rec.len);
            else if (rec.kind == NXN_R_VAR)
                S.dec_ok[7] += (uint64_t)nxn_dec_var(rec.body, rec.len, &vp);
            else if (rec.kind == NXN_R_SNAP)
                S.dec_ok[7] += (uint64_t)nxn_dec_snap(rec.body, rec.len, &sp);
            else if (rec.kind == NXN_R_DELTA)
                S.dec_ok[7] += (uint64_t)nxn_dec_delta(rec.body, rec.len, &de);
            else
                S.dec_ok[8] += (uint64_t)nxn_dec_sys(rec.msg, rec.body, rec.len, &sy);
        }
    }
    for (i = 0; i < n->nmods; i++)
        for (k = 0; k < n->mods[i].nmsgs; k++)
            check_msg_roundtrip(&n->mods[i].msgs[k], h.payload, h.len);
    if (nxn_dec_var(h.payload, h.len, &vp)) {
        uint8_t out[300];
        nxn_wr wr;
        S.dec_ok[10]++;
        wr.p = out;
        wr.cap = sizeof out;
        wr.n = 0;
        wr.bad = 0;
        nxn_w8(&wr, (uint32_t)vp.name_len);
        nxn_wbytes(&wr, vp.name, vp.name_len);
        nxn_encode_var(&wr, &vp.v);
        if (wr.bad || wr.n != h.len || memcmp(out, h.payload, h.len))
            die("var decode/encode round trip mismatch");
    }
    S.dec_ok[11] += (uint64_t)nxn_dec_snap(h.payload, h.len, &sp) + (uint64_t)nxn_dec_delta(h.payload, h.len, &de);
    for (t = 0; t < 4; t++)
        S.dec_ok[8] += (uint64_t)nxn_dec_sys(t, h.payload, h.len, &sy);
}

static void fuzz_chat(rng_t *r)
{
    uint8_t b[SCRATCH + 64], copy[COOP_CHAT_BYTES];
    int host = (int)rng_below(r, 2);
    int from = host ? 2 + (int)rng_below(r, NX_NET_PEERS_MAX - 1) : 1;
    unsigned ready = rng_below(r, 2) ? (2u << NX_NET_PEERS_MAX) - 2u : rng_below(r, 2u << NX_NET_PEERS_MAX);
    b[0] = host ? 0 : (uint8_t)(1 + rng_below(r, NX_NET_PEERS_MAX));
    b[1] = (uint8_t)(1 + rng_below(r, 120));
    for (unsigned i = 0; i < b[1]; ++i)
        b[i + 2] = (uint8_t)(32 + rng_below(r, 95));
    size_t len = mutate(r, b, 2u + b[1]);
    if (!rng_below(r, 4))
        from = (int)rng_below(r, NX_NET_PEERS_MAX + 4) - 1;
    int got = coop_told_chat(b, len, host, from, ready);
    int id = host ? from : b[0];
    int ok = len >= 3 && len <= 122 && b[1] == len - 2 && id >= 1 && id <= NX_NET_PEERS_MAX &&
             (ready & 2u) && (ready & (1u << id)) && (host ? !b[0] && from >= 2 : from == 1);
    int visible = 0;
    for (size_t i = 2; ok && i < len; ++i) {
        ok = b[i] >= 32 && b[i] <= 126;
        visible |= b[i] != 32;
    }
    if (got != (ok && visible ? id : 0))
        die("chat acceptance mismatch");
    if (got && (coop_tell_chat(copy, b[0], (const char *)b + 2, len - 2) != len || memcmp(copy, b, len)))
        die("chat round trip mismatch");
}

static void fuzz_code(rng_t *r)
{
    char code[160], out[NX_NET_JOIN_CODE_MAX + 1];
    uint8_t key[16], k2[16], k3[16];
    uint32_t ip, ip2, ip3;
    uint16_t port, port2, port3;
    size_t len, i, at;
    uint32_t k, rounds;
    rng_fill(r, key, 16);
    ip = ((1u + rng_below(r, 223)) << 24) | (uint32_t)(rng_next(r) & 0xFFFFFFu);
    port = (uint16_t)(1u + rng_below(r, 65535));
    if (rng_below(r, 10) == 0) {
        len = rng_below(r, 90);
        for (i = 0; i < len; i++)
            code[i] = rng_below(r, 2) ? "ZT-0123456789.:ABCDEFGHJKMNPQRSTVWXYZoOiIlL"[rng_below(r, 43)]
                                      : (char)rng_next(r);
    } else {
        if (nx_net_join_code_format(ip, port, key, code) != NX_NET_OK)
            die("join code format");
        len = strlen(code);
        rounds = rng_below(r, 4);
        for (k = 0; k < rounds; k++) {
            switch (rng_below(r, 5)) {
            case 0:
                if (len)
                    code[rng_below(r, (uint32_t)len)] = "0123456789.:-ZTUoOiIlL "[rng_below(r, 23)];
                break;
            case 1:
                if (len)
                    code[rng_below(r, (uint32_t)len)] = (char)rng_next(r);
                break;
            case 2:
                if (len + 1 < sizeof code) {
                    at = rng_below(r, (uint32_t)len + 1);
                    memmove(code + at + 1, code + at, len - at);
                    code[at] = "0123456789.:-Z"[rng_below(r, 14)];
                    len++;
                }
                break;
            case 3:
                if (len) {
                    at = rng_below(r, (uint32_t)len);
                    memmove(code + at, code + at + 1, len - at - 1);
                    len--;
                }
                break;
            default:
                len = rng_below(r, (uint32_t)len + 1);
                break;
            }
        }
    }
    S.codes++;
    if (nx_net_join_code_parse(code, len, &ip2, &port2, k2) != NX_NET_OK)
        return;
    S.codes_ok++;
    if (nx_net_join_code_format(ip2, port2, k2, out) != NX_NET_OK ||
        nx_net_join_code_parse(out, strlen(out), &ip3, &port3, k3) != NX_NET_OK || ip3 != ip2 || port3 != port2 ||
        memcmp(k3, k2, 16))
        die("join code round trip mismatch");
}

int main(int argc, char **argv)
{
    uint64_t iters = argc > 1 ? strtoull(argv[1], NULL, 10) : 200000;
    uint64_t seed = argc > 2 ? strtoull(argv[2], NULL, 10) : 1;
    static uint8_t b[SCRATCH + 64];
    rng_t r;
    uint64_t it;
    size_t len;
    hep *src, *dst;
    int i, mode;
    r.s = seed;
    rng_t chat_rng = {seed};
    r.s = rng_next(&r) ^ UINT64_C(0xD1B54A32D192ED03);
    corpus = (hq *)calloc(CORPUS_CAP, sizeof(hq));
    if (!corpus)
        die("out of memory");
    capture();
    printf("net_fuzz: corpus %d packets (hello %d, challenge %d, join %d, welcome %d, reject %d, data %d, ack %d, "
           "ping %d, bye %d)\n",
           ncorpus, types_seen[1], types_seen[2], types_seen[3], types_seen[4], types_seen[5], types_seen[6],
           types_seen[7], types_seen[8], types_seen[9]);
    for (i = 1; i <= 9; i++)
        if (!types_seen[i])
            die("corpus is missing a packet type");
    fw_build(&F);
    for (it = 0; it < iters; it++) {
        if ((it & 31u) == 0) {
            if (!healthy(&F)) {
                fw_free(&F);
                fw_build(&F);
                S.rebuilds++;
            }
            fw_tick(&F, &r);
        }
        mode = (int)rng_below(&r, 100);
        src = dst = NULL;
        if (mode < 8) {
            len = rng_below(&r, 1300);
            for (i = 0; i < (int)len; i++)
                b[i] = (uint8_t)rng_next(&r);
            if (len >= 3 && rng_below(&r, 2)) {
                b[0] = 0x5A;
                b[1] = 0x54;
                b[2] = NXN_VERSION;
            }
            src = rand_ep(&F, &r);
            dst = rand_ep(&F, &r);
            S.rand_pkts++;
        } else if (mode < 25) {
            len = structured(&F, &r, b, &src, &dst);
            S.struct_pkts++;
        } else {
            const hq *o = &corpus[rng_below(&r, (uint32_t)ncorpus)];
            memcpy(b, o->buf, o->len);
            len = o->len;
            src = ep_at(&F, o->sip, o->sport);
            dst = ep_at(&F, o->dip, o->dport);
            if (!dst || rng_below(&r, 20) == 0)
                dst = rand_ep(&F, &r);
            if (!src || rng_below(&r, 30) == 0)
                src = rand_ep(&F, &r);
            if (len >= NXN_MIN && (b[3] == NXN_T_CHALLENGE || b[3] == NXN_T_WELCOME || b[3] == NXN_T_REJECT) &&
                rng_below(&r, 2)) {
                src = F.host;
                dst = F.sh;
            }
            if (rng_below(&r, 10) == 0) {
                retag(&F, &r, b, len, src, dst, 1);
                S.raw_pkts++;
            } else {
                len = mutate(&r, b, len);
                if (rng_below(&r, 100) < 65)
                    retag(&F, &r, b, len, src, dst, 0);
                S.mut_pkts++;
            }
        }
        nxn_receive(dst->n, src->ip, src->port, b, len);
        S.delivered++;
        direct(&F, b, len);
        fuzz_chat(&chat_rng);
        if ((it & 15u) == 0)
            fuzz_code(&r);
        S.iters++;
    }
    fw_free(&F);
    free(corpus);
    printf("net_fuzz: %llu iterations (seed %llu): %llu mutated, %llu replayed-with-fresh-tag, %llu structured, "
           "%llu random; %llu retagged; %llu world rebuilds\n",
           (unsigned long long)S.iters, (unsigned long long)seed, (unsigned long long)S.mut_pkts,
           (unsigned long long)S.raw_pkts, (unsigned long long)S.struct_pkts, (unsigned long long)S.rand_pkts,
           (unsigned long long)S.retagged, (unsigned long long)S.rebuilds);
    printf("net_fuzz: rx %llu; dropped size %llu header %llu length %llu tag %llu source %llu session %llu replay %llu "
           "decode %llu rate %llu hello %llu; bad messages %llu; kicks %llu\n",
           (unsigned long long)S.rx, (unsigned long long)S.drop_size, (unsigned long long)S.drop_header,
           (unsigned long long)S.drop_length, (unsigned long long)S.drop_tag, (unsigned long long)S.drop_source,
           (unsigned long long)S.drop_session, (unsigned long long)S.drop_replay, (unsigned long long)S.drop_decode,
           (unsigned long long)S.drop_rate, (unsigned long long)S.drop_hello_rate,
           (unsigned long long)S.bad_messages, (unsigned long long)S.kicks);
    printf("net_fuzz: delivered to scripts: %llu messages, %llu spawns, %llu vars, %llu map changes; shadow joins %llu\n",
           (unsigned long long)S.msgs, (unsigned long long)S.spawns, (unsigned long long)S.vars,
           (unsigned long long)S.maps, (unsigned long long)S.shadow_joins);
    printf("net_fuzz: direct decoder accepts: hello %llu challenge %llu join %llu welcome %llu reject %llu ctl %llu "
           "data %llu sync %llu sys %llu msg %llu var %llu snap/delta %llu; join codes %llu/%llu\n",
           (unsigned long long)S.dec_ok[0], (unsigned long long)S.dec_ok[1], (unsigned long long)S.dec_ok[2],
           (unsigned long long)S.dec_ok[3], (unsigned long long)S.dec_ok[4], (unsigned long long)S.dec_ok[5],
           (unsigned long long)S.dec_ok[6], (unsigned long long)S.dec_ok[7], (unsigned long long)S.dec_ok[8],
           (unsigned long long)S.dec_ok[9], (unsigned long long)S.dec_ok[10], (unsigned long long)S.dec_ok[11],
           (unsigned long long)S.codes_ok, (unsigned long long)S.codes);
    return 0;
}
