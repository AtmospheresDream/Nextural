#include "mod_numbers.h"
#include "engine_gamedata.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

typedef union {
    int8_t byte;
    int32_t word;
    float single;
    double real;
    uintptr_t pointer;
} operand;

typedef struct {
    const nx_addr_entry *entry;
    void *address;
    size_t width;
    operand stock, last, next, cell;
    int owned;
} place;

typedef struct number {
    nx_gd_target *target;
    const nx_gd_row *row;
    place *sites;
    size_t count;
    double value;
    int set;
    struct number *magazine, *live, *changed;
} number;

static number *keys, *active, *changes;
static size_t nkeys;
static place *sites;

static int convert(const number *key, const place *p, double value, operand *out)
{
    const nx_addr_entry *e = p->entry;
    double v = e->kind == NX_K_GD ? value : value * e->min + e->max;
    if (!isfinite((float)v))
        return 0;
    if (key->row->type == NX_GD_I32)
        v = round(v);
    switch (e->type) {
    case NX_T_I8:
        if (v < INT8_MIN || v > INT8_MAX)
            return 0;
        out->byte = (int8_t)v;
        return 1;
    case NX_T_I32:
        if (v < INT32_MIN || v > INT32_MAX)
            return 0;
        out->word = (int32_t)v;
        return 1;
    case NX_T_F32:
        out->single = (float)v;
        return isfinite(out->single);
    case NX_T_F64:
        out->real = v;
        return 1;
    default:
        return 0;
    }
}

static int bind_site(number *key, place *p, const nx_addr_entry *e)
{
    p->entry = e;
    p->width = e->mode == NX_NUM_CELL ? sizeof(uintptr_t) : e->type == NX_T_I8 ? 1 : 4;
    if (e->kind == NX_K_GD) {
        if (!e->writable || e->type != NX_T_F32 || e->min != key->row->min || e->max != key->row->max)
            return 0;
        p->address = nx_engine_gd_global(nx_addr_of(e->id), 4, 1);
    } else {
        p->address = nx_engine_gd_global(e->addr, (uint32_t)p->width, e->mode == NX_NUM_LIVE);
    }
    operand expected = {0};
    if (!p->address || !convert(key, p, key->value, &expected))
        return 0;
    if (e->mode == NX_NUM_LIVE) {
        p->stock = expected;
    } else {
        memcpy(&p->stock, p->address, p->width);
        operand got = p->stock;
        if (e->mode == NX_NUM_CELL) {
            uint32_t len = e->type == NX_T_F64 ? 8 : 4;
            const void *cell = nx_engine_gd_global((uint32_t)p->stock.pointer, len, 0);
            if (!cell)
                return 0;
            memcpy(&got, cell, len);
        }
        int matches = e->type == NX_T_F64 ? (float)got.real == (float)expected.real :
                      e->type == NX_T_F32 ? got.single == expected.single :
                      !memcmp(&got, &expected, p->width);
        if (key->row->type == NX_GD_I32 && e->type == NX_T_F64)
            matches = got.real == expected.real;
        if (!matches) {
            nx_log("gamedata %s: not the value the game should have here", e->id);
            return 0;
        }
    }
    p->last = p->stock;
    return 1;
}

static int bind_key(number *key, const nx_addr_table *table)
{
    for (size_t j = 0; j < key->count; ++j) {
        char id[128];
        if (j)
            snprintf(id, sizeof id, "%s.%u", key->target->name, (unsigned)(j + 1));
        else
            strcpy(id, key->target->name);
        size_t k = 0;
        while (k < table->n && strcmp(id, table->entries[k].id))
            ++k;
        if (k == table->n || !nx_hook_ok(id))
            return 0;
        const nx_addr_entry *e = &table->entries[k];
        if (e->kind != (key->target->binding.places ? NX_K_NUM : NX_K_GD) ||
            !bind_site(key, &key->sites[j], e))
            return 0;
    }
    return 1;
}

void nx_numbers_bind(const nx_addr_table *table, const nx_gd_row *rows, nx_gd_target *targets, size_t n)
{
    size_t count = 0;
    for (size_t i = 0; i < n; ++i) {
        const nx_gd_binding *b = &targets[i].binding;
        if (!b->class_name && b->preset < 0)
            count += b->places ? b->places : 1;
    }
    keys = calloc(n, sizeof *keys);
    sites = calloc(count, sizeof *sites);
    if (!keys || !sites)
        return;
    place *next = sites;
    for (size_t i = 0; i < n; ++i) {
        nx_gd_target *t = &targets[i];
        if (t->binding.class_name || t->binding.preset >= 0)
            continue;
        number *key = &keys[nkeys++];
        key->row = &rows[i];
        key->target = t;
        key->value = rows[i].vanilla.number;
        key->count = t->binding.places ? t->binding.places : 1;
        key->sites = next;
        next += key->count;
        t->available = bind_key(key, table);
    }
    for (size_t i = 0; i < nkeys; ++i)
        if (!strcmp(keys[i].row->key, "loaded"))
            for (size_t j = 0; j < nkeys; ++j)
                if (!strcmp(keys[i].row->section, keys[j].row->section) &&
                    !strcmp(keys[j].row->key, "magazine"))
                    keys[i].magazine = &keys[j];
}

static int put(place *p, int restore)
{
    const nx_addr_entry *e = p->entry;
    operand bytes = restore ? p->stock : p->next;
    if (e->mode != NX_NUM_LIVE && memcmp(p->address, &p->last, p->width)) {
        nx_log("gamedata %s: another writer changed the operand", e->id);
        p->owned = 0;
        return 0;
    }
    if (e->mode == NX_NUM_CELL && !restore) {
        p->cell = p->next;
        bytes.pointer = (uintptr_t)&p->cell;
    }
    if (memcmp(p->address, &bytes, p->width)) {
        if (e->mode == NX_NUM_LIVE || e->kind == NX_K_GD)
            memcpy(p->address, &bytes, p->width);
        else if (nx_write_code(p->address, (const uint8_t *)&bytes, p->width)) {
            nx_log("gamedata %s: could not %s the operand", e->id, restore ? "restore" : "write");
            return 0;
        }
    }
    p->last = bytes;
    p->owned = !restore;
    return 1;
}

static void restore_key(number *key)
{
    for (size_t j = 0; j < key->count; ++j) {
        place *p = &key->sites[j];
        if (p->owned && !put(p, 1))
            key->target->available = 0;
    }
    key->set = 0;
    key->value = key->row->vanilla.number;
}

static void disable(number *key)
{
    nx_log("gamedata %s disabled for this session", key->target->name);
    key->target->available = 0;
    restore_key(key);
}

static void apply_key(number *key)
{
    if (!key->set) {
        restore_key(key);
        return;
    }
    for (size_t j = 0; j < key->count; ++j) {
        place *p = &key->sites[j];
        if (!put(p, 0)) {
            disable(key);
            return;
        }
    }
    if (key->sites->entry->mode == NX_NUM_LIVE) {
        key->live = active;
        active = key;
    }
}

void nx_numbers_map(int (*evaluate)(size_t, double, double *), void (*limited)(size_t, double))
{
    active = changes = NULL;
    for (size_t i = 0; i < nkeys; ++i) {
        number *key = &keys[i];
        key->value = key->row->vanilla.number;
        key->set = key->target->available && evaluate(key->row->hook_id, key->value, &key->value);
    }
    for (size_t i = 0; i < nkeys; ++i) {
        number *key = &keys[i], *mag = key->magazine;
        if (mag && key->value > mag->value) {
            if (!key->target->available) {
                mag->set = 0;
                mag->value = mag->row->vanilla.number;
                continue;
            }
            if (key->set)
                limited(key->row->hook_id, mag->value);
            key->value = mag->value;
            key->set = 1;
        }
    }
    for (size_t i = 0; i < nkeys; ++i) {
        number *key = &keys[i];
        if (!key->set)
            continue;
        for (size_t j = 0; j < key->count; ++j) {
            place *p = &key->sites[j];
            if (!convert(key, p, key->value, &p->next)) {
                key->target->available = key->set = 0;
                nx_log("gamedata %s disabled: value does not fit", p->entry->id);
                break;
            }
        }
    }
    for (size_t i = 0; i < nkeys; ++i)
        apply_key(&keys[i]);
    for (size_t i = 0; i < nkeys; ++i) {
        number *key = &keys[i], *mag = key->magazine;
        if (mag && key->value > mag->value)
            restore_key(key->set ? key : mag);
    }
    for (size_t i = 0; i < nkeys; ++i) {
        if (keys[i].set) {
            keys[i].changed = changes;
            changes = &keys[i];
        }
    }
}

void nx_numbers_step(void)
{
    for (number *key = active; key; key = key->live) {
        place *p = key->sites;
        if (memcmp(p->address, &p->next, p->width))
            memcpy(p->address, &p->next, p->width);
    }
}

void nx_numbers_load_end(int modded_slot)
{
    nx_numbers_step();
    if (!modded_slot)
        return;
    for (size_t i = 0; i < nkeys; ++i) {
        number *key = &keys[i];
        if (key->set || !key->target->available || key->sites->entry->mode != NX_NUM_LIVE)
            continue;
        for (size_t j = 0; j < key->count; ++j)
            put(&key->sites[j], 1);
    }
}

double nx_gamedata_ratio(const char *name)
{
    for (const number *key = changes; key; key = key->changed) {
        if (key->row->vanilla.number && !strcmp(key->target->name, name))
            return key->value / key->row->vanilla.number;
    }
    return 1;
}

void nx_numbers_shutdown(void)
{
    int referenced = 0;
    for (size_t i = 0; i < nkeys; ++i) {
        restore_key(&keys[i]);
        for (size_t j = 0; j < keys[i].count; ++j) {
            const place *p = &keys[i].sites[j];
            referenced |= p->owned && p->entry->mode == NX_NUM_CELL;
        }
    }
    free(keys);
    if (!referenced)
        free(sites);
    keys = active = changes = NULL;
    sites = NULL;
    nkeys = 0;
}
