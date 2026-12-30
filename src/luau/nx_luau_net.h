#ifndef NX_LUAU_NET_H
#define NX_LUAU_NET_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define NX_NET_NAME_MAX 32
#define NX_NET_FIELDS_MAX 32
#define NX_NET_NAMES_MAX 16
#define NX_NET_MESSAGE_MAX 1024
#define NX_NET_STR_MAX 128
#define NX_NET_PEER_NAME_MAX 24
#define NX_NET_PEERS_MAX 25

typedef enum nx_luau_net_type {
    NX_LNET_BOOL = 1,
    NX_LNET_U8,
    NX_LNET_U16,
    NX_LNET_U32,
    NX_LNET_I32,
    NX_LNET_F32,
    NX_LNET_STR,
    NX_LNET_VEC3,
    NX_LNET_NUMBER
} nx_luau_net_type;

typedef enum nx_luau_net_state {
    NX_LNET_NONE = 0,
    NX_LNET_HOSTING,
    NX_LNET_JOINING,
    NX_LNET_JOINED
} nx_luau_net_state;

typedef enum nx_luau_net_to { NX_LNET_TO_PEER = 0, NX_LNET_TO_ALL, NX_LNET_TO_HOST } nx_luau_net_to;

typedef struct nx_luau_net_field {
    char name[NX_NET_NAME_MAX + 1];
    uint8_t type;
} nx_luau_net_field;

typedef struct nx_luau_message_schema {
    char name[NX_NET_NAME_MAX + 1];
    int reliable;
    int rpc;
    size_t nfields;
    nx_luau_net_field fields[NX_NET_FIELDS_MAX];
} nx_luau_message_schema;

typedef struct nx_luau_net_value {
    uint8_t type;
    union {
        uint32_t u;
        int32_t i;
        float f;
        double number;
        float v[3];
        struct {
            const char *p;
            size_t len;
        } s;
    } as;
} nx_luau_net_value;

typedef struct nx_luau_net_peer {
    uint32_t id;
    char name[NX_NET_PEER_NAME_MAX + 1];
    double ping;
} nx_luau_net_peer;

typedef struct nx_luau_net_api {
    void *ctx;
    int (*state)(void *ctx);
    int (*is_host)(void *ctx);
    int (*self)(void *ctx, uint32_t *peer);
    size_t (*peers)(void *ctx, nx_luau_net_peer *out, size_t cap);
    void (*request_host)(void *ctx, int mod);
    int (*define)(void *ctx, int mod, int slot, const nx_luau_message_schema *schema);
    int (*send)(void *ctx, int mod, int slot, int to, uint32_t peer,
                const nx_luau_net_value *values, size_t n);
    int (*kick)(void *ctx, uint32_t peer);
} nx_luau_net_api;

#ifndef NX_LUAU_NET_NAMESPACED
typedef nx_luau_net_type nx_net_type;
#define NX_NET_BOOL NX_LNET_BOOL
#define NX_NET_U8 NX_LNET_U8
#define NX_NET_U16 NX_LNET_U16
#define NX_NET_U32 NX_LNET_U32
#define NX_NET_I32 NX_LNET_I32
#define NX_NET_F32 NX_LNET_F32
#define NX_NET_STR NX_LNET_STR
#define NX_NET_VEC3 NX_LNET_VEC3
typedef nx_luau_net_state nx_net_state;
#define NX_NET_NONE NX_LNET_NONE
#define NX_NET_HOSTING NX_LNET_HOSTING
#define NX_NET_JOINING NX_LNET_JOINING
#define NX_NET_JOINED NX_LNET_JOINED
typedef nx_luau_net_to nx_net_to;
#define NX_NET_TO_PEER NX_LNET_TO_PEER
#define NX_NET_TO_ALL NX_LNET_TO_ALL
#define NX_NET_TO_HOST NX_LNET_TO_HOST
typedef nx_luau_net_field nx_net_field;
typedef nx_luau_message_schema nx_net_schema;
typedef nx_luau_net_value nx_net_value;
typedef nx_luau_net_peer nx_net_peer;
#endif

struct nx_luau;
typedef struct nx_luau_sync_api {
    int (*var)(int mod, const char *name, const nx_luau_net_value *set, nx_luau_net_value *out);
    int (*entity)(int mod, uint32_t index, uint32_t gen, unsigned fields, int rate);
} nx_luau_sync_api;

void nx_luau_set_sync(struct nx_luau *h, const nx_luau_sync_api *api);
void nx_luau_var_changed(struct nx_luau *h, int mod, const char *name,
                         const nx_luau_net_value *value);

size_t nx_luau_net_encoded_size(const nx_luau_net_value *values, size_t n);
int nx_luau_net_check(const nx_luau_message_schema *schema, const nx_luau_net_value *values,
                      size_t n);
size_t nx_luau_net_schema_count(const struct nx_luau *h, int mod);
const nx_luau_message_schema *nx_luau_net_schema(const struct nx_luau *h, int mod, int slot);
int nx_luau_net_deliver(struct nx_luau *h, int mod, int slot, uint32_t from,
                        const nx_luau_net_value *values, size_t n);
void nx_luau_net_frame(struct nx_luau *h);
void nx_luau_net_remote(struct nx_luau *h, int on);
int nx_luau_net_ready(const struct nx_luau *h, int mod);

#ifdef __cplusplus
}
#endif

#endif
