#include "nx_state.h"
#include "mod_coop_rows.h"
#include <stdlib.h>
#include <string.h>

int nx_slot_path(int slot, char out[241])
{
    char source[40];
    snprintf(source, sizeof source, "save/slot%d.sav", slot);
    return nx_save_redirect(1, nx_save_current(), NX_SAVE_SLOT, source, out) == NX_SAVE_REDIRECTED;
}

static const char *context(nx_mod_record *m)
{
    return m->manifest.scope == NX_MOD_GLOBAL ? "_global"
           : nx.active_slot == m->slot        ? nx_registry_active_campaign(nx.registry)
                                              : NULL;
}

static char loaded_context[NX_MODS_DISCOVERY_MAX][25];
static unsigned char store_blocked[NX_MODS_DISCOVERY_MAX];
static int new_run = -1;

void nx_store_new_run(int slot) { new_run = slot; }

void nx_store_live(int load)
{
    if (nx.ctx->visiting || (!load && nx_author()))
        return;
    for (size_t i = 0; i < nx_luau_mod_count(nx.host); ++i) {
        nx_mod_record *m = nx_slot((int)i);
        const char *c = context(m);
        unsigned char *data = NULL;
        size_t len = 0;
        char path[241];
        if (!c) {
            if (load)
                loaded_context[i][0] = 0;
            continue;
        }
        if (!m->enabled || !m->manifest.script[0] || !nx_store_path(m->folder, c, path))
            continue;
        if (load) {
            int fresh = new_run == (int)i && m->manifest.scope != NX_MOD_GLOBAL;
            if (!fresh && !strcmp(loaded_context[i], c))
                continue;
            snprintf(loaded_context[i], sizeof loaded_context[i], "%s", c);
            nx_luau_store_clear(nx.host, i);
            store_blocked[i] = 0;
            if (!nx_file_read(path, NX_SNAPSHOT_BLOCK_MAX, &data, &len)) {
                store_blocked[i] = !nx_file_missing(path);
                if (store_blocked[i])
                    nx_log("%s: store.dat is there but cannot be read, saving disabled to keep it", m->folder);
            } else if (!nx_store_validate(data, len)) {
                store_blocked[i] = !nx_store_quarantine(&nx_file_io, m->folder, c);
                nx_log(store_blocked[i] ? "%s: invalid store kept in place, saving disabled"
                                        : "%s: invalid store moved to store.dat.bad, starting empty",
                       m->folder);
            } else if (!fresh && !nx_luau_store_import(nx.host, i, data, len)) {
                store_blocked[i] = 1;
                nx_log("%s: could not load valid store.dat. Saving suspended to keep it. Restart the game to try again.",
                       m->folder);
            }
        } else if (store_blocked[i]) {
            nx_log("%s: store not saved, the store.dat that could not be used is still there", m->folder);
        } else if (nx_luau_store_export(nx.host, i, &data, &len) &&
                   !nx_store_publish(&nx_file_io, m->folder, c, data, len)) {
            nx_log("%s: cannot publish store", m->folder);
        }
        free(data);
    }
    if (load)
        new_run = -1;
}

static size_t running(nx_save_mod mods[NX_MODS_DISCOVERY_MAX], char versions[][24])
{
    size_t n = 0;
    for (size_t i = 0; i < nx.set.enabled_count; ++i) {
        const nx_mod_record *m = nx_slot((int)i);
        nx_mod_version v = m->manifest.version;
        if (!m->enabled)
            continue;
        snprintf(versions[n], 24, "%u.%u.%u", v.major, v.minor, v.patch);
        mods[n] = (nx_save_mod){m->folder, versions[n]};
        ++n;
    }
    return n;
}

static unsigned char *sidecar(int slot, size_t *n)
{
    unsigned char *bytes = NULL;
    char path[241];
    *n = 0;
    if (nx_save_sidecar_path(nx_save_current(), slot, 0, path))
        nx_file_read(path, NX_SIDECAR_MAX, &bytes, n);
    return bytes;
}

int nx_slot_floor(int slot)
{
    const char *hash = nx_floor_hash();
    size_t n;
    unsigned char *bytes = hash ? sidecar(slot, &n) : NULL;
    int same = !hash || nx_save_metadata_floor(bytes, n, hash);
    free(bytes);
    return same;
}

static int takes(const nx_mod_record *m, const char *version)
{
    const nx_mod_manifest *f = &m->manifest;
    nx_save_context c = nx_save_current();
    char named[24];
    for (size_t i = 0; i < f->saves_from_count; ++i) {
        nx_mod_version v = f->saves_from[i];
        snprintf(named, sizeof named, "%u.%u.%u", v.major, v.minor, v.patch);
        if (!strcmp(named, version))
            return 1;
    }
    for (size_t i = 0; c.mod && !strcmp(m->folder, c.mod) && i < f->campaign_count; ++i)
        if (f->campaigns[i].endless && !strcmp(f->campaigns[i].id, c.campaign))
            return 1;
    return 0;
}

static int updated(const unsigned char *bytes, size_t n, char versions[][24])
{
    char saved[24];
    size_t at = 0;
    int found = 0;
    for (size_t i = 0; i < nx.set.enabled_count; ++i) {
        const nx_mod_record *m = nx_slot((int)i);
        if (!m->enabled)
            continue;
        if (nx_save_metadata_version(bytes, n, m->folder, saved, sizeof saved) &&
            strcmp(saved, versions[at]) && takes(m, saved)) {
            strcpy(versions[at], saved);
            found = 1;
        }
        ++at;
    }
    return found;
}

int nx_slot_allowed(int slot)
{
    size_t n;
    unsigned char *bytes = sidecar(slot, &n);
    nx_sidecar_result result = nx_save_metadata_check(bytes, n, nx.hash, nx.set.active.allow_hash_mismatch);
    if (result != NX_SIDECAR_MATCH) {
        static const char changed[] = "Mods changed since this save";
        nx_save_mod mods[NX_MODS_DISCOVERY_MAX];
        char versions[NX_MODS_DISCOVERY_MAX][24], what[180], line[256];
        size_t count = running(mods, versions);
        int older = updated(bytes, n, versions);
        int known = nx_save_metadata_difference(bytes, n, mods, count, what, sizeof what);
        if (known && older && !*what) {
            nx_log("slot %d: made with another version of a mod, which this version accepts", slot);
            free(bytes);
            return 1;
        }
        snprintf(line, sizeof line, "%s%s %s", changed, result == NX_SIDECAR_REFUSE ? ":" : ", loaded anyway:",
                 !known  ? "it has no record of its mods"
                 : *what ? what
                         : "the same mods, but their files are different");
        nx_notice(line);
        if (nx.api.ui_message)
            nx.api.ui_message(nx.api.ctx, changed, sizeof changed - 1);
    }
    free(bytes);
    return result != NX_SIDECAR_REFUSE;
}

void nx_slot_written(int slot)
{
    static const char incomplete[] = "Save incomplete. Could not save mod data. Try another slot.";
    int saved = 0;
    nx_store_block blocks[NX_MODS_DISCOVERY_MAX];
    nx_save_mod mods[NX_MODS_DISCOVERY_MAX];
    char versions[NX_MODS_DISCOVERY_MAX][24], path[241];
    size_t count = 0, cap = 1, used = 0;
    unsigned char *snapshot = NULL;
    nx_save_metadata meta = {nx_save_current(), nx.hash, nx.ctx->build, mods, 0, nx_floor_hash()};
    nx_store_live(0);
    if (!nx_save_sidecar_path(meta.context, slot, 0, path) || !nx_file_io.remove_file(NULL, path))
        goto done;
    for (size_t i = 0; i < nx.set.enabled_count; ++i) {
        nx_mod_record *m = nx_slot((int)i);
        unsigned char *data = NULL;
        size_t len;
        if (m->enabled && nx.host && m->manifest.script[0] && context(m)) {
            if (!nx_luau_store_export(nx.host, i, &data, &len))
                goto done;
            blocks[count++] = (nx_store_block){m->folder, {data, len}};
            cap += len + strlen(m->folder) + 5;
        }
    }
    meta.mod_count = running(mods, versions);
    snapshot = malloc(cap);
    saved = snapshot && nx_snapshot_encode(blocks, count, snapshot, cap, &used) &&
            nx_save_publish(&nx_file_io, &meta, slot, snapshot, used);
done:
    if (saved) {
        nx_rows_written(slot);
        if (!strcmp(nx.notice, incomplete))
            nx.notice[0] = 0;
        nx_event(NX_EV_SAVE, NULL, slot, 0);
    } else {
        nx_notice(incomplete);
        if (nx.api.ui_message)
            nx.api.ui_message(nx.api.ctx, incomplete, sizeof incomplete - 1);
    }
    for (size_t i = 0; i < count; ++i)
        free((void *)blocks[i].body.data);
    free(snapshot);
}

void nx_slot_stores(int slot)
{
    unsigned char *data = NULL;
    size_t len = 0;
    char path[241];
    int readable = nx_save_sidecar_path(nx_save_current(), slot, 1, path) &&
                   (nx_file_read(path, NX_MODS_DISCOVERY_MAX * (NX_SNAPSHOT_BLOCK_MAX + 38u), &data,
                                 &len) ||
                    nx_file_missing(path));
    for (size_t i = 0; i < nx_luau_mod_count(nx.host); ++i) {
        const char *folder = nx_slot((int)i)->folder;
        nx_store_bytes body = {0};
        if (!readable ||
            !nx_snapshot_find(data, len, NX_MODS_DISCOVERY_MAX, folder, &body)) {
            nx_log("%s: save store unreadable, keeping current store", folder);
            continue;
        }
        if (!body.data || !body.len)
            nx_luau_store_clear(nx.host, i);
        else if (!nx_luau_store_import(nx.host, i, body.data, body.len))
            nx_log("%s: save store rejected, keeping current store", folder);
    }
    free(data);
}
