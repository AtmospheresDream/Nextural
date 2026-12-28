#define NX_LUAU_NET_NAMESPACED
#include "nx_state.h"

#include <assert.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>

nx_runtime nx;
static nx_ctx ctx = {.build = 9007, .in_level = 1};
static int32_t clock_step, end_flag, console, skill;
static uint8_t demo, debug;
static int team, finished, reasons;
static nx_mod_record mod;
static unsigned char *file, *temp;
static char path[241];
static size_t length, written;
static int deny;
static int missing;
static int flushed;
static int dead;

int nx_luau_handles(const nx_luau *host, size_t slot, nx_luau_event_kind kind)
{
    (void)host;
    return !slot && kind == NX_EV_MAP_START;
}

static void flush(void *user)
{
    (void)user;
    ++flushed;
}

int nx_main_thread(void) { return 1; }
int nx_session_state(void) { return team; }
nx_mod_record *nx_slot(int slot) { return slot ? NULL : &mod; }
int nx_script_stopped(int slot) { return slot != 0; }
void nx_log(const char *s, ...) { assert(s); }
int nx_hook_ok(const char *s) { return !missing || strcmp(s, "run.finish"); }
uint32_t nx_addr_of(const char *s)
{
    if (!strcmp(s, "game.map_time")) return (uint32_t)(uintptr_t)&clock_step;
    if (!strcmp(s, "level.end")) return (uint32_t)(uintptr_t)&end_flag;
    if (!strcmp(s, "console.open")) return (uint32_t)(uintptr_t)&console;
    if (!strcmp(s, "game.demo")) return (uint32_t)(uintptr_t)&demo;
    if (!strcmp(s, "game.debug")) return (uint32_t)(uintptr_t)&debug;
    return (uint32_t)(uintptr_t)&skill;
}
void *nx_engine_gd_global(uint32_t p, uint32_t n, int write)
{
    assert(!write && (n == 1 || n == 4));
    return (void *)(uintptr_t)p;
}
void nx_event(nx_luau_event_kind kind, const char *name, double num, int flag)
{
    assert(kind == NX_EV_RUN_FINISH && !strcmp(name, nx.map));
    assert(num == nx.api.steps(NULL));
    ++finished;
    assert(flushed == finished);
    reasons = flag;
}

static int get(void *user, nx_game_ent *e)
{
    (void)user;
    *e = (nx_game_ent){4, 1};
    return 1;
}
static int alive(void *user, uint32_t id)
{
    (void)user;
    assert(id == 4);
    return !dead;
}
static int pose(void *user, uint32_t id, float v[3])
{
    (void)user;
    assert(id == 4);
    v[0] = (float)clock_step;
    v[1] = (float)-clock_step;
    v[2] = 7;
    return 1;
}
static int locked;
void *nx_file_lock(const char *p)
{
    assert(!locked && strstr(p, ".nxg.lock"));
    locked = 1;
    return &locked;
}
void nx_file_unlock(void *lock)
{
    assert(lock == &locked && locked);
    locked = 0;
}
int nx_file_missing(const char *p) { return !file || strcmp(path, p); }
int nx_file_read(const char *p, size_t cap, unsigned char **data, size_t *len)
{
    if (nx_file_missing(p) || length > cap)
        return 0;
    *data = malloc(length);
    assert(*data);
    memcpy(*data, file, length);
    *len = length;
    return 1;
}
static int remove_temp(void *u, const char *p)
{
    (void)u;
    assert(locked && strcmp(p, path));
    free(temp);
    temp = NULL;
    return 1;
}
static int write_temp(void *u, const char *p, const void *data, size_t len)
{
    (void)u;
    assert(locked && strcmp(p, path) && !temp);
    temp = malloc(len);
    assert(temp);
    memcpy(temp, data, len);
    written = len;
    return 1;
}
static int replace(void *u, const char *from, const char *to)
{
    (void)u;
    assert(locked && temp && strcmp(from, to) && !strncmp(to, "modsaves/racer/", 15));
    if (deny)
        return 0;
    free(file);
    file = temp;
    temp = NULL;
    length = written;
    strcpy(path, to);
    return 1;
}
const nx_save_io nx_file_io = {NULL, remove_temp, write_temp, replace};

static void start(int menu, int load, const char *map)
{
    if (menu)
        nx_run_menu(NULL);
    nx_run_prepare();
    nx_run_bytes("data/map/map_test/map.mdx4", map, strlen(map));
    nx_run_bytes("data/map/map_test/map.zone", "zone", 4);
    end_flag = 0;
    clock_step = load ? 38 : 0;
    nx_run_start(load);
}

static void steps(int n)
{
    nx_run_started();
    for (int i = 0; i < n; ++i) {
        ++clock_step;
        nx_run_step(NULL);
    }
}

static void finish(int flag)
{
    end_flag = flag;
    nx_run_finish(NULL);
    nx_run_finish(NULL);
}

static void late_exit(int best, int prior)
{
    size_t kept = length;
    int before = finished;
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, 120, best) == prior);
    steps(20);
    dead = 1;
    steps(2);
    dead = 0;
    finish(1);
    assert(finished == before + 1 && nx.api.steps(NULL) == 22);
    assert(length == kept && !strcmp(nx.api.ghost_status(NULL, 0), "invalid"));
}

static void marker(const char *name, int byte)
{
    FILE *f = fopen(name, "wb");
    assert(f && fputc(byte, f) == byte && !fclose(f));
}

static void custom_files(const char *mesh, const char *zone)
{
    nx_run_menu(NULL);
    nx_run_prepare();
    nx_run_bytes("custom/map_trial/map.mdx4", mesh, mesh ? 1 : 0);
    if (zone)
        nx_run_bytes(zone, NULL, 0);
}

static int custom_race(void)
{
    clock_step = 0;
    nx_run_start(0);
    return nx.api.race(NULL, 0, 120, 1);
}

static int custom(const char *mesh, const char *zone)
{
    custom_files(mesh, zone);
    return custom_race();
}

static void two_writers(void)
{
    start(1, 0, "shared");
    assert(nx.api.race(NULL, 0, 120, 1) == 0);
    steps(40);
    finish(1);
    unsigned char *faster = file;
    size_t bytes = length;
    file = NULL;
    start(1, 0, "shared");
    assert(nx.api.race(NULL, 0, 120, 1) == 0);
    steps(90);
    finish(1);
    start(1, 0, "shared");
    assert(nx.api.race(NULL, 0, 120, 1) == 90);
    free(file);
    file = faster;
    length = bytes;
    steps(70);
    finish(1);
    assert(!strcmp(nx.api.ghost_status(NULL, 0), "kept"));
    start(1, 0, "shared");
    assert(nx.api.race(NULL, 0, 120, 1) == 40);
    file[0] ^= 1;
    steps(20);
    finish(1);
    assert(!strcmp(nx.api.ghost_status(NULL, 0), "error") && length == bytes);
}

static void with_friends(void)
{
    size_t kept = length;
    float p[3], a[3];
    start(1, 0, "shared");
    assert(nx.api.race(NULL, 0, 120, 0) == 0);
    steps(8);
    finish(1);
    kept = length;
    nx_run_leave("exit");
    assert(nx.practice);
    team = NX_LNET_JOINED;
    nx_run_session(0);
    assert(!nx.practice);
    start(1, 0, "shared");
    assert(nx.api.race(NULL, 0, 120, 0) < 0 && !nx.practice);
    assert(!nx.api.ghost_pose(NULL, 0, 1, p, a) && !strcmp(nx.api.ghost_status(NULL, 0), "off"));
    steps(4);
    nx_run_leave("load");
    start(0, 0, "shared");
    assert(nx.api.race(NULL, 0, 120, 0) < 0 && !nx.api.steps(NULL));
    steps(3);
    finish(1);
    assert(reasons == (1 | NX_RUN_SESSION | NX_RUN_JUMP) && length == kept);
    nx_run_leave("load");
    start(1, 0, "shared");
    steps(3);
    team = 0;
    steps(3);
    finish(1);
    assert(reasons == (1 | NX_RUN_SESSION) && length == kept);
    nx_run_leave("exit");
    start(1, 0, "shared");
    assert(nx.api.race(NULL, 0, 120, 0) == 8);
    nx_run_session(1);
    assert(nx.practice);
    steps(3);
    finish(1);
    assert(reasons == (1 | NX_RUN_PRACTICE | NX_RUN_SESSION) && length == kept);
    nx_run_leave("exit");
    start(1, 0, "shared");
    assert(nx.api.race(NULL, 0, 120, 0) == 8);
    steps(3);
    nx_run_leave("load");
    start(0, 1, "shared");
    assert(nx.api.race(NULL, 0, 120, 0) < 0);
    steps(3);
    finish(1);
    assert(reasons == (1 | NX_RUN_LOAD | NX_RUN_PRACTICE) && length == kept);
    nx_run_leave("exit");
}

int main(void)
{
    nx.ctx = &ctx;
    strcpy(nx.map, "test");
    memset(nx.hash, 'a', 64);
    strcpy(mod.folder, "racer");
    mod.enabled = 1;
    nx.set.enabled_count = 1;
    size_t order = 0;
    nx.set.order = &order;
    nx.api.player_get = get;
    nx.api.ent_alive = alive;
    nx.api.flush_events = flush;
    nx.api.ent_pos = nx.api.ent_ori = pose;
    missing = 1;
    nx_runs_init();
    assert(!nx.api.steps && !nx.api.race && (nx.api.missing_events & (1u << NX_EV_RUN_FINISH)));
    missing = 0;
    nx.api.missing_events = 0;
    nx_runs_init();
    assert(nx.api.steps(NULL) < 0);
    start(0, 0, "a");
    assert(nx.api.race(NULL, 0, 120, 0) < 0);
    nx_run_leave("quit");
    start(1, 0, "a");
    demo = 1;
    assert(nx.api.steps(NULL) < 0 && nx.api.race(NULL, 0, 120, 0) < 0);
    steps(1);
    finish(1);
    assert(!finished);
    demo = 0;
    nx_run_leave("title");
    start(1, 0, "a");
    steps(120);
    finish(2);
    assert(!finished);
    finish(1);
    assert(finished == 1 && reasons == 1 && nx.api.steps(NULL) == 120);
    steps(180);
    assert(nx.api.steps(NULL) == 120);
    nx_run_leave("exit");
    start(0, 0, "b");
    steps(2);
    finish(3);
    assert(finished == 2 && reasons == 3);
    nx_run_leave("exit");
    start(1, 0, "a");
    steps(2);
    nx_run_leave("exit");
    assert(finished == 2);
    start(0, 0, "a");
    steps(1);
    finish(5);
    assert((reasons & NX_RUN_JUMP) && (reasons & 7) == 5);
    start(0, 1, "a");
    steps(1);
    finish(1);
    assert((reasons & NX_RUN_LOAD) && nx.api.steps(NULL) == 1);
    start(1, 0, "a");
    console = 1;
    nx_run_poll();
    console = 0;
    ++skill;
    ++clock_step;
    steps(3);
    finish(1);
    assert((reasons & NX_RUN_CONSOLE) && (reasons & NX_RUN_RULES) && (reasons & NX_RUN_GAP));
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, 120, 1) == 0);
    assert(nx.api.race(NULL, 0, 120, 1) < 0);
    steps(120);
    assert(nx.api.race(NULL, 0, 120, 1) < 0);
    finish(5);
    assert((reasons & NX_RUN_PRACTICE) && file && nx.practice);
    size_t best = length;
    late_exit(1, 120);
    nx_run_leave("death");
    start(0, 0, "a");
    assert(nx.api.race(NULL, 0, 120, 1) == 120);
    nx.api.mark_run(NULL, NX_RUN_RULES);
    steps(1);
    assert(!strcmp(nx.api.ghost_status(NULL, 0), "recording"));
    nx.api.mark_run(NULL, NX_RUN_MOVED);
    steps(1);
    finish(1);
    assert(length == best && !strcmp(nx.api.ghost_status(NULL, 0), "invalid"));
    assert(reasons == (1 | NX_RUN_RULES | NX_RUN_PRACTICE));
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, 121, 1) == 120);
    steps(121);
    finish(1);
    assert(length == best && !strcmp(nx.api.ghost_status(NULL, 0), "kept"));
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, 119, 1) < 0);
    steps(2);
    finish(1);
    assert(length == best && !strcmp(nx.api.ghost_status(NULL, 0), "error"));
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, 120, 1) == 120);
    steps(1);
    nx_run_leave("death");
    assert(length == best && nx.api.steps(NULL) < 0);
    start(0, 0, "a");
    assert(nx.api.race(NULL, 0, 120, 1) == 120);
    console = 1;
    steps(2);
    console = 0;
    finish(1);
    assert(length == best && !strcmp(nx.api.ghost_status(NULL, 0), "invalid"));
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, 120, 1) == 120);
    float p[3], a[3];
    for (int i = 1; i <= 120; ++i) {
        steps(1);
        assert(nx.api.ghost_pose(NULL, 0, 0, p, a));
        assert(p[0] == (float)i && p[2] == 7 && a[1] == -p[0]);
    }
    steps(1);
    assert(!nx.api.ghost_pose(NULL, 0, 0, p, a));
    finish(1);
    assert(length == best && !strcmp(nx.api.ghost_status(NULL, 0), "full"));
    start(1, 0, "b");
    assert(nx.api.race(NULL, 0, 120, 1) == 0);
    start(1, 0, "a");
    ++skill;
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, 120, 1) == 0);
    --skill;
    nx.hash[0] = 'b';
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, 120, 1) == 0);
    nx.hash[0] = 'a';
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, 120, 1) == 120);
    steps(2);
    team = 1;
    assert(!nx.api.ghost_pose(NULL, 0, 1, p, a));
    nx_run_poll();
    team = 0;
    finish(3);
    assert(length == best && (reasons & NX_RUN_SESSION));
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, 120, 1) == 120);
    steps(20);
    team = NX_LNET_HOSTING;
    nx_run_poll();
    nx_run_leave("load");
    start(0, 1, "a");
    assert(nx.api.race(NULL, 0, 120, 1) < 0 && !nx.practice);
    assert(!strcmp(nx.api.ghost_status(NULL, 0), "off"));
    steps(1);
    finish(1);
    assert(reasons == (1 | NX_RUN_LOAD | NX_RUN_SESSION));
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, 120, 1) < 0 && !nx.practice);
    team = 0;
    start(0, 1, "a");
    assert(nx.api.race(NULL, 0, 120, 1) < 0);
    assert(nx.practice);
    steps(2);
    finish(1);
    assert((reasons & NX_RUN_PRACTICE) && (reasons & NX_RUN_LOAD));
    nx_run_leave("exit");
    start(0, 0, "b");
    assert(nx.practice);
    start(1, 0, "a");
    assert(!nx.practice);
    start(0, 1, "a");
    assert(!nx.practice);
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, 120, 1) == 120);
    deny = 1;
    steps(3);
    finish(3);
    deny = 0;
    assert(length == best && !temp);
    file[length - 1] ^= 1;
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, 120, 1) < 0);
    file[length - 1] ^= 1;
    --length;
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, 120, 1) < 0);
    ++length;
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, 120, 1) == 120);
    steps(119);
    finish(1);
    assert(length < best);
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, 120, 0) == 0);
    steps(4);
    finish(1);
    assert(strstr(path, "/last-"));
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, 120, 0) == 4);
    steps(30);
    finish(1);
    assert(!strcmp(nx.api.ghost_status(NULL, 0), "saved"));
    late_exit(0, 30);
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, 120, 0) == 30);
    ++clock_step;
    steps(1);
    finish(1);
    assert((reasons & NX_RUN_GAP) && !strcmp(nx.api.ghost_status(NULL, 0), "invalid"));
    nx_run_leave("exit");
    start(1, 0, "a");
    nx.api.mark_run(NULL, NX_RUN_PRACTICE);
    nx.api.mark_run(NULL, NX_RUN_RULES);
    steps(2);
    finish(1);
    assert(reasons == (1 | NX_RUN_PRACTICE | NX_RUN_RULES) && nx.practice);
    nx_run_leave("exit");
    start(1, 0, "a");
    assert(!nx.practice && nx.api.race(NULL, 0, NX_GHOST_STEPS + 1, 0) < 0);
    assert(nx.api.race(NULL, 0, NX_GHOST_STEPS, 0) == 30);
    steps(NX_GHOST_STEPS);
    finish(1);
    assert(length == 2160072 && !strcmp(nx.api.ghost_status(NULL, 0), "saved"));
    start(1, 0, "a");
    assert(nx.api.race(NULL, 0, NX_GHOST_STEPS, 0) == NX_GHOST_STEPS);
    assert(nx.api.ghost_pose(NULL, 0, NX_GHOST_STEPS, p, a) && p[0] == NX_GHOST_STEPS);
    ++skill;
    steps(1);
    finish(1);
    assert(length == 2160072 && (reasons & NX_RUN_RULES));
    nx_run_leave("exit");
    two_writers();
    with_friends();
    assert(!mkdir("custom", 0700) && !mkdir("custom/map_trial", 0700));
    const char *zone = "custom/map_trial/map.zone";
    marker("custom/map_trial/map.mdx4", 'm');
    marker(zone, 'a');
    assert(custom(NULL, zone) == 0);
    steps(5);
    finish(1);
    assert(custom("m", zone) == 5);
    marker(zone, 'b');
    assert(custom("m", zone) == 0);
    marker(zone, 'a');
    const char *mover = "custom/map_trial/mover.script";
    custom_files("m", zone);
    nx_run_bytes(mover, "", 0);
    assert(custom_race() == 0);
    steps(3);
    finish(1);
    FILE *empty = fopen(mover, "wb");
    assert(empty && !fclose(empty));
    custom_files("m", zone);
    nx_run_bytes(mover, NULL, 0);
    assert(custom_race() == 3);
    custom_files("m", zone);
    nx_run_bytes("custom/map_trial/light.script", NULL, 0);
    assert(custom_race() < 0);
    custom_files("m", NULL);
    nx_run_bytes(zone, "", 0);
    assert(custom_race() < 0);
    custom_files("m", zone);
    nx_run_bytes("custom/map_trial/map.mdx4", "", 0);
    assert(custom_race() < 0);
    assert(custom("m", NULL) < 0);
    assert(custom("m", "custom/../custom/map_trial/map.zone") < 0);
    FILE *large = fopen(zone, "wb");
    assert(large && !fseek(large, (long)NX_VFS_FILE_SIZE_MAX, SEEK_SET));
    assert(fputc('x', large) == 'x' && !fclose(large));
    assert(custom("m", zone) < 0);
    nx_run_leave("quit");
    free(file);
    puts("runs: finish, flags, replay and file checks passed");
    return 0;
}
