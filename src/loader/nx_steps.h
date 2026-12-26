#ifndef NX_STEPS_H
#define NX_STEPS_H

#include "nx_modules.h"

void nx_steps_open(int route);
void nx_steps_awake(int playing);
int nx_steps_frame(void);
int nx_test_run_shot(void);
nx_fn nx_swap_import(const char *name, nx_fn with);

#endif
