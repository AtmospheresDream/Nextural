#ifndef NX_STEPS_H
#define NX_STEPS_H

#include "nx_modules.h"

#define NX_STEPS_ORDERS "mods/test_steps.txt"

void nx_steps_open(int route);
void nx_steps_hold(void);
void nx_steps_awake(int playing);
int nx_steps_frame(void);
int nx_steps_idle_hook(void);
int nx_steps_begun(void);
int nx_steps_stand(const float feet[3]);
void nx_steps_view(float view[2]);
void nx_steps_look(float yaw, float pitch);
int nx_steps_fill(float health);
int nx_test_run_shot(void);
nx_fn nx_swap_import(const char *name, nx_fn with);

enum { NX_STANDS = 1, NX_FACES_WALL = 2, NX_COVERED = 4, NX_OPEN_VIEW = 8 };
int nx_steps_dull(void);

#endif
