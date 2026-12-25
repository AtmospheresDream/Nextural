#include "nx_job.h"
#include "nx_update.h"

#include <stdio.h>
#include <string.h>
#include <time.h>

enum { HOUR = 3600 };
enum { NOT_YET, SOON, BY_HAND };

void nx_log(const char *fmt, ...) __attribute__((format(printf, 1, 2)));

static struct {
    char game[4096];
    int self, there, fresh, running, wish, told, ready;
    nx_update_how how;
    nx_update_notes notes;
    nx_job_news news;
} up;

static int newer(nx_get_version v) { return nx_job_compare(v, nx_job_version(NX_VERSION)) > 0; }

static int save(void)
{
    nx_get_error error = nx_update_write(up.game, &up.notes);
    if (error)
        nx_log("updates: could not write nextural/update.txt (%d)", error);
    return !error;
}

static void finish(void)
{
    nx_get_version out = {0};
    up.running = 0;
    up.news = *nx_job_told();
    if (!up.news.whole)
        return;
    if (up.self && newer(nx_job_list()->nextural.version))
        out = nx_job_list()->nextural.version;
    up.told = 1;
    up.ready = up.news.ready;
    if (up.ready)
        up.notes.failed[0] = 0;
    if (memcmp(&out, &up.notes.out, sizeof out)) {
        up.notes.out = out;
        save();
    }
}

static void run(int how)
{
    nx_job_order order = {.load = how == BY_HAND || up.notes.choice == NX_UPDATE_ITSELF,
                          .alone = up.how == NX_UPDATE_ALONE,
                          .self = up.self};
    if (how != BY_HAND)
        memcpy(order.failed, up.notes.failed, sizeof order.failed);
    if (up.running && !nx_job_look().updating)
        finish();
    up.wish = nx_job_update(&order) ? NOT_YET : how;
    up.running |= !up.wish;
}

static void due(int known)
{
    int64_t now = (int64_t)time(NULL), before = up.notes.asked;
    int asks = up.notes.choice == NX_UPDATE_ITSELF ||
               (up.notes.choice == NX_UPDATE_TELL && up.how == NX_UPDATE_MENU);
    if (!asks || (!known && now >= before && now - before < HOUR))
        return;
    up.notes.asked = now;
    if (save())
        run(SOON);
}

void nx_update_start(const char *game, int self, nx_update_how how)
{
    snprintf(up.game, sizeof up.game, "%s", game);
    up.self = self;
    up.how = how;
}

void nx_update_reached(int quiet)
{
    nx_get_error error = up.self ? nx_update_works(up.game, NX_VERSION) : NX_GET_OK;
    if (error)
        nx_log("updates: could not write nextural/tries.txt (%d)", error);
    if (quiet || up.how == NX_UPDATE_QUIET || !nx_job_ready() || NX_VERSION[strspn(NX_VERSION, "0123456789.")])
        return;
    if (nx_update_read(&up.notes, up.game))
        return;
    up.there = 1;
    nx_job_place(up.game);
    if (up.self && strcmp(up.notes.ran, NX_VERSION)) {
        up.fresh = up.notes.ran[0] && nx_job_compare(nx_job_version(up.notes.ran), nx_job_version(NX_VERSION)) < 0;
        snprintf(up.notes.ran, sizeof up.notes.ran, "%s", NX_VERSION);
        save();
    }
    due(0);
}

void nx_update_end(void) { nx_job_end(); }

int nx_update_there(void) { return up.there; }

int nx_update_choose(nx_update_choice choice)
{
    int more = choice == NX_UPDATE_ITSELF && up.notes.choice == NX_UPDATE_TELL;
    up.notes.choice = choice;
    if (!save()) {
        up.notes.choice = NX_UPDATE_NO;
        return 0;
    }
    due(more);
    return 1;
}

void nx_update_now(void)
{
    if (!up.there)
        return;
    up.notes.asked = (int64_t)time(NULL);
    save();
    run(BY_HAND);
}

nx_update_view nx_update_look(void)
{
    nx_update_view v = {.choice = up.notes.choice, .self = up.self, .fresh = up.fresh};
    nx_job_view j = nx_job_look();
    int out;
    if (!up.there)
        return v;
    if (up.running && !j.updating)
        finish();
    if (up.wish && !j.busy) {
        run(up.wish);
        j = nx_job_look();
    }
    out = up.self && newer(up.notes.out);
    v.choice = up.notes.choice;
    memcpy(v.failed, up.notes.failed, sizeof v.failed);
    v.asks = up.news.asks;
    if (up.running || up.wish) {
        v.state = up.running && j.at != NX_JOB_THE_LIST ? NX_UPDATE_LOADING : NX_UPDATE_ASKING;
        return v;
    }
    v.fetch = up.news.fetch;
    v.error = up.news.error;
    v.at = up.news.at;
    if (out)
        v.version = up.notes.out;
    else
        v.mods = up.news.waiting ? up.news.waiting : up.news.out;
    v.state = up.ready && out            ? NX_UPDATE_READY
              : v.fetch || v.error       ? NX_UPDATE_FAILED
              : out                      ? NX_UPDATE_OUT
              : up.news.waiting          ? NX_UPDATE_READY
              : up.news.out              ? NX_UPDATE_OUT
              : up.told && !up.news.asks ? NX_UPDATE_NEWEST
                                         : NX_UPDATE_RESTING;
    return v;
}
