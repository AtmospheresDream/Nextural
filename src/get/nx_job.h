#ifndef NX_JOB_H
#define NX_JOB_H

#include "nx_fetch.h"
#include "nx_get.h"

#ifdef __cplusplus
extern "C" {
#endif

typedef enum nx_job_state {
    NX_JOB_IDLE,
    NX_JOB_LISTING,
    NX_JOB_LIST,
    NX_JOB_FETCHING,
    NX_JOB_CHECKING,
    NX_JOB_DONE,
    NX_JOB_FAILED,
    NX_JOB_STOPPING
} nx_job_state;

typedef struct nx_job_view {
    nx_job_state state;
    int listed, installing, busy;
    size_t looked, mod;
    int fetch;
    nx_get_error error;
    nx_get_state before;
    int waiting;
    const nx_get_mod *withdrawn;
    uint32_t done, total;
} nx_job_view;

int nx_job_ready(void);
const char *nx_job_test(void);
void nx_job_begin(const char *game, int modded);
void nx_job_end(void);
nx_job_view nx_job_look(void);
const nx_get_list *nx_job_list(void);
const nx_get_local *nx_job_local(size_t mod);
void nx_job_open(void);
void nx_job_install(size_t mod, unsigned flags);
void nx_job_stop(void);
void nx_job_seen(void);
int nx_job_added(void);

#ifdef __cplusplus
}
#endif

#endif
