#ifndef NX_JOB_H
#define NX_JOB_H

#include "nx_fetch.h"
#include "nx_get.h"

#include <stdio.h>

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

enum { NX_JOB_THE_LIST = -1, NX_JOB_NEXTURAL = -2 };

typedef enum nx_job_others {
    NX_JOB_NO_OTHERS,
    NX_JOB_OTHERS,
    NX_JOB_OTHERS_FAILED
} nx_job_others;

typedef struct nx_job_order {
    int load, itself, alone, self, kept;
    nx_get_build want;
    char failed[NX_UPDATE_NAME_MAX + 1];
} nx_job_order;

typedef struct nx_job_news {
    int fetch, others_fetch, at, whole, foehn, handed;
    nx_get_error error;
    nx_get_build ready;
    nx_get_nextural finished, beta;
    int64_t made, until;
    uint32_t unpacked;
    size_t out, waiting, asks;
    char names[96], failed_mod[49];
} nx_job_news;

typedef struct nx_job_view {
    nx_job_state state;
    int listed, installing, busy, updating, at, disk;
    nx_job_others others;
    size_t looked, mod;
    int fetch;
    nx_get_error error;
    nx_get_state before;
    nx_get_build own;
    int waiting;
    const nx_get_mod *withdrawn;
    uint32_t done, total;
} nx_job_view;

static inline int nx_job_any(nx_get_build b) { return b.version.major || b.version.minor || b.version.patch; }

static inline const char *nx_job_name(char out[NX_UPDATE_NAME_MAX + 1], nx_get_build b)
{
    int n = snprintf(out, NX_UPDATE_NAME_MAX + 1, "%u.%u.%u", b.version.major, b.version.minor, b.version.patch);
    if (b.beta)
        snprintf(out + n, (size_t)(NX_UPDATE_NAME_MAX + 1 - n), "-beta.%u", b.beta);
    return out;
}

nx_get_version nx_job_version(const char *text);
int nx_job_compare(nx_get_version a, nx_get_version b);
nx_get_build nx_job_base(const char *text);
nx_get_build nx_job_build(const char *text);
int nx_job_rank(nx_get_build a, nx_get_build b);
typedef nx_get_error (*nx_visit_work)(const char *game, const nx_get_source *source);
int nx_job_visit(nx_visit_work work);
uint8_t *nx_job_catalogue(size_t *len);
uint8_t *nx_job_archive(const nx_get_mod *mod, uint32_t before, uint32_t total);
int nx_job_cancelled(void);
int nx_job_ready(void);
const char *nx_job_test(void);
void nx_job_begin(const char *game, int modded);
void nx_job_end(void);
nx_job_view nx_job_look(void);
const nx_get_list *nx_job_list(void);
const nx_get_local *nx_job_local(size_t mod);
void nx_job_open(void);
void nx_job_disk(void);
const nx_get_file *nx_job_file(size_t mod);
void nx_job_install(size_t mod, unsigned flags);
void nx_job_stop(void);
void nx_job_seen(void);
unsigned nx_job_changes(void);
int nx_job_staged(const nx_get_mod **mods);
void nx_job_place(const char *game);
int nx_job_update(const nx_job_order *order);
void nx_job_manual(void);
size_t nx_get_local_needs(const char *game, const nx_get_mod *mod, nx_mod_dependency needs[16]);
const nx_job_news *nx_job_told(void);

#ifdef __cplusplus
}
#endif

#endif
