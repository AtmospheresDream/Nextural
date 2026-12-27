#ifndef NX_MOD_NUMBERS_H
#define NX_MOD_NUMBERS_H

#include "nx_state.h"

typedef struct {
    nx_gd_binding binding;
    void *address;
    char name[96];
    int available, reported;
} nx_gd_target;

void nx_numbers_bind(const nx_addr_table *table, const nx_gd_row *rows, nx_gd_target *targets, size_t n);
void nx_numbers_map(int (*evaluate)(size_t, double, double *), void (*limited)(size_t, double));
void nx_numbers_step(void);
void nx_numbers_load_end(int modded_slot);
void nx_numbers_shutdown(void);

#endif
