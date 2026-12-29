#ifndef NX_CALL_H
#define NX_CALL_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define NX_CALLS(X)                              \
    X(OPEN, "/api/meet/v2/open", 164, 0, 10)     \
    X(WAIT, "/api/meet/v2/wait", 68, 1216, 60)   \
    X(KNOCK, "/api/meet/v2/knock", 80, 65, 10)   \
    X(CLOSE, "/api/meet/v2/close", 48, 0, 5)     \
    X(RELAY, "/api/meet/v2/relay", 48, 512, 10)  \
    X(LINK, "/api/play/v1/link", 40, 42, 10)     \
    X(WHO, "/api/play/v1/who", 32, 42, 10)       \
    X(SIGN, "/api/play/v1/sign", 64, 110, 5)     \
    X(RECORD, "/api/play/v1/record", 72, 0, 10)  \
    X(END, "/api/play/v1/end", 32, 0, 10)

enum { NX_CALL_BODY_MAX = 164, NX_CALL_ANSWER_MAX = 1216, NX_CALL_NAMES = 4 };

typedef enum nx_call_kind {
    NX_CALL_NONE,
#define NX_CALL_ROW(name, path, body, answer, seconds) NX_CALL_##name,
    NX_CALLS(NX_CALL_ROW)
#undef NX_CALL_ROW
    NX_CALL_STUN_NAME,
    NX_CALL_TURN_NAME,
    NX_CALL_KINDS
} nx_call_kind;

typedef enum nx_call_lane { NX_LANE_SHORT, NX_LANE_WAIT, NX_LANE_ACCOUNT, NX_LANES } nx_call_lane;

enum { NX_CALL_RUNNING = 0, NX_CALL_NO_WAY = -1, NX_CALL_NO_TOOL = -2, NX_CALL_BAD = -3, NX_CALL_TOO_OLD = -4, NX_CALL_NO_FIT = -5 };

int nx_call_start(nx_call_lane lane, nx_call_kind kind, const void *body, size_t len);
int nx_call_look(nx_call_lane lane, uint8_t answer[NX_CALL_ANSWER_MAX], size_t *len);
void nx_call_stop(nx_call_lane lane);

#ifdef __cplusplus
}
#endif

#endif
