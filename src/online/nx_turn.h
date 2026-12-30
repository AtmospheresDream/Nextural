#ifndef NX_TURN_H
#define NX_TURN_H

#include "nx_way.h"

#ifdef __cplusplus
extern "C" {
#endif

enum {
    NX_TURN_CHANNEL = 0x4000,
    NX_TURN_CHANNELS = 4096,
    NX_TURN_SERVERS = 4,
    NX_TURN_NAME = 255,
    NX_TURN_PASSWORD = 251,
    NX_TURN_OUT = 1024,
    NX_CREDENTIAL_LEN = 512
};

typedef enum nx_turn_state { NX_TURN_ASKING, NX_TURN_READY, NX_TURN_SILENT, NX_TURN_REFUSED, NX_TURN_LOST } nx_turn_state;

typedef struct nx_credential {
    uint32_t seconds;
    char name[NX_TURN_NAME + 1], password[NX_TURN_PASSWORD + 1];
} nx_credential;

typedef struct nx_turn_out {
    nx_place to;
    uint16_t len;
    uint8_t data[NX_TURN_OUT];
} nx_turn_out;

typedef struct nx_turn nx_turn;

int nx_credential_read(const uint8_t *answer, size_t len, nx_credential *out);

nx_turn *nx_turn_start(const nx_place *servers, size_t count, const nx_credential *who, uint64_t now);
void nx_turn_stop(nx_turn *t);
uint16_t nx_turn_bind(nx_turn *t, nx_place other, uint64_t now, nx_place *server);
void nx_turn_keep(nx_turn *t, uint16_t channel, uint64_t now);
int nx_turn_bound(const nx_turn *t, uint16_t channel);
void nx_turn_feed(nx_turn *t, nx_place from, const uint8_t *data, size_t len, uint64_t now);
int nx_turn_next(nx_turn *t, uint64_t now, nx_turn_out *out);
uint16_t nx_turn_extra(nx_turn *t, uint64_t now, nx_place *server);
int nx_turn_end(const nx_turn *t, nx_turn_out *out, int room);
int nx_turn_servers(const nx_turn *t, nx_place *out, int room);
nx_turn_state nx_turn_look(const nx_turn *t, nx_place *relayed);

#ifdef __cplusplus
}
#endif

#endif
