#include "nx_sha256.h"
#include "nx_way.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum {
    RELAY_SLOTS = 64,
    RELAY_PEERS = 10,
    RELAY_REVOKED = 64,
    RELAY_LIFE = 600,
    RELAY_LIFE_MOST = 3600,
    RELAY_NONCE_MS = 600000,
    RELAY_PERMIT_MS = 300000,
    RELAY_BOUND_MS = 600000,
    RELAY_COOL_MS = 300000,
    RELAY_PACKET = 1600
};

typedef struct relay_peer {
    nx_place at;
    uint16_t channel;
    uint64_t bound, permit;
} relay_peer;

typedef struct relay_slot {
    int used, door, peers;
    nx_place client, relayed;
    char name[256];
    uint8_t id[12];
    uint64_t until;
    relay_peer peer[RELAY_PEERS];
} relay_slot;

typedef struct relay {
    void *user;
    int (*open)(void *user, int slot, nx_place *relayed);
    void (*shut)(void *user, int slot);
    void (*to_client)(void *user, int door, nx_place to, const uint8_t *data, size_t len);
    void (*to_peer)(void *user, int slot, nx_place to, const uint8_t *data, size_t len);
    int (*refuses)(void *user, nx_place peer);
    void (*bad)(void *user, const char *what);
    int plain_errors, plain_success, quota, gone_code, no_limit;
    unsigned nonce_epoch, codes[700], asked[16];
    uint64_t down, down_bytes, up, up_bytes, unbound;
    relay_slot slot[RELAY_SLOTS];
    char revoked[RELAY_REVOKED][256];
    int revokes;
} relay;

static uint32_t relay_turn(uint32_t x, int n) { return x << n | x >> (32 - n); }

static void relay_md5_block(uint32_t h[4], const uint8_t *p)
{
    static const uint8_t turns[4][4] = {{7, 12, 17, 22}, {5, 9, 14, 20}, {4, 11, 16, 23}, {6, 10, 15, 21}};
    static const uint32_t table[64] = {
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1,
        0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453,
        0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942,
        0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05,
        0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d,
        0x85845dd1, 0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391};
    uint32_t a = h[0], b = h[1], c = h[2], d = h[3], w[16];
    for (int i = 0; i < 16; ++i)
        w[i] = (uint32_t)p[4 * i] | (uint32_t)p[4 * i + 1] << 8 | (uint32_t)p[4 * i + 2] << 16 | (uint32_t)p[4 * i + 3] << 24;
    for (int i = 0; i < 64; ++i) {
        uint32_t f = i < 16 ? (b & c) | (~b & d) : i < 32 ? (d & b) | (~d & c) : i < 48 ? b ^ c ^ d : c ^ (b | ~d);
        int g = i < 16 ? i : i < 32 ? (5 * i + 1) & 15 : i < 48 ? (3 * i + 5) & 15 : (7 * i) & 15;
        uint32_t next = b + relay_turn(a + f + table[i] + w[g], turns[i / 16][i & 3]);
        a = d;
        d = c;
        c = b;
        b = next;
    }
    h[0] += a;
    h[1] += b;
    h[2] += c;
    h[3] += d;
}

static void relay_sha1_block(uint32_t h[5], const uint8_t *p)
{
    uint32_t w[80], a = h[0], b = h[1], c = h[2], d = h[3], e = h[4];
    for (int i = 0; i < 16; ++i)
        w[i] = (uint32_t)p[4 * i] << 24 | (uint32_t)p[4 * i + 1] << 16 | (uint32_t)p[4 * i + 2] << 8 | p[4 * i + 3];
    for (int i = 16; i < 80; ++i)
        w[i] = relay_turn(w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16], 1);
    for (int i = 0; i < 80; ++i) {
        uint32_t f = i < 20 ? ((b & c) | (~b & d)) + 0x5a827999 : i < 40 ? (b ^ c ^ d) + 0x6ed9eba1 : i < 60 ? ((b & c) | (b & d) | (c & d)) + 0x8f1bbcdc : (b ^ c ^ d) + 0xca62c1d6;
        uint32_t next = relay_turn(a, 5) + f + e + w[i];
        e = d;
        d = c;
        c = relay_turn(b, 30);
        b = a;
        a = next;
    }
    h[0] += a;
    h[1] += b;
    h[2] += c;
    h[3] += d;
    h[4] += e;
}

static void relay_hash(int sha, const uint8_t *data, size_t len, uint8_t *out)
{
    uint32_t h[5] = {0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0};
    uint8_t text[RELAY_PACKET + 256] = {0};
    size_t whole = (len + 9 + 63) / 64 * 64;
    memcpy(text, data, len);
    text[len] = 0x80;
    for (int i = 0; i < 8; ++i)
        text[whole - 8 + (size_t)i] = (uint8_t)((uint64_t)len * 8 >> (sha ? 56 - 8 * i : 8 * i));
    for (size_t at = 0; at < whole; at += 64)
        (sha ? relay_sha1_block : relay_md5_block)(h, text + at);
    for (int i = 0; i < (sha ? 20 : 16); ++i)
        out[i] = (uint8_t)(h[i / 4] >> (sha ? 24 - 8 * (i & 3) : 8 * (i & 3)));
}

static void relay_mac(const uint8_t key[16], const uint8_t *data, size_t len, uint8_t out[20])
{
    uint8_t text[RELAY_PACKET + 64], outer[84];
    memset(text, 0x36, 64);
    memset(outer, 0x5c, 64);
    for (int i = 0; i < 16; ++i) {
        text[i] ^= key[i];
        outer[i] ^= key[i];
    }
    memcpy(text + 64, data, len);
    relay_hash(1, text, 64 + len, outer + 64);
    relay_hash(1, outer, sizeof outer, out);
}

static void relay_password(const char *name, char out[33])
{
    uint8_t sum[32];
    char hex[65];
    nx_hmac_sha256((const uint8_t *)"pretend", 7, name, strlen(name), sum);
    nx_sha256_hex(sum, hex);
    memcpy(out, hex, 32);
    out[32] = 0;
}

static const char relay_realm[] = "relay.test";

static void relay_key(const char *name, uint8_t key[16])
{
    char password[33], text[512];
    relay_password(name, password);
    int len = snprintf(text, sizeof text, "%s:%s:%s", name, relay_realm, password);
    relay_hash(0, (const uint8_t *)text, (size_t)len, key);
}

typedef struct relay_answer {
    uint8_t data[RELAY_PACKET];
    size_t len;
} relay_answer;

static void relay_put(relay_answer *a, uint16_t name, const void *value, size_t len)
{
    uint8_t *at = a->data + a->len;
    at[0] = (uint8_t)(name >> 8);
    at[1] = (uint8_t)name;
    at[2] = (uint8_t)(len >> 8);
    at[3] = (uint8_t)len;
    memset(at + 4, 0, (len + 3) & ~(size_t)3);
    memcpy(at + 4, value, len);
    a->len += 4 + ((len + 3) & ~(size_t)3);
    a->data[2] = (uint8_t)((a->len - 20) >> 8);
    a->data[3] = (uint8_t)(a->len - 20);
}

static void relay_put_place(relay_answer *a, uint16_t name, nx_place p)
{
    uint16_t port = p.port ^ 0x2112;
    uint32_t ip = p.ip ^ 0x2112a442;
    uint8_t value[8] = {0, 1, (uint8_t)(port >> 8), (uint8_t)port, (uint8_t)(ip >> 24), (uint8_t)(ip >> 16), (uint8_t)(ip >> 8), (uint8_t)ip};
    relay_put(a, name, value, sizeof value);
}

static void relay_sign(relay_answer *a, const uint8_t key[16])
{
    static const uint8_t none[20];
    uint8_t mac[20];
    relay_put(a, 0x0008, none, sizeof none);
    relay_mac(key, a->data, a->len - 24, mac);
    memcpy(a->data + a->len - 20, mac, sizeof mac);
}

typedef struct relay_ask {
    int door;
    nx_place from;
    uint16_t method, channel;
    const uint8_t *id;
    char name[256], realm[129], nonce[257];
    nx_place peer;
    int has_name, has_realm, has_nonce, has_peer, has_channel, transport, unknown;
    long lifetime;
    size_t signed_len;
    const uint8_t *mac;
    uint8_t key[16];
} relay_ask;

static void relay_begin(relay_answer *a, const relay_ask *q, uint16_t kind)
{
    static const uint8_t cookie[4] = {0x21, 0x12, 0xa4, 0x42};
    a->len = 20;
    a->data[0] = (uint8_t)((q->method | kind) >> 8);
    a->data[1] = (uint8_t)(q->method | kind);
    a->data[2] = a->data[3] = 0;
    memcpy(a->data + 4, cookie, 4);
    memcpy(a->data + 8, q->id, 12);
}

static void relay_nonce(const relay *r, nx_place who, uint64_t end, char out[65])
{
    uint8_t sum[32];
    char text[96], hex[65];
    int len = snprintf(text, sizeof text, "%u %u %llu %u", who.ip, who.port, (unsigned long long)end, r->nonce_epoch);
    nx_hmac_sha256((const uint8_t *)"nonce", 5, text, (size_t)len, sum);
    nx_sha256_hex(sum, hex);
    snprintf(out, 65, "%llx.%.24s", (unsigned long long)end, hex);
}

static void relay_count(relay *r, int door, nx_place to, const uint8_t *data, size_t len, int paid)
{
    if (paid) {
        r->down++;
        r->down_bytes += len;
    }
    r->to_client(r->user, door, to, data, len);
}

static void relay_error(relay *r, const relay_ask *q, int code, uint64_t now)
{
    relay_answer a;
    char nonce[65];
    uint8_t value[] = {0, 0, (uint8_t)(code / 100), (uint8_t)(code % 100), 'n', 'o', 0, 0};
    r->codes[code]++;
    relay_begin(&a, q, 0x0110);
    relay_put(&a, 0x0009, value, 6);
    if (code == 401 || code == 438) {
        relay_nonce(r, q->from, now + RELAY_NONCE_MS, nonce);
        relay_put(&a, 0x0015, nonce, strlen(nonce));
        relay_put(&a, 0x0014, relay_realm, sizeof relay_realm - 1);
    } else if (code == 420) {
        uint8_t name[2] = {(uint8_t)(q->unknown >> 8), (uint8_t)q->unknown};
        relay_put(&a, 0x000a, name, 2);
    } else if (!r->plain_errors && q->mac) {
        relay_sign(&a, q->key);
    }
    relay_count(r, q->door, q->from, a.data, a.len, 0);
}

static int relay_parse(relay *r, relay_ask *q, const uint8_t *data, size_t len)
{
    size_t at = 20;
    memset(q->name, 0, sizeof q->name);
    memset(q->realm, 0, sizeof q->realm);
    memset(q->nonce, 0, sizeof q->nonce);
    q->transport = q->unknown = -1;
    q->lifetime = -1;
    if (len < 20 || data[0] & 0xc0 || len % 4 || (size_t)(data[2] << 8 | data[3]) != len - 20 || memcmp(data + 4, "\x21\x12\xa4\x42", 4)) {
        r->bad(r->user, "a packet that is neither STUN nor ChannelData");
        return 0;
    }
    q->method = (uint16_t)(data[0] << 8 | data[1]);
    q->id = data + 8;
    while (at < len) {
        uint16_t name = (uint16_t)(data[at] << 8 | data[at + 1]);
        size_t size = (size_t)(data[at + 2] << 8 | data[at + 3]);
        const uint8_t *value = data + at + 4;
        if (at + 4 + ((size + 3) & ~(size_t)3) > len) {
            r->bad(r->user, "an attribute longer than its packet");
            return 0;
        }
        if (q->mac && name != 0x8028) {
            r->bad(r->user, "an attribute behind the signature");
            return 0;
        }
        for (size_t i = size; i < ((size + 3) & ~(size_t)3); ++i)
            if (value[i])
                r->bad(r->user, "padding that is not zero");
        if (name == 0x0006 && size && size < sizeof q->name) {
            memcpy(q->name, value, size);
            q->has_name = 1;
        } else if (name == 0x0014 && size && size < sizeof q->realm) {
            memcpy(q->realm, value, size);
            q->has_realm = 1;
        } else if (name == 0x0015 && size && size < sizeof q->nonce) {
            memcpy(q->nonce, value, size);
            q->has_nonce = 1;
        } else if (name == 0x0008 && size == 20) {
            q->mac = value;
            q->signed_len = at;
        } else if (name == 0x0019 && size == 4) {
            q->transport = value[0];
        } else if (name == 0x000d && size == 4) {
            q->lifetime = (long)((uint32_t)value[0] << 24 | (uint32_t)value[1] << 16 | (uint32_t)value[2] << 8 | value[3]);
        } else if (name == 0x000c && size == 4) {
            q->channel = (uint16_t)(value[0] << 8 | value[1]);
            q->has_channel = 1;
        } else if (name == 0x0012 && size == 8 && value[1] == 1) {
            q->peer.port = (uint16_t)((value[2] << 8 | value[3]) ^ 0x2112);
            q->peer.ip = ((uint32_t)value[4] << 24 | (uint32_t)value[5] << 16 | (uint32_t)value[6] << 8 | value[7]) ^ 0x2112a442;
            q->has_peer = 1;
        } else if (name < 0x8000 && q->unknown < 0) {
            q->unknown = name;
        }
        at += 4 + ((size + 3) & ~(size_t)3);
    }
    return 1;
}

static relay_slot *relay_of(relay *r, int door, nx_place client)
{
    for (int i = 0; i < RELAY_SLOTS; ++i)
        if (r->slot[i].used && r->slot[i].door == door && r->slot[i].client.ip == client.ip && r->slot[i].client.port == client.port)
            return &r->slot[i];
    return NULL;
}

static void relay_end(relay *r, relay_slot *s)
{
    s->used = 0;
    r->shut(r->user, (int)(s - r->slot));
}

static int relay_good_name(const relay *r, const char *name, uint64_t now)
{
    if (strtoull(name, NULL, 10) * 1000 <= now)
        return 0;
    for (int i = 0; i < r->revokes; ++i)
        if (!strcmp(r->revoked[i], name))
            return 0;
    return 1;
}

static void relay_tick(relay *r, uint64_t now)
{
    for (int i = 0; i < RELAY_SLOTS; ++i)
        if (r->slot[i].used && (r->slot[i].until <= now || !relay_good_name(r, r->slot[i].name, now)))
            relay_end(r, &r->slot[i]);
}

static void relay_forget(relay *r)
{
    for (int i = 0; i < RELAY_SLOTS; ++i)
        if (r->slot[i].used)
            relay_end(r, &r->slot[i]);
}

static void relay_revoke(relay *r, const char *name)
{
    snprintf(r->revoked[r->revokes++ % RELAY_REVOKED], sizeof *r->revoked, "%.255s", name);
    if (r->revokes >= RELAY_REVOKED)
        r->revokes = RELAY_REVOKED;
}

static int relay_allowed(relay *r, relay_ask *q, uint64_t now)
{
    uint8_t text[RELAY_PACKET], mac[20];
    char nonce[65];
    uint64_t end = strtoull(q->nonce, NULL, 16);
    if (!q->mac)
        return 401;
    if (!q->has_name || !q->has_realm || !q->has_nonce)
        return 400;
    relay_nonce(r, q->from, end, nonce);
    if (end <= now || strcmp(nonce, q->nonce))
        return 438;
    relay_key(q->name, q->key);
    memcpy(text, q->id - 8, q->signed_len);
    text[2] = (uint8_t)((q->signed_len + 4) >> 8);
    text[3] = (uint8_t)(q->signed_len + 4);
    relay_mac(q->key, text, q->signed_len, mac);
    if (strcmp(q->realm, relay_realm) || memcmp(mac, q->mac, sizeof mac) || !relay_good_name(r, q->name, now))
        return 401;
    return q->unknown >= 0 ? 420 : 0;
}

static void relay_success(relay *r, const relay_ask *q, relay_answer *a)
{
    if (!r->plain_success)
        relay_sign(a, q->key);
    relay_count(r, q->door, q->from, a->data, a->len, 1);
}

static void relay_life(relay_answer *a, uint32_t seconds)
{
    uint8_t value[4] = {(uint8_t)(seconds >> 24), (uint8_t)(seconds >> 16), (uint8_t)(seconds >> 8), (uint8_t)seconds};
    relay_put(a, 0x000d, value, 4);
}

static void relay_allocate(relay *r, const relay_ask *q, uint64_t now)
{
    relay_slot *s = relay_of(r, q->door, q->from);
    long life = q->lifetime < RELAY_LIFE ? RELAY_LIFE : q->lifetime > RELAY_LIFE_MOST ? RELAY_LIFE_MOST : q->lifetime;
    relay_answer a;
    int same = 0;
    if (s && memcmp(s->id, q->id, 12)) {
        relay_error(r, q, 437, now);
        return;
    }
    if (q->transport != 17) {
        relay_error(r, q, q->transport < 0 ? 400 : 442, now);
        return;
    }
    for (int i = 0; i < RELAY_SLOTS; ++i)
        same += r->slot[i].used && !strcmp(r->slot[i].name, q->name);
    if (!s && r->quota && same >= r->quota) {
        relay_error(r, q, 486, now);
        return;
    }
    for (int i = 0; !s && i < RELAY_SLOTS; ++i)
        if (!r->slot[i].used) {
            s = &r->slot[i];
            memset(s, 0, sizeof *s);
            if (!r->open(r->user, i, &s->relayed)) {
                relay_error(r, q, 508, now);
                return;
            }
        }
    if (!s) {
        relay_error(r, q, 508, now);
        return;
    }
    if (!s->used) {
        s->used = 1;
        s->door = q->door;
        s->client = q->from;
        s->until = now + (uint64_t)life * 1000;
        memcpy(s->id, q->id, 12);
        memcpy(s->name, q->name, sizeof s->name);
    }
    relay_begin(&a, q, 0x0100);
    relay_put_place(&a, 0x0016, s->relayed);
    relay_life(&a, (uint32_t)((s->until - now) / 1000));
    relay_put_place(&a, 0x0020, q->from);
    relay_success(r, q, &a);
}

static relay_peer *relay_seat(relay *r, relay_slot *s, nx_place at)
{
    for (int i = 0; i < s->peers; ++i)
        if (s->peer[i].at.ip == at.ip && s->peer[i].at.port == at.port)
            return &s->peer[i];
    if (s->peers == RELAY_PEERS) {
        if (!r->no_limit)
            return NULL;
        memmove(s->peer, s->peer + 1, sizeof s->peer - sizeof *s->peer);
        s->peers--;
    }
    s->peer[s->peers].at = at;
    s->peer[s->peers].channel = 0;
    s->peer[s->peers].bound = s->peer[s->peers].permit = 0;
    return &s->peer[s->peers++];
}

static void relay_bind(relay *r, const relay_ask *q, relay_slot *s, uint64_t now)
{
    relay_answer a;
    relay_peer *p;
    if (!q->has_channel || !q->has_peer || q->channel < 0x4000 || q->channel > 0x4fff) {
        relay_error(r, q, 400, now);
        return;
    }
    if (r->refuses(r->user, q->peer)) {
        relay_error(r, q, 403, now);
        return;
    }
    for (int i = 0; i < s->peers; ++i) {
        const relay_peer *o = &s->peer[i];
        int here = o->at.ip == q->peer.ip && o->at.port == q->peer.port;
        if (o->bound > now && here != (o->channel == q->channel)) {
            relay_error(r, q, 400, now);
            return;
        }
        if (o->channel && here != (o->channel == q->channel) && o->bound + RELAY_COOL_MS > now)
            r->bad(r->user, "a channel used for another address less than five minutes after it ran out");
    }
    p = relay_seat(r, s, q->peer);
    if (!p) {
        relay_error(r, q, 400, now);
        return;
    }
    p->channel = q->channel;
    p->bound = now + RELAY_BOUND_MS;
    p->permit = now + RELAY_PERMIT_MS;
    relay_begin(&a, q, 0x0100);
    relay_success(r, q, &a);
}

static size_t relay_names(const uint8_t *data, size_t len, nx_place who)
{
    uint8_t ip[2][4], high = (uint8_t)(who.port >> 8), low = (uint8_t)who.port;
    int with_port = len && data[0] >> 4 == 4 && who.ip >> 24 == 127;
    char text[24];
    for (int i = 0; i < 4; ++i)
        ip[0][i] = ip[1][3 - i] = (uint8_t)(who.ip >> (24 - 8 * i));
    size_t words = (size_t)snprintf(text, sizeof text, "%u.%u.%u.%u", ip[0][0], ip[0][1], ip[0][2], ip[0][3]);
    for (size_t at = 0; at + 4 <= len; ++at) {
        const uint8_t *here = data + at, *next = here + 4;
        if (at + words <= len && !memcmp(here, text, words))
            return at + 1;
        if (memcmp(here, ip[0], 4) && memcmp(here, ip[1], 4))
            continue;
        if (!with_port || (at + 6 <= len && ((next[0] == high && next[1] == low) || (next[0] == low && next[1] == high))))
            return at + 1;
    }
    return 0;
}

static void relay_client(relay *r, int door, nx_place from, const uint8_t *data, size_t len, uint64_t now)
{
    relay_ask q = {.door = door, .from = from};
    relay_answer a;
    relay_slot *s;
    int code;
    relay_tick(r, now);
    s = relay_of(r, door, from);
    size_t named = relay_names(data, len, from);
    if (named) {
        char what[400];
        int n = snprintf(what, sizeof what, "LEAK: the sender's own address at byte %zu of %zu:", named - 1, len);
        for (size_t i = named > 25 ? named - 25 : 0; i < len && i < named + 24; ++i)
            n += snprintf(what + n, sizeof what - (size_t)n, " %02x", data[i]);
        r->bad(r->user, what);
    }
    if (len >= 4 && data[0] >> 4 == 4) {
        size_t size = (size_t)(data[2] << 8 | data[3]);
        uint16_t channel = (uint16_t)(data[0] << 8 | data[1]);
        for (int i = 0; s && size <= len - 4 && i < s->peers; ++i)
            if (s->peer[i].channel == channel && s->peer[i].bound > now) {
                r->up++;
                r->up_bytes += len;
                r->to_peer(r->user, (int)(s - r->slot), s->peer[i].at, data + 4, size);
                return;
            }
        r->unbound++;
        return;
    }
    if (len > RELAY_PACKET || !relay_parse(r, &q, data, len))
        return;
    r->asked[q.method & 15]++;
    if (q.method == 0x0001) {
        relay_begin(&a, &q, 0x0100);
        relay_put_place(&a, 0x0020, from);
        relay_count(r, door, from, a.data, a.len, 0);
        return;
    }
    if ((code = relay_allowed(r, &q, now))) {
        relay_error(r, &q, code == 401 && s && q.mac && r->gone_code ? r->gone_code : code, now);
        return;
    }
    if (q.method == 0x0003) {
        relay_allocate(r, &q, now);
        return;
    }
    if (!s || strcmp(s->name, q.name)) {
        relay_error(r, &q, s ? 441 : 437, now);
        return;
    }
    if (q.method == 0x0009) {
        relay_bind(r, &q, s, now);
    } else if (q.method == 0x0004) {
        long life = q.lifetime < 0 ? RELAY_LIFE : q.lifetime && q.lifetime < RELAY_LIFE ? RELAY_LIFE : q.lifetime > RELAY_LIFE_MOST ? RELAY_LIFE_MOST : q.lifetime;
        s->until = now + (uint64_t)life * 1000;
        relay_begin(&a, &q, 0x0100);
        relay_life(&a, (uint32_t)life);
        relay_success(r, &q, &a);
        if (!life)
            relay_end(r, s);
    } else {
        relay_error(r, &q, 400, now);
    }
}

static void relay_from_peer(relay *r, int slot, nx_place from, const uint8_t *data, size_t len, uint64_t now)
{
    relay_slot *s = &r->slot[slot];
    uint8_t out[RELAY_PACKET + 64];
    relay_peer *p = NULL;
    int permit = 0;
    relay_tick(r, now);
    if (!s->used || len > RELAY_PACKET)
        return;
    for (int i = 0; i < s->peers; ++i) {
        permit |= s->peer[i].at.ip == from.ip && s->peer[i].permit > now;
        if (s->peer[i].at.ip == from.ip && s->peer[i].at.port == from.port)
            p = &s->peer[i];
    }
    if (!permit || (!p && !(p = relay_seat(r, s, from))))
        return;
    if (p->bound > now) {
        out[0] = (uint8_t)(p->channel >> 8);
        out[1] = (uint8_t)p->channel;
        out[2] = (uint8_t)(len >> 8);
        out[3] = (uint8_t)len;
        memcpy(out + 4, data, len);
        relay_count(r, s->door, s->client, out, len + 4, 1);
    } else {
        static const uint8_t id[12] = {1};
        relay_ask q = {.method = 0x0017, .id = id};
        relay_answer a;
        relay_begin(&a, &q, 0);
        relay_put_place(&a, 0x0012, from);
        relay_put(&a, 0x0013, data, len);
        relay_count(r, s->door, s->client, a.data, a.len, 1);
    }
}
