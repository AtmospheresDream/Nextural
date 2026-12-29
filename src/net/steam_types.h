#ifndef NX_STEAM_TYPES_H
#define NX_STEAM_TYPES_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#ifdef _WIN32
#define NXS_CDECL __cdecl
#else
#define NXS_CDECL
#endif

#define NX_STEAM_SAME(what) extern char nxs_same[(what) ? 1 : -1]

enum {
    NXS_ID_STEAM = 16,
    NXS_GLOBAL = 1,
    NXS_INT32 = 1,
    NXS_RECEIVE_BYTES = 47,
    NXS_RECEIVE_MESSAGES = 48,
    NXS_RECEIVE_LONGEST = 49,
    NXS_ICE = 104,
    NXS_SEND_FLAGS = 1 | 4 | 32,
    NXS_CONNECTING = 1,
    NXS_FINDING_ROUTE = 2,
    NXS_CONNECTED = 3,
    NXS_NETWORK_READY = 100,
    NXS_NETWORK_FAILED = -101,
    NXS_NETWORK_CANNOT = -102
};

#pragma pack(push, 1)
typedef struct nxs_identity {
    int32_t type, size;
    union {
        uint64_t steam;
        uint8_t bytes[128];
    } u;
} nxs_identity;

typedef struct nxs_address {
    uint8_t ip[16];
    uint16_t port;
} nxs_address;
#pragma pack(pop)

typedef struct nxs_info {
    nxs_identity who;
    uint32_t user[2];
    uint32_t listen;
    nxs_address address;
    uint16_t pad;
    uint32_t place, relay;
    int32_t state, end;
    char end_text[128], text[128];
    int32_t flags;
    uint32_t rest[63];
} nxs_info;

typedef struct nxs_network {
    int32_t state, measuring, config, any;
    char text[256];
} nxs_network;

typedef struct nxs_login {
    int32_t state;
    char text[256];
} nxs_login;

typedef struct nxs_quick {
    int32_t state, ping;
    float rates[6];
    int32_t numbers[4];
    uint32_t queue[2];
    int32_t jitter;
    uint32_t rest[15];
} nxs_quick;

typedef struct nxs_message {
    void *data;
    int32_t size;
    uint32_t connection;
    nxs_identity who;
    int64_t user, received, number;
    void (NXS_CDECL *free_data)(struct nxs_message *);
    void (NXS_CDECL *release)(struct nxs_message *);
    int32_t box, flags;
    int64_t mine;
    uint16_t lane, pad;
} nxs_message;

NX_STEAM_SAME(sizeof(nxs_identity) == 136);
NX_STEAM_SAME(sizeof(nxs_address) == 18);
NX_STEAM_SAME(sizeof(nxs_info) == 696 && offsetof(nxs_info, address) == 148 && offsetof(nxs_info, state) == 176 && offsetof(nxs_info, flags) == 440);
NX_STEAM_SAME(sizeof(nxs_quick) == 120 && offsetof(nxs_quick, queue) == 48);
NX_STEAM_SAME(sizeof(nxs_network) == 272 && sizeof(nxs_login) == 260);
#if defined(_WIN32) && !defined(_WIN64)
NX_STEAM_SAME(sizeof(nxs_message) == 208 && offsetof(nxs_message, who) == 12 && offsetof(nxs_message, release) == 180);
#elif defined(__i386__)
NX_STEAM_SAME(sizeof(nxs_message) == 200 && offsetof(nxs_message, who) == 12 && offsetof(nxs_message, release) == 176);
#endif

#ifdef __cplusplus
}
#endif

#endif
