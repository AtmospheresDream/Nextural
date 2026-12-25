#include "nx_job.h"
#include "nx_get_keys.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#ifdef _WIN32
#include <windows.h>
#else
#include <pthread.h>
#endif

#define PUT(field, value) __atomic_store_n(&job.field, value, __ATOMIC_RELEASE)
#define TAKE(field) __atomic_load_n(&job.field, __ATOMIC_ACQUIRE)
enum { WAIT_MS = 100, END_MS = 2000, FRESH_SECONDS = 300 };

void nx_log(const char *fmt, ...) __attribute__((format(printf, 1, 2)));

static struct {
    nx_job_view view;
    int64_t opened;
    unsigned flags;
    int phase, listed, stop, checking, added;
    size_t looked;
    uint32_t done, total;
    int fetch, waiting;
    nx_get_error error;
    nx_get_local after;
    char game[4096];
} job;
static nx_get_list list;
static nx_get_local local[NX_GET_MODS_MAX];
static nx_get_mod wanted;

static nx_get_version nextural(void)
{
    char *at;
    nx_get_version v = {0};
    v.major = (uint16_t)strtoul(NX_VERSION, &at, 10);
    v.minor = (uint16_t)strtoul(at + (*at == '.'), &at, 10);
    v.patch = (uint16_t)strtoul(at + (*at == '.'), &at, 10);
    return v;
}

static uint8_t *load(uint32_t kind, const uint8_t *sha256, uint32_t limit, size_t *len)
{
    uint8_t *data = malloc((size_t)limit + 1);
    uint32_t at = 0;
    int ticket = 0, n = NX_FETCH_WAIT;
    if (!data) {
        job.error = NX_GET_MEMORY;
        return NULL;
    }
    ticket = nx_fetch_start(kind, sha256, limit);
    if (ticket < 0)
        n = ticket;
    while (n > 0 || n == NX_FETCH_WAIT) {
        if (TAKE(stop)) {
            job.error = NX_GET_STOPPED;
            break;
        }
        n = nx_fetch_read(ticket, data + at, limit + 1 - at, WAIT_MS);
        if (n > 0) {
            at += (uint32_t)n;
            PUT(done, at);
            if (at > limit)
                n = NX_FETCH_TOO_BIG;
        }
    }
    if (ticket > 0)
        nx_fetch_stop(ticket);
    if (n || job.error) {
        if (!job.error)
            job.fetch = n;
        free(data);
        return NULL;
    }
    *len = at;
    return data;
}

static nx_get_local look(const nx_get_mod *m)
{
    nx_get_local l = {NX_GET_UNREADABLE, {0, 0, 0}, 0, {0}};
    nx_get_error error = nx_get_look(&l, job.game, m);
    if (error) {
        nx_log("get mods: cannot look at mods/%s (%d)", m->id, error);
        l.state = NX_GET_UNREADABLE;
    }
    return l;
}

static int fetch_list(void)
{
    static const uint8_t keys[][32] = NX_GET_KEYS;
    size_t len;
    uint8_t *data = load(NX_FETCH_LIST, NULL, NX_GET_LIST_MAX, &len);
    if (!data)
        return 0;
    job.error = nx_get_list_read(&list, job.game, data, len, keys, NX_GET_KEY_COUNT, nextural(),
                                 (int64_t)time(NULL), NX_GET_SERIAL_MIN);
    free(data);
    if (job.error)
        return 0;
    PUT(listed, 1);
    return 1;
}

static void look_at_mods(void)
{
    for (size_t i = 0; i < list.count && !TAKE(stop); ++i) {
        local[i] = look(&list.mods[i]);
        PUT(looked, i + 1);
    }
}

static int step(void *ctx, uint32_t done, uint32_t total)
{
    (void)ctx;
    PUT(done, done);
    PUT(total, total);
    return TAKE(stop);
}

static void install(void)
{
    const nx_get_mod *m = &list.mods[job.view.mod];
    size_t len;
    uint8_t *data = load(NX_FETCH_ARCHIVE, m->sha256, m->size, &len);
    if (data) {
        PUT(done, 0);
        PUT(total, 0);
        PUT(phase, NX_JOB_CHECKING);
        job.error = nx_get_install(job.game, m, &local[job.view.mod], data, len, job.flags, step, NULL,
                                   &job.waiting);
        free(data);
        if (!job.error && job.view.before == NX_GET_ABSENT)
            PUT(added, 1);
    }
    job.after = look(m);
}

static void work(void)
{
    if (job.view.installing)
        install();
    else if (job.listed || fetch_list())
        look_at_mods();
}

#ifdef _WIN32
static HANDLE thread;

static __attribute__((force_align_arg_pointer)) DWORD WINAPI enter(LPVOID unused)
{
    (void)unused;
    work();
    return 0;
}

static int spawn(void)
{
    thread = CreateThread(NULL, 0, enter, NULL, 0, NULL);
    if (thread)
        SetThreadPriority(thread, THREAD_PRIORITY_BELOW_NORMAL);
    return thread != NULL;
}

static int joined(unsigned ms)
{
    if (WaitForSingleObject(thread, ms) != WAIT_OBJECT_0)
        return 0;
    CloseHandle(thread);
    return 1;
}
#else
static pthread_t thread;
static int left;

static void *enter(void *unused)
{
    (void)unused;
    work();
    __atomic_store_n(&left, 1, __ATOMIC_RELEASE);
    return NULL;
}

static int spawn(void)
{
    left = 0;
    return !pthread_create(&thread, NULL, enter, NULL);
}

static int joined(unsigned ms)
{
    return (ms || __atomic_load_n(&left, __ATOMIC_ACQUIRE)) && !pthread_join(thread, NULL);
}
#endif

int nx_job_ready(void) { return NX_GET_KEY_COUNT > 0; }

const char *nx_job_test(void)
{
#ifdef NX_GET_TEST
    return NX_GET_TEST_MARK;
#else
    return NULL;
#endif
}

static void start(int installing)
{
    nx_job_view *v = &job.view;
    v->installing = installing;
    v->state = installing ? NX_JOB_FETCHING : NX_JOB_LISTING;
    v->fetch = v->waiting = 0;
    v->withdrawn = NULL;
    v->error = NX_GET_OK;
    v->busy = 1;
    job.phase = v->state;
    job.stop = job.fetch = job.waiting = 0;
    job.error = NX_GET_OK;
    job.done = 0;
    job.total = installing ? list.mods[v->mod].size : 0;
    if (!installing)
        job.looked = v->mod = 0;
    if (!spawn()) {
        v->busy = 0;
        v->state = NX_JOB_FAILED;
        v->error = NX_GET_MEMORY;
    }
}

static void renew(void)
{
    job.opened = (int64_t)time(NULL);
    job.listed = 0;
    start(0);
}

static void look_for_wanted(void)
{
    nx_job_view *v = &job.view;
    while (v->mod < list.count && memcmp(list.mods[v->mod].sha256, wanted.sha256, sizeof wanted.sha256))
        ++v->mod;
    v->state = NX_JOB_FAILED;
    v->fetch = NX_FETCH_STATUS;
    if (v->mod == list.count)
        v->withdrawn = &wanted;
}

static void settle(void)
{
    nx_job_view *v = &job.view;
    int checking = job.checking;
    job.checking = 0;
    v->busy = 0;
    v->fetch = job.fetch;
    v->error = job.error;
    v->waiting = job.waiting;
    if (v->installing)
        local[v->mod] = job.after;
    v->state = v->fetch || v->error ? NX_JOB_FAILED : v->installing ? NX_JOB_DONE : NX_JOB_LIST;
    if (!v->installing && (v->error == NX_GET_STOPPED || (v->state == NX_JOB_LIST && job.looked < list.count)))
        v->state = NX_JOB_IDLE;
    if (v->state == NX_JOB_FAILED)
        nx_log("get mods: %s failed, transfer %d, check %d",
               v->installing ? list.mods[v->mod].id : "the list", v->fetch, v->error);
    else if (v->state == NX_JOB_DONE)
        nx_log("get mods: %s %u.%u.%u %s", list.mods[v->mod].id, list.mods[v->mod].version.major,
               list.mods[v->mod].version.minor, list.mods[v->mod].version.patch,
               v->waiting ? "goes in at the next start" : "is in place");
    if (v->installing && v->fetch == NX_FETCH_STATUS) {
        wanted = list.mods[v->mod];
        renew();
        job.checking = v->busy;
    } else if (checking && v->state == NX_JOB_LIST)
        look_for_wanted();
}

#if defined(NX_GET_TEST) && defined(_WIN32)
static void time_frame(const nx_job_view *v)
{
    static LARGE_INTEGER last, rate;
    static struct {
        long long count, sum, longest;
    } times[2];
    static int was;
    LARGE_INTEGER now;
    QueryPerformanceCounter(&now);
    QueryPerformanceFrequency(&rate);
    if (was && !v->busy) {
        for (int i = 1; i >= 0; --i)
            if (times[i].count)
                nx_log("get mods: %s the job %lld frames, on average %lld us, the longest %lld us",
                       i ? "beside" : "without", times[i].count, times[i].sum / times[i].count, times[i].longest);
        memset(times, 0, sizeof times);
    } else if (last.QuadPart) {
        long long us = (now.QuadPart - last.QuadPart) * 1000000 / rate.QuadPart;
        times[v->busy].longest = us > times[v->busy].longest ? us : times[v->busy].longest;
        times[v->busy].sum += us;
        ++times[v->busy].count;
    }
    was = v->busy;
    last = now;
}
#else
static void time_frame(const nx_job_view *v) { (void)v; }
#endif

nx_job_view nx_job_look(void)
{
    nx_job_view *v = &job.view;
    if (v->busy && joined(0))
        settle();
    time_frame(v);
    if (v->busy && v->state != NX_JOB_STOPPING)
        v->state = v->installing ? (nx_job_state)TAKE(phase) : TAKE(listed) ? NX_JOB_LIST : NX_JOB_LISTING;
    v->listed = v->state != NX_JOB_IDLE && TAKE(listed);
    v->looked = TAKE(looked);
    v->done = TAKE(done);
    v->total = TAKE(total);
    return *v;
}

const nx_get_list *nx_job_list(void) { return &list; }

const nx_get_local *nx_job_local(size_t mod) { return mod < TAKE(looked) ? &local[mod] : NULL; }

void nx_job_open(void)
{
    int64_t now = (int64_t)time(NULL);
    if (job.view.busy && !job.view.installing && !job.checking && joined(0))
        settle();
    if (job.view.busy)
        return;
    if (job.listed && now - job.opened < FRESH_SECONDS && now >= job.opened)
        start(0);
    else
        renew();
}

void nx_job_install(size_t mod, unsigned flags)
{
    if (job.view.busy || !job.view.listed || mod >= job.looked)
        return;
    job.view.mod = mod;
    job.view.before = local[mod].state;
    job.flags = flags;
    start(1);
}

void nx_job_stop(void)
{
    if (!job.view.busy)
        return;
    PUT(stop, 1);
    job.view.state = NX_JOB_STOPPING;
}

void nx_job_seen(void)
{
    if (!job.view.busy && (job.view.state == NX_JOB_DONE || job.view.state == NX_JOB_FAILED))
        job.view.state = job.listed ? NX_JOB_LIST : NX_JOB_IDLE;
}

int nx_job_added(void) { return TAKE(added); }

void nx_job_begin(const char *game, int modded)
{
    if (!NX_GET_KEY_COUNT)
        return;
    snprintf(job.game, sizeof job.game, "%s", game);
    if (nx_job_test())
        nx_log("get mods: %s, mods come from %s port %d", nx_job_test(), NX_GET_HOST, NX_GET_PORT);
    nx_get_begin(job.game, modded);
}

void nx_job_end(void)
{
    if (!NX_GET_KEY_COUNT)
        return;
    PUT(stop, 1);
    if (!job.view.busy || joined(END_MS))
        nx_get_end();
}
