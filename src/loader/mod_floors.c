#define NX_LUAU_NET_NAMESPACED
#include "nx_state.h"
#include "../net/nx_net.h"
#include "nx_sha256.h"
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#define MOOD_FILE "nxfloor.script"
#define LIGHT_FILE "lmap_big.png"
enum { KEPT = 2, FILES = 16, TRIES = 8 };

typedef struct {
    char name[24];
    unsigned char *data;
    size_t len;
} floor_file;

typedef struct {
    char map[NX_NAMESPACE_MAX + 1];
    int slot;
    size_t count;
    nx_sha256_ctx sum;
    char hash[2 * NX_SHA256_LEN + 1];
    floor_file files[FILES];
} made_floor;

typedef int (*each_file)(void *, const char *, size_t, const unsigned char *, size_t);
int nx_floor_build(uint32_t seed, uint32_t floor, each_file each, void *ctx, char *error, size_t cap);
int nx_floor_mood(uint32_t seed, uint32_t floor, each_file each, void *ctx);
void nx_floor_ahead(uint32_t seed, uint32_t floor);
int nx_floor_ready(uint32_t seed, uint32_t floor);

static made_floor kept[KEPT];
static int newest, chosen, stuck;
static uint32_t first;
static char skipped[96], mood[256];
static const char none[] = "No floor could be made here. Press Escape, then load a save or start again.";

static void empty(made_floor *f)
{
    for (size_t i = 0; i < f->count; ++i)
        free(f->files[i].data);
    memset(f, 0, sizeof *f);
}

static int take(void *ctx, const char *name, size_t name_len, const unsigned char *data, size_t len)
{
    made_floor *f = ctx;
    nx_content_script script = {0};
    floor_file *file = &f->files[f->count];
    char path[NX_VFS_PATH_MAX + 1];
    if (f->count == FILES || name_len >= sizeof file->name)
        return 0;
    int n = snprintf(path, sizeof path, "custom/map_%s/%.*s", f->map, (int)name_len, name);
    nx_content_err err = nx_content_check(path, (size_t)n, data, len, nx_slot(f->slot)->folder, &script, NULL, NULL);
    if (err) {
        nx_log("%s: %s", path, nx_content_strerror(err));
        return 0;
    }
    if (!script.data) {
        script.data = malloc(len + 1);
        if (!script.data)
            return 0;
        memcpy(script.data, data, len);
        script.len = len;
    }
    if (name_len != sizeof LIGHT_FILE - 1 || memcmp(name, LIGHT_FILE, name_len)) {
        nx_sha256_update(&f->sum, name, name_len);
        nx_sha256_update(&f->sum, data, len);
    }
    memcpy(file->name, name, name_len);
    file->name[name_len] = 0;
    file->data = script.data;
    file->len = script.len;
    ++f->count;
    return 1;
}

static int feel(void *ctx, const char *music, size_t music_len, const unsigned char *sky, size_t sky_len)
{
    uint32_t args[7];
    snprintf(mood, sizeof mood, "SETMAPBGM %s \"%.*s\"\nSETMAPSKY %s \"%.*s\"\n", (const char *)ctx,
             (int)music_len, music, (const char *)ctx, (int)sky_len, (const char *)sky);
    if (nx_gstr_make(args, MOOD_FILE, sizeof MOOD_FILE - 1))
        return 0;
    if (!nx_game_call("script.run_text", args, 7, NULL))
        return 1;
    nx_gstr_free(args);
    return 0;
}

static int make(const char *map, int slot, uint32_t seed, uint32_t number)
{
    made_floor fresh = {.slot = slot};
    char why[256] = "";
    uint8_t sum[NX_SHA256_LEN];
    uint64_t began = nx_net_now_ms();
    for (int i = 0; i < KEPT; ++i)
        if (!strcmp(kept[i].map, map)) {
            newest = i;
            return 1;
        }
    snprintf(fresh.map, sizeof fresh.map, "%s", map);
    if (!nx_floor_ready(seed, number)) {
        snprintf(why, sizeof why, "Floor %u is being built...", (unsigned)number);
        nx_show_now(why);
        why[0] = 0;
    }
    nx_sha256_init(&fresh.sum);
    if (!nx_floor_build(seed, number, take, &fresh, why, sizeof why)) {
        nx_log("floor %s cannot be made: %s", map, why);
        empty(&fresh);
        return 0;
    }
    nx_sha256_final(&fresh.sum, sum);
    nx_sha256_hex(sum, fresh.hash);
    nx_log("floor %s made in %u ms", map, (unsigned)(nx_net_now_ms() - began));
    nx_write_lock();
    newest = (newest + 1) % KEPT;
    empty(&kept[newest]);
    kept[newest] = fresh;
    nx_write_unlock();
    nx_floor_mood(seed, number, feel, (void *)kept[newest].map);
    return 1;
}

void nx_floor_choose(void)
{
    if (!chosen && nx_net_random(&first, sizeof first))
        first = (uint32_t)nx_net_now_ms();
    if (!chosen)
        nx_floor_ahead(first, 1);
    chosen = 1;
}

int nx_floor_enter(char *name, size_t cap)
{
    uint32_t seed = 0, number = 0;
    int slot = -1;
    const char *mod = nx_registry_floor(nx.registry, name, &seed, &number);
    for (size_t i = 0; mod && i < nx.set.enabled_count; ++i)
        if (nx_slot((int)i)->enabled && !strcmp(nx_slot((int)i)->folder, mod))
            slot = (int)i;
    stuck = 0;
    if (slot < 0)
        return 0;
    if (!number) {
        nx_floor_choose();
        chosen = 0;
        nx_floor_name(mod, seed = first, number = 1, name, cap);
    }
    for (int i = 0; !make(name, slot, seed, number); ++i) {
        if (i + 1 == TRIES) {
            stuck = 1;
            skipped[0] = 0;
            nx_notice(none);
            break;
        }
        snprintf(skipped, sizeof skipped, "Floor %u could not be made, so this is the next one.", (unsigned)number);
        number = nx_floor_next(number);
        nx_floor_name(mod, seed, number, name, cap);
    }
    return 1;
}

void nx_floor_say(void)
{
    uint32_t seed, number = 0;
    if (nx_registry_floor(nx.registry, nx.map, &seed, &number) && number)
        nx_floor_ahead(seed, nx_floor_next(number));
    if (skipped[0]) {
        nx_notice(skipped);
        if (nx.api.ui_message)
            nx.api.ui_message(nx.api.ctx, skipped, strlen(skipped));
    }
    skipped[0] = 0;
}

void nx_floor_draw(void)
{
    if (stuck)
        nx_show_text(none);
}

const char *nx_floor_hash(void)
{
    for (int i = 0; i < KEPT; ++i)
        if (kept[i].map[0] && !strcmp(kept[i].map, nx.map))
            return kept[i].hash;
    return NULL;
}

void nx_floor_changed(void)
{
    snprintf(skipped, sizeof skipped, "This floor has changed since you saved, so it starts from the beginning.");
}

int nx_floor_read(const char *path, unsigned char **buf, size_t *len)
{
    static const char folder[] = "custom/map_";
    if (!strcmp(path, MOOD_FILE) && kept[newest].map[0]) {
        *len = strlen(mood);
        *buf = malloc(*len + 1);
        if (*buf)
            memcpy(*buf, mood, *len);
        return *buf ? kept[newest].slot : -1;
    }
    if (strncmp(path, folder, sizeof folder - 1))
        return -1;
    path += sizeof folder - 1;
    for (int i = 0; i < KEPT; ++i) {
        const made_floor *f = &kept[i];
        size_t n = strlen(f->map);
        if (!n || strncmp(path, f->map, n) || path[n] != '/' || !nx_slot(f->slot)->enabled)
            continue;
        for (size_t j = 0; j < f->count; ++j)
            if (!strcasecmp(path + n + 1, f->files[j].name) && (*buf = malloc(f->files[j].len + 1)) != NULL) {
                memcpy(*buf, f->files[j].data, f->files[j].len);
                *len = f->files[j].len;
                return f->slot;
            }
        return -1;
    }
    return -1;
}

void nx_floors_free(void)
{
    for (int i = 0; i < KEPT; ++i)
        empty(&kept[i]);
}
