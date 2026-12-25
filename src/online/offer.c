#include "nx_way.h"
#include "nx_online_keys.h"
#include "nx_sha256.h"

#include <string.h>

int nxn_dec_offer(const uint8_t seal[32], int role, const uint8_t in[NX_OFFER_LEN], nx_offer *out);

static void mac(const nx_secrets *s, const char what[17], const uint8_t *data, size_t len, uint8_t out[32])
{
    uint8_t text[16 + 36];
    memcpy(text, what, 16);
    memcpy(text + 16, data, len);
    nx_hmac_sha256(s->seal, sizeof s->seal, text, 16 + len, out);
}

void nx_offer_seal(const nx_secrets *s, int role, const nx_offer *offer, uint8_t out[NX_OFFER_LEN])
{
    uint8_t sum[32], *at = out + 18;
    out[0] = 1;
    out[1] = (uint8_t)role;
    memcpy(out + 2, offer->nonce, 16);
    for (int i = 0; i < NX_PLACES; ++i) {
        const nx_place *p = &offer->places[i];
        for (int shift = 24; shift >= 0; shift -= 8)
            *at++ = (uint8_t)(p->ip >> shift);
        *at++ = (uint8_t)p->port;
        *at++ = (uint8_t)(p->port >> 8);
    }
    mac(s, "nextural hide 1\n", out, 18, sum);
    for (int i = 0; i < 18; ++i)
        out[18 + i] ^= sum[i];
    mac(s, "nextural seal 1\n", out, 36, sum);
    memcpy(out + 36, sum, 16);
}

int nx_offer_open(const nx_secrets *s, int role, const uint8_t in[NX_OFFER_LEN], nx_offer *out)
{
    return nxn_dec_offer(s->seal, role, in, out);
}

static int within(uint32_t ip, uint32_t net, int bits)
{
    return !((ip ^ net) >> (32 - bits));
}

int nx_place_home(nx_place p)
{
    return p.port >= 1024 && (within(p.ip, 0x0a000000, 8) || within(p.ip, 0xac100000, 12) || within(p.ip, 0xc0a80000, 16));
}

int nx_place_public(nx_place p)
{
    static const struct {
        uint32_t net;
        int bits;
    } closed[] = {{0x00000000, 8},  {0x0a000000, 8},  {0x64400000, 10}, {0x7f000000, 8},  {0xa9fe0000, 16},
                  {0xac100000, 12}, {0xc0000000, 24}, {0xc0000200, 24}, {0xc0a80000, 16}, {0xc6120000, 15},
                  {0xc6336400, 24}, {0xcb007100, 24}, {0xe0000000, 4},  {0xf0000000, 4}};
#ifdef NX_ONLINE_TEST
    if (within(p.ip, 0x7f000000, 8))
        return p.port >= 1024;
#endif
    for (size_t i = 0; i < sizeof closed / sizeof *closed; ++i)
        if (within(p.ip, closed[i].net, closed[i].bits))
            return 0;
    return p.port >= 1024;
}
