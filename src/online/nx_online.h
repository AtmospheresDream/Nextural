#ifndef NX_ONLINE_H
#define NX_ONLINE_H

#include "nx_proof.h"
#include "nx_way.h"

#ifdef __cplusplus
extern "C" {
#endif

typedef enum nx_online_step {
    NX_ONLINE_OFF,
    NX_ONLINE_STARTING,
    NX_ONLINE_ADDRESS,
    NX_ONLINE_SERVICE,
    NX_ONLINE_WAITING,
    NX_ONLINE_KNOCKING,
    NX_ONLINE_OPENING,
    NX_ONLINE_JOINING,
    NX_ONLINE_JOINED,
    NX_ONLINE_LOST,
    NX_ONLINE_FAILED
} nx_online_step;

typedef enum nx_online_why {
    NX_WHY_NONE,
    NX_WHY_NO_ADDRESS,
    NX_WHY_NO_SERVICE,
    NX_WHY_NO_TOOL,
    NX_WHY_BUSY,
    NX_WHY_NO_GAME,
    NX_WHY_GAME_FULL,
    NX_WHY_HOST_AWAY,
    NX_WHY_ROUTERS,
    NX_WHY_OLD_CODE,
    NX_WHY_TOO_OLD,
    NX_WHY_NO_WAY,
    NX_WHY_USED_UP,
    NX_WHY_NOT_THROUGH,
    NX_WHY_OLD_HOST,
    NX_WHY_NO_FIT,
    NX_WHY_ASK_DIRECT
} nx_online_why;

typedef enum nx_online_lack { NX_LACK_NONE, NX_LACK_STEAM, NX_LACK_READY, NX_LACK_THEIRS, NX_LACK_SECOND } nx_online_lack;

typedef struct nx_online_view {
    nx_online_step step;
    nx_online_why why;
    nx_online_lack lack;
    int host, coming, missed, moved, unlinked, steam, way, direct, hidden_only, older, warm, warming, returns;
    char code[NX_CODE_LEN + 3];
} nx_online_view;

int nx_online_there(void);
void nx_online_warm(void);
int nx_online_host(int signed_only, int direct);
int nx_online_join(const char *text, int direct);
void nx_online_leave(void);
void nx_online_poll(uint64_t now);
void nx_online_look(nx_online_view *out);
const char *nx_online_line(void);
const char *nx_online_way_out(void);

int nx_online_ended(const char *reason);
void nx_online_alone(void);
void nx_online_end(unsigned wait_ms);

struct nx_net;
struct nx_net *nx_session_net(void);
int nx_session_open(const uint8_t key[16], uint16_t port, int signed_only, int direct);
void nx_session_mark(uint8_t mark[16]);
int nx_session_enter(nx_place host, const uint8_t key[16]);
void nx_session_reached(uint32_t ip);

#ifdef __cplusplus
}
#endif

#endif
