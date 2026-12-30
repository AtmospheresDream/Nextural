#include "nx_state.h"
#include "../luau/nx_luau.h"
#include <stdlib.h>
#include <string.h>

typedef struct {
    const nx_vfs_entry *entry;
    int at_start;
} check_context;
static int preflight;
uint64_t nx_start_check_us = 3000000;

static void rejected_line(void *ctx, uint64_t line, nx_content_err why)
{
    check_context *check = ctx;
    const nx_vfs_entry *e = check->entry;
    if (check->at_start) {
        nx_warn(e->slot, "%.100s line %lu: %s", e->src, (unsigned long)line, nx_content_strerror(why));
        nx_log("%s: %s line %lu: %s", nx_slot(e->slot)->folder, e->src, (unsigned long)line,
               nx_content_strerror(why));
    }
}

static void refused(const nx_mod_record *m, const nx_vfs_entry *e, const char *why)
{
    nx_log("%s/%s: %s", m->folder, e->src, why);
    if (preflight)
        nx_warn(e->slot, "%.80s is not used: %.100s. If the mod is not yours, install it again.",
                e->src, why);
}

static void leave_out(const nx_vfs_entry *e, unsigned char why)
{
    if (!preflight && !e->loader_only && nx.admitted)
        nx.admitted[e - nx_vfs_index_at(nx.index, 0)] = why;
}

int nx_checked_read(const nx_vfs_entry *e, size_t max, unsigned char **buf, size_t *len)
{
    uint64_t room;
    nx_mod_record *m = nx_slot(e->slot);
    nx_content_script script = {0};
    check_context check = {e, preflight};
    nx_content_err c;
    nx_vfs_err v;
    *buf = NULL;
    *len = 0;
    if (m && nx_reflections_too_large(e->vpath, e->size)) {
        refused(m, e, "room pictures too large");
        return 0;
    }
    if (!m || !m->enabled || e->size > max)
        return 0;
    v = nx_vfs_read(m->root, e->src, e->size, buf, len);
    if (v) {
        refused(m, e, nx_vfs_strerror(v));
        return 0;
    }
    room = preflight || e->loader_only ? 0 : nx_room_needed(e->vpath, *buf, *len);
    if (!nx_room_for(e->vpath, room)) {
        leave_out(e, NX_FILE_FULL);
        free(*buf);
        *buf = NULL;
        return 0;
    }
    c = nx_content_check(e->src, strlen(e->src), *buf, *len, m->folder, &script, rejected_line,
                         &check);
    if (c || script.data) {
        free(*buf);
        *buf = script.data;
        *len = script.len;
    }
    if (c == NX_CONTENT_E_LATE)
        return -1;
    if (!c && m->manifest.format == 1) {
        const char *file = strrchr(e->vpath, '/');
        if (file && (!strcmp(file, "/map.mdx4") || !strcmp(file, "/map.zone")) &&
            nx_content_needs_two(!strcmp(file, "/map.zone"), *buf, *len)) {
            refused(m, e, "large maps need format = 2 in mod.txt");
            leave_out(e, 0);
            nx_room_take(e->vpath, room, 0);
            free(*buf);
            *buf = NULL;
            *len = 0;
            return 0;
        }
    }
    if (c) {
        refused(m, e, nx_content_strerror(c));
        leave_out(e, 0);
        nx_room_take(e->vpath, room, 0);
    }
    return !c;
}

static int script_as_it_is(int slot, const char *path, size_t max, unsigned char **buf, size_t *len)
{
    const nx_mod_record *m = nx_slot(slot);
    if (!m || !m->enabled)
        return 0;
    nx_vfs_err v = nx_vfs_read(m->root, path, NX_VFS_SIZE_ANY, buf, len);
    nx_content_err c = v || *len > max ? 0
                                       : nx_content_check(path, strlen(path), *buf, *len, m->folder, NULL, NULL, NULL);
    if (!v && !c && *len <= max)
        return 1;
    nx_log("%s/%s: %s", m->folder, path, v ? nx_vfs_strerror(v) : c ? nx_content_strerror(c) : "too large");
    if (!v)
        free(*buf);
    *buf = NULL;
    *len = 0;
    return 0;
}

int nx_mod_read(void *ctx, int slot, const char *path, size_t max, unsigned char **buf, size_t *len)
{
    size_t i;
    char key[241], source[241];
    (void)ctx;
    *buf = NULL;
    *len = 0;
    if (!path || nx_vfs_path_normalize(path, strlen(path), NX_VFS_FILE, key))
        return 0;
    int fresh = nx_author() && !strncmp(key, "scripts/", 8) && !strcmp(key + strlen(key) - 5, ".luau");
    for (i = 0; i < nx_vfs_index_count(nx.index); ++i) {
        const nx_vfs_entry *e = nx_vfs_index_at(nx.index, i);
        if (e->slot == slot &&
            !nx_vfs_path_normalize(e->src, strlen(e->src), NX_VFS_FILE, source) &&
            !strcmp(key, source))
            return fresh ? script_as_it_is(slot, e->src, max, buf, len) : nx_checked_read(e, max, buf, len);
    }
    return fresh && script_as_it_is(slot, path, max, buf, len);
}

static int init(nx_ctx *ctx)
{
    size_t n = nx_vfs_index_count(nx.index);
    uint64_t *took = calloc(nx.set.enabled_count + 1, sizeof *took), spent = 0, before = nx_luau_clock_us();
    unsigned later = 0;
    int slowest = 0;
    (void)ctx;
    nx.admitted = calloc(n + 1, 1);
    if (!nx.admitted || !took) {
        free(took);
        free(nx.admitted);
        nx.admitted = NULL;
        for (size_t i = 0; i < nx.set.enabled_count; ++i)
            nx_stop_mod(nx_slot((int)i), "content filter unavailable");
        return -1;
    }
    preflight = 1;
    for (size_t i = 0; i < n; ++i) {
        const nx_vfs_entry *e = nx_vfs_index_at(nx.index, i);
        unsigned char *bytes = NULL;
        size_t len;
        if (e->loader_only)
            continue;
        if (spent >= nx_start_check_us) {
            nx.admitted[i] = 1;
            ++later;
            continue;
        }
        nx_content_time_left(nx_start_check_us - spent);
        int good = nx_checked_read(e, SIZE_MAX, &bytes, &len);
        nx.admitted[i] = good != 0;
        later += good < 0;
        free(bytes);
        uint64_t now = nx_luau_clock_us();
        spent += now - before;
        took[e->slot] += now - before;
        before = now;
        if (took[e->slot] > took[slowest])
            slowest = e->slot;
    }
    preflight = 0;
    nx_content_time_left(UINT64_MAX);
    if (later)
        nx_log("%s: its files take long to check, so %u files of mods are checked only when the game uses them",
               nx_slot(slowest) ? nx_slot(slowest)->folder : "mods", later);
    free(took);
    return 0;
}

static void shutdown(nx_ctx *ctx)
{
    (void)ctx;
    nx_write_lock();
    free(nx.admitted);
    nx.admitted = NULL;
    nx_write_unlock();
}

const nx_module nx_mod_filter = {"filter", NULL, 0, init, NULL, shutdown};
