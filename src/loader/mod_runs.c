#define NX_LUAU_NET_NAMESPACED
#include "nx_state.h"
#include "engine_gamedata.h"
#include "nx_sha256.h"
#include <limits.h>
#include <stdlib.h>
#include <string.h>

static const struct {
    const char *id;
    unsigned bytes;
} rules[] = {{"game.skill", 4}, {"skill.state_ratio", 4}, {"skill.auto_respawn", 1},
             {"skill.max_creep", 4}, {"skill.burn_damage", 4}, {"skill.no_item_drop", 1},
             {"skill.player_hurt", 4}, {"skill.player_dmg", 4}, {"skill.boss_health_ratio", 4},
             {"skill.boss_skill", 4}, {"skill.run_and_gun", 1}};

static const int32_t *ticks, *finish_flag, *console;
static const uint8_t *demo, *debug;
static const void *setting[NX_COUNT(rules)];
static int ready, menu_start, carried;
static struct {
    int active, starting, done, origin, steps, flags, interrupted;
    uint32_t initial[NX_COUNT(rules)];
} run;

static void mark(void *ctx, int reason)
{
    (void)ctx;
    if (run.active && !run.done) {
        if (reason == NX_RUN_MOVED) {
            run.interrupted = 1;
            reason = NX_RUN_RULES;
        }
        run.flags |= reason;
        if (reason & NX_RUN_PRACTICE)
            nx.practice = 1;
    }
}

static int steps(void *ctx)
{
    (void)ctx;
    return run.active && !*demo ? run.steps : -1;
}

#include "mod_ghost.inc"

void nx_runs_init(void)
{
    ticks = nx_engine_gd_global(nx_addr_of("game.map_time"), 4, 0);
    finish_flag = nx_engine_gd_global(nx_addr_of("level.end"), 4, 0);
    console = nx_engine_gd_global(nx_addr_of("console.open"), 4, 0);
    demo = nx_engine_gd_global(nx_addr_of("game.demo"), 1, 0);
    debug = nx_engine_gd_global(nx_addr_of("game.debug"), 1, 0);
    ready = ticks && finish_flag && console && demo && debug && nx_hook_ok("run.menu") &&
            nx_hook_ok("run.step") && nx_hook_ok("run.finish") && nx_hook_ok("save.loaded") &&
            nx_hook_ok("map.load_end");
    for (size_t i = 0; i < NX_COUNT(rules); ++i) {
        setting[i] = nx_engine_gd_global(nx_addr_of(rules[i].id), rules[i].bytes, 0);
        if (!setting[i])
            ready = 0;
    }
    if (!ready) {
        nx.api.missing_events |= 1u << NX_EV_RUN_FINISH;
        return;
    }
    nx.api.steps = steps;
    nx.api.mark_run = mark;
    nx.api.race = race;
    nx.api.ghost_pose = ghost_pose;
    nx.api.ghost_status = ghost_status;
}

void nx_run_session(int host)
{
    if (!host)
        nx.practice = 0;
    mark(NULL, NX_RUN_SESSION);
}

void nx_run_menu(nx_regs *r)
{
    (void)r;
    if (nx_main_thread())
        menu_start = 1;
}

void nx_run_prepare(void)
{
    release_tracks();
    memset(&run, 0, sizeof run);
    hashing = 0;
    for (size_t i = 0; ready && !hashing && i < nx.set.enabled_count; ++i)
        hashing = nx_luau_handles(nx.host, i, NX_EV_MAP_START);
    if (!nx_hook_ok("fs.open_read") || !nx_hook_ok("save.path"))
        hashing = 0;
    geometry = zones = 0;
    nx_sha256_init(&map_hash);
}

void nx_run_poll(void)
{
    if (!ready)
        return;
    if (*console) {
        mark(NULL, NX_RUN_CONSOLE);
        menu_start = carried = 0;
    }
    if (!run.active || run.done)
        return;
    if (nx_session_state())
        mark(NULL, NX_RUN_SESSION);
    if (*debug || nx.ctx->test_run)
        mark(NULL, NX_RUN_PRACTICE);
    for (size_t i = 0; i < NX_COUNT(rules); ++i)
        if (memcmp(setting[i], &run.initial[i], rules[i].bytes)) {
            run.interrupted = 1;
            mark(NULL, NX_RUN_RULES);
            break;
        }
}

void nx_run_start(int restored)
{
    hashing = 0;
    if (!ready)
        return;
    run.active = run.starting = 1;
    run.origin = *ticks;
    if (restored)
        run.flags |= NX_RUN_LOAD;
    else if (!menu_start && !carried)
        run.flags |= NX_RUN_JUMP;
    if (*ticks < 0 || (!restored && *ticks != 0))
        run.flags |= NX_RUN_GAP;
    if (menu_start || restored)
        nx.practice = 0;
    if (nx.practice)
        run.flags |= NX_RUN_PRACTICE;
    menu_start = carried = 0;
    for (size_t i = 0; i < NX_COUNT(rules); ++i)
        memcpy(&run.initial[i], setting[i], rules[i].bytes);
    for (size_t i = 0; i < nx.set.enabled_count; ++i) {
        const nx_mod_record *m = nx_slot((int)i);
        if (m->enabled && (m->manifest.scope == NX_MOD_GLOBAL || m->slot == nx.active_slot) &&
            m->manifest.gamedata_count)
            run.flags |= NX_RUN_RULES;
    }
    nx_run_poll();
    if (geometry && zones)
        track_key();
}

void nx_run_started(void) { run.starting = 0; }

void nx_run_leave(const char *reason)
{
    if (!strcmp(reason, "title"))
        menu_start = 0;
    carried = run.active && ((!strcmp(reason, "exit") && run.done) || !strcmp(reason, "death")) &&
              !(run.flags & (NX_RUN_LOAD | NX_RUN_JUMP | NX_RUN_CONSOLE | NX_RUN_GAP));
    run.active = hashing = 0;
    release_tracks();
}

static void check_clock(void)
{
    if ((int64_t)*ticks != (int64_t)run.origin + run.steps)
        mark(NULL, NX_RUN_GAP);
}

void nx_run_step(nx_regs *r)
{
    (void)r;
    if (!nx_main_thread() || !run.active || run.done || *demo)
        return;
    if (run.steps < INT_MAX)
        ++run.steps;
    check_clock();
    nx_run_poll();
    record_pose();
}

void nx_run_finish(nx_regs *r)
{
    (void)r;
    if (!nx_main_thread() || !run.active || run.done || *demo)
        return;
    int flag = *finish_flag;
    if (flag != 1 && flag != 3 && flag != 5)
        return;
    check_clock();
    nx_run_poll();
    if (nx.api.flush_events)
        nx.api.flush_events(nx.api.ctx);
    run.done = 1;
    save_tracks();
    nx_event(NX_EV_RUN_FINISH, nx.map, run.steps, run.flags | flag);
}
