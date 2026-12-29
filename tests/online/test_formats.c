#include "net_decode.h"
#include "net_int.h"
#include "nx_call.h"
#include "nx_online.h"
#include "vectors.h"

#include <stdio.h>

static int failed;

static void same(const char *what, const uint8_t *a, const uint8_t *b, size_t n)
{
    int ok = !memcmp(a, b, n);
    printf("%s %s\n", ok ? "ok  " : "FAIL", what);
    failed += !ok;
}

static void codes(void)
{
    static const struct {
        const char *text, *want;
    } t[] = {{"K7QM-2XRA-90TF", "K7QM2XRA90TF"},
             {" k7qm 2xra 90tf\r\n", "K7QM2XRA90TF"},
             {"ilo1-iLOo-0000", "110111000000"},
             {"https://nextural.dev/join#K7QM-2XRA-90TF", "K7QM2XRA90TF"},
             {"nextural.dev/JOIN/#k7qm2xra90tf", "K7QM2XRA90TF"},
             {"K7QM-2XRA-90T", NULL},
             {"K7QM-2XRA-90TF1", NULL},
             {"K7QM-2XRA-90TU", NULL},
             {"", NULL},
             {"https://nextural.dev/join", NULL},
             {"ZT-1.2.3.4:27960-00000000000000000000000000", NULL}};
    char code[NX_CODE_LEN + 1], shown[NX_CODE_LEN + 3], again[NX_CODE_LEN + 1];
    int ok = 1;
    for (size_t i = 0; i < sizeof t / sizeof *t; ++i) {
        int read = nx_code_read(t[i].text, code);
        ok &= read == (t[i].want != NULL) && (!read || !strcmp(code, t[i].want));
    }
    for (int i = 0; i < 1000; ++i) {
        ok &= nx_code_new(code);
        nx_code_show(code, shown);
        ok &= strlen(shown) == 14 && shown[4] == '-' && shown[9] == '-' && nx_code_read(shown, again) &&
              !strcmp(code, again);
    }
    printf("%s codes\n", ok ? "ok  " : "FAIL");
    failed += !ok;
}

static void offers(const nx_secrets *s)
{
    static const nx_place host[3] = {{0x5db8d822, 40123}, {0xc0a80114, 27961}, {0, 0}}, guest[3] = {{0x5db8d822, 40123}, {0, 0}, {0, 0}};
    nx_offer o, back;
    uint8_t out[NX_OFFER_LEN];
    memcpy(o.nonce, V_NONCE, 16);
    memcpy(o.places, host, sizeof host);
    nx_offer_seal(s, NX_ROLE_HOST, &o, out);
    same("offer of the host", out, V_HOST_OFFER, sizeof out);
    failed += !nx_offer_open(s, NX_ROLE_HOST, V_HOST_OFFER, &back) || back.places[0].ip != host[0].ip ||
              back.places[1].port != host[1].port;
    memcpy(o.places, guest, sizeof guest);
    nx_offer_seal(s, NX_ROLE_GUEST, &o, out);
    same("offer of the guest", out, V_GUEST_OFFER, sizeof out);
    failed += !nx_offer_open(s, NX_ROLE_GUEST, V_GUEST_OFFER, &back) || nx_offer_open(s, NX_ROLE_HOST, V_GUEST_OFFER, &back);
}

static int opens(const nx_secrets *s, int role, const nx_ways *w)
{
    uint8_t out[NX_WAYS_LEN];
    nx_ways back;
    nx_ways_seal(s, role, w, out);
    return nx_ways_open(s, role, out, &back) && back.ways == w->ways && back.steam == w->steam && !memcmp(back.nonce, w->nonce, 16) &&
           !memcmp(&back.relay, &w->relay, sizeof back.relay) && !memcmp(&back.open, &w->open, sizeof back.open) && !memcmp(&back.home, &w->home, sizeof back.home);
}

static void ways(const nx_secrets *s)
{
    static const nx_place relay = {0x68100102, 50123}, open = {0x5db8d822, 40123}, home = {0xc0a80114, 27961}, none = {0, 0};
    const uint64_t kim = 76561198000000001u;
    nx_ways host = {.ways = 7, .steam = kim, .relay = relay, .open = open, .home = home}, guest = {.ways = NX_WAYS_STEAM, .steam = kim + 1}, back, w;
    uint8_t out[NX_WAYS_LEN];
    int ok = 1;
    memcpy(host.nonce, V_NONCE, 16);
    memcpy(guest.nonce, V_NONCE, 16);
    nx_ways_seal(s, NX_ROLE_HOST, &host, out);
    same("ways of the host", out, V_HOST_WAYS, sizeof out);
    nx_ways_seal(s, NX_ROLE_GUEST, &guest, out);
    same("way of a guest with Steam", out, V_GUEST_WAYS, sizeof out);
    ok &= opens(s, NX_ROLE_HOST, &host) && opens(s, NX_ROLE_GUEST, &guest) && !nx_ways_open(s, NX_ROLE_HOST, V_GUEST_WAYS, &back);
    guest = (nx_ways){.ways = NX_WAYS_RELAY, .relay = {0x68100103, 50124}};
    memcpy(guest.nonce, V_NONCE, 16);
    nx_ways_seal(s, NX_ROLE_GUEST, &guest, out);
    same("way of a guest over the relay", out, V_GUEST_RELAY, sizeof out);
    for (int i = 0; i < NX_WAYS_LEN * 8; ++i) {
        memcpy(out, V_HOST_WAYS, sizeof out);
        out[i / 8] ^= (uint8_t)(1 << i % 8);
        ok &= !nx_ways_open(s, NX_ROLE_HOST, out, &back);
    }
    for (unsigned bits = 0; bits < 256; ++bits) {
        int host_may = bits < 16 && (bits & 10) != 10, guest_may = bits == 1 || bits == 2 || bits == 4;
        w = (nx_ways){.ways = (uint8_t)bits, .steam = bits & 1 ? kim : 0, .relay = bits & 2 ? relay : none, .open = bits & 4 ? open : none, .home = bits & 4 ? home : none};
        ok &= opens(s, NX_ROLE_HOST, &w) == host_may && opens(s, NX_ROLE_GUEST, &w) == guest_may;
    }
    static const nx_ways bent[] = {{.ways = 1}, {.ways = 2}, {.ways = 4}, {.ways = 1, .steam = 1}, {.ways = 1, .steam = 0x0170000100000001u},
                                   {.ways = 2, .relay = {0xf0000001, 5000}}, {.ways = 2, .relay = {0x0a000001, 5000}}, {.ways = 2, .relay = {0x68100102, 53}},
                                   {.ways = 4, .open = {0xc0a80114, 27960}}, {.ways = 4, .home = {0xc0a80114, 27960}},
                                   {.ways = 4, .open = {0x5db8d822, 40123}, .home = {0x5db8d822, 27960}}};
    for (size_t i = 0; i < sizeof bent / sizeof *bent; ++i)
        ok &= !opens(s, NX_ROLE_HOST, &bent[i]) && !opens(s, NX_ROLE_GUEST, &bent[i]);
    printf("%s ways that are bent are refused\n", ok ? "ok  " : "FAIL");
    failed += !ok;
}

static void open_packet(uint8_t heard, const uint8_t *want)
{
    uint8_t body[17], out[NX_NET_DGRAM_MAX];
    nxn_hdr h = {0};
    memcpy(body, V_NONCE, 16);
    body[16] = heard;
    h.type = NXN_T_OPEN;
    h.len = sizeof body;
    h.payload = body;
    failed += nxn_build(V_KEY, &h, out) != NX_OPEN_LEN;
    same(heard == 2 ? "OPEN, full" : heard ? "OPEN, heard" : "OPEN", out, want, NX_OPEN_LEN);
}

static void seats(void)
{
    uint8_t out[64], text[112] = "nextural bind 1\n";
    text[16] = NX_ROLE_GUEST;
    memcpy(text + 17, V_NONCE, 16);
    memcpy(text + 33, V_GUEST_PUBLIC, 32);
    nx_hmac_sha256(V_KEY, 16, text, 65, out);
    same("bind", out, V_BIND_GUEST, 32);
    failed += !nxo_public(V_HOST_SEED, out);
    same("public key of the host", out, V_HOST_PUBLIC, 32);
    failed += !nxo_public(V_GUEST_SEED, out);
    same("public key of the guest", out, V_GUEST_PUBLIC, 32);
    memcpy(text, "nextural seat 1\n", 16);
    memcpy(text + 16, V_HOST_PUBLIC, 32);
    memcpy(text + 48, V_NONCE, 16);
    memcpy(text + 64, V_COOKIE, 16);
    failed += !nxo_sign(V_GUEST_SEED, text, 80, out);
    same("signature of the guest", out, V_SEAT, 64);
    memcpy(text, "nextural pair 1\n", 16);
    failed += !nxo_shared(V_HOST_SEED, V_GUEST_PUBLIC, text + 16);
    memcpy(text + 48, V_HOST_PUBLIC, 32);
    memcpy(text + 80, V_GUEST_PUBLIC, 32);
    nx_hmac_sha256(V_KEY, 16, text, 112, out);
    same("secret of host and guest", out, V_PAIR, 32);
}

int main(void)
{
    static const struct {
        const char *path;
        size_t body, answer;
    } calls[] = {
#define ROW(name, path, body, answer, seconds) {path, body, answer},
        NX_CALLS(ROW)
#undef ROW
    };
    nx_secrets secrets;
    for (size_t i = 0; i < sizeof calls / sizeof *calls; ++i)
        failed += calls[i].body > (size_t)NX_CALL_BODY_MAX || calls[i].answer > (size_t)NX_CALL_ANSWER_MAX;
    codes();
    nx_code_secrets(V_CODE, &secrets);
    same("room", secrets.room, V_ROOM, 16);
    same("session key", secrets.key, V_KEY, 16);
    same("seal key", secrets.seal, V_SEAL, 32);
    offers(&secrets);
    ways(&secrets);
    open_packet(0, V_OPEN);
    open_packet(1, V_OPEN_HEARD);
    open_packet(2, V_OPEN_FULL);
    seats();
    printf("%s\n", failed ? "FAILED" : "all formats agree");
    return failed != 0;
}
