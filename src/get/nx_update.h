#ifndef NX_UPDATE_H
#define NX_UPDATE_H

#include "nx_get.h"
#include "nx_update_start.h"

#ifdef __cplusplus
extern "C" {
#endif

typedef enum nx_update_state {
    NX_UPDATE_RESTING,
    NX_UPDATE_ASKING,
    NX_UPDATE_LOADING,
    NX_UPDATE_NEWEST,
    NX_UPDATE_OUT,
    NX_UPDATE_READY,
    NX_UPDATE_FAILED
} nx_update_state;

typedef struct nx_update_view {
    nx_update_choice choice;
    nx_update_state state;
    int betas, self, fresh, fetch, others_fetch, at, told, beta, finished, passed, stuck, foehn;
    nx_get_error error;
    nx_get_build version, back;
    char news[91], names[96], failed[NX_UPDATE_NAME_MAX + 1], failed_mod[49];
    int64_t made;
    uint32_t unpacked;
    size_t mods, asks;
} nx_update_view;

int nx_update_there(void);
nx_update_view nx_update_look(void);
int nx_update_asks(nx_update_view *offered);
int nx_update_choose(nx_update_choice choice, int betas);
void nx_update_now(int for_friend);
void nx_update_yes(nx_get_build version);
void nx_update_later(void);
void nx_update_pass(nx_get_build version);
void nx_update_back(void);
int nx_update_beta(nx_update_view *v);

int nx_again_can(void);
int nx_again_returning(void);
int nx_again(void);
int nx_again_box(const char *text);

#ifdef __cplusplus
}
#endif

#endif
