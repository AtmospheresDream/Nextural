#ifndef NX_NET_INT_H
#define NX_NET_INT_H

#include "net_decode.h"
#include "steam.h"

#define NXN_REL_WINDOW 64
#define NXN_OUT_RING 256
#define NXN_REPLAY 32
#define NXN_SENT_RING 256
#define NXN_TIMINGS 64
#define NXN_RELIABLE_ROOM (NX_NET_DGRAM_MAX + 128)
#define NXN_READ_US 4000
#define NXN_SHARE 64
#define NXN_STRANGER_READS 4
#define NXN_SMALL_BOX 32
#define NXN_SMALL_SEND 1024
#define NXN_OPENS_EACH_S 16
#define NXN_ASKED 8
#define NXN_RELAYS NX_NET_RELAY_SLOTS
#define NXN_FLOODED 64
#define NXN_LAST NXN_RELAYS
#define NXN_LINE_REST_MS 60000
#define NXN_LINE_LOOK_MS 1000
#define NXN_LINE_STRAY 65536u
#define NXN_LINE_FLOOD 4000000u
#define NXN_CLOSE_MS 100
#define NXN_TAKE_MOST 8192
#define NXN_RCVBUF 262144
#define NXN_PENDING_MAX NX_NET_PEERS_MAX
#define NXN_HELLO_SLOTS 256
#define NXN_AUTH_WAIT_MS 5000
#define NXN_TIMEOUT_MS 10000
#define NXN_PATIENCE_MS 45000
#define NXN_SILENCE_MS 20000
#define NXN_GONE_MS 3000
#define NXN_LOADS_MS 1000
#define NXN_PING_MS 1000
#define NXN_PINGS (NXN_TIMEOUT_MS / NXN_PING_MS + 1)
#define NXN_RETRY_MS 500
#define NXN_JOIN_WAIT_MS 55000
#define NXN_REFRESH_MS 8000
#define NXN_WELCOME_GAP_MS 200
#define NXN_TOLD 32
#define NXN_TOLD_BURST 4
#define NXN_TOLD_BANNED 2
#define NXN_TOLD_EACH_MS 5000
#define NXN_TOLD_EARLY_MS 30000
#define NXN_TOLD_SAME_MS 30000
#define NXN_TOLD_ONE_MS 60000
#define NXN_TOLD_BANNED_MS 600000
#define NXN_COOKIE_SLOT_MS 10000
#define NXN_RTO_MIN 100
#define NXN_RTT_INIT 100
#define NXN_RTT_CAP 5000
#define NXN_EXCESS_KICK_MS 3000
#define NXN_EXCESS_GAP_MS 1000
#define NXN_BAD_LIMIT 100
#define NXN_BAD_WINDOW_S 10
#define NXN_OUT_MOD_MSGS 60
#define NXN_OUT_MOD_BYTES 8192
#define NXN_HOST_WIDE_MSGS 240
#define NXN_HOST_WIDE_BYTES 73728
#define NXN_GUEST_WIDE_MSGS 120
#define NXN_GUEST_WIDE_BYTES 16384
#define NXN_IN_MSGS 256
#define NXN_IN_BYTES 32768
#define NXN_OUT_PEER_MSGS 160
#define NXN_OUT_PEER_BYTES 24576
#define NXN_HELLO_RATE 5
#define NXN_JOIN_BURST 8
#define NXN_JOIN_EACH_MS 2500
#define NXN_SPENT 64
#define NXN_REFUSED NX_NET_PEERS_MAX
#define NXN_BYES NX_NET_PEERS_MAX
#define NXN_BYE_REPEATS 5
#define NXN_BYE_GAP_MS 100
#define NXN_KEYFRAME_MS 1000
#define NXN_SNAP_INFLIGHT 48

#define NXN_Q_REL 1
#define NXN_Q_MODB 2
#define NXN_Q_FORCE 4
#define NXN_PEND_SPAWN 1
#define NXN_PEND_REMOVE 2

enum { NXN_OUT_FREE = 0, NXN_OUT_OPEN, NXN_OUT_QUEUED, NXN_OUT_SENT };

typedef struct nxn_win {
    uint16_t max;
    uint32_t bits;
    uint8_t any;
} nxn_win;

typedef struct nxn_bucket {
    uint64_t milli;
    uint64_t last;
    uint32_t rate;
} nxn_bucket;

typedef struct nxn_wr {
    uint8_t *p;
    size_t cap;
    size_t n;
    int bad;
} nxn_wr;

typedef struct nxn_sock {
    uintptr_t h;
    int open;
} nxn_sock;

typedef struct nxn_var {
    char name[NX_NET_NAME_MAX + 1];
    uint8_t dirty;
    nx_net_var v;
} nxn_var;

typedef struct nxn_ent {
    uint8_t used;
    uint8_t mod;
    uint8_t fields;
    uint8_t rate;
    uint8_t dirty;
    uint8_t pending;
    char kind[NX_NET_KIND_MAX + 1];
    nx_net_entity st;
    uint64_t last_sent;
} nxn_ent;

typedef struct nxn_out {
    uint8_t state;
    uint8_t epoch;
    uint16_t rseq;
    uint16_t len;
    uint64_t first_ms;
    uint64_t last_ms;
    uint8_t buf[NX_NET_PAYLOAD_MAX];
} nxn_out;

typedef struct nxn_held {
    uint8_t used;
    uint8_t epoch;
    uint16_t rseq;
    uint16_t len;
    uint8_t buf[NX_NET_PAYLOAD_MAX];
} nxn_held;

typedef struct nxn_sent {
    uint8_t valid;
    uint16_t seq;
    uint16_t rseq;
    uint64_t ms;
} nxn_sent;

typedef struct nxn_peer {
    uint8_t used;
    uint8_t linked;
    uint8_t confirmed;
    uint8_t kick_pending;
    uint8_t kick_reason;
    uint8_t kick_quiet;
    uint8_t existing_ban;
    uint8_t revoked;
    uint8_t ack_due;
    uint8_t over;
    uint8_t snap;
    uint8_t id;
    char name[NX_NET_PEER_NAME_MAX + 1];
    uint64_t steam_id;
    uint64_t auth_claim;
    uint32_t ip, household, before;
    uint16_t port;
    uint8_t nonce[16];
    uint8_t salt[16];
    uint8_t known;
    uint8_t account[NX_NET_ACCOUNT_LEN];
    int way;
    uint64_t person, was;
    nxn_seat seat;
    uint8_t shared[32];
    uint8_t tx_key[NX_NET_KEY_LEN];
    uint8_t rx_key[NX_NET_KEY_LEN];
    uint32_t tx_turn;
    uint32_t rx_turn;
    uint64_t last_rx;
    uint64_t last_ping;
    uint64_t pings[NXN_PINGS];
    uint64_t last_welcome;
    uint64_t over_start;
    uint64_t over_last;
    uint32_t srtt;
    nxn_win replay;
    nxn_win acked;
    uint16_t tx_seq;
    uint16_t rel_next;
    uint16_t rel_base;
    uint16_t rel_expect;
    uint64_t bad_times[NXN_BAD_LIMIT];
    unsigned bad_next, bad_count;
    nxn_bucket in_m, in_b, out_m, out_b;
    nxn_bucket wire;
    uint32_t base_rtt, delayed, waiting;
    uint64_t last_echo;
    uint32_t flight[NXN_TIMINGS], last_sample, lagging;
    nxn_bucket *mod_m;
    nxn_bucket *mod_b;
    int snap_mod;
    int snap_var;
    int snap_ent;
    uint16_t ulen;
    uint8_t ubuf[NX_NET_PAYLOAD_MAX];
    nxn_out out[NXN_OUT_RING];
    nxn_held held[NXN_REL_WINDOW];
    uint8_t rest_epoch;
    uint16_t rest_len;
    uint8_t rest[NX_NET_PAYLOAD_MAX];
    nxn_sent sent[NXN_SENT_RING];
} nxn_peer;

typedef void (*nxn_tap_fn)(void *user, uint32_t ip, uint16_t port, const uint8_t *buf, size_t len);
typedef int (*nxn_rand_fn)(void *user, void *buf, size_t len);

typedef struct nxn_hello {
    uint8_t used;
    uint32_t ip;
    uint64_t joins, offers, returns;
    nxn_bucket b;
} nxn_hello;

typedef struct nxn_bye {
    uint64_t at;
    uint32_t ip;
    uint16_t port;
    uint8_t len, left;
    uint8_t packet[NXN_HDR + 1 + NXN_TAG];
} nxn_bye;

typedef struct nxn_reservation {
    uint64_t until, place, steam;
    uint32_t ip;
    uint8_t nonce[16], account[NX_NET_ACCOUNT_LEN];
    char name[NX_NET_PEER_NAME_MAX + 1];
} nxn_reservation;

typedef struct nxn_pending {
    uint64_t steam_id;
    uint64_t start;
    uint32_t ip;
    uint16_t port, seq;
    char name[NX_NET_PEER_NAME_MAX + 1];
    int mismatch, wants_order, wants_visit;
    uint64_t place;
    int validation;
    uint8_t known;
    uint8_t account[NX_NET_ACCOUNT_LEN];
    nxn_seat seat;
    uint8_t shared[32];
} nxn_pending;

typedef struct nxn_ban {
    uint64_t steam_id;
    uint64_t time;
    uint32_t ip;
    char name[NX_NET_PEER_NAME_MAX + 1];
    uint8_t account[NX_NET_ACCOUNT_LEN];
} nxn_ban;

typedef struct nxn_worker nxn_worker;
typedef struct nxn_lock nxn_lock;

typedef struct nxn_mail {
    uint32_t ip;
    uint16_t port;
    uint16_t len;
    uint8_t buf[NX_NET_DGRAM_MAX];
} nxn_mail;

typedef struct nxn_box {
    nxn_mail mail[NXN_SHARE];
    int head;
    int count;
} nxn_box;

typedef struct nxn_place {
    uint32_t ip;
    uint16_t port;
} nxn_place;

typedef struct nxn_channel {
    uint16_t number;
    nxn_place server, line;
    uint32_t bytes, before;
    uint64_t heard;
} nxn_channel;

typedef struct nxn_line {
    nx_net_line is;
    uint32_t ip;
    uint16_t port;
    uint8_t used, turn;
    uint64_t born, last, looked, held;
} nxn_line;

typedef struct nxn_input {
    struct nxn_reader *reader;
    nxn_sock sock;
    nxn_worker *worker;
    nxn_place server;
    uint16_t slot;
    int stop;
} nxn_input;

typedef struct nxn_reader {
    nxn_worker *worker;
    nxn_input input[NXN_RELAYS];
    int stop;
    int strangers;
    uint32_t salt;
    struct {
        uint32_t ip;
        uint16_t port;
    } from[NX_NET_PEERS_MAX];
    nxn_box box[NX_NET_PEERS_MAX + 1];
    int left[NX_NET_PEERS_MAX + 1];
    int turn;
    uint8_t asked[256];
    uint64_t seen;
    uint64_t drop_size;
    uint64_t drop_source;
    uint64_t drop_rate;
    uint64_t drop_hello_rate;
    int way;
    uint8_t key[NX_NET_KEY_LEN];
    struct {
        uint32_t ip;
        uint16_t port;
    } server[NXN_ASKED];
    unsigned servers;
    nx_net_small small[NXN_SMALL_BOX];
    int small_head;
    int small_count;
    uint8_t opened[256];
    uint64_t opened_s;
    uint32_t opens;
    int direct;
    nxn_place relay[NXN_RELAYS];
    nxn_channel channel[NX_NET_LINES];
    uint32_t stray;
} nxn_reader;

typedef struct nxn_told {
    uint64_t due, same;
    uint32_t ip;
    uint8_t reason, banned;
    char name[NX_NET_PEER_NAME_MAX + 1];
} nxn_told;

struct nx_net {
    nx_net_callbacks cb;
    int nmods;
    nxn_mod *mods;
    uint8_t build[NX_NET_HASH_LEN];
    uint8_t modset[NX_NET_HASH_LEN];
    uint8_t schema[NX_NET_HASH_LEN];
    uint8_t order[NX_NET_MODS_MAX];
    int norder;
    uint8_t tags[2 * NX_NET_TAG_LEN];
    uint16_t version[4];
    uint8_t frozen;
    int max_peers;
    unsigned guests, speed, next_send;
    unsigned members, numbered;
    uint64_t review, sample_at, limited_until;
    nxn_bucket upload, replies;
    nx_net_state state;
    uint8_t is_host;
    uint8_t self_id;
    uint8_t in_poll;
    uint8_t leave_pending;
    nxn_lock *lock;
    uint8_t prepared;
    uint8_t direct;
    const nx_steam *via;
    nxn_line lines[NX_NET_LINES];
    struct {
        uint8_t nonce[16];
        uint32_t ip, before;
    } knocked[NX_NET_LINES];
    unsigned nknocked;
    uint64_t flooded[NXN_FLOODED];
    unsigned nflooded;
    uint64_t closing[NX_NET_LINES];
    unsigned nclosing;
    uint64_t closing_at;
    uint64_t polled;
    struct {
        nxn_place to;
        size_t len;
        uint8_t data[NXN_SMALL_SEND];
    } last[NXN_LAST];
    unsigned nlast;
    uint8_t signed_only;
    uint8_t proven;
    uint8_t proof[NX_NET_PROOF_LEN];
    uint8_t secret[32];
    uint8_t pub[NX_NET_PUBLIC_LEN];
    uint8_t host_pub[NX_NET_PUBLIC_LEN];
    uint8_t shared[32];
    uint8_t signature[64];
    uint32_t opens;
    uint64_t open_at;
    nxn_sock sock;
    uint8_t key[NX_NET_KEY_LEN];
    uint8_t cookie_key[32];
    uint32_t sid;
    uint8_t epoch;
    uint64_t seed;
    char map[NX_NET_MAP_MAX + 1];
    uint64_t now;
    nxn_peer *peers;
    uint32_t host_ip;
    uint16_t host_port;
    uint8_t phase;
    uint8_t nonce[16];
    uint8_t cookie[16];
    nxn_steam steam;
    nxn_callback callback;
    nxn_pending pending[NXN_PENDING_MAX];
    uint64_t ticket_owner;
    uint32_t ticket_handle;
    uint32_t ticket_len;
    uint8_t ticket[NXN_TICKET_MAX];
    uint64_t join_start;
    uint64_t join_tx;
    uint64_t challenged;
    char self_name[NX_NET_PEER_NAME_MAX + 1];
    nxn_reservation getting[NX_NET_PEERS_MAX - 1];
    nx_visit_mod offer[NX_VISIT_MAX];
    int offering, request;
    uint64_t return_place;
    uint8_t cancel[NXN_MIN + 24];
    size_t cancel_len;
    uint8_t rows[NX_NET_DETAIL_MAX], host_detail[NX_NET_DETAIL_MAX];
    size_t nrows, nhost_detail;
    int row_order, host_order;
    uint8_t host_code, unproven;
    nxn_told told[2][NXN_TOLD];
    uint64_t told_due[2];
    nxn_hello hello[NXN_HELLO_SLOTS];
    uint8_t spent[NXN_SPENT][16];
    unsigned nspent;
    uint8_t refused[NXN_REFUSED][16];
    unsigned nrefused;
    nxn_bye byes[NXN_BYES];
    unsigned nbyes;
    uint32_t hello_salt;
    uint32_t read_us;
    nxn_reader *reader;
    nxn_ban bans[NXN_BANS];
    int nbans;
    char *bans_path;
    uint8_t retained[NXN_BAN_FILE_MAX];
    size_t retained_size;
    int bans_readonly;
    int bans_file_present;
    uint8_t bans_file_hash[NX_SHA256_LEN];
    nxn_ent *ents;
    int ent_cursor, ent_high;
    unsigned rest_turn;
    nx_net_stats stats;
    nxn_tap_fn tap;
    void *tap_user;
    int tap_only;
    nxn_rand_fn rand_fn;
    void *rand_user;
    uint8_t rx[NX_NET_DGRAM_MAX + 1];
};

static inline uint8_t nxn_ip_slot(uint32_t salt, uint32_t ip)
{
    return (uint8_t)(((ip ^ salt) * 2654435761u) >> 24);
}

static inline void nxn_wbytes(nxn_wr *w, const void *src, size_t len)
{
    if (w->bad || w->cap - w->n < len) {
        w->bad = 1;
        return;
    }
    if (len)
        memcpy(w->p + w->n, src, len);
    w->n += len;
}

static inline void nxn_w8(nxn_wr *w, uint32_t v)
{
    uint8_t b = (uint8_t)v;
    nxn_wbytes(w, &b, 1);
}

static inline void nxn_w16(nxn_wr *w, uint32_t v)
{
    uint8_t b[2];
    b[0] = (uint8_t)v;
    b[1] = (uint8_t)(v >> 8);
    nxn_wbytes(w, b, 2);
}

static inline void nxn_w32(nxn_wr *w, uint32_t v)
{
    uint8_t b[4];
    b[0] = (uint8_t)v;
    b[1] = (uint8_t)(v >> 8);
    b[2] = (uint8_t)(v >> 16);
    b[3] = (uint8_t)(v >> 24);
    nxn_wbytes(w, b, 4);
}

static inline void nxn_w64(nxn_wr *w, uint64_t v)
{
    nxn_w32(w, (uint32_t)v);
    nxn_w32(w, (uint32_t)(v >> 32));
}

size_t nxn_build(const uint8_t key[NX_NET_KEY_LEN], const nxn_hdr *h, uint8_t *out);

int nxn_win_ok(const nxn_win *w, uint16_t s, uint16_t span);
int nxn_win_newer(const nxn_win *w, uint16_t s);
void nxn_win_mark(nxn_win *w, uint16_t s);

void nxn_bucket_init(nxn_bucket *b, uint32_t rate, uint64_t now);
int nxn_bucket_has(nxn_bucket *b, uint64_t amount, uint64_t now);
void nxn_bucket_take(nxn_bucket *b, uint64_t amount);

int nxn_encode_msg(const nxn_msg *m, const nx_net_value *vals, int nvals, uint8_t *out, size_t cap,
                   size_t *outlen);
void nxn_encode_var(nxn_wr *w, const nx_net_var *v);
int nxn_var_ok(const nx_net_var *v);

int nxn_sock_open(nxn_sock *s, uint32_t ip, uint16_t port);
void nxn_sock_close(nxn_sock *s);
int nxn_sock_send(nxn_sock *s, uint32_t ip, uint16_t port, const void *buf, size_t len);
long nxn_sock_recv(nxn_sock *s, uint32_t *ip, uint16_t *port, void *buf, size_t cap);
int nxn_sock_port(const nxn_sock *s);
uint64_t nxn_clock_us(void);

void nxn_nap(unsigned ms);

nxn_lock *nxn_lock_new(void);
void nxn_lock_free(nxn_lock *l);
void nxn_lock_take(nxn_lock *l);
void nxn_lock_drop(nxn_lock *l);

nxn_worker *nxn_worker_start(const nxn_sock *s, void (*run)(nxn_worker *, void *), void *arg);
void nxn_worker_stop(nxn_worker *w);
int nxn_worker_wait(nxn_worker *w);
void nxn_worker_lock(nxn_worker *w);
void nxn_worker_unlock(nxn_worker *w);

static inline int nxn_hidden(uint32_t ip) { return ip >> 28 == 15; }

nxn_reader *nxn_reader_start(const nxn_sock *s, int strangers, uint32_t salt, const uint8_t *way_key, int direct);
void nxn_reader_stop(nxn_reader *r);
void nxn_reader_from(nxn_reader *r, int slot, uint32_t ip, uint16_t port);
void nxn_reader_asks(nxn_reader *r, uint32_t ip, uint16_t port);
int nxn_reader_small(nxn_reader *r, nx_net_small *out);
int nxn_reader_open(nxn_reader *r, uint32_t ip, const uint8_t *data, size_t len);
void nxn_reader_mail(nxn_reader *r, uint32_t ip, uint16_t port, const uint8_t *data, size_t len);
int nxn_reader_has(nxn_reader *r, uint32_t ip, uint16_t port);
void nxn_reader_relay(nxn_reader *r, uint32_t ip, uint16_t port);
int nxn_relay_extra(nx_net *n, uint16_t slot, uint32_t ip, uint16_t port);
int nxn_relay_send(nx_net *n, uint32_t ip, uint16_t port, const void *data, size_t len);
int nxn_reader_relays(nxn_reader *r, uint32_t ip, uint16_t port);
void nxn_reader_channel(nxn_reader *r, int slot, const nxn_channel *c);
uint64_t nxn_reader_heard(nxn_reader *r, int slot);
uint32_t nxn_reader_unasked(nxn_reader *r, int slot);
uint32_t nxn_reader_stray(nxn_reader *r);
uint32_t nxn_reader_frame(nxn_reader *r, nx_net_stats *s);
int nxn_reader_next(nxn_reader *r, unsigned resting, uint8_t *buf, uint32_t *ip, uint16_t *port, size_t *len);

int nxn_line_send(nx_net *n, int box, uint32_t ip, uint16_t port, const uint8_t *data, size_t len);
int nxn_line_small(nx_net *n, nx_net_small *out);
uint64_t nxn_line_heard(nx_net *n, uint32_t ip, uint16_t port);
int nxn_line_about(nx_net *n, uint32_t ip, uint16_t port, uint64_t *person);
uint32_t nxn_household(nx_net *n, uint32_t ip, uint16_t port, const uint8_t nonce[16], uint32_t *before);
void nxn_line_flood(nx_net *n, const nxn_peer *p);
void nxn_line_let_go(nx_net *n, uint32_t ip, uint16_t port);
void nxn_lines_mail(nx_net *n);
void nxn_lines_frame(nx_net *n);
void nxn_lines_end(nx_net *n);
void nxn_lines_wait(nx_net *n);

uint64_t nxn_proven_id(const nxn_peer *p);
nxn_peer *nxn_peer_by_id(nx_net *n, int id);
int nxn_can_queue(nx_net *n, nxn_peer *p, int mod, size_t len, int flags);
int nxn_queue(nx_net *n, nxn_peer *p, int kind, int mod, int msg, const uint8_t *body, size_t len,
              int flags);
int nxn_queue_all(nx_net *n, int kind, int mod, int msg, const uint8_t *body, size_t len, int flags);
int nxn_rel_inflight(const nxn_peer *p);
void nxn_kick(nx_net *n, nxn_peer *p, int code);

void nxn_refresh_roster(nx_net *n);
void nxn_resize_upload(nx_net *n);
void nxn_review_upload(nx_net *n);
int nxn_wire_room(nx_net *n, nxn_peer *p, size_t bytes, unsigned reserve, int spend);
int nxn_reply_room(nx_net *n, size_t bytes);
void nxn_echo(nx_net *n, nxn_peer *p, uint32_t stamp);
void nxn_progress(nx_net *n, nxn_peer *p, uint16_t ack);

void nxn_sync_reset(nx_net *n, int vars);
void nxn_schema_compute(nx_net *n);
void nxn_prepare_rows(nx_net *n, const nx_net_about *about, int count);
size_t nxn_write_rows(const nx_net_about *about, int count, uint8_t out[NX_NET_DETAIL_MAX]);
void nxn_sync_flush(nx_net *n);
void nxn_sync_snapshot_begin(nx_net *n, nxn_peer *p);
int nxn_sync_record(nx_net *n, const nxn_record *rec, int epoch_current);

void nxn_bans_load(nx_net *n);
int nxn_banned(const nx_net *n, uint64_t steam_id, uint32_t ip, const uint8_t *account);
void nxn_number_name(char out[NX_NET_PEER_NAME_MAX + 1], const uint8_t *account, const char *name);
int nxn_like_number(const char *name);
void nxn_ban_peer(nx_net *n, const nxn_peer *p, const char *reason);

void nxn_set_tap(nx_net *n, nxn_tap_fn fn, void *user, int tap_only);
void nxn_set_rand(nx_net *n, nxn_rand_fn fn, void *user);
void nxn_receive(nx_net *n, uint32_t ip, uint16_t port, const uint8_t *buf, size_t len);

#endif
