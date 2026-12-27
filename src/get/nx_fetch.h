#ifndef NX_FETCH_H
#define NX_FETCH_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

enum { NX_FETCH_LIST = 1, NX_FETCH_ARCHIVE = 2, NX_FETCH_OPEN = 4 };
enum {
    NX_FETCH_END = 0,
    NX_FETCH_WAIT = -1,
    NX_FETCH_OFFLINE = -2,
    NX_FETCH_UNSAFE = -3,
    NX_FETCH_STATUS = -4,
    NX_FETCH_TOO_BIG = -5,
    NX_FETCH_SLOW = -6,
    NX_FETCH_NO_CURL = -7,
    NX_FETCH_BROKEN = -8,
    NX_FETCH_BUSY = -9,
    NX_FETCH_TOO_OLD = -10
};

int nx_fetch_start(uint32_t kind, const uint8_t sha256[32], uint32_t limit);
int nx_fetch_read(int ticket, void *buf, uint32_t cap, uint32_t wait_ms);
void nx_fetch_stop(int ticket);
int nx_fetch_foehn(uint16_t out[4]);

#ifdef _WIN32
typedef int(__stdcall *nx_foehn_start_fn)(uint32_t kind, const uint8_t *sha256, uint32_t limit);
typedef int(__stdcall *nx_foehn_read_fn)(int ticket, void *buf, uint32_t cap, uint32_t wait_ms);
typedef void(__stdcall *nx_foehn_stop_fn)(int ticket);
typedef int(__stdcall *nx_foehn_build_fn)(uint16_t out[4]);
#endif

#ifdef __cplusplus
}
#endif

#endif
