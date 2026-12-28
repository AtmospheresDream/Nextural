#define NX_LUAU_NET_NAMESPACED
#include "nx_state.h"
#include "../mods/mods_int.h"
#include "mod_match.h"
#include <stdlib.h>
#include <string.h>

#include "engine_gamedata.h"
#include "mod_numbers.h"
#include <math.h>

enum { SKILL_FIELDS = 10 };
typedef struct {
    uint32_t state, baseline, last;
} nx_gd_owned;

typedef struct {
    int32_t preset;
    nx_gd_owned fields[SKILL_FIELDS];
} nx_gd_profile;

enum slot_origin { SLOT_UNKNOWN, SLOT_STOCK, SLOT_RECORDED };
typedef struct nx_gd_load {
    struct nx_gd_load *outer;
    nx_gd_profile saved;
    enum slot_origin origin;
    int rebuilding;
} nx_gd_load;
enum { FREE_FIELD, OWNED_FIELD, UNKNOWN_FIELD };

static nx_gd_row *rows;
static nx_gd_target *targets;
static size_t row_count;
static nx_gd_program *program;
static nx_gd_profile profile;
static nx_gd_load *loading;
static const int32_t *skill_id;
static int beasts_configured;
static nx_gd_file files[NX_MODS_DISCOVERY_MAX][NX_GD_FILES_MAX];
static nx_gd_mod mods[NX_MODS_DISCOVERY_MAX];

static const nx_addr_entry *verified(const nx_addr_table *t, const char *name, nx_kind kind,
                                     nx_type type, int writable)
{
    for (size_t i = 0; i < t->n; ++i) {
        const nx_addr_entry *e = &t->entries[i];
        if (!strcmp(e->id, name) && e->kind == kind && e->type == type &&
            (!writable || e->writable) && nx_hook_ok(name))
            return e;
    }
    return NULL;
}

static void tell(size_t slot, size_t file, size_t line, const char *message)
{
    const nx_mod_record *m = nx_slot((int)slot);
    const nx_mod_manifest *v = &m->manifest;
    const char *name = file && file <= v->gamedata_count ? v->gamedata[file - 1] : "gameplay data";
    nx_warn((int)slot, "%s line %u: %s", name, (unsigned)line, message);
    nx_log("%s: %s line %u: %s", m->folder, name, (unsigned)line, message);
}

static int evaluate(size_t i, double baseline, double *result)
{
    int status = nx_gd_evaluate(program, i, baseline, result);
    if ((status & (NX_GD_CLAMPED | NX_GD_OVERFLOW)) && !targets[i].reported) {
        char message[160];
        size_t file, line, slot = nx_gd_origin(program, i, &file, &line);
        if (status & NX_GD_OVERFLOW)
            snprintf(message, sizeof message, "%s: this product is too large to use", targets[i].name);
        else
            snprintf(message, sizeof message, "%s becomes %g: it can be %g to %g", targets[i].name,
                     *result, rows[i].min, rows[i].max);
        tell(slot, file, line, message);
        targets[i].reported = 1;
    }
    return status & NX_GD_APPLIED;
}

static int evaluate_number(size_t i, double baseline, double *result)
{
    double value;
    if (!evaluate(i, baseline, &value) || nx_title_scene(nx.map))
        return 0;
    *result = value;
    return 1;
}

static size_t width(size_t i) { return rows[i].type == NX_GD_BOOL ? 1u : 4u; }

static void limited(size_t i, double magazine)
{
    char message[160];
    size_t file, line, slot = nx_gd_origin(program, i, &file, &line);
    snprintf(message, sizeof message, "%s becomes %g to fit the magazine", targets[i].name, magazine);
    tell(slot, file, line, message);
}

static double number(size_t i, uint32_t bits)
{
    float value;
    if (rows[i].type == NX_GD_F32) {
        memcpy(&value, &bits, 4);
        return value;
    }
    return (int32_t)bits;
}

static uint32_t encode(size_t i, double value)
{
    if (rows[i].type == NX_GD_F32) {
        float f = (float)value;
        uint32_t bits;
        memcpy(&bits, &f, 4);
        return bits;
    }
    return (uint32_t)(int32_t)value;
}

static void global_field(size_t i, nx_gd_owned *owner, int slot)
{
    uint32_t current = 0, base;
    double result;
    void *p = targets[i].address;
    memcpy(&current, p, width(i));
    if (owner->state == UNKNOWN_FIELD && owner->last == current)
        return;
    base = owner->state == OWNED_FIELD && owner->last == current ? owner->baseline : current;
    owner->state = FREE_FIELD;
    if (!slot && current != base)
        memcpy(p, &base, width(i));
    uint32_t next = base;
    if (evaluate(i, number(i, base), &result)) {
        next = encode(i, result);
        *owner = (nx_gd_owned){OWNED_FIELD, base, next};
    }
    if (slot ? next != current : next != base)
        memcpy(p, &next, width(i));
}

static int same_class(const char *name, const nx_gd_target *t)
{
    return t->binding.class_name && !strcmp(name, t->binding.class_name);
}

int nx_gamedata_beast(const char *name)
{
    for (size_t i = 0; i < row_count; ++i)
        if (same_class(name, &targets[i]) && !strncmp(rows[i].section, "beast_", 6))
            return 1;
    return 0;
}

static void beast_spawn(const char *name, const char *source, float *hp, float *maximum,
                        float *damage)
{
    const char *section = NULL;
    int ambiguous = 0;
    double value;
    for (size_t i = 0; i < row_count; ++i) {
        if (!same_class(name, &targets[i])) {
            if (source && targets[i].binding.class_name && !strcmp(source, rows[i].section))
                return;
            continue;
        }
        if (source && !strcmp(source, rows[i].section)) {
            section = rows[i].section;
            ambiguous = 0;
            break;
        }
        if (section && strcmp(section, rows[i].section))
            ambiguous = 1;
        section = rows[i].section;
    }
    if (!section || ambiguous)
        return;
    for (size_t i = 0; i < row_count; ++i) {
        if (!targets[i].available || strcmp(rows[i].section, section) ||
            !nx_gd_configured(program, i))
            continue;
        int is_damage = !strcmp(rows[i].key, "damage");
        if (!hp || !(is_damage ? damage : maximum)) {
            targets[i].available = 0;
            nx_log("gamedata %s disabled: inaccessible actor field", targets[i].name);
            continue;
        }
        if (is_damage) {
            if (*hp > 0 && isfinite(*hp) && isfinite(*damage) && evaluate(i, *damage, &value))
                *damage = (float)value;
        } else if (*hp > 0 && isfinite(*hp) && *hp == *maximum && evaluate(i, *maximum, &value)) {
            *maximum = (float)value;
            *hp = (float)value;
        }
    }
}

static void enable_beasts(void)
{
    nx_engine_beast_overrides(beasts_configured && !(loading && loading->rebuilding) ? beast_spawn
                                                                                     : NULL);
}

static unsigned char told[NX_MODS_DISCOVERY_MAX], telling[NX_MODS_DISCOVERY_MAX];

static void warning(void *ctx, const char *id, size_t file, size_t line, const char *message)
{
    (void)ctx;
    size_t i = 0;
    while (id && i < nx.set.enabled_count && strcmp(nx_slot((int)i)->folder, id))
        ++i;
    if (!id || i == nx.set.enabled_count) {
        nx_log("schema gameplay file %u line %u: %s", (unsigned)file, (unsigned)line, message);
        return;
    }
    if (told[i])
        return;
    telling[i] = 1;
    tell(i, file, line, message);
}

typedef struct {
    uint32_t words[7];
} gd_string;
typedef struct {
    uint32_t magic, build, stamp_lo, stamp_hi;
    nx_gd_profile profile;
} slot_record;
static nx_fn original_load, original_end, original_write, original_before;
static int pending_slot = -1;

static void before_load(void)
{
    if (!nx_main_thread()) {
        original_before();
        return;
    }
    int previous = pending_slot;
    const int32_t *slot = nx_engine_gd_global(nx_addr_of("save.pending_slot"), 4, 0);
    pending_slot = slot ? *slot : -1;
    original_before();
    pending_slot = previous;
}

static int save_slot(const gd_string *str)
{
    char path[241], key[241], *end;
    long n = nx_gstr_read(str, path, sizeof path);
    if (n < 0 || nx_vfs_path_normalize(path, (size_t)n, 0, key) || strncmp(key, "save/slot", 9) ||
        key[9] < '0' || key[9] > '9')
        return -1;
    unsigned long id = strtoul(key + 9, &end, 10);
    return !strcmp(end, ".sav") && id <= INT32_MAX ? (int)id : -1;
}

static uint64_t record_path(int slot, char path[241])
{
    if (slot < 0 || !nx_slot_path(slot, path))
        return 0;
    uint64_t stamp = nx_file_stamp(path);
    memcpy(path + strlen(path) - 3, "gdb", 3);
    return stamp;
}

static void slot_written(int slot)
{
    char path[241], temp[246];
    uint64_t stamp = record_path(slot, path);
    if (!stamp)
        return;
    slot_record record = {0x3144474e, nx.ctx->build, (uint32_t)stamp, (uint32_t)(stamp >> 32),
                          profile};
    snprintf(temp, sizeof temp, "%s.tmp", path);
    if (!nx_file_io.remove_file(NULL, temp) ||
        !nx_file_io.write_temp(NULL, temp, &record, sizeof record) ||
        !nx_file_io.replace_file(NULL, temp, path))
        nx_log("gamedata: could not publish skill baseline for slot %d", slot);
}

static void load_enter(nx_gd_load *load, int slot)
{
    char path[241];
    unsigned char *bytes = NULL;
    size_t len;
    uint64_t stamp = record_path(slot, path);
    load->outer = loading;
    load->rebuilding = 1;
    load->origin = SLOT_UNKNOWN;
    load->saved.preset = -1;
    loading = load;
    enable_beasts();
    if (!stamp)
        return;
    if (nx_file_read(path, sizeof(slot_record), &bytes, &len)) {
        slot_record record;
        if (len == sizeof record) {
            memcpy(&record, bytes, len);
            if (record.magic == 0x3144474e && record.build == nx.ctx->build &&
                record.stamp_lo == (uint32_t)stamp && record.stamp_hi == (uint32_t)(stamp >> 32)) {
                load->saved = record.profile;
                load->origin = SLOT_RECORDED;
            }
        }
        free(bytes);
    } else if (!nx_file_stamp(path)) {
        memcpy(path + strlen(path) - 3, "mod", 3);
        if (!nx_file_stamp(path)) {
            memcpy(path + strlen(path) - 3, "mst", 3);
            if (!nx_file_stamp(path))
                load->origin = SLOT_STOCK;
        }
    }
}

static void load_end(void)
{
    nx_numbers_load_end(loading && loading->rebuilding && loading->origin != SLOT_STOCK);
    if (!loading || !loading->rebuilding)
        return;
    int id = skill_id ? *skill_id : -1;
    profile = (nx_gd_profile){.preset = id};
    int recorded = loading->origin == SLOT_RECORDED && loading->saved.preset == id;
    for (size_t i = 0; i < row_count; ++i) {
        nx_gd_target *t = &targets[i];
        if (!t->available || id < 0 || t->binding.preset != id)
            continue;
        nx_gd_owned *o = &profile.fields[t->binding.field];
        uint32_t current = 0;
        memcpy(&current, t->address, width(i));
        if (recorded)
            *o = loading->saved.fields[t->binding.field];
        double base = number(i, o->baseline);
        double low = number(i, encode(i, rows[i].min));
        double high = number(i, encode(i, rows[i].max));
        if ((!recorded && loading->origin != SLOT_STOCK) || o->state >= UNKNOWN_FIELD ||
            (o->state == OWNED_FIELD && !(base >= low && base <= high))) {
            *o = (nx_gd_owned){UNKNOWN_FIELD, 0, current};
            continue;
        }
        if (o->state == OWNED_FIELD && o->last != current) {
            double result;
            int matching = evaluate(i, base, &result) && encode(i, result) == o->last;
            if (matching)
                continue;
            o->state = FREE_FIELD;
        }
        global_field(i, o, 1);
    }
    loading->rebuilding = 0;
    enable_beasts();
}

static void loaded(gd_string path)
{
    if (!nx_main_thread()) {
        ((void (*)(gd_string))original_load)(path);
        return;
    }
    nx_gd_load frame = {0};
    int slot = save_slot(&path);
    load_enter(&frame, slot >= 0 ? slot : pending_slot);
    ((void (*)(gd_string))original_load)(path);
    loading = frame.outer;
    enable_beasts();
}

static void ended(void)
{
    if (nx_main_thread())
        load_end();
    original_end();
}

static void written(gd_string path)
{
    int slot = nx_main_thread() ? save_slot(&path) : -1;
    char target_path[241];
    uint64_t before = record_path(slot, target_path);
    ((void (*)(gd_string))original_write)(path);
    if (record_path(slot, target_path) != before)
        slot_written(slot);
}

static void wrap_original(const char *name, nx_fn *original, nx_fn wrapper, int attach)
{
    for (size_t i = 0; i < nx_mod_campaign.nbinds; ++i) {
        const nx_hook_bind *bind = &nx_mod_campaign.binds[i];
        if (strcmp(bind->id, name) || !bind->orig || !*bind->orig)
            continue;
        if (attach && !*original) {
            *original = *bind->orig;
            *bind->orig = wrapper;
        } else if (!attach && *bind->orig == wrapper) {
            *bind->orig = *original;
            *original = NULL;
        }
    }
}

static void wrap_campaign(int attach)
{
    wrap_original("save.before_load", &original_before, before_load, attach);
    wrap_original("save.loaded", &original_load, (nx_fn)loaded, attach);
    wrap_original("map.load_end", &original_end, ended, attach);
    wrap_original("save.written", &original_write, (nx_fn)written, attach);
}

static void shutdown(nx_ctx *ctx)
{
    (void)ctx;
    wrap_campaign(0);
    nx_engine_after_bind(NULL);
    for (size_t i = 0; i < nx.set.enabled_count; ++i)
        for (size_t j = 0; j < NX_GD_FILES_MAX; ++j)
            free((void *)files[i][j].bytes);
    memset(files, 0, sizeof files);
    memset(mods, 0, sizeof mods);
    nx_gd_program_free(program);
    program = NULL;
    nx_engine_beast_overrides(NULL);
    beasts_configured = 0;
    loading = NULL;
    nx_numbers_shutdown();
    free(rows);
    free(targets);
    rows = NULL;
    targets = NULL;
    skill_id = NULL;
    memset(&profile, 0, sizeof profile);
    row_count = 0;
}

static void bindings_ready(void)
{
    if (!nx.ctx->tainted || nx.ctx->mode != NX_MODE_MODDED)
        return;
    wrap_campaign(1);
    const nx_addr_table *t = nx.ctx->table;
    size_t n = nx_gd_v1_count();
    nx_gd_row *available = calloc(n, sizeof *available);
    rows = calloc(n, sizeof *rows);
    targets = calloc(n, sizeof *targets);
    size_t count = 0;
    nx_mod_output *out;
    if (nx_engine_beast_ready(0) && (!nx_hook_ok("beast.place") || !nx_hook_ok("placement.type")))
        nx_log("gamedata: placement identity unavailable, using exact creator names or unique "
               "classes");
    if (!available || !rows || !targets) {
        free(available);
        nx_notice("Gameplay schema unavailable");
        return;
    }
    skill_id = verified(t, "game.skill", NX_K_DATA, NX_T_I32, 0)
                   ? nx_engine_gd_global(nx_addr_of("game.skill"), 4, 0)
                   : NULL;
    for (size_t i = 0; i < n; ++i) {
        nx_gd_row *r = &rows[i];
        nx_gd_target *target_key = &targets[i];
        nx_gd_binding *b = &target_key->binding;
        if (!nx_gd_v1_key((uint32_t)i, r, b))
            break;
        ++row_count;
        snprintf(target_key->name, sizeof target_key->name, "%s.%s", r->section, r->key);
        nx_type type = r->type == NX_GD_F32 ? NX_T_F32 : r->type == NX_GD_BOOL ? NX_T_U8 : NX_T_I32;
        if (b->class_name) {
            target_key->available =
                nx_engine_beast_ready(!strcmp(r->key, "damage")) && original_load && original_end;
        } else if (b->preset >= 0) {
            if (skill_id && original_load && original_end && verified(t, b->storage, NX_K_DATA, type, 1))
                target_key->address =
                    nx_engine_gd_global(nx_addr_of(b->storage), (uint32_t)width(i), 1);
            target_key->available = target_key->address != NULL;
        }
    }
    nx_numbers_bind(t, rows, targets, row_count);
    for (size_t i = 0; i < row_count; ++i) {
        if (targets[i].available)
            available[count++] = rows[i];
        else
            nx_log("gamedata %s disabled: missing or unverified address-table dependency",
                   targets[i].name);
    }
    out = nx_mod_output_open(nx.directory);
    if (!out || nx_mod_output_close(out, "schema.txt",
                                    nx_gd_schema_write(nx_mod_output_file(out), available, count)))
        nx_notice("Could not write gameplay schema");
    free(available);
    nx_conflicts();
}

static int init(nx_ctx *ctx)
{
    (void)ctx;
    nx_engine_after_bind(bindings_ready);
    for (size_t i = 0; i < nx.set.enabled_count; ++i) {
        nx_mod_record *m = nx_slot((int)i);
        mods[i] = (nx_gd_mod){m->folder, m->manifest.scope == NX_MOD_CAMPAIGN, files[i], 0};
        for (size_t j = 0; m->enabled && j < m->manifest.gamedata_count; ++j) {
            unsigned char *bytes;
            if (!nx_mod_read(NULL, (int)i, m->manifest.gamedata[j], NX_GD_FILE_MAX, &bytes,
                             &files[i][j].len)) {
                nx_stop_mod(m, "invalid gameplay data file");
                break;
            }
            files[i][j].bytes = bytes;
            mods[i].file_count++;
        }
    }
    return 0;
}

void nx_gamedata_map(void)
{
    if (!row_count || !nx_main_thread() || !nx.ctx->tainted)
        return;
    for (size_t i = 0; i < nx.set.enabled_count; ++i)
        if (!nx_slot((int)i)->enabled)
            mods[i].file_count = 0;
    nx_gd_program_free(program);
    program = nx_gd_compile(rows, row_count, mods, nx.set.enabled_count,
                            nx_registry_active_mod(nx.registry), warning, NULL);
    for (size_t i = 0; i < nx.set.enabled_count; ++i)
        told[i] |= telling[i];
    if (!program)
        nx_notice("Gameplay data unavailable for this map");
    int id = skill_id ? *skill_id : -1;
    if (!(loading && loading->rebuilding) && profile.preset != id) {
        memset(&profile, 0, sizeof profile);
        profile.preset = id;
    }
    beasts_configured = 0;
    for (size_t i = 0; i < row_count; ++i) {
        nx_gd_target *t = &targets[i];
        t->reported = 0;
        if (!t->available)
            continue;
        if (t->binding.class_name)
            beasts_configured |= nx_gd_configured(program, i);
        else if (id >= 0 && t->binding.preset == id && !(loading && loading->rebuilding))
            global_field(i, &profile.fields[t->binding.field], 0);
    }
    nx_numbers_map(evaluate_number, limited);
    enable_beasts();
}

int nx_gamedata_has(int slot) { return !mods[slot].campaign_scope && mods[slot].file_count; }

void nx_gamedata_outcome(const int *slots, size_t n, nx_sha256_ctx *hash)
{
    nx_gd_mod *list = calloc(n + 1, sizeof *list);
    nx_gd_program *result;
    size_t count = 0;
    for (size_t i = 0; list && i < n; ++i)
        if (nx_gamedata_has(slots[i]))
            list[count++] = mods[slots[i]];
    result = count > 1 ? nx_gd_compile(rows, row_count, list, count, NULL, NULL, NULL) : NULL;
    for (size_t i = 0; result && i < row_count; ++i) {
        const double starts[] = {rows[i].vanilla.number, 100};
        for (size_t k = 0; nx_gd_configured(result, i) && k < NX_COUNT(starts); ++k) {
            double value = 0;
            nx_gd_evaluate(result, i, starts[k], &value);
            const int64_t line[] = {(int64_t)i, (int64_t)floor(value * 1000 + 0.5)};
            nx_sha256_update(hash, line, sizeof line);
        }
    }
    nx_gd_program_free(result);
    free(list);
}

int nx_refresh_hash(void)
{
    nx_mod_set view = nx.set;
    if (!nx.set_changed)
        return nx.hash[0] != 0;
    view.mods = calloc(view.count + 1, sizeof *view.mods);
    nx.hash[0] = 0;
    if (!view.mods)
        return 0;
    memcpy(view.mods, nx.set.mods, view.count * sizeof *view.mods);
    for (size_t i = 0; i < view.count; ++i)
        if (!view.mods[i].enabled)
            view.mods[i].slot = -1;
    nx_mod_error err = nx_mod_set_hash(&view, nx.index, nx.hash);
    free(view.mods);
    if (err)
        nx_notice("Cannot verify the active mod set");
    nx.set_changed = 0;
    return !err;
}

static int all_assets_in_report(void)
{
    if (!nx.index || !nx.admitted)
        return 0;
    for (size_t i = 0; i < nx_vfs_index_count(nx.index); ++i) {
        const nx_vfs_entry *e = nx_vfs_index_at(nx.index, i);
        if (e->loader_only)
            break;
        if (!nx.admitted[i] || !nx_slot(e->slot)->enabled)
            return 0;
    }
    return 1;
}

static nx_vfs_index *report_index(void)
{
    nx_vfs_index *idx = nx_vfs_index_new();
    if (!idx)
        return NULL;
    for (size_t i = 0; i < nx.set.enabled_count; ++i) {
        nx_mod_record *m = nx_slot((int)i);
        nx_vfs_mapdir dirs[NX_MAPS_MAX];
        size_t count = 0;
        int slot;
        for (size_t j = 0; j < m->manifest.map_count; ++j)
            if (m->manifest.maps[j].explicit_dir) {
                if (count == NX_COUNT(dirs))
                    goto fail;
                dirs[count++] = (nx_vfs_mapdir){m->manifest.maps[j].dir, m->manifest.maps[j].id};
            }
        if (nx_vfs_index_add_mod(idx, m->folder, dirs, count, &slot) || slot != (int)i)
            goto fail;
    }
    for (size_t i = 0; i < nx_vfs_index_count(nx.index); ++i) {
        const nx_vfs_entry *e = nx_vfs_index_at(nx.index, i);
        if (!e->loader_only && nx.admitted && nx.admitted[i] && nx_slot(e->slot)->enabled &&
            nx_vfs_index_add_file(idx, e->slot, e->src, strlen(e->src), e->size))
            goto fail;
    }
    nx_vfs_index_finish(idx, NULL, NULL);
    return idx;
fail:
    nx_vfs_index_free(idx);
    return NULL;
}

static int archives_ready;

void nx_conflicts_archives_ready(void)
{
    int first = !archives_ready;
    archives_ready = 1;
    nx_conflicts();
    if (first)
        nx_check_maps();
}

void nx_conflicts(void)
{
    size_t n = nx.set.enabled_count, used = 0, sources = 0;
    nx_gd_mod input[NX_MODS_DISCOVERY_MAX];
    int priority[NX_MODS_DISCOVERY_MAX];
    nx_mod_game_conflict *list = calloc(row_count + 1, sizeof *list);
    int *slots = calloc((row_count + 1) * (n + 1), sizeof *slots);
    if (!list || !slots)
        goto done;
    for (size_t k = 0; k <= n; ++k) {
        int slot = k ? (int)(n - k) : nx.active_slot;
        if (slot < 0 || (size_t)slot >= n || (k && slot == nx.active_slot))
            continue;
        nx_gd_mod m = mods[slot];
        m.campaign_scope = 0;
        if (!m.file_count || !nx_slot(slot)->enabled)
            continue;
        input[sources] = m;
        priority[sources++] = slot;
    }
    if (sources >= 2 && nx_gd_configured_by_mod(rows, row_count, input, sources, slots)) {
        for (size_t j = 0; j < row_count; ++j) {
            if (!targets[j].available)
                continue;
            int *owners = slots + j * sources;
            size_t count = 0;
            for (size_t i = 0; i < sources; ++i)
                if (owners[i])
                    owners[count++] = priority[i];
            if (count >= 2)
                list[used++] = (nx_mod_game_conflict){targets[j].name, owners, count};
        }
    }
    memset(nx.gameplay_conflicts, 0, sizeof nx.gameplay_conflicts);
    for (size_t i = 0; i < used; ++i)
        for (size_t j = 0; j < list[i].count; ++j)
            ++nx.gameplay_conflicts[list[i].slots[j]];
    nx_vfs_index *filtered = NULL;
    const nx_vfs_index *idx = nx.index;
    if (!all_assets_in_report())
        idx = filtered = report_index();
    if (!idx || nx_mod_conflicts_write_full(&nx.set, idx, nx.active_slot, nx.directory, list, used,
                                            archives_ready ? nx_base_file : NULL, NULL))
        nx_notice("Could not write conflicts.log");
    nx_vfs_index_free(filtered);
done:
    free(list);
    free(slots);
}

static void observe_preset(nx_ctx *ctx, int tick)
{
    (void)ctx;
    if (tick)
        nx_numbers_step();
    if (!loading && skill_id && *skill_id != profile.preset)
        profile = (nx_gd_profile){.preset = *skill_id};
}

const nx_module nx_mod_gamedata = {"gamedata", NULL, 0, init, observe_preset, shutdown};
