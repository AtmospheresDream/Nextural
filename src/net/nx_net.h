#ifndef NX_NET_H
#define NX_NET_H

#include "nx_steam.h"

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define NX_NET_DEFAULT_PORT 27960
#define NX_NET_PEERS_DEFAULT NX_NET_PEERS_MAX
#define NX_NET_PEERS_MAX 25
#define NX_NET_DGRAM_MAX 1200
#define NX_NET_PAYLOAD_MAX 1100
#define NX_NET_MSG_MAX 1024
#define NX_NET_FIELDS_MAX 32
#define NX_NET_NAMES_PER_MOD 16
#define NX_NET_NAME_MAX 32
#define NX_NET_STR_MAX 128
#define NX_NET_BLOB_MAX 1000
#define NX_NET_WIDE 2
#define NX_NET_PEER_NAME_MAX 24
#define NX_NET_VARS_PER_MOD 64
#define NX_NET_ENTITIES_MAX 1024
#define NX_NET_KIND_MAX 32
#define NX_NET_MAP_MAX 96
#define NX_NET_MODS_MAX 256
#define NX_NET_KEY_LEN 16
#define NX_NET_HASH_LEN 32
#define NX_NET_JOIN_CODE_MAX 64
#define NX_NET_DETAIL_MAX 1000
#define NX_NET_TITLE_MAX 32
#define NX_NET_TAG_LEN 8
#define NX_NET_SCHEMA_LEN 16
#define NX_NET_PROOF_LEN 110
#define NX_NET_PUBLIC_LEN 32
#define NX_NET_ACCOUNT_LEN 16
#define NX_NET_NUMBER_LEN 5
#define NX_NET_SMALL_MAX 512
#define NX_NET_LINES 128
#define NX_NET_RELAY_SLOTS 8

#define NX_NET_BANS_PATH "mods/bans.txt"
#define NXN_BANS 1024
#define NXN_BAN_FILE_MAX (128u * 1024u)
#define NXN_IP_BAN_SECONDS 86400u

#define NX_NET_TO_ALL 0
#define NX_NET_HOST_ID 1

#define NX_NET_SYNC_POS 1u
#define NX_NET_SYNC_ORI 2u
#define NX_NET_SYNC_HP 4u
#define NX_NET_SYNC_ALL 7u

typedef struct nx_net nx_net;

typedef enum nx_net_state {
    NX_NET_NONE = 0,
    NX_NET_HOSTING,
    NX_NET_JOINING,
    NX_NET_JOINED
} nx_net_state;

typedef enum nx_net_type {
    NX_NET_BOOL = 0,
    NX_NET_U8,
    NX_NET_U16,
    NX_NET_U32,
    NX_NET_I32,
    NX_NET_F32,
    NX_NET_STR,
    NX_NET_VEC3,
    NX_NET_BLOB
} nx_net_type;

typedef enum nx_net_err {
    NX_NET_OK = 0,
    NX_NET_E_ARG = -1,
    NX_NET_E_STATE = -2,
    NX_NET_E_MOD = -3,
    NX_NET_E_NAME = -4,
    NX_NET_E_DUP = -5,
    NX_NET_E_FULL = -6,
    NX_NET_E_FIELD = -7,
    NX_NET_E_SOCKET = -8,
    NX_NET_E_CODE = -9,
    NX_NET_E_NOMEM = -10
} nx_net_err;

typedef struct nx_net_field {
    const char *name;
    nx_net_type type;
} nx_net_field;

typedef struct nx_net_msg_info {
    const char *name;
    int nfields;
    const nx_net_field *fields;
    int reliable;
    int rpc;
} nx_net_msg_info;

typedef struct nx_net_value {
    double num;
    double vec[3];
    const char *str;
    size_t len;
} nx_net_value;

typedef enum nx_net_var_type {
    NX_NET_VAR_NONE = 0,
    NX_NET_VAR_BOOL,
    NX_NET_VAR_NUM,
    NX_NET_VAR_STR
} nx_net_var_type;

typedef struct nx_net_var {
    nx_net_var_type type;
    double num;
    size_t len;
    char str[NX_NET_STR_MAX + 1];
} nx_net_var;

typedef struct nx_net_entity {
    float pos[3];
    float ori[3];
    float hp;
} nx_net_entity;

typedef struct nx_net_peer {
    int id;
    char name[NX_NET_PEER_NAME_MAX + 1];
    int ping;
    int known;
    int numbered;
    uint8_t account[NX_NET_ACCOUNT_LEN];
    uint64_t person;
    char original[NX_NET_PEER_NAME_MAX + 1];
} nx_net_peer;

typedef enum nx_net_way_kind { NX_NET_DIRECT = 0, NX_NET_STEAM, NX_NET_RELAY } nx_net_way_kind;

typedef struct nx_net_line {
    int way;
    uint32_t number, before;
    uint8_t nonce[16];
    uint64_t steam;
    uint16_t channel;
    uint32_t server_ip;
    uint16_t server_port;
} nx_net_line;

typedef struct nx_net_small {
    uint32_t ip;
    uint16_t port;
    uint16_t len;
    uint8_t data[NX_NET_SMALL_MAX];
} nx_net_small;

static inline char nx_net_letter(char c) { return c == 'O' ? '0' : c == 'I' || c == 'l' ? '1' : c; }

static inline int nx_net_alike(const char *a, const char *b)
{
    while (*a && nx_net_letter(*a) == nx_net_letter(*b))
        ++a, ++b;
    return nx_net_letter(*a) == nx_net_letter(*b);
}

typedef enum nx_net_ban_kind { NX_NET_BAN_IP, NX_NET_BAN_STEAM, NX_NET_BAN_ACCOUNT } nx_net_ban_kind;

typedef struct nx_net_ban {
    int index;
    nx_net_ban_kind kind;
    uint64_t time;
    char name[NX_NET_PEER_NAME_MAX + 1];
} nx_net_ban;

typedef struct nx_net_stats {
    uint64_t rx;
    uint64_t tx;
    uint64_t drop_size;
    uint64_t drop_header;
    uint64_t drop_length;
    uint64_t drop_tag;
    uint64_t drop_source;
    uint64_t drop_session;
    uint64_t drop_replay;
    uint64_t drop_decode;
    uint64_t drop_rate;
    uint64_t drop_hello_rate;
    uint64_t bad_messages;
    uint64_t kicks;
} nx_net_stats;

typedef struct nx_net_callbacks {
    void *user;
    void (*session_start)(void *user, int is_host);
    void (*session_end)(void *user, const char *reason);
    void (*peer_join)(void *user, int peer, const char *name);
    void (*peer_leave)(void *user, int peer, const char *reason);
    void (*message)(void *user, int mod, int msg, int from, const nx_net_value *vals, int nvals);
    int (*map_allowed)(void *user, const char *map);
    void (*map_change)(void *user, const char *map, int epoch, uint64_t seed);
    void (*var_changed)(void *user, int mod, const char *name, const nx_net_var *value);
    void (*entity_spawn)(void *user, int mod, int netid, const char *kind, unsigned fields,
                         const nx_net_entity *state);
    void (*entity_update)(void *user, int netid, unsigned fields, const nx_net_entity *state);
    void (*entity_remove)(void *user, int netid);
    void (*host_log)(void *user, const char *line);
    void (*refused)(void *user, const char *name, const char *reason, const uint16_t version[4]);
    int (*ready)(void *user, int mod);
    int (*proven)(void *user, const uint8_t key[NX_NET_KEY_LEN], int role, const uint8_t nonce[16],
                  const uint8_t pub[NX_NET_PUBLIC_LEN], const uint8_t proof[NX_NET_PROOF_LEN],
                  uint8_t account[NX_NET_ACCOUNT_LEN], char name[NX_NET_PEER_NAME_MAX + 1]);
} nx_net_callbacks;

typedef struct nx_net_about {
    char id[NX_NET_NAME_MAX + 1], title[NX_NET_TITLE_MAX + 1];
    uint16_t version[3];
    uint8_t mark[4], stopped;
} nx_net_about;

enum { NX_VISIT_MAX = 13 };
typedef struct nx_visit_mod {
    char id[NX_NET_NAME_MAX + 1];
    uint16_t version[3];
    uint8_t tree[32];
} nx_visit_mod;

typedef struct nx_visit {
    uint64_t place;
    char host[NX_NET_PEER_NAME_MAX + 1];
    int count;
    nx_visit_mod mods[NX_VISIT_MAX];
} nx_visit;

void nx_net_offer(nx_net *n, const nx_visit_mod *mods, int count);
void nx_net_request(nx_net *n, uint64_t place, int returning);
int nx_net_visit(const nx_net *n, nx_visit *visit);
int nx_net_getting(const nx_net *n, int index, char name[NX_NET_PEER_NAME_MAX + 1]);
uint64_t nx_net_place(const nx_net *n, int index);
void nx_net_release(nx_net *n, int index);
void nx_net_cancel_visit(nx_net *n);

typedef struct nx_net_config {
    int nmods;
    const char *const *mod_ids;
    const unsigned char *mod_net;
    uint8_t game_build[NX_NET_HASH_LEN];
    uint8_t mod_set_hash[NX_NET_HASH_LEN];
    int max_peers;
    nx_net_callbacks cb;
    const char *bans_path;
    const nx_net_about *about;
    int nabout;
    uint16_t version[4];
} nx_net_config;

nx_net *nx_net_create(const nx_net_config *cfg);
void nx_net_destroy(nx_net *n);

int nx_net_define(nx_net *n, int mod, const char *name, const nx_net_field *fields, int nfields,
                  int reliable, int rpc);
int nx_net_find(const nx_net *n, int mod, const char *name);
int nx_net_msg_info_get(const nx_net *n, int mod, int msg, nx_net_msg_info *out);
void nx_net_schema_hash(const nx_net *n, uint8_t out[NX_NET_HASH_LEN]);

void nx_net_order_set(nx_net *n, const uint8_t *order, int count, const uint8_t clash[NX_NET_TAG_LEN]);

int nx_net_join_code_parse(const char *code, size_t len, uint32_t *ip, uint16_t *port,
                           uint8_t key[NX_NET_KEY_LEN]);
int nx_net_join_code_format(uint32_t ip, uint16_t port, const uint8_t key[NX_NET_KEY_LEN],
                            char out[NX_NET_JOIN_CODE_MAX + 1]);

void nx_net_set_limit(nx_net *n, int limit);
int nx_net_limit(const nx_net *n);
unsigned nx_net_budget(const nx_net *n, int to);
unsigned nx_net_payload(nx_net *n, int to);
int nx_net_throttled(const nx_net *n);
int nx_net_host(nx_net *n, uint32_t bind_ip, uint16_t port, const char *name, const char *map,
                uint64_t now);
int nx_net_join(nx_net *n, uint32_t bind_ip, uint32_t host_ip, uint16_t host_port,
                const uint8_t key[NX_NET_KEY_LEN], const char *name, uint64_t now);
int nx_net_prepare(nx_net *n, uint32_t bind_ip, uint16_t port, const uint8_t key[NX_NET_KEY_LEN],
                   const uint8_t *nonce, uint64_t now);
int nx_net_send_small(nx_net *n, uint32_t ip, uint16_t port, const void *data, size_t len);
int nx_net_take_small(nx_net *n, nx_net_small *out);
void nx_net_steam(nx_net *n, const nx_steam *steam);
int nx_net_line_add(nx_net *n, const nx_net_line *line, uint64_t now, uint32_t *ip, uint16_t *port);
void nx_net_household(nx_net *n, const uint8_t nonce[16], uint32_t number, uint32_t before);
void nx_net_relay(nx_net *n, uint32_t ip, uint16_t port);
void nx_net_direct(nx_net *n, int on);
int nx_net_way(const nx_net *n, int peer);
uint32_t nx_net_stray(nx_net *n);
int nx_net_channels(nx_net *n, uint16_t *out, int room);
void nx_net_last(nx_net *n, uint32_t ip, uint16_t port, const void *data, size_t len);
int nx_net_marked(nx_net *n);
void nx_net_public(const nx_net *n, uint8_t out[NX_NET_PUBLIC_LEN]);
void nx_net_proof_set(nx_net *n, const uint8_t *proof);
void nx_net_signed_only(nx_net *n, int on);
int nx_net_session_key(const nx_net *n, uint8_t key[NX_NET_KEY_LEN]);
int nx_net_local_port(const nx_net *n);
int nx_net_lose(nx_net *n, unsigned quiet_ms);
uint64_t nx_net_quiet(nx_net *n);
void nx_net_leave(nx_net *n);
int nx_net_kick(nx_net *n, int peer);
int nx_net_dismiss(nx_net *n, int peer);
int nx_net_bans(const nx_net *n, nx_net_ban *out, int max);
int nx_net_remove_ban(nx_net *n, int index);

void nx_net_poll(nx_net *n, uint64_t now);
void nx_net_flush(nx_net *n);

nx_net_state nx_net_state_get(const nx_net *n);
int nx_net_is_host(const nx_net *n);
int nx_net_met(const nx_net *n, const uint8_t nonce[16]);
int nx_net_self(const nx_net *n);
int nx_net_peers(const nx_net *n, nx_net_peer *out, int max);
unsigned nx_net_members(const nx_net *n);
int nx_net_ping(const nx_net *n, int id);
int nx_net_shown_name(char out[NX_NET_PEER_NAME_MAX + 1], const uint8_t *account, const char *name);
void nx_net_stats_get(const nx_net *n, nx_net_stats *out);

int nx_net_send(nx_net *n, int mod, int to, int msg, const nx_net_value *vals, int nvals);
int nx_net_spare(nx_net *n, int mod, int to, unsigned percent);
int nx_net_map_change(nx_net *n, const char *map, uint64_t seed);

int nx_net_var_set(nx_net *n, int mod, const char *name, const nx_net_var *value);
int nx_net_var_get(const nx_net *n, int mod, const char *name, nx_net_var *out);
int nx_net_entity_add(nx_net *n, int mod, const char *kind, unsigned fields, int rate,
                      const nx_net_entity *state);
int nx_net_entity_update(nx_net *n, int netid, const nx_net_entity *state);
int nx_net_entity_remove(nx_net *n, int netid);

uint64_t nx_net_now_ms(void);
uint32_t nx_net_own_ip(void);
int nx_net_host_mods(const nx_net *n, nx_net_about *out, int max, int *total);
int nx_net_host_order(const nx_net *n, uint8_t out[NX_NET_MODS_MAX]);
int nx_net_host_version(const nx_net *n, uint16_t out[4]);
int nx_net_unproven(const nx_net *n);
int nx_net_random(void *buf, size_t len);

#ifdef __cplusplus
}
#endif

#endif
