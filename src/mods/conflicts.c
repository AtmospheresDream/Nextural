#include "mods_int.h"
#include <string.h>
typedef struct { nx_mod_set *set; FILE *file; int ok; nx_mod_base_fn base; void *base_ctx; } conflict_ctx;
static void conflict_line(conflict_ctx *c, const char *kind, const char *path, const int *slots, size_t n,
    int asset, unsigned base)
{
    size_t i;
    int line = c->file && n + ((base & NX_MOD_BASE_FILE) != 0) >= 2;
    if (!c->ok || (!line && !(base & NX_MOD_BASE_MAP))) return;
    if (line && fprintf(c->file, "%s\t%s%s", kind, path, base & NX_MOD_BASE_KEPT ? "\t_game" : "") < 0) c->file = NULL;
    for (i = 0; c->ok && i < n; ++i) {
        nx_mod_record *m;
        size_t j;
        if (slots[i] < 0 || (size_t)slots[i] >= c->set->enabled_count) { c->ok = 0; break; }
        if (!asset) for (j = 0; j < i; ++j) if (slots[j] == slots[i]) { c->ok = 0; break; }
        if (!c->ok) break;
        m = &c->set->mods[c->set->order[slots[i]]];
        if (m->slot != slots[i] || !m->enabled) { c->ok = 0; break; }
        if (base & NX_MOD_BASE_MAP) m->replaces_base_map = 1;
        if (!line || !c->file) continue;
        if (asset) ++m->asset_conflicts;
        if (fprintf(c->file, "\t%s", m->folder) < 0) c->file = NULL;
    }
    if (!line || !c->ok || !c->file) return;
    if ((base & NX_MOD_BASE_FILE) && !(base & NX_MOD_BASE_KEPT) && fputs("\t_game", c->file) < 0) c->file = NULL;
    if (c->file && fputc('\n', c->file) == EOF) c->file = NULL;
}
static void asset_conflict(void *opaque, const char *path, const int *slots, size_t n)
{
    conflict_ctx *c = opaque;
    conflict_line(c, "asset", path, slots, n, 1, c->base ? c->base(c->base_ctx, path) : 0u);
}
static int game_key_valid(const char *s)
{
    size_t i;
    if (!s || !*s) return 0;
    for (i = 0; s[i]; ++i) {
        unsigned char c = (unsigned char)s[i];
        if (i >= NX_MODS_LINE_MAX || !((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') ||
            (c >= '0' && c <= '9') || c == '_' || c == '.')) return 0;
    }
    return strchr(s, '.') != NULL;
}
nx_mod_error nx_mod_conflicts_write_full(nx_mod_set *s, const nx_vfs_index *idx, int active_slot,
    const char *dir, const nx_mod_game_conflict *game, size_t game_count, nx_mod_base_fn base, void *base_ctx)
{
    nx_mod_output *out;
    conflict_ctx c;
    size_t i;
    nx_mod_error e;
    if (!s || !idx || !dir || (game_count && !game) || s->count > NX_MODS_DISCOVERY_MAX ||
        s->enabled_count > s->count || (s->count && !s->mods) || (s->enabled_count && !s->order))
        return NX_MOD_VALUE;
    for (i = 0; i < s->enabled_count; ++i)
        if (s->order[i] >= s->count) return NX_MOD_VALUE;
    for (i = 0; i < game_count; ++i)
        if (!game_key_valid(game[i].key) || !game[i].slots || game[i].count < 2 ||
            game[i].count > s->enabled_count) return NX_MOD_VALUE;
    out = nx_mod_output_open(dir);
    for (i = 0; i < s->count; ++i) { s->mods[i].asset_conflicts = 0; s->mods[i].replaces_base_map = 0; }
    c = (conflict_ctx){s, out ? nx_mod_output_file(out) : NULL, 1, base, base_ctx};
    c.ok = nx_vfs_each_vpath(idx, active_slot, asset_conflict, &c) == NX_VFS_OK && c.ok;
    for (i = 0; c.ok && i < game_count; ++i)
        conflict_line(&c, "gamedata", game[i].key, game[i].slots, game[i].count, 0, 0u);
    e = out ? nx_mod_output_close(out, "conflicts.log", c.ok && c.file) : NX_MOD_IO;
    if (e) for (i = 0; i < s->count; ++i) s->mods[i].asset_conflicts = 0;
    return e;
}
nx_mod_error nx_mod_conflicts_write(nx_mod_set *s, const nx_vfs_index *idx, int active_slot, const char *dir,
    nx_mod_base_fn base, void *base_ctx)
{
    return nx_mod_conflicts_write_full(s, idx, active_slot, dir, NULL, 0, base, base_ctx);
}
