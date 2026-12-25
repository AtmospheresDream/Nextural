#ifndef NX_PROOF_H
#define NX_PROOF_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

enum { NX_PROOF_LEN = 110, NX_BIND_LEN = 32, NX_PLAYER_LEN = 16, NX_PUBLIC_LEN = 32, NX_TOKEN_LEN = 32, NX_LINK_CODE_LEN = 8 };

typedef struct nx_player {
    uint8_t id[NX_PLAYER_LEN];
    char name[25];
} nx_player;

void nx_proof_bind(const uint8_t key[16], int role, const uint8_t nonce[16], const uint8_t pub[NX_PUBLIC_LEN],
                   uint8_t out[NX_BIND_LEN]);
int nx_player_read(const uint8_t in[NX_PLAYER_LEN + 25], nx_player *out);
int nx_proof_check(const uint8_t proof[NX_PROOF_LEN], const uint8_t bind[NX_BIND_LEN], uint64_t unix_now, nx_player *out);

int nx_link_linked(void);
int nx_link_token(uint8_t token[NX_TOKEN_LEN]);
int nx_link_begin(const char *code);
void nx_link_sign_in(void);
void nx_link_sign_in_stop(void);
const char *nx_link_address(void);
void nx_link_end(void);
void nx_link_poll(void);
const char *nx_link_line(void);
const nx_player *nx_link_player(void);
const char *nx_link_mark(void);
int nx_link_records(void);
void nx_link_refresh(void);
void nx_link_refused(void);

enum { NX_LINK_MARK = 4, NX_LINK_FILE = NX_TOKEN_LEN + 42 + NX_LINK_MARK };
int nx_link_load(uint8_t file[NX_LINK_FILE]);
int nx_link_save(const uint8_t *file);

void nx_record_floor(uint32_t floor);
void nx_record_campaign(const char *id);
void nx_record_together(void);

#ifdef __cplusplus
}
#endif

#endif
