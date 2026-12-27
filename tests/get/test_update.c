#include "../../src/get/update.c"

#undef NDEBUG
#include <assert.h>
#include <stdarg.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

enum { LIST_BYTES = 40, OWN_BYTES = 3000, MOD_BYTES = 100, LOADER = 1, FOEHN = 2, MOD = 3, BETA_LOADER = 7, BETA_FOEHN = 8 };
static int lists, archives[9], ticket, live, answer, broken, gone, puts_, hands, installs, works, writes, bad_disk, keeps, kept, boxes, box_says;
static uint32_t size, given;
static nx_update_notes disk;
static nx_get_build own, beta, foehn, put, handed, from;
static int loader_first, stale;
static nx_get_local mods[4];
static int opens, open_there, open_used, open_answer;
static time_t shift;
static nx_update_how how = NX_UPDATE_MENU;
static unsigned windows = NX_WINDOWS_8;

unsigned nx_windows(void) { return windows; }

time_t __real_time(time_t *t);
time_t __wrap_time(time_t *t);
time_t __wrap_time(time_t *t)
{
    time_t now = __real_time(NULL) + shift;
    if (t)
        *t = now;
    return now;
}

void nx_log(const char *fmt, ...) { assert(fmt); }

int nx_fetch_start(uint32_t kind, const uint8_t sha256[32], uint32_t limit)
{
    assert(!live);
    if (kind == NX_FETCH_LIST)
        ++lists;
    else if (kind == NX_FETCH_OPEN)
        ++opens;
    else
        ++archives[sha256[0]];
    if (kind == NX_FETCH_OPEN && open_answer)
        return open_answer;
    if (answer || (broken && sha256 && sha256[0] == broken))
        return answer ? answer : gone;
    size = kind == NX_FETCH_ARCHIVE ? limit : LIST_BYTES;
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
int nx_fetch_foehn(uint16_t out[4])
{
    out[0] = foehn.version.major;
    out[1] = foehn.version.minor;
    out[2] = foehn.version.patch;
    out[3] = foehn.beta;
    return foehn.version.major != 0;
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
    if (own.version.major)
        out->nextural = (nx_get_nextural){own, {OWN_BYTES, {LOADER}}, {OWN_BYTES, {FOEHN}}, "Finished."};
    if (beta.version.major)
        out->beta = (nx_get_nextural){beta, {OWN_BYTES, {BETA_LOADER}}, {OWN_BYTES, {BETA_FOEHN}}, "Beta."};
    out->sites = open_there;
    out->own = open_there ? 3 : 4;
    out->count = out->own;
    out->stale = stale;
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
nx_get_error nx_get_open_read(nx_get_list *out, const char *game, const void *owner, size_t owner_len,
                              const void *data, size_t len, const uint8_t (*keys)[32], size_t key_count,
                              nx_get_version nextural, int64_t now)
{
    assert(game && owner && owner_len == LIST_BYTES && data && len == LIST_BYTES && keys && key_count == 1 && now);
    assert(nextural.major == 1 && out->own == 3);
    out->count = 4;
    out->mods[3].open = 1;
    return NX_GET_OK;
}
int nx_get_open_used(const char *game) { return game && open_used; }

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
    assert(game && !strcmp(running, NX_VERSION) && archive && len == OWN_BYTES);
    put = of->version;
    loader_first = !hands;
    ++puts_;
    return NX_GET_OK;
}
int nx_update_handed(const char *game, const nx_get_nextural *of, const void *list, size_t list_len)
{
    return game && list && list_len == LIST_BYTES && !memcmp(&handed, &of->version, sizeof handed);
}
nx_get_error nx_update_hand(const char *game, const nx_get_nextural *of, const void *list, size_t list_len,
                            const void *archive, size_t len, nx_get_build back_from)
{
    assert(game && of && list && list_len == LIST_BYTES && archive && len == OWN_BYTES);
    handed = of->version;
    from = back_from;
    ++hands;
    return NX_GET_OK;
}
nx_get_error nx_update_keep(const char *game, const void *list, size_t len)
{
    assert(game && list && len == LIST_BYTES);
    ++keeps;
    kept = 1;
    return NX_GET_OK;
}
size_t nx_update_kept(const char *game, void *out, size_t cap)
{
    assert(game && cap >= LIST_BYTES);
    memset(out, 1, LIST_BYTES);
    return kept ? LIST_BYTES : 0;
}
int nx_again_box(const char *text)
{
    assert(strstr(text, " is out. Update now?"));
    ++boxes;
    return box_says;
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

static int from_source;

static nx_update_view next_start(int64_t later, nx_update_choice choice)
{
    shift += later;
    disk.choice = choice;
    memset(&up, 0, sizeof up);
    nx_update_start("/game/", !from_source, how);
    nx_update_reached(0);
    return rested();
}

static int archives_loaded(void)
{
    int n = 0;
    for (size_t i = 0; i < 9; ++i)
        n += archives[i];
    return n;
}

static const nx_get_build none;

static int same(nx_get_build a, nx_get_build b) { return !nx_job_rank(a, b); }

static void names(void)
{
    static const char *const good[] = {"1.1.1-beta.2", "1.1.1-beta.10", "1.1.1", "1.1.2-beta.1", "1.10.0", "65535.0.0-beta.65535"},
                            *const bad[] = {"", "1.1", "1.1.1-beta", "1.1.1-beta.0", "1.1.1-beta.01", "1.1.1-beta.2x", "01.1.1", "1.1.1-rc.1", "1.1.65536", "source", "1.1.0-beta.4-quarry.0.1.0"};
    char s[NX_UPDATE_NAME_MAX + 1];
    for (size_t i = 0; i < sizeof good / sizeof *good; ++i) {
        assert(!strcmp(nx_job_name(s, nx_job_build(good[i])), good[i]));
        assert(!i || nx_job_rank(nx_job_build(good[i - 1]), nx_job_build(good[i])) < 0);
    }
    for (size_t i = 0; i < sizeof bad / sizeof *bad; ++i)
        assert(!nx_job_any(nx_job_build(bad[i])));
    assert(same(nx_job_base("1.1.0-beta.4-quarry.0.1.0"), nx_job_build("1.1.0-beta.4")));
}

static void forget(void)
{
    puts_ = hands = installs = 0;
    memset(&handed, 0, sizeof handed);
    memset(&put, 0, sizeof put);
    memset(archives, 0, sizeof archives);
    memset(&disk.passed, 0, sizeof disk.passed);
    disk.failed[0] = 0;
}

static void without_menu(nx_get_build new_one)
{
    how = NX_UPDATE_ALONE;
    next_start(0, NX_UPDATE_ASK);
    assert(lists == 1 && !boxes && !archives_loaded());
    stale = 1;
    next_start(60, NX_UPDATE_ASK);
    assert(lists == 1 && !boxes);
    stale = 0;
    next_start(60, NX_UPDATE_ASK);
    assert(lists == 1 && boxes == 1 && !archives_loaded());
    box_says = 1;
    next_start(60, NX_UPDATE_ASK);
    assert(lists == 2 && boxes == 2 && same(put, new_one) && same(handed, new_one) && !installs);
    puts("get: updates without a menu pass");
}

static void broken_off(nx_get_build to, int first, int second)
{
    for (broken = first; broken; broken = broken == first ? second : 0) {
        nx_update_view v;
        nx_job_order order = {.load = 1, .want = to};
        hands = 0;
        gone = broken == first ? NX_FETCH_STATUS : NX_FETCH_OFFLINE;
        run(order);
        v = rested();
        assert(v.state == NX_UPDATE_FAILED && v.fetch == gone && v.at == NX_JOB_NEXTURAL);
        assert(!puts_ && hands == (broken == second));
    }
    hands = 0;
}

static void with_betas(void)
{
    nx_update_view v, q;
    own = up.now;
    beta = nx_job_build("2.0.0-beta.4");
    for (size_t i = 0; i < 4; ++i)
        mods[i].state = NX_GET_SAME;
    v = next_start(7200, NX_UPDATE_ITSELF);
    assert(!archives_loaded() && v.state == NX_UPDATE_OUT && same(v.version, beta) && !strcmp(v.news, "Beta."));
    assert(nx_update_asks(&q) && same(q.version, beta) && q.finished && !nx_job_any(q.back));
    assert(nx_update_choose(NX_UPDATE_ITSELF, 0) && !nx_update_asks(&q) && nx_update_look().state == NX_UPDATE_NEWEST);
    assert(nx_update_beta(&q) && q.state == NX_UPDATE_OUT && same(q.version, beta) && !strcmp(q.news, "Beta.") && !q.betas);
    v = next_start(7200, NX_UPDATE_ASK);
    assert(!v.betas && v.state == NX_UPDATE_NEWEST && !nx_update_asks(&q) && !archives_loaded());
    assert(nx_update_choose(NX_UPDATE_ASK, 1) && nx_update_asks(&q));
    nx_update_pass(q.version);
    v = next_start(60, NX_UPDATE_ASK);
    assert(v.state == NX_UPDATE_OUT && v.passed && !nx_update_asks(&q));
    answer = NX_FETCH_OFFLINE;
    nx_update_yes(beta);
    rested();
    answer = 0;
    v = next_start(60, NX_UPDATE_ASK);
    assert(!v.passed && nx_update_asks(&q) && same(q.version, beta));
    nx_update_pass(q.version);
    mods[1].state = NX_GET_UPDATE;
    v = next_start(60, NX_UPDATE_ASK);
    assert(nx_update_asks(&q) && !nx_job_any(q.version) && q.mods == 1);
    assert(v.state == NX_UPDATE_OUT && !nx_job_any(v.version) && v.mods == 1);
    nx_update_yes(v.version);
    v = rested();
    assert(!puts_ && installs == 1 && v.state == NX_UPDATE_READY && !nx_job_any(v.version) && v.mods == 1);
    forget();
    disk.passed = beta;
    mods[1].state = NX_GET_SAME;
    beta.beta = 10;
    v = next_start(7200, NX_UPDATE_ASK);
    assert(nx_update_asks(&q) && same(q.version, beta));
    own = nx_job_build("1.9.0");
    v = next_start(7200, NX_UPDATE_ASK);
    assert(nx_update_asks(&q) && same(q.version, own));
    own = up.now;
    broken_off(beta, BETA_FOEHN, BETA_LOADER);
    nx_update_yes(beta);
    v = rested();
    assert(v.state == NX_UPDATE_READY && same(put, beta) && same(handed, beta) && !loader_first);
    assert(archives[BETA_LOADER] == 2 && archives[BETA_FOEHN] == 3 && !archives[LOADER] && !nx_job_any(from));
    assert(nx_job_look().done == 2 * OWN_BYTES && nx_job_look().total == 2 * OWN_BYTES);
    puts("get: betas pass");
}

static void from_a_beta(void)
{
    const nx_get_build finished = nx_job_build("1.1.9"), final = nx_job_build("1.2.0");
    nx_update_view v, q;
    for (size_t i = 0; i < 4; ++i)
        mods[i].state = NX_GET_SAME;
    beta = up.now;
    own = none;
    v = next_start(7200, NX_UPDATE_ASK);
    assert(v.beta && v.told && !v.finished && !nx_job_any(v.back) && v.state == NX_UPDATE_NEWEST);
    nx_update_back();
    assert(!nx_job_look().busy && !nx_update_beta(&v));
    windows = NX_WINDOWS_7;
    own = nx_job_build("1.0.2");
    v = next_start(7200, NX_UPDATE_ASK);
    assert(v.finished && v.stuck && !nx_job_any(v.back));
    own = finished;
    v = next_start(7200, NX_UPDATE_ASK);
    assert(!v.stuck && same(v.back, finished));
    windows = NX_WINDOWS_8;
    own = nx_job_build("1.0.2");
    v = next_start(7200, NX_UPDATE_ASK);
    assert(!v.stuck && same(v.back, own));
    own = finished;
    beta.beta = 2;
    v = next_start(7200, NX_UPDATE_ITSELF);
    assert(!archives_loaded() && same(v.version, beta) && same(v.back, finished) && nx_update_asks(&q) && same(q.version, beta));
    broken_off(finished, FOEHN, LOADER);
    nx_update_back();
    v = rested();
    assert(v.state == NX_UPDATE_READY && same(v.version, finished) && same(put, finished) && !loader_first);
    assert(same(handed, finished) && same(from, up.now) && same(disk.passed, beta));
    own = final;
    beta = none;
    v = next_start(7200, NX_UPDATE_ASK);
    assert(nx_update_asks(&q) && same(q.version, final) && !nx_job_any(v.back));
    v = next_start(7200, NX_UPDATE_ITSELF);
    assert(v.state == NX_UPDATE_READY && same(put, final) && same(handed, final) && !nx_job_any(from));
    puts("get: updates from a beta pass");
}

int main(int argc, char **argv)
{
    const nx_get_build new_one = nx_job_build("1.9.0");
    nx_update_view v, q;
    names();
    own = new_one;
    foehn = nx_job_build(NX_VERSION);
    for (size_t i = 0; i < 4; ++i)
        mods[i] = (nx_get_local){NX_GET_UPDATE, {1, 0, 0}, i == 2, 0, {0}};
    mods[3].state = NX_GET_MINE;
    nx_job_begin("/game/", 1);
    nx_update_start("/game/", 1, how);
    assert(!nx_update_there() && !lists);
    nx_update_reached(1);
    assert(works == 1 && !nx_update_there() && !writes);
    if (argc > 1) {
        if (!strcmp(argv[1], "alone"))
            without_menu(new_one);
        else if (up.now.beta)
            from_a_beta();
        else
            with_betas();
        nx_update_end();
        return 0;
    }

    v = next_start(0, NX_UPDATE_NO);
    assert(nx_update_there() && !lists && v.state == NX_UPDATE_RESTING && !v.fresh && !strcmp(disk.ran, NX_VERSION));
    assert(!nx_update_asks(&q));

    v = next_start(0, NX_UPDATE_ASK);
    assert(lists == 1 && keeps == 1 && !archives_loaded() && v.state == NX_UPDATE_OUT && same(v.version, new_one));
    assert(v.asks == 1 && v.mods == 2 && !strcmp(v.names, "Mod 1, Mod 0") && !strcmp(v.news, "Finished.") && disk.asked);
    assert(nx_update_asks(&q) && same(q.version, new_one) && q.mods == 2);
    v = next_start(600, NX_UPDATE_ASK);
    assert(lists == 1 && keeps == 1 && v.state == NX_UPDATE_OUT && nx_update_asks(&q));
    kept = 0;
    v = next_start(600, NX_UPDATE_ASK);
    assert(lists == 1 && !v.error && !v.fetch);
    v = next_start(3000, NX_UPDATE_ASK);
    assert(lists == 2);
    v = next_start(-90000, NX_UPDATE_ASK);
    assert(lists == 3);
    disk.asked = INT64_MIN;
    next_start(0, NX_UPDATE_ASK);
    assert(lists == 4 && disk.asked > 0);
    stale = 1;
    v = next_start(7200, NX_UPDATE_ASK);
    assert(lists == 5 && v.state == NX_UPDATE_FAILED && v.error == NX_GET_STALE && !nx_update_asks(&q));
    stale = 0;
    answer = NX_FETCH_STATUS;
    next_start(7200, NX_UPDATE_ASK);
    next_start(1200, NX_UPDATE_ASK);
    assert(lists == 6);
    answer = NX_FETCH_OFFLINE;
    next_start(7200, NX_UPDATE_ASK);
    next_start(200, NX_UPDATE_ASK);
    assert(lists == 7);
    answer = 0;
    v = next_start(200, NX_UPDATE_ASK);
    assert(lists == 8 && nx_update_asks(&q));
    assert(nx_update_choose(NX_UPDATE_NO, 1) && !nx_update_asks(&q));
    assert(nx_update_choose(NX_UPDATE_ASK, 1) && nx_update_asks(&q));

    strcpy(disk.failed, "1.9.0");
    strcpy(disk.ran, "1.0.0");
    v = next_start(7200, NX_UPDATE_ASK);
    assert(v.fresh && v.state == NX_UPDATE_OUT && nx_update_asks(&q) && !nx_job_any(q.version) && q.mods == 2);
    v = next_start(7200, NX_UPDATE_ITSELF);
    assert(!puts_ && hands == 1 && installs == 2 && !strcmp(v.failed, "1.9.0") && !nx_update_asks(&q));
    assert(mods[0].state == NX_GET_WAITING && mods[1].state == NX_GET_WAITING && v.asks == 1);
    assert(!archives[MOD + 2] && !archives[MOD + 3] && nx_job_local(0)->state == NX_GET_WAITING);
    from_source = 1;
    strcpy(disk.failed, "source");
    v = next_start(7200, NX_UPDATE_NO);
    from_source = 0;
    assert(!v.failed[0]);

    forget();
    mods[0].state = mods[1].state = NX_GET_UPDATE;
    v = next_start(7200, NX_UPDATE_ASK);
    int before = lists;
    assert(nx_update_asks(&q));
    nx_update_later();
    assert(!nx_update_asks(&q) && !archives_loaded());
    own = nx_job_build("1.9.1");
    nx_update_yes(q.version);
    v = rested();
    assert(lists == before + 1 && !archives_loaded() && v.state == NX_UPDATE_OUT && same(v.version, own));
    own = new_one;
    nx_update_yes(q.version);
    v = rested();
    assert(same(put, new_one) && same(handed, new_one) && !nx_job_any(from) && installs == 2);
    assert(v.state == NX_UPDATE_READY && same(v.version, new_one) && v.mods == 2 && !nx_update_asks(&q));
    nx_update_yes(q.version);
    rested();
    assert(archives[LOADER] == 1);

    own = up.now;
    mods[0].state = mods[1].state = NX_GET_SAME;
    mods[2].state = NX_GET_SAME;
    answer = NX_FETCH_OFFLINE;
    nx_update_now();
    v = rested();
    assert(v.state == NX_UPDATE_READY && v.fetch == NX_FETCH_OFFLINE);
    before = lists;
    bad_disk = 1;
    assert(!nx_update_choose(NX_UPDATE_ITSELF, 1) && nx_update_look().choice == NX_UPDATE_NO && lists == before);
    next_start(7200, NX_UPDATE_ITSELF);
    assert(lists == before);
    forget();
    answer = bad_disk = 0;
    mods[3].state = NX_GET_UPDATE;
    open_there = 1;
    v = next_start(7200, NX_UPDATE_ITSELF);
    assert(!opens);
    open_used = 1;
    static const nx_update_choice all[] = {NX_UPDATE_ITSELF, NX_UPDATE_ASK};
    for (int i = 0; i < 2; ++i) {
        v = next_start(7200, all[i]);
        assert(opens == i + 1 && !archives_loaded() && !installs && mods[3].state == NX_GET_UPDATE);
        assert(v.asks == 1 && !v.mods && !v.names[0] && !nx_update_asks(&q));
    }
    nx_update_yes(own);
    rested();
    assert(!archives_loaded() && !installs);
    open_answer = NX_FETCH_UNSAFE;
    nx_update_now();
    v = rested();
    assert(nx_job_look().others == NX_JOB_OTHERS_FAILED);
    assert(v.state == NX_UPDATE_RESTING && v.others_fetch == NX_FETCH_UNSAFE && !v.asks && !v.fetch && !v.error);
    mods[1].state = NX_GET_UPDATE;
    nx_update_now();
    v = rested();
    assert(v.state == NX_UPDATE_OUT && v.others_fetch && v.mods == 1 && !strcmp(v.names, "Mod 1"));
    nx_update_yes(v.version);
    v = rested();
    assert(v.state == NX_UPDATE_READY && v.others_fetch && installs == 1 && !archives[MOD + 3]);
    mods[1].state = NX_GET_SAME;
    open_answer = 0;
    nx_update_now();
    v = rested();
    assert(!v.others_fetch && v.asks == 1);
    forget();
    open_there = 0;
    v = next_start(7200, NX_UPDATE_ITSELF);
    assert(installs == 1 && archives_loaded() == 1);
    nx_update_end();
    nx_job_end();
    puts("get: updates pass");
    return 0;
}
