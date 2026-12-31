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
    int phase, listed, stop, checking, at, ended, manual, others;
    unsigned changes;
    size_t looked;
    uint32_t before, done, total;
    int fetch, waiting;
    nx_get_error error;
    nx_get_local after;
    nx_get_build own;
    char game[4096];
} job;
static const uint8_t keys[][32] = NX_GET_KEYS;
static nx_visit_work visit_work;
static nx_get_list list;
static nx_get_file files[NX_GET_MODS_MAX];
static nx_get_local local[NX_GET_MODS_MAX];
static nx_get_mod wanted, staged[NX_GET_MODS_MAX];
static size_t nstaged;
static nx_job_order order;
static nx_job_news news;
static nx_get_build put_in;
static struct {
    int tried, in;
    nx_get_local local;
    size_t needs_count;
    nx_mod_dependency needs[16];
} later[NX_GET_MODS_MAX];

nx_get_version nx_job_version(const char *s)
{
    char *at;
    nx_get_version v = {0};
    v.major = (uint16_t)strtoul(s, &at, 10);
    v.minor = (uint16_t)strtoul(at + (*at == '.'), &at, 10);
    v.patch = (uint16_t)strtoul(at + (*at == '.'), &at, 10);
    return v;
}

int nx_job_compare(nx_get_version a, nx_get_version b)
{
    return a.major != b.major ? a.major - b.major : a.minor != b.minor ? a.minor - b.minor : a.patch - b.patch;
}

nx_get_build nx_job_base(const char *text)
{
    nx_get_build b = {nx_job_version(text), 0};
    const char *beta = strstr(text, "-beta.");
    if (beta)
        b.beta = (uint16_t)strtoul(beta + 6, NULL, 10);
    return b;
}

nx_get_build nx_job_build(const char *text)
{
    nx_get_build b = nx_job_base(text);
    char again[NX_UPDATE_NAME_MAX + 1];
    return strcmp(nx_job_name(again, b), text) ? (nx_get_build){0} : b;
}

int nx_job_rank(nx_get_build a, nx_get_build b)
{
    int more = nx_job_compare(a.version, b.version);
    return more ? more : (a.beta ? a.beta : 65536) - (b.beta ? b.beta : 65536);
}

static uint8_t *load(uint32_t kind, const uint8_t *sha256, uint32_t limit, size_t *len)
{
    if (kind == NX_FETCH_ARCHIVE && job.view.updating && order.itself && TAKE(manual)) {
        job.error = NX_GET_STOPPED;
        return NULL;
    }
    if (kind == NX_FETCH_ARCHIVE && (int64_t)time(NULL) >= list.until) {
        job.error = NX_GET_STALE;
        return NULL;
    }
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
            PUT(done, job.before + at);
            if (at > limit)
                n = NX_FETCH_TOO_BIG;
        }
    }
    if (ticket > 0)
        nx_fetch_stop(ticket);
    if (!n && kind == NX_FETCH_ARCHIVE && (int64_t)time(NULL) >= list.until)
        job.error = NX_GET_STALE;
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
    nx_get_local l = {.state = NX_GET_UNREADABLE};
    nx_get_error error = nx_get_look(&l, job.game, m);
    if (error) {
        nx_log("get mods: cannot look at mods/%s (%d)", m->id, error);
        l.state = NX_GET_UNREADABLE;
    }
    if (job.view.disk && l.state == NX_GET_OTHER_MAKER && nx_job_compare(l.version, m->version) > 0)
        l.state = NX_GET_NEWER;
    return l;
}

static uint8_t *kept_list(size_t *len)
{
    uint8_t *data = malloc(NX_GET_LIST_MAX);
    *len = data ? nx_update_kept(job.game, data, NX_GET_LIST_MAX) : 0;
    if (*len)
        return data;
    free(data);
    job.error = NX_GET_DISK;
    return NULL;
}

static void fetch_others(const uint8_t *owner, size_t owner_len)
{
    size_t len;
    uint8_t *data = load(NX_FETCH_OPEN, NULL, NX_GET_OPEN_LIST_MAX, &len);
    if (data)
        job.error = nx_get_open_read(&list, job.game, owner, owner_len, data, len, keys, NX_GET_KEY_COUNT,
                                     nx_job_base(NX_VERSION), (int64_t)time(NULL));
    free(data);
    if (job.error == NX_GET_STOPPED)
        return;
    PUT(others, job.fetch || job.error ? NX_JOB_OTHERS_FAILED : NX_JOB_OTHERS);
    if (job.others == NX_JOB_OTHERS_FAILED) {
        if (job.view.updating)
            news.others_fetch = job.fetch ? job.fetch : NX_FETCH_STATUS;
        nx_log("get mods: the open list failed, transfer %d, check %d", job.fetch, job.error);
    }
    job.fetch = 0;
    job.error = NX_GET_OK;
}

static uint8_t *fetch_list(size_t *len, int kept, int others)
{
    uint8_t *data = kept ? kept_list(len) : load(NX_FETCH_LIST, NULL, NX_GET_LIST_MAX, len);
    if (!data)
        return NULL;
    job.error = nx_get_list_read(&list, job.game, data, *len, keys, NX_GET_KEY_COUNT, nx_job_base(NX_VERSION),
                                 (int64_t)time(NULL), NX_GET_SERIAL_MIN);
    if (job.error) {
        free(data);
        return NULL;
    }
    if (!kept && nx_update_keep(job.game, data, *len))
        nx_log("updates: could not write nextural/list.txt");
    PUT(others, NX_JOB_NO_OTHERS);
    if (others && !kept && list.sites)
        fetch_others(data, *len);
    if (job.error) {
        free(data);
        return NULL;
    }
    PUT(listed, 1);
    return data;
}

static void remember(const nx_get_mod *m)
{
    size_t i = 0;
    while (i < nstaged && strcmp(staged[i].id, m->id))
        ++i;
    if (i < NX_GET_MODS_MAX) {
        staged[i] = *m;
        if (i == nstaged)
            ++nstaged;
    }
}

int nx_job_staged(const nx_get_mod **mods)
{
    if (job.view.busy)
        return -1;
    *mods = staged;
    for (size_t i = 0; i < nstaged; ++i)
        if (look(&staged[i]).state != NX_GET_WAITING)
            return -1;
    return (int)nstaged;
}

static void look_at_mods(void)
{
    for (size_t i = 0; i < list.count && !TAKE(stop); ++i) {
        if (job.view.disk && (files[i].error || files[i].duplicate))
            local[i] = (nx_get_local){.state = NX_GET_UNREADABLE};
        else
            local[i] = look(&list.mods[i]);
        if (local[i].state == NX_GET_WAITING)
            remember(&list.mods[i]);
        PUT(looked, i + 1);
    }
}

static int step(void *ctx, uint32_t done, uint32_t total)
{
    PUT(done, done);
    PUT(total, total);
    if (TAKE(stop))
        return 1;
    if (!ctx)
        return 0;
    int *expired = ctx;
    *expired = (int64_t)time(NULL) >= list.until;
    return *expired;
}

static nx_get_source disk_source(void)
{
    return (nx_get_source){keys, NX_GET_KEY_COUNT, (int64_t)time(NULL), NX_GET_SERIAL_MIN, nx_job_base(NX_VERSION)};
}

static int fetch_mod(size_t i, unsigned flags)
{
    const nx_get_mod *m = &list.mods[i];
    int expired = 0;
    if (job.view.disk) {
        nx_get_source source = disk_source();
        job.error = nx_get_disk_install(job.game, &source, &files[i], m, &local[i], flags, step, &expired, &job.waiting);
    } else {
        size_t len;
        uint8_t *data = load(NX_FETCH_ARCHIVE, m->sha256, m->size, &len);
        if (!data)
            return 0;
        PUT(done, 0);
        PUT(total, 0);
        PUT(phase, NX_JOB_CHECKING);
        job.error = nx_get_install(job.game, m, &local[i], data, len, flags, step, &expired, &job.waiting);
        free(data);
    }
    if (expired && job.error == NX_GET_STOPPED)
        job.error = NX_GET_STALE;
    if (!job.error) {
        if (job.waiting)
            remember(m);
        PUT(changes, TAKE(changes) + 1);
    }
    return !job.error;
}

static void install(void)
{
    fetch_mod(job.view.mod, job.flags);
    job.after = look(&list.mods[job.view.mod]);
}

static void next_part(int at, uint32_t size)
{
    job.before = 0;
    PUT(done, 0);
    PUT(total, size);
    PUT(phase, NX_JOB_FETCHING);
    PUT(at, at);
}

static int goes_on(int part, const char *what)
{
    int fetch = job.fetch;
    nx_get_error error = job.error;
    job.fetch = 0;
    job.error = NX_GET_OK;
    if (error == NX_GET_STOPPED || TAKE(stop)) {
        news.whole = 0;
        return 0;
    }
    if (fetch || error) {
        nx_log("updates: %s failed, transfer %d, check %d", what, fetch, error);
        if (!news.fetch && !news.error) {
            news.fetch = fetch;
            news.error = error;
            news.at = part;
            if (part >= 0) {
                memcpy(news.failed_mod, list.mods[part].title, sizeof news.failed_mod);
                news.unpacked = list.mods[part].unpacked;
            }
        }
    } else
        nx_log("updates: %s is loaded", what);
    return !fetch || fetch == NX_FETCH_STATUS || fetch == NX_FETCH_TOO_BIG;
}

static const nx_get_nextural *chosen(nx_get_build now)
{
    const nx_get_nextural *all[] = {&list.nextural, &list.beta};
    int itself = order.itself && (!order.self || nx_job_rank(all[0]->version, now) > 0);
    if (nx_job_any(order.want)) {
        for (int i = 0; i < 2; ++i)
            if (!nx_job_rank(all[i]->version, order.want) &&
                (nx_job_rank(order.want, now) >= 0 || (!i && now.beta)))
                return all[i];
        return NULL;
    }
    if (order.load && !order.itself)
        return NULL;
    for (int i = 0; !itself && i < 2; ++i)
        if (!nx_job_rank(all[i]->version, now))
            return all[i];
    return itself ? all[0] : NULL;
}

static int foehn_is_due(const nx_get_nextural *own, const uint8_t *data, size_t len, int want, nx_get_build *from)
{
    int more;
    nx_get_build foehn;
    uint16_t is[4];
    if (!own->foehn.size || !nx_fetch_foehn(is))
        return 0;
    foehn = (nx_get_build){{is[0], is[1], is[2]}, is[3]};
    more = nx_job_rank(own->version, foehn);
    if (more < 0)
        *from = foehn;
    return more && (want || (more > 0 && !nx_update_handed(job.game, own, data, len)));
}

static int update_foehn(const nx_get_nextural *own, const uint8_t *data, size_t len, nx_get_build from)
{
    char name[NX_UPDATE_NAME_MAX + 1], what[48];
    size_t n;
    uint8_t *file = load(NX_FETCH_ARCHIVE, own->foehn.sha256, own->foehn.size, &n);
    if (file) {
        job.error = nx_update_hand(job.game, own, data, len, file, n, from);
        news.handed = !job.error;
    }
    free(file);
    job.before = own->foehn.size;
    snprintf(what, sizeof what, "Foehn %s", nx_job_name(name, own->version));
    return goes_on(NX_JOB_NEXTURAL, what);
}

static int loader_is_due(const nx_get_nextural *own)
{
    char name[NX_UPDATE_NAME_MAX + 1];
    nx_job_name(name, own->version);
    return order.self && strcmp(name, NX_VERSION) && (nx_job_any(order.want) || strcmp(name, order.failed));
}

static int update_loader(const nx_get_nextural *own)
{
    char name[NX_UPDATE_NAME_MAX + 1], what[48];
    size_t n;
    uint8_t *file = load(NX_FETCH_ARCHIVE, own->loader.sha256, own->loader.size, &n);
    if (file)
        job.error = nx_update_put(job.game, NX_VERSION, own, file, n);
    free(file);
    if (!job.error && !job.fetch)
        put_in = own->version;
    snprintf(what, sizeof what, "Nextural %s", nx_job_name(name, own->version));
    return goes_on(NX_JOB_NEXTURAL, what);
}

static int update_nextural(const uint8_t *data, size_t len)
{
    nx_get_build now = nx_job_build(NX_VERSION), from = {0};
    const nx_get_nextural *own = chosen(now);
    int foehn, loader, missing;
    if (!own) {
        order.load &= !nx_job_any(order.want);
        return 1;
    }
    job.own = own->version;
    int current = !nx_job_rank(own->version, now);
    foehn = foehn_is_due(own, data, len, !current && nx_job_any(order.want), &from);
    if (!order.load) {
        news.foehn = foehn && current;
        return 1;
    }
    loader = loader_is_due(own);
    missing = loader && nx_job_rank(own->version, put_in);
    if (foehn || missing)
        next_part(NX_JOB_NEXTURAL, (foehn ? own->foehn.size : 0) + (missing ? own->loader.size : 0));
    if (foehn && !update_foehn(own, data, len, from))
        return 0;
    if (news.fetch || news.error)
        return 1;
    if (foehn && !order.itself && current)
        news.ready = now;
    if (missing && !update_loader(own))
        return 0;
    if (loader && !nx_job_rank(own->version, put_in))
        news.ready = put_in;
    return 1;
}

static int needs_met(const nx_get_mod *m)
{
    for (size_t i = 0; i < m->needs_count; ++i) {
        const nx_mod_dependency *need = &m->needs[i];
        size_t j = 0;
        int more;
        while (j < list.count && strcmp(list.mods[j].id, need->id))
            ++j;
        if (j == list.count || local[j].state == NX_GET_ABSENT || local[j].state >= NX_GET_UNREADABLE)
            return 0;
        more = nx_job_compare(later[j].in ? list.mods[j].version : local[j].version, need->version);
        if (need->compare != NX_MOD_ANY && (more < 0 || (more && need->compare == NX_MOD_EQUAL)))
            return 0;
    }
    return 1;
}

static int needed_as_is(size_t i)
{
    for (size_t j = 0; j < list.count; ++j) {
        const nx_get_mod *m = &list.mods[j];
        if (j == i)
            continue;
        int offered = later[j].in || local[j].state == NX_GET_SAME ||
                      (local[j].state == NX_GET_WAITING && !nx_job_compare(local[j].version, m->version));
        size_t count = offered ? m->needs_count : later[j].needs_count;
        const nx_mod_dependency *needs = offered ? m->needs : later[j].needs;
        for (size_t k = 0; k < count; ++k) {
            const nx_mod_dependency *need = &needs[k];
            if (need->compare == NX_MOD_EQUAL && !strcmp(need->id, list.mods[i].id) &&
                !nx_job_compare(need->version, local[i].version))
                return 1;
        }
    }
    return 0;
}

static int is_out(size_t i)
{
    return local[i].state == NX_GET_UPDATE && list.mods[i].fits && !list.stale && !later[i].in;
}

static int update_mods(void)
{
    char what[64];
    for (size_t i = 0; i < list.count && !TAKE(stop); ++i)
        if (local[i].state != NX_GET_ABSENT && local[i].state != NX_GET_SAME)
            later[i].needs_count = nx_get_local_needs(job.game, &list.mods[i], later[i].needs);
    for (size_t i = 0; i < list.own; ++i) {
        const nx_get_mod *m = &list.mods[i];
        if (!is_out(i) || later[i].tried || local[i].saves_lost || !needs_met(m) || needed_as_is(i))
            continue;
        if (!order.load) {
            size_t n = strlen(news.names);
            later[i].in = 1;
            snprintf(news.names + n, sizeof news.names - n, "%s%s", news.out++ ? ", " : "", m->title);
            i = (size_t)-1;
            continue;
        }
        later[i].tried = 1;
        next_part((int)i, m->size);
        later[i].in = fetch_mod(i, NX_GET_LOADED);
        later[i].local = look(m);
        snprintf(what, sizeof what, "%s %u.%u.%u", m->id, m->version.major, m->version.minor, m->version.patch);
        if (!goes_on((int)i, what))
            return 0;
        i = (size_t)-1;
    }
    return 1;
}

static void update(void)
{
    size_t len;
    uint8_t *data = fetch_list(&len, order.kept, !order.alone && nx_get_open_used(job.game));
    if (!data && order.kept)
        return;
    if (!data) {
        news.fetch = job.fetch;
        news.error = job.error;
        news.at = NX_JOB_THE_LIST;
        return;
    }
    news.whole = 1;
    news.at = NX_JOB_THE_LIST;
    news.made = list.made;
    news.until = list.until;
    news.finished = list.nextural;
    news.beta = list.beta;
    if (order.itself && TAKE(manual))
        order.load = 0;
    if (list.stale)
        news.error = NX_GET_STALE;
    else if (!update_nextural(data, len))
        news.whole = 0;
    free(data);
    if (order.alone || !news.whole)
        return;
    look_at_mods();
    if (TAKE(stop) || !update_mods())
        news.whole = 0;
    if (TAKE(stop))
        return;
    PUT(at, NX_JOB_THE_LIST);
    for (size_t i = 0; i < list.count; ++i) {
        news.waiting += (order.load && later[i].in) || local[i].state == NX_GET_WAITING;
        news.asks += is_out(i) && !later[i].tried;
    }
}

uint8_t *nx_job_catalogue(size_t *len)
{
    uint8_t *data = fetch_list(len, 0, 1);
    PUT(listed, 0);
    return data;
}

uint8_t *nx_job_archive(const nx_get_mod *mod, uint32_t before, uint32_t total)
{
    size_t len;
    PUT(total, total);
    job.before = before;
    uint8_t *bytes = load(NX_FETCH_ARCHIVE, mod->sha256, mod->size, &len);
    if (bytes && len != mod->size) {
        free(bytes);
        job.error = NX_GET_SIZE;
        return NULL;
    }
    return bytes;
}

int nx_job_cancelled(void) { return TAKE(stop); }

static void work(void)
{
    size_t len;
    uint8_t *data = NULL;
    if (visit_work) {
        nx_get_source source = disk_source();
        nx_get_error error = visit_work(job.game, &source);
        if (!job.error && !job.fetch)
            job.error = error;
    } else if (job.view.updating)
        update();
    else if (job.view.installing)
        install();
    else if (job.view.disk) {
        nx_get_source source = disk_source();
        job.error = nx_get_disk_read(&list, files, job.game, &source, step, NULL);
        if (!job.error) {
            PUT(listed, 1);
            look_at_mods();
        }
    } else if (job.listed || (data = fetch_list(&len, 0, 1)) != NULL)
        look_at_mods();
    free(data);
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
    v->state = !installing ? NX_JOB_LISTING : v->disk ? NX_JOB_CHECKING : NX_JOB_FETCHING;
    v->fetch = v->waiting = 0;
    v->withdrawn = NULL;
    v->error = NX_GET_OK;
    v->busy = 1;
    job.phase = v->state;
    job.stop = job.fetch = job.waiting = 0;
    job.error = NX_GET_OK;
    job.before = job.done = 0;
    job.at = NX_JOB_THE_LIST;
    job.total = installing && !v->disk ? list.mods[v->mod].size : 0;
    if (!installing)
        job.looked = v->mod = 0;
    if (!spawn()) {
        v->busy = v->updating = 0;
        v->state = NX_JOB_FAILED;
        visit_work = NULL;
        v->error = news.error = NX_GET_MEMORY;
    }
}

int nx_job_visit(nx_visit_work task)
{
    if (nx_job_look().busy || !task)
        return 0;
    visit_work = task;
    job.view = (nx_job_view){0};
    job.listed = 0;
    start(0);
    return 1;
}

static void renew(void)
{
    job.view.disk = 0;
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
    if (visit_work) {
        visit_work = NULL;
        v->state = v->fetch || v->error ? NX_JOB_FAILED : NX_JOB_DONE;
        if (v->state == NX_JOB_FAILED)
            nx_log("session mods: transfer %d, check %d", v->fetch, v->error);
        return;
    }
    if (v->installing) {
        local[v->mod] = job.after;
        for (size_t i = 0; !job.after.new_maker && i < list.count; ++i)
            if (list.mods[i].open && !memcmp(list.mods[i].key, list.mods[v->mod].key, sizeof list.mods[i].key))
                local[i].new_maker = 0;
    }
    for (size_t i = 0; v->updating && i < list.count; ++i)
        if (later[i].tried)
            local[i] = later[i].local;
    v->updating = 0;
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
    v->at = TAKE(at);
    if (v->at == NX_JOB_NEXTURAL)
        v->own = job.own;
    if (v->busy && v->state != NX_JOB_STOPPING)
        v->state = v->installing || (v->updating && v->at != NX_JOB_THE_LIST) ? (nx_job_state)TAKE(phase) : TAKE(listed) ? NX_JOB_LIST : NX_JOB_LISTING;
    v->listed = v->state != NX_JOB_IDLE && TAKE(listed);
    if (v->listed && !v->busy && (int64_t)time(NULL) >= list.until)
        list.stale = 1;
    v->others = (nx_job_others)TAKE(others);
    v->looked = TAKE(looked);
    v->done = TAKE(done);
    v->total = TAKE(total);
    return *v;
}

const nx_get_list *nx_job_list(void) { return &list; }

const nx_get_local *nx_job_local(size_t mod) { return mod < TAKE(looked) ? &local[mod] : NULL; }

const nx_get_file *nx_job_file(size_t mod)
{
    return job.view.disk && TAKE(listed) && mod < list.count ? &files[mod] : NULL;
}

void nx_job_disk(void)
{
    if (nx_job_look().busy)
        return;
    job.view.disk = 1;
    job.listed = 0;
    job.others = NX_JOB_NO_OTHERS;
    start(0);
}

void nx_job_open(void)
{
    int64_t now = (int64_t)time(NULL);
    if (job.view.busy && !job.view.installing && !job.checking && joined(0))
        settle();
    if (job.view.busy)
        return;
    if (!job.view.disk && job.listed && now < list.until && now - job.opened < FRESH_SECONDS && now >= job.opened &&
        (!list.sites || job.others == NX_JOB_OTHERS))
        start(0);
    else
        renew();
}

void nx_job_install(size_t mod, unsigned flags)
{
    if (job.view.busy || !job.view.listed || mod >= job.looked)
        return;
    if (job.view.disk && (files[mod].error || files[mod].duplicate ||
                          (!list.mods[mod].releases && !(flags & NX_GET_UNSIGNED)) ||
                          local[mod].state == NX_GET_NEWER || local[mod].state >= NX_GET_WAITING))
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

unsigned nx_job_changes(void) { return TAKE(changes); }

int nx_job_update(const nx_job_order *wish)
{
    if (nx_job_look().busy)
        return 0;
    order = *wish;
    PUT(manual, 0);
    memset(&news, 0, sizeof news);
    memset(later, 0, sizeof later);
    job.view.updating = 1;
    renew();
    if (order.kept)
        job.opened = 0;
    return 1;
}

void nx_job_manual(void) { PUT(manual, 1); }

const nx_job_news *nx_job_told(void) { return &news; }

void nx_job_place(const char *game) { snprintf(job.game, sizeof job.game, "%s", game); }

void nx_job_begin(const char *game, int modded)
{
    if (!NX_GET_KEY_COUNT)
        return;
    nx_job_place(game);
    if (nx_job_test())
        nx_log("get mods: %s, mods come from %s port %d", nx_job_test(), NX_GET_HOST, NX_GET_PORT);
    nx_get_begin(job.game, modded);
}

void nx_job_end(void)
{
    if (!NX_GET_KEY_COUNT || job.ended)
        return;
    job.ended = 1;
    PUT(stop, 1);
    if (!job.view.busy || joined(END_MS))
        nx_get_end();
}
