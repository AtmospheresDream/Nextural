#include "nx_state.h"
#include "engine_gamedata.h"
#include "mod_coop_rows.h"
#include <assert.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>

nx_runtime nx;
coop_layout placements;
static uint8_t game[8], disk[8192], mesh[112] = {[4] = 1}, zone[4];
static size_t size;
static uint32_t rule, level = 8;
static int bound;

void nx_log(const char *fmt, ...) { assert(fmt); }
int nx_main_thread(void) { return 1; }
uint32_t nx_addr_of(const char *name) { return (uint32_t)(uintptr_t)(name ? &rule : NULL); }
void *nx_engine_gd_global(uint32_t p, uint32_t n, int write)
{
    assert(n && !write);
    return (void *)(uintptr_t)p;
}

const char *nx_registry_floor(const nx_registry *r, const char *map, uint32_t *seed, uint32_t *floor)
{
    (void)r;
    *seed = 5;
    *floor = level;
    return map;
}

nx_vfs_err nx_vfs_path_normalize(const char *in, size_t len, unsigned flags, char out[NX_VFS_PATH_MAX + 1])
{
    assert(flags == NX_VFS_FILE && len <= NX_VFS_PATH_MAX);
    strcpy(out, in);
    return NX_VFS_OK;
}

nx_save_context nx_save_current(void) { return (nx_save_context){"field", "field"}; }
int nx_slot_path(int slot, char out[241])
{
    assert(slot == 3);
    strcpy(out, "slot3.sav");
    return 1;
}

int nx_file_read(const char *path, size_t cap, unsigned char **data, size_t *len)
{
    int rows = !strcmp(path, "slot3.rows");
    assert(rows || !strcmp(path, "slot3.sav"));
    *len = rows ? size : sizeof game;
    if (!*len || *len > cap)
        return 0;
    *data = malloc(*len);
    assert(*data);
    memcpy(*data, rows ? disk : game, *len);
    return 1;
}

static int leftover = 1;
static int remove_temp(void *ctx, const char *path)
{
    assert(!ctx && !strcmp(path, "slot3.rows.tmp"));
    leftover = 0;
    return 1;
}

static int temp(void *ctx, const char *path, const void *data, size_t len)
{
    assert(!ctx && !strcmp(path, "slot3.rows.tmp") && len <= sizeof disk);
    assert(!leftover);
    size = len;
    memcpy(disk, data, len);
    return 1;
}

static int publish(void *ctx, const char *from, const char *to)
{
    return !ctx && !strcmp(from, "slot3.rows.tmp") && !strcmp(to, "slot3.rows");
}
const nx_save_io nx_file_io = {NULL, remove_temp, temp, publish};

int coop_actor_at(unsigned i, nx_actor *a)
{
    (void)a;
    return !i;
}

static int rebind(void)
{
    assert(placements.count == 5 && placements.at[0].ent.index == 17 && !placements.at[0].ent.gen);
    assert(!placements.at[1].roots && placements.at[2].roots == 2 && placements.at[3].removed);
    assert(placements.at[4].removed && !placements.at[4].ent.index && placements.at[4].kind == PROP_GLASS);
    placements.at[0].ent.gen = 88;
    return ++bound;
}

static void load_map(int slot)
{
    memset(&placements, 0, sizeof placements);
    placements.restore = rebind;
    nx_rows_begin();
    nx_rows_asset("level/map.mdx4", mesh, sizeof mesh);
    nx_rows_asset("level/map.zone", zone, sizeof zone);
    if (slot < 0) {
        placements.count = 5;
        placements.at[0] = (coop_row){.ent = {17, 25}, .name = "xBrute", .original = "alias", .resolved = "brute", .roots = 1};
        placements.at[1].skill = 128;
        placements.at[2].roots = 2;
        placements.at[3] = (coop_row){.ent = {19, 40}, .name = "xWasp", .roots = 1};
        placements.at[4] = (coop_row){.ent = {21, 55}, .name = "xGlass", .roots = 1, .kind = PROP_GLASS};
        for (int i = 0; i < placements.count; ++i)
            placements.at[i].seen = 1;
    }
    nx_rows_loaded(slot);
}

int main(void)
{
    static nx_ctx ctx;
    nx.ctx = &ctx;
    load_map(3);
    assert(!placements.valid);
    load_map(-1);
    assert(placements.valid);
    nx_rows_written(3);
    assert(size);
    mesh[97] ^= 1;
    load_map(3);
    assert(placements.valid && bound == 1);
    uint8_t *changed[] = {game, disk + size - 1, disk + 8, zone, mesh + 81};
    for (unsigned i = 0; i < NX_COUNT(changed); ++i) {
        *changed[i] ^= 1;
        load_map(3);
        assert(!placements.valid);
        *changed[i] ^= 1;
    }
    ++level;
    load_map(3);
    assert(!placements.valid);
    --level;
    ++rule;
    load_map(3);
    assert(!placements.valid);
    --rule;
    --size;
    load_map(3);
    assert(!placements.valid && bound == 1);
    load_map(-1);
    placements.lights[127][0] = 1;
    placements.lights[127][1] = 66;
    nx_rows_written(3);
    load_map(3);
    assert(placements.valid && placements.lights[127][1] == 66);
    disk[size-1] ^= 1;
    load_map(3);
    assert(!placements.valid && !placements.lights[127][1]);
    puts("co-op: save rows, changed level, rules and damaged files passed");
}
