#ifndef NX_SHA256_H
#define NX_SHA256_H

#include <stddef.h>
#include <stdint.h>

#define NX_SHA256_LEN 32

typedef struct {
    uint32_t h[8];
    uint64_t len;
    uint8_t buf[64];
    size_t fill;
} nx_sha256_ctx;

void nx_sha256_init(nx_sha256_ctx *c);
void nx_sha256_update(nx_sha256_ctx *c, const void *data, size_t n);
void nx_sha256_final(nx_sha256_ctx *c, uint8_t out[NX_SHA256_LEN]);
void nx_sha256(const void *data, size_t n, uint8_t out[NX_SHA256_LEN]);
void nx_hmac_sha256(const uint8_t *key, size_t key_len, const void *data, size_t n,
                    uint8_t out[NX_SHA256_LEN]);
void nx_sha256_hex(const uint8_t in[NX_SHA256_LEN], char out[2 * NX_SHA256_LEN + 1]);
int nx_ct_equal(const void *a, const void *b, size_t n);

#endif
