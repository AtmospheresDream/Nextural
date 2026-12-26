#ifndef NX_UPDATE_START_H
#define NX_UPDATE_START_H

#ifdef __cplusplus
extern "C" {
#endif

typedef enum nx_update_how { NX_UPDATE_QUIET, NX_UPDATE_ALONE, NX_UPDATE_MENU } nx_update_how;

void nx_update_start(const char *game, int self, nx_update_how how);
void nx_update_reached(int quiet);
void nx_update_end(void);
void nx_again_wait(void);

#ifdef __cplusplus
}
#endif

#endif
