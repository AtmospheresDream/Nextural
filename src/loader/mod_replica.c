#define NX_LUAU_NET_NAMESPACED
#include "nx_state.h"
#include "mod_replica.h"
#include "mod_coop.h"
#include <math.h>
#include <string.h>
#ifdef _WIN32
#include <windows.h>
#endif

typedef struct {
    nx_game_ent handle;
    nx_net_entity value;
    char kind[NX_NET_KIND_MAX + 1];
    int mod, replace;
    unsigned fields, dirty;
} replica;
static replica replicas[NX_NET_ENTITIES_MAX + 1];
static int outstanding, created;
enum { CREATED_MAX = 256 };

void nx_replica_remove(void *ctx, int id)
{
    (void)ctx;
    if (id < 1 || id > NX_NET_ENTITIES_MAX)
        return;
    replicas[id].kind[0] = 0;
    replicas[id].replace = 1;
}

void nx_replica_reset(void)
{
    created = 0;
    if (!outstanding)
        return;
    for (int i = 1; i <= NX_NET_ENTITIES_MAX; ++i)
        nx_replica_remove(NULL, i);
}

void nx_replica_spawn(void *ctx, int mod, int id, const char *kind, unsigned fields,
                      const nx_net_entity *value)
{
    (void)ctx;
    if (!kind || !value || strlen(kind) > NX_NET_KIND_MAX || id < 1 || id > NX_NET_ENTITIES_MAX ||
        !nx_coop_ordinary(kind))
        return;
    replica *r = &replicas[id];
    r->mod = mod;
    strcpy(r->kind, kind);
    r->fields = r->dirty = fields;
    r->replace = 1;
    r->value = *value;
    outstanding = 1;
}

void nx_replica_update(void *ctx, int id, unsigned fields, const nx_net_entity *value)
{
    (void)ctx;
    if (!value || id < 1 || id > NX_NET_ENTITIES_MAX || !replicas[id].kind[0])
        return;
    replicas[id].value = *value;
    replicas[id].dirty |= fields & replicas[id].fields;
}

static uint32_t field_offset(const char *id, nx_type type)
{
    const nx_addr_table *table = nx.ctx->table;
    for (size_t i = 0; i < table->n; ++i) {
        const nx_addr_entry *entry = &table->entries[i];
        if (!strcmp(entry->id, id) && entry->kind == NX_K_FIELD && entry->type == type)
            return nx_addr_of(id);
    }
    return 0;
}

static void *field_ptr(nx_game_ent handle, uint32_t offset, size_t len)
{
    uint64_t ptr = 0;
    if (!offset || !nx.api.ent_gen || nx.api.ent_gen(nx.api.ctx, handle.index) != handle.gen ||
        nx_game_call("ent.by_id", &handle.index, 1, &ptr) || !(uint32_t)ptr)
        return NULL;
    ptr = (uint64_t)(uint32_t)ptr + offset;
    if (ptr + len > UINT32_MAX)
        return NULL;
#ifdef _WIN32
    MEMORY_BASIC_INFORMATION m;
    if (!VirtualQuery((void *)(uintptr_t)ptr, &m, sizeof m) || m.State != MEM_COMMIT ||
        (m.Protect & PAGE_GUARD) || !(m.Protect & (PAGE_READWRITE | PAGE_WRITECOPY)) ||
        ptr + len > (uint64_t)(uintptr_t)m.BaseAddress + m.RegionSize)
        return NULL;
#endif
    return (void *)(uintptr_t)ptr;
}

void nx_replica_step(int spawn)
{
    if (!outstanding || !nx.api.in_map || !nx.api.in_map(nx.api.ctx))
        return;
    uint32_t dead = field_offset("ent.dead", NX_T_U8), asleep = field_offset("ent.asleep", NX_T_U8);
    uint32_t ori = field_offset("ent.ori", NX_T_F32);
    outstanding = 0;
    int fresh = 0;
    for (int i = 1; i <= NX_NET_ENTITIES_MAX; ++i) {
        replica *r = &replicas[i];
        if (r->replace) {
            if (r->handle.gen) {
                uint8_t *flag = field_ptr(r->handle, dead, 1);
                if (flag)
                    *flag = 1;
            }
            r->handle.gen = 0;
            r->replace = 0;
        }
        if (!r->kind[0])
            continue;
        outstanding = 1;
        if (!spawn)
            continue;
        nx_mod_record *m = nx_slot(r->mod);
        if (!m || !m->enabled || !dead || !asleep || !ori || !nx_hook_ok("ent.by_id") ||
            !nx.api.kind_registered || !nx.api.spawn || !nx.api.ent_gen ||
            !nx.api.kind_registered(nx.api.ctx, r->kind)) {
            nx_replica_remove(NULL, i);
            continue;
        }
        if (!r->handle.gen && (fresh++ || created >= CREATED_MAX))
            continue;
        if (!r->handle.gen && ++created &&
            !nx.api.spawn(nx.api.ctx, r->kind, r->value.pos, r->value.ori, &r->handle)) {
            r->kind[0] = 0;
            continue;
        }
        uint8_t *sleep = field_ptr(r->handle, asleep, 1);
        if (!sleep) {
            nx_replica_remove(NULL, i);
            continue;
        }
        *sleep = 1;
        if ((r->dirty & NX_NET_SYNC_POS) && nx.api.ent_set_pos)
            nx.api.ent_set_pos(nx.api.ctx, r->handle.index, r->value.pos);
        if ((r->dirty & NX_NET_SYNC_HP) && nx.api.ent_set_hp)
            nx.api.ent_set_hp(nx.api.ctx, r->handle.index, r->value.hp);
        if (r->dirty & NX_NET_SYNC_ORI) {
            float *angle = field_ptr(r->handle, ori, sizeof *angle);
            if (angle)
                *angle = (float)(remainder(r->value.ori[0], 360.0) * 0.017453292519943295);
        }
        r->dirty = 0;
    }
}
