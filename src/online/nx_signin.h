#ifndef NX_SIGNIN_H
#define NX_SIGNIN_H

#ifdef __cplusplus
extern "C" {
#endif

enum { NX_SIGN_TEXT = 128 };

typedef enum nx_sign_state { NX_SIGN_NONE, NX_SIGN_WAITING, NX_SIGN_CODE, NX_SIGN_FAILED, NX_SIGN_LATE } nx_sign_state;

int nx_sign_start(void);
int nx_sign_look(char text[NX_SIGN_TEXT]);
void nx_sign_stop(void);

#ifdef __cplusplus
}
#endif

#endif
