#include "nx_addr.h"

#include <string.h>

static const char *const core_ids[] = {"save.path", "map.load_begin", "crt.malloc", "crt.free"};
static const char *const load_ids[] = {"fs.load_image", "fs.load_model", "fs.load_skeleton",
                                       "fs.load_anim",  "fs.load_sound", "fs.load_music",
                                       "fs.load_script", "fs.load_map_file"};
static const char *const menu_ids[] = {"menu.frame", "menu.button", "menu.open", "menu.page"};

const nx_addr_table *nx_addr_find(const nx_addr_table *tabs, size_t n, const uint8_t hash[32])
{
    size_t i;
    for (i = 0; i < n; i++)
        if (memcmp(tabs[i].exe_sha256, hash, 32) == 0)
            return &tabs[i];
    return NULL;
}

const nx_addr_site *nx_addr_site_at(const nx_addr_table *t, uint32_t addr)
{
    size_t lo = 0, hi = t ? t->nsites : 0;
    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;
        if (addr == t->sites[mid].addr)
            return &t->sites[mid];
        if (addr < t->sites[mid].addr)
            hi = mid;
        else
            lo = mid + 1;
    }
    return NULL;
}

long nx_addr_index(const nx_addr_table *t, const char *id)
{
    size_t i;
    if (!t || !id)
        return -1;
    for (i = 0; i < t->n; i++)
        if (strcmp(t->entries[i].id, id) == 0)
            return (long)i;
    return -1;
}

size_t nx_addr_verify(const nx_addr_table *t, nx_hash_fn hash, uint8_t *ok)
{
    size_t i, missing = 0;
    for (i = 0; i < t->n; i++) {
        const nx_addr_entry *e = &t->entries[i];
        uint8_t got[32];
        ok[i] = 0;
        if (e->kind == NX_K_FIELD)
            ok[i] = 1;
        else if (e->check_len > 0 && e->check_len <= 4096 &&
                 (uint64_t)e->check_addr + e->check_len <= UINT64_C(0x100000000) &&
                 hash(e->check_addr, e->check_len, got) == 0 && memcmp(got, e->check, 32) == 0)
            ok[i] = 1;
        if (!ok[i])
            missing++;
    }
    return missing;
}

static int all_ok(const nx_addr_table *t, const uint8_t *ok, const char *const *ids, size_t n)
{
    size_t i;
    for (i = 0; i < n; i++) {
        long k = nx_addr_index(t, ids[i]);
        if (k < 0 || !ok[k])
            return 0;
    }
    return 1;
}

int nx_addr_core_ok(const nx_addr_table *t, const uint8_t *ok)
{
    static const char *const open_id[] = {"fs.open_read"};
    if (!all_ok(t, ok, core_ids, sizeof core_ids / sizeof core_ids[0]))
        return 0;
    return all_ok(t, ok, open_id, 1) || all_ok(t, ok, load_ids, sizeof load_ids / sizeof load_ids[0]);
}

int nx_addr_menu_ok(const nx_addr_table *t, const uint8_t *ok)
{
    return all_ok(t, ok, menu_ids, sizeof menu_ids / sizeof menu_ids[0]);
}
