#ifndef NX_NET_DECODE_H
#define NX_NET_DECODE_H

#include "nx_net.h"
#include "nx_sha256.h"

#include <string.h>

#define NXN_MAGIC 0x545Au
#define NXN_VERSION 1
#define NXN_HANDSHAKE_VERSION 12
#define NXN_HELLO_NAMED 7
#define NXN_TICKET_MAX 730
#define NXN_OPEN_LEN 45
#define NXN_HDR 20
#define NXN_TAG 8
#define NXN_MIN 28
#define NXN_HELLO_MIN 512
#define NXN_REC_HDR 5

enum {
    NXN_T_HELLO = 1,
    NXN_T_CHALLENGE,
    NXN_T_JOIN,
    NXN_T_WELCOME,
    NXN_T_REJECT,
    NXN_T_DATA,
    NXN_T_ACK,
    NXN_T_PING,
    NXN_T_BYE,
    NXN_T_OPEN
};

enum { NXN_R_MSG = 0, NXN_R_SNAP, NXN_R_DELTA, NXN_R_VAR, NXN_R_RPC, NXN_R_SYS };
enum { NXN_SYS_MAP = 0, NXN_SYS_JOIN, NXN_SYS_LEAVE, NXN_SYS_PROOF };

enum {
    NXN_REJ_FULL = 1,
    NXN_REJ_BUILD,
    NXN_REJ_MODS,
    NXN_REJ_SCHEMA,
    NXN_REJ_VERSION,
    NXN_REJ_BANNED,
    NXN_REJ_BUSY,
    NXN_REJ_SIGNED,
    NXN_REJ_ORDER,
    NXN_REJ_VISIT,
    NXN_REJ_COUNT
};

enum {
    NXN_BYE_LEFT = 0,
    NXN_BYE_KICKED,
    NXN_BYE_TIMEOUT,
    NXN_BYE_FLOOD,
    NXN_BYE_BAD,
    NXN_BYE_HOST_LEFT,
    NXN_BYE_MAP,
    NXN_BYE_ELSEWHERE,
    NXN_BYE_COUNT
};

#define NXN_DELTA_REMOVED 0x80u

extern const char nxn_b32_alpha[33];

typedef struct nxn_hdr {
    uint8_t type;
    uint8_t flags;
    uint8_t epoch;
    uint32_t sid;
    uint16_t seq;
    uint16_t ack;
    uint32_t ack_bits;
    uint16_t len;
    const uint8_t *payload;
} nxn_hdr;

typedef struct nxn_rd {
    const uint8_t *p;
    size_t n;
    size_t i;
    int bad;
} nxn_rd;

typedef struct nxn_msg {
    char name[NX_NET_NAME_MAX + 1];
    uint8_t nfields;
    uint8_t reliable;
    uint8_t rpc;
    char fname[NX_NET_FIELDS_MAX][NX_NET_NAME_MAX + 1];
    nx_net_field pub[NX_NET_FIELDS_MAX];
} nxn_msg;

struct nxn_var;

typedef struct nxn_mod {
    char id[NX_NET_NAME_MAX + 1];
    uint8_t net;
    uint8_t nmsgs;
    uint8_t nvars;
    nxn_msg *msgs;
    struct nxn_var *vars;
} nxn_mod;

static inline int nxn_message_limit(const nxn_mod *mod)
{
    return NX_NET_NAMES_PER_MOD + (mod->net == NX_NET_WIDE);
}

typedef struct nxn_hello_p {
    uint8_t version;
    uint16_t build[4];
    const uint8_t *nonce;
    const uint8_t *name;
    size_t name_len;
} nxn_hello_p;

typedef struct nxn_challenge_p {
    const uint8_t *nonce;
    uint32_t sid;
    const uint8_t *cookie;
    uint64_t host_id;
    const uint8_t *pub;
} nxn_challenge_p;

typedef struct nxn_join_p {
    const uint8_t *cookie;
    const uint8_t *nonce;
    const uint8_t *pub;
    const uint8_t *name;
    size_t name_len;
    const uint8_t *build;
    const uint8_t *mods;
    const uint8_t *schema;
    const uint8_t *order;
    const uint8_t *clash;
    uint64_t steam_id;
    const uint8_t *ticket;
    size_t ticket_len;
    const uint8_t *proof;
    const uint8_t *signature;
} nxn_join_p;

typedef struct nxn_welcome_p {
    const uint8_t *nonce;
    const uint8_t *salt;
    uint8_t self;
    uint8_t count;
    uint8_t epoch;
    uint8_t ids[NX_NET_PEERS_MAX];
    char names[NX_NET_PEERS_MAX][NX_NET_PEER_NAME_MAX + 1];
    char map[NX_NET_MAP_MAX + 1];
    uint64_t seed;
} nxn_welcome_p;

typedef struct nxn_reject_p {
    const uint8_t *nonce;
    uint8_t code;
    const uint8_t *detail;
    size_t detail_len;
} nxn_reject_p;

typedef struct nxn_data_p {
    int reliable;
    uint16_t rseq;
    const uint8_t *body;
    size_t len;
    int records;
} nxn_data_p;

typedef struct nxn_record {
    uint8_t kind;
    uint8_t mod;
    uint8_t msg;
    uint16_t len;
    const uint8_t *body;
} nxn_record;

typedef struct nxn_snap_p {
    uint16_t id;
    uint8_t fields;
    char kind[NX_NET_KIND_MAX + 1];
    nx_net_entity st;
} nxn_snap_p;

typedef struct nxn_delta_p {
    uint16_t id;
    uint8_t mask;
    int removed;
    nx_net_entity st;
} nxn_delta_p;

typedef struct nxn_var_p {
    char name[NX_NET_NAME_MAX + 1];
    size_t name_len;
    nx_net_var v;
} nxn_var_p;

typedef struct nxn_seat {
    uint8_t nonce[16];
    uint8_t pub[NX_NET_PUBLIC_LEN];
    uint8_t cookie[16];
    uint8_t proof[NX_NET_PROOF_LEN];
    uint8_t signature[64];
} nxn_seat;

typedef struct nxn_sys_p {
    int sub;
    uint8_t epoch;
    uint8_t id;
    uint8_t code;
    uint64_t seed;
    char map[NX_NET_MAP_MAX + 1];
    char name[NX_NET_PEER_NAME_MAX + 1];
    const nxn_seat *seat;
} nxn_sys_p;

typedef struct nxn_open_p {
    uint8_t nonce[16];
    uint8_t heard;
} nxn_open_p;

static inline int nxn_fin(double d)
{
    return (d - d) == 0.0;
}

static inline int nxn_finf(float f)
{
    return (f - f) == 0.0f;
}

static inline void nxn_rd_init(nxn_rd *r, const uint8_t *p, size_t n)
{
    r->p = p;
    r->n = n;
    r->i = 0;
    r->bad = 0;
}

static inline uint8_t nxn_r8(nxn_rd *r)
{
    if (r->n - r->i < 1) {
        r->bad = 1;
        return 0;
    }
    return r->p[r->i++];
}

static inline uint16_t nxn_r16(nxn_rd *r)
{
    uint16_t v;
    if (r->n - r->i < 2) {
        r->bad = 1;
        return 0;
    }
    v = (uint16_t)(r->p[r->i] | (r->p[r->i + 1] << 8));
    r->i += 2;
    return v;
}

static inline uint32_t nxn_r32(nxn_rd *r)
{
    uint32_t v;
    if (r->n - r->i < 4) {
        r->bad = 1;
        return 0;
    }
    v = (uint32_t)r->p[r->i] | ((uint32_t)r->p[r->i + 1] << 8) | ((uint32_t)r->p[r->i + 2] << 16) |
        ((uint32_t)r->p[r->i + 3] << 24);
    r->i += 4;
    return v;
}

static inline uint64_t nxn_r64(nxn_rd *r)
{
    uint64_t lo = nxn_r32(r);
    uint64_t hi = nxn_r32(r);
    return lo | (hi << 32);
}

static inline const uint8_t *nxn_rbytes(nxn_rd *r, size_t len)
{
    const uint8_t *p;
    if (r->n - r->i < len) {
        r->bad = 1;
        return NULL;
    }
    p = r->p + r->i;
    r->i += len;
    return p;
}

void nxn_tag(const uint8_t key[NX_NET_KEY_LEN], const uint8_t *buf, size_t len, uint8_t out[NXN_TAG]);
int nxn_parse(const uint8_t key[NX_NET_KEY_LEN], const uint8_t *buf, size_t len, nxn_hdr *h);

int nxn_dec_open(const uint8_t key[NX_NET_KEY_LEN], const uint8_t *buf, size_t len, nxn_open_p *out);
int nxn_dec_hello(const nxn_hdr *h, size_t dgram_len, nxn_hello_p *out);
int nxn_dec_challenge(const nxn_hdr *h, nxn_challenge_p *out);
int nxn_dec_join(const nxn_hdr *h, nxn_join_p *out);
int nxn_dec_welcome(const nxn_hdr *h, nxn_welcome_p *out);
int nxn_dec_reject(const nxn_hdr *h, nxn_reject_p *out);
int nxn_dec_ctl(const nxn_hdr *h, int *has_value, uint32_t *value);
int nxn_dec_data(const nxn_mod *mods, int nmods, int at_host, const nxn_hdr *h, nxn_data_p *out);
int nxn_record_ok(const nxn_mod *mods, int nmods, int at_host, const nxn_record *rec);
int nxn_next_record(nxn_rd *r, nxn_record *rec);

int nxn_decode_msg(const nxn_msg *m, const uint8_t *buf, size_t len, nx_net_value *vals);
int nxn_decode_var(nxn_rd *r, nx_net_var *v);
int nxn_dec_var(const uint8_t *body, size_t len, nxn_var_p *out);
int nxn_dec_snap(const uint8_t *body, size_t len, nxn_snap_p *out);
int nxn_dec_delta(const uint8_t *body, size_t len, nxn_delta_p *out);
int nxn_dec_sys(int sub, const uint8_t *body, size_t len, nxn_sys_p *out);

int nxo_public(const uint8_t seed[32], uint8_t out[NX_NET_PUBLIC_LEN]);
int nxo_shared(const uint8_t seed[32], const uint8_t other[NX_NET_PUBLIC_LEN], uint8_t out[32]);
int nxo_sign(const uint8_t seed[32], const uint8_t *message, size_t len, uint8_t signature[64]);
int nxo_signed(const uint8_t *message, size_t len, const uint8_t signature[64], const uint8_t (*keys)[32], size_t count);

int nxn_utf8_ok(const uint8_t *s, size_t len);
int nxn_ident_ok(const char *s, size_t len, int fieldname);
int nxn_kind_ok(const char *s, size_t len);
int nxn_map_ok(const char *s, size_t len);
void nxn_sanitize_name(const uint8_t *in, size_t len, char out[NX_NET_PEER_NAME_MAX + 1]);

#endif
