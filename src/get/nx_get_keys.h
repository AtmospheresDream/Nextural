#ifndef NX_GET_KEYS_H
#define NX_GET_KEYS_H

#ifdef NX_GET_TEST
#include NX_GET_TEST
#define NX_GET_TEST_MARK "NX_GET_TEST_BUILD"
#else
#define NX_GET_HOST "nextural.dev"
#define NX_GET_PORT 443
#define NX_GET_SECURE 1
#define NX_GET_SERIAL_MIN 0
#define NX_GET_KEY_COUNT 0
#define NX_GET_KEYS {{0}}
#endif

#endif
