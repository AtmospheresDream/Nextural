#include "nx_job.h"
#include "nx_update.h"

#include <stdio.h>
#include <string.h>
#include <time.h>
#ifdef _WIN32
#include <windows.h>
#endif

enum { HOUR = 3600, SOON = 300, RESTS = 400 };

void nx_log(const char *fmt, ...) __attribute__((format(printf, 1, 2)));

static struct {
    char game[4096];
    int self, there, fresh, running, waits, told, later;
    int64_t until;
    nx_update_how how;
    nx_update_notes notes;
    nx_job_order next;
    nx_job_news news;
    nx_get_build now, ready;
    nx_get_nextural finished, beta;
} up;

static int newer(nx_get_build v) { return nx_job_rank(v, up.now) > 0; }

static int save(void)
{
    nx_get_error error = nx_update_write(up.game, &up.notes);
    if (error)
        nx_log("updates: could not write nextural/update.txt (%d)", error);
    return !error;
}

static int expired(void)
{
    if (up.told && (int64_t)time(NULL) >= up.until) {
        up.told = 0;
        up.finished = up.beta = (nx_get_nextural){0};
        up.news.out = up.news.asks = 0;
        up.news.error = NX_GET_STALE;
        up.news.at = NX_JOB_THE_LIST;
    }
    return up.news.error == NX_GET_STALE;
}

static void finish(void)
{
    up.running = 0;
    up.news = *nx_job_told();
    if (up.news.at == NX_JOB_THE_LIST && up.news.fetch == NX_FETCH_OFFLINE) {
        up.notes.asked = (int64_t)time(NULL) - HOUR + SOON;
        save();
    }
    if (nx_job_any(up.news.ready)) {
        up.ready = up.news.ready;
        if (nx_job_rank(up.ready, up.now))
            up.notes.failed[0] = 0;
    } else if (up.news.handed && !nx_job_rank(up.ready, up.now))
        up.ready = (nx_get_build){0};
    if (!up.news.whole)
        return;
    up.until = up.news.until;
    up.told = up.news.error != NX_GET_STALE;
    up.finished = up.told ? up.news.finished : (nx_get_nextural){0};
    up.beta = up.told ? up.news.beta : (nx_get_nextural){0};
}

static void run(nx_job_order order)
{
    order.alone = up.how == NX_UPDATE_ALONE;
    order.self = up.self;
    memcpy(order.failed, up.notes.failed, sizeof order.failed);
    if (up.running && !nx_job_look().updating)
        finish();
    up.next = order;
    up.waits = !nx_job_update(&order);
    up.running |= !up.waits;
}

static nx_job_order look_only(void)
{
    int itself = up.notes.choice == NX_UPDATE_ITSELF;
    return (nx_job_order){.load = itself, .itself = itself};
}

static const nx_get_nextural *out(void)
{
    if (!up.self || up.news.error == NX_GET_STALE)
        return NULL;
    if (newer(up.finished.version))
        return &up.finished;
    return !up.notes.no_betas && newer(up.beta.version) ? &up.beta : NULL;
}

static int is_failed(nx_get_build v)
{
    char name[NX_UPDATE_NAME_MAX + 1];
    return !strcmp(nx_job_name(name, v), up.notes.failed);
}

static int passed(nx_get_build v) { return v.beta && nx_job_rank(v, up.notes.passed) <= 0; }

static void due(void)
{
    int64_t now = (int64_t)time(NULL), before = up.notes.asked;
    nx_job_order order = look_only();
    if (up.notes.choice == NX_UPDATE_NO)
        return;
    order.kept = before > now - HOUR && before <= now;
    if (!order.kept) {
        up.notes.asked = now;
        if (!save())
            return;
    }
    run(order);
}

static void rest(void)
{
#ifdef _WIN32
    Sleep(5);
#else
    nanosleep(&(struct timespec){0, 5000000}, NULL);
#endif
}

static void ask_without_menu(void)
{
    char s[256], name[NX_UPDATE_NAME_MAX + 1];
    const nx_get_nextural *o;
    run((nx_job_order){.kept = 1});
    for (int i = 0; nx_job_look().updating && i < RESTS; ++i)
        rest();
    if (nx_job_look().updating)
        return;
    finish();
    o = out();
    if (!o || o->version.beta || is_failed(o->version))
        return;
    snprintf(s, sizeof s, "This version of the game is new to Nextural %s, so the game runs without mods.\n\n"
                          "Nextural %s is out. Update now?", NX_VERSION, nx_job_name(name, o->version));
    if (nx_again_box(s))
        nx_update_yes(o->version);
}

void nx_update_start(const char *game, int self, nx_update_how how)
{
    snprintf(up.game, sizeof up.game, "%s", game);
    up.self = self;
    up.how = how;
    up.now = nx_job_build(NX_VERSION);
}

void nx_update_reached(int quiet)
{
    nx_get_error error = up.self ? nx_update_works(up.game, NX_VERSION) : NX_GET_OK;
    if (error)
        nx_log("updates: could not write nextural/tries.txt (%d)", error);
    if (quiet || up.how == NX_UPDATE_QUIET || !nx_job_ready() || !nx_job_any(up.now))
        return;
    if (nx_update_read(&up.notes, up.game))
        return;
    if (!up.self)
        up.notes.failed[0] = 0;
    up.there = 1;
    nx_job_place(up.game);
    if (up.self && strcmp(up.notes.ran, NX_VERSION)) {
        nx_get_build ran = nx_job_build(up.notes.ran);
        up.fresh = nx_job_any(ran) && !newer(ran);
        snprintf(up.notes.ran, sizeof up.notes.ran, "%s", NX_VERSION);
        save();
    }
    if (up.how == NX_UPDATE_ALONE && up.notes.choice == NX_UPDATE_ASK)
        ask_without_menu();
    if (!up.running && !up.waits)
        due();
}

void nx_update_end(void) { nx_job_end(); }

int nx_update_there(void) { return up.there; }

int nx_update_choose(nx_update_choice choice, int betas)
{
    int more = choice == NX_UPDATE_ITSELF && up.notes.choice != choice;
    up.notes.choice = choice;
    up.notes.no_betas = !betas;
    if (!save()) {
        up.notes.choice = NX_UPDATE_NO;
        nx_job_manual();
        return 0;
    }
    if (choice != NX_UPDATE_ITSELF)
        nx_job_manual();
    if (more || !up.told)
        due();
    return 1;
}

void nx_update_now(int for_friend)
{
    if (!up.there)
        return;
    up.notes.asked = (int64_t)time(NULL);
    save();
    run(for_friend ? (nx_job_order){0} : look_only());
}

void nx_update_yes(nx_get_build version)
{
    up.later = 1;
    up.notes.asked = (int64_t)time(NULL);
    if (passed(version) && nx_job_rank(version, up.now))
        up.notes.passed = (nx_get_build){0};
    save();
    run((nx_job_order){.load = 1, .want = version});
}

void nx_update_later(void) { up.later = 1; }

void nx_update_pass(nx_get_build version)
{
    if (expired())
        return;
    up.later = 1;
    up.notes.passed = version;
    save();
}

static int runs_here(nx_get_build v)
{
    static const nx_get_build first_for_vista = {{1, 1, 0}, 5};
    return nx_windows() >= NX_WINDOWS_8 || nx_job_rank(v, first_for_vista) >= 0;
}

static nx_get_build behind(void)
{
    nx_get_build v = up.finished.version;
    return up.self && up.now.beta && !newer(v) && runs_here(v) ? v : (nx_get_build){0};
}

int nx_update_beta(nx_update_view *v)
{
    if (expired() || !up.self || !newer(up.beta.version))
        return 0;
    v->state = NX_UPDATE_OUT;
    v->version = up.beta.version;
    v->foehn = 0;
    v->passed = 0;
    memcpy(v->news, up.beta.news, sizeof v->news);
    return 1;
}

void nx_update_back(void)
{
    if (expired())
        return;
    nx_get_build to = behind();
    if (!nx_job_any(to))
        return;
    nx_update_pass(newer(up.beta.version) ? up.beta.version : up.now);
    nx_update_yes(to);
}

int nx_update_asks(nx_update_view *q)
{
    const nx_get_nextural *o;
    *q = nx_update_look();
    if (!up.there || up.later || up.running || up.waits || !up.told || nx_job_any(up.ready) ||
        up.notes.choice == NX_UPDATE_NO || up.news.error == NX_GET_STALE)
        return 0;
    o = out();
    if (o && (is_failed(o->version) || passed(o->version))) {
        o = NULL;
        if (!q->foehn)
            q->version = (nx_get_build){0};
        q->news[0] = 0;
    }
    return o && o->version.beta ? 1 : up.notes.choice == NX_UPDATE_ASK && (o || up.news.out || q->foehn);
}

nx_update_view nx_update_look(void)
{
    nx_update_view v = {.choice = up.notes.choice, .self = up.self, .fresh = up.fresh};
    nx_job_view j = nx_job_look();
    const nx_get_nextural *o;
    if (!up.there)
        return v;
    if (up.running && !j.updating)
        finish();
    expired();
    if (up.waits && up.next.itself && up.notes.choice != NX_UPDATE_ITSELF)
        up.waits = 0;
    if (up.waits && !j.busy) {
        run(up.next);
        j = nx_job_look();
    }
    o = out();
    v.choice = up.notes.choice;
    v.betas = !up.notes.no_betas;
    v.beta = up.now.beta;
    v.told = up.told;
    v.back = behind();
    v.finished = nx_job_any(up.finished.version);
    v.stuck = v.finished && !runs_here(up.finished.version);
    v.passed = o && passed(o->version);
    if (v.passed && (up.news.out || up.news.waiting || up.news.foehn))
        o = NULL;
    memcpy(v.failed, up.notes.failed, sizeof v.failed);
    v.asks = up.news.asks;
    if (up.running || up.waits) {
        v.state = up.running && j.at != NX_JOB_THE_LIST ? NX_UPDATE_LOADING : NX_UPDATE_ASKING;
        return v;
    }
    v.fetch = up.news.fetch;
    v.others_fetch = up.news.others_fetch;
    v.error = up.news.error;
    v.at = up.news.at;
    v.made = up.news.made;
    v.unpacked = up.news.unpacked;
    memcpy(v.failed_mod, up.news.failed_mod, sizeof v.failed_mod);
    int ready = nx_job_any(up.ready);
    v.foehn = ready ? !nx_job_rank(up.ready, up.now) : !o && up.told && up.news.foehn;
    int available = o || up.news.out || v.foehn;
    v.mods = ready || !available ? up.news.waiting : up.news.out;
    memcpy(v.names, up.news.names, sizeof v.names);
    if (ready)
        v.version = up.ready;
    else if (v.foehn)
        v.version = up.now;
    else if (o) {
        v.version = o->version;
        memcpy(v.news, o->news, sizeof v.news);
    }
    v.state = ready                      ? NX_UPDATE_READY
              : v.fetch || v.error       ? NX_UPDATE_FAILED
              : available                ? NX_UPDATE_OUT
              : up.news.waiting          ? NX_UPDATE_READY
              : v.others_fetch           ? NX_UPDATE_RESTING
              : up.told && !up.news.asks ? NX_UPDATE_NEWEST
                                         : NX_UPDATE_RESTING;
    return v;
}
