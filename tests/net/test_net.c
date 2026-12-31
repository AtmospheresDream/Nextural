#include "harness.h"
#define NX_LUAU_NET_NAMESPACED
#include "../../src/loader/mod_coop.h"
#include "../../src/loader/mod_coop_breakables.h"

#include <signal.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static int g_checks, g_fails;

#define CHECK(c)                                                                                                     \
    do {                                                                                                             \
        g_checks++;                                                                                                  \
        if (!(c)) {                                                                                                  \
            g_fails++;                                                                                               \
            fprintf(stderr, "%s:%d: check failed: %s\n", __FILE__, __LINE__, #c);                                    \
        }                                                                                                            \
    } while (0)

#define Z26 "0000000000" "0000000000" "000000"
#define Z25 "0000000000" "0000000000" "00000"
#define BASE "ZT-127.0.0.1:27960-"

static void sleep_ms(long ms)
{
    struct timespec ts;
    ts.tv_sec = ms / 1000;
    ts.tv_nsec = (ms % 1000) * 1000000L;
    nanosleep(&ts, NULL);
}

static int fidx(const nx_net *n, int mod, int msg, const char *name)
{
    nx_net_msg_info mi;
    int i;
    if (nx_net_msg_info_get(n, mod, msg, &mi) != NX_NET_OK)
        return -1;
    for (i = 0; i < mi.nfields; i++)
        if (!strcmp(mi.fields[i].name, name))
            return i;
    return -1;
}

static void fill_all(const nx_net *n, nx_net_value *v)
{
    nx_net_msg_info mi;
    int i;
    memset(v, 0, sizeof(nx_net_value) * NX_NET_FIELDS_MAX);
    if (nx_net_msg_info_get(n, 0, 0, &mi) != NX_NET_OK)
        return;
    for (i = 0; i < mi.nfields; i++) {
        const char *f = mi.fields[i].name;
        if (!strcmp(f, "v")) {
            v[i].vec[0] = 1.5;
            v[i].vec[1] = -2.25;
            v[i].vec[2] = 1024.0;
        } else if (!strcmp(f, "s")) {
            v[i].str = "h\xC3\xA9llo";
            v[i].len = 6;
        } else if (!strcmp(f, "f")) {
            v[i].num = 0.5;
        } else if (!strcmp(f, "i")) {
            v[i].num = -123456;
        } else if (!strcmp(f, "a32")) {
            v[i].num = 4000000000.0;
        } else if (!strcmp(f, "a16")) {
            v[i].num = 65535;
        } else if (!strcmp(f, "a8")) {
            v[i].num = 255;
        } else if (!strcmp(f, "b")) {
            v[i].num = 1;
        }
    }
}

static int same_vals(const nx_net_value *a, const nx_net_value *b, int n)
{
    int i, k;
    for (i = 0; i < n; i++) {
        if (a[i].num != b[i].num || a[i].len != b[i].len)
            return 0;
        for (k = 0; k < 3; k++)
            if (a[i].vec[k] != b[i].vec[k])
                return 0;
        if (a[i].len && (!a[i].str || !b[i].str || memcmp(a[i].str, b[i].str, a[i].len)))
            return 0;
    }
    return 1;
}

static int same_all(const evlog *e, const nx_net_value *v)
{
    return e->last_mod == 0 && e->last_msg == 0 && e->last_n == 8 && same_vals(e->vals, v, 8);
}

static int send_seq(nx_net *n, int to, int msg, uint32_t s)
{
    nx_net_value v;
    memset(&v, 0, sizeof v);
    v.num = (double)s;
    return nx_net_send(n, 0, to, msg, &v, 1);
}

static int send_tick(nx_net *n, int mod, int to)
{
    nx_net_value v;
    memset(&v, 0, sizeof v);
    v.num = 1;
    return nx_net_send(n, mod, to, 0, &v, 1);
}

static nxn_hdr mkh(uint8_t type, uint8_t flags, uint32_t sid, const uint8_t *p, size_t len)
{
    nxn_hdr h;
    memset(&h, 0, sizeof h);
    h.type = type;
    h.flags = flags;
    h.sid = sid;
    h.payload = p;
    h.len = (uint16_t)len;
    return h;
}

static nxn_wr wr(uint8_t *p, size_t cap)
{
    nxn_wr w;
    w.p = p;
    w.cap = cap;
    w.n = 0;
    w.bad = 0;
    return w;
}

static void test_frame(void)
{
    uint8_t key[16], key2[16], pl[NX_NET_PAYLOAD_MAX], buf[1300], tmp[1300];
    nxn_hdr h, o;
    size_t len, i;
    int b, all;
    for (i = 0; i < 16; i++) {
        key[i] = (uint8_t)(i * 13 + 1);
        key2[i] = key[i];
    }
    key2[5] ^= 0x20;
    for (i = 0; i < sizeof pl; i++)
        pl[i] = (uint8_t)(i * 7 + 3);
    memset(&o, 0, sizeof o);
    h = mkh(NXN_T_DATA, 1, 0xA1B2C3D4u, pl, NX_NET_PAYLOAD_MAX);
    h.epoch = 3;
    h.seq = 65535;
    h.ack = 1234;
    h.ack_bits = 0x80000001u;
    len = nxn_build(key, &h, buf);
    CHECK(len == NXN_HDR + NX_NET_PAYLOAD_MAX + NXN_TAG);
    CHECK(buf[0] == 'Z' && buf[1] == 'T' && buf[2] == 1);
    CHECK(nxn_parse(key, buf, len, &o) == 0);
    CHECK(o.type == NXN_T_DATA && o.flags == 1 && o.epoch == 3 && o.sid == 0xA1B2C3D4u && o.seq == 65535 &&
          o.ack == 1234 && o.ack_bits == 0x80000001u && o.len == NX_NET_PAYLOAD_MAX &&
          !memcmp(o.payload, pl, NX_NET_PAYLOAD_MAX));
    CHECK(nxn_parse(key2, buf, len, &o) == 4);
    CHECK(nxn_parse(key, buf, len - 1, &o) == 3);
    CHECK(nxn_parse(key, NULL, len, &o) == 1);
    CHECK(nxn_parse(key, buf, NXN_MIN - 1, &o) == 1);
    CHECK(nxn_parse(key, buf, NX_NET_DGRAM_MAX + 1, &o) == 1);
    h = mkh(NXN_T_ACK, 0, 9, NULL, 0);
    len = nxn_build(key, &h, buf);
    CHECK(len == NXN_MIN && nxn_parse(key, buf, len, &o) == 0 && o.len == 0);
    for (b = NXN_T_HELLO; b <= NXN_T_BYE; b++) {
        h = mkh((uint8_t)b, 0, 9, pl, 3);
        len = nxn_build(key, &h, buf);
        CHECK(nxn_parse(key, buf, len, &o) == 0 && o.type == b);
    }
    h = mkh(NXN_T_DATA, 0, 77, pl, 40);
    len = nxn_build(key, &h, buf);
    all = 1;
    for (i = 0; i < len * 8; i++) {
        memcpy(tmp, buf, len);
        tmp[i / 8] ^= (uint8_t)(1u << (i % 8));
        if (nxn_parse(key, tmp, len, &o) == 0)
            all = 0;
    }
    CHECK(all);
    memcpy(tmp, buf, len);
    tmp[0] ^= 1;
    CHECK(nxn_parse(key, tmp, len, &o) == 2);
    memcpy(tmp, buf, len);
    tmp[2] = 2;
    CHECK(nxn_parse(key, tmp, len, &o) == 2);
    memcpy(tmp, buf, len);
    tmp[3] = 0;
    CHECK(nxn_parse(key, tmp, len, &o) == 2);
    tmp[3] = 10;
    CHECK(nxn_parse(key, tmp, len, &o) == 2);
    memcpy(tmp, buf, len);
    tmp[16] = 2;
    CHECK(nxn_parse(key, tmp, len, &o) == 2);
    tmp[16] = 0x80;
    CHECK(nxn_parse(key, tmp, len, &o) == 2);
    memcpy(tmp, buf, len);
    tmp[18] = 41;
    CHECK(nxn_parse(key, tmp, len, &o) == 3);
    memset(tmp, 0, sizeof tmp);
    tmp[0] = 'Z';
    tmp[1] = 'T';
    tmp[2] = 1;
    tmp[3] = NXN_T_DATA;
    tmp[18] = (uint8_t)(1101 & 255);
    tmp[19] = (uint8_t)(1101 >> 8);
    CHECK(nxn_parse(key, tmp, 1129, &o) == 3);
    tmp[18] = (uint8_t)(1172 & 255);
    tmp[19] = (uint8_t)(1172 >> 8);
    CHECK(nxn_parse(key, tmp, 1200, &o) == 3);
}

static void test_window(void)
{
    nxn_win w;
    memset(&w, 0, sizeof w);
    CHECK(nxn_win_ok(&w, 100, 32) && nxn_win_newer(&w, 100));
    nxn_win_mark(&w, 100);
    CHECK(!nxn_win_ok(&w, 100, 32));
    CHECK(nxn_win_ok(&w, 99, 32) && !nxn_win_newer(&w, 99));
    nxn_win_mark(&w, 99);
    CHECK(!nxn_win_ok(&w, 99, 32));
    CHECK(nxn_win_ok(&w, 101, 32));
    CHECK(nxn_win_ok(&w, 100 - 31, 32));
    CHECK(!nxn_win_ok(&w, 100 - 32, 32));
    CHECK(!nxn_win_ok(&w, 100 - 1000, 32));
    memset(&w, 0, sizeof w);
    nxn_win_mark(&w, 65530);
    CHECK(nxn_win_newer(&w, 3) && nxn_win_ok(&w, 3, 32));
    nxn_win_mark(&w, 3);
    CHECK(!nxn_win_ok(&w, 65530, 32));
    CHECK(nxn_win_ok(&w, 65531, 32));
    CHECK(!nxn_win_newer(&w, 2) && nxn_win_newer(&w, 4));
    CHECK(!nxn_win_ok(&w, (uint16_t)(3 + 40000), 32));
    nxn_win_mark(&w, 103);
    CHECK(!nxn_win_ok(&w, 3, 32) && nxn_win_ok(&w, 102, 32));
    nxn_win_mark(&w, 102);
    nxn_win_mark(&w, 102);
    CHECK(!nxn_win_ok(&w, 102, 32) && nxn_win_ok(&w, 101, 32));
}

static void test_frame_limits(void)
{
    uint8_t payload[NX_NET_PAYLOAD_MAX + 1] = {0}, out[NX_NET_DGRAM_MAX] = {0}, key[16] = {0};
    nxn_hdr h = mkh(NXN_T_HELLO, 0, 0, payload, sizeof payload);
    nxn_hello_p hello;
    CHECK(nxn_build(key, &h, out) == 0 && !out[0]);
    CHECK(!nxn_dec_hello(&h, NXN_MIN + sizeof payload, &hello));
    h.len = 17;
    CHECK(!nxn_dec_hello(&h, NXN_HELLO_MIN, &hello));
}

static void test_bucket(void)
{
    nxn_bucket b;
    int i, ok = 1;
    nxn_bucket_init(&b, 60, 1000);
    for (i = 0; i < 60; i++) {
        ok &= nxn_bucket_has(&b, 1, 1000);
        nxn_bucket_take(&b, 1);
    }
    CHECK(ok);
    CHECK(!nxn_bucket_has(&b, 1, 1000));
    CHECK(!nxn_bucket_has(&b, 1, 1016));
    CHECK(nxn_bucket_has(&b, 1, 1017));
    CHECK(nxn_bucket_has(&b, 1, 500));
    CHECK(nxn_bucket_has(&b, 60, 1000000) && !nxn_bucket_has(&b, 61, 1000000));
    CHECK(!nxn_bucket_has(&b, UINT64_MAX, 2000000));
    nxn_bucket_take(&b, UINT64_MAX);
    CHECK(!nxn_bucket_has(&b, 1, 2000000));
}

static void test_utf8(void)
{
    static const struct {
        const char *s;
        size_t n;
        int ok;
    } t[] = {{"", 0, 1},
             {"abc", 3, 1},
             {"\xC3\xA9", 2, 1},
             {"\xE2\x82\xAC", 3, 1},
             {"\xF0\x9F\x98\x80", 4, 1},
             {"\xF4\x8F\xBF\xBF", 4, 1},
             {"\xEF\xBF\xBF", 3, 1},
             {"\xC0\x80", 2, 0},
             {"\xC1\xBF", 2, 0},
             {"\xE0\x80\x80", 3, 0},
             {"\xE0\x9F\xBF", 3, 0},
             {"\xF0\x8F\xBF\xBF", 4, 0},
             {"\xED\xA0\x80", 3, 0},
             {"\xED\xBF\xBF", 3, 0},
             {"\xF4\x90\x80\x80", 4, 0},
             {"\xF5\x80\x80\x80", 4, 0},
             {"\x80", 1, 0},
             {"\xBF", 1, 0},
             {"\xC3", 1, 0},
             {"\xE2\x82", 2, 0},
             {"\xF0\x9F\x98", 3, 0},
             {"a\0b", 3, 0},
             {"\xC3\x28", 2, 0},
             {"\xFF", 1, 0},
             {"\xFE", 1, 0}};
    size_t i;
    for (i = 0; i < sizeof t / sizeof t[0]; i++)
        CHECK(nxn_utf8_ok((const uint8_t *)t[i].s, t[i].n) == t[i].ok);
    CHECK(!nxn_utf8_ok(NULL, 1));
    CHECK(nxn_utf8_ok(NULL, 0));
}

static void test_join_code(void)
{
    static const char *const rej[] = {"",
                                      "ZT-",
                                      "ZT-127.0.0.1:27960",
                                      BASE,
                                      "XT-127.0.0.1:27960-" Z26,
                                      "ZT_127.0.0.1:27960-" Z26,
                                      "ZT-127.0.0.1-27960-" Z26,
                                      "ZT-127.0.0:27960-" Z26,
                                      "ZT-256.0.0.1:27960-" Z26,
                                      "ZT-127.0.0.01:27960-" Z26,
                                      "ZT-0.0.0.1:27960-" Z26,
                                      "ZT-224.0.0.1:27960-" Z26,
                                      "ZT-127.0.0.1:0-" Z26,
                                      "ZT-127.0.0.1:65536-" Z26,
                                      "ZT-127.0.0.1:027960-" Z26,
                                      "ZT-127.0.0.1:279600-" Z26,
                                      "ZT-1270.0.0.1:27960-" Z26,
                                      "ZT--127.0.0.1:27960-" Z26,
                                      "ZT-127.0.0.1:27960 -" Z26,
                                      BASE Z25,
                                      BASE Z26 "0",
                                      BASE Z25 "U",
                                      BASE Z25 "1",
                                      BASE Z25 "-",
                                      BASE Z26 " ",
                                      BASE Z26 Z26};
    uint8_t key[16], k2[16];
    uint32_t ip, ip2;
    uint16_t port, port2;
    char code[NX_NET_JOIN_CODE_MAX + 1], alt[NX_NET_JOIN_CODE_MAX + 1];
    rng_t r;
    size_t i, k;
    int it, ok = 1, aliased = 0;
    r.s = 42;
    for (it = 0; it < 2000; it++) {
        rng_fill(&r, key, 16);
        ip = ((1u + rng_below(&r, 223)) << 24) | (uint32_t)(rng_next(&r) & 0xFFFFFFu);
        port = (uint16_t)(1u + rng_below(&r, 65535));
        if (nx_net_join_code_format(ip, port, key, code) != NX_NET_OK ||
            nx_net_join_code_parse(code, strlen(code), &ip2, &port2, k2) != NX_NET_OK || ip2 != ip || port2 != port ||
            memcmp(k2, key, 16)) {
            ok = 0;
            continue;
        }
        memcpy(alt, code, sizeof code);
        for (k = 0; alt[k]; k++) {
            if (alt[k] >= 'A' && alt[k] <= 'Z')
                alt[k] = (char)(alt[k] - 'A' + 'a');
        }
        for (k = strlen(alt) - 26; alt[k]; k++) {
            if (alt[k] == '0') {
                alt[k] = (k & 1) ? 'O' : 'o';
                aliased++;
            } else if (alt[k] == '1') {
                alt[k] = (k % 3 == 0) ? 'I' : ((k % 3 == 1) ? 'l' : 'L');
                aliased++;
            }
        }
        if (nx_net_join_code_parse(alt, strlen(alt), &ip2, &port2, k2) != NX_NET_OK || ip2 != ip || port2 != port ||
            memcmp(k2, key, 16))
            ok = 0;
    }
    CHECK(ok);
    CHECK(aliased > 0);
    memset(key, 0, 16);
    CHECK(nx_net_join_code_format(LOOPBACK, 27960, key, code) == NX_NET_OK && !strcmp(code, BASE Z26));
    memset(key, 0xFF, 16);
    CHECK(nx_net_join_code_format(0xFFFFFFFEu, 65535, key, code) == NX_NET_OK && strlen(code) <= 64);
    CHECK(nx_net_join_code_format(LOOPBACK, 0, key, code) == NX_NET_E_ARG);
    CHECK(nx_net_join_code_format(LOOPBACK, 1, NULL, code) == NX_NET_E_ARG);
    for (i = 0; i < sizeof rej / sizeof rej[0]; i++) {
        int rr = nx_net_join_code_parse(rej[i], strlen(rej[i]), &ip2, &port2, k2);
        CHECK(rr == NX_NET_E_CODE);
        if (rr != NX_NET_E_CODE)
            fprintf(stderr, "  accepted: %s\n", rej[i]);
    }
    CHECK(nx_net_join_code_parse(BASE Z26, strlen(BASE Z26) - 1, &ip2, &port2, k2) == NX_NET_E_CODE);
    CHECK(nx_net_join_code_parse(NULL, 10, &ip2, &port2, k2) == NX_NET_E_CODE);
    CHECK(nx_net_join_code_parse(BASE Z26, strlen(BASE Z26), NULL, &port2, k2) == NX_NET_E_CODE);
    memcpy(alt, BASE Z26, sizeof(BASE Z26));
    alt[20] = 0;
    CHECK(nx_net_join_code_parse(alt, strlen(BASE Z26), &ip2, &port2, k2) == NX_NET_E_CODE);
    CHECK(nx_net_join_code_parse(BASE Z26, strlen(BASE Z26), &ip2, &port2, k2) == NX_NET_OK && ip2 == LOOPBACK &&
          port2 == 27960);
}

static nx_net *solo(const nx_net_field *f, int nf, int reliable)
{
    static const char *const ids[] = {"solo"};
    static const unsigned char net[] = {1};
    nx_net_config c;
    nx_net *n;
    memset(&c, 0, sizeof c);
    c.nmods = 1;
    c.mod_ids = ids;
    c.mod_net = net;
    n = nx_net_create(&c);
    if (n)
        (void)nx_net_define(n, 0, "pair", f, nf, reliable, 0);
    return n;
}

static void test_registry(void)
{
    static const char *const ids1[] = {"x"};
    static const char *const ids0[] = {""};
    evlog ev;
    nx_net *n, *n2, *n3, *s1, *s2, *s3, *s4;
    nx_net_field f1[1] = {{"x", NX_NET_U8}};
    nx_net_field dup[2] = {{"x", NX_NET_U8}, {"x", NX_NET_U16}};
    nx_net_field badt[1] = {{"x", (nx_net_type)9}};
    nx_net_field badn[1] = {{"a b", NX_NET_U8}};
    nx_net_field ba[2] = {{"b", NX_NET_U8}, {"a", NX_NET_U16}};
    nx_net_field ab[2] = {{"a", NX_NET_U16}, {"b", NX_NET_U8}};
    nx_net_field ab32[2] = {{"a", NX_NET_U32}, {"b", NX_NET_U8}};
    nx_net_field many[33];
    char names[33][16];
    nx_net_msg_info mi;
    nx_net_config cfg;
    uint8_t h1[32], h2[32], h3[32], h4[32];
    int i, ok = 1;
    memset(&ev, 0, sizeof ev);
    n = mk_net(&ev, "m", "b", 4, 0);
    CHECK(n != NULL);
    if (!n)
        return;
    for (i = 0; i < 33; i++) {
        snprintf(names[i], sizeof names[i], "f%d", i);
        many[i].name = names[i];
        many[i].type = NX_NET_U8;
    }
    CHECK(nx_net_define(NULL, 0, "m", f1, 1, 0, 0) == NX_NET_E_ARG);
    CHECK(nx_net_define(n, 1, "m", f1, 1, 0, 0) == NX_NET_E_MOD);
    CHECK(nx_net_define(n, 4, "m", f1, 1, 0, 0) == NX_NET_E_MOD);
    CHECK(nx_net_define(n, -1, "m", f1, 1, 0, 0) == NX_NET_E_MOD);
    CHECK(nx_net_define(n, 0, "Bad", f1, 1, 0, 0) == NX_NET_E_NAME);
    CHECK(nx_net_define(n, 0, "", f1, 1, 0, 0) == NX_NET_E_NAME);
    CHECK(nx_net_define(n, 0, NULL, f1, 1, 0, 0) == NX_NET_E_NAME);
    CHECK(nx_net_define(n, 0, "9x", f1, 1, 0, 0) == NX_NET_E_NAME);
    CHECK(nx_net_define(n, 0, "a-b", f1, 1, 0, 0) == NX_NET_E_NAME);
    CHECK(nx_net_define(n, 0, "abcdefghijabcdefghijabcdefghijabc", f1, 1, 0, 0) == NX_NET_E_NAME);
    CHECK(nx_net_define(n, 0, "all", f1, 1, 0, 0) == NX_NET_E_DUP);
    CHECK(nx_net_define(n, 0, "z1", dup, 2, 0, 0) == NX_NET_E_FIELD);
    CHECK(nx_net_define(n, 0, "z2", badt, 1, 0, 0) == NX_NET_E_FIELD);
    CHECK(nx_net_define(n, 0, "z3", badn, 1, 0, 0) == NX_NET_E_FIELD);
    CHECK(nx_net_define(n, 0, "z4", many, 33, 0, 0) == NX_NET_E_FIELD);
    CHECK(nx_net_define(n, 0, "z5", NULL, 1, 0, 0) == NX_NET_E_FIELD);
    CHECK(nx_net_define(n, 0, "z6", f1, -1, 0, 0) == NX_NET_E_FIELD);
    CHECK(nx_net_define(n, 2, "wide", many, 32, 0, 0) == 1);
    CHECK(nx_net_define(n, 2, "empty", NULL, 0, 1, 0) == 2);
    for (i = 1; i < 16; i++) {
        char nm[16];
        snprintf(nm, sizeof nm, "m%d", i);
        ok &= nx_net_define(n, 3, nm, f1, 1, 0, 0) == i;
    }
    CHECK(ok);
    CHECK(nx_net_define(n, 3, "over", f1, 1, 0, 0) == NX_NET_E_FULL);
    CHECK(nx_net_find(n, 0, "rel") == 1 && nx_net_find(n, 0, "nope") == -1 && nx_net_find(n, 1, "x") == -1);
    CHECK(nx_net_find(n, 2, "wide") == 1 && nx_net_find(NULL, 0, "rel") == -1);
    CHECK(nx_net_msg_info_get(n, 0, 0, &mi) == NX_NET_OK && mi.nfields == 8 && !strcmp(mi.fields[0].name, "a16") &&
          !strcmp(mi.fields[1].name, "a32") && !strcmp(mi.fields[2].name, "a8") && !strcmp(mi.fields[7].name, "v") &&
          mi.fields[7].type == NX_NET_VEC3 && !mi.reliable && !mi.rpc);
    CHECK(nx_net_msg_info_get(n, 0, 1, &mi) == NX_NET_OK && mi.reliable && !mi.rpc);
    CHECK(nx_net_msg_info_get(n, 0, 4, &mi) == NX_NET_OK && mi.rpc);
    CHECK(nx_net_msg_info_get(n, 0, 99, &mi) == NX_NET_E_ARG && nx_net_msg_info_get(n, 1, 0, &mi) == NX_NET_E_ARG);
    n2 = mk_net(&ev, "m", "b", 4, 0);
    n3 = mk_net(&ev, "m", "b", 4, 1);
    CHECK(n2 && n3);
    if (n2 && n3) {
        nxn_set_tap(n2, NULL, NULL, 1);
        nx_net_schema_hash(n2, h1);
        nx_net_schema_hash(n3, h2);
        CHECK(memcmp(h1, h2, 32) != 0);
        CHECK(nx_net_host(n2, LOOPBACK, 0, "h", "../x", 1) == NX_NET_E_ARG);
        CHECK(nx_net_host(n2, LOOPBACK, 0, "h", NULL, 1) == NX_NET_E_ARG);
        CHECK(nx_net_host(n2, LOOPBACK, 0, "h", "map01", 1) == NX_NET_OK);
        CHECK(nx_net_host(n2, LOOPBACK, 0, "h", "map01", 1) == NX_NET_E_STATE);
        CHECK(nx_net_define(n2, 2, "late", f1, 1, 0, 0) == NX_NET_E_STATE);
        nx_net_schema_hash(n2, h3);
        CHECK(!memcmp(h1, h3, 32));
        nx_net_leave(n2);
        CHECK(nx_net_state_get(n2) == NX_NET_NONE);
    }
    s1 = solo(ba, 2, 0);
    s2 = solo(ab, 2, 0);
    s3 = solo(ab32, 2, 0);
    s4 = solo(ab, 2, 1);
    CHECK(s1 && s2 && s3 && s4);
    if (s1 && s2 && s3 && s4) {
        nx_net_schema_hash(s1, h1);
        nx_net_schema_hash(s2, h2);
        nx_net_schema_hash(s3, h3);
        nx_net_schema_hash(s4, h4);
        CHECK(!memcmp(h1, h2, 32) && memcmp(h1, h3, 32) && memcmp(h1, h4, 32));
    }
    nx_net_destroy(s1);
    nx_net_destroy(s2);
    nx_net_destroy(s3);
    nx_net_destroy(s4);
    memset(&cfg, 0, sizeof cfg);
    CHECK(nx_net_create(NULL) == NULL);
    cfg.max_peers = 1;
    CHECK(nx_net_create(&cfg) == NULL);
    cfg.max_peers = NX_NET_PEERS_MAX + 1;
    CHECK(nx_net_create(&cfg) == NULL);
    cfg.max_peers = 0;
    cfg.nmods = -1;
    CHECK(nx_net_create(&cfg) == NULL);
    cfg.nmods = 257;
    cfg.mod_ids = ids1;
    CHECK(nx_net_create(&cfg) == NULL);
    cfg.nmods = 1;
    cfg.mod_ids = NULL;
    CHECK(nx_net_create(&cfg) == NULL);
    cfg.mod_ids = ids0;
    CHECK(nx_net_create(&cfg) == NULL);
    nx_net_destroy(n);
    nx_net_destroy(n2);
    nx_net_destroy(n3);
}

static size_t mk_welcome(uint8_t *b, int self, int count, int id1, int id2, const char *map, size_t extra)
{
    nxn_wr w = wr(b, 512);
    uint8_t nonce[16];
    size_t ml = strlen(map);
    memset(nonce, 7, 16);
    nxn_wbytes(&w, nonce, 16);
    nxn_wbytes(&w, nonce, 16);
    nxn_w8(&w, (uint32_t)self);
    nxn_w8(&w, (uint32_t)count);
    nxn_w8(&w, (uint32_t)id1);
    nxn_w8(&w, 4);
    nxn_wbytes(&w, "host", 4);
    if (count > 1) {
        nxn_w8(&w, (uint32_t)id2);
        nxn_w8(&w, 2);
        nxn_wbytes(&w, "p1", 2);
    }
    nxn_w8(&w, (uint32_t)ml);
    nxn_wbytes(&w, map, ml);
    nxn_w8(&w, 3);
    nxn_w64(&w, 99);
    while (extra--)
        nxn_w8(&w, 0);
    return w.n;
}

static void test_dec_details(void)
{
    static nx_net_about many[NX_NET_MODS_MAX];
    nxn_reject_p rp;
    nxn_hdr h;
    uint8_t p[17 + NX_NET_DETAIL_MAX + 1] = {0};
    size_t len = nxn_write_rows(h_about, 4, p + 17);
    p[16] = NXN_REJ_MODS;
    h = mkh(NXN_T_REJECT, 0, 5, p, 17 + len);
    CHECK(len == 120 && nxn_dec_reject(&h, &rp) && rp.detail == p + 17 && rp.detail_len == len);
    for (size_t cut = 17; cut < 17 + len; cut++) {
        h = mkh(NXN_T_REJECT, 0, 5, p, cut);
        CHECK(!nxn_dec_reject(&h, &rp) || cut == 17 || cut == 19 || cut == 47 || cut == 64 || cut == 87);
    }
    h = mkh(NXN_T_REJECT, 0, 5, p, 17 + len);
    p[17] = 3;
    CHECK(!nxn_dec_reject(&h, &rp));
    p[17] = 5;
    CHECK(nxn_dec_reject(&h, &rp));
    p[20] = 'z';
    CHECK(!nxn_dec_reject(&h, &rp));
    p[20] = 'A';
    CHECK(!nxn_dec_reject(&h, &rp));
    p[20] = 'a';
    p[38] = '\n';
    CHECK(!nxn_dec_reject(&h, &rp));
    p[38] = 'A';
    p[35] = 2;
    CHECK(!nxn_dec_reject(&h, &rp));
    p[35] = 0;
    CHECK(nxn_dec_reject(&h, &rp));
    p[16] = NXN_REJ_FULL;
    CHECK(!nxn_dec_reject(&h, &rp));
    for (int i = 0; i < NX_NET_MODS_MAX; i++) {
        snprintf(many[i].id, sizeof many[i].id, "m%03d", i);
        memset(many[i].title, 'W', NX_NET_TITLE_MAX);
    }
    len = nxn_write_rows(many, 20, p + 17);
    CHECK(len == 2 + 20 * (5 + 11 + 33) && p[17] == 20);
    len = nxn_write_rows(many, 21, p + 17);
    CHECK(len == 2 + 21 * (5 + 11 + 1) && p[17] == 21);
    len = nxn_write_rows(many, NX_NET_MODS_MAX, p + 17);
    p[16] = NXN_REJ_MODS;
    h = mkh(NXN_T_REJECT, 0, 5, p, 17 + len);
    CHECK(len == 2 + 58 * 17 && !p[17] && p[18] == 1 && nxn_dec_reject(&h, &rp));
    memset(p, 0, sizeof p);
    p[16] = NXN_REJ_VERSION;
    for (size_t n = 0; n < 12; n++) {
        h = mkh(NXN_T_REJECT, 0, 5, p, 17 + n);
        CHECK(nxn_dec_reject(&h, &rp) == (!n || n == 8));
    }
    p[16] = NXN_REJ_ORDER;
    for (int i = 0; i < NX_NET_MODS_MAX; i++)
        p[17 + i] = (uint8_t)(255 - i);
    h = mkh(NXN_T_REJECT, 0, 5, p, 17 + NX_NET_MODS_MAX);
    CHECK(nxn_dec_reject(&h, &rp) && rp.detail_len == NX_NET_MODS_MAX);
    for (int i = 0; i < 255; i++)
        p[17 + i] = (uint8_t)(254 - i);
    h = mkh(NXN_T_REJECT, 0, 5, p, 17 + 255);
    CHECK(nxn_dec_reject(&h, &rp) && rp.detail_len == 255);
    h = mkh(NXN_T_REJECT, 0, 5, p, 17 + 254);
    CHECK(!nxn_dec_reject(&h, &rp));
    p[17] = 0;
    h = mkh(NXN_T_REJECT, 0, 5, p, 17 + 255);
    CHECK(!nxn_dec_reject(&h, &rp));
    h = mkh(NXN_T_REJECT, 0, 5, p, 17);
    CHECK(!nxn_dec_reject(&h, &rp));
    h = mkh(NXN_T_REJECT, 0, 5, p, 18);
    CHECK(nxn_dec_reject(&h, &rp));
}

static void test_decoders(void)
{
    evlog ev;
    nx_net *n = mk_net(&ev, "m", "b", 4, 0);
    const nxn_msg *all, *blob;
    nx_net_value v[NX_NET_FIELDS_MAX], d[NX_NET_FIELDS_MAX], t[NX_NET_FIELDS_MAX];
    uint8_t buf[NX_NET_PAYLOAD_MAX + 64], tmp[NX_NET_PAYLOAD_MAX + 64];
    char big[200];
    size_t len, k, wl;
    int ok, fb, ff, fs, fv, fi, f8, f16, f32;
    volatile double zero = 0.0;
    nxn_hdr h;
    nxn_welcome_p wp;
    nxn_join_p jp;
    nxn_reject_p rp;
    nxn_data_p dp;
    nxn_var_p vp;
    nxn_snap_p sp;
    nxn_delta_p de;
    nxn_sys_p sy;
    nxn_hello_p hp;
    nxn_wr w;
    nx_net_var var;
    nxn_challenge_p challenge;
    uint32_t val;
    int has;
    memset(&ev, 0, sizeof ev);
    CHECK(n != NULL);
    if (!n)
        return;
    all = &n->mods[0].msgs[0];
    blob = &n->mods[0].msgs[3];
    fill_all(n, v);
    CHECK(nxn_encode_msg(all, v, 8, buf, sizeof buf, &len) && len == 35);
    CHECK(nxn_decode_msg(all, buf, len, d) && same_vals(v, d, 8));
    ok = 1;
    for (k = 0; k < len; k++)
        ok &= !nxn_decode_msg(all, buf, k, d);
    CHECK(ok);
    buf[len] = 0;
    CHECK(!nxn_decode_msg(all, buf, len + 1, d));
    fb = fidx(n, 0, 0, "b");
    ff = fidx(n, 0, 0, "f");
    fs = fidx(n, 0, 0, "s");
    fv = fidx(n, 0, 0, "v");
    fi = fidx(n, 0, 0, "i");
    f8 = fidx(n, 0, 0, "a8");
    f16 = fidx(n, 0, 0, "a16");
    f32 = fidx(n, 0, 0, "a32");
    CHECK(fb == 3 && ff == 4 && fs == 6 && fv == 7 && fi == 5 && f8 == 2 && f16 == 0 && f32 == 1);
#define BADV(field, expr)                                                                                            \
    do {                                                                                                             \
        memcpy(t, v, sizeof t);                                                                                      \
        expr;                                                                                                        \
        CHECK(!nxn_encode_msg(all, t, 8, tmp, sizeof tmp, &wl));                                                     \
        (void)field;                                                                                                 \
    } while (0)
    BADV(f8, t[f8].num = 256);
    BADV(f8, t[f8].num = -1);
    BADV(f8, t[f8].num = 1.5);
    BADV(f16, t[f16].num = 65536);
    BADV(f32, t[f32].num = 4294967296.0);
    BADV(fi, t[fi].num = 2147483648.0);
    BADV(fi, t[fi].num = -2147483649.0);
    BADV(ff, t[ff].num = 1e39);
    BADV(ff, t[ff].num = zero / zero);
    BADV(ff, t[ff].num = 1.0 / zero);
    BADV(fb, t[fb].num = 2);
    BADV(fb, t[fb].num = 0.5);
    BADV(fv, t[fv].vec[1] = -1.0 / zero);
    BADV(fs, t[fs].str = "\xC3");
    BADV(fs, t[fs].len = 2);
    BADV(fs, (t[fs].str = NULL, t[fs].len = 3));
    BADV(fs, t[fs].len = 129);
#undef BADV
    memset(big, 'a', sizeof big);
    memcpy(t, v, sizeof t);
    t[fi].num = -2147483648.0;
    t[fs].str = big;
    t[fs].len = 128;
    CHECK(nxn_encode_msg(all, t, 8, tmp, sizeof tmp, &wl) && wl == 35 - 7 + 129);
    CHECK(nxn_decode_msg(all, tmp, wl, d) && d[fi].num == -2147483648.0 && d[fs].len == 128);
    t[fs].str = NULL;
    t[fs].len = 0;
    CHECK(nxn_encode_msg(all, t, 8, tmp, sizeof tmp, &wl));
    CHECK(!nxn_encode_msg(all, v, 7, tmp, sizeof tmp, &wl));
    CHECK(!nxn_encode_msg(all, NULL, 8, tmp, sizeof tmp, &wl));
    CHECK(!nxn_encode_msg(all, v, 8, tmp, 10, &wl));
    memset(t, 0, sizeof t);
    for (k = 0; k < 7; k++) {
        t[k].str = big;
        t[k].len = 128;
    }
    CHECK(nxn_encode_msg(blob, t, 7, tmp, sizeof tmp, &wl) && wl == 903);
    CHECK(nxn_decode_msg(blob, tmp, wl, d));
    memcpy(tmp, buf, len);
    tmp[7] = 2;
    CHECK(!nxn_decode_msg(all, tmp, len, d));
    memcpy(tmp, buf, len);
    tmp[8] = 0x00;
    tmp[9] = 0x00;
    tmp[10] = 0xC0;
    tmp[11] = 0x7F;
    CHECK(!nxn_decode_msg(all, tmp, len, d));
    memcpy(tmp, buf, len);
    tmp[16] = 129;
    CHECK(!nxn_decode_msg(all, tmp, len, d));
    memcpy(tmp, buf, len);
    tmp[17] = 0xFF;
    CHECK(!nxn_decode_msg(all, tmp, len, d));
    memcpy(tmp, buf, len);
    tmp[18] = 0;
    CHECK(!nxn_decode_msg(all, tmp, len, d));
    memcpy(tmp, buf, len);
    tmp[23] = 0x00;
    tmp[24] = 0x00;
    tmp[25] = 0x80;
    tmp[26] = 0xFF;
    CHECK(!nxn_decode_msg(all, tmp, len, d));

    w = wr(tmp, sizeof tmp);
    nxn_w8(&w, 5);
    nxn_wbytes(&w, "score", 5);
    memset(&var, 0, sizeof var);
    var.type = NX_NET_VAR_NUM;
    var.num = -7.25;
    nxn_encode_var(&w, &var);
    CHECK(nxn_dec_var(tmp, w.n, &vp) && !strcmp(vp.name, "score") && vp.v.type == NX_NET_VAR_NUM && vp.v.num == -7.25);
    CHECK(!nxn_dec_var(tmp, w.n - 1, &vp));
    tmp[w.n] = 0;
    CHECK(!nxn_dec_var(tmp, w.n + 1, &vp));
    tmp[1] = 'S';
    CHECK(!nxn_dec_var(tmp, w.n, &vp));
    tmp[1] = 's';
    tmp[6] = 9;
    CHECK(!nxn_dec_var(tmp, w.n, &vp));
    tmp[6] = NX_NET_VAR_NUM;
    memset(tmp + 7, 0xFF, 8);
    CHECK(!nxn_dec_var(tmp, w.n, &vp));
    tmp[6] = NX_NET_VAR_BOOL;
    tmp[7] = 2;
    CHECK(!nxn_dec_var(tmp, 8, &vp));
    tmp[7] = 1;
    CHECK(nxn_dec_var(tmp, 8, &vp) && vp.v.type == NX_NET_VAR_BOOL && vp.v.num == 1.0);
    tmp[6] = NX_NET_VAR_STR;
    tmp[7] = 129;
    memset(tmp + 8, 'a', 129);
    CHECK(!nxn_dec_var(tmp, 8 + 129, &vp));
    tmp[7] = 128;
    CHECK(nxn_dec_var(tmp, 8 + 128, &vp) && vp.v.len == 128);
    tmp[9] = 0;
    CHECK(!nxn_dec_var(tmp, 8 + 128, &vp));
    tmp[0] = 0;
    CHECK(!nxn_dec_var(tmp, 1, &vp));

    w = wr(tmp, sizeof tmp);
    nxn_w16(&w, 5);
    nxn_w8(&w, 5);
    nxn_wbytes(&w, "crate", 5);
    nxn_w8(&w, 7);
    nxn_w32(&w, 16);
    nxn_w32(&w, (uint32_t)-40);
    nxn_w32(&w, 0);
    nxn_w16(&w, 16384);
    nxn_w16(&w, 0);
    nxn_w16(&w, 65535);
    nxn_w32(&w, 0x42970000u);
    wl = w.n;
    CHECK(nxn_dec_snap(tmp, wl, &sp) && sp.id == 5 && !strcmp(sp.kind, "crate") && sp.fields == 7 &&
          sp.st.pos[0] == 1.0f && sp.st.pos[1] == -2.5f && sp.st.ori[0] == 90.0f && sp.st.hp == 75.5f);
    ok = 1;
    for (k = 0; k < wl; k++)
        ok &= !nxn_dec_snap(tmp, k, &sp);
    CHECK(ok);
    tmp[wl] = 0;
    CHECK(!nxn_dec_snap(tmp, wl + 1, &sp));
    tmp[3] = 'C';
    CHECK(!nxn_dec_snap(tmp, wl, &sp));
    tmp[3] = 'c';
    tmp[8] = 0;
    CHECK(!nxn_dec_snap(tmp, wl, &sp));
    tmp[8] = 8;
    CHECK(!nxn_dec_snap(tmp, wl, &sp));
    tmp[8] = 7;
    tmp[0] = 0;
    CHECK(!nxn_dec_snap(tmp, wl, &sp));
    tmp[0] = 1;
    tmp[1] = 4;
    CHECK(!nxn_dec_snap(tmp, wl, &sp));
    tmp[1] = 0;
    memset(tmp + wl - 4, 0xFF, 4);
    CHECK(!nxn_dec_snap(tmp, wl, &sp));

    w = wr(tmp, sizeof tmp);
    nxn_w16(&w, 9);
    nxn_w8(&w, NXN_DELTA_REMOVED);
    CHECK(nxn_dec_delta(tmp, w.n, &de) && de.removed && de.id == 9);
    tmp[3] = 0;
    CHECK(!nxn_dec_delta(tmp, 4, &de));
    tmp[2] = 0;
    CHECK(!nxn_dec_delta(tmp, 3, &de));
    tmp[2] = 4;
    memcpy(tmp + 3, "\x00\x00\x80\x3F", 4);
    CHECK(nxn_dec_delta(tmp, 7, &de) && !de.removed && de.mask == 4 && de.st.hp == 1.0f);
    CHECK(!nxn_dec_delta(tmp, 6, &de));
    tmp[2] = 0x84;
    CHECK(!nxn_dec_delta(tmp, 7, &de));

    w = wr(tmp, sizeof tmp);
    nxn_w8(&w, 1);
    nxn_w64(&w, 1234);
    nxn_w8(&w, 5);
    nxn_wbytes(&w, "map02", 5);
    CHECK(nxn_dec_sys(NXN_SYS_MAP, tmp, w.n, &sy) && sy.epoch == 1 && sy.seed == 1234 && !strcmp(sy.map, "map02"));
    memcpy(tmp + 10, "../xx", 5);
    CHECK(!nxn_dec_sys(NXN_SYS_MAP, tmp, w.n, &sy));
    tmp[9] = 0;
    CHECK(!nxn_dec_sys(NXN_SYS_MAP, tmp, 10, &sy));
    CHECK(!nxn_dec_sys(3, tmp, w.n, &sy));
    memcpy(tmp, "\x02\x03" "bob", 5);
    CHECK(nxn_dec_sys(NXN_SYS_JOIN, tmp, 5, &sy) && sy.id == 2 && !strcmp(sy.name, "bob"));
    tmp[0] = 1;
    CHECK(!nxn_dec_sys(NXN_SYS_JOIN, tmp, 5, &sy));
    tmp[0] = NX_NET_PEERS_MAX + 1;
    CHECK(!nxn_dec_sys(NXN_SYS_JOIN, tmp, 5, &sy));
    tmp[0] = 2;
    tmp[1] = 25;
    memset(tmp + 2, 'n', 25);
    CHECK(!nxn_dec_sys(NXN_SYS_JOIN, tmp, 27, &sy));
    memcpy(tmp, "\x03\x01", 2);
    CHECK(nxn_dec_sys(NXN_SYS_LEAVE, tmp, 2, &sy) && sy.id == 3 && sy.code == 1);
    tmp[1] = NXN_BYE_COUNT;
    CHECK(!nxn_dec_sys(NXN_SYS_LEAVE, tmp, 2, &sy));
    tmp[1] = 0;
    CHECK(!nxn_dec_sys(NXN_SYS_LEAVE, tmp, 3, &sy));

    wl = mk_welcome(tmp, 2, 2, 1, 2, "map01", 0);
    h = mkh(NXN_T_WELCOME, 0, 5, tmp, wl);
    CHECK(nxn_dec_welcome(&h, &wp) && wp.self == 2 && wp.count == 2 && wp.ids[0] == 1 && wp.ids[1] == 2 &&
          !strcmp(wp.names[0], "host") && !strcmp(wp.names[1], "p1") && !strcmp(wp.map, "map01") && wp.epoch == 3 &&
          wp.seed == 99);
    ok = 1;
    for (k = 0; k < wl; k++) {
        h = mkh(NXN_T_WELCOME, 0, 5, tmp, k);
        ok &= !nxn_dec_welcome(&h, &wp);
    }
    CHECK(ok);
#define BADW(...)                                                                                                    \
    do {                                                                                                             \
        wl = mk_welcome(tmp, __VA_ARGS__);                                                                           \
        h = mkh(NXN_T_WELCOME, 0, 5, tmp, wl);                                                                       \
        CHECK(!nxn_dec_welcome(&h, &wp));                                                                            \
    } while (0)
    BADW(9, 2, 1, 2, "map01", 0);
    BADW(1, 2, 1, 2, "map01", 0);
    BADW(2, 1, 1, 2, "map01", 0);
    BADW(2, 9, 1, 2, "map01", 0);
    BADW(2, 2, 1, 1, "map01", 0);
    BADW(2, 2, 3, 2, "map01", 0);
    BADW(3, 2, 1, 2, "map01", 0);
    BADW(2, 2, 1, 9, "map01", 0);
    BADW(2, 2, 0, 2, "map01", 0);
    BADW(2, 2, 1, 2, "map01", 1);
    BADW(2, 2, 1, 2, "../x", 0);
    BADW(2, 2, 1, 2, "", 0);
#undef BADW
    wl = mk_welcome(tmp, 2, 2, 1, 2, "map01", 0);
    h = mkh(NXN_T_JOIN, 0, 5, tmp, wl);
    CHECK(!nxn_dec_welcome(&h, &wp));

    w = wr(tmp, sizeof tmp);
    memset(buf, 1, 32);
    nxn_wbytes(&w, buf, 32);
    nxn_wbytes(&w, buf, 32);
    nxn_w8(&w, 3);
    nxn_wbytes(&w, "eve", 3);
    nxn_wbytes(&w, buf, 32);
    nxn_wbytes(&w, buf, 32);
    nxn_wbytes(&w, buf, 32);
    nxn_w64(&w, UINT64_C(0xabcdef0123456789));
    nxn_w16(&w, 3);
    nxn_wbytes(&w, "abc", 3);
    nxn_w8(&w, 0);
    h = mkh(NXN_T_JOIN, 0, 5, tmp, w.n);
    CHECK(nxn_dec_join(&h, &jp) && jp.pub == tmp + 32 && !jp.proof && !jp.signature && jp.name_len == 3 && !memcmp(jp.name, "eve", 3));
    CHECK(jp.steam_id == UINT64_C(0xabcdef0123456789) && jp.ticket_len == 3 && !memcmp(jp.ticket, "abc", 3));
    h = mkh(NXN_T_JOIN, 0, 5, tmp, w.n - 1);
    CHECK(!nxn_dec_join(&h, &jp));
    tmp[w.n] = 0;
    h = mkh(NXN_T_JOIN, 0, 5, tmp, w.n + 1);
    CHECK(!nxn_dec_join(&h, &jp));
    tmp[64] = 25;
    h = mkh(NXN_T_JOIN, 0, 5, tmp, w.n + 22);
    memset(tmp + w.n, 0, 30);
    CHECK(!nxn_dec_join(&h, &jp));
    tmp[64] = 3;
    h = mkh(NXN_T_HELLO, 0, 5, tmp, w.n);
    CHECK(!nxn_dec_join(&h, &jp));

    memset(tmp, 0, 600);
    tmp[0] = 1;
    h = mkh(NXN_T_HELLO, 0, 0, tmp, 484);
    CHECK(nxn_dec_hello(&h, 512, &hp) && hp.version == 1 && !hp.name_len && !hp.build[0]);
    memcpy(tmp + 17, "\1\0\2\0\3\0\4\1\3eve", 12);
    tmp[0] = 7;
    CHECK(NXN_VERSION == 1 && NXN_HANDSHAKE_VERSION == 12 && NXN_HELLO_NAMED == 7);
    CHECK(nxn_dec_hello(&h, 512, &hp) && hp.build[0] == 1 && hp.build[1] == 2 && hp.build[2] == 3 && hp.build[3] == 260);
    CHECK(hp.name == tmp + 26 && hp.name_len == 3);
    tmp[25] = 25;
    CHECK(!nxn_dec_hello(&h, 512, &hp));
    tmp[0] = 1;
    CHECK(!nxn_dec_hello(&h, 511, &hp));
    h.sid = 1;
    CHECK(!nxn_dec_hello(&h, 512, &hp));
    h = mkh(NXN_T_HELLO, 0, 0, tmp, 16);
    CHECK(!nxn_dec_hello(&h, 512, &hp));

    w = wr(tmp, sizeof tmp);
    nxn_wbytes(&w, buf, 16);
    nxn_w32(&w, 77);
    nxn_wbytes(&w, buf, 16);
    nxn_w64(&w, UINT64_C(0xabcdef0123456789));
    nxn_wbytes(&w, buf, 32);
    h = mkh(NXN_T_CHALLENGE, 0, 77, tmp, w.n);
    CHECK(nxn_dec_challenge(&h, &challenge) && challenge.sid == 77 && challenge.nonce == tmp && challenge.cookie == tmp + 20 &&
          challenge.host_id == UINT64_C(0xabcdef0123456789) && challenge.pub == tmp + 44);
    h.sid = 78;
    CHECK(!nxn_dec_challenge(&h, &challenge));
    h = mkh(NXN_T_CHALLENGE, 0, 77, tmp, w.n - 1);
    CHECK(!nxn_dec_challenge(&h, &challenge));
    tmp[16] = 0;
    h = mkh(NXN_T_CHALLENGE, 0, 0, tmp, w.n);
    CHECK(!nxn_dec_challenge(&h, &challenge));

    memset(tmp, 9, 16);
    tmp[16] = NXN_REJ_MODS;
    h = mkh(NXN_T_REJECT, 0, 5, tmp, 17);
    CHECK(nxn_dec_reject(&h, &rp) && rp.code == NXN_REJ_MODS && !rp.detail_len);
    test_dec_details();
    h = mkh(NXN_T_REJECT, 0, 5, tmp, 17);
    tmp[16] = 0;
    CHECK(!nxn_dec_reject(&h, &rp));
    tmp[16] = NXN_REJ_COUNT;
    CHECK(!nxn_dec_reject(&h, &rp));
    tmp[16] = 1;
    h = mkh(NXN_T_REJECT, 0, 5, tmp, 16);
    CHECK(!nxn_dec_reject(&h, &rp));

    h = mkh(NXN_T_ACK, 0, 5, NULL, 0);
    CHECK(nxn_dec_ctl(&h, &has, &val) && !has);
    memcpy(tmp, "\x01\x02\x03\x04", 4);
    h = mkh(NXN_T_ACK, 0, 5, tmp, 4);
    CHECK(nxn_dec_ctl(&h, &has, &val) && has && val == 0x04030201u);
    h = mkh(NXN_T_ACK, 0, 5, tmp, 3);
    CHECK(!nxn_dec_ctl(&h, &has, &val));
    h = mkh(NXN_T_PING, 0, 5, tmp, 0);
    CHECK(!nxn_dec_ctl(&h, &has, &val));
    h = mkh(NXN_T_PING, 0, 5, tmp, 4);
    CHECK(nxn_dec_ctl(&h, &has, &val));
    tmp[0] = NXN_BYE_COUNT;
    h = mkh(NXN_T_BYE, 0, 5, tmp, 1);
    CHECK(!nxn_dec_ctl(&h, &has, &val));
    tmp[0] = NXN_BYE_KICKED;
    CHECK(nxn_dec_ctl(&h, &has, &val) && val == NXN_BYE_KICKED);
    h = mkh(NXN_T_BYE, 0, 5, tmp, 2);
    CHECK(!nxn_dec_ctl(&h, &has, &val));
    h = mkh(NXN_T_DATA, 0, 5, tmp, 4);
    CHECK(!nxn_dec_ctl(&h, &has, &val));

    memset(buf, 1, 8);
    k = put_rec(tmp, NXN_R_MSG, 2, 0, buf, 1);
    k += put_rec(tmp + k, NXN_R_RPC, 0, 4, buf, 2);
    h = mkh(NXN_T_DATA, 0, 5, tmp, k);
    CHECK(nxn_dec_data(n->mods, n->nmods, 1, &h, &dp) && dp.records == 2 && !dp.reliable);
    CHECK(!nxn_dec_data(n->mods, n->nmods, 0, &h, &dp));
    h = mkh(NXN_T_DATA, 0, 5, tmp, k - 1);
    CHECK(!nxn_dec_data(n->mods, n->nmods, 1, &h, &dp));
    h = mkh(NXN_T_DATA, 0, 5, tmp, 0);
    CHECK(nxn_dec_data(n->mods, n->nmods, 1, &h, &dp) && dp.records == 0);
    h = mkh(NXN_T_DATA, 1, 5, tmp, 1);
    CHECK(!nxn_dec_data(n->mods, n->nmods, 1, &h, &dp));
    buf[0] = 7;
    buf[1] = 1;
    k = 2 + put_rec(buf + 2, NXN_R_MSG, 2, 0, tmp + 5, 1);
    h = mkh(NXN_T_DATA, 1, 5, buf, k);
    CHECK(nxn_dec_data(n->mods, n->nmods, 0, &h, &dp) && dp.reliable && dp.rseq == 263 && dp.records == 1 &&
          dp.len == 6);
#define BADR(at_host, kind, mod, msg, blen)                                                                          \
    do {                                                                                                             \
        k = put_rec(tmp, kind, mod, msg, buf, blen);                                                                 \
        h = mkh(NXN_T_DATA, 0, 5, tmp, k);                                                                           \
        CHECK(!nxn_dec_data(n->mods, n->nmods, at_host, &h, &dp));                                                   \
    } while (0)
    memset(buf, 0, 64);
    BADR(1, NXN_R_MSG, 1, 0, 1);
    BADR(1, NXN_R_MSG, 4, 0, 1);
    BADR(1, NXN_R_MSG, 200, 0, 1);
    BADR(1, NXN_R_MSG, 0, 5, 1);
    BADR(1, NXN_R_MSG, 0, 4, 2);
    BADR(0, NXN_R_RPC, 0, 4, 2);
    BADR(1, NXN_R_RPC, 0, 0, 2);
    BADR(1, NXN_R_SYS, 0, 0, 2);
    BADR(0, NXN_R_SYS, 1, 0, 2);
    BADR(0, NXN_R_SYS, 0, 4, 2);
    BADR(1, NXN_R_SNAP, 0, 0, 2);
    BADR(1, NXN_R_VAR, 0, 0, 2);
    BADR(0, NXN_R_DELTA, 0, 1, 2);
    BADR(0, NXN_R_VAR, 1, 0, 2);
    BADR(0, 6, 0, 0, 2);
    BADR(0, 255, 0, 0, 2);
#undef BADR
    tmp[0] = NXN_R_MSG;
    tmp[1] = 2;
    tmp[2] = 0;
    tmp[3] = 9;
    tmp[4] = 0;
    h = mkh(NXN_T_DATA, 0, 5, tmp, 8);
    CHECK(!nxn_dec_data(n->mods, n->nmods, 1, &h, &dp));
    h = mkh(NXN_T_DATA, 0, 5, tmp, 4);
    CHECK(!nxn_dec_data(n->mods, n->nmods, 1, &h, &dp));
    h = mkh(NXN_T_ACK, 0, 5, tmp, 0);
    CHECK(!nxn_dec_data(n->mods, n->nmods, 1, &h, &dp));
    CHECK(nxn_ident_ok("a_9", 3, 0) && !nxn_ident_ok("_a", 2, 0) && nxn_ident_ok("_A", 2, 1) && !nxn_ident_ok("a", 0, 0));
    CHECK(nxn_map_ok("maps/arena-1.v2", 15) && !nxn_map_ok("/a", 2) && !nxn_map_ok("a/", 2) && !nxn_map_ok("a//b", 4) &&
          !nxn_map_ok("a/./b", 5) && !nxn_map_ok("a/../b", 6) && !nxn_map_ok("a b", 3) && !nxn_map_ok("..", 2));
    {
        char nm[NX_NET_PEER_NAME_MAX + 1];
        nxn_sanitize_name((const uint8_t *)"  a\x01" "b\x7F\xC3\xA9 c  ", 13, nm);
        CHECK(!strcmp(nm, "ab c"));
        nxn_sanitize_name((const uint8_t *)"\x01\x02 ", 3, nm);
        CHECK(!strcmp(nm, "player"));
        nxn_sanitize_name((const uint8_t *)"abcdefghijklmnopqrstuvwxyz0123", 30, nm);
        CHECK(strlen(nm) == 24);
    }
    nx_net_destroy(n);
}

typedef struct world {
    harness h;
    evlog ev[NX_NET_PEERS_MAX];
    hep *host;
    hep *c[NX_NET_PEERS_MAX - 1];
} world;

static world W;

static hep *w_client(world *w, int slot, const char *modset, const char *build, int variant)
{
    nx_net *n = mk_net(&w->ev[slot], modset, build, 4, variant);
    hep *e;
    if (!n) {
        fprintf(stderr, "mk_net failed\n");
        exit(2);
    }
    memset(&w->ev[slot], 0, sizeof w->ev[slot]);
    e = h_add(&w->h, n, (uint16_t)(41000 + slot), (uint64_t)(1000 + slot));
    e->ip = LOOPBACK + (uint32_t)slot;
    w->c[slot - 1] = e;
    return e;
}

static void w_init_at(world *w, int nclients, int max_peers, const char *path)
{
    nx_net *n;
    char name[16];
    int i;
    memset(w, 0, sizeof *w);
    h_init(&w->h);
    n = mk_net_at(&w->ev[0], "mods-a", "build-1", max_peers, 0, path);
    if (!n) {
        fprintf(stderr, "mk_net failed\n");
        exit(2);
    }
    w->host = h_add(&w->h, n, 41000, 7);
    CHECK(h_host(&w->h, w->host) == NX_NET_OK);
    for (i = 1; i <= nclients; i++) {
        snprintf(name, sizeof name, "p%d", i);
        CHECK(h_join(&w->h, w->host, w_client(w, i, "mods-a", "build-1", 0), name));
    }
}

static void w_init(world *w, int nclients, int max_peers)
{
    w_init_at(w, nclients, max_peers, "");
}

static void w_free(world *w)
{
    h_free(&w->h);
}

static void steps(world *w, int k, uint64_t dt)
{
    int i;
    for (i = 0; i < k; i++)
        h_step(&w->h, dt);
}

static nx_net_stats st_of(const hep *e)
{
    nx_net_stats s;
    nx_net_stats_get(e->n, &s);
    return s;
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

static void inject_raw(hep *from, hep *to, uint8_t type, uint8_t flags, uint8_t epoch, uint32_t sid,
                       const uint8_t *pl, size_t len)
{
    uint8_t buf[NX_NET_DGRAM_MAX];
    nxn_peer *p = link_to(from->n, to);
    uint16_t seq = 0;
    size_t n;
    if (p) {
        p->tx_seq = (uint16_t)(p->tx_seq + 1);
        seq = p->tx_seq;
    }
    n = craft(p && type >= NXN_T_DATA ? p->tx_key : from->n->key, type, flags, epoch, sid, seq, pl, len, buf);
    nxn_receive(to->n, from->ip, from->port, buf, n);
}

static void inject(hep *from, hep *to, uint8_t type, uint8_t flags, const uint8_t *pl, size_t len)
{
    inject_raw(from, to, type, flags, from->n->epoch, from->n->sid, pl, len);
}

typedef struct dropf {
    uint16_t sport;
    int type;
    int rel_only;
    int max;
    int dropped;
} dropf;

static int drop_fn(void *ctx, hq *p)
{
    dropf *f = (dropf *)ctx;
    int t = p->len >= NXN_MIN ? p->buf[3] : 0;
    if (f->sport && p->sport != f->sport)
        return 1;
    if (f->type && t != f->type)
        return 1;
    if (f->rel_only && !(p->len >= NXN_MIN && (p->buf[16] & 1u)))
        return 1;
    if (f->max && f->dropped >= f->max)
        return 1;
    f->dropped++;
    return 0;
}

typedef struct capf {
    uint16_t sport;
    int type;
    int got;
    hq pkt;
} capf;

static int cap_fn(void *ctx, hq *p)
{
    capf *c = (capf *)ctx;
    if (p->sport == c->sport && p->len >= NXN_MIN && p->buf[3] == c->type) {
        c->pkt = *p;
        c->got++;
    }
    return 1;
}

static uint8_t g_pl[NX_NET_PAYLOAD_MAX];

static size_t ticks_payload(int nrec)
{
    size_t o = 0;
    uint8_t x = 1;
    int i;
    for (i = 0; i < nrec; i++)
        o += put_rec(g_pl + o, NXN_R_MSG, 2, 0, &x, 1);
    return o;
}

static size_t blob_payload(const nx_net *n)
{
    nx_net_value t[NX_NET_FIELDS_MAX];
    uint8_t body[NX_NET_MSG_MAX];
    char big[128];
    size_t bl = 0;
    int k;
    memset(t, 0, sizeof t);
    memset(big, 'q', sizeof big);
    for (k = 0; k < 7; k++) {
        t[k].str = big;
        t[k].len = 128;
    }
    if (!nxn_encode_msg(&n->mods[0].msgs[3], t, 7, body, sizeof body, &bl))
        return 0;
    return put_rec(g_pl, NXN_R_MSG, 0, 3, body, bl);
}

typedef struct {
    rng_t loss;
    unsigned strangers;
    int shared;
} crowd_link;

static int crowd_loss(void *ctx, hq *p)
{
    crowd_link *link = ctx;
    if (rng_below(&link->loss, 100) < 3)
        return 0;
    if (link->shared && (p->buf[3] == NXN_T_HELLO || p->buf[3] == NXN_T_JOIN))
        return ++link->strangers <= NXN_STRANGER_READS;
    return 1;
}

static void test_crowd(world *w, int shared)
{
    const char name[] = "abcdefghijklmnopqrstuvwx";
    nx_net_peer peers[NX_NET_PEERS_MAX];
    crowd_link link = {{77}, 0, shared};
    w_init(w, 0, 0);
    nx_net *host = w->host->n;
    CHECK(nx_net_limit(host) == 25);
    nx_net_set_limit(host, 4);
    CHECK(nx_net_limit(host) == 25);
    nx_net_leave(host);
    nx_net_set_limit(host, 2);
    CHECK(h_host(&w->h, w->host) == NX_NET_OK && nx_net_limit(host) == 2);
    nx_net_leave(host);
    memset(&w->ev[0], 0, sizeof w->ev[0]);
    nx_net_set_limit(host, 25);
    nx_net_set_limit(host, 26);
    char map[NX_NET_MAP_MAX + 1];
    memset(map, 'a', NX_NET_MAP_MAX);
    map[NX_NET_MAP_MAX] = 0;
    CHECK(!nx_net_host(host, LOOPBACK, 0, name, map, w->h.now));
    w->h.filter = crowd_loss;
    w->h.fctx = &link;
    uint64_t start = w->h.now;
    for (int i = 1; i < NX_NET_PEERS_MAX; ++i) {
        hep *e = w_client(w, i, "mods-a", "build-1", 0);
        if (shared)
            e->ip = LOOPBACK;
        CHECK(!nx_net_join(e->n, LOOPBACK, LOOPBACK, w->host->port, host->key, name, start));
    }
    int joined = 0;
    while (w->h.now - start < 60000 && joined < 24) {
        link.strangers = 0;
        h_step(&w->h, 120);
        joined = 0;
        for (int i = 1; i < 25; ++i)
            joined += nx_net_state_get(w->h.ep[i].n) == NX_NET_JOINED;
    }
    printf("crowd, %s: %d guests in %llu ms\n", shared ? "one address" : "separate addresses", joined,
           (unsigned long long)(w->h.now - start));
    CHECK(joined == 24 && w->ev[0].joins == 24 && !w->ev[0].leaves);
    CHECK(!shared || w->h.now - start >= 40000);
    nx_net_var v = {.type = NX_NET_VAR_NUM, .num = 25};
    CHECK(nx_net_var_set(host, 0, "crowd", &v));
    nx_net_value msg = {.num = 25};
    CHECK(nx_net_send(host, 0, NX_NET_TO_ALL, 1, &msg, 1));
    steps(w, 40, 120);
    for (int i = 0; i < 25; ++i) {
        nx_net *n = w->h.ep[i].n;
        CHECK(nx_net_peers(n, peers, 25) == 25 && peers[24].id == 25 &&
              !strcmp(peers[24].name, "abcdefghijklmnopqrs (25)"));
        CHECK(nx_net_members(n) == (2u << 25) - 2u && !nx_net_ping(n, 0) && !nx_net_ping(n, 26));
        for (int j = 0; j < 25; ++j)
            CHECK(nx_net_ping(n, peers[j].id) == peers[j].ping);
        CHECK(!w->ev[i].ends && !w->ev[i].leaves);
        if (i) {
            CHECK(w->ev[i].nrel == 1 && w->ev[i].rel[0] == 25);
            CHECK(nx_net_var_get(n, 0, "crowd", &v) && v.num == 25);
        }
    }
    w->h.filter = NULL;
    evlog last = {0};
    hep *late = h_add(&w->h, mk_net(&last, "mods-a", "build-1", 0, 0), 41026, 666);
    late->ip += 26;
    CHECK(!h_join(&w->h, w->host, late, name) && !strcmp(last.end_reason, "full") && nx_net_limit(late->n) == 25);
    for (int i = 1; i < 25; ++i)
        if (nx_net_self(w->h.ep[i].n) == 25)
            nx_net_leave(w->h.ep[i].n);
    steps(w, 5, 40);
    CHECK(nx_net_members(host) == (2u << 24) - 2u && !nx_net_ping(host, 25));
    CHECK(h_join(&w->h, w->host, late, "new") && nx_net_self(late->n) == 25 && !nx_net_limit(late->n));
    steps(w, 5, 40);
    CHECK(w->ev[0].leaves == 1 && w->ev[0].joins == 25 && !host->stats.kicks);
    for (int i = 1; i < 25; ++i)
        if (nx_net_state_get(w->h.ep[i].n) == NX_NET_JOINED)
            CHECK(nx_net_peers(w->h.ep[i].n, peers, 25) == 25 && !strcmp(peers[24].name, "new"));
    w_free(w);
}

static int fail_salt(void *user, void *buf, size_t len)
{
    return len == 16 ? -1 : rng_fill(user, buf, len);
}

static void test_visits(world *w)
{
    nx_visit_mod mods[4] = {{"delta", {1, 2, 3}, {9}}, {"beta", {2}, {1}},
                            {"alpha", {3}, {3}}, {"gamma", {4}, {5}}};
    nx_visit visit = {0};
    uint64_t places[25] = {0};
    w_init(w, 0, 0);
    nx_net *host = w->host->n;
    nx_net_offer(host, mods, 4);
    for (int i = 1; i <= 24; ++i) {
        hep *e = w_client(w, i, "empty", "build-1", 0);
        e->ip = LOOPBACK;
        nx_net_request(e->n, 0, 0);
        CHECK(!nx_net_join(e->n, LOOPBACK, LOOPBACK, w->host->port, host->key, "New", w->h.now));
    }
    steps(w, 125, 80);
    CHECK(nx_net_getting(host, -1, NULL) == 24 && !w->ev[0].joins);
    for (int i = 1; i <= 24; ++i) {
        nx_net *n = w->h.ep[i].n;
        CHECK(nx_net_visit(n, &visit) && visit.count == 4 && !strcmp(visit.host, "host") &&
              !strcmp(visit.mods[0].id, "delta") && visit.mods[3].tree[0] == 5);
        places[i] = visit.place;
    }
    evlog last = {0};
    hep *late = h_add(&w->h, mk_net(&last, "empty", "build-1", 0, 0), 41026, 666);
    late->ip += 26;
    nx_net_request(late->n, 0, 0);
    CHECK(!h_join(&w->h, w->host, late, "Late") && !strcmp(last.end_reason, "full"));
    h_step(&w->h, 300000);
    CHECK(nx_net_getting(host, -1, NULL) == 24);
    nx_net *retry = w->h.ep[1].n;
    nx_net_request(retry, places[1], 0);
    CHECK(!nx_net_join(retry, LOOPBACK, LOOPBACK, w->host->port, host->key, "New", w->h.now));
    steps(w, 20, 80);
    CHECK(nx_net_visit(retry, &visit) && visit.place == places[1] && nx_net_getting(host, -1, NULL) == 24);
    memcpy(retry->modset, host->modset, sizeof host->modset);
    nx_net_request(retry, places[1], 1);
    nxn_set_rand(host, fail_salt, &w->host->rng);
    CHECK(!nx_net_join(retry, LOOPBACK, LOOPBACK, w->host->port, host->key, "New", w->h.now));
    steps(w, 20, 80);
    CHECK(!strcmp(w->ev[1].end_reason, "busy") && nx_net_getting(host, -1, NULL) == 24);
    nxn_set_rand(host, rng_fill, &w->host->rng);
    for (int i = 1; i <= 24; ++i) {
        hep *e = &w->h.ep[i];
        memcpy(e->n->modset, host->modset, sizeof host->modset);
        nx_net_request(e->n, places[i], 1);
        CHECK(!nx_net_join(e->n, LOOPBACK, LOOPBACK, w->host->port, host->key, "New", w->h.now));
    }
    steps(w, 125, 80);
    CHECK(w->ev[0].joins == 24 && !w->ev[0].leaves && !nx_net_getting(host, -1, NULL));
    w_free(w);

    w_init(w, 0, 4);
    host = w->host->n;
    nx_net_offer(host, mods, 4);
    hep *same = w_client(w, 1, "mods-a", "build-1", 0);
    nx_net_request(same->n, 0, 0);
    CHECK(h_join(&w->h, w->host, same, "Same") && !nx_net_visit(same->n, &visit));
    CHECK(nx_net_dismiss(host, 2) && !host->nbans);
    steps(w, 10, 30);
    CHECK(h_join(&w->h, w->host, same, "Same"));
    hep *other = w_client(w, 2, "mods-a", "build-1", 0);
    nx_net_order_set(other->n, (const uint8_t[]){1, 0, 3, 2}, 4, (const uint8_t[NX_NET_TAG_LEN]){0});
    nx_net_request(other->n, 0, 0);
    CHECK(!h_join(&w->h, w->host, other, "Other") && nx_net_visit(other->n, &visit));
    char name[NX_NET_PEER_NAME_MAX + 1];
    CHECK(nx_net_getting(host, 0, name) == 1 && !strcmp(name, "Other"));
    nx_net_release(host, 0);
    CHECK(!nx_net_getting(host, -1, NULL));
    CHECK(!h_join(&w->h, w->host, other, "Other") && nx_net_getting(host, -1, NULL) == 1);
    nx_net_cancel_visit(other->n);
    steps(w, 5, 30);
    CHECK(!nx_net_getting(host, -1, NULL));
    CHECK(!h_join(&w->h, w->host, other, "Other") && nx_net_getting(host, -1, NULL) == 1);
    h_step(&w->h, 600001);
    CHECK(!nx_net_getting(host, -1, NULL));
    w_free(w);
}

static void test_names(world *w)
{
    static const char *const names[][2] = {{"host", "host (2)"}, {"H 0sT", "H 0sT (3)"},
                                           {"pI", "pI (2)"}, {"p2", "p2"},
                                           {"abcdefghijklmnopqrstuvwx", "abcdefghijklmnopqrstuvwx"},
                                           {"abcdefghijklmnopqrstuvwx", "abcdefghijklmnopqrst (2)"}};
    nx_net_peer seen[2][NX_NET_PEERS_MAX];
    w_init(w, 1, NX_NET_PEERS_MAX);
    for (int i = 0; i < 6; i++)
        CHECK(h_join(&w->h, w->host, w_client(w, i + 2, "mods-a", "build-1", 0), names[i][0]));
    steps(w, 4, 10);
    CHECK(nx_net_peers(w->host->n, seen[0], 8) == 8 && nx_net_peers(w->c[0]->n, seen[1], 8) == 8);
    for (int i = 0; i < 6; i++)
        CHECK(!strcmp(seen[0][i + 2].name, names[i][1]) && !strcmp(seen[1][i + 2].name, names[i][1]));
    w_free(w);
}

static void test_session_basic(world *w)
{
    nx_net_value v[NX_NET_FIELDS_MAX], q;
    nx_net_peer pr[8];
    hep *c1, *c2;
    int np;
    w_init(w, 2, 4);
    c1 = w->c[0];
    c2 = w->c[1];
    CHECK(w->ev[0].starts == 1 && w->ev[0].is_host == 1 && w->ev[0].joins == 2);
    CHECK(w->ev[1].starts == 1 && w->ev[1].is_host == 0 && w->ev[1].joins == 2 && w->ev[1].maps == 1);
    CHECK(w->ev[2].joins == 2 && !strcmp(w->ev[2].map, "map01"));
    CHECK(nx_net_self(w->host->n) == 1 && nx_net_self(c1->n) == 2 && nx_net_self(c2->n) == 3);
    CHECK(nx_net_is_host(w->host->n) && !nx_net_is_host(c1->n));
    np = nx_net_peers(w->host->n, pr, 8);
    CHECK(np == 3 && pr[0].id == 1 && !strcmp(pr[0].name, "host") && pr[1].id == 2 && !strcmp(pr[1].name, "p1") &&
          pr[2].id == 3);
    np = nx_net_peers(c2->n, pr, 8);
    CHECK(np == 3 && !strcmp(pr[1].name, "p1") && !strcmp(pr[2].name, "p2"));
    CHECK(nx_net_peers(c2->n, pr, 1) == 1);
    fill_all(w->host->n, v);
    CHECK(nx_net_send(w->host->n, 0, NX_NET_TO_ALL, 0, v, 8));
    steps(w, 2, 10);
    CHECK(w->ev[1].msgs == 1 && same_all(&w->ev[1], v) && w->ev[1].last_from == 1);
    CHECK(w->ev[2].msgs == 1 && same_all(&w->ev[2], v));
    CHECK(nx_net_send(c1->n, 0, NX_NET_HOST_ID, 0, v, 8));
    steps(w, 2, 10);
    CHECK(w->ev[0].msgs == 1 && same_all(&w->ev[0], v) && w->ev[0].last_from == 2);
    CHECK(!nx_net_send(c1->n, 0, 3, 0, v, 8));
    CHECK(!nx_net_send(c1->n, 0, NX_NET_TO_ALL, 0, v, 8));
    memset(&q, 0, sizeof q);
    q.num = 7;
    CHECK(nx_net_send(c2->n, 0, NX_NET_HOST_ID, 4, &q, 1));
    CHECK(!nx_net_send(w->host->n, 0, 2, 4, &q, 1));
    CHECK(!nx_net_send(w->host->n, 0, NX_NET_HOST_ID, 2, &q, 1));
    CHECK(!nx_net_send(w->host->n, 0, 7, 2, &q, 1));
    steps(w, 2, 10);
    CHECK(w->ev[0].msgs == 2 && w->ev[0].last_msg == 4 && w->ev[0].last_from == 3 && w->ev[0].vals[0].num == 7);
    CHECK(send_seq(w->host->n, 3, 2, 11));
    steps(w, 2, 10);
    CHECK(w->ev[1].msgs == 1 && w->ev[2].msgs == 2 && w->ev[2].nunrel == 1 && w->ev[2].unrel[0] == 11);
    CHECK(send_seq(w->host->n, 2, 1, 5) && send_seq(w->host->n, 2, 1, 6));
    steps(w, 2, 10);
    CHECK(w->ev[1].nrel == 2 && w->ev[1].rel[0] == 5 && w->ev[1].rel[1] == 6);
    v[fidx(w->host->n, 0, 0, "s")].str = "\xFF";
    CHECK(!nx_net_send(w->host->n, 0, NX_NET_TO_ALL, 0, v, 8));
    CHECK(!nx_net_send(w->host->n, 0, NX_NET_TO_ALL, 0, v, 7));
    CHECK(!send_tick(w->host->n, 1, NX_NET_TO_ALL));
    CHECK(!nx_net_send(w->host->n, 0, NX_NET_TO_ALL, 99, &q, 1));
    CHECK(!nx_net_send(w->host->n, -1, NX_NET_TO_ALL, 0, &q, 1));
    CHECK(!nx_net_send(NULL, 0, NX_NET_TO_ALL, 0, &q, 1));
    CHECK(send_tick(w->host->n, 2, NX_NET_TO_ALL) && send_tick(w->host->n, 3, NX_NET_TO_ALL));
    steps(w, 2, 10);
    CHECK(w->ev[1].msgs == 5 && w->ev[1].last_mod == 3);
    steps(w, 300, 10);
    np = nx_net_peers(w->host->n, pr, 8);
    CHECK(np == 3 && pr[1].ping > 0 && pr[1].ping < 100);
    CHECK(w->ev[0].leaves == 0 && w->ev[1].ends == 0 && w->ev[2].ends == 0);
    CHECK(nx_net_join(w->host->n, LOOPBACK, LOOPBACK, 1, w->host->n->key, "x", w->h.now) == NX_NET_E_STATE);
    for (np = 0; np < 60 && nx_net_spare(w->host->n, 0, 2, 50); ++np)
        CHECK(send_seq(w->host->n, 2, 1, np));
    CHECK(np > 0 && np <= 31 && nx_net_spare(w->host->n, 0, 3, 100) && send_seq(w->host->n, 2, 1, np));
    CHECK(!nx_net_spare(w->host->n, 0, 7, 0) && !nx_net_spare(w->host->n, 99, 2, 0) && !nx_net_spare(NULL, 0, 2, 0));
    w_free(w);
}

static void test_chat(void)
{
    uint8_t b[COOP_CHAT_BYTES + 1];
    char text[121];
    const unsigned host = 1u << 1, guest = 1u << 25, ready = host | guest;
    memset(text, 'w', sizeof text);
    CHECK(!coop_tell_chat(b, 0, text, sizeof text));
    CHECK(!coop_tell_chat(b, 0, "", 0));
    CHECK(!coop_tell_chat(b, 0, "   ", 3));
    CHECK(!coop_tell_chat(b, -1, text, 1) && !coop_tell_chat(b, 26, text, 1));
    CHECK(coop_tell_chat(b, 0, text, 120) == 122);
    CHECK(b[0] == 0 && b[1] == 120 && !memcmp(b + 2, text, 120));
    for (size_t cut = 0; cut < 122; ++cut)
        CHECK(!coop_told_chat(b, cut, 1, 25, ready));
    b[122] = '!';
    CHECK(!coop_told_chat(b, 123, 1, 25, ready));
    b[1] = 121;
    CHECK(!coop_told_chat(b, 123, 1, 25, ready));
    b[1] = 120;
    CHECK(coop_told_chat(b, 122, 1, 25, ready) == 25);
    CHECK(!coop_told_chat(b, 122, 1, 25, host) && !coop_told_chat(b, 122, 1, 25, guest));
    CHECK(!coop_told_chat(b, 122, 1, 1, ready) && !coop_told_chat(b, 122, 1, 26, ~0u));
    CHECK(!coop_told_chat(b, 122, 0, 1, ready));
    for (int id = 1; id <= 255; ++id) {
        b[0] = (uint8_t)id;
        CHECK(!coop_told_chat(b, 122, 1, 25, ready));
        CHECK(!coop_told_chat(b, 122, 0, 25, ready));
        CHECK(coop_told_chat(b, 122, 0, 1, ready) == (id == 1 || id == 25 ? id : 0));
    }
    b[0] = 25;
    CHECK(!coop_told_chat(b, 122, 0, 1, host) && !coop_told_chat(b, 122, 0, 1, guest));
    for (int ch = 0; ch <= 255; ++ch) {
        int ok = ch >= 32 && ch <= 126;
        char line[] = {'a', (char)ch, 'b'};
        CHECK(coop_tell_chat(b, 0, line, 3) == (ok ? 5u : 0u));
        uint8_t record[] = {0, 3, 'a', (uint8_t)ch, 'b'};
        CHECK(coop_told_chat(record, sizeof record, 1, 25, ready) == (ok ? 25 : 0));
        record[0] = 25;
        CHECK(coop_told_chat(record, sizeof record, 0, 1, ready) == (ok ? 25 : 0));
    }
    CHECK(!coop_told_chat((const uint8_t[]){0, 2, ' ', ' '}, 4, 1, 25, ready));
    CHECK(!coop_told_chat((const uint8_t[]){0, 2, 0xc0, 0x80}, 4, 1, 25, ready));
    CHECK(!coop_tell_chat(b, 0, "\xc3\xa4", 2));

    coop_chat_rate first = {0}, second = {0};
    for (unsigned i = 0; i < 5; ++i)
        CHECK(coop_chat_allow(&first, i * 100));
    for (unsigned i = 500; i < 10000; i += 100)
        CHECK(!coop_chat_allow(&first, i));
    CHECK(coop_chat_allow(&second, 9999));
    CHECK(coop_chat_allow(&first, 10000));
    CHECK(!coop_chat_allow(&first, 10099));
    CHECK(coop_chat_allow(&first, 10100));
}

static void test_shared_map(world *w)
{
    const char *ids[] = {"_coop"};
    const unsigned char net[] = {NX_NET_WIDE};
    nx_net_config cfg = {.nmods = 1, .mod_ids = ids, .mod_net = net, .max_peers = 4,
                         .cb = {.message = ev_msg, .peer_leave = ev_leave, .map_allowed = ev_map_allowed}};
    const char *names[] = {"host", "first", "second", "late"};
    hep *game[4];
    memset(w, 0, sizeof *w);
    h_init(&w->h);
    for (int i = 0; i < 4; ++i) {
        cfg.cb.user = &w->ev[i];
        nx_net *n = nx_net_create(&cfg);
        CHECK(n && nx_coop_messages(n, 0));
        nx_net_direct(n, 1);
        static const char *const messages[] = {"people", "beasts", "meet", "ready", "gone", "hit", "ended", "use",
                                               "ride", "acts", "touch", "heard", "impact", "world", "phase", "gear", "chat"};
        for (int msg = 0; msg <= CHAT; ++msg)
            CHECK(nx_net_find(n, 0, messages[msg]) == msg);
        nx_net_msg_info info;
        CHECK(CHAT == 16 && nx_net_msg_info_get(n, 0, CHAT, &info) == NX_NET_OK && info.reliable && !info.rpc &&
              info.nfields == 1 && info.fields[0].type == NX_NET_BLOB);
        CHECK(nx_net_define(n, 0, "extra", NULL, 0, 1, 0) == NX_NET_E_FULL);
        game[i] = h_add(&w->h, n, (uint16_t)(41000 + i), (uint64_t)(1000 + i));
        game[i]->ip += (uint32_t)i;
        if (!i)
            CHECK(h_host(&w->h, game[i]) == NX_NET_OK);
        else if (i < 3)
            CHECK(h_join(&w->h, game[0], game[i], names[i]));
    }
    uint8_t both[] = {MAP_EVENT, 7, 0, 0, 0, 1, [19] = 1, 0,
                      0, 0, PROP_GLASS, 1, 0, 2, 0, 1, NX_SHOT_SHELL,
                      2, 0, PROP_SWITCH, 1, 0, 2, 0, 2, NX_SHOT_SHELL, 1, 0};
    nx_net_value v = {.str = (const char *)both, .len = sizeof both};
    CHECK(nx_net_send(game[1]->n, 0, NX_NET_HOST_ID, IMPACT, &v, 1));
    steps(w, 3, 10);
    evlog *host = &w->ev[0];
    CHECK(host->msgs == 1 && host->last_from == 2 && host->last_msg == IMPACT);
    CHECK(nx_net_send(game[0]->n, 0, NX_NET_TO_ALL, WORLD_PAGE, host->vals, 1));
    steps(w, 3, 10);
    for (int i = 0; i < 3; ++i) {
        evlog *ev = &w->ev[i];
        coop_page page = {.round = 7, .load = 1, .from = (uint8_t)ev->last_from,
                          .to = (uint8_t)(i + 1), .channel = (uint8_t)ev->last_msg};
        coop_change got[2] = {0};
        CHECK(ev->msgs == 1 && ev->last_n == 1 && ev->vals[0].len == sizeof both);
        CHECK(nxc_map((const uint8_t *)ev->vals[0].str, ev->vals[0].len, &page, got, 2) == 2);
        CHECK(got[0].kind == PROP_GLASS && got[0].who == 2 && got[1].kind == PROP_SWITCH &&
              got[1].who == 2 && got[1].ticket == 1);
        page.channel = GEAR;
        CHECK(nxc_map(both, sizeof both, &page, got, 2) < 0);
    }
    CHECK(h_join(&w->h, game[0], game[3], names[3]));
    CHECK(nx_net_self(game[3]->n) == 4 && !w->ev[3].msgs);
    uint8_t bits[21 + COOP_BITS] = {MAP_BITS, 7, 0, 0, 0, 1, [19] = 1, 0, 1};
    nx_net_value bitmap = {.str = (const char *)bits, .len = sizeof bits};
    CHECK(nx_net_send(game[0]->n, 0, 4, WORLD_PAGE, &bitmap, 1));
    nx_net_leave(game[1]->n);
    steps(w, 4, 10);
    CHECK(host->leaves == 1 && host->last_leave == 2 && w->ev[2].msgs == 1);
    CHECK(w->ev[3].msgs == 1 && w->ev[3].last_msg == WORLD_PAGE && w->ev[3].vals[0].len == sizeof bits);
    uint8_t saved[41] = {MAP_SAVE, 7, 0, 0, 0, 1, [19] = 1, 0, 2, 0, PROP_SWITCH, 1, 0, PROP_UP};
    nx_net_value snapshot = {.str = (const char *)saved, .len = sizeof saved};
    CHECK(nx_net_send(game[0]->n, 0, 4, WORLD_PAGE, &snapshot, 1));
    steps(w, 3, 10);
    CHECK(w->ev[3].msgs == 2 && w->ev[3].last_from == 1 && w->ev[3].vals[0].len == sizeof saved &&
          !memcmp(w->ev[3].vals[0].str, saved, sizeof saved));
    coop_page late = {.round = 7, .load = 1, .from = 1, .to = 4, .channel = WORLD_PAGE};
    coop_change lever = {0};
    CHECK(nxc_map((const uint8_t *)w->ev[3].vals[0].str, sizeof saved, &late, &lever, 1) == 1);
    CHECK(lever.row == 2 && lever.kind == PROP_SWITCH && lever.turn == 1 && lever.flags == PROP_UP);
    both[0] = MAP_ECHO;
    CHECK(nx_net_send(game[0]->n, 0, NX_NET_TO_ALL, PHASE, &v, 1));
    steps(w, 3, 10);
    CHECK(w->ev[1].msgs == 1 && w->ev[2].msgs == 2 && w->ev[3].msgs == 3);
    CHECK(w->ev[2].last_msg == PHASE && w->ev[3].last_msg == PHASE);
    uint8_t line[COOP_CHAT_BYTES];
    nx_net_value chat = {.str = (const char *)line, .len = coop_tell_chat(line, 0, "here", 4)};
    CHECK(!nx_net_send(game[1]->n, 0, NX_NET_HOST_ID, CHAT, &chat, 1));
    CHECK(nx_net_send(game[2]->n, 0, NX_NET_HOST_ID, CHAT, &chat, 1));
    steps(w, 3, 10);
    const unsigned ready = (1u << 1) | (1u << 3) | (1u << 4);
    CHECK(host->last_msg == CHAT && host->last_from == 3 && w->ev[3].msgs == 3);
    int id = coop_told_chat((const uint8_t *)host->vals[0].str, host->vals[0].len, 1, host->last_from, ready);
    CHECK(id == 3);
    chat.len = coop_tell_chat(line, id, "here", 4);
    CHECK(nx_net_send(game[0]->n, 0, NX_NET_TO_ALL, CHAT, &chat, 1));
    steps(w, 3, 10);
    CHECK(w->ev[1].msgs == 1 && w->ev[2].msgs == 3 && w->ev[3].msgs == 4);
    for (int i = 2; i <= 3; ++i) {
        evlog *e = &w->ev[i];
        CHECK(e->last_msg == CHAT && e->last_from == 1 && e->vals[0].len == 6 && !memcmp(e->vals[0].str, line, 6));
        CHECK(coop_told_chat((const uint8_t *)e->vals[0].str, e->vals[0].len, 0, e->last_from, ready) == 3);
    }
    w_free(w);
}

static void test_auth_drops(world *w)
{
    capf cf;
    hep *c, *ghost;
    nx_net_stats a, b;
    uint8_t key2[16], buf[NX_NET_DGRAM_MAX + 64], x = 1;
    size_t len, pl;
    uint16_t s;
    nxn_peer *p;
    w_init(w, 1, 4);
    c = w->c[0];
    memset(&cf, 0, sizeof cf);
    cf.sport = c->port;
    cf.type = NXN_T_DATA;
    w->h.filter = cap_fn;
    w->h.fctx = &cf;
    CHECK(send_seq(c->n, NX_NET_HOST_ID, 2, 1));
    steps(w, 1, 10);
    w->h.filter = NULL;
    CHECK(cf.got >= 1 && w->ev[0].nunrel == 1);
    a = st_of(w->host);
    nxn_receive(w->host->n, c->ip, c->port, cf.pkt.buf, cf.pkt.len);
    b = st_of(w->host);
    CHECK(b.drop_replay == a.drop_replay + 1 && w->ev[0].nunrel == 1);
    memcpy(buf, cf.pkt.buf, cf.pkt.len);
    buf[NXN_HDR + 3] ^= 0x10;
    nxn_receive(w->host->n, c->ip, c->port, buf, cf.pkt.len);
    a = st_of(w->host);
    CHECK(a.drop_tag == b.drop_tag + 1);
    p = link_to(c->n, w->host);
    memcpy(key2, p->tx_key, 16);
    key2[0] ^= 1;
    pl = put_rec(g_pl, NXN_R_MSG, 2, 0, &x, 1);
    len = craft(key2, NXN_T_DATA, 0, 0, c->n->sid, 60000, g_pl, pl, buf);
    nxn_receive(w->host->n, c->ip, c->port, buf, len);
    b = st_of(w->host);
    CHECK(b.drop_tag == a.drop_tag + 1);
    nxn_receive(w->host->n, c->ip, c->port, buf, 10);
    nxn_receive(w->host->n, c->ip, c->port, buf, NX_NET_DGRAM_MAX + 1);
    a = st_of(w->host);
    CHECK(a.drop_size == b.drop_size + 2);
    s = p->tx_seq;
    {
        uint8_t m1[16], m2[16];
        size_t l1, l2, rl;
        nx_net_value v;
        memset(&v, 0, sizeof v);
        v.num = 100;
        CHECK(nxn_encode_msg(&c->n->mods[0].msgs[2], &v, 1, m1, sizeof m1, &rl));
        l1 = put_rec(g_pl, NXN_R_MSG, 0, 2, m1, rl);
        l1 = craft(p->tx_key, NXN_T_DATA, 0, 0, c->n->sid, (uint16_t)(s + 2), g_pl, l1, buf);
        nxn_receive(w->host->n, c->ip, c->port, buf, l1);
        v.num = 99;
        CHECK(nxn_encode_msg(&c->n->mods[0].msgs[2], &v, 1, m2, sizeof m2, &rl));
        l2 = put_rec(g_pl, NXN_R_MSG, 0, 2, m2, rl);
        l2 = craft(p->tx_key, NXN_T_DATA, 0, 0, c->n->sid, (uint16_t)(s + 1), g_pl, l2, buf);
        nxn_receive(w->host->n, c->ip, c->port, buf, l2);
        p->tx_seq = (uint16_t)(s + 2);
        b = st_of(w->host);
        CHECK(w->ev[0].nunrel == 2 && w->ev[0].unrel[1] == 100 && b.drop_replay == a.drop_replay + 1);
    }
    a = st_of(w->host);
    inject_raw(c, w->host, NXN_T_PING, 0, 0, c->n->sid + 1, (const uint8_t *)"abcd", 4);
    b = st_of(w->host);
    CHECK(b.drop_session == a.drop_session + 1);
    inject_raw(c, w->host, NXN_T_PING, 0, 5, c->n->sid, (const uint8_t *)"abcd", 4);
    a = st_of(w->host);
    CHECK(a.drop_session == b.drop_session + 1);
    inject_raw(c, w->host, NXN_T_PING, 0, 255, c->n->sid, (const uint8_t *)"abcd", 4);
    b = st_of(w->host);
    CHECK(b.drop_session == a.drop_session);
    ghost = w_client(w, 3, "mods-a", "build-1", 0);
    len = craft(p->tx_key, NXN_T_PING, 0, 0, c->n->sid, 9, (const uint8_t *)"abcd", 4, buf);
    nxn_receive(w->host->n, ghost->ip, ghost->port, buf, len);
    nxn_receive(w->host->n, c->ip, (uint16_t)(c->port + 100), buf, len);
    a = st_of(w->host);
    CHECK(a.drop_source == b.drop_source + 2);
    inject(c, w->host, NXN_T_PING, 0, (const uint8_t *)"abc", 3);
    inject(c, w->host, NXN_T_BYE, 0, (const uint8_t *)"\x09", 1);
    inject(c, w->host, NXN_T_ACK, 0, (const uint8_t *)"ab", 2);
    b = st_of(w->host);
    CHECK(b.drop_decode == a.drop_decode + 3);
    len = craft(p->rx_key, NXN_T_DATA, 0, 0, c->n->sid, 0, g_pl, 0, buf);
    nxn_receive(c->n, w->host->ip, w->host->port, buf, len);
    CHECK(st_of(c).drop_replay >= 1);
    steps(w, 20, 10);
    CHECK(w->ev[0].leaves == 0 && w->ev[1].ends == 0);
    w_free(w);
}

typedef struct tapf {
    hq p[600];
    int n, type;
    uint16_t from, to;
} tapf;

static tapf g_tap;

static int tap_fn(void *ctx, hq *p)
{
    tapf *t = ctx;
    if (t->n < 600 && p->sport == t->from && (!t->to || p->dport == t->to) && p->buf[3] == t->type)
        t->p[t->n++] = *p;
    return 1;
}

static tapf *tap_start(world *w, const hep *from, const hep *to, int type)
{
    g_tap.n = 0;
    g_tap.type = type;
    g_tap.from = from->port;
    g_tap.to = to ? to->port : 0;
    w->h.filter = tap_fn;
    w->h.fctx = &g_tap;
    return &g_tap;
}

static void replay_all(hep *to, const hep *as, const tapf *t)
{
    for (int i = 0; i < t->n; i++)
        nxn_receive(to->n, as->ip, as->port, t->p[i].buf, t->p[i].len);
}

static void chatter(world *w, hep *loud, int k)
{
    for (int i = 0; i < k; i++) {
        if (i % 3 == 0)
            send_seq(w->host->n, 2, 2, (uint32_t)i);
        if (loud)
            send_seq(loud->n, NX_NET_HOST_ID, 2, (uint32_t)i);
        steps(w, 1, 20);
    }
}

static void test_connection_keys(world *w)
{
    hep *a, *b, *c;
    tapf *t;
    nx_net_stats before;
    uint16_t top;
    int told, heard;
    w_init(w, 3, 5);
    a = w->c[0];
    b = w->c[1];
    c = w->c[2];

    t = tap_start(w, w->host, a, NXN_T_DATA);
    chatter(w, NULL, 300);
    CHECK(t->n >= 100);
    before = st_of(w->host);
    told = w->ev[0].msgs;
    top = link_to(w->host->n, a)->replay.max;
    replay_all(w->host, a, t);
    CHECK(w->ev[0].msgs == told && st_of(w->host).drop_tag == before.drop_tag + (uint64_t)t->n);
    CHECK(link_to(w->host->n, a)->replay.max == top && !link_to(w->host->n, a)->bad_count);
    before = st_of(b);
    heard = w->ev[2].msgs;
    replay_all(b, w->host, t);
    CHECK(w->ev[2].msgs == heard && st_of(b).drop_tag == before.drop_tag + (uint64_t)t->n);

    chatter(w, c, 600);
    t = tap_start(w, c, w->host, NXN_T_BYE);
    nx_net_leave(c->n);
    steps(w, 5, 10);
    CHECK(t->n > 0 && w->ev[0].leaves == 1);
    replay_all(w->host, a, t);
    replay_all(w->host, b, t);
    replay_all(a, w->host, t);
    replay_all(b, w->host, t);
    chatter(w, NULL, 200);
    CHECK(w->ev[0].leaves == 1 && w->ev[1].ends == 0 && w->ev[2].ends == 0);

    t = tap_start(w, a, w->host, NXN_T_DATA);
    chatter(w, a, 200);
    CHECK(t->n >= 200);
    nx_net_leave(a->n);
    steps(w, 5, 10);
    w->h.filter = NULL;
    CHECK(h_join(&w->h, w->host, a, "p1"));
    told = w->ev[0].msgs;
    replay_all(w->host, a, t);
    CHECK(w->ev[0].msgs == told);
    chatter(w, a, 200);
    CHECK(w->ev[0].msgs == told + 200 && w->ev[0].leaves == 2);
    w_free(w);
}

static void test_sequence_turn(world *w)
{
    static const uint16_t jump[] = {30000, 60000, 65530};
    nx_net_stats at_host, at_client;
    nxn_peer *up, *down;
    tapf *t;
    hq late;
    int told, heard;
    w_init(w, 1, 4);
    up = link_to(w->c[0]->n, w->host);
    down = link_to(w->host->n, w->c[0]);
    chatter(w, w->c[0], 60);
    t = tap_start(w, w->c[0], w->host, NXN_T_DATA);
    chatter(w, w->c[0], 60);
    CHECK(t->n >= 60 && up->tx_seq < 400);
    w->h.filter = NULL;
    for (size_t i = 0; i < sizeof jump / sizeof jump[0]; i++) {
        up->tx_seq = down->tx_seq = jump[i];
        chatter(w, w->c[0], 4);
    }
    at_host = st_of(w->host);
    at_client = st_of(w->c[0]);
    told = w->ev[0].nunrel;
    heard = w->ev[1].nunrel;
    chatter(w, w->c[0], 30);
    CHECK(up->tx_turn == 1 && down->rx_turn == 1 && down->tx_turn == 1 && up->rx_turn == 1);
    CHECK(w->ev[0].nunrel == told + 30 && w->ev[1].nunrel == heard + 10);
    CHECK(st_of(w->host).drop_tag == at_host.drop_tag && st_of(w->c[0]).drop_tag == at_client.drop_tag);
    CHECK(up->tx_seq < 60);
    told = w->ev[0].msgs;
    replay_all(w->host, w->c[0], t);
    CHECK(w->ev[0].msgs == told && down->rx_turn == 1);
    CHECK(st_of(w->host).drop_tag == at_host.drop_tag + (uint64_t)t->n);
    for (size_t i = 0; i < sizeof jump / sizeof jump[0]; i++) {
        up->tx_seq = jump[i];
        chatter(w, w->c[0], 4);
    }
    up->tx_seq = 65534;
    CHECK(send_seq(w->c[0]->n, NX_NET_HOST_ID, 1, 77));
    nx_net_flush(w->c[0]->n);
    CHECK(w->h.qn == 1);
    late = w->h.q[0];
    w->h.qn = 0;
    CHECK(send_seq(w->c[0]->n, NX_NET_HOST_ID, 2, 78));
    nx_net_flush(w->c[0]->n);
    h_deliver(&w->h);
    CHECK(down->rx_turn == 2 && !w->ev[0].nrel);
    nxn_receive(w->host->n, w->c[0]->ip, w->c[0]->port, late.buf, late.len);
    CHECK(down->rx_turn == 2 && w->ev[0].nrel == 1 && w->ev[0].rel[0] == 77);
    w_free(w);
}

static void test_sequence_gap(world *w)
{
    nxn_peer *up, *down;
    int told;
    w_init(w, 1, 4);
    up = link_to(w->c[0]->n, w->host);
    down = link_to(w->host->n, w->c[0]);
    chatter(w, w->c[0], 60);
    CHECK(down->replay.max < 100);
    up->tx_seq = 65500;
    chatter(w, w->c[0], 200);
    told = w->ev[0].nunrel;
    chatter(w, w->c[0], 30);
    CHECK(w->ev[0].nunrel == told + 30 && up->tx_turn == 1 && down->rx_turn == 1 && w->ev[0].leaves == 0);
    w_free(w);
}

static void test_challenge_nonce(world *w)
{
    hep *b;
    tapf *t;
    uint64_t bad;
    w_init(w, 0, 4);
    t = tap_start(w, w->host, NULL, NXN_T_CHALLENGE);
    CHECK(h_join(&w->h, w->host, w_client(w, 1, "mods-a", "build-1", 0), "p1") && t->n == 1);
    b = w_client(w, 2, "mods-a", "build-1", 0);
    CHECK(nx_net_join(b->n, LOOPBACK, w->host->ip, w->host->port, w->host->n->key, "p2", w->h.now) == NX_NET_OK);
    bad = st_of(b).drop_decode;
    replay_all(b, w->host, t);
    CHECK(b->n->phase == 1 && st_of(b).drop_decode == bad + 1);
    steps(w, 10, 10);
    CHECK(nx_net_state_get(b->n) == NX_NET_JOINED && w->ev[0].joins == 2);
    w_free(w);
}

static void test_join_rate(world *w)
{
    hep *honest, *hasty;
    uint8_t key[NX_NET_KEY_LEN];
    uint64_t start, drops;
    tapf *join;
    int k, joins, peers;
    nx_net_peer list[NX_NET_PEERS_MAX];
    w_init(w, 2, 8);
    honest = w->c[0];
    hasty = w->c[1];
    CHECK(!nx_net_session_key(w->host->n, key));
    nx_net_leave(hasty->n);
    steps(w, 5, 100);
    joins = w->ev[1].joins;
    start = w->h.now;
    for (k = 0; w->h.now - start < 20000; k++) {
        if (nx_net_state_get(hasty->n) == NX_NET_NONE)
            CHECK(nx_net_join(hasty->n, LOOPBACK, w->host->ip, w->host->port, key, "hasty", w->h.now) == NX_NET_OK);
        steps(w, 1, 20);
        if (nx_net_state_get(hasty->n) == NX_NET_JOINED)
            nx_net_leave(hasty->n);
    }
    joins = w->ev[1].joins - joins;
    CHECK(joins > 6 && joins <= NXN_JOIN_BURST + 20000 / NXN_JOIN_EACH_MS);
    CHECK(w->ev[1].ends == 0 && link_to(w->host->n, honest));
    CHECK(st_of(w->host).drop_hello_rate > 0);
    nx_net_leave(hasty->n);
    steps(w, 200, 100);

    join = tap_start(w, hasty, w->host, NXN_T_JOIN);
    CHECK(h_join(&w->h, w->host, hasty, "hasty") && join->n == 1);
    nx_net_leave(hasty->n);
    steps(w, 30, 100);
    peers = nx_net_peers(w->host->n, list, NX_NET_PEERS_MAX);
    drops = st_of(w->host).drop_replay;
    joins = w->ev[1].joins;
    replay_all(w->host, hasty, join);
    steps(w, 5, 100);
    CHECK(st_of(w->host).drop_replay == drops + 1 && w->ev[1].joins == joins);
    CHECK(peers == 2 && nx_net_peers(w->host->n, list, NX_NET_PEERS_MAX) == 2);
    w_free(w);
}

static size_t hello_pkt(const uint8_t key[16], uint8_t version, uint32_t sid, size_t total, uint8_t *out)
{
    uint8_t pl[NX_NET_PAYLOAD_MAX];
    memset(pl, 0, sizeof pl);
    pl[0] = version;
    memset(pl + 1, 0x33, 16);
    return craft(key, NXN_T_HELLO, 0, 0, sid, 0, pl, total - NXN_MIN, out);
}

static size_t hello_named(const uint8_t key[16], uint8_t version, const char *name, uint8_t *out)
{
    uint8_t pl[NXN_HELLO_MIN - NXN_MIN] = {version};
    memset(pl + 1, 0x33, 16);
    memcpy(pl + 17, "\1\0\1\0\0\0\5", 8);
    pl[25] = (uint8_t)strlen(name);
    memcpy(pl + 26, name, strlen(name));
    return craft(key, NXN_T_HELLO, 0, 0, 0, 0, pl, sizeof pl, out);
}

static int count_out(world *w, uint16_t dport, int type, size_t *len, uint8_t *code)
{
    int i, c = 0;
    nxn_hdr h;
    for (i = 0; i < w->h.qn; i++) {
        hq *p = &w->h.q[i];
        if (p->dport != dport || nxn_parse(w->host->n->key, p->buf, p->len, &h) || h.type != type)
            continue;
        c++;
        if (len)
            *len = p->len;
        if (code && h.len == 17)
            *code = h.payload[16];
    }
    return c;
}

static void test_hello(world *w)
{
    uint8_t key[16], buf[NX_NET_DGRAM_MAX], code = 0, pl[256];
    size_t len, clen = 0;
    nx_net_stats a, b;
    int i;
    w_init(w, 0, 4);
    CHECK(nx_net_session_key(w->host->n, key) == NX_NET_OK);
    w->h.qn = 0;
    len = hello_pkt(key, NXN_HANDSHAKE_VERSION, 0, 512, buf);
    for (i = 0; i < 10; i++)
        nxn_receive(w->host->n, LOOPBACK + 77, 50000, buf, len);
    CHECK(count_out(w, 50000, NXN_T_CHALLENGE, &clen, NULL) == 5);
    CHECK(clen > 0 && clen < len && clen == NXN_MIN + 76);
    CHECK(st_of(w->host).drop_hello_rate == 5);
    steps(w, 1, 1000);
    w->h.qn = 0;
    for (i = 0; i < 6; i++)
        nxn_receive(w->host->n, LOOPBACK + 77, 50000, buf, len);
    CHECK(count_out(w, 50000, NXN_T_CHALLENGE, NULL, NULL) == 5);
    w->h.qn = 0;
    nxn_receive(w->host->n, LOOPBACK + 78, 50000, buf, len);
    CHECK(count_out(w, 50000, NXN_T_CHALLENGE, NULL, NULL) == 1);
    a = st_of(w->host);
    w->h.qn = 0;
    len = hello_pkt(key, NXN_HANDSHAKE_VERSION, 0, 511, buf);
    nxn_receive(w->host->n, LOOPBACK + 79, 50001, buf, len);
    len = hello_pkt(key, NXN_HANDSHAKE_VERSION, 5, 512, buf);
    nxn_receive(w->host->n, LOOPBACK + 79, 50001, buf, len);
    b = st_of(w->host);
    CHECK(b.drop_decode == a.drop_decode + 2 && w->h.qn == 0);
    len = hello_pkt(key, 6, 0, 512, buf);
    nxn_receive(w->host->n, LOOPBACK + 80, 50002, buf, len);
    CHECK(count_out(w, 50002, NXN_T_REJECT, NULL, &code) == 1 && code == NXN_REJ_VERSION);
    CHECK(nx_net_met(w->host->n, buf + NXN_HDR + 1) && w->host->n->nrefused == 1);
    CHECK(w->h.q[w->h.qn - 1].len == NXN_MIN + 17);
    CHECK(w->h.q[w->h.qn - 1].len < len && w->h.q[w->h.qn - 1].buf[NXN_HDR] == 0x33);
    CHECK(w->ev[0].refusals == 1 && !w->ev[0].refused_name[0] && !strcmp(w->ev[0].refused_reason, "version"));
    CHECK(!w->ev[0].refused_version[0]);
    nxn_receive(w->host->n, LOOPBACK + 80, 50002, buf, len);
    CHECK(w->ev[0].refusals == 1 && w->host->n->nrefused == 1);
    const uint8_t incompatible[] = {7, 10, NXN_HANDSHAKE_VERSION + 1};
    for (i = 0; i < 3; ++i) {
        w->h.qn = 0;
        len = hello_named(key, incompatible[i], "Kim", buf);
        nxn_receive(w->host->n, LOOPBACK + 83 + (uint32_t)i, 50005, buf, len);
        CHECK(w->ev[0].refusals == 2 + i && !strcmp(w->ev[0].refused_name, "Kim") && w->ev[0].refused_version[3] == 5);
        CHECK(w->h.qn == 1 && w->h.q[0].len == NXN_MIN + 25 && !memcmp(w->h.q[0].buf + NXN_HDR + 17, "\1\0\1\0\0\0\4", 8));
        CHECK(count_out(w, 50005, NXN_T_REJECT, NULL, &code) == 1 && code == NXN_REJ_VERSION);
    }
    key[3] ^= 1;
    w->h.qn = 0;
    len = hello_pkt(key, NXN_HANDSHAKE_VERSION, 0, 512, buf);
    nxn_receive(w->host->n, LOOPBACK + 81, 50003, buf, len);
    a = st_of(w->host);
    CHECK(a.drop_tag == b.drop_tag + 1 && w->h.qn == 0);
    key[3] ^= 1;
    memset(pl, 0, sizeof pl);
    len = craft(key, NXN_T_JOIN, 0, 0, w->host->n->sid, 0, pl, 16 + 16 + 32 + 1 + 96 + 10, buf);
    nxn_receive(w->host->n, LOOPBACK + 82, 50004, buf, len);
    b = st_of(w->host);
    CHECK(b.drop_decode == a.drop_decode + 1 && w->h.qn == 0);
    len = craft(key, NXN_T_JOIN, 0, 0, w->host->n->sid + 1, 0, pl, 16 + 16 + 32 + 1 + 96 + 10, buf);
    nxn_receive(w->host->n, LOOPBACK + 82, 50004, buf, len);
    a = st_of(w->host);
    CHECK(a.drop_session == b.drop_session + 1 && w->h.qn == 0);
    len = craft(key, NXN_T_CHALLENGE, 0, 0, w->host->n->sid, 0, pl, 76, buf);
    nxn_receive(w->host->n, LOOPBACK + 82, 50004, buf, len);
    CHECK(w->h.qn == 0 && w->ev[0].joins == 0);
    w_free(w);
}

static void test_hello_bucket_capacity(world *w)
{
    uint8_t buf[NX_NET_DGRAM_MAX];
    w_init(w, 0, 4);
    nx_net *n = w->host->n;
    size_t len = hello_pkt(n->key, NXN_HANDSHAKE_VERSION, 0, NXN_HELLO_MIN, buf);
    for (unsigned i = 0; i < NXN_HELLO_SLOTS; i++)
        nxn_receive(n, LOOPBACK + i, 41000, buf, len);
    CHECK(w->h.qn == NXN_HELLO_SLOTS);
    for (unsigned i = 0; i < NXN_HELLO_RATE; i++)
        nxn_receive(n, LOOPBACK, 41000, buf, len);
    CHECK(w->h.qn == NXN_HELLO_SLOTS + NXN_HELLO_RATE - 1);
    nxn_receive(n, LOOPBACK + NXN_HELLO_SLOTS, 41000, buf, len);
    CHECK(n->stats.drop_hello_rate == 2);
    h_step(&w->h, 1000);
    nxn_receive(n, LOOPBACK + NXN_HELLO_SLOTS, 41000, buf, len);
    CHECK(w->h.qn == 1);
    w_free(w);
}

static void test_map_admission(world *w)
{
    w_init(w, 0, 4);
    hep *c = w_client(w, 1, "mods-a", "build-1", 0);
    c->n->cb.map_allowed = NULL;
    CHECK(!h_join(&w->h, w->host, c, "guest") && !w->ev[1].maps && !strcmp(w->ev[1].end_reason, "map"));
    w_free(w);
    w_init(w, 1, 4);
    w->c[0]->n->cb.map_allowed = NULL;
    CHECK(nx_net_map_change(w->host->n, "arena", 2));
    steps(w, 2, 10);
    CHECK(w->ev[1].maps == 1 && !strcmp(w->ev[1].end_reason, "map"));
    w_free(w);
}

static void test_data_validation(world *w)
{
    uint8_t payload[32], value = 1;
    w_init(w, 1, 4);
    CHECK(!nxn_can_queue(w->host->n, &w->host->n->peers[1], 0, SIZE_MAX, NXN_Q_FORCE));
    size_t len = put_rec(payload, NXN_R_MSG, 2, 0, &value, 1);
    len += put_rec(payload + len, NXN_R_MSG, 2, 0, NULL, 0);
    inject(w->c[0], w->host, NXN_T_DATA, 0, payload, len);
    CHECK(!w->ev[0].msgs && w->host->n->stats.bad_messages == 1);
    int delivered = w->ev[0].msgs;
    uint64_t bad = w->host->n->stats.bad_messages;
    len = put_rec(payload, NXN_R_RPC, 0, 4, (const uint8_t *)"ab", 2);
    inject(w->c[0], w->host, NXN_T_DATA, 0, payload, len);
    CHECK(w->ev[0].msgs == delivered && w->host->n->stats.bad_messages == bad + 1);
    w_free(w);
}

static void test_map_queue_epoch(world *w)
{
    w_init(w, 1, 4);
    CHECK(send_tick(w->host->n, 2, 2));
    CHECK(nx_net_map_change(w->host->n, "arena", 2));
    nx_net_flush(w->host->n);
    int found = 0;
    for (int i = 0; i < w->h.qn; i++) {
        hq *packet = &w->h.q[i];
        nxn_hdr h;
        if (!nxn_parse(w->host->n->peers[1].tx_key, packet->buf, packet->len, &h) && h.type == NXN_T_DATA && !h.flags) {
            found++;
            CHECK(h.epoch == 0);
        }
    }
    CHECK(found == 1);
    w_free(w);
}

static void test_bad_window_boundary(world *w)
{
    w_init(w, 1, 4);
    h_step(&w->h, 900 - w->h.now % 1000);
    for (int i = 0; i < NXN_BAD_LIMIT; i++)
        inject(w->c[0], w->host, NXN_T_ACK, 0, (const uint8_t *)"x", 1);
    CHECK(!w->ev[0].leaves);
    steps(w, 92, 100);
    inject(w->c[0], w->host, NXN_T_ACK, 0, (const uint8_t *)"x", 1);
    CHECK(w->ev[0].leaves == 1 && !strcmp(w->ev[0].leave_reason, "bad_packets"));
    w_free(w);
}

static void test_map_epoch_transition(world *w)
{
    uint8_t body[32];
    nxn_wr map = wr(body, sizeof body);
    w_init(w, 1, 4);
    nx_net *n = w->host->n;
    nxn_w8(&map, 3);
    nxn_w64(&map, 19);
    nxn_w8(&map, 5);
    nxn_wbytes(&map, "map03", 5);
    CHECK(nxn_queue_all(n, NXN_R_SYS, 0, NXN_SYS_MAP, body, map.n, NXN_Q_REL));
    steps(w, 2, 10);
    CHECK(w->ev[1].maps == 1 && !w->c[0]->n->epoch);
    w_free(w);
}

typedef struct slow_line {
    hq q[4096];
    uint64_t at[4096];
    unsigned head, tail;
    uint64_t now, busy_until;
    uint16_t client;
} slow_line;

static slow_line g_line;

static int line_fn(void *ctx, hq *p)
{
    slow_line *l = ctx;
    if (l->tail - l->head < 4096) {
        l->q[l->tail % 4096] = *p;
        l->at[l->tail++ % 4096] = l->now;
    }
    return 0;
}

static void test_quick_map_changes(world *w)
{
    static const struct {
        int changes;
        uint32_t apart, delay, load;
    } cases[] = {{2, 200, 100, 0}, {3, 1500, 30, 3000}, {4, 1000, 30, 1500}, {40, 100, 60, 200}, {3, 1200, 5, 1500}};
    for (size_t k = 0; k < sizeof cases / sizeof *cases; k++) {
        slow_line *l = &g_line;
        int maps = 1;
        memset(l, 0, sizeof *l);
        w_init(w, 1, 4);
        hep *c = w->c[0];
        uint32_t host_said = 0, client_said = 0;
        w->h.filter = line_fn;
        w->h.fctx = l;
        for (uint64_t t = 0; t < 30000; t += 10) {
            w->h.now += 10;
            l->now = w->h.now;
            if (maps <= cases[k].changes && t >= (uint64_t)maps * cases[k].apart) {
                char name[8];
                snprintf(name, sizeof name, "map%02d", ++maps);
                CHECK(nx_net_map_change(w->host->n, name, (uint64_t)maps));
            }
            if (t % 100 == 0) {
                host_said += (uint32_t)send_seq(w->host->n, 2, 1, host_said + 1);
                client_said += (uint32_t)send_seq(c->n, NX_NET_HOST_ID, 1, client_said + 1);
            }
            nx_net_poll(w->host->n, w->h.now);
            int seen = w->ev[1].maps;
            if (w->h.now >= l->busy_until)
                nx_net_poll(c->n, w->h.now);
            h_deliver(&w->h);
            for (unsigned i = l->head, end = l->tail; i != end; i++) {
                hq *p = &l->q[i % 4096];
                int to_client = p->dport == c->port;
                if (!p->len || l->now - l->at[i % 4096] < cases[k].delay || (to_client && w->h.now < l->busy_until))
                    continue;
                nxn_receive(to_client ? c->n : w->host->n, p->sip, p->sport, p->buf, p->len);
                p->len = 0;
            }
            while (l->head != l->tail && !l->q[l->head % 4096].len)
                l->head++;
            if (w->ev[1].maps != seen)
                l->busy_until = w->h.now + cases[k].load;
        }
        CHECK(w->ev[0].leaves == 0 && w->ev[1].ends == 0 && w->ev[1].maps == cases[k].changes + 1);
        CHECK(c->n->epoch == cases[k].changes && !strcmp(w->ev[1].map, w->host->n->map));
        CHECK(w->ev[0].nrel > 290 && w->ev[1].nrel > 290);
        for (int i = 1; i < w->ev[0].nrel; i++)
            CHECK(w->ev[0].rel[i] == w->ev[0].rel[i - 1] + 1);
        for (int i = 1; i < w->ev[1].nrel; i++)
            CHECK(w->ev[1].rel[i] == w->ev[1].rel[i - 1] + 1);
        w_free(w);
    }
}

static void test_sync_mod_budget(world *w)
{
    nx_net_var v = {.type = NX_NET_VAR_BOOL, .num = 1};
    w_init(w, 1, 4);
    nx_net *n = w->host->n;
    for (int i = 0; i < NXN_OUT_MOD_MSGS; i++)
        CHECK(send_tick(n, 2, 2));
    CHECK(nx_net_var_set(n, 2, "first", &v) && nx_net_var_set(n, 3, "second", &v));
    nx_net_flush(n);
    h_deliver(&w->h);
    CHECK(!nx_net_var_get(w->c[0]->n, 2, "first", &v) && nx_net_var_get(w->c[0]->n, 3, "second", &v));
    steps(w, 2, 20);
    CHECK(nx_net_var_get(w->c[0]->n, 2, "first", &v));
    w_free(w);
}

static void test_order(world *w)
{
    static const uint8_t other[] = {1, 0, 3, 2}, twice[] = {1, 1, 3, 2}, clash[NX_NET_TAG_LEN] = {9};
    uint8_t got[NX_NET_MODS_MAX];
    hep *c;
    w_init(w, 0, 4);
    c = w_client(w, 1, "mods-a", "build-1", 0);
    nx_net_order_set(c->n, other, 4, (const uint8_t[NX_NET_TAG_LEN]){0});
    CHECK(h_join(&w->h, w->host, c, "calm"));
    c = w_client(w, 2, "mods-a", "build-1", 0);
    nx_net_order_set(c->n, other, 4, clash);
    CHECK(!nx_net_host_order(c->n, got));
    CHECK(!h_join(&w->h, w->host, c, "Kim") && !strcmp(w->ev[2].end_reason, "order"));
    CHECK(!strcmp(w->ev[0].refused_name, "Kim") && !strcmp(w->ev[0].refused_reason, "order"));
    CHECK(nx_net_host_order(c->n, got) == 4 && !memcmp(got, "\0\1\2\3", 4));
    nx_net_order_set(c->n, got, 4, clash);
    CHECK(h_join(&w->h, w->host, c, "Kim") && !nx_net_host_order(c->n, got));
    nx_net_order_set(w->host->n, twice, 4, clash);
    c = w_client(w, 3, "mods-a", "build-1", 0);
    CHECK(!h_join(&w->h, w->host, c, "x") && !w->ev[3].ends && c->n->stats.drop_decode);
    uint8_t whole[NX_NET_MODS_MAX];
    for (int i = 0; i < NX_NET_MODS_MAX; i++)
        whole[i] = (uint8_t)i;
    nx_net_order_set(c->n, whole, NX_NET_MODS_MAX, clash);
    CHECK(c->n->norder == NX_NET_MODS_MAX && !memcmp(c->n->tags + NX_NET_TAG_LEN, clash, sizeof clash));
    w_free(w);
}

static void test_told(world *w)
{
    char name[16];
    w_init(w, 0, 4);
    nx_net *n = w->host->n;
    uint8_t buf[NX_NET_DGRAM_MAX];
    for (int i = 0; i < 20; i++) {
        snprintf(name, sizeof name, "n%d", i);
        nxn_receive(n, LOOPBACK + 200 + (uint32_t)i, 50000, buf, hello_named(n->key, NXN_HANDSHAKE_VERSION + 1, name, buf));
    }
    CHECK(w->ev[0].refusals == NXN_TOLD_BURST && !strcmp(w->ev[0].refused_name, "n3"));
    CHECK(!h_join(&w->h, w->host, w_client(w, 1, "mods-b", "build-1", 0), "Kim"));
    CHECK(w->ev[0].refusals == NXN_TOLD_BURST + 1 && !strcmp(w->ev[0].refused_name, "Kim"));
    CHECK(!h_join(&w->h, w->host, w->c[0], "Kim") && w->ev[0].refusals == NXN_TOLD_BURST + 1);
    CHECK(!h_join(&w->h, w->host, w->c[0], "Tom") && w->ev[0].refusals == NXN_TOLD_BURST + 2);
    steps(w, 1, NXN_TOLD_EARLY_MS);
    nxn_receive(n, LOOPBACK + 199, 50000, buf, hello_named(n->key, NXN_HANDSHAKE_VERSION + 1, "n0", buf));
    CHECK(w->ev[0].refusals == NXN_TOLD_BURST + 3);
    steps(w, 1, NXN_TOLD_EARLY_MS);
    nxn_receive(n, LOOPBACK + 200, 50000, buf, hello_named(n->key, NXN_HANDSHAKE_VERSION + 1, "n0", buf));
    CHECK(w->ev[0].refusals == NXN_TOLD_BURST + 4);
    w_free(w);
}

static void test_told_one_address(world *w)
{
    char name[16];
    w_init(w, 0, 4);
    hep *loud = w_client(w, 1, "mods-b", "build-1", 0), *quiet = w_client(w, 2, "mods-b", "build-1", 0);
    uint64_t start = w->h.now;
    for (int i = 0; w->h.now - start < 10 * NXN_TOLD_ONE_MS; i++) {
        snprintf(name, sizeof name, "n%d", i);
        CHECK(!h_join(&w->h, w->host, loud, name));
        steps(w, 1, NXN_TOLD_EACH_MS);
    }
    CHECK(w->ev[0].refusals >= 12 && w->ev[0].refusals <= NXN_TOLD_BURST + 10);
    int before = w->ev[0].refusals;
    CHECK(!h_join(&w->h, w->host, quiet, "Kim") && w->ev[0].refusals == before + 1 && !strcmp(w->ev[0].refused_name, "Kim"));

    CHECK(h_join(&w->h, w->host, w_client(w, 3, "mods-a", "build-1", 0), "Tom") && nx_net_kick(w->host->n, 2));
    steps(w, 4, 10);
    before = w->ev[0].refusals;
    start = w->h.now;
    for (int i = 0; i < 12; i++) {
        CHECK(!h_join(&w->h, w->host, &w->h.ep[3], "b0") && !strcmp(w->ev[3].end_reason, "banned"));
        steps(w, 1, NXN_TOLD_EACH_MS);
    }
    CHECK(w->ev[0].refusals == before + 1);
    for (int i = 0; w->h.now - start < NXN_TOLD_BANNED_MS - NXN_TOLD_EACH_MS; i++) {
        uint8_t buf[NX_NET_DGRAM_MAX];
        snprintf(name, sizeof name, "b%d", i);
        CHECK(!h_join(&w->h, w->host, &w->h.ep[3], name) && !strcmp(w->ev[3].end_reason, "banned"));
        nxn_receive(w->host->n, LOOPBACK + 3, 50000, buf, hello_named(w->host->n->key, NXN_HANDSHAKE_VERSION + 1, name, buf));
        steps(w, 1, NXN_TOLD_EACH_MS);
    }
    CHECK(w->ev[0].refusals == before + 2 && !strcmp(w->ev[0].refused_name, "b1") && !strcmp(w->ev[0].refused_reason, "banned"));
    w_free(w);
}

static void test_rejects(world *w)
{
    nx_net_about got[NX_NET_MODS_MAX];
    int total;
    hep *c;
    uint8_t key[16];
    uint64_t t0;
    w_init(w, 1, 2);
    c = w_client(w, 2, "mods-a", "build-1", 0);
    CHECK(!h_join(&w->h, w->host, c, "x") && !strcmp(w->ev[2].end_reason, "full") && w->ev[2].starts == 0);
    CHECK(nx_net_limit(c->n) == 2);
    w_free(w);
    w_init(w, 0, 4);
    c = w_client(w, 1, "mods-a", "build-2", 0);
    CHECK(!h_join(&w->h, w->host, c, "x") && !strcmp(w->ev[1].end_reason, "build"));
    c = w_client(w, 2, "mods-b", "build-1", 0);
    CHECK(!h_join(&w->h, w->host, c, "x") && !strcmp(w->ev[2].end_reason, "mods"));
    CHECK(nx_net_host_mods(c->n, got, 3, &total) == 3 && total == 4);
    CHECK(nx_net_host_mods(c->n, got, NX_NET_MODS_MAX, &total) == 4 && total == 4 && !memcmp(got, h_about, sizeof h_about));
    c = w_client(w, 3, "mods-a", "build-1", 1);
    CHECK(!h_join(&w->h, w->host, c, "x") && !strcmp(w->ev[3].end_reason, "schema"));
    CHECK(w->ev[0].joins == 0 && nx_net_state_get(c->n) == NX_NET_NONE);
    c = w_client(w, 4, "mods-a", "build-1", 0);
    CHECK(nx_net_session_key(w->host->n, key) == NX_NET_OK);
    key[15] ^= 0x40;
    t0 = w->h.now;
    CHECK(nx_net_join(c->n, LOOPBACK, w->host->ip, w->host->port, key, "eve", w->h.now) == NX_NET_OK);
    CHECK(nx_net_join(c->n, LOOPBACK, w->host->ip, w->host->port, key, "eve", w->h.now) == NX_NET_E_STATE);
    while (nx_net_state_get(c->n) == NX_NET_JOINING && w->h.now - t0 < 20000)
        h_step(&w->h, 50);
    CHECK(!strcmp(w->ev[4].end_reason, "timeout") && w->h.now - t0 >= 10000 && w->h.now - t0 <= 10100);
    CHECK(st_of(w->host).drop_tag >= 15 && w->ev[0].joins == 0);
    CHECK(nx_net_join(c->n, LOOPBACK, w->host->ip, 0, key, "eve", w->h.now) == NX_NET_E_ARG);
    CHECK(nx_net_join(c->n, LOOPBACK, w->host->ip, 5, NULL, "eve", w->h.now) == NX_NET_E_ARG);
    t0 = w->h.now;
    CHECK(nx_net_join(c->n, LOOPBACK, LOOPBACK, 49999, key, "eve", w->h.now) == NX_NET_OK);
    while (nx_net_state_get(c->n) == NX_NET_JOINING && w->h.now - t0 < 20000)
        h_step(&w->h, 50);
    CHECK(w->ev[4].ends == 2 && !strcmp(w->ev[4].end_reason, "timeout") && w->h.now - t0 >= 10000);
    w_free(w);
}

static void test_lost_handshake(world *w)
{
    static const int types[] = {NXN_T_HELLO, NXN_T_CHALLENGE, NXN_T_JOIN, NXN_T_WELCOME};
    dropf f;
    size_t i;
    for (i = 0; i < sizeof types / sizeof types[0]; i++) {
        w_init(w, 0, 4);
        memset(&f, 0, sizeof f);
        f.type = types[i];
        f.max = 2;
        w->h.filter = drop_fn;
        w->h.fctx = &f;
        CHECK(h_join(&w->h, w->host, w_client(w, 1, "mods-a", "build-1", 0), "late"));
        CHECK(f.dropped == 2 && w->ev[0].joins == 1 && w->ev[1].starts == 1 && w->ev[1].joins == 1);
        steps(w, 100, 10);
        CHECK(w->ev[0].joins == 1 && w->ev[0].leaves == 0 && w->ev[1].ends == 0);
        w_free(w);
    }
}

typedef struct fake_steam {
    uint64_t id, ticket_id, target, ended_id;
    uint32_t size, issued, cancelled;
    int begun, ended, result;
    bool offline;
    bool hold;
    int registered, unregistered;
    nxn_callback *callback;
    nxn_auth_response event;
} fake_steam;

static fake_steam *dispatch_host;

static void fake_register(nxn_callback *cb, int id)
{
    fake_steam *s = cb->session->steam.user;
    CHECK(!s->callback && !cb->flags && cb->id == 143 && id == 143);
    CHECK(cb->vtable->size(cb) == 20 && offsetof(nxn_auth_response, owner) == 12);
    cb->flags = 1;
    s->callback = cb;
    s->registered++;
    if (cb->session->is_host)
        dispatch_host = s;
}

static void fake_unregister(nxn_callback *cb)
{
    fake_steam *s = cb->session->steam.user;
    CHECK(cb == s->callback && cb->flags == 1);
    cb->flags = 0;
    s->unregistered++;
    s->callback = NULL;
    if (s == dispatch_host)
        dispatch_host = NULL;
}

static void fake_pump(void)
{
    fake_steam *s = dispatch_host;
    if (s && !s->hold && s->event.steam_id) {
        s->callback->vtable->run(s->callback, &s->event);
        s->event.steam_id = 0;
    }
}

static bool fake_online(void *user)
{
    return !((fake_steam *)user)->offline;
}

static uint64_t fake_id(void *user)
{
    return ((fake_steam *)user)->id;
}

static uint32_t fake_ticket(void *user, void *buffer, int cap, uint32_t *len, const nxn_steam_identity *target)
{
    fake_steam *s = user;
    nxn_wr w = {buffer, (size_t)cap, 0, 0};
    CHECK(sizeof *target == 136 && target->type == 16 && target->size == 8);
    s->target = target->steam_id;
    nxn_w64(&w, s->ticket_id);
    nxn_w64(&w, s->target);
    CHECK(!w.bad);
    *len = s->size;
    return ++s->issued;
}

static int fake_begin(void *user, const void *ticket, int len, uint64_t id)
{
    fake_steam *s = user;
    nxn_rd r;
    s->begun++;
    nxn_rd_init(&r, ticket, (size_t)len);
    uint64_t subject = nxn_r64(&r), target = nxn_r64(&r);
    if (s->result == NXN_STEAM_BEGIN_OK)
        s->event = (nxn_auth_response){id, subject != id || target != s->id || r.bad, subject};
    return s->result;
}

static void fake_end(void *user, uint64_t id)
{
    fake_steam *s = user;
    s->ended++;
    s->ended_id = id;
}

static void fake_cancel(void *user, uint32_t handle)
{
    fake_steam *s = user;
    CHECK(handle == s->issued && handle > s->cancelled);
    s->cancelled = handle;
}

static void attach_steam(hep *e, fake_steam *s, uint64_t id)
{
    s->id = s->ticket_id = id;
    s->size = 16;
    e->n->steam = (nxn_steam){s, fake_online, fake_id, fake_ticket, fake_begin, fake_end, fake_cancel,
                              fake_register, fake_unregister, fake_pump};
    if (e->n->is_host)
        nxn_steam_listen(e->n);
}

static char ban_line[160];

static void capture_ban(void *user, const char *line)
{
    (void)user;
    snprintf(ban_line, sizeof ban_line, "%s", line);
}

static void test_steam_bans(world *w)
{
    fake_steam host = {0}, alice = {0}, bob = {0};
    hep *a, *b, *guest;
    nxn_ban *record;
    uint32_t home;
    dropf loss = {0};
    w_init(w, 0, 4);
    a = w_client(w, 1, "mods-a", "build-1", 0);
    b = w_client(w, 2, "mods-a", "build-1", 0);
    guest = w_client(w, 3, "mods-a", "build-1", 0);
    home = guest->ip = b->ip = a->ip;
    w->host->n->cb.host_log = capture_ban;
    attach_steam(w->host, &host, UINT64_C(76561198000000000));
    attach_steam(a, &alice, host.id + 1);
    attach_steam(b, &bob, host.id + 2);
    loss.type = NXN_T_WELCOME;
    loss.max = 2;
    w->h.filter = drop_fn;
    w->h.fctx = &loss;
    CHECK(h_join(&w->h, w->host, a, "  A\nlice  "));
    CHECK(loss.dropped == 2 && alice.issued == 1 && alice.target == host.id && host.begun == 1);
    CHECK(w->host->n->peers[1].steam_id == alice.id && !alice.cancelled && !host.ended);
    w->h.filter = NULL;
    CHECK(nx_net_kick(w->host->n, 2));
    steps(w, 2, 10);
    record = &w->host->n->bans[0];
    CHECK(record->steam_id == alice.id && record->ip == home && !strcmp(record->name, "Alice"));
    CHECK(!strcmp(ban_line, "net ban (kicked) player 2"));
    CHECK(host.ended == 1 && host.ended_id == alice.id && alice.cancelled == 1);
    a->ip += 8;
    CHECK(!h_join(&w->h, w->host, a, "new name") && !strcmp(w->ev[1].end_reason, "banned"));
    CHECK(host.begun == 2 && host.ended == 2 && host.ended_id == alice.id && alice.cancelled == 2);
    a->ip = home;
    alice.offline = true;
    CHECK(!h_join(&w->h, w->host, a, "offline") && !strcmp(w->ev[1].end_reason, "banned"));
    CHECK(alice.issued == 2 && host.begun == 2);
    CHECK(h_join(&w->h, w->host, b, "Bob") && w->host->n->peers[1].steam_id == bob.id);
    nx_net_leave(b->n);
    steps(w, 2, 10);
    CHECK(bob.cancelled == 1 && host.ended == 3 && host.ended_id == bob.id && w->host->n->nbans == 1);
    nx_net_leave(w->host->n);
    CHECK(h_host(&w->h, w->host) == NX_NET_OK && w->host->n->nbans == 0);
    CHECK(h_join(&w->h, w->host, guest, "guest"));
    CHECK(nx_net_kick(w->host->n, 2));
    steps(w, 2, 10);
    CHECK(!record->steam_id && record->ip == home && !strcmp(record->name, "guest"));
    CHECK(!strcmp(ban_line, "net ban (kicked) player 2"));
    CHECK(!h_join(&w->h, w->host, a, "guest2") && !strcmp(w->ev[1].end_reason, "banned"));
    CHECK(h_join(&w->h, w->host, b, "Bob") && w->host->n->peers[1].steam_id == bob.id);
    nx_net_leave(w->host->n);
    steps(w, 2, 10);
    CHECK(host.begun == 4 && host.ended == 4 && host.ended_id == bob.id && bob.cancelled == 2);
    w_free(w);
}

static void test_steam_fallback(world *w)
{
    static const struct {
        bool wrong_owner;
        int begin_result;
        uint32_t ticket_size;
    } cases[] = {
        {true, NXN_STEAM_BEGIN_OK, 16},
        {false, 2, 16},
        {false, NXN_STEAM_BEGIN_OK, NXN_TICKET_MAX + 1},
        {false, NXN_STEAM_BEGIN_OK, 0},
    };
    fake_steam host = {0}, client = {0};
    hep *c;
    size_t i;
    dropf loss = {0};
    w_init(w, 0, 4);
    c = w_client(w, 1, "mods-a", "build-1", 0);
    attach_steam(c, &client, UINT64_C(76561198000000001));
    CHECK(h_join(&w->h, w->host, c, "guest"));
    CHECK(!client.issued && !w->host->n->peers[1].steam_id);
    nx_net_leave(c->n);
    steps(w, 2, 10);
    attach_steam(w->host, &host, client.id + 1);
    for (i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        client.ticket_id = cases[i].wrong_owner ? host.id : client.id;
        host.result = cases[i].begin_result;
        client.size = cases[i].ticket_size;
        CHECK(h_join(&w->h, w->host, c, "guest") && !w->host->n->peers[1].steam_id);
        CHECK(client.issued == (uint32_t)i + 1 && client.target == host.id);
        CHECK(client.cancelled == client.issued - (i < 2 ? 1u : 0u));
        nx_net_leave(c->n);
        steps(w, 2, 250);
        CHECK(client.cancelled == client.issued && host.ended == 1);
    }
    CHECK(host.begun == 2 && !w->host->n->nbans);
    client.size = 16;
    c->n->build[0] ^= 1;
    CHECK(!h_join(&w->h, w->host, c, "guest") && !strcmp(w->ev[1].end_reason, "build"));
    CHECK(host.begun == 3 && host.ended == 2 && host.ended_id == client.id && client.cancelled == 5);
    loss.type = NXN_T_JOIN;
    w->h.filter = drop_fn;
    w->h.fctx = &loss;
    CHECK(nx_net_join(c->n, LOOPBACK, w->host->ip, w->host->port, w->host->n->key, "guest", w->h.now) == NX_NET_OK);
    steps(w, NXN_JOIN_WAIT_MS / 100 + 10, 100);
    CHECK(loss.dropped > 1 && !strcmp(w->ev[1].end_reason, "timeout"));
    CHECK(client.issued == 6 && client.cancelled == 6 && host.begun == 3 && host.ended == 2);
    w_free(w);
}

static void test_ticket_wire(world *w)
{
    fake_steam host = {0}, client = {0};
    hep *c;
    hq *packet;
    nxn_hdr h;
    nxn_challenge_p challenge;
    nxn_join_p join;
    nxn_welcome_p welcome;
    const char *names[] = {"abcdefghijklmnopqrstuvwx", "short"};
    uint8_t *length, mac[NX_SHA256_LEN];
    int i;
    w_init(w, 0, 4);
    c = w_client(w, 1, "mods-a", "build-1", 0);
    attach_steam(w->host, &host, UINT64_C(76561198000000000));
    attach_steam(c, &client, host.id + 1);
    client.size = NXN_TICKET_MAX;
    for (i = 0; i < 2; i++) {
        nx_net_proof_set(c->n, i ? NULL : (const uint8_t[NX_NET_PROOF_LEN]){1});
        CHECK(nx_net_join(c->n, LOOPBACK, w->host->ip, w->host->port, w->host->n->key, names[i], w->h.now) == NX_NET_OK);
        packet = &w->h.q[0];
        CHECK(w->h.qn == 1 && packet->len == NXN_HELLO_MIN);
        h_deliver(&w->h);
        CHECK(w->h.qn == 1 && packet->len == 104 && !nxn_parse(c->n->key, packet->buf, packet->len, &h));
        CHECK(nxn_dec_challenge(&h, &challenge) && challenge.host_id == host.id);
        CHECK(host.begun == i && !w->host->n->peers[1].used);
        h_deliver(&w->h);
        CHECK(w->h.qn == 1 && !nxn_parse(c->n->key, packet->buf, packet->len, &h) && nxn_dec_join(&h, &join));
        CHECK(join.steam_id == client.id && join.ticket_len == NXN_TICKET_MAX && client.target == host.id);
        if (i == 0) {
            uint8_t invalid[NX_NET_DGRAM_MAX];
            CHECK(h.len == NX_NET_PAYLOAD_MAX && packet->len == 1128);
            memcpy(invalid, packet->buf, packet->len);
            invalid[NXN_HDR] ^= 1;
            nxn_tag(c->n->key, invalid, NXN_HDR + h.len, invalid + NXN_HDR + h.len);
            nxn_receive(w->host->n, c->ip, c->port, invalid, packet->len);
            CHECK(!host.begun && !w->host->n->peers[1].used);
        } else {
            length = packet->buf + NXN_HDR + h.len - 1 - NXN_TICKET_MAX - 2;
            length[0] = (uint8_t)(NXN_TICKET_MAX + 1);
            length[1] = (uint8_t)((NXN_TICKET_MAX + 1) >> 8);
            packet->buf[NXN_HDR + h.len] = 0;
            h.len++;
            packet->len = (uint16_t)nxn_build(c->n->key, &h, packet->buf);
        }
        h_deliver(&w->h);
        if (i == 0) {
            CHECK(!w->h.qn && !w->host->n->peers[1].used);
            nx_net_poll(w->host->n, w->h.now);
        }
        CHECK(host.begun == 1 && w->host->n->peers[1].steam_id == (i == 0 ? client.id : 0));
        nx_hmac_sha256(c->n->shared, 32, "nextural welcome", 16, mac);
        CHECK(w->h.qn == 1 && nxn_parse(c->n->key, packet->buf, packet->len, &h));
        CHECK(!nxn_parse(mac, packet->buf, packet->len, &h) && nxn_dec_welcome(&h, &welcome));
        CHECK(welcome.count == 2 && !strcmp(welcome.names[0], "host") && !strcmp(welcome.names[1], names[i]));
        CHECK(h.len == 57 + strlen(names[i]));
        h_deliver(&w->h);
        CHECK(nx_net_state_get(c->n) == NX_NET_JOINED && !c->n->peers[1].steam_id);
        nx_net_leave(c->n);
        h_deliver(&w->h);
    }
    CHECK(client.cancelled == 2 && host.ended == 1 && host.ended_id == client.id);
    w_free(w);
}

static int fake_proven(void *user, const uint8_t key[16], int role, const uint8_t nonce[16],
                       const uint8_t pub[NX_NET_PUBLIC_LEN], const uint8_t proof[NX_NET_PROOF_LEN], uint8_t account[NX_NET_ACCOUNT_LEN],
                       char name[NX_NET_PEER_NAME_MAX + 1])
{
    (void)user;
    if (proof[0] != role || memcmp(proof + 1, nonce, 16) || memcmp(proof + 17, key, 16) || memcmp(proof + 58, pub, NX_NET_PUBLIC_LEN))
        return 0;
    memset(account, proof[33], NX_NET_ACCOUNT_LEN);
    memcpy(name, proof + 34, NX_NET_PEER_NAME_MAX);
    return 1;
}

static void state(uint8_t proof[NX_NET_PROOF_LEN], const nx_net *n, int role, const uint8_t *nonce, const uint8_t key[16],
                  int account, const char *name)
{
    memset(proof, 0, NX_NET_PROOF_LEN);
    proof[0] = (uint8_t)role;
    if (nonce)
        memcpy(proof + 1, nonce, 16);
    memcpy(proof + 17, key, 16);
    proof[33] = (uint8_t)account;
    memcpy(proof + 34, name, strlen(name));
    nx_net_public(n, proof + 58);
}

static int join_known(world *w, hep *c, int account, const char *name, const char *said)
{
    uint8_t key[16], nonce[16], proof[NX_NET_PROOF_LEN];
    static uint8_t count;
    CHECK(nx_net_session_key(w->host->n, key) == NX_NET_OK);
    memset(nonce, 0x40 + ++count, sizeof nonce);
    CHECK(nx_net_prepare(c->n, LOOPBACK, 0, key, nonce, w->h.now) == NX_NET_OK);
    state(proof, c->n, 2, nonce, key, account, name);
    nx_net_proof_set(c->n, account ? proof : NULL);
    return h_join(&w->h, w->host, c, said);
}

static int seen_as(nx_net *n, int id, const char *name, int known)
{
    nx_net_peer list[NX_NET_PEERS_MAX];
    int count = nx_net_peers(n, list, NX_NET_PEERS_MAX);
    for (int i = 0; i < count; i++)
        if (list[i].id == id)
            return !strcmp(list[i].name, name) && list[i].known == known;
    return 0;
}

static void test_steam_peer_update(world *w)
{
    static const uint8_t record[] = {NXN_R_SYS, 0, NXN_SYS_JOIN, 5, 0, 3, 3, 'B', 'o', 'b'};
    fake_steam host = {0}, bob = {0};
    nx_net_peer peers[3];
    nxn_hdr h;
    capf capture = {0};
    hep *b;
    w_init(w, 1, 4);
    attach_steam(w->host, &host, UINT64_C(76561198000000000));
    b = w_client(w, 2, "mods-a", "build-1", 0);
    attach_steam(b, &bob, host.id + 1);
    capture.sport = w->host->port;
    capture.type = NXN_T_DATA;
    w->h.filter = cap_fn;
    w->h.fctx = &capture;
    CHECK(h_join(&w->h, w->host, b, "Bob") && w->host->n->peers[2].steam_id == bob.id);
    CHECK(capture.got == 1 && capture.pkt.dport == w->c[0]->port);
    CHECK(!nxn_parse(w->host->n->peers[1].tx_key, capture.pkt.buf, capture.pkt.len, &h) && h.flags == 1 &&
          h.len == 2 + sizeof record && !memcmp(h.payload + 2, record, sizeof record));
    CHECK(nx_net_peers(w->c[0]->n, peers, 3) == 3 && peers[2].id == 3 && !strcmp(peers[2].name, "Bob"));
    CHECK(!w->c[0]->n->peers[2].ip && !w->c[0]->n->peers[2].steam_id);
    w_free(w);
    CHECK(host.ended == 1 && host.ended_id == bob.id && bob.cancelled == 1);
}

static void test_ban_capacity(world *w)
{
    fake_steam host = {0}, client = {0};
    uint64_t first = UINT64_C(76561198000000001);
    hep *c;
    int i;
    w_init(w, 0, 4);
    w->host->n->cb.host_log = capture_ban;
    c = w_client(w, 1, "mods-a", "build-1", 0);
    attach_steam(w->host, &host, first - 1);
    attach_steam(c, &client, first);
    for (i = 0; i <= NXN_BANS; i++) {
        client.id = client.ticket_id = first + (uint64_t)i;
        CHECK(h_join(&w->h, w->host, c, "housemate"));
        CHECK(nx_net_kick(w->host->n, 2));
        steps(w, 13, 200);
    }
    CHECK(w->host->n->nbans == 1024 && w->host->n->bans[0].steam_id == first + 1 &&
          w->host->n->bans[NXN_BANS - 1].steam_id == first + NXN_BANS);
    client.id = client.ticket_id = first + 1;
    CHECK(!h_join(&w->h, w->host, c, "banned") && !strcmp(w->ev[1].end_reason, "banned"));
    client.id = client.ticket_id = first;
    CHECK(h_join(&w->h, w->host, c, "first"));
    w_free(w);
    CHECK(host.begun == host.ended && client.issued == client.cancelled);
}

static void begin_held(world *w, hep *client)
{
    CHECK(nx_net_join(client->n, LOOPBACK, w->host->ip, w->host->port, w->host->n->key,
                      "player", w->h.now) == NX_NET_OK);
    for (int i = 0; i < 3; i++)
        h_deliver(&w->h);
}

static void test_validation(world *w)
{
    fake_steam host = {0}, player = {0}, other = {0};
    nx_net_ban list[2];
    w_init(w, 0, 4);
    hep *a = w_client(w, 1, "mods-a", "build-1", 0);
    hep *b = w_client(w, 2, "mods-a", "build-1", 0);
    nx_net *n = w->host->n;
    attach_steam(w->host, &host, 100);
    attach_steam(a, &player, 101);
    attach_steam(b, &other, 101);
    player.ticket_id = 102;
    CHECK(h_join(&w->h, w->host, a, "claim") && host.begun == 1 && host.ended == 1);
    CHECK(!n->peers[1].steam_id && nx_net_kick(n, 2));
    steps(w, 2, 10);
    CHECK(nx_net_bans(n, list, 2) == 1 && list[0].kind == NX_NET_BAN_IP);
    CHECK(h_join(&w->h, w->host, b, "account") && n->peers[1].steam_id == other.id);
    host.event = (nxn_auth_response){other.id, 2, other.id};
    h_step(&w->h, 10);
    CHECK(n->peers[1].used && !n->peers[1].steam_id && host.ended == 2);
    nx_net_leave(b->n);
    steps(w, 2, 10);
    CHECK(nx_net_remove_ban(n, list[0].index));
    player.ticket_id = player.id;
    host.hold = true;
    begin_held(w, a);
    CHECK(w->ev[0].joins == 2 && !n->peers[1].used && nx_net_state_get(a->n) == NX_NET_JOINING);
    int pending_begins = host.begun;
    nxn_auth_response unrelated = {103, 0, 103};
    host.callback->vtable->run(host.callback, &unrelated);
    b->ip = a->ip;
    CHECK(h_join(&w->h, w->host, b, "duplicate") && !n->peers[1].steam_id);
    CHECK(host.begun == pending_begins && nx_net_kick(n, 2));
    steps(w, 2, 10);
    host.event.owner = 999;
    host.hold = false;
    steps(w, 2, 10);
    CHECK(nx_net_state_get(a->n) == NX_NET_JOINED && n->peers[1].steam_id == player.id);
    b->ip++;
    CHECK(h_join(&w->h, w->host, b, "second") && !n->peers[2].steam_id);
    CHECK(host.begun == pending_begins && !nx_net_bans(b->n, list, 2) && !nx_net_remove_ban(b->n, 0));
    host.event = (nxn_auth_response){player.id, 6, 999};
    h_step(&w->h, 10);
    CHECK(!n->peers[1].used && !strcmp(w->ev[1].end_reason, "kicked") && host.ended == 3);
    CHECK(nx_net_bans(n, list, 2) == 1 && list[0].kind == NX_NET_BAN_IP && !strcmp(list[0].name, "duplicate"));
    nx_net_leave(n);
    CHECK(host.registered == 1 && host.unregistered == 1 && !host.callback);
    w_free(w);
    CHECK(player.registered == player.unregistered && other.registered == other.unregistered);
}

static void test_validation_deadline(world *w)
{
    fake_steam host = {0}, player = {0};
    w_init(w, 0, 4);
    hep *c = w_client(w, 1, "mods-a", "build-1", 0);
    nx_net *n = w->host->n;
    attach_steam(w->host, &host, 110);
    attach_steam(c, &player, 111);
    host.hold = true;
    CHECK(nx_net_join(c->n, LOOPBACK, w->host->ip, w->host->port, n->key, "slow", w->h.now) == NX_NET_OK);
    h_step(&w->h, 9000);
    steps(w, 2, 10);
    CHECK(host.begun == 1 && player.issued == 1 && !n->peers[1].used);
    steps(w, 9, 500);
    h_step(&w->h, 499);
    CHECK(nx_net_state_get(c->n) == NX_NET_JOINING && !n->peers[1].used && !host.ended);
    h_step(&w->h, 1);
    CHECK(nx_net_state_get(c->n) == NX_NET_JOINED && host.begun == 1 && host.ended == 1);
    host.hold = false;
    h_step(&w->h, 10);
    CHECK(!n->peers[1].steam_id && nx_net_kick(n, 2));
    CHECK(n->nbans == 1 && !n->bans[0].steam_id && player.issued == 1);
    w_free(w);
    CHECK(host.ended == 1 && player.cancelled == 1);
}

static void test_pending_capacity(world *w)
{
    fake_steam host = {0}, player = {0};
    w_init(w, 0, 2);
    hep *c = w_client(w, 1, "mods-a", "build-1", 0);
    attach_steam(w->host, &host, 120);
    attach_steam(c, &player, 121);
    host.hold = true;
    for (int i = 0; i < NXN_PENDING_MAX; i++) {
        begin_held(w, c);
        CHECK(host.begun == i + 1 && !host.ended && !w->ev[0].joins);
        nx_net_leave(c->n);
        player.ticket_id = ++player.id;
        c->ip++;
    }
    CHECK(!h_join(&w->h, w->host, c, "last") && !strcmp(w->ev[1].end_reason, "busy"));
    nx_net_leave(w->host->n);
    CHECK(host.begun == NXN_PENDING_MAX && host.ended == NXN_PENDING_MAX && host.unregistered == 1);
    w_free(w);
}

static int file_bytes(const char *path, uint8_t *out, size_t cap)
{
    FILE *f = fopen(path, "rb");
    if (!f)
        return -1;
    size_t count = fread(out, 1, cap, f);
    int ok = !ferror(f) && fgetc(f) == EOF;
    fclose(f);
    return ok ? (int)count : -1;
}

static void test_ban_file(world *w, const char *path)
{
    static const char preserved[] = "# comment\r\n\nunknown\0binary\r\nip 300.2.1.0 1 bad\nlast";
    nx_net_ban list[4];
    uint8_t contents[512];
    uint64_t now = (uint64_t)time(NULL);
    FILE *seed = fopen(path, "wb");
    CHECK(seed != NULL);
    if (!seed)
        return;
    fprintf(seed, "steam 777 1 Old Name\nip 10.0.0.1 %llu expired\nip 10.0.0.2 %llu live\r\n",
            (unsigned long long)(now - NXN_IP_BAN_SECONDS), (unsigned long long)now);
    CHECK(fwrite(preserved, 1, sizeof preserved - 1, seed) == sizeof preserved - 1 && !fclose(seed));
    FILE *old = fopen(path, "rb");
    struct stat before, after;
    CHECK(old && !fstat(fileno(old), &before));
    w_init_at(w, 0, 4, path);
    nx_net *n = w->host->n;
    CHECK(!stat(path, &after) && before.st_ino != after.st_ino);
    if (old) {
        uint8_t raw[512];
        size_t got = fread(raw, 1, sizeof raw - 1, old);
        raw[got] = 0;
        CHECK(strstr((char *)raw, " expired\n") && !fclose(old));
    }
    int len = file_bytes(path, contents, sizeof contents - 1);
    CHECK(len >= (int)sizeof preserved && !memcmp(contents + len - (sizeof preserved - 1), preserved, sizeof preserved - 1));
    if (len > 0) {
        contents[len] = 0;
        CHECK(!strstr((char *)contents, "expired") && strstr((char *)contents, "steam 777 1 Old Name\nip 10.0.0.2 ") == (char *)contents);
    }
    nx_net_leave(n);
    n->cb.host_log = capture_ban;
    CHECK(h_host(&w->h, w->host) == NX_NET_OK && strstr(ban_line, "malformed"));
    CHECK(!stat(path, &before) && before.st_ino == after.st_ino);
    CHECK(nx_net_bans(n, list, 4) == 2 && list[0].kind == NX_NET_BAN_STEAM && list[0].time == 1 &&
          !strcmp(list[0].name, "Old Name") && list[1].kind == NX_NET_BAN_IP && list[1].time == now);
    CHECK(nxn_banned(n, 777, 0, NULL) && !nxn_banned(n, 0, 0x0a000001, NULL) && nxn_banned(n, 0, 0x0a000002, NULL));
    hep *p = w_client(w, 1, "mods-a", "build-1", 0);
    CHECK(h_join(&w->h, w->host, p, "  New\r Guest ") && nx_net_kick(n, 2));
    CHECK(!stat(path, &after) && before.st_ino != after.st_ino);
    len = file_bytes(path, contents, sizeof contents - 1);
    CHECK(len >= (int)sizeof preserved && !memcmp(contents + len - (sizeof preserved - 1), preserved, sizeof preserved - 1));
    if (len > 0) {
        contents[len] = 0;
        CHECK(!strstr((char *)contents, "expired") && strstr((char *)contents, "ip 127.0.0.2 ") &&
              strstr((char *)contents, " New Guest\n"));
    }
    w_free(w);
    w_init_at(w, 0, 4, path);
    n = w->host->n;
    CHECK(nx_net_bans(n, list, 4) == 3 && nxn_banned(n, 0, LOOPBACK + 1, NULL));
    CHECK(!nx_net_remove_ban(n, -1) && !nx_net_remove_ban(n, 3) && nx_net_remove_ban(n, list[0].index));
    nx_net_leave(n);
    CHECK(h_host(&w->h, w->host) == NX_NET_OK && !nxn_banned(n, 777, 0, NULL) && nx_net_bans(n, list, 4) == 2);
    fake_steam host = {0}, account = {0};
    attach_steam(w->host, &host, 700);
    p = w_client(w, 1, "mods-a", "build-1", 0);
    attach_steam(p, &account, 777);
    CHECK(h_join(&w->h, w->host, p, "Verified") && nx_net_kick(n, 2));
    w_free(w);
    w_init_at(w, 0, 4, path);
    CHECK(nxn_banned(w->host->n, 777, LOOPBACK + 8, NULL) && nx_net_bans(w->host->n, list, 4) == 3);
    w_free(w);
}

static int not_from(void *port, hq *p)
{
    return p->sport != *(const uint16_t *)port;
}

static void test_numbered_again(world *w)
{
    nx_net_peer seen[NX_NET_PEERS_MAX];
    uint16_t crashed = 41003;
    w_init(w, 1, NX_NET_PEERS_MAX);
    CHECK(h_join(&w->h, w->host, w_client(w, 2, "mods-a", "build-1", 0), "Player"));
    hep *second = w_client(w, 3, "mods-a", "build-1", 0);
    second->ip += 5;
    CHECK(h_join(&w->h, w->host, second, "Player"));
    w->h.filter = not_from;
    w->h.fctx = &crashed;
    steps(w, NXN_GONE_MS / 100 + 1, 100);
    hep *back = w_client(w, 4, "mods-a", "build-1", 0);
    back->ip = second->ip;
    CHECK(h_join(&w->h, w->host, back, "Player"));
    steps(w, 4, 10);
    int n = nx_net_peers(w->host->n, seen, NX_NET_PEERS_MAX), found = 0;
    for (int j = 0; j < n; j++)
        found += !strcmp(seen[j].name, "Player (2)");
    CHECK(n == 4 && found == 1);
    w_free(w);
}

static void test_names_again(world *w)
{
    static const struct {
        uint64_t silent;
        uint32_t away;
        const char *wish, *name;
        int n;
    } cases[] = {{NXN_GONE_MS + 100, 0, "ann", "ann", 3}, {NXN_GONE_MS - 1000, 0, "Ann", "Ann (2)", 4},
                 {NXN_GONE_MS + 100, 7, "Ann", "Ann (2)", 4}, {NXN_GONE_MS + 100, 0, "Bea", "Bea", 4}};
    for (size_t i = 0; i < sizeof cases / sizeof *cases; i++) {
        nx_net_peer seen[NX_NET_PEERS_MAX];
        uint16_t crashed = 41002;
        w_init(w, 1, NX_NET_PEERS_MAX);
        CHECK(h_join(&w->h, w->host, w_client(w, 2, "mods-a", "build-1", 0), "Ann"));
        w->h.filter = not_from;
        w->h.fctx = &crashed;
        steps(w, (int)(cases[i].silent / 100), 100);
        hep *back = w_client(w, 3, "mods-a", "build-1", 0);
        back->ip = w->c[1]->ip + cases[i].away;
        CHECK(h_join(&w->h, w->host, back, cases[i].wish));
        steps(w, 4, 10);
        int n = nx_net_peers(w->c[0]->n, seen, NX_NET_PEERS_MAX), found = 0;
        CHECK(n == cases[i].n && nx_net_peers(w->host->n, seen, NX_NET_PEERS_MAX) == n);
        for (int j = 0; j < n; j++)
            found += !strcmp(seen[j].name, cases[i].name);
        CHECK(found == 1);
        w_free(w);
    }
}

static void test_namesakes(world *w, const char *path)
{
    static const char dog[] = "Olive The Dog", other[] = "Olive The Dog (2)", longest[] = "ABCDEFGHIJKLMNOPQRSTUVWX";
    hep *a, *b, *c, *d;
    w_init_at(w, 0, 5, path);
    a = w_client(w, 1, "mods-a", "build-1", 0);
    b = w_client(w, 2, "mods-a", "build-1", 0);
    c = w_client(w, 3, "mods-a", "build-1", 0);
    d = w_client(w, 4, "mods-a", "build-1", 0);
    for (int i = 0; i < w->h.nep; i++)
        w->h.ep[i].n->cb.proven = fake_proven;
    CHECK(join_known(w, a, 0x5e, dog, "a") && join_known(w, b, 0, "", dog));
    steps(w, 10, 20);
    CHECK(seen_as(w->host->n, 2, dog, 1) && seen_as(w->host->n, 3, other, 0) && seen_as(b->n, 2, dog, 1));
    CHECK(join_known(w, c, 0xa1, dog, "c") && join_known(w, d, 7, "Kim", "d"));
    steps(w, 10, 20);
    CHECK(seen_as(w->host->n, 2, "5E5E Olive The Dog", 1) && seen_as(w->host->n, 3, other, 0) &&
          seen_as(w->host->n, 4, "A1A1 Olive The Dog", 1) && seen_as(w->host->n, 5, "Kim", 1));
    CHECK(seen_as(d->n, 2, "5E5E Olive The Dog", 1) && seen_as(d->n, 4, "A1A1 Olive The Dog", 1) && seen_as(d->n, 3, other, 0));
    CHECK(seen_as(a->n, 4, "A1A1 Olive The Dog", 1) && seen_as(c->n, 2, "5E5E Olive The Dog", 1) && seen_as(c->n, 3, other, 0));
    CHECK(nx_net_kick(w->host->n, 4) && nx_net_kick(w->host->n, 5));
    steps(w, 10, 20);
    CHECK(seen_as(w->host->n, 2, dog, 1) && seen_as(b->n, 2, dog, 1));
    w_free(w);
    w_init_at(w, 0, 3, path);
    a = w_client(w, 1, "mods-a", "build-1", 0);
    b = w_client(w, 2, "mods-a", "build-1", 0);
    w->host->n->cb.proven = a->n->cb.proven = b->n->cb.proven = fake_proven;
    CHECK(join_known(w, a, 1, longest, "a") && join_known(w, b, 2, longest, "b"));
    CHECK(seen_as(w->host->n, 2, "0101 ABCDEFGHIJKLMNOPQRS", 1) && seen_as(w->host->n, 3, "0202 ABCDEFGHIJKLMNOPQRS", 1));
    nx_net_peer list[3];
    CHECK(nx_net_peers(w->host->n, list, 3) == 3 && !strcmp(list[1].original, longest) && !strcmp(list[2].original, longest));
    w_free(w);
    remove(path);
    w_init_at(w, 0, 5, path);
    for (int i = 1; i < 5; i++)
        w_client(w, i, "mods-a", "build-1", 0);
    for (int i = 0; i < w->h.nep; i++)
        w->h.ep[i].n->cb.proven = fake_proven;
    CHECK(join_known(w, &w->h.ep[1], 2, "Kim", "a") && join_known(w, &w->h.ep[2], 4, "0202 Kim", "b"));
    steps(w, 10, 20);
    CHECK(seen_as(w->host->n, 2, "Kim", 1) && seen_as(w->host->n, 3, "0404 0202 Kim", 1) && seen_as(w->h.ep[1].n, 3, "0404 0202 Kim", 1));
    CHECK(join_known(w, &w->h.ep[3], 3, "Kim", "c") && join_known(w, &w->h.ep[4], 5, "O2O2 Kim", "d"));
    steps(w, 10, 20);
    CHECK(seen_as(w->host->n, 2, "0202 Kim", 1) && seen_as(w->host->n, 3, "0404 0202 Kim", 1) &&
          seen_as(w->host->n, 4, "0303 Kim", 1) && seen_as(w->host->n, 5, "0505 O2O2 Kim", 1));
    for (int i = 2; i < 6; i++)
        CHECK(nx_net_kick(w->host->n, i));
    nx_net_ban bans[8];
    int count = nx_net_bans(w->host->n, bans, 8);
    CHECK(count == 4);
    for (int i = 0; i < count; i++)
        for (int j = 0; j < i; j++)
            CHECK(strcmp(bans[i].name, bans[j].name));
    CHECK(count == 4 && !strcmp(bans[0].name, "0202 Kim") && !strcmp(bans[1].name, "0404 0202 Kim"));
    w_free(w);
    static const uint8_t account[NX_NET_ACCOUNT_LEN] = {0xdd, 0xc1};
    char shown[NX_NET_PEER_NAME_MAX + 1];
    CHECK(nx_net_shown_name(shown, account, "1337 Kim") && !strcmp(shown, "DDC1 1337 Kim"));
    CHECK(nx_net_shown_name(shown, account, "FEED ABCDEFGHIJKLMNOPQRS") && !strcmp(shown, "DDC1 FEED ABCDEFGHIJKLMN"));
    CHECK(!nx_net_shown_name(shown, account, longest) && !strcmp(shown, longest));
    CHECK(!nx_net_shown_name(shown, account, "1337") && !nx_net_shown_name(shown, account, "13375 Kim"));
    remove(path);
    w_init_at(w, 0, 6, path);
    for (int i = 1; i < 6; i++)
        w_client(w, i, "mods-a", "build-1", 0);
    for (int i = 0; i < w->h.nep; i++)
        w->h.ep[i].n->cb.proven = fake_proven;
    static const char *const alike[] = {dog, "OIive The Dog", "0live The Dog", "Olive The Dot", "Olive The D"};
    static const char *const told[] = {"0101 Olive The Dog", "0202 OIive The Dog", "0303 0live The Dog", "Olive The Dot", "Olive The D"};
    for (int i = 0; i < 5; i++)
        CHECK(join_known(w, &w->h.ep[i + 1], i + 1, alike[i], "a"));
    steps(w, 10, 20);
    for (int i = 0; i < 5; i++)
        CHECK(seen_as(w->host->n, i + 2, told[i], 1) && seen_as(w->h.ep[i ? 1 : 2].n, i + 2, told[i], 1));
    for (int i = 2; i < 7; i++)
        CHECK(nx_net_kick(w->host->n, i));
    count = nx_net_bans(w->host->n, bans, 8);
    CHECK(count == 5);
    for (int i = 0; i < count; i++)
        CHECK(!strcmp(bans[i].name, told[i]));
    w_free(w);
}

static void test_statements(world *w, const char *path)
{
    uint8_t proof[NX_NET_PROOF_LEN], key[16], other[16], text[256];
    nx_net_ban bans[4];
    hep *a, *b, *c, *d;
    hq join;
    capf cap = {0};
    int before, len;
    w_init_at(w, 0, 4, path);
    a = w_client(w, 1, "mods-a", "build-1", 0);
    b = w_client(w, 2, "mods-a", "build-1", 0);
    c = w_client(w, 3, "mods-a", "build-1", 0);
    d = w_client(w, 4, "mods-a", "build-1", 0);
    w->host->n->cb.host_log = capture_ban;
    for (int i = 0; i < w->h.nep; i++)
        w->h.ep[i].n->cb.proven = fake_proven;
    CHECK(nx_net_session_key(w->host->n, key) == NX_NET_OK);
    memset(other, 9, sizeof other);
    state(proof, w->host->n, 1, NULL, key, 1, "Mara");
    nx_net_proof_set(w->host->n, proof);
    cap.sport = a->port;
    cap.type = NXN_T_JOIN;
    w->h.filter = cap_fn;
    w->h.fctx = &cap;
    CHECK(join_known(w, a, 2, "Kim", "liar"));
    CHECK(join_known(w, b, 0, "", "guest"));
    CHECK(join_known(w, c, 3, "Tom", "x"));
    steps(w, 10, 20);
    CHECK(cap.got && seen_as(w->host->n, 1, "host", 1) && seen_as(w->host->n, 2, "Kim", 1) &&
          seen_as(w->host->n, 3, "guest", 0) && seen_as(w->host->n, 4, "Tom", 1));
    CHECK(seen_as(b->n, 1, "Mara", 1) && seen_as(b->n, 2, "Kim", 1) && seen_as(b->n, 3, "guest", 0) &&
          seen_as(b->n, 4, "Tom", 1));
    CHECK(seen_as(a->n, 1, "Mara", 1) && seen_as(a->n, 2, "Kim", 1) && seen_as(a->n, 4, "Tom", 1));
    CHECK(seen_as(c->n, 1, "Mara", 1) && seen_as(c->n, 2, "Kim", 1) && seen_as(c->n, 3, "guest", 0));

    join = cap.pkt;
    before = w->ev[0].leaves;
    for (int i = 0; i < 3; i++)
        nxn_receive(w->host->n, LOOPBACK + 70, 47000, join.buf, join.len);
    steps(w, 5, 20);
    CHECK(w->ev[0].leaves == before && seen_as(w->host->n, 2, "Kim", 1));

    CHECK(nx_net_kick(w->host->n, 3));
    steps(w, 5, 20);
    CHECK(join_known(w, d, 2, "Kim", "again"));
    steps(w, 5, 20);
    CHECK(w->ev[0].leaves == before + 2 && w->ev[1].ends == 1 && !strcmp(w->ev[1].end_reason, "elsewhere"));
    CHECK(!strcmp(w->ev[0].leave_reason, "timeout") && w->ev[3].last_leave == 2 && !strcmp(w->ev[3].leave_reason, "timeout"));
    CHECK(seen_as(w->host->n, 2, "Kim", 1) && w->host->n->peers[1].port == d->port);

    CHECK(nx_net_kick(w->host->n, 2));
    steps(w, 5, 20);
    CHECK(nx_net_bans(w->host->n, bans, 4) == 2 && bans[0].kind == NX_NET_BAN_IP && bans[1].kind == NX_NET_BAN_ACCOUNT &&
          !strcmp(bans[1].name, "Kim"));
    CHECK(!strcmp(ban_line, "net ban (kicked) player 2"));
    CHECK(!join_known(w, d, 0, "", "Kim") && !strcmp(w->ev[4].end_reason, "banned"));
    CHECK(join_known(w, d, 7, "Sis", "Sis"));
    nx_net_leave(d->n);
    steps(w, 5, 20);
    d->ip += 30;
    CHECK(!join_known(w, d, 2, "Kim", "Kim") && !strcmp(w->ev[4].end_reason, "banned"));
    CHECK(join_known(w, d, 5, "Ann", "Ann"));
    nx_net_leave(d->n);
    steps(w, 5, 20);

    nx_net_signed_only(w->host->n, 1);
    a->ip += 40;
    CHECK(!join_known(w, a, 0, "", "nobody") && !strcmp(w->ev[1].end_reason, "signed"));
    CHECK(nx_net_prepare(a->n, LOOPBACK, 0, key, other, w->h.now) == NX_NET_OK);
    state(proof, a->n, 1, other, key, 6, "Role");
    nx_net_proof_set(a->n, proof);
    CHECK(!h_join(&w->h, w->host, a, "Role") && !strcmp(w->ev[1].end_reason, "signed"));
    CHECK(join_known(w, a, 6, "Eve", "Eve") && seen_as(w->host->n, 2, "Eve", 1));
    w->h.filter = NULL;
    w_free(w);
    len = file_bytes(path, text, sizeof text - 1);
    text[len < 0 ? 0 : len] = 0;
    CHECK(strstr((char *)text, "account 02020202020202020202020202020202 ") && strstr((char *)text, " Kim\n"));
    w_init_at(w, 0, 4, path);
    memset(other, 2, sizeof other);
    CHECK(nxn_banned(w->host->n, 0, LOOPBACK + 99, other) && !nxn_banned(w->host->n, 0, LOOPBACK + 99, NULL));
    nxn_peer twin = {.known = 1, .ip = LOOPBACK + 98, .name = "Kim", .account = {3}};
    nxn_ban_peer(w->host->n, &twin, "kicked");
    for (int i = 0; i < w->host->n->nbans; i++)
        if (w->host->n->bans[i].ip == twin.ip || w->host->n->bans[i].account[0] == 3)
            w->host->n->bans[i].time -= 5;
    len = nx_net_bans(w->host->n, bans, 4);
    int kims = 0, second = -1;
    for (int i = 0; i < len; i++) {
        kims += !strcmp(bans[i].name, "0202 Kim");
        if (!strcmp(bans[i].name, "0300 Kim"))
            second = bans[i].index;
    }
    CHECK(kims == 1 && second >= 0 && nx_net_remove_ban(w->host->n, second));
    len = nx_net_bans(w->host->n, bans, 4);
    kims = 0;
    for (int i = 0; i < len; i++)
        kims += !strcmp(bans[i].name, "Kim");
    CHECK(kims == 1);
    int bans_held = w->host->n->nbans;
    len = nx_net_bans(w->host->n, bans, 4);
    for (int i = 0; i < len; i++)
        if (bans[i].kind == NX_NET_BAN_ACCOUNT)
            CHECK(nx_net_remove_ban(w->host->n, bans[i].index));
    CHECK(!nxn_banned(w->host->n, 0, LOOPBACK + 99, other) && w->host->n->nbans == bans_held - 2);
    w_free(w);
}

static uint8_t stolen[2][NX_NET_PROOF_LEN], stolen_nonce[16];

static int steal(void *user, const uint8_t key[16], int role, const uint8_t nonce[16],
                 const uint8_t pub[NX_NET_PUBLIC_LEN], const uint8_t proof[NX_NET_PROOF_LEN],
                 uint8_t account[NX_NET_ACCOUNT_LEN], char name[NX_NET_PEER_NAME_MAX + 1])
{
    memcpy(stolen[role - 1], proof, NX_NET_PROOF_LEN);
    if (role == 2)
        memcpy(stolen_nonce, nonce, 16);
    return fake_proven(user, key, role, nonce, pub, proof, account, name);
}

static int enter(world *w, hep *host, hep *c, const uint8_t key[16], const uint8_t nonce[16], const uint8_t *proof,
                 const char *said)
{
    CHECK(nx_net_prepare(c->n, LOOPBACK, 0, key, nonce, w->h.now) == NX_NET_OK);
    nx_net_proof_set(c->n, proof);
    CHECK(nx_net_join(c->n, LOOPBACK, host->ip, host->port, key, said, w->h.now) == NX_NET_OK);
    for (int i = 0; i < 300 && nx_net_state_get(c->n) == NX_NET_JOINING; i++)
        h_step(&w->h, 10);
    steps(w, 5, 20);
    return nx_net_state_get(c->n) == NX_NET_JOINED;
}

static void test_stolen_statement(world *w)
{
    uint8_t key[16], nonce[16], proof[NX_NET_PROOF_LEN];
    hep *kim, *thief, *late;
    w_init(w, 0, 4);
    kim = w_client(w, 1, "mods-a", "build-1", 0);
    thief = w_client(w, 2, "mods-a", "build-1", 0);
    late = w_client(w, 3, "mods-a", "build-1", 0);
    thief->ip += 10;
    for (int i = 0; i < w->h.nep; i++)
        w->h.ep[i].n->cb.proven = steal;
    CHECK(nx_net_session_key(w->host->n, key) == NX_NET_OK);
    state(proof, w->host->n, 1, NULL, key, 1, "Mara");
    nx_net_proof_set(w->host->n, proof);
    memset(nonce, 1, sizeof nonce);
    CHECK(enter(w, w->host, thief, key, nonce, NULL, "thief"));
    CHECK(join_known(w, kim, 2, "Kim", "Kim"));
    steps(w, 10, 20);
    CHECK(stolen[0][0] == 1 && stolen[1][0] == 2 && seen_as(thief->n, 1, "Mara", 1) && seen_as(thief->n, 3, "Kim", 1));
    nx_net_leave(thief->n);
    steps(w, 5, 20);

    for (int i = 0; i < NXN_SPENT + 1; i++) {
        memset(nonce, i, sizeof nonce);
        nonce[0] = 0xee;
        CHECK(enter(w, w->host, thief, key, nonce, NULL, "thief"));
        nx_net_leave(thief->n);
        steps(w, NXN_JOIN_EACH_MS / 100, 100);
    }
    CHECK(!enter(w, w->host, thief, key, stolen_nonce, stolen[1], "thief"));
    CHECK(seen_as(w->host->n, 3, "Kim", 1) && nx_net_state_get(kim->n) == NX_NET_JOINED);
    nx_net_leave(thief->n);
    nx_net_leave(kim->n);
    steps(w, 50, 100);
    CHECK(enter(w, w->host, thief, key, stolen_nonce, stolen[1], "thief") && seen_as(w->host->n, 2, "thief", 0));
    nx_net_leave(thief->n);
    steps(w, 5, 20);

    nx_net_leave(w->host->n);
    steps(w, 5, 20);
    CHECK(nx_net_prepare(thief->n, LOOPBACK, 0, key, NULL, w->h.now) == NX_NET_OK);
    nx_net_proof_set(thief->n, stolen[0]);
    CHECK(h_host(&w->h, thief) == NX_NET_OK);
    memset(nonce, 7, sizeof nonce);
    CHECK(enter(w, thief, late, key, nonce, NULL, "late") && seen_as(late->n, 1, "host", 0));

    nx_net_leave(late->n);
    steps(w, 5, 20);
    CHECK(nx_net_prepare(w->host->n, LOOPBACK, 0, key, NULL, w->h.now) == NX_NET_OK);
    CHECK(h_host(&w->h, w->host) == NX_NET_OK);
    nx_net_signed_only(w->host->n, 1);
    memset(nonce, 8, sizeof nonce);
    CHECK(nx_net_prepare(kim->n, LOOPBACK, 0, key, nonce, w->h.now) == NX_NET_OK);
    state(proof, kim->n, 2, nonce, key, 2, "Kim");
    CHECK(enter(w, thief, kim, key, nonce, proof, "Kim") && seen_as(thief->n, 2, "Kim", 1));
    CHECK(!enter(w, w->host, late, key, stolen_nonce, stolen[1], "late") && !strcmp(w->ev[3].end_reason, "signed"));
    nxn_seat seat = thief->n->peers[1].seat;
    uint8_t account[NX_NET_ACCOUNT_LEN], text[80];
    char name[NX_NET_PEER_NAME_MAX + 1];
    memcpy(text, "nextural seat 1\n", 16);
    memcpy(text + 16, w->host->n->pub, 32);
    memcpy(text + 48, seat.nonce, 16);
    memcpy(text + 64, seat.cookie, 16);
    CHECK(steal(NULL, key, 2, seat.nonce, seat.pub, seat.proof, account, name));
    CHECK(!nxo_signed(text, sizeof text, seat.signature, (const uint8_t(*)[32]) & seat.pub, 1));
    memcpy(text + 16, thief->n->pub, 32);
    CHECK(nxo_signed(text, sizeof text, seat.signature, (const uint8_t(*)[32]) & seat.pub, 1));
    w_free(w);
}

static void test_name_after_statement(world *w)
{
    uint8_t body[1 + sizeof(nxn_seat)] = {3};
    static const uint8_t other[] = {3, 5, 'O', 't', 'h', 'e', 'r'};
    static const uint8_t left[] = {3, NXN_BYE_LEFT};
    hep *a, *b;
    w_init(w, 0, 4);
    a = w_client(w, 1, "mods-a", "build-1", 0);
    b = w_client(w, 2, "mods-a", "build-1", 0);
    for (int i = 0; i < w->h.nep; i++)
        w->h.ep[i].n->cb.proven = fake_proven;
    CHECK(join_known(w, a, 0, "", "a") && join_known(w, b, 2, "Kim", "b"));
    steps(w, 5, 20);
    CHECK(seen_as(a->n, 3, "Kim", 1));
    nxn_peer *to = &w->host->n->peers[1];
    memcpy(body + 1, &w->host->n->peers[2].seat, sizeof(nxn_seat));
    CHECK(nxn_queue(w->host->n, to, NXN_R_SYS, 0, NXN_SYS_PROOF, body, sizeof body, NXN_Q_REL | NXN_Q_FORCE));
    CHECK(nxn_queue(w->host->n, to, NXN_R_SYS, 0, NXN_SYS_JOIN, other, sizeof other, NXN_Q_REL | NXN_Q_FORCE));
    steps(w, 5, 20);
    CHECK(seen_as(a->n, 3, "Kim", 1));
    CHECK(nxn_queue(w->host->n, to, NXN_R_SYS, 0, NXN_SYS_LEAVE, left, sizeof left, NXN_Q_REL | NXN_Q_FORCE));
    CHECK(nxn_queue(w->host->n, to, NXN_R_SYS, 0, NXN_SYS_JOIN, other, sizeof other, NXN_Q_REL | NXN_Q_FORCE));
    steps(w, 5, 20);
    CHECK(seen_as(a->n, 3, "Other", 0));
    w_free(w);
}

static void test_lost_bye(world *w)
{
    dropf loss = {0};
    uint8_t nonce[16] = {5};
    w_init(w, 1, 4);
    loss.type = NXN_T_BYE;
    loss.max = 3;
    w->h.filter = drop_fn;
    w->h.fctx = &loss;
    CHECK(nx_net_met(w->host->n, w->host->n->peers[1].nonce) && !nx_net_met(w->host->n, nonce));
    memcpy(nonce, w->host->n->peers[1].nonce, sizeof nonce);
    CHECK(nx_net_kick(w->host->n, 2));
    steps(w, 10, 100);
    CHECK(loss.dropped == 3 && !strcmp(w->ev[1].end_reason, "kicked") && nx_net_met(w->host->n, nonce));
    CHECK(nx_net_prepare(w->c[0]->n, LOOPBACK, 0, w->host->n->key, (const uint8_t[16]){6}, w->h.now) == NX_NET_OK);
    CHECK(!h_join(&w->h, w->host, w->c[0], "again") && nx_net_met(w->host->n, (const uint8_t[16]){6}));
    steps(w, 100, 100);
    CHECK(!w->host->n->byes[0].left);
    w_free(w);
}

static void test_file_limits(world *w, const char *path)
{
    uint64_t now = (uint64_t)time(NULL);
    FILE *f = fopen(path, "wb");
    CHECK(f != NULL);
    if (!f)
        return;
    fprintf(f, "ip 10.1.2.3 %llu newer\n", (unsigned long long)now);
    for (int i = 1; i <= NXN_BANS - 2; i++)
        fprintf(f, "steam %d %d a\n", i, i);
    fprintf(f, "ip 10.2.3.4 %llu older\n", (unsigned long long)(now - 5));
    CHECK(!fclose(f));
    w_init_at(w, 0, 4, path);
    nx_net *n = w->host->n;
    hep *p = w_client(w, 1, "mods-a", "build-1", 0);
    CHECK(h_join(&w->h, w->host, p, "guest") && nx_net_kick(n, 2));
    CHECK(n->nbans == NXN_BANS && !nxn_banned(n, 0, 0x0a020304, NULL) && nxn_banned(n, 0, 0x0a010203, NULL) &&
          nxn_banned(n, 1, 0, NULL) && nxn_banned(n, 0, p->ip, NULL));
    w_free(w);

    for (int extra = 0; extra <= 1; extra++) {
        f = fopen(path, "wb");
        CHECK(f != NULL);
        if (!f)
            return;
        fputc('#', f);
        for (size_t i = 1; i < NXN_BAN_FILE_MAX + (unsigned)extra; i++)
            fputc('x', f);
        CHECK(!fclose(f));
        w_init_at(w, 0, 4, path);
        n = w->host->n;
        CHECK(n->bans_readonly == extra && n->nbans == 0);
        p = w_client(w, 1, "mods-a", "build-1", 0);
        CHECK(h_join(&w->h, w->host, p, "memory") && nx_net_kick(n, 2) && nxn_banned(n, 0, p->ip, NULL));
        f = fopen(path, "rb");
        CHECK(f != NULL);
        if (f) {
            int intact = fgetc(f) == '#';
            for (size_t i = 1; i < NXN_BAN_FILE_MAX + (unsigned)extra; i++)
                intact &= fgetc(f) == 'x';
            CHECK(intact && fgetc(f) == EOF && !ferror(f) && !fclose(f));
        }
        if (extra) {
            CHECK(!truncate(path, 0));
            nx_net_remove_ban(n, 0);
            struct stat st;
            CHECK(!stat(path, &st) && st.st_size == 0);
        }
        w_free(w);
    }
}

static void test_failed_flush(world *w, const char *path)
{
    static const char original[] = "steam 1234 1 intact\n";
    FILE *f = fopen(path, "wb");
    CHECK(f != NULL);
    if (!f)
        return;
    CHECK(fwrite(original, 1, sizeof original - 1, f) == sizeof original - 1 && !fclose(f));
    w_init_at(w, 1, 4, path);
    pid_t child = fork();
    if (child == 0) {
        struct rlimit limit = {8, 8};
        signal(SIGXFSZ, SIG_IGN);
        if (setrlimit(RLIMIT_FSIZE, &limit))
            _exit(2);
        nx_net *n = w->host->n;
        _exit(nx_net_kick(n, 2) && nxn_banned(n, 0, w->c[0]->ip, NULL) ? 0 : 1);
    }
    int status = 0;
    CHECK(child > 0 && waitpid(child, &status, 0) == child && WIFEXITED(status) && !WEXITSTATUS(status));
    uint8_t bytes[64];
    CHECK(file_bytes(path, bytes, sizeof bytes) == (int)sizeof original - 1 &&
          !memcmp(bytes, original, sizeof original - 1));
    w_free(w);
}

static void test_changed_ban_file(world *w, const char *path)
{
    const char original[] = "steam 101 1 Ann\n";
    const char changed[] = "# edited by host";
    char bytes[32];
    FILE *f = fopen(path, "wb");
    CHECK(f && fwrite(original, 1, sizeof original - 1, f) == sizeof original - 1 && !fclose(f));
    w_init_at(w, 1, 4, path);
    f = fopen(path, "wb");
    CHECK(f && fwrite(changed, 1, sizeof changed - 1, f) == sizeof changed - 1 && !fclose(f));
    CHECK(nx_net_kick(w->host->n, 2));
    CHECK(file_bytes(path, (uint8_t *)bytes, sizeof bytes) == (int)sizeof changed - 1 &&
          !memcmp(bytes, changed, sizeof changed - 1));
    CHECK(nxn_banned(w->host->n, 0, w->c[0]->ip, NULL));
    w_free(w);
}

static void test_ip_ban_interval(world *w, const char *path)
{
    FILE *f = fopen(path, "wb");
    CHECK(f != NULL);
    if (!f)
        return;
    fprintf(f, "ip 127.0.0.2 %llu guest\n", (unsigned long long)UINT64_MAX);
    CHECK(!fclose(f));
    w_init_at(w, 0, 4, path);
    nx_net *n = w->host->n;
    hep *client = w_client(w, 1, "mods-a", "build-1", 0);
    CHECK(!nxn_banned(n, 0, client->ip, NULL));
    CHECK(h_join(&w->h, w->host, client, "guest") && nx_net_kick(n, 2));
    CHECK(nxn_banned(n, 0, client->ip, NULL));
    w_free(w);
    w_init_at(w, 0, 4, path);
    CHECK(nxn_banned(w->host->n, 0, LOOPBACK + 1, NULL) && w->host->n->nbans == 2);
    w_free(w);
}

static void test_client_ban_file(world *w, const char *path)
{
    nx_net_ban row;
    struct stat before, after;
    w_init(w, 0, 4);
    nx_net *client = mk_net_at(&w->ev[1], "mods-a", "build-1", 4, 0, path);
    CHECK(client && !stat(path, &before));
    if (client) {
        hep *ep = h_add(&w->h, client, 41001, 21);
        CHECK(h_join(&w->h, w->host, ep, "guest") && !client->nbans && !client->retained_size);
        CHECK(!nx_net_bans(client, &row, 1) && !nx_net_remove_ban(client, 0));
        CHECK(nx_net_kick(w->host->n, 2));
        steps(w, 2, 10);
        CHECK(!stat(path, &after) && before.st_ino == after.st_ino && before.st_size == after.st_size);
    }
    w_free(w);
}

static void test_ban_storage(world *w)
{
    char dir[1024], path[1040];
    const char *tmp = getenv("TMPDIR");
    int len = snprintf(dir, sizeof dir, "%s/nx-bans-XXXXXX", tmp && *tmp ? tmp : "/tmp");
    if (len <= 0 || (size_t)len >= sizeof dir || !mkdtemp(dir)) {
        CHECK(0);
        return;
    }
    snprintf(path, sizeof path, "%s/bans.txt", dir);
    test_ban_file(w, path);
    test_file_limits(w, path);
    test_failed_flush(w, path);
    test_client_ban_file(w, path);
    test_changed_ban_file(w, path);
    test_ip_ban_interval(w, path);
    CHECK(!unlink(path));
    test_namesakes(w, path);
    remove(path);
    test_statements(w, path);
    test_stolen_statement(w);
    test_name_after_statement(w);
    test_lost_bye(w);
    CHECK(!unlink(path) && !rmdir(dir));
}

static void test_kick_leave(world *w)
{
    hep *c1, *c2, *c3;
    w_init(w, 2, 4);
    c1 = w->c[0];
    c2 = w->c[1];
    CHECK(!nx_net_kick(w->host->n, 1) && !nx_net_kick(w->host->n, 7) && !nx_net_kick(c1->n, 3) && !nx_net_kick(NULL, 2));
    CHECK(nx_net_kick(w->host->n, 2));
    CHECK(!nx_net_kick(w->host->n, 2));
    CHECK(w->ev[0].leaves == 1 && !strcmp(w->ev[0].leave_reason, "kicked") && st_of(w->host).kicks == 1);
    steps(w, 3, 10);
    CHECK(w->ev[1].ends == 1 && !strcmp(w->ev[1].end_reason, "kicked") && nx_net_state_get(c1->n) == NX_NET_NONE);
    CHECK(w->ev[2].leaves == 1 && w->ev[2].last_leave == 2 && !strcmp(w->ev[2].leave_reason, "kicked"));
    CHECK(!h_join(&w->h, w->host, c1, "again") && !strcmp(w->ev[1].end_reason, "banned"));
    c3 = w_client(w, 3, "mods-a", "build-1", 0);
    CHECK(h_join(&w->h, w->host, c3, "p3") && nx_net_self(c3->n) == 2);
    CHECK(w->ev[2].joins == 3);
    nx_net_leave(c2->n);
    CHECK(w->ev[2].ends == 1 && !strcmp(w->ev[2].end_reason, "left"));
    steps(w, 3, 10);
    CHECK(w->ev[0].leaves == 2 && !strcmp(w->ev[0].leave_reason, "left") && w->ev[0].last_leave == 3);
    CHECK(w->ev[3].leaves == 1 && w->ev[3].last_leave == 3 && !strcmp(w->ev[3].leave_reason, "left"));
    nx_net_leave(w->host->n);
    CHECK(w->ev[0].ends == 1 && !strcmp(w->ev[0].end_reason, "left") && nx_net_state_get(w->host->n) == NX_NET_NONE);
    steps(w, 3, 10);
    CHECK(w->ev[3].ends == 1 && !strcmp(w->ev[3].end_reason, "host_left"));
    nx_net_leave(w->host->n);
    nx_net_leave(NULL);
    CHECK(w->ev[0].ends == 1);
    w_free(w);
}

static void test_flood(world *w)
{
    size_t len;
    uint64_t t_first = 0, t_kick = 0;
    int i;
    w_init(w, 1, 4);
    len = ticks_payload(40);
    for (i = 0; i < 100 && !t_kick; i++) {
        inject(w->c[0], w->host, NXN_T_DATA, 0, g_pl, len);
        h_step(&w->h, 100);
        if (!t_first && st_of(w->host).drop_rate)
            t_first = w->h.now;
        if (w->ev[0].leaves)
            t_kick = w->h.now;
    }
    CHECK(t_first && t_kick && t_kick - t_first >= 3000 && t_kick - t_first <= 3400);
    CHECK(!strcmp(w->ev[0].leave_reason, "flood") && st_of(w->host).kicks == 1);
    steps(w, 2, 10);
    CHECK(w->ev[1].ends == 1 && !strcmp(w->ev[1].end_reason, "flood"));
    CHECK(!h_join(&w->h, w->host, w->c[0], "again") && !strcmp(w->ev[1].end_reason, "banned"));
    w_free(w);

    w_init(w, 1, 4);
    len = ticks_payload(40);
    for (i = 0; i < 1000 && !w->ev[1].ends; i++) {
        inject(w->host, w->c[0], NXN_T_DATA, 0, g_pl, len);
        if (i % 10 == 9)
            h_step(&w->h, 100);
    }
    CHECK(w->ev[1].ends == 1 && !strcmp(w->ev[1].end_reason, "host_flood"));
    steps(w, 2, 10);
    CHECK(w->ev[0].leaves == 1 && !strcmp(w->ev[0].leave_reason, "left"));
    w_free(w);

    w_init(w, 1, 4);
    len = ticks_payload(20);
    for (i = 0; i < 100; i++) {
        inject(w->c[0], w->host, NXN_T_DATA, 0, g_pl, len);
        h_step(&w->h, 100);
    }
    CHECK(st_of(w->host).drop_rate == 0 && w->ev[0].leaves == 0 && w->ev[0].msgs == 2000);
    w_free(w);

    w_init(w, 1, 4);
    len = blob_payload(w->host->n);
    CHECK(len == 908);
    t_first = t_kick = 0;
    for (i = 0; i < 100 && !t_kick; i++) {
        int k;
        for (k = 0; k < 5; k++)
            inject(w->c[0], w->host, NXN_T_DATA, 0, g_pl, len);
        h_step(&w->h, 100);
        if (!t_first && st_of(w->host).drop_rate)
            t_first = w->h.now;
        if (w->ev[0].leaves)
            t_kick = w->h.now;
    }
    CHECK(t_first && t_kick && t_kick - t_first >= 3000 && t_kick - t_first <= 3400);
    CHECK(!strcmp(w->ev[0].leave_reason, "flood"));
    w_free(w);

    w_init(w, 1, 4);
    len = ticks_payload(50);
    for (i = 0; i < 20; i++) {
        inject(w->c[0], w->host, NXN_T_DATA, 0, g_pl, len);
        inject(w->c[0], w->host, NXN_T_DATA, 0, g_pl, len);
        h_step(&w->h, 100);
    }
    CHECK(st_of(w->host).drop_rate > 0 && w->ev[0].leaves == 0);
    steps(w, 15, 100);
    for (i = 0; i < 20; i++) {
        inject(w->c[0], w->host, NXN_T_DATA, 0, g_pl, len);
        inject(w->c[0], w->host, NXN_T_DATA, 0, g_pl, len);
        h_step(&w->h, 100);
    }
    CHECK(w->ev[0].leaves == 0);
    for (i = 0; i < 20; i++) {
        inject(w->c[0], w->host, NXN_T_DATA, 0, g_pl, len);
        inject(w->c[0], w->host, NXN_T_DATA, 0, g_pl, len);
        h_step(&w->h, 100);
    }
    CHECK(w->ev[0].leaves == 1 && !strcmp(w->ev[0].leave_reason, "flood"));
    w_free(w);
}

static size_t bad_variant(int i)
{
    uint8_t b[8];
    memset(b, 0, sizeof b);
    switch (i % 5) {
    case 0:
        return put_rec(g_pl, NXN_R_MSG, 200, 0, b, 1);
    case 1:
        return put_rec(g_pl, NXN_R_SYS, 0, 0, b, 2);
    case 2:
        return put_rec(g_pl, NXN_R_SNAP, 0, 0, b, 2);
    case 3:
        return put_rec(g_pl, NXN_R_MSG, 1, 0, b, 1);
    default:
        return put_rec(g_pl, NXN_R_MSG, 0, 9, b, 1) + 1;
    }
}

static void test_bad(world *w)
{
    nx_net_stats a, b;
    size_t len;
    int i;
    uint8_t body[3] = {1, 2, 3};
    w_init(w, 1, 4);
    a = st_of(w->host);
    for (i = 0; i < 100; i++) {
        len = bad_variant(i);
        inject(w->c[0], w->host, NXN_T_DATA, 0, g_pl, len);
    }
    b = st_of(w->host);
    CHECK(b.drop_decode == a.drop_decode + 100 && w->ev[0].leaves == 0);
    inject(w->c[0], w->host, NXN_T_DATA, 0, g_pl, bad_variant(0));
    CHECK(w->ev[0].leaves == 1 && !strcmp(w->ev[0].leave_reason, "bad_packets"));
    steps(w, 2, 10);
    CHECK(w->ev[1].ends == 1 && !strcmp(w->ev[1].end_reason, "bad_packets"));
    w_free(w);

    w_init(w, 1, 4);
    for (i = 0; i < 60; i++)
        inject(w->c[0], w->host, NXN_T_DATA, 0, g_pl, bad_variant(i));
    steps(w, 105, 100);
    for (i = 0; i < 60; i++)
        inject(w->c[0], w->host, NXN_T_DATA, 0, g_pl, bad_variant(i));
    CHECK(w->ev[0].leaves == 0);
    for (i = 0; i < 41 && !w->ev[0].leaves; i++)
        inject(w->c[0], w->host, NXN_T_DATA, 0, g_pl, bad_variant(i));
    CHECK(i == 41 && w->ev[0].leaves == 1 && !strcmp(w->ev[0].leave_reason, "bad_packets"));
    w_free(w);

    w_init(w, 1, 4);
    len = put_rec(g_pl, NXN_R_MSG, 0, 2, body, 3);
    for (i = 0; i < 100; i++)
        inject(w->c[0], w->host, NXN_T_DATA, 0, g_pl, len);
    a = st_of(w->host);
    CHECK(a.bad_messages == 100 && w->ev[0].msgs == 0 && w->ev[0].leaves == 0);
    inject(w->c[0], w->host, NXN_T_DATA, 0, g_pl, len);
    CHECK(w->ev[0].leaves == 1 && !strcmp(w->ev[0].leave_reason, "bad_packets"));
    w_free(w);

    w_init(w, 1, 4);
    for (i = 0; i < 101; i++)
        inject(w->host, w->c[0], NXN_T_DATA, 0, g_pl, bad_variant(3));
    CHECK(w->ev[1].ends == 1 && !strcmp(w->ev[1].end_reason, "host_bad_packets"));
    steps(w, 2, 10);
    CHECK(w->ev[0].leaves == 1 && !strcmp(w->ev[0].leave_reason, "left"));
    w_free(w);
}

static void test_outbound(world *w)
{
    nx_net_value t[NX_NET_FIELDS_MAX];
    char big[128];
    hep *c;
    int i, ok;
    w_init(w, 1, 4);
    c = w->c[0];
    ok = 1;
    for (i = 0; i < 60; i++)
        ok &= send_tick(w->host->n, 2, 2);
    CHECK(ok && !send_tick(w->host->n, 2, 2) && send_tick(w->host->n, 3, 2));
    ok = 1;
    for (i = 0; i < 60; i++)
        ok &= send_tick(c->n, 2, NX_NET_HOST_ID);
    CHECK(ok && !send_tick(c->n, 2, NX_NET_HOST_ID));
    steps(w, 1, 1000);
    CHECK(send_tick(w->host->n, 2, 2) && send_tick(c->n, 2, NX_NET_HOST_ID));
    steps(w, 1, 1000);
    memset(t, 0, sizeof t);
    memset(big, 'z', sizeof big);
    for (i = 0; i < 7; i++) {
        t[i].str = big;
        t[i].len = 128;
    }
    ok = 1;
    for (i = 0; i < 9; i++)
        ok &= nx_net_send(w->host->n, 0, 2, 3, t, 7);
    CHECK(ok && !nx_net_send(w->host->n, 0, 2, 3, t, 7));
    CHECK(send_tick(w->host->n, 2, 2));
    steps(w, 1, 1000);
    ok = 1;
    for (i = 0; i < 60; i++)
        ok &= send_tick(w->host->n, 2, 2) & send_tick(w->host->n, 3, 2);
    for (i = 0; i < 40; i++)
        ok &= send_seq(w->host->n, 2, 2, (uint32_t)i);
    CHECK(ok && !send_seq(w->host->n, 2, 2, 40));
    steps(w, 1, 1000);
    CHECK(send_seq(w->host->n, 2, 2, 41));
    steps(w, 5, 10);
    CHECK(w->ev[0].leaves == 0 && w->ev[1].ends == 0 && w->ev[1].nunrel == 41);
    w_free(w);
}

typedef struct {
    hep *endpoint;
    unsigned up, down;
} traffic;

static void count_packet(void *user, uint32_t ip, uint16_t port, const uint8_t *data, size_t len)
{
    traffic *from = user;
    hep *to = h_find(from->endpoint->h, ip, port);
    if (!to) {
        CHECK(to != NULL);
        return;
    }
    traffic *dest = to->n->tap_user;
    from->up += (unsigned)len + 28;
    dest->down += (unsigned)len + 28;
    h_tap(from->endpoint, ip, port, data, len);
}

static void slow_replies(world *w)
{
    w_init(w, 4, 0);
    nx_net *host = w->host->n;
    uint64_t start = host->now + 1000;
    for (int step = 0; step < 6; ++step) {
        uint64_t sent = start + (unsigned)step * 1000;
        nx_net_poll(host, sent);
        if (!step)
            continue;
        nx_net_poll(host, sent + 200);
        for (int i = 1; i <= 4; ++i) {
            nxn_peer *p = &host->peers[i];
            CHECK(p->last_ping == sent);
            nxn_echo(host, p, (uint32_t)(sent - 1000));
            CHECK(p->last_echo == sent + 200 && p->base_rtt == 1200);
        }
        nx_net_poll(host, sent + 201);
        for (int i = 1; i <= 4; ++i) {
            nxn_peer *p = &host->peers[i];
            nxn_echo(host, p, (uint32_t)(sent - 1000));
            nxn_echo(host, p, (uint32_t)(sent - 1));
            CHECK(p->last_echo == sent + 200 && p->base_rtt == 1200);
        }
    }
    CHECK(!nx_net_throttled(host));
    w_free(w);
}

static void test_upload(world *w)
{
    h_wide = 1;
    w_init(w, 24, 0);
    h_wide = 0;
    nx_net *host = w->host->n;
    CHECK(nx_net_budget(host, 2) == 15000 && nx_net_budget(host, 25) == 15000);
    CHECK(!nx_net_throttled(host) && !nx_net_budget(host, 26));
    nx_net_value blob[7];
    char text[128];
    memset(text, 'a', sizeof text);
    for (int i = 0; i < 7; ++i)
        blob[i] = (nx_net_value){.str = text, .len = sizeof text};
    unsigned total = 0, peak = 0, upstream = 0, down[25] = {0};
    traffic link[25];
    for (int i = 0; i < 25; ++i) {
        link[i] = (traffic){.endpoint = &w->h.ep[i]};
        nxn_set_tap(link[i].endpoint->n, count_packet, &link[i], 1);
    }
    for (int sec = 0; sec < 12; ++sec) {
        for (int i = 0; i < 25; ++i)
            link[i].up = link[i].down = 0;
        for (int f = 0; f < 60; ++f) {
            h_step(&w->h, (uint64_t)((f + 1) * 1000 / 60 - f * 1000 / 60));
            if (!f)
                CHECK(send_seq(host, NX_NET_TO_ALL, 1, (unsigned)sec));
            nx_net_send(host, 0, NX_NET_TO_ALL, 3, blob, 7);
            nx_net_flush(host);
            for (int i = 1; i <= 24; ++i) {
                nx_net *guest = w->h.ep[i].n;
                nx_net_send(guest, 0, 1, 3, blob, 7);
                nx_net_flush(guest);
            }
        }
        unsigned bytes = link[0].up;
        total += bytes;
        if (bytes > peak)
            peak = bytes;
        for (int i = 1; i <= 24; ++i) {
            down[i] += link[i].down;
            CHECK(link[i].down < 187500);
            if (link[i].up > upstream)
                upstream = link[i].up;
        }
    }
    CHECK(nx_net_throttled(host) && !w->ev[0].leaves);
    CHECK(total > 12 * 400000 && total <= 12 * 500000 && peak <= 1000000 && upstream < 25000);
    printf("saturated upload, IPv4 bytes/s: mean %u, peak %u, guest peak %u\n", total / 12, peak, upstream);
    for (int i = 0; i < 25; ++i)
        nxn_set_tap(link[i].endpoint->n, h_tap, link[i].endpoint, 1);
    steps(w, 250, 17);
    for (int i = 1; i <= 24; ++i) {
        CHECK(w->ev[i].nrel == 12 && w->ev[i].rel[11] == 11 && !w->ev[i].ends);
        CHECK(down[i] > total / 26 && down[i] < total / 22);
    }
    CHECK(!nx_net_throttled(host));
    for (int i = 1; i <= 24; ++i) {
        nxn_peer *peer = &host->peers[i];
        peer->last_ping = host->now - 200;
        peer->pings[peer->last_ping / NXN_PING_MS % NXN_PINGS] = peer->last_ping;
        peer->last_echo = host->now - 500;
        nxn_echo(host, peer, (uint32_t)peer->last_ping);
        peer->last_ping = host->now - 150;
        peer->pings[peer->last_ping / NXN_PING_MS % NXN_PINGS] = peer->last_ping;
        peer->last_echo = host->now - 175;
        nxn_echo(host, peer, (uint32_t)peer->last_ping);
        if (i == 1 || i == 24) {
            host->review = host->now;
            nxn_review_upload(host);
            CHECK(nx_net_throttled(host) == (i == 24));
        }
    }
    CHECK(nx_net_budget(host, 25) == 12000);
    steps(w, 600, 17);
    CHECK(!nx_net_throttled(host) && nx_net_budget(host, 2) == 15000);
    for (int i = 1; i <= 13; ++i) {
        nxn_peer *peer = &host->peers[i];
        peer->last_sample = (uint32_t)host->now - 125;
        peer->lagging = 0;
        for (int j = 3; j >= 0; --j) {
            uint16_t ack = (uint16_t)(peer->tx_seq - j);
            host->now = w->h.now - (unsigned)j * 30;
            peer->flight[ack % NXN_TIMINGS] = (uint32_t)host->now - 200;
            nxn_progress(host, peer, ack);
            nxn_progress(host, peer, ack);
            CHECK(peer->lagging == 4u - (unsigned)j);
        }
        if (i >= 12) {
            host->sample_at = host->now;
            nxn_review_upload(host);
            CHECK(nx_net_throttled(host) == (i == 13));
        }
    }
    CHECK(nx_net_budget(host, 2) == 12000);
    steps(w, 610, 17);
    CHECK(!nx_net_throttled(host) && nx_net_budget(host, 25) == 15000);
    CHECK(!nx_net_payload(host, 1) && !nx_net_payload(host, 26));
    nxn_peer *to = &host->peers[24];
    for (int used = 0; used <= NX_NET_PAYLOAD_MAX; used += 50) {
        to->ulen = (uint16_t)used;
        for (unsigned credit = 0; credit <= 2500; credit += 41) {
            to->wire.milli = credit * 1000u;
            unsigned bytes = nx_net_payload(host, 25);
            CHECK(bytes <= NX_NET_BLOB_MAX);
            if (bytes)
                CHECK(nxn_can_queue(host, to, 0, bytes + 2, NXN_Q_MODB));
            if (bytes < NX_NET_BLOB_MAX)
                CHECK(!nxn_can_queue(host, to, 0, bytes + 3, NXN_Q_MODB));
        }
    }
    to->ulen = 0;
    w_free(w);
}

static void test_wide(world *w)
{
    static uint8_t raw[NX_NET_BLOB_MAX + 1], out[NX_NET_MSG_MAX];
    static const nx_net_type wrong[] = {NX_NET_STR, NX_NET_U16};
    nx_net_value v = {.str = (const char *)raw, .len = NX_NET_BLOB_MAX}, got = {0};
    nxn_msg m = {.nfields = 1, .pub = {{"d", NX_NET_BLOB}}};
    size_t len = 0;
    int host = 0, guest = 0;
    memset(raw, 0xfe, sizeof raw);
    CHECK(nxn_encode_msg(&m, &v, 1, out, sizeof out, &len) && len == NX_NET_BLOB_MAX + 2);
    CHECK(nxn_decode_msg(&m, out, len, &got) && got.len == NX_NET_BLOB_MAX && !memcmp(got.str, raw, got.len));
    CHECK(!nxn_decode_msg(&m, out, len - 1, &got) && !nxn_decode_msg(&m, out, len + 1, &got));
    v.len++;
    CHECK(!nxn_encode_msg(&m, &v, 1, out, sizeof out, &len));
    for (int i = 0; i < 2; i++) {
        m.pub[0].type = wrong[i];
        CHECK(!nxn_decode_msg(&m, out, NX_NET_BLOB_MAX + 2, &got));
    }
    h_wide = 1;
    w_init(w, 1, 4);
    h_wide = 0;
    for (int second = 0; second < 5; second++) {
        for (int i = 0; i < 60; i++) {
            for (int k = 0; k < 4; k++)
                host += send_seq(w->host->n, 2, 2, (uint32_t)i);
            for (int k = 0; k < 2; k++)
                guest += send_seq(w->c[0]->n, NX_NET_HOST_ID, 2, (uint32_t)i);
            steps(w, 1, 17);
        }
    }
    CHECK(host >= 4 * 60 * 5 && guest >= 2 * 60 * 5);
    CHECK(!w->ev[0].leaves && !w->ev[1].ends && w->ev[1].nunrel == host && w->ev[0].nunrel == guest);
    CHECK(!st_of(w->host).drop_rate && !st_of(w->c[0]).drop_rate);
    w_free(w);
}

static void test_reliable_limits(world *w)
{
    dropf f;
    nxn_peer *p;
    uint64_t t0;
    int i, ok = 1;
    w_init(w, 1, 4);
    memset(&f, 0, sizeof f);
    f.sport = w->host->port;
    f.type = NXN_T_DATA;
    f.rel_only = 1;
    w->h.filter = drop_fn;
    w->h.fctx = &f;
    t0 = w->h.now;
    for (i = 0; i < 64; i++) {
        ok &= send_seq(w->host->n, 2, 1, (uint32_t)i);
        h_step(&w->h, 20);
    }
    CHECK(ok && !send_seq(w->host->n, 2, 1, 64));
    p = link_to(w->host->n, w->c[0]);
    CHECK(p && nxn_rel_inflight(p) == 64);
    while (!w->ev[0].leaves && w->h.now - t0 < 25000)
        h_step(&w->h, 50);
    CHECK(w->ev[0].leaves == 1 && !strcmp(w->ev[0].leave_reason, "timeout"));
    CHECK(w->h.now - t0 >= 20000 && w->h.now - t0 <= 20200);
    CHECK(w->ev[1].nrel == 0);
    w_free(w);

    w_init(w, 1, 4);
    memset(&f, 0, sizeof f);
    f.sport = w->c[0]->port;
    w->h.filter = drop_fn;
    w->h.fctx = &f;
    t0 = w->h.now;
    while (!w->ev[0].leaves && w->h.now - t0 < 25000)
        h_step(&w->h, 50);
    CHECK(w->ev[0].leaves == 1 && !strcmp(w->ev[0].leave_reason, "timeout") && w->h.now - t0 >= 19900);
    steps(w, 2, 10);
    CHECK(w->ev[1].ends == 1 && !strcmp(w->ev[1].end_reason, "timeout"));
    w_free(w);

    w_init(w, 1, 4);
    memset(&f, 0, sizeof f);
    f.sport = w->host->port;
    w->h.filter = drop_fn;
    w->h.fctx = &f;
    t0 = w->h.now;
    while (!w->ev[1].ends && w->h.now - t0 < 25000)
        h_step(&w->h, 50);
    CHECK(w->ev[1].ends == 1 && !strcmp(w->ev[1].end_reason, "timeout") && w->h.now - t0 >= 19900);
    steps(w, 2, 10);
    CHECK(w->ev[0].leaves == 1 && !strcmp(w->ev[0].leave_reason, "left"));
    w_free(w);
}

static int drop_port(void *ctx, hq *p)
{
    uint16_t port = *(const uint16_t *)ctx;
    return p->sport != port && p->dport != port;
}

static void test_mute_peer(world *w)
{
    nx_net_var v = {.type = NX_NET_VAR_NUM};
    uint8_t beat[4] = {0};
    hep *mute;
    uint64_t start;
    int k, rel = 0, unrel = 0, refused = 0, vars;
    w_init(w, 3, 5);
    mute = w->c[2];
    vars = w->ev[1].vars;
    w->h.filter = drop_port;
    w->h.fctx = &mute->port;
    start = w->h.now;
    for (k = 0; w->h.now - start < 9000; k++) {
        if (k % 25 == 0)
            inject(mute, w->host, NXN_T_PING, 0, beat, sizeof beat);
        if (k % 5 == 0)
            send_seq(w->host->n, NX_NET_TO_ALL, 1, (uint32_t)rel) ? rel++ : refused++;
        if (k % 2 == 0)
            send_seq(w->host->n, NX_NET_TO_ALL, 2, (uint32_t)k) ? unrel++ : refused++;
        v.num = k;
        if (k % 20 == 0)
            CHECK(nx_net_var_set(w->host->n, 2, "score", &v));
        steps(w, 1, 20);
    }
    CHECK(!refused && w->ev[0].leaves == 0 && link_to(w->host->n, mute));
    steps(w, 10, 20);
    CHECK(w->ev[1].nrel == rel && w->ev[2].nrel == rel && w->ev[1].nunrel == unrel && w->ev[2].nunrel == unrel);
    for (k = 0; k < rel && k < 4096; k++)
        if (w->ev[1].rel[k] != (uint32_t)k)
            break;
    CHECK(k == rel && w->ev[1].vars == vars + 23);
    while (!w->ev[0].leaves && w->h.now - start < 25000)
        steps(w, 1, 20);
    CHECK(w->ev[0].leaves == 1 && w->ev[0].last_leave == 4 && !strcmp(w->ev[0].leave_reason, "timeout"));
    CHECK(w->ev[1].ends == 0 && w->ev[2].ends == 0);
    w_free(w);
}

static void test_short_silence(world *w)
{
    hep *slow;
    int k, ok = 1;
    w_init(w, 2, 4);
    slow = w->c[1];
    w->h.filter = drop_port;
    w->h.fctx = &slow->port;
    for (k = 0; k < 200; k++) {
        ok &= send_seq(w->host->n, NX_NET_TO_ALL, 1, (uint32_t)k);
        steps(w, 1, 20);
    }
    CHECK(ok && w->ev[1].nrel == 200 && w->ev[2].nrel == 0);
    w->h.filter = NULL;
    steps(w, 100, 20);
    CHECK(w->ev[0].leaves == 0 && w->ev[2].ends == 0 && w->ev[2].nrel == 200);
    for (k = 0; k < 200; k++)
        if (w->ev[2].rel[k] != (uint32_t)k)
            break;
    CHECK(k == 200 && nxn_rel_inflight(link_to(w->host->n, slow)) == 0);
    w_free(w);
}

static int g_turns, g_most;

static int turns_left(void *user, int mod)
{
    (void)user;
    return mod != 0 || g_turns > 0;
}

static void take_turn(void *user, int mod, int msg, int from, const nx_net_value *vals, int n)
{
    evlog *e = (evlog *)user;
    int had = e->nrel;
    ev_msg(user, mod, msg, from, vals, n);
    if (e->nrel > had && from == 3)
        e->unrel[e->nunrel++] = (uint32_t)vals[0].num;
    if (mod == 0 && --g_turns < g_most)
        g_most = g_turns;
}

static void test_script_backlog(world *w)
{
    hep *busy, *calm;
    int k, sent = 0, asked = 0, from_busy, worst = 0, wait = 0;
    w_init(w, 2, 4);
    busy = w->c[0];
    calm = w->c[1];
    w->host->n->cb.ready = turns_left;
    w->host->n->cb.message = take_turn;
    g_most = g_turns = 0;
    for (k = 0; k < 600; k++) {
        g_turns = 2;
        for (int i = 0; i < 10; i++)
            sent += send_seq(busy->n, NX_NET_HOST_ID, 1, (uint32_t)sent);
        if (k % 50 == 0 && w->ev[0].nunrel == asked) {
            CHECK(send_seq(calm->n, NX_NET_HOST_ID, 1, (uint32_t)asked));
            asked++;
            wait = 0;
        }
        steps(w, 1, 20);
        wait = w->ev[0].nunrel == asked ? 0 : wait + 1;
        worst = wait > worst ? wait : worst;
    }
    CHECK(g_most == 0 && w->ev[0].leaves == 0 && !w->host->n->nbans);
    CHECK(asked == 12 && w->ev[0].nunrel == asked && worst <= 10);
    for (k = 0; k < 2000 && w->ev[0].nrel < sent + asked; k++) {
        g_turns = 2;
        steps(w, 1, 20);
    }
    from_busy = w->ev[0].nrel - asked;
    CHECK(from_busy == sent && sent > 500 && w->ev[0].leaves == 0);
    w_free(w);
}

static void test_joins_wait(world *w)
{
    w_init(w, 1, 4);
    w->c[0]->n->cb.ready = turns_left;
    for (int k = 0, had = w->ev[1].joins; k < 2; k++) {
        g_turns = 0;
        CHECK(h_join(&w->h, w->host, w_client(w, 2 + k, "mods-a", "build-1", 0), "late"));
        steps(w, 10, 20);
        CHECK(w->ev[1].joins == had + k && w->ev[1].leaves == k && w->ev[1].ends == 0);
        g_turns = 1;
        steps(w, 2, 20);
        CHECK(w->ev[1].joins == had + k + 1 && w->ev[1].leaves == k);
        nx_net_leave(w->c[1 + k]->n);
        steps(w, 10, 20);
        CHECK(w->ev[1].joins == had + k + 1 && w->ev[1].leaves == k + 1);
    }
    w_free(w);
}

static hq g_held[512];
static int g_nheld;

static void chaos_step(harness *h, uint64_t dt, rng_t *r, unsigned loss)
{
    int i, m, k;
    hq t;
    h->now += dt;
    for (i = 0; i < h->nep; i++)
        nx_net_poll(h->ep[i].n, h->now);
    m = h->qn;
    memcpy(h->tmp, h->q, (size_t)m * sizeof(hq));
    h->qn = 0;
    for (i = 0; i < g_nheld && m < h->qcap; i++)
        h->tmp[m++] = g_held[i];
    g_nheld = 0;
    for (i = m - 1; i > 0; i--) {
        k = (int)rng_below(r, (uint32_t)i + 1);
        t = h->tmp[i];
        h->tmp[i] = h->tmp[k];
        h->tmp[k] = t;
    }
    for (i = 0; i < m; i++) {
        hq *p = &h->tmp[i];
        hep *e = h_find(h, p->dip, p->dport);
        if (!e || rng_below(r, 100) < loss)
            continue;
        if (rng_below(r, 100) < 15 && g_nheld < 512) {
            g_held[g_nheld++] = *p;
            continue;
        }
        nxn_receive(e->n, p->sip, p->sport, p->buf, p->len);
        if (rng_below(r, 100) < 5)
            nxn_receive(e->n, p->sip, p->sport, p->buf, p->len);
    }
}

static void test_ordering(world *w)
{
    enum { N = 300 };
    rng_t r;
    int sh = 0, sc = 0, uh = 0, uc = 0, step, i, ok;
    w_init(w, 1, 4);
    r.s = 99;
    g_nheld = 0;
    for (step = 0; step < 6000 && (w->ev[1].nrel < N || w->ev[0].nrel < N); step++) {
        if (sh < N && send_seq(w->host->n, 2, 1, (uint32_t)sh))
            sh++;
        if (sc < N && send_seq(w->c[0]->n, NX_NET_HOST_ID, 1, (uint32_t)sc))
            sc++;
        if (step % 4 == 0 && send_seq(w->host->n, 2, 2, (uint32_t)uh))
            uh++;
        if (step % 4 == 2 && send_seq(w->c[0]->n, NX_NET_HOST_ID, 2, (uint32_t)uc))
            uc++;
        chaos_step(&w->h, 20, &r, 30);
    }
    CHECK(w->ev[1].nrel == N && w->ev[0].nrel == N);
    ok = 1;
    for (i = 0; i < w->ev[1].nrel; i++)
        ok &= w->ev[1].rel[i] == (uint32_t)i;
    for (i = 0; i < w->ev[0].nrel; i++)
        ok &= w->ev[0].rel[i] == (uint32_t)i;
    CHECK(ok);
    ok = w->ev[1].nunrel > 0 && w->ev[0].nunrel > 0;
    for (i = 1; i < w->ev[1].nunrel; i++)
        ok &= w->ev[1].unrel[i] > w->ev[1].unrel[i - 1];
    for (i = 1; i < w->ev[0].nunrel; i++)
        ok &= w->ev[0].unrel[i] > w->ev[0].unrel[i - 1];
    CHECK(ok && w->ev[1].nunrel < uh && w->ev[0].nunrel < uc);
    CHECK(w->ev[0].leaves == 0 && w->ev[1].ends == 0);
    CHECK(st_of(w->host).drop_replay > 0 && st_of(w->host).bad_messages == 0 && st_of(w->c[0]).bad_messages == 0);
    w_free(w);
}

static void test_sync(world *w)
{
    nx_net_var var, out;
    nx_net_entity st, nan_st;
    volatile float zero = 0.0f;
    hep *c, *c2;
    int id, id2, id3, i, ok, nvars;
    char nm[16];
    w_init(w, 1, 4);
    c = w->c[0];
    memset(&var, 0, sizeof var);
    var.type = NX_NET_VAR_NUM;
    var.num = 5;
    CHECK(nx_net_var_set(w->host->n, 0, "score", &var));
    steps(w, 2, 10);
    CHECK(w->ev[1].vars == 1 && !strcmp(w->ev[1].var_name, "score") && w->ev[1].var.type == NX_NET_VAR_NUM &&
          w->ev[1].var.num == 5);
    CHECK(nx_net_var_get(c->n, 0, "score", &out) && out.num == 5 && !nx_net_var_get(c->n, 0, "nope", &out));
    CHECK(!nx_net_var_set(c->n, 0, "score", &var));
    CHECK(nx_net_var_set(w->host->n, 0, "score", &var));
    steps(w, 2, 10);
    CHECK(w->ev[1].vars == 1);
    var.type = NX_NET_VAR_STR;
    memcpy(var.str, "hi", 3);
    var.len = 2;
    CHECK(nx_net_var_set(w->host->n, 2, "motd", &var));
    var.type = NX_NET_VAR_BOOL;
    var.num = 1;
    CHECK(nx_net_var_set(w->host->n, 0, "open", &var));
    steps(w, 2, 10);
    CHECK(w->ev[1].vars == 3 && nx_net_var_get(c->n, 2, "motd", &out) && out.type == NX_NET_VAR_STR && out.len == 2 &&
          !memcmp(out.str, "hi", 2));
    CHECK(nx_net_var_get(c->n, 0, "open", &out) && out.type == NX_NET_VAR_BOOL && out.num == 1);
    var.num = 2;
    CHECK(!nx_net_var_set(w->host->n, 0, "open", &var));
    var.type = NX_NET_VAR_NUM;
    var.num = (double)(zero / zero);
    CHECK(!nx_net_var_set(w->host->n, 0, "n", &var));
    var.type = NX_NET_VAR_STR;
    var.str[0] = (char)0xC3;
    var.len = 1;
    CHECK(!nx_net_var_set(w->host->n, 0, "s", &var));
    var.len = 129;
    CHECK(!nx_net_var_set(w->host->n, 0, "s", &var));
    var.type = NX_NET_VAR_NONE;
    CHECK(!nx_net_var_set(w->host->n, 0, "s", &var));
    var.type = NX_NET_VAR_NUM;
    var.num = 1;
    CHECK(!nx_net_var_set(w->host->n, 0, "Bad", &var) && !nx_net_var_set(w->host->n, 1, "x", &var) &&
          !nx_net_var_set(w->host->n, 0, NULL, &var) && !nx_net_var_set(w->host->n, 0, "x", NULL));
    ok = 1;
    for (i = 0; i < 62; i++) {
        snprintf(nm, sizeof nm, "v%d", i);
        var.num = i;
        ok &= nx_net_var_set(w->host->n, 0, nm, &var);
    }
    CHECK(ok && !nx_net_var_set(w->host->n, 0, "toomany", &var));
    steps(w, 5, 10);
    nvars = 64 + 1;
    CHECK(nvars == 65);
    CHECK(w->ev[1].vars == 3 + 62);

    memset(&st, 0, sizeof st);
    st.pos[0] = 1.0f;
    st.pos[1] = 2.5f;
    st.pos[2] = -3.0625f;
    st.ori[0] = 90.0f;
    st.ori[1] = 180.0f;
    st.ori[2] = 359.9f;
    st.hp = 75.5f;
    id = nx_net_entity_add(w->host->n, 0, "crate", 0, 0, &st);
    CHECK(id == 1);
    steps(w, 2, 10);
    CHECK(w->ev[1].spawns == 1 && w->ev[1].ent_id == id && !strcmp(w->ev[1].kind, "crate") &&
          w->ev[1].ent_fields == NX_NET_SYNC_ALL);
    CHECK(w->ev[1].ent.pos[0] == 1.0f && w->ev[1].ent.pos[1] == 2.5f && w->ev[1].ent.pos[2] == -3.0625f &&
          w->ev[1].ent.hp == 75.5f);
    CHECK(w->ev[1].ent.ori[0] == 90.0f && w->ev[1].ent.ori[1] == 180.0f && w->ev[1].ent.ori[2] > 359.89f &&
          w->ev[1].ent.ori[2] < 359.91f);
    st.pos[0] = 4.0f;
    CHECK(nx_net_entity_update(w->host->n, id, &st));
    steps(w, 10, 10);
    CHECK(w->ev[1].updates >= 1 && w->ev[1].ent.pos[0] == 4.0f && w->ev[1].ent_id == id);
    i = w->ev[1].updates;
    steps(w, 11, 100);
    CHECK(w->ev[1].updates > i);
    CHECK(nx_net_entity_remove(w->host->n, id) && !nx_net_entity_remove(w->host->n, id) &&
          !nx_net_entity_update(w->host->n, id, &st));
    steps(w, 2, 10);
    CHECK(w->ev[1].removes == 1 && w->ev[1].ent_id == id);
    id2 = nx_net_entity_add(w->host->n, 0, "ghost", NX_NET_SYNC_POS, 30, &st);
    CHECK(id2 > 0 && nx_net_entity_remove(w->host->n, id2));
    steps(w, 2, 10);
    CHECK(w->ev[1].spawns == 1);
    nan_st = st;
    nan_st.pos[1] = zero / zero;
    CHECK(!nx_net_entity_add(w->host->n, 1, "crate", 0, 0, &st) && !nx_net_entity_add(w->host->n, 0, "Crate", 0, 0, &st) &&
          !nx_net_entity_add(w->host->n, 0, "", 0, 0, &st) && !nx_net_entity_add(w->host->n, 0, "crate", 8, 0, &st) &&
          !nx_net_entity_add(w->host->n, 0, "crate", 0, 31, &st) &&
          !nx_net_entity_add(w->host->n, 0, "crate", 0, -1, &st) &&
          !nx_net_entity_add(w->host->n, 0, "crate", 0, 0, &nan_st) && !nx_net_entity_add(c->n, 0, "crate", 0, 0, &st));
    CHECK(nx_net_entity_add(w->host->n, 0, "crate", NX_NET_SYNC_HP, 0, &nan_st) > 0);
    id3 = nx_net_entity_add(w->host->n, 2, "barrel", NX_NET_SYNC_POS | NX_NET_SYNC_HP, 5, &st);
    CHECK(id3 > 0);
    steps(w, 2, 10);
    c2 = w_client(w, 2, "mods-a", "build-1", 0);
    CHECK(h_join(&w->h, w->host, c2, "late"));
    steps(w, 20, 10);
    CHECK(w->ev[2].spawns == 2 && w->ev[2].vars == nvars);
    CHECK(nx_net_var_get(c2->n, 0, "v61", &out) && out.num == 61);
    CHECK(c2->n->ents[id3].used && !strcmp(c2->n->ents[id3].kind, "barrel") && c2->n->ents[id3].mod == 2);
    CHECK(nx_net_map_change(w->host->n, "map02", 77));
    steps(w, 3, 10);
    CHECK(w->ev[1].maps == 2 && !strcmp(w->ev[1].map, "map02") && w->ev[1].epoch == 1 && w->ev[1].seed == 77);
    CHECK(w->ev[2].maps == 2 && !strcmp(w->ev[2].map, "map02"));
    CHECK(!nx_net_entity_update(w->host->n, id3, &st) && !c->n->ents[id3].used && !c2->n->ents[id3].used);
    CHECK(nx_net_var_get(c->n, 0, "score", &out) && out.num == 5);
    CHECK(!nx_net_map_change(w->host->n, "../x", 1) && !nx_net_map_change(c->n, "map03", 1) &&
          !nx_net_map_change(w->host->n, NULL, 1));
    id = nx_net_entity_add(w->host->n, 0, "crate", 0, 0, &st);
    CHECK(id == 1);
    steps(w, 3, 10);
    CHECK(w->ev[1].spawns == 4 && c->n->ents[1].used);
    w->ev[1].deny_map = 1;
    CHECK(nx_net_map_change(w->host->n, "forbidden_zone", 1));
    steps(w, 4, 10);
    CHECK(w->ev[1].ends == 1 && !strcmp(w->ev[1].end_reason, "map"));
    CHECK(w->ev[0].leaves == 1 && w->ev[0].last_leave == 2 && w->ev[2].ends == 0 && w->ev[2].maps == 3);
    CHECK(!strcmp(w->ev[0].leave_reason, "map") && !strcmp(w->ev[2].leave_reason, "left"));
    c2 = w_client(w, 3, "mods-a", "build-1", 0);
    w->ev[3].deny_map = 1;
    CHECK(!h_join(&w->h, w->host, c2, "picky"));
    CHECK(w->ev[3].ends == 1 && !strcmp(w->ev[3].end_reason, "map") && w->ev[3].starts == 0);
    w_free(w);
}

static void test_entity_share(world *w)
{
    nx_net_entity st = {0};
    int i, first = 0, second = 0;
    w_init(w, 0, 4);
    for (i = 0; i < NX_NET_ENTITIES_MAX; i++)
        first += nx_net_entity_add(w->host->n, 0, "crate", 0, 0, &st) > 0;
    for (i = 0; i < NX_NET_ENTITIES_MAX; i++)
        second += nx_net_entity_add(w->host->n, 2, "crate", 0, 0, &st) > 0;
    CHECK(first == NX_NET_ENTITIES_MAX / 2 && second == NX_NET_ENTITIES_MAX / 4);
    w_free(w);
    w_init(w, 24, 0);
    nx_net *host = w->host->n;
    int id = nx_net_entity_add(host, 0, "crate", NX_NET_SYNC_POS | NX_NET_SYNC_ORI, 30, &st);
    CHECK(id == 1);
    steps(w, 10, 17);
    st.pos[0] = 0.01f;
    st.ori[1] = 360;
    st.hp = 75;
    CHECK(nx_net_entity_update(host, id, &st));
    steps(w, 10, 17);
    for (i = 1; i <= 24; ++i)
        CHECK(w->ev[i].spawns == 1 && !w->ev[i].updates);
    st.pos[0] = 3;
    CHECK(nx_net_entity_update(host, id, &st));
    steps(w, 10, 17);
    for (i = 1; i <= 24; ++i)
        CHECK(w->ev[i].updates == 1 && w->ev[i].ent.pos[0] == 3);
    steps(w, 60, 17);
    CHECK(nx_net_entity_remove(host, id));
    steps(w, 10, 17);
    for (i = 1; i <= 24; ++i)
        CHECK(w->ev[i].updates == 2 && w->ev[i].removes == 1);
    w_free(w);
}

static hep *g_cb_ep;

static void cb_start_leave(void *user, int host)
{
    ev_start(user, host);
    nx_net_leave(g_cb_ep->n);
}

static void test_welcome_leave(world *w)
{
    w_init(w, 0, 4);
    g_cb_ep = w_client(w, 1, "mods-a", "build-1", 0);
    g_cb_ep->n->cb.session_start = cb_start_leave;
    CHECK(!h_join(&w->h, w->host, g_cb_ep, "guest"));
    CHECK(w->ev[1].starts == 1 && w->ev[1].ends == 1 && !w->ev[1].joins && !w->ev[1].maps);
    w_free(w);
}

static void cb_msg_leave(void *u, int mod, int msg, int from, const nx_net_value *v, int nv)
{
    nx_net_value x;
    ev_msg(u, mod, msg, from, v, nv);
    memset(&x, 0, sizeof x);
    (void)nx_net_send(g_cb_ep->n, 0, NX_NET_HOST_ID, 2, &x, 1);
    nx_net_leave(g_cb_ep->n);
    nx_net_poll(g_cb_ep->n, 0);
    nx_net_flush(g_cb_ep->n);
    CHECK(nx_net_host(g_cb_ep->n, LOOPBACK, 0, "x", "map01", 0) == NX_NET_E_STATE);
}

static void cb_join_kick(void *u, int peer, const char *name)
{
    ev_join(u, peer, name);
    CHECK(nx_net_kick(g_cb_ep->n, peer));
}

static void test_reentrancy(world *w)
{
    uint8_t b[64], x = 1;
    size_t len = 0;
    int i;
    w_init(w, 1, 4);
    g_cb_ep = w->c[0];
    w->c[0]->n->cb.message = cb_msg_leave;
    for (i = 0; i < 3; i++)
        len += put_rec(b + len, NXN_R_MSG, 2, 0, &x, 1);
    inject(w->host, w->c[0], NXN_T_DATA, 0, b, len);
    CHECK(w->ev[1].msgs == 1 && w->ev[1].ends == 1 && !strcmp(w->ev[1].end_reason, "left"));
    CHECK(nx_net_state_get(w->c[0]->n) == NX_NET_NONE);
    steps(w, 2, 10);
    CHECK(w->ev[0].leaves == 1 && !strcmp(w->ev[0].leave_reason, "left"));
    g_cb_ep = w->host;
    w->host->n->cb.peer_join = cb_join_kick;
    CHECK(!h_join(&w->h, w->host, w_client(w, 2, "mods-a", "build-1", 0), "doomed"));
    CHECK(w->ev[2].starts == 1 && w->ev[2].ends == 1 && !strcmp(w->ev[2].end_reason, "kicked"));
    CHECK(w->ev[0].leaves == 2 && !strcmp(w->ev[0].leave_reason, "kicked"));
    nx_net_poll(NULL, 0);
    nx_net_flush(NULL);
    CHECK(nx_net_state_get(NULL) == NX_NET_NONE && nx_net_self(NULL) == 0 && nx_net_peers(NULL, NULL, 0) == 0);
    nx_net_destroy(NULL);
    w_free(w);
}

static nx_net *g_nets[8];
static int g_nn;

static void pump(void)
{
    int i;
    uint64_t t = nx_net_now_ms();
    for (i = 0; i < g_nn; i++)
        nx_net_poll(g_nets[i], t);
    sleep_ms(1);
}

#define UNTIL(cond, ms)                                                                                              \
    do {                                                                                                             \
        uint64_t t0_ = nx_net_now_ms();                                                                              \
        while (!(cond) && nx_net_now_ms() - t0_ < (uint64_t)(ms))                                                    \
            pump();                                                                                                  \
    } while (0)

static int real_join(nx_net *c, uint16_t port, const uint8_t key[16], const char *name)
{
    return nx_net_join(c, LOOPBACK, LOOPBACK, port, key, name, nx_net_now_ms());
}

static void reject_case(uint16_t port, const uint8_t key[16], const char *modset, const char *build, int variant,
                        const char *want)
{
    evlog ex;
    nx_net *x;
    memset(&ex, 0, sizeof ex);
    x = mk_net(&ex, modset, build, 4, variant);
    CHECK(x != NULL);
    if (!x)
        return;
    CHECK(real_join(x, port, key, "x") == NX_NET_OK);
    g_nets[g_nn++] = x;
    UNTIL(ex.ends > 0, 3000);
    g_nn--;
    CHECK(ex.ends == 1 && !strcmp(ex.end_reason, want));
    if (strcmp(ex.end_reason, want))
        fprintf(stderr, "  wanted %s, got %s\n", want, ex.end_reason);
    nx_net_destroy(x);
}

static void test_loopback(void)
{
    static evlog eh, e1, e2;
    nx_net *h, *c1, *c2;
    nx_net_value v[NX_NET_FIELDS_MAX], q;
    nx_net_var var;
    nx_net_entity st;
    nx_net_peer pr[8];
    uint8_t key[16], k2[16];
    char code[NX_NET_JOIN_CODE_MAX + 1];
    uint32_t ip;
    uint16_t pt;
    int port, id;
    memset(&eh, 0, sizeof eh);
    memset(&e1, 0, sizeof e1);
    memset(&e2, 0, sizeof e2);
    h = mk_net(&eh, "mods-a", "build-1", 3, 0);
    c1 = mk_net(&e1, "mods-a", "build-1", 4, 0);
    c2 = mk_net(&e2, "mods-a", "build-1", 4, 0);
    CHECK(h && c1 && c2);
    if (!h || !c1 || !c2)
        return;
    CHECK(nx_net_host(h, LOOPBACK, 0, "host", "map01", nx_net_now_ms()) == NX_NET_OK);
    port = nx_net_local_port(h);
    CHECK(port > 0 && nx_net_session_key(h, key) == NX_NET_OK);
    CHECK(nx_net_join_code_format(LOOPBACK, (uint16_t)port, key, code) == NX_NET_OK);
    CHECK(nx_net_join_code_parse(code, strlen(code), &ip, &pt, k2) == NX_NET_OK && ip == LOOPBACK && pt == port &&
          !memcmp(k2, key, 16));
    CHECK(real_join(c1, pt, k2, "alice") == NX_NET_OK && nx_net_local_port(c1) > 0);
    g_nets[0] = h;
    g_nets[1] = c1;
    g_nn = 2;
    UNTIL(nx_net_state_get(c1) == NX_NET_JOINED, 3000);
    CHECK(nx_net_state_get(c1) == NX_NET_JOINED && eh.joins == 1 && e1.starts == 1 && nx_net_self(c1) == 2);
    CHECK(nx_net_peers(h, pr, 8) == 2 && !strcmp(pr[1].name, "alice"));
    fill_all(h, v);
    CHECK(nx_net_send(h, 0, NX_NET_TO_ALL, 0, v, 8));
    UNTIL(e1.msgs >= 1, 2000);
    CHECK(e1.msgs == 1 && same_all(&e1, v));
    CHECK(nx_net_send(c1, 0, NX_NET_HOST_ID, 0, v, 8));
    UNTIL(eh.msgs >= 1, 2000);
    CHECK(eh.msgs == 1 && same_all(&eh, v) && eh.last_from == 2);
    memset(&q, 0, sizeof q);
    q.num = 7;
    CHECK(nx_net_send(c1, 0, NX_NET_HOST_ID, 4, &q, 1));
    UNTIL(eh.msgs >= 2, 2000);
    CHECK(eh.last_msg == 4 && eh.vals[0].num == 7);
    CHECK(send_seq(h, 2, 1, 42) && send_seq(c1, NX_NET_HOST_ID, 1, 43));
    UNTIL(e1.nrel >= 1 && eh.nrel >= 1, 2000);
    CHECK(e1.nrel == 1 && e1.rel[0] == 42 && eh.nrel == 1 && eh.rel[0] == 43);
    memset(&var, 0, sizeof var);
    var.type = NX_NET_VAR_NUM;
    var.num = 42.5;
    CHECK(nx_net_var_set(h, 0, "score", &var));
    UNTIL(e1.vars >= 1, 2000);
    CHECK(e1.vars == 1 && !strcmp(e1.var_name, "score") && e1.var.num == 42.5);
    memset(&st, 0, sizeof st);
    st.pos[0] = 1.0f;
    st.pos[1] = 2.5f;
    st.pos[2] = -3.0625f;
    st.ori[0] = 90.0f;
    st.hp = 75.5f;
    id = nx_net_entity_add(h, 0, "crate", 0, 0, &st);
    CHECK(id > 0);
    UNTIL(e1.spawns >= 1, 2000);
    CHECK(e1.spawns == 1 && !strcmp(e1.kind, "crate") && e1.ent.pos[2] == -3.0625f && e1.ent.hp == 75.5f);
    st.pos[0] = 10.0f;
    CHECK(nx_net_entity_update(h, id, &st));
    UNTIL(e1.updates >= 1 && e1.ent.pos[0] == 10.0f, 2000);
    CHECK(e1.ent.pos[0] == 10.0f);
    CHECK(nx_net_entity_remove(h, id));
    UNTIL(e1.removes >= 1, 2000);
    CHECK(e1.removes == 1 && e1.ent_id == id);
    CHECK(nx_net_map_change(h, "map02", 1234));
    UNTIL(e1.maps >= 2, 2000);
    CHECK(e1.maps == 2 && !strcmp(e1.map, "map02") && e1.epoch == 1 && e1.seed == 1234);
    reject_case(pt, key, "mods-b", "build-1", 0, "mods");
    reject_case(pt, key, "mods-a", "build-2", 0, "build");
    reject_case(pt, key, "mods-a", "build-1", 1, "schema");
    CHECK(real_join(c2, pt, key, "bob") == NX_NET_OK);
    g_nets[2] = c2;
    g_nn = 3;
    UNTIL(nx_net_state_get(c2) == NX_NET_JOINED && e1.joins >= 2, 3000);
    CHECK(nx_net_state_get(c2) == NX_NET_JOINED && e1.joins == 2 && e2.joins == 2 && !strcmp(e2.map, "map02"));
    reject_case(pt, key, "mods-a", "build-1", 0, "full");
    nx_net_leave(c1);
    UNTIL(eh.leaves >= 1 && e2.leaves >= 1, 2000);
    CHECK(eh.leaves == 1 && !strcmp(eh.leave_reason, "left") && e2.leaves == 1 && e2.last_leave == 2);
    CHECK(real_join(c1, pt, key, "alice") == NX_NET_OK);
    UNTIL(nx_net_state_get(c1) == NX_NET_JOINED, 3000);
    CHECK(nx_net_state_get(c1) == NX_NET_JOINED && nx_net_self(c1) == 2);
    CHECK(nx_net_kick(h, 3));
    UNTIL(e2.ends >= 1, 2000);
    CHECK(e2.ends == 1 && !strcmp(e2.end_reason, "kicked"));
    CHECK(real_join(c2, pt, key, "bob") == NX_NET_OK);
    UNTIL(e2.ends >= 2, 3000);
    CHECK(e2.ends == 2 && !strcmp(e2.end_reason, "banned"));
    nx_net_leave(h);
    UNTIL(e1.ends >= 2, 2000);
    CHECK(e1.ends == 2 && !strcmp(e1.end_reason, "host_left"));
    g_nn = 0;
    nx_net_destroy(h);
    nx_net_destroy(c1);
    nx_net_destroy(c2);
}

static int small_open(const uint8_t key[16], uint8_t out[NX_NET_DGRAM_MAX])
{
    uint8_t body[NXN_OPEN_LEN - NXN_MIN] = {7};
    return (int)craft(key, NXN_T_OPEN, 0, 0, 0, 0, body, sizeof body, out);
}

static int take_small(nx_net *n, nx_net_small *out)
{
    for (int i = 0; i < 200; i++) {
        if (nx_net_take_small(n, out))
            return 1;
        sleep_ms(1);
    }
    return 0;
}

static void test_prepared(void)
{
    static evlog eh, e1;
    nx_net *h = mk_net(&eh, "mods-a", "build-1", 4, 0), *c = mk_net(&e1, "mods-a", "build-1", 4, 0);
    uint8_t key[16], wrong[16], nonce[16], again[16], buf[NX_NET_DGRAM_MAX], ask[20] = {0, 1, 0, 0, 0x21, 0x12, 0xa4, 0x42},
        answer[32] = {1, 1, 0, 12, 0x21, 0x12, 0xa4, 0x42};
    nx_net_small got;
    nxn_sock server = {0};
    uint64_t now = nx_net_now_ms();
    int hp, cp, len, passed = 0;
    CHECK(h && c && !nxn_sock_open(&server, LOOPBACK, 0));
    if (!h || !c)
        return;
    memset(key, 3, sizeof key);
    memset(wrong, 4, sizeof wrong);
    memset(nonce, 5, sizeof nonce);
    CHECK(!nx_net_send_small(c, LOOPBACK, 9, ask, sizeof ask) && !nx_net_take_small(c, &got));
    CHECK(nx_net_prepare(h, LOOPBACK, 0, NULL, NULL, now) == NX_NET_E_ARG);
    CHECK(nx_net_prepare(h, LOOPBACK, 0, key, NULL, now) == NX_NET_OK);
    CHECK(nx_net_prepare(c, LOOPBACK, 0, key, nonce, now) == NX_NET_OK);
    CHECK(nx_net_prepare(c, LOOPBACK, 0, wrong, nonce, now) == NX_NET_E_STATE);
    hp = nx_net_local_port(h);
    cp = nx_net_local_port(c);
    CHECK(hp > 0 && cp > 0 && nx_net_state_get(h) == NX_NET_NONE);
    len = small_open(key, buf);
    CHECK(len == NXN_OPEN_LEN);
    CHECK(!nx_net_send_small(c, LOOPBACK, (uint16_t)hp, buf, NXN_SMALL_SEND + 1));
    CHECK(nx_net_send_small(c, LOOPBACK, (uint16_t)hp, buf, (size_t)len));
    CHECK(take_small(h, &got) && got.port == cp && got.len == len && !memcmp(got.data, buf, (size_t)len));
    CHECK(nx_net_send_small(h, LOOPBACK, (uint16_t)cp, buf, (size_t)len) && take_small(c, &got) && got.port == hp);
    small_open(wrong, buf);
    CHECK(nx_net_send_small(c, LOOPBACK, (uint16_t)hp, buf, (size_t)len));
    CHECK(!nxn_sock_send(&server, LOOPBACK, (uint16_t)hp, answer, sizeof answer));
    sleep_ms(30);
    CHECK(!nx_net_take_small(h, &got));
    CHECK(nx_net_send_small(h, LOOPBACK, (uint16_t)nxn_sock_port(&server), ask, sizeof ask));
    CHECK(!nxn_sock_send(&server, LOOPBACK, (uint16_t)hp, answer, sizeof answer));
    CHECK(take_small(h, &got) && got.port == nxn_sock_port(&server) && got.len == sizeof answer);
    small_open(key, buf);
    for (int i = 0; i < 40; i++)
        CHECK(!nxn_sock_send(&server, LOOPBACK, (uint16_t)hp, buf, (size_t)len));
    sleep_ms(50);
    while (nx_net_take_small(h, &got))
        passed++;
    CHECK(passed >= 1 && passed <= NXN_SMALL_BOX);

    CHECK(nx_net_join(c, LOOPBACK, LOOPBACK, (uint16_t)hp, key, "late", now) == NX_NET_OK);
    for (int i = 0; i < 8; i++) {
        CHECK(nx_net_state_get(c) == NX_NET_JOINING);
        CHECK(nx_net_send_small(h, LOOPBACK, (uint16_t)cp, buf, (size_t)len));
        sleep_ms(20);
        nx_net_poll(c, now + (uint64_t)i * 6000);
    }
    nx_net_poll(c, now + 44900);
    CHECK(nx_net_state_get(c) == NX_NET_JOINING);
    nx_net_poll(c, now + 45100);
    CHECK(nx_net_state_get(c) == NX_NET_NONE && !strcmp(e1.end_reason, "timeout") && !nx_net_local_port(c));

    now += 46000;
    CHECK(nx_net_prepare(c, LOOPBACK, 0, key, nonce, now) == NX_NET_OK);
    CHECK(nx_net_join(c, LOOPBACK, LOOPBACK, (uint16_t)hp, key, "late", now) == NX_NET_OK);
    nx_net_poll(c, now + 9900);
    CHECK(nx_net_state_get(c) == NX_NET_JOINING);
    nx_net_poll(c, now + 10100);
    CHECK(nx_net_state_get(c) == NX_NET_NONE);
    now += 11000;
    memset(again, 6, sizeof again);
    CHECK(nx_net_prepare(c, LOOPBACK, 0, key, nonce, now) == NX_NET_OK);
    CHECK(nx_net_prepare(c, LOOPBACK, 0, key, again, now) == NX_NET_OK && !memcmp(c->nonce, again, 16));
    cp = nx_net_local_port(c);
    CHECK(nx_net_host(h, LOOPBACK, 0, "host", "map01", now) == NX_NET_OK && nx_net_local_port(h) == hp);
    CHECK(!memcmp(h->key, key, 16));
    CHECK(nx_net_join(c, LOOPBACK, LOOPBACK, (uint16_t)hp, key, "late", now) == NX_NET_OK && nx_net_local_port(c) == cp);
    for (int i = 0; i < 400 && nx_net_state_get(c) != NX_NET_JOINED; i++) {
        nx_net_poll(h, now += 5);
        nx_net_poll(c, now);
        sleep_ms(1);
    }
    CHECK(nx_net_state_get(c) == NX_NET_JOINED && h->peers[1].port == cp && !memcmp(h->peers[1].nonce, again, 16));
    CHECK(nx_net_send_small(h, LOOPBACK, (uint16_t)cp, buf, (size_t)len) && take_small(c, &got));
    nx_net_leave(c);
    CHECK(!nx_net_send_small(c, LOOPBACK, (uint16_t)hp, buf, (size_t)len));
    nx_net_leave(h);
    CHECK(nx_net_prepare(h, LOOPBACK, 0, wrong, NULL, now) == NX_NET_OK && nx_net_local_port(h) > 0);
    nx_net_leave(h);
    CHECK(!nx_net_local_port(h));
    nxn_sock_close(&server);
    nx_net_destroy(h);
    nx_net_destroy(c);
}

static void blast(nxn_sock *s, int port, const uint8_t *buf, size_t len, int count)
{
    while (count-- > 0)
        (void)nxn_sock_send(s, LOOPBACK, (uint16_t)port, buf, len);
}

static uint64_t seen_by(nx_net *h)
{
    uint64_t seen;
    nxn_worker_lock(h->reader->worker);
    seen = h->reader->seen;
    nxn_worker_unlock(h->reader->worker);
    return seen;
}

static int saw_stranger(nx_net *h)
{
    nxn_worker_lock(h->reader->worker);
    int saw = h->reader->drop_source != 0;
    nxn_worker_unlock(h->reader->worker);
    return saw;
}

static nx_net_stats poll_one(nx_net *h, nxn_sock *from, const uint8_t *buf, size_t len, int count, nx_net *honest,
                             uint32_t seq)
{
    nx_net_stats s;
    uint64_t seen = seen_by(h) + (uint64_t)count + 1;
    memset(&h->stats, 0, sizeof h->stats);
    blast(from, nx_net_local_port(h), buf, len, count);
    CHECK(send_seq(honest, NX_NET_HOST_ID, 2, seq));
    nx_net_flush(honest);
    UNTIL(seen_by(h) >= seen, 5000);
    CHECK(seen_by(h) >= seen);
    nx_net_poll(h, h->now);
    nx_net_stats_get(h, &s);
    return s;
}

static void test_fair_reader(void)
{
    static evlog eh, e1, e2;
    nx_net *h = mk_net(&eh, "mods-a", "build-1", 4, 0), *c1 = mk_net(&e1, "mods-a", "build-1", 4, 0),
           *c2 = mk_net(&e2, "mods-a", "build-1", 4, 0);
    nxn_sock stranger, other;
    nx_net_stats s;
    uint8_t key[16], buf[NX_NET_DGRAM_MAX];
    size_t len;
    uint64_t seen;
    int port;
    memset(&eh, 0, sizeof eh);
    memset(&e1, 0, sizeof e1);
    memset(&e2, 0, sizeof e2);
    memset(&stranger, 0, sizeof stranger);
    memset(&other, 0, sizeof other);
    CHECK(h && c1 && c2);
    if (!h || !c1 || !c2)
        return;
    CHECK(nx_net_host(h, LOOPBACK, 0, "host", "map01", nx_net_now_ms()) == NX_NET_OK);
    CHECK(nxn_sock_open(&stranger, LOOPBACK + 2, 0) == 0 && nxn_sock_open(&other, LOOPBACK + 3, 0) == 0);
    CHECK(nx_net_session_key(h, key) == NX_NET_OK);
    port = nx_net_local_port(h);
    h->read_us = UINT32_MAX;
    CHECK(real_join(c1, (uint16_t)port, key, "honest") == NX_NET_OK);
    CHECK(real_join(c2, (uint16_t)port, key, "loud") == NX_NET_OK);
    g_nets[0] = h;
    g_nets[1] = c1;
    g_nets[2] = c2;
    g_nn = 3;
    UNTIL(eh.joins == 2 && nx_net_state_get(c1) == NX_NET_JOINED && nx_net_state_get(c2) == NX_NET_JOINED, 3000);
    g_nn = 0;
    CHECK(eh.joins == 2);
    CHECK(nx_net_state_get(c1) == NX_NET_JOINED);
    if (nx_net_state_get(c1) != NX_NET_JOINED)
        goto done;
    int slot = nx_net_self(c1) - 1;
    blast(&stranger, port, (const uint8_t *)"sync", 4, 1);
    UNTIL(saw_stranger(h), 5000);
    CHECK(saw_stranger(h));
    nx_net_poll(h, h->now);

    len = craft(key, NXN_T_DATA, 0, h->epoch, h->sid, 1, g_pl, ticks_payload(1), buf);
    s = poll_one(h, &stranger, buf, len, 400, c1, 1);
    CHECK(eh.nunrel == 1 && s.drop_source == 400 && s.rx == 1);

    buf[len - 1] ^= 1;
    s = poll_one(h, &c2->sock, buf, len, 400, c1, 2);
    CHECK(eh.nunrel == 2 && s.drop_tag == NXN_SHARE && s.drop_rate == 400 - NXN_SHARE);
    CHECK(eh.leaves == 0);

    len = hello_pkt(key, NXN_HANDSHAKE_VERSION, 0, NXN_HELLO_MIN, buf);
    buf[len - 1] ^= 1;
    seen = seen_by(h);
    blast(&other, port, buf, len, 1);
    UNTIL(seen_by(h) > seen, 5000);
    CHECK(seen_by(h) > seen);
    s = poll_one(h, &stranger, buf, len, 100, c1, 3);
    CHECK(eh.nunrel == 3 && s.drop_tag == NXN_STRANGER_READS + 1);
    CHECK(s.drop_hello_rate == 100 - NXN_STRANGER_READS);

    h->read_us = 0;
    s = poll_one(h, &stranger, buf, len, NXN_STRANGER_READS, c1, 4);
    CHECK(s.rx == 1);
    for (int i = 0; i < NXN_STRANGER_READS; i++)
        nx_net_poll(h, h->now);
    CHECK(eh.nunrel == 4 && h->stats.rx == NXN_STRANGER_READS + 1);
    h->read_us = UINT32_MAX;

    CHECK(nx_net_kick(h, nx_net_self(c2)));
    nx_net_poll(h, h->now);
    CHECK(eh.leaves == 1);
    len = craft(c2->peers[0].tx_key, NXN_T_DATA, 0, h->epoch, h->sid, 60000, g_pl, ticks_payload(1), buf);
    s = poll_one(h, &c2->sock, buf, len, 400, c1, 5);
    CHECK(eh.nunrel == 5 && s.drop_source == 400);

    g_turns = 0;
    h->cb.ready = turns_left;
    s = poll_one(h, &stranger, buf, len, 1, c1, 6);
    s = poll_one(h, &stranger, buf, len, 1, c1, 7);
    s = poll_one(h, &stranger, buf, len, 1, c1, 8);
    nxn_worker_lock(h->reader->worker);
    CHECK(eh.nunrel == 5 && !s.drop_rate && h->peers[slot].rest_len && h->reader->box[slot].count >= 2);
    nxn_worker_unlock(h->reader->worker);
    g_turns = 1;
    nx_net_poll(h, h->now);
    CHECK(eh.nunrel == 8 && eh.unrel[7] == 8 && !h->peers[slot].rest_len);
done:
    nxn_sock_close(&stranger);
    nxn_sock_close(&other);
    nx_net_destroy(h);
    nx_net_destroy(c1);
    nx_net_destroy(c2);
}

static int child_run(uint16_t port, const char *code, const char *modset, int expect_reject)
{
    static evlog e;
    nx_net *c;
    uint8_t key[16];
    uint32_t ip;
    uint16_t pt;
    uint64_t t0;
    int ok = 0, sent = 0;
    memset(&e, 0, sizeof e);
    if (nx_net_join_code_parse(code, strlen(code), &ip, &pt, key) != NX_NET_OK || pt != port)
        return 3;
    c = mk_net(&e, modset, "build-1", 4, 0);
    if (!c || nx_net_join(c, LOOPBACK, ip, pt, key, "child", nx_net_now_ms()) != NX_NET_OK)
        return 4;
    t0 = nx_net_now_ms();
    while (nx_net_now_ms() - t0 < 6000) {
        nx_net_poll(c, nx_net_now_ms());
        if (expect_reject) {
            if (e.ends) {
                ok = !strcmp(e.end_reason, "mods") && e.starts == 0;
                break;
            }
        } else {
            if (nx_net_state_get(c) == NX_NET_JOINED && !sent)
                sent = send_seq(c, NX_NET_HOST_ID, 1, 7);
            if (e.nrel > 0) {
                ok = e.rel[0] == 99 && e.starts == 1 && nx_net_self(c) == 2;
                break;
            }
            if (e.ends)
                break;
        }
        sleep_ms(1);
    }
    if (ok && !expect_reject)
        nx_net_leave(c);
    nx_net_destroy(c);
    return ok ? 0 : 1;
}

static void test_two_process(void)
{
    static evlog eh;
    nx_net *h;
    uint8_t key[16];
    char code[NX_NET_JOIN_CODE_MAX + 1];
    pid_t a, b;
    int sa = -1, sb = -1, replied = 0, stt, port;
    uint64_t t0;
    memset(&eh, 0, sizeof eh);
    h = mk_net(&eh, "mods-a", "build-1", 4, 0);
    CHECK(h != NULL);
    if (!h)
        return;
    CHECK(nx_net_host(h, LOOPBACK, 0, "host", "map01", nx_net_now_ms()) == NX_NET_OK);
    port = nx_net_local_port(h);
    CHECK(nx_net_session_key(h, key) == NX_NET_OK &&
          nx_net_join_code_format(LOOPBACK, (uint16_t)port, key, code) == NX_NET_OK);
    fflush(stdout);
    fflush(stderr);
    a = fork();
    if (a == 0)
        _exit(child_run((uint16_t)port, code, "mods-a", 0));
    b = fork();
    if (b == 0)
        _exit(child_run((uint16_t)port, code, "mods-other", 1));
    CHECK(a > 0 && b > 0);
    t0 = nx_net_now_ms();
    while ((sa < 0 || sb < 0) && nx_net_now_ms() - t0 < 10000) {
        nx_net_poll(h, nx_net_now_ms());
        if (eh.nrel > replied) {
            replied = eh.nrel;
            CHECK(eh.rel[0] == 7 && send_seq(h, eh.last_from, 1, 99));
        }
        if (sa < 0 && a > 0 && waitpid(a, &stt, WNOHANG) == a)
            sa = WIFEXITED(stt) ? WEXITSTATUS(stt) : 100;
        if (sb < 0 && b > 0 && waitpid(b, &stt, WNOHANG) == b)
            sb = WIFEXITED(stt) ? WEXITSTATUS(stt) : 100;
        sleep_ms(1);
    }
    if (sa < 0 && a > 0) {
        kill(a, SIGKILL);
        waitpid(a, &stt, 0);
    }
    if (sb < 0 && b > 0) {
        kill(b, SIGKILL);
        waitpid(b, &stt, 0);
    }
    t0 = nx_net_now_ms();
    while (eh.leaves < 1 && nx_net_now_ms() - t0 < 2000) {
        nx_net_poll(h, nx_net_now_ms());
        sleep_ms(1);
    }
    CHECK(sa == 0 && sb == 0);
    if (sa || sb)
        fprintf(stderr, "  child exits: same-mods %d, other-mods %d\n", sa, sb);
    CHECK(eh.joins == 1 && eh.nrel == 1 && eh.leaves == 1 && !strcmp(eh.leave_reason, "left"));
    nx_net_destroy(h);
}

int main(int argc, char **argv)
{
    test_chat();
    if (argc == 2 && !strcmp(argv[1], "--decoders-only")) {
        test_frame();
        test_utf8();
        test_join_code();
        test_decoders();
        printf("net decoders: %d checks, %d failed\n", g_checks, g_fails);
        return g_fails ? 1 : 0;
    }
    signal(SIGPIPE, SIG_IGN);
    test_frame();
    test_window();
    test_bucket();
    test_utf8();
    test_join_code();
    test_registry();
    test_decoders();
    test_names(&W);
    test_visits(&W);
    test_crowd(&W, 0);
    test_crowd(&W, 1);
    test_names_again(&W);
    test_numbered_again(&W);
    test_session_basic(&W);
    test_shared_map(&W);
    test_frame_limits();
    test_map_admission(&W);
    test_hello_bucket_capacity(&W);
    test_bad_window_boundary(&W);
    test_data_validation(&W);
    test_map_queue_epoch(&W);
    test_map_epoch_transition(&W);
    test_quick_map_changes(&W);
    test_sync_mod_budget(&W);
    test_welcome_leave(&W);
    test_entity_share(&W);
    test_auth_drops(&W);
    test_connection_keys(&W);
    test_sequence_turn(&W);
    test_sequence_gap(&W);
    test_challenge_nonce(&W);
    test_join_rate(&W);
    test_hello(&W);
    test_rejects(&W);
    test_order(&W);
    test_told(&W);
    test_told_one_address(&W);
    test_lost_handshake(&W);
    test_steam_bans(&W);
    test_steam_fallback(&W);
    test_ticket_wire(&W);
    test_steam_peer_update(&W);
    test_ban_capacity(&W);
    test_validation(&W);
    test_validation_deadline(&W);
    test_pending_capacity(&W);
    test_ban_storage(&W);
    test_kick_leave(&W);
    test_flood(&W);
    test_bad(&W);
    test_outbound(&W);
    test_wide(&W);
    slow_replies(&W);
    test_upload(&W);
    test_reliable_limits(&W);
    test_mute_peer(&W);
    test_short_silence(&W);
    test_script_backlog(&W);
    test_joins_wait(&W);
    test_ordering(&W);
    test_sync(&W);
    test_reentrancy(&W);
    if (argc == 2 && !strcmp(argv[1], "--in-memory")) {
        puts("net: skipping real UDP tests (--in-memory)");
    } else {
        test_loopback();
        test_prepared();
        test_fair_reader();
        test_two_process();
    }
    printf("net: %d checks, %d failed\n", g_checks, g_fails);
    return g_fails ? 1 : 0;
}
