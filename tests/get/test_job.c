#include "../../src/get/nx_job.h"

#undef NDEBUG
#include <assert.h>
#include <stdarg.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

enum { LIST_BYTES = 40, OPEN_BYTES = 50, SIZE = 200000 };
static int fetches, live, ends_with, ticket, answer, hold, installs, step_stop, begins, ends;
static uint32_t given, size, seen_limit;
static nx_get_error list_error, open_error, install_error, look_error;
static nx_get_state found = NX_GET_ABSENT;
static int sites, reading, opens, open_answer, install_waits, looks, hold_look, removed, withdrawn, archive_answer;
static time_t shift;
static unsigned install_flags;

#define SET(v, x) __atomic_store_n(&(v), x, __ATOMIC_SEQ_CST)
#define GET(v) __atomic_load_n(&(v), __ATOMIC_SEQ_CST)

time_t __real_time(time_t *t);
time_t __wrap_time(time_t *t);
time_t __wrap_time(time_t *t)
{
    time_t now = __real_time(NULL) + GET(shift);
    if (t)
        *t = now;
    return now;
}

static void nap(void)
{
    struct timespec t = {0, 1000000};
    nanosleep(&t, NULL);
}

void nx_log(const char *fmt, ...) __attribute__((format(printf, 1, 2)));
void nx_log(const char *fmt, ...)
{
    char line[1024];
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(line, sizeof line, fmt, ap);
    va_end(ap);
}

int nx_fetch_start(uint32_t kind, const uint8_t sha256[32], uint32_t limit)
{
    assert(!live && (kind == NX_FETCH_ARCHIVE ? sha256[0] == 9 : !sha256));
    SET(fetches, GET(fetches) + 1);
    live = 1;
    given = 0;
    seen_limit = limit;
    size = kind == NX_FETCH_LIST ? LIST_BYTES : kind == NX_FETCH_OPEN ? OPEN_BYTES : SIZE;
    ends_with = kind == NX_FETCH_ARCHIVE && archive_answer ? archive_answer : kind == NX_FETCH_OPEN ? open_answer : answer;
    if (ends_with == NX_FETCH_BROKEN) {
        live = 0;
        return ends_with;
    }
    return ++ticket;
}

int nx_fetch_read(int which, void *buf, uint32_t cap, uint32_t wait_ms)
{
    assert(live && which == ticket && cap && wait_ms <= 100);
    if (GET(hold)) {
        nap();
        return NX_FETCH_WAIT;
    }
    if (given == size || (ends_with && given > size / 2))
        return ends_with;
    if (cap > size - given)
        cap = size - given;
    if (cap > 7000)
        cap = 7000;
    memset(buf, 1, cap);
    given += cap;
    return (int)cap;
}

void nx_fetch_stop(int which)
{
    assert(live && which == ticket);
    live = 0;
}

void nx_get_begin(const char *game, int modded)
{
    assert(!strcmp(game, "/game/") && modded == 1);
    ++begins;
}
nx_get_error nx_update_keep(const char *game, const void *list, size_t len) { return game && list && len ? NX_GET_OK : NX_GET_DISK; }
size_t nx_update_kept(const char *game, void *out, size_t cap) { return game && out && cap ? 0 : 1; }
void nx_get_end(void) { ++ends; }

nx_get_error nx_get_list_read(nx_get_list *out, const char *game, const void *data, size_t len,
                              const uint8_t (*keys)[32], size_t key_count, nx_get_build nextural,
                              int64_t now, uint32_t serial_min)
{
    assert(!strcmp(game, "/game/") && data && len == LIST_BYTES && key_count == 1 && keys[0][0] == 7);
    assert(nextural.version.major == 1 && now > 1700000000 && !serial_min && seen_limit == NX_GET_LIST_MAX);
    if (list_error)
        return list_error;
    memset(out, 0, sizeof *out);
    out->until = now + 60;
    out->count = out->own = withdrawn == 2 ? 1 : 3;
    out->sites = sites;
    for (size_t i = 0; i < out->count; ++i) {
        snprintf(out->mods[i].id, sizeof out->mods[i].id, "mod_%u", (unsigned)i);
        out->mods[i].sha256[0] = 9;
        out->mods[i].sha256[1] = (uint8_t)(i + 10 * (withdrawn && i == 1));
        out->mods[i].version.patch = withdrawn != 0;
        out->mods[i].size = SIZE;
        out->mods[i].fits = 1;
    }
    return NX_GET_OK;
}

size_t nx_get_local_needs(const char *game, const nx_get_mod *mod, nx_mod_dependency needs[16])
{
    assert(game && mod && needs);
    return 0;
}
nx_get_error nx_get_open_read(nx_get_list *out, const char *game, const void *owner, size_t owner_len,
                              const void *data, size_t len, const uint8_t (*keys)[32], size_t key_count,
                              nx_get_build nextural, int64_t now)
{
    assert(!strcmp(game, "/game/") && owner && owner_len == LIST_BYTES && data && len == OPEN_BYTES && key_count == 1 && keys[0][0] == 7);
    assert(nextural.version.major == 1 && now > 1700000000 && seen_limit == NX_GET_OPEN_LIST_MAX);
    ++opens;
    SET(reading, 1);
    for (int i = 0; i < 5; ++i)
        nap();
    SET(reading, 0);
    if (open_error)
        return open_error;
    static const char *const theirs[] = {"theirs", "theirs_too", "of_another"};
    for (size_t i = 0; i < 3; ++i) {
        nx_get_mod *m = &out->mods[out->count++];
        *m = out->mods[0];
        strcpy(m->id, theirs[i]);
        m->open = 1;
        m->key[0] = (uint8_t)(1 + i / 2);
    }
    return NX_GET_OK;
}
int nx_get_open_used(const char *game) { return !game; }

nx_get_error nx_get_disk_read(nx_get_list *out, nx_get_file *files, const char *game,
                              const nx_get_source *source, nx_get_step step, void *ctx)
{
    assert(!strcmp(game, "/game/") && source->key_count == 1 && source->keys[0][0] == 7);
    assert(source->nextural.version.major == 1 && source->now > 1700000000 && !source->serial_min);
    memset(out, 0, sizeof *out);
    out->until = source->now + 60;
    out->count = 3;
    strcpy(files[0].name, "test.zip");
    strcpy(out->mods[0].id, "disk_mod");
    out->mods[0].fits = 1;
    files[1].error = NX_GET_ARCHIVE;
    files[2].duplicate = 1;
    while (GET(hold)) {
        if (step(ctx, 0, 0))
            return NX_GET_STOPPED;
        nap();
    }
    return list_error;
}

nx_get_error nx_get_disk_install(const char *game, const nx_get_source *source, const nx_get_file *file,
                                 const nx_get_mod *mod, const nx_get_local *seen, unsigned flags,
                                 nx_get_step step, void *ctx, int *waiting)
{
    assert(game && source->now && !strcmp(file->name, "test.zip") && !strcmp(mod->id, "disk_mod"));
    assert(seen->state == NX_GET_ABSENT && flags == NX_GET_UNSIGNED && waiting);
    return step(ctx, 1, 2) ? NX_GET_STOPPED : install_error;
}

nx_get_error nx_get_look(nx_get_local *out, const char *game, const nx_get_mod *mod)
{
    (void)game;
    ++looks;
    while (GET(hold_look))
        nap();
    out->state = installs && !install_error && !removed && !strcmp(mod->id, "mod_1") ? (install_waits ? NX_GET_WAITING : NX_GET_SAME) : found;
    out->new_maker = mod->open && !(installs && mod->key[0] == 1);
    return look_error;
}

nx_get_error nx_get_install(const char *game, const nx_get_mod *mod, const nx_get_local *seen,
                            const void *archive, size_t len, unsigned flags, nx_get_step step, void *ctx,
                            int *waiting)
{
    assert(game && archive && len == SIZE && seen->state == found && !strcmp(mod->id, mod->open ? "theirs" : "mod_1"));
    install_flags = flags;
    for (uint32_t i = 1; i <= 10; ++i) {
        if (step(ctx, i, 10))
            return NX_GET_STOPPED;
        while (GET(step_stop) && !step(ctx, i, 10))
            nap();
    }
    ++installs;
    *waiting = install_waits;
    return install_error;
}

int nx_fetch_foehn(uint16_t out[4]) { return !out; }
int nx_update_handed(const char *game, const nx_get_nextural *own, const void *list, size_t list_len)
{
    return game && own && list && list_len;
}
nx_get_error nx_update_put(const char *game, const char *running, const nx_get_nextural *own,
                           const void *archive, size_t len)
{
    return game && running && own && archive && len ? NX_GET_OK : NX_GET_DISK;
}
nx_get_error nx_update_hand(const char *game, const nx_get_nextural *own, const void *data, size_t data_len,
                            const void *archive, size_t len, nx_get_build from)
{
    return !from.beta && game && own && data && data_len && archive && len ? NX_GET_OK : NX_GET_DISK;
}

static nx_job_view until(int busy)
{
    nx_job_view v;
    for (int i = 0; i < 5000; ++i) {
        int early = GET(reading);
        v = nx_job_look();
        assert(!early || !GET(reading) || !v.listed);
        if (v.busy == busy)
            return v;
        nap();
    }
    assert(!"the job hangs");
    return v;
}

static nx_job_view reach(nx_job_state state)
{
    nx_job_view v;
    for (int i = 0; i < 5000; ++i) {
        v = nx_job_look();
        if (v.state == state)
            return v;
        nap();
    }
    assert(!"the state never comes");
    return v;
}

int main(void)
{
    nx_job_view v = nx_job_look();
    assert(nx_job_ready() && nx_job_test() && v.state == NX_JOB_IDLE && !v.busy && !fetches);
    nx_job_begin("/game/", 1);
    nx_job_stop();
    nx_job_install(0, 0);
    assert(begins == 1 && !fetches && !nx_job_local(0));

    SET(hold, 1);
    nx_job_disk();
    assert(nx_job_look().disk && !nx_job_file(0));
    nx_job_stop();
    assert(until(0).state == NX_JOB_IDLE);
    SET(hold, 0);
    list_error = NX_GET_STALE;
    nx_job_disk();
    assert(until(0).error == NX_GET_STALE && !nx_job_file(0));
    list_error = NX_GET_OK;
    nx_job_disk();
    v = until(0);
    assert(v.listed && v.disk && v.looked == 3 && !strcmp(nx_job_file(0)->name, "test.zip"));
    nx_job_install(0, 0);
    nx_job_install(1, NX_GET_UNSIGNED);
    nx_job_install(2, NX_GET_UNSIGNED);
    assert(nx_job_look().state == NX_JOB_LIST);
    install_error = NX_GET_DISK_FULL;
    nx_job_install(0, NX_GET_UNSIGNED);
    assert(until(0).error == NX_GET_DISK_FULL && !fetches && !nx_job_changes());
    install_error = NX_GET_OK;
    SET(shift, 100);
    nx_job_install(0, NX_GET_UNSIGNED);
    assert(until(0).error == NX_GET_STALE && !fetches && !nx_job_changes());
    SET(shift, 0);

    static const int errors[] = {NX_FETCH_OFFLINE, NX_FETCH_UNSAFE,  NX_FETCH_STATUS, NX_FETCH_TOO_BIG,
                                 NX_FETCH_SLOW,    NX_FETCH_NO_CURL, NX_FETCH_BROKEN, NX_FETCH_TOO_OLD};
    for (size_t i = 0; i < sizeof errors / sizeof *errors; ++i) {
        answer = errors[i];
        nx_job_open();
        v = until(0);
        assert(v.state == NX_JOB_FAILED && v.fetch == answer && !v.listed && !v.installing && !v.disk);
    }
    answer = 0;
    for (int e = NX_GET_DAMAGED; e <= NX_GET_EARLY; ++e) {
        list_error = (nx_get_error)e;
        nx_job_open();
        v = until(0);
        assert(v.state == NX_JOB_FAILED && v.error == list_error && !v.fetch && !v.listed);
    }
    nx_job_seen();
    assert(nx_job_look().state == NX_JOB_IDLE);
    list_error = NX_GET_OK;

    SET(hold, 1);
    nx_job_open();
    v = nx_job_look();
    assert(v.busy && v.state == NX_JOB_LISTING && !v.listed);
    nx_job_open();
    nx_job_stop();
    assert(nx_job_look().state != NX_JOB_LISTING);
    assert(until(0).state == NX_JOB_IDLE);

    SET(hold, 0);
    nx_job_open();
    v = until(0);
    assert(v.state == NX_JOB_LIST && v.listed && v.looked == 3 && nx_job_list()->count == 3);
    assert(nx_job_local(2)->state == NX_GET_ABSENT && !nx_job_local(3));
    int n = fetches, seen = looks;
    nx_job_open();
    v = until(0);
    assert(v.state == NX_JOB_LIST && v.listed && v.looked == 3 && fetches == n && looks == seen + 3);
    static const int hours[] = {1, 0};
    for (size_t i = 0; i < 2; ++i) {
        SET(shift, 3600 * hours[i]);
        nx_job_open();
        v = until(0);
        assert(v.state == NX_JOB_LIST && v.listed && v.looked == 3 && fetches == ++n);
    }
    SET(hold_look, 1);
    nx_job_open();
    v = nx_job_look();
    assert(v.busy && v.listed && v.state == NX_JOB_LIST && !nx_job_local(0));
    SET(shift, 7200);
    nx_job_open();
    assert(fetches == n);
    SET(hold_look, 0);
    for (int i = 0; i < 5000 && GET(fetches) == n; ++i) {
        nap();
        nx_job_open();
    }
    until(0);
    assert(fetches == ++n);

    SET(hold, 1);
    nx_job_install(1, 0);
    v = reach(NX_JOB_FETCHING);
    assert(v.busy && v.installing && v.mod == 1 && v.total == SIZE && v.before == NX_GET_ABSENT);
    nx_job_install(2, 0);
    assert(nx_job_look().mod == 1);
    nx_job_stop();
    SET(hold, 0);
    v = until(0);
    assert(v.state == NX_JOB_FAILED && v.error == NX_GET_STOPPED && v.listed && !installs);

    SET(hold, 1);
    n = fetches;
    nx_job_install(1, 0);
    for (int i = 0; i < 5000 && GET(fetches) == n; ++i)
        nap();
    assert(GET(fetches) == n + 1);
    SET(shift, 7260);
    SET(hold, 0);
    v = until(0);
    assert(v.state == NX_JOB_FAILED && v.error == NX_GET_STALE && !installs);
    assert(nx_job_list()->stale);
    nx_job_install(1, 0);
    v = until(0);
    assert(v.error == NX_GET_STALE && fetches == n + 1 && !installs);
    nx_job_open();
    assert(until(0).state == NX_JOB_LIST && !nx_job_list()->stale);

    SET(step_stop, 1);
    nx_job_install(1, NX_GET_LOADED);
    reach(NX_JOB_CHECKING);
    SET(shift, GET(shift) + 61);
    SET(step_stop, 0);
    v = until(0);
    assert(v.error == NX_GET_STALE && !v.waiting && !installs && !nx_job_changes());
    nx_job_open();
    assert(until(0).state == NX_JOB_LIST && !nx_job_list()->stale);

    SET(step_stop, 1);
    nx_job_install(1, 0);
    v = reach(NX_JOB_CHECKING);
    nx_job_stop();
    assert(nx_job_look().state == NX_JOB_STOPPING);
    v = until(0);
    assert(v.error == NX_GET_STOPPED && !installs);
    SET(step_stop, 0);

    for (size_t i = 0; i < sizeof errors / sizeof *errors; ++i) {
        if (errors[i] == NX_FETCH_STATUS)
            continue;
        answer = errors[i];
        nx_job_install(1, 0);
        v = until(0);
        assert(v.state == NX_JOB_FAILED && v.fetch == answer && v.listed && !installs);
    }
    answer = 0;
    install_error = NX_GET_DISK_FULL;
    nx_job_install(1, 0);
    v = until(0);
    assert(v.state == NX_JOB_FAILED && v.error == NX_GET_DISK_FULL);
    nx_job_seen();
    assert(nx_job_look().state == NX_JOB_LIST && !nx_job_changes());

    install_error = NX_GET_OK;
    static const nx_get_state there[] = {NX_GET_UPDATE, NX_GET_MINE};
    for (size_t i = 0; i < 2; ++i) {
        found = there[i];
        installs = 0;
        nx_job_open();
        until(0);
        nx_job_install(1, 0);
        assert(until(0).state == NX_JOB_DONE && nx_job_changes() == i + 1);
        nx_job_seen();
    }
    found = NX_GET_ABSENT;
    installs = 0;
    nx_job_open();
    until(0);
    install_waits = 1;
    nx_job_install(1, NX_GET_REPLACE | NX_GET_LOADED);
    for (int i = 0; i < 5000 && nx_job_changes() == 2; ++i)
        nap();
    assert(nx_job_changes() == 3);
    v = until(0);
    assert(v.state == NX_JOB_DONE && v.waiting && installs == 1 &&
           install_flags == (NX_GET_REPLACE | NX_GET_LOADED));
    assert(nx_job_local(1)->state == NX_GET_WAITING);
    const nx_get_mod *pending;
    assert(nx_job_staged(&pending) == 1 && !strcmp(pending->id, "mod_1"));
    SET(shift, GET(shift) + 600);
    answer = NX_FETCH_STATUS;
    nx_job_open();
    v = until(0);
    assert(v.state == NX_JOB_FAILED && !v.looked && nx_job_staged(&pending) == 1);
    answer = 0;
    nx_job_open();
    v = until(0);
    assert(v.state == NX_JOB_LIST && nx_job_local(1)->state == NX_GET_WAITING);
    removed = 1;
    nx_job_open();
    until(0);
    assert(nx_job_local(1)->state == NX_GET_ABSENT && nx_job_staged(&pending) < 0);

    archive_answer = NX_FETCH_STATUS;
    for (withdrawn = 0; withdrawn < 3; ++withdrawn) {
        n = fetches;
        nx_job_install(1, 0);
        v = until(0);
        assert(v.state == NX_JOB_FAILED && v.fetch == NX_FETCH_STATUS && v.listed && fetches == n + 2);
        if (withdrawn)
            assert(!strcmp(v.withdrawn->id, "mod_1") && v.withdrawn->version.patch == withdrawn - 1);
        else
            assert(!v.withdrawn && v.mod == 1);
        nx_job_seen();
        assert(nx_job_look().state == NX_JOB_LIST);
        nx_job_open();
        assert(!until(0).withdrawn);
    }
    withdrawn = 0;
    SET(shift, 14400);
    nx_job_open();
    until(0);
    answer = NX_FETCH_STATUS;
    nx_job_install(1, 0);
    v = until(0);
    assert(v.state == NX_JOB_FAILED && v.fetch == NX_FETCH_STATUS && !v.listed);
    answer = archive_answer = 0;
    nx_job_open();
    v = until(0);
    assert(v.state == NX_JOB_LIST && !v.withdrawn);
    assert(!opens && v.others == NX_JOB_NO_OTHERS);
    sites = 1;
    static const int time_after[] = {20000, 40000, 40000, 60000, 80000, 80000};
    static const int transfers[] = {NX_FETCH_OFFLINE, 0, 0, NX_FETCH_STATUS, 0, 0};
    static const nx_get_error checks[] = {NX_GET_OK, NX_GET_OLD_LIST, NX_GET_NOT_SIGNED, NX_GET_OK, NX_GET_OK, NX_GET_OK};
    for (size_t i = 0; i < 6; ++i) {
        SET(shift, time_after[i]);
        open_answer = transfers[i];
        open_error = checks[i];
        n = fetches;
        nx_job_open();
        v = until(0);
        assert(v.state == NX_JOB_LIST && !v.fetch && !v.error && v.listed && v.looked == nx_job_list()->count);
        assert(v.others == (transfers[i] || checks[i] ? NX_JOB_OTHERS_FAILED : NX_JOB_OTHERS));
        assert(nx_job_list()->count == (i < 4 ? 3 : 6) && fetches == n + (i < 5 ? 2 : 0));
    }
    SET(shift, 80061);
    n = fetches;
    nx_job_open();
    v = until(0);
    assert(v.others == NX_JOB_OTHERS && !nx_job_list()->stale && fetches == n + 2);
    installs = 0;
    nx_job_open();
    until(0);
    assert(nx_job_local(3)->new_maker && nx_job_local(4)->new_maker && nx_job_local(5)->new_maker);
    nx_job_install(3, NX_GET_TAKE_MAKER);
    assert(until(0).state == NX_JOB_DONE);
    assert(!nx_job_local(3)->new_maker && !nx_job_local(4)->new_maker && nx_job_local(5)->new_maker);
    nx_job_seen();
    SET(shift, 100000);
    SET(hold, 1);
    nx_job_open();
    nx_job_stop();
    SET(hold, 0);
    v = until(0);
    assert(v.state == NX_JOB_IDLE && !v.listed);
    sites = 0;
    nx_job_open();
    until(0);
    look_error = NX_GET_DISK;
    answer = NX_FETCH_OFFLINE;
    nx_job_install(1, 0);
    until(0);
    assert(nx_job_local(1)->state == NX_GET_UNREADABLE);
    answer = 0;
    SET(hold, 1);
    nx_job_install(0, 0);
    nx_job_end();
    assert(ends == 1);
    SET(hold, 0);
    puts("get: the job passes");
    return 0;
}
