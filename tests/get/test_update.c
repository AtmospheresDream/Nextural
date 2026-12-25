#include "../../src/get/nx_job.h"
#include "../../src/get/nx_update.h"

#undef NDEBUG
#include <assert.h>
#include <stdarg.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

enum { LIST_BYTES = 40, OWN_BYTES = 3000, MOD_BYTES = 100, LOADER = 1, FOEHN = 2, MOD = 3 };
static int lists, archives[8], ticket, live, answer, puts_, hands, installs, works, writes, bad_disk;
static uint32_t size, given;
static nx_update_notes disk;
static nx_get_version own, foehn;
static nx_get_local mods[4];
static time_t shift;

time_t __real_time(time_t *t);
time_t __wrap_time(time_t *t);
time_t __wrap_time(time_t *t)
{
    time_t now = __real_time(NULL) + shift;
    if (t)
        *t = now;
    return now;
}

void nx_log(const char *fmt, ...) __attribute__((format(printf, 1, 2)));
void nx_log(const char *fmt, ...) { assert(fmt); }

int nx_fetch_start(uint32_t kind, const uint8_t sha256[32], uint32_t limit)
{
    assert(!live);
    if (kind == NX_FETCH_LIST)
        ++lists;
    else
        ++archives[sha256[0]];
    if (answer)
        return answer;
    size = kind == NX_FETCH_LIST ? LIST_BYTES : limit;
    given = 0;
    live = 1;
    return ++ticket;
}
int nx_fetch_read(int which, void *buf, uint32_t cap, uint32_t wait_ms)
{
    assert(which == ticket && live && wait_ms);
    cap = cap < size - given ? cap : size - given;
    memset(buf, 1, cap);
    given += cap;
    return (int)cap;
}
void nx_fetch_stop(int which) { live = which != ticket; }
int nx_fetch_foehn(uint16_t out[3])
{
    out[0] = foehn.major;
    out[1] = foehn.minor;
    out[2] = foehn.patch;
    return foehn.major != 0;
}

void nx_get_begin(const char *game, int modded) { assert(!strcmp(game, "/game/") && modded); }
void nx_get_end(void) {}
nx_get_error nx_get_list_read(nx_get_list *out, const char *game, const void *data, size_t len,
                              const uint8_t (*keys)[32], size_t key_count, nx_get_version nextural,
                              int64_t now, uint32_t serial_min)
{
    assert(!strcmp(game, "/game/") && data && len == LIST_BYTES && keys && key_count == 1 && now && !serial_min);
    assert(nextural.major == 1);
    memset(out, 0, sizeof *out);
    out->nextural = (nx_get_nextural){own, {OWN_BYTES, {LOADER}}, {OWN_BYTES, {FOEHN}}};
    out->count = 4;
    for (size_t i = 0; i < 4; ++i) {
        nx_get_mod *m = &out->mods[i];
        snprintf(m->id, sizeof m->id, "mod_%u", (unsigned)i);
        snprintf(m->title, sizeof m->title, "Mod %u", (unsigned)i);
        m->sha256[0] = (uint8_t)(MOD + i);
        m->version.major = 2;
        m->size = MOD_BYTES;
        m->fits = 1;
    }
    strcpy(out->mods[0].needs[0].id, "mod_1");
    out->mods[0].needs[0].compare = NX_MOD_AT_LEAST;
    out->mods[0].needs[0].version.major = 2;
    out->mods[0].needs_count = 1;
    return NX_GET_OK;
}
nx_get_error nx_get_look(nx_get_local *out, const char *game, const nx_get_mod *mod)
{
    assert(game);
    *out = mods[mod->sha256[0] - MOD];
    return NX_GET_OK;
}
nx_get_error nx_get_install(const char *game, const nx_get_mod *mod, const nx_get_local *seen,
                            const void *archive, size_t len, unsigned flags, nx_get_step step, void *ctx,
                            int *waiting)
{
    assert(game && archive && len == MOD_BYTES && flags == NX_GET_LOADED && seen->state == NX_GET_UPDATE);
    assert(!step(ctx, 1, 1));
    mods[mod->sha256[0] - MOD].state = NX_GET_WAITING;
    ++installs;
    *waiting = 1;
    return NX_GET_OK;
}

nx_get_error nx_update_read(nx_update_notes *out, const char *game)
{
    assert(!strcmp(game, "/game/") && works);
    *out = disk;
    return NX_GET_OK;
}
nx_get_error nx_update_write(const char *game, const nx_update_notes *notes)
{
    assert(game);
    ++writes;
    if (bad_disk)
        return NX_GET_DISK;
    disk = *notes;
    return NX_GET_OK;
}
nx_get_error nx_update_works(const char *game, const char *running)
{
    assert(game && !strcmp(running, NX_VERSION));
    ++works;
    return NX_GET_OK;
}
nx_get_error nx_update_put(const char *game, const char *running, const nx_get_nextural *of,
                           const void *archive, size_t len)
{
    assert(game && !strcmp(running, NX_VERSION) && archive && len == OWN_BYTES && of->version.minor == own.minor);
    assert(hands == (foehn.major != 0));
    ++puts_;
    return NX_GET_OK;
}
int nx_update_handed(const char *game, const nx_get_nextural *of, const void *list, size_t list_len)
{
    return game && of && list && list_len == LIST_BYTES && hands;
}
nx_get_error nx_update_hand(const char *game, const nx_get_nextural *of, const void *list, size_t list_len,
                            const void *archive, size_t len)
{
    assert(game && of && list && list_len == LIST_BYTES && archive && len == OWN_BYTES);
    ++hands;
    return NX_GET_OK;
}

static nx_update_view rested(void)
{
    nx_update_view v;
    for (int i = 0; i < 5000; ++i) {
        struct timespec t = {0, 1000000};
        v = nx_update_look();
        if (v.state != NX_UPDATE_ASKING && v.state != NX_UPDATE_LOADING)
            return v;
        nanosleep(&t, NULL);
    }
    assert(!"the job hangs");
    return v;
}

static nx_update_view next_start(int64_t later, nx_update_choice choice)
{
    shift += later;
    disk.choice = choice;
    nx_update_reached(0);
    return rested();
}

static int archives_loaded(void)
{
    int n = 0;
    for (size_t i = 0; i < 8; ++i)
        n += archives[i];
    return n;
}

int main(void)
{
    nx_update_view v;
    own = (nx_get_version){1, 9, 0};
    foehn = (nx_get_version){1, 0, 0};
    for (size_t i = 0; i < 4; ++i)
        mods[i] = (nx_get_local){NX_GET_UPDATE, {1, 0, 0}, i == 2, {0}};
    mods[3].state = NX_GET_MINE;

    nx_update_start("/game/", 1, NX_UPDATE_MENU);
    nx_job_begin("/game/", 1);
    assert(!nx_update_there() && !lists);
    nx_update_reached(1);
    assert(works == 1 && !nx_update_there() && !writes);

    v = next_start(0, NX_UPDATE_UNASKED);
    assert(nx_update_there() && v.choice == NX_UPDATE_UNASKED && !lists && !v.fresh && !strcmp(disk.ran, NX_VERSION));
    v = next_start(0, NX_UPDATE_NO);
    assert(!lists && v.state == NX_UPDATE_RESTING);

    v = next_start(0, NX_UPDATE_TELL);
    assert(lists == 1 && !archives_loaded() && v.state == NX_UPDATE_OUT && v.version.minor == 9 && v.asks == 1);
    assert(disk.out.minor == 9 && disk.asked);
    v = next_start(600, NX_UPDATE_TELL);
    assert(lists == 1 && v.state == NX_UPDATE_OUT);
    v = next_start(3000, NX_UPDATE_TELL);
    assert(lists == 2);
    v = next_start(-90000, NX_UPDATE_TELL);
    assert(lists == 3);

    strcpy(disk.failed, "1.9.0");
    strcpy(disk.ran, "1.0.0");
    v = next_start(7200, NX_UPDATE_ITSELF);
    assert(v.fresh && !puts_ && hands == 1 && installs == 2 && !strcmp(v.failed, "1.9.0"));
    assert(mods[0].state == NX_GET_WAITING && mods[1].state == NX_GET_WAITING && v.asks == 1);
    assert(!archives[MOD + 2] && !archives[MOD + 3] && nx_job_local(0)->state == NX_GET_WAITING);
    nx_update_now();
    v = rested();
    assert(puts_ == 1 && hands == 1 && v.state == NX_UPDATE_READY && v.version.minor == 9 && !v.failed[0]);
    nx_update_now();
    rested();
    assert(archives[LOADER] == 1);

    own = (nx_get_version){1, 0, 0};
    mods[0].state = mods[1].state = NX_GET_UPDATE;
    v = next_start(7200, NX_UPDATE_TELL);
    assert(v.state == NX_UPDATE_OUT && v.mods == 2 && installs == 2);
    mods[0].state = mods[1].state = NX_GET_WAITING;
    mods[2].state = NX_GET_SAME;
    v = next_start(7200, NX_UPDATE_ITSELF);
    assert(v.state == NX_UPDATE_READY && v.mods == 2 && !disk.out.minor);
    mods[0].state = mods[1].state = NX_GET_SAME;
    assert(nx_update_choose(NX_UPDATE_NO));
    nx_update_now();
    assert(rested().state == NX_UPDATE_NEWEST);

    answer = NX_FETCH_OFFLINE;
    nx_update_now();
    v = rested();
    assert(v.state == NX_UPDATE_FAILED && v.fetch == NX_FETCH_OFFLINE);
    int before = lists;
    bad_disk = 1;
    assert(!nx_update_choose(NX_UPDATE_ITSELF) && nx_update_look().choice == NX_UPDATE_NO && lists == before);
    next_start(7200, NX_UPDATE_ITSELF);
    assert(lists == before);
    nx_update_end();
    nx_job_end();
    puts("get: updates pass");
    return 0;
}
