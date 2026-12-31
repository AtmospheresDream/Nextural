#ifndef MOD_VISIT_H
#define MOD_VISIT_H
#include "../get/nx_job.h"
#include "../net/nx_net.h"

typedef struct nx_visit_plan {
    nx_visit offer;
    nx_get_mod mods[NX_VISIT_MAX];
    int local[NX_VISIT_MAX], other[NX_VISIT_MAX], first[NX_VISIT_MAX];
    int missing, newer, unknown;
    uint32_t total, number;
    int64_t until;
} nx_visit_plan;

extern nx_visit_plan nx_trip;
const char *nx_game_folder(void);
int nx_visit_begin(const char *game, char *directory, size_t cap, int allowed);
const char *nx_visit_code(int *direct);
int nx_visit_restart(const char *code, int direct);
void nx_visit_cancel(void);
void nx_visit_host(nx_net *net);
int nx_visit_check(void);
int nx_visit_get(void);
uint64_t nx_visit_place(const char *code);
void nx_visit_hold(uint64_t place);
int nx_probe_open(void);
void nx_probe_poll(void);
void nx_probe_end(void);
#endif
