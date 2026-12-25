#ifndef NX_ONLINE_KEYS_H
#define NX_ONLINE_KEYS_H

#ifdef NX_ONLINE_TEST
#include NX_ONLINE_TEST
#define NX_ONLINE_TEST_MARK "NX_ONLINE_TEST_BUILD"
#else
#define NX_ONLINE_HOST ""
#define NX_ONLINE_PORT 443
#define NX_ONLINE_SECURE 1
#define NX_ONLINE_STUN "stun.cloudflare.com"
#define NX_ONLINE_STUN_PORT 3478
#define NX_ONLINE_KEY_COUNT 0
#define NX_ONLINE_KEYS {{0}}
#endif

#endif
