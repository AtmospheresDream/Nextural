#include "nx_way.h"
#include "nx_net.h"
#include "nx_sha256.h"

#include <ctype.h>
#include <string.h>

static const char letters[] = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";

int nx_code_new(char code[NX_CODE_LEN + 1])
{
    uint8_t raw[NX_CODE_LEN];
    if (nx_net_random(raw, sizeof raw))
        return 0;
    for (int i = 0; i < NX_CODE_LEN; ++i)
        code[i] = letters[raw[i] & 31];
    code[NX_CODE_LEN] = 0;
    return 1;
}

static const char *behind_link(const char *text)
{
    for (const char *at = text; *at; ++at) {
        static const char join[] = "/join";
        size_t n = 0;
        while (join[n] && tolower((unsigned char)at[n]) == join[n])
            ++n;
        if (!join[n] && (at[n] == '/' || at[n] == '#'))
            return at + n + strspn(at + n, "/#");
    }
    return text;
}

int nx_code_read(const char *text, char code[NX_CODE_LEN + 1])
{
    int n = 0;
    for (const char *at = behind_link(text); *at; ++at) {
        int c = toupper((unsigned char)*at);
        if (c == '-' || isspace(c))
            continue;
        c = c == 'O' ? '0' : c == 'I' || c == 'L' ? '1' : c;
        if (n == NX_CODE_LEN || !strchr(letters, c))
            return 0;
        code[n++] = (char)c;
    }
    code[n] = 0;
    return n == NX_CODE_LEN;
}

void nx_code_show(const char code[NX_CODE_LEN + 1], char out[NX_CODE_LEN + 3])
{
    for (int i = 0; i < NX_CODE_LEN; ++i) {
        if (i && i % 4 == 0)
            *out++ = '-';
        *out++ = code[i];
    }
    *out = 0;
}

typedef struct keyed {
    nx_sha256_ctx inner, outer;
} keyed;

static void keyed_init(keyed *k, const char *key, size_t len)
{
    uint8_t in[64] = {0}, out[64];
    memcpy(in, key, len);
    for (int i = 0; i < 64; ++i) {
        out[i] = in[i] ^ 0x5c;
        in[i] ^= 0x36;
    }
    nx_sha256_init(&k->inner);
    nx_sha256_update(&k->inner, in, sizeof in);
    nx_sha256_init(&k->outer);
    nx_sha256_update(&k->outer, out, sizeof out);
}

static void keyed_mac(const keyed *k, const void *data, size_t len, uint8_t out[32])
{
    nx_sha256_ctx c = k->inner;
    nx_sha256_update(&c, data, len);
    nx_sha256_final(&c, out);
    c = k->outer;
    nx_sha256_update(&c, out, 32);
    nx_sha256_final(&c, out);
}

void nx_code_secrets(const char code[NX_CODE_LEN + 1], nx_secrets *out)
{
    static const char salt[] = "nextural online 1\0\0\0\1";
    keyed k;
    uint8_t u[32], root[32], mac[32];
    keyed_init(&k, code, NX_CODE_LEN);
    keyed_mac(&k, salt, sizeof salt - 1, u);
    memcpy(root, u, sizeof root);
    for (int i = 1; i < NX_CODE_ROUNDS; ++i) {
        keyed_mac(&k, u, sizeof u, u);
        for (int j = 0; j < 32; ++j)
            root[j] ^= u[j];
    }
    nx_hmac_sha256(root, sizeof root, "room", 4, mac);
    memcpy(out->room, mac, sizeof out->room);
    nx_hmac_sha256(root, sizeof root, "key", 3, mac);
    memcpy(out->key, mac, sizeof out->key);
    nx_hmac_sha256(root, sizeof root, "seal", 4, out->seal);
}
