#include "nx_sha256.h"

#include <stdio.h>
#include <string.h>

static int check(const char *name, const uint8_t *got, const char *want)
{
    char hex[65];
    nx_sha256_hex(got, hex);
    if (strcmp(hex, want)) {
        printf("FAIL %s: %s\n", name, hex);
        return 1;
    }
    return 0;
}

int main(void)
{
    uint8_t out[32], key[131];
    char big[1000];
    nx_sha256_ctx c;
    int bad = 0, i;
    nx_sha256("", 0, out);
    bad |= check("empty", out, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    nx_sha256("abc", 3, out);
    bad |= check("abc", out, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    nx_sha256("abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq", 56, out);
    bad |= check("448", out, "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
    memset(big, 'a', sizeof big);
    nx_sha256_init(&c);
    for (i = 0; i < 1000; i++)
        nx_sha256_update(&c, big, sizeof big);
    nx_sha256_final(&c, out);
    bad |= check("million", out, "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
    memset(key, 0x0b, 20);
    nx_hmac_sha256(key, 20, "Hi There", 8, out);
    bad |= check("hmac1", out, "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7");
    memset(key, 0xaa, sizeof key);
    nx_hmac_sha256(key, 131, "Test Using Larger Than Block-Size Key - Hash Key First", 54, out);
    bad |= check("hmac6", out, "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54");
    puts(bad ? "sha256: FAIL" : "sha256: ok");
    return bad;
}
