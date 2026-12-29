#ifndef NX_WAY_H
#define NX_WAY_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

enum {
    NX_CODE_LEN = 12,
    NX_CODE_ROUNDS = 100000,
    NX_OFFER_LEN = 52,
    NX_WAYS_LEN = 64,
    NX_OPEN_LEN = 45,
    NX_PLACES = 3,
    NX_WAY_TRIES = 10,
    NX_WAY_ANSWERS = 20,
    NX_WAY_GUESTS = 80,
    NX_WAY_NONCES = 880,
    NX_WAY_WINDOW_MS = 60000,
    NX_WAY_LIMIT_MS = 8000,
    NX_WAY_STEAM_MS = 12000,
    NX_WAY_HOLD_MS = 2000,
    NX_WAY_PATIENCE_MS = 45000,
    NX_STUN_EVERY_MS = 20000,
    NX_STUN_LEN = 20
};

enum { NX_ROLE_HOST = 1, NX_ROLE_GUEST = 2 };
enum { NX_WAYS_STEAM = 1, NX_WAYS_RELAY = 2, NX_WAYS_DIRECT = 4, NX_WAYS_NO_RELAY = 8 };

typedef struct nx_secrets {
    uint8_t room[16];
    uint8_t key[16];
    uint8_t seal[32];
} nx_secrets;

typedef struct nx_place {
    uint32_t ip;
    uint16_t port;
} nx_place;

typedef struct nx_offer {
    uint8_t nonce[16];
    nx_place places[NX_PLACES];
} nx_offer;

typedef struct nx_ways {
    uint8_t nonce[16];
    uint8_t ways;
    uint64_t steam;
    nx_place relay, open, home;
} nx_ways;

typedef struct nx_way_out {
    nx_place to;
    uint16_t len;
    uint8_t data[NX_OPEN_LEN];
} nx_way_out;

typedef enum nx_way_state { NX_WAY_ASKING, NX_WAY_NO_STUN, NX_WAY_READY, NX_WAY_OPENING, NX_WAY_OPEN, NX_WAY_CLOSED, NX_WAY_FULL } nx_way_state;

typedef struct nx_way nx_way;

typedef struct nx_way_guests {
    int count, coming, missed;
    uint8_t nonces[NX_WAY_GUESTS][16];
} nx_way_guests;

int nx_code_new(char code[NX_CODE_LEN + 1]);
int nx_code_read(const char *text, char code[NX_CODE_LEN + 1]);
void nx_code_show(const char code[NX_CODE_LEN + 1], char out[NX_CODE_LEN + 3]);
void nx_code_secrets(const char code[NX_CODE_LEN + 1], nx_secrets *out);

void nx_offer_seal(const nx_secrets *s, int role, const nx_offer *offer, uint8_t out[NX_OFFER_LEN]);
int nx_offer_open(const nx_secrets *s, int role, const uint8_t in[NX_OFFER_LEN], nx_offer *out);
void nx_ways_seal(const nx_secrets *s, int role, const nx_ways *ways, uint8_t out[NX_WAYS_LEN]);
int nx_ways_open(const nx_secrets *s, int role, const uint8_t in[NX_WAYS_LEN], nx_ways *out);
int nx_place_public(nx_place p);
int nx_place_home(nx_place p);

nx_way *nx_way_start(int role, const nx_secrets *s, const uint8_t nonce[16], const nx_place *stun, size_t stuns, unsigned limit, uint64_t now);
void nx_way_stop(nx_way *w);
int nx_way_knows(const nx_way *w, const uint8_t nonce[16]);
int nx_way_meet(nx_way *w, const nx_offer *other, uint64_t now);
void nx_way_feed(nx_way *w, nx_place from, const uint8_t *data, size_t len, uint64_t now);
int nx_way_next(nx_way *w, uint64_t now, nx_way_out *out);
void nx_way_met(nx_way *w, const uint8_t nonce[16]);
void nx_way_list(const nx_way *w, uint64_t now, nx_way_guests *out);
nx_way_state nx_way_look(const nx_way *w, nx_place *where, unsigned *changes);

#ifdef __cplusplus
}
#endif

#endif
