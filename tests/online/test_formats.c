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
    open_packet(0, V_OPEN);
    open_packet(1, V_OPEN_HEARD);
    open_packet(2, V_OPEN_FULL);
    seats();
    printf("%s\n", failed ? "FAILED" : "all formats agree");
    return failed != 0;
}
