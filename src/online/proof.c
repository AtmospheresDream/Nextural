#include "nx_online_keys.h"
#include "nx_proof.h"
#include "nx_sha256.h"

#include <string.h>

enum { HEAD = 46, DAY = 86400 };

int nxo_signed(const uint8_t *message, size_t len, const uint8_t signature[64], const uint8_t (*keys)[32], size_t count);

static const uint8_t keys[][32] = NX_ONLINE_KEYS;
#ifdef NX_ONLINE_TEST_MARK
extern const char nx_online_test_mark[];
const char nx_online_test_mark[] = NX_ONLINE_TEST_MARK;
#endif

void nx_proof_bind(const uint8_t key[16], int role, const uint8_t nonce[16], const uint8_t pub[NX_PUBLIC_LEN],
                   uint8_t out[NX_BIND_LEN])
{
    uint8_t text[65] = "nextural bind 1\n";
    text[16] = (uint8_t)role;
    if (role != 1)
        memcpy(text + 17, nonce, 16);
    memcpy(text + 33, pub, NX_PUBLIC_LEN);
    nx_hmac_sha256(key, 16, text, sizeof text, out);
}

int nx_player_read(const uint8_t in[NX_PLAYER_LEN + 25], nx_player *out)
{
    const uint8_t *name = in + NX_PLAYER_LEN + 1;
    size_t n = in[NX_PLAYER_LEN];
    if (!n || n > 24 || name[0] == ' ' || name[n - 1] == ' ')
        return 0;
    for (size_t i = 0; i < 24; ++i)
        if (i < n ? name[i] < 32 || name[i] > 126 : name[i])
            return 0;
    memcpy(out->id, in, NX_PLAYER_LEN);
    memcpy(out->name, name, 24);
    out->name[24] = 0;
    return 1;
}

int nx_proof_check(const uint8_t proof[NX_PROOF_LEN], const uint8_t bind[NX_BIND_LEN], uint64_t unix_now, nx_player *out)
{
    static const char mark[18] = {'n', 'e', 'x', 't', 'u', 'r', 'a', 'l', ' ', 'p', 'l', 'a', 'y', 'e', 'r', ' ', '1', '\n'};
    uint8_t message[sizeof mark + HEAD + NX_BIND_LEN];
    nx_player player;
    uint64_t end = proof[1] | (uint64_t)proof[2] << 8 | (uint64_t)proof[3] << 16 | (uint64_t)proof[4] << 24;
    if (proof[0] != 1 || end + DAY < unix_now || end > unix_now + 2 * DAY || !nx_player_read(proof + 5, &player))
        return 0;
    memcpy(message, mark, sizeof mark);
    memcpy(message + sizeof mark, proof, HEAD);
    memcpy(message + sizeof mark + HEAD, bind, NX_BIND_LEN);
    if (!nxo_signed(message, sizeof message, proof + HEAD, keys, NX_ONLINE_KEY_COUNT))
        return 0;
    *out = player;
    return 1;
}
