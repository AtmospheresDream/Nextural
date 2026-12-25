#include "net_int.h"

#include <float.h>
#include <stdio.h>

size_t nxn_build(const uint8_t key[NX_NET_KEY_LEN], const nxn_hdr *h, uint8_t *out)
{
    nxn_wr w;
    if (!key || !h || !out || h->len > NX_NET_PAYLOAD_MAX || (h->len && !h->payload))
        return 0;
    w.p = out;
    w.cap = NX_NET_DGRAM_MAX;
    w.n = 0;
    w.bad = 0;
    nxn_w16(&w, NXN_MAGIC);
    nxn_w8(&w, NXN_VERSION);
    nxn_w8(&w, h->type);
    nxn_w32(&w, h->sid);
    nxn_w16(&w, h->seq);
    nxn_w16(&w, h->ack);
    nxn_w32(&w, h->ack_bits);
    nxn_w8(&w, h->flags);
    nxn_w8(&w, h->epoch);
    nxn_w16(&w, h->len);
    if (h->len && h->payload != out + NXN_HDR)
        memmove(out + NXN_HDR, h->payload, h->len);
    nxn_tag(key, out, NXN_HDR + (size_t)h->len, out + NXN_HDR + h->len);
    return NXN_HDR + (size_t)h->len + NXN_TAG;
}

int nxn_win_newer(const nxn_win *w, uint16_t s)
{
    uint16_t d;
    if (!w->any)
        return 1;
    d = (uint16_t)(s - w->max);
    return d != 0 && d < 0x8000u;
}

int nxn_win_ok(const nxn_win *w, uint16_t s, uint16_t span)
{
    uint16_t back;
    if (nxn_win_newer(w, s))
        return 1;
    back = (uint16_t)(w->max - s);
    if (back == 0 || back >= span)
        return 0;
    return !((w->bits >> (back - 1)) & 1u);
}

void nxn_win_mark(nxn_win *w, uint16_t s)
{
    uint16_t d, back;
    if (!w->any) {
        w->any = 1;
        w->max = s;
        w->bits = 0;
        return;
    }
    d = (uint16_t)(s - w->max);
    if (d != 0 && d < 0x8000u) {
        w->bits = d > 32 ? 0 : (uint32_t)(((uint64_t)w->bits << d) | ((uint64_t)1 << (d - 1)));
        w->max = s;
        return;
    }
    back = (uint16_t)(w->max - s);
    if (back >= 1 && back <= 32)
        w->bits |= (uint32_t)1 << (back - 1);
}

void nxn_bucket_init(nxn_bucket *b, uint32_t rate, uint64_t now)
{
    b->rate = rate;
    b->milli = (uint64_t)rate * 1000;
    b->last = now;
}

static void bucket_refill(nxn_bucket *b, uint64_t now)
{
    uint64_t dt, cap = (uint64_t)b->rate * 1000;
    if (now <= b->last)
        return;
    dt = now - b->last;
    if (dt > 1000)
        dt = 1000;
    b->milli += dt * b->rate;
    if (b->milli > cap)
        b->milli = cap;
    b->last = now;
}

int nxn_bucket_has(nxn_bucket *b, uint64_t amount, uint64_t now)
{
    bucket_refill(b, now);
    return amount <= UINT64_MAX / 1000 && b->milli >= amount * 1000;
}

void nxn_bucket_take(nxn_bucket *b, uint64_t amount)
{
    uint64_t m = amount > UINT64_MAX / 1000 ? UINT64_MAX : amount * 1000;
    b->milli = b->milli >= m ? b->milli - m : 0;
}

int nx_net_join_code_format(uint32_t ip, uint16_t port, const uint8_t key[NX_NET_KEY_LEN],
                            char out[NX_NET_JOIN_CODE_MAX + 1])
{
    char k[27];
    uint32_t acc = 0;
    int bits = 0, i, o = 0, r;
    if (!key || !out || port == 0)
        return NX_NET_E_ARG;
    for (i = 0; i < NX_NET_KEY_LEN; i++) {
        acc = (acc << 8) | key[i];
        bits += 8;
        while (bits >= 5) {
            bits -= 5;
            k[o++] = nxn_b32_alpha[(acc >> bits) & 31u];
        }
        acc &= (1u << bits) - 1u;
    }
    k[o++] = nxn_b32_alpha[(acc << (5 - bits)) & 31u];
    k[o] = 0;
    r = snprintf(out, NX_NET_JOIN_CODE_MAX + 1, "ZT-%u.%u.%u.%u:%u-%s", (unsigned)(ip >> 24),
                 (unsigned)((ip >> 16) & 255u), (unsigned)((ip >> 8) & 255u), (unsigned)(ip & 255u),
                 (unsigned)port, k);
    return r > 0 && r <= NX_NET_JOIN_CODE_MAX ? NX_NET_OK : NX_NET_E_ARG;
}

static int int_in(double d, double lo, double hi)
{
    return d >= lo && d <= hi && (double)(int64_t)d == d;
}

static int f32_from(double d, uint32_t *bits)
{
    float f;
    if (!nxn_fin(d) || d > FLT_MAX || d < -FLT_MAX)
        return 0;
    f = (float)d;
    if (!nxn_finf(f))
        return 0;
    memcpy(bits, &f, 4);
    return 1;
}

int nxn_encode_msg(const nxn_msg *m, const nx_net_value *vals, int nvals, uint8_t *out, size_t cap,
                   size_t *outlen)
{
    nxn_wr w;
    int i, k;
    uint32_t b;
    w.p = out;
    w.cap = cap;
    w.n = 0;
    w.bad = 0;
    if (nvals != m->nfields || (nvals && !vals))
        return 0;
    for (i = 0; i < nvals; i++) {
        const nx_net_value *v = &vals[i];
        switch (m->pub[i].type) {
        case NX_NET_BOOL:
            if (v->num != 0.0 && v->num != 1.0)
                return 0;
            nxn_w8(&w, v->num == 1.0);
            break;
        case NX_NET_U8:
            if (!int_in(v->num, 0, 255))
                return 0;
            nxn_w8(&w, (uint32_t)v->num);
            break;
        case NX_NET_U16:
            if (!int_in(v->num, 0, 65535))
                return 0;
            nxn_w16(&w, (uint32_t)v->num);
            break;
        case NX_NET_U32:
            if (!int_in(v->num, 0, 4294967295.0))
                return 0;
            nxn_w32(&w, (uint32_t)v->num);
            break;
        case NX_NET_I32:
            if (!int_in(v->num, -2147483648.0, 2147483647.0))
                return 0;
            nxn_w32(&w, (uint32_t)((int64_t)v->num & 0xFFFFFFFF));
            break;
        case NX_NET_F32:
            if (!f32_from(v->num, &b))
                return 0;
            nxn_w32(&w, b);
            break;
        case NX_NET_VEC3:
            for (k = 0; k < 3; k++) {
                if (!f32_from(v->vec[k], &b))
                    return 0;
                nxn_w32(&w, b);
            }
            break;
        case NX_NET_STR:
            if (v->len > NX_NET_STR_MAX || (v->len && !v->str) || !nxn_utf8_ok((const uint8_t *)v->str, v->len))
                return 0;
            nxn_w8(&w, (uint32_t)v->len);
            nxn_wbytes(&w, v->str, v->len);
            break;
        case NX_NET_BLOB:
            if (v->len > NX_NET_BLOB_MAX || (v->len && !v->str))
                return 0;
            nxn_w16(&w, (uint32_t)v->len);
            nxn_wbytes(&w, v->str, v->len);
            break;
        default:
            return 0;
        }
    }
    if (w.bad || w.n > NX_NET_MSG_MAX)
        return 0;
    *outlen = w.n;
    return 1;
}

int nxn_var_ok(const nx_net_var *v)
{
    switch (v->type) {
    case NX_NET_VAR_BOOL:
        return v->num == 0.0 || v->num == 1.0;
    case NX_NET_VAR_NUM:
        return nxn_fin(v->num);
    case NX_NET_VAR_STR:
        return v->len <= NX_NET_STR_MAX && nxn_utf8_ok((const uint8_t *)v->str, v->len);
    default:
        return 0;
    }
}

void nxn_encode_var(nxn_wr *w, const nx_net_var *v)
{
    uint64_t bits;
    nxn_w8(w, (uint32_t)v->type);
    switch (v->type) {
    case NX_NET_VAR_BOOL:
        nxn_w8(w, v->num == 1.0);
        break;
    case NX_NET_VAR_NUM:
        memcpy(&bits, &v->num, 8);
        nxn_w64(w, bits);
        break;
    default:
        nxn_w8(w, (uint32_t)v->len);
        nxn_wbytes(w, v->str, v->len);
        break;
    }
}
