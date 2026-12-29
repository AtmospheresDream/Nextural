#ifndef NX_ONLINE_KEYS_H
#define NX_ONLINE_KEYS_H

#ifdef NX_ONLINE_TEST
#include NX_ONLINE_TEST
#define NX_ONLINE_TEST_MARK "NX_ONLINE_TEST_BUILD"
#else
#define NX_ONLINE_HOST "nextural.dev"
#define NX_ONLINE_PORT 443
#define NX_ONLINE_SECURE 1
#define NX_ONLINE_STUN "stun.cloudflare.com"
#define NX_ONLINE_STUN_PORT 3478
#define NX_ONLINE_TURN "turn.cloudflare.com"
#define NX_ONLINE_TURN_PORT 3478
#define NX_ONLINE_TURN_PORT_2 443
#define NX_ONLINE_KEY_COUNT 1
#define NX_ONLINE_KEYS {{0xab, 0x6c, 0xd7, 0x05, 0x39, 0xc9, 0x55, 0x8b, 0x8a, 0x26, 0x6f, 0x57, 0xe7, 0x66, 0x32, 0x90, 0x38, 0x0b, 0x66, 0xf9, 0x61, 0x32, 0x81, 0xb3, 0x65, 0x90, 0xe7, 0x3a, 0x45, 0x5e, 0x0a, 0xf8}}
#endif

#endif
