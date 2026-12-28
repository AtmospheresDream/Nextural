#include "nx_vfs.h"
#include "vfs_int.h"

#include <stdlib.h>
#include <string.h>
#include <strings.h>

typedef struct mod_rec {
    char id[NX_VFS_MOD_ID_MAX + 1];
    nx_vfs_mapdir *dirs;
    size_t ndirs;
    size_t files;
    uint64_t bytes;
} mod_rec;

struct nx_vfs_index {
    mod_rec *mods;
    size_t nmods, capmods;
    nx_vfs_entry *e;
    size_t n, cap;
    int sorted;
};

static const char *const read_roots[] = {
    "assets/data", "assets/data3", "assets/data5", "maps", "music",
    "sky", "mapskin", "scripts", "gamedata", "ui",
};

static const char *const reserved_tops[] = {
    "assets", "music", "sky", "mapskin", "scripts", "gamedata", "ui", "save",
    "mod.txt", "log.txt", "store.dat",
};

#define N_READ_ROOTS (sizeof read_roots / sizeof read_roots[0])

static char *dup_str(const char *s)
{
    size_t n = strlen(s) + 1;
    char *d = malloc(n);
    if (d)
        memcpy(d, s, n);
    return d;
}

static void free_dirs(nx_vfs_mapdir *d, size_t n)
{
    size_t i;
    for (i = 0; i < n; i++) {
        free((char *)d[i].dir);
        free((char *)d[i].name);
    }
    free(d);
}

nx_vfs_index *nx_vfs_index_new(void)
{
    return calloc(1, sizeof(nx_vfs_index));
}

void nx_vfs_index_free(nx_vfs_index *idx)
{
    size_t i;

    if (!idx)
        return;
    for (i = 0; i < idx->n; i++) {
        free((char *)idx->e[i].vpath);
        free((char *)idx->e[i].src);
    }
    for (i = 0; i < idx->nmods; i++)
        free_dirs(idx->mods[i].dirs, idx->mods[i].ndirs);
    free(idx->e);
    free(idx->mods);
    free(idx);
}

int nx_vfs__slot_ok(const nx_vfs_index *idx, int slot)
{
    return idx && slot >= 0 && (size_t)slot < idx->nmods;
}

static int under(const char *path, const char *root)
{
    size_t n = strlen(root);
#ifdef _WIN32
    int same = _strnicmp(path, root, n) == 0;
#else
    int same = strncmp(path, root, n) == 0;
#endif
    return same && (path[n] == '\0' || path[n] == '/');
}

static nx_vfs_err check_dir(const char *dir, char *out)
{
    size_t i, n;
    nx_vfs_err e = nx_vfs_path_normalize(dir, strlen(dir), 0, out);

    if (e != NX_VFS_OK)
        return e;
    n = strcspn(out, "/");
    for (i = 0; i < sizeof reserved_tops / sizeof reserved_tops[0]; i++)
        if (strlen(reserved_tops[i]) == n && memcmp(out, reserved_tops[i], n) == 0)
            return NX_VFS_E_FOLDER;
    return nx_vfs_path_normalize(dir, strlen(dir), NX_VFS_KEEP_CASE, out);
}

nx_vfs_err nx_vfs_index_add_mod(nx_vfs_index *idx, const char *mod_id,
                                const nx_vfs_mapdir *dirs, size_t ndirs, int *slot)
{
    char norm[NX_VFS_PATH_MAX + 1];
    nx_vfs_mapdir *copy = NULL;
    mod_rec *m;
    size_t i, done = 0;
    nx_vfs_err e = NX_VFS_OK;

    if (!idx || !mod_id || !slot || (ndirs && !dirs) || idx->nmods >= (size_t)INT32_MAX)
        return NX_VFS_E_ARG;
    *slot = -1;
    if (!nx_vfs_valid_mod_id(mod_id, strlen(mod_id)))
        return NX_VFS_E_NAME;
    if (ndirs) {
        if (ndirs > SIZE_MAX / sizeof *copy)
            return NX_VFS_E_NOMEM;
        copy = calloc(ndirs, sizeof *copy);
        if (!copy)
            return NX_VFS_E_NOMEM;
    }
    for (i = 0; i < ndirs; i++, done++) {
        const char *nm = dirs[i].name;
        if (!dirs[i].dir || !nm) {
            e = NX_VFS_E_ARG;
            break;
        }
        if (!nx_vfs_valid_local_name(nm, strlen(nm)) || strcmp(nm, "ending") == 0) {
            e = NX_VFS_E_NAME;
            break;
        }
        e = check_dir(dirs[i].dir, norm);
        if (e != NX_VFS_OK)
            break;
        copy[i].dir = dup_str(norm);
        copy[i].name = dup_str(nm);
        if (!copy[i].dir || !copy[i].name) {
            done++;
            e = NX_VFS_E_NOMEM;
            break;
        }
    }
    if (e == NX_VFS_OK && idx->nmods == idx->capmods) {
        size_t nc = idx->capmods ? idx->capmods * 2 : 8;
        mod_rec *grown = nc > SIZE_MAX / sizeof *grown ? NULL
                                                       : realloc(idx->mods, nc * sizeof *grown);
        if (!grown) {
            e = NX_VFS_E_NOMEM;
        } else {
            idx->mods = grown;
            idx->capmods = nc;
        }
    }
    if (e != NX_VFS_OK) {
        free_dirs(copy, done);
        return e;
    }
    m = &idx->mods[idx->nmods];
    memset(m, 0, sizeof *m);
    memcpy(m->id, mod_id, strlen(mod_id) + 1);
    m->dirs = copy;
    m->ndirs = ndirs;
    *slot = (int)idx->nmods++;
    return NX_VFS_OK;
}

nx_vfs_err nx_vfs_index_add_file(nx_vfs_index *idx, int slot, const char *mod_path,
                                 size_t len, uint64_t size)
{
    char src[NX_VFS_PATH_MAX + 1], norm[NX_VFS_PATH_MAX + 1], vpath[NX_VFS_PATH_MAX + 1];
    nx_vfs_entry *ent;
    mod_rec *m;
    size_t i, depth = 0;
    int loader_only;
    nx_vfs_err e;

    if (!nx_vfs__slot_ok(idx, slot) || !mod_path)
        return NX_VFS_E_ARG;
    m = &idx->mods[slot];
    e = nx_vfs_path_normalize(mod_path, len, NX_VFS_FILE | NX_VFS_KEEP_CASE, src);
    if (e != NX_VFS_OK)
        return e;
    e = nx_vfs_path_normalize(src, strlen(src), NX_VFS_FILE, norm);
    if (e != NX_VFS_OK)
        return e;
    for (i = 0; norm[i]; i++)
        depth += norm[i] == '/';
    if (depth > NX_VFS_DEPTH_MAX)
        return NX_VFS_E_DEPTH;
    e = nx_vfs_map_path(m->id, m->dirs, m->ndirs, norm, vpath, &loader_only);
    if (e != NX_VFS_OK)
        return e;
    if (size > NX_VFS_FILE_SIZE_MAX)
        return NX_VFS_E_SIZE;
    if (m->files >= NX_VFS_FILES_MAX)
        return NX_VFS_E_COUNT;
    if (size > NX_VFS_MOD_SIZE_MAX - m->bytes)
        return NX_VFS_E_MOD_SIZE;
    if (idx->n == idx->cap) {
        size_t nc = idx->cap ? idx->cap * 2 : 64;
        nx_vfs_entry *ne;
        if (nc > SIZE_MAX / sizeof *ne)
            return NX_VFS_E_NOMEM;
        ne = realloc(idx->e, nc * sizeof *ne);
        if (!ne)
            return NX_VFS_E_NOMEM;
        idx->e = ne;
        idx->cap = nc;
    }
    ent = &idx->e[idx->n];
    ent->vpath = dup_str(vpath);
    ent->src = dup_str(src);
    if (!ent->vpath || !ent->src) {
        free((char *)ent->vpath);
        free((char *)ent->src);
        return NX_VFS_E_NOMEM;
    }
    ent->size = size;
    ent->slot = slot;
    ent->loader_only = loader_only;
    idx->n++;
    idx->sorted = 0;
    m->files++;
    m->bytes += size;
    return NX_VFS_OK;
}

static int cmp_key(const nx_vfs_entry *a, int lo, const char *vpath)
{
    if (a->loader_only != lo)
        return a->loader_only < lo ? -1 : 1;
    return strcmp(a->vpath, vpath);
}

static int cmp_entry(const void *pa, const void *pb)
{
    const nx_vfs_entry *a = pa, *b = pb;
    int c = cmp_key(a, b->loader_only, b->vpath);

    if (c)
        return c;
    if (a->slot != b->slot)
        return a->slot < b->slot ? -1 : 1;
    return strcmp(a->src, b->src);
}

static int misplaced(const char *vpath)
{
    const char *ext = strrchr(vpath, '.');
    int wav = ext && strcmp(ext, ".wav") == 0, ogg = ext && strcmp(ext, ".ogg") == 0;

    if (strncmp(vpath, "data3/", 6) == 0)
        return !wav;
    if (strncmp(vpath, "data5/", 6) == 0)
        return !ogg;
    if (ogg && strncmp(vpath, "custom/", 7) == 0 && !strchr(vpath + 7, '/'))
        return 0;
    return wav || ogg;
}

int nx_vfs__stray(const nx_vfs_index *idx, int slot, const char *rel, int folder)
{
    char tmp[NX_VFS_PATH_MAX + 1];
    const char *slash = strrchr(rel, '/'), *name = slash ? slash + 1 : rel;
    const mod_rec *m;
    size_t i;

    if (!folder) {
        const char *ext = strrchr(name, '.');
        return nx_vfs_path_normalize(rel, strlen(rel), NX_VFS_FILE, tmp) == NX_VFS_OK &&
               strcasecmp(ext, ".txt") != 0 && (slash || strcasecmp(ext, ".png") != 0);
    }
    if (name[0] == '.' || under(rel, "save"))
        return 0;
    for (i = 0; i < N_READ_ROOTS; i++)
        if (under(rel, read_roots[i]))
            return 0;
    m = &idx->mods[slot];
    for (i = 0; i < m->ndirs; i++)
        if (under(rel, m->dirs[i].dir))
            return 0;
    return 1;
}

static int cmp_folder(const nx_vfs_entry *a, const nx_vfs_entry *b)
{
    size_t an, bn;
    if (a->slot != b->slot)
        return a->slot < b->slot ? -1 : 1;
    an = (size_t)(strrchr(a->src, '/') - a->src);
    bn = (size_t)(strrchr(b->src, '/') - b->src);
    if (an != bn)
        return an < bn ? -1 : 1;
    return memcmp(a->src, b->src, an);
}

static int cmp_warning(const void *pa, const void *pb)
{
    const nx_vfs_entry *a = *(const nx_vfs_entry *const *)pa;
    const nx_vfs_entry *b = *(const nx_vfs_entry *const *)pb;
    int c = cmp_folder(a, b);
    return c ? c : strcmp(a->vpath, b->vpath);
}

void nx_vfs_index_finish(nx_vfs_index *idx, nx_vfs_log_fn log, void *ctx)
{
    size_t i, o = 0, count = 0;
    const nx_vfs_entry **warnings;

    if (!idx)
        return;
    if (idx->n > 1)
        qsort(idx->e, idx->n, sizeof *idx->e, cmp_entry);
    for (i = 0; i < idx->n; i++) {
        nx_vfs_entry *cur = &idx->e[i];
        if (o > 0) {
            nx_vfs_entry *prev = &idx->e[o - 1];
            if (prev->slot == cur->slot && cmp_key(prev, cur->loader_only, cur->vpath) == 0) {
                mod_rec *m = &idx->mods[cur->slot];
                nx_vfs__report(log, ctx, cur->slot, cur->src, strlen(cur->src), NX_VFS_E_DUP);
                m->files--;
                m->bytes -= cur->size;
                free((char *)cur->vpath);
                free((char *)cur->src);
                continue;
            }
        }
        if (log && !cur->loader_only && misplaced(cur->vpath))
            count++;
        idx->e[o++] = *cur;
    }
    idx->n = o;
    idx->sorted = 1;
    if (!count)
        return;
    warnings = malloc(count * sizeof *warnings);
    count = 0;
    for (i = 0; i < o && !idx->e[i].loader_only; i++) {
        const nx_vfs_entry *e = &idx->e[i];
        if (!misplaced(e->vpath))
            continue;
        if (warnings)
            warnings[count++] = e;
        else
            nx_vfs__report(log, ctx, e->slot, e->src, strlen(e->src), NX_VFS_E_PLACE);
    }
    if (count > 1)
        qsort(warnings, count, sizeof *warnings, cmp_warning);
    for (i = 0; i < count; i++) {
        const nx_vfs_entry *e = warnings[i];
        if (i && !cmp_folder(e, warnings[i - 1]))
            continue;
        nx_vfs__report(log, ctx, e->slot, e->src, strlen(e->src), NX_VFS_E_PLACE);
    }
    free(warnings);
}

size_t nx_vfs_index_count(const nx_vfs_index *idx)
{
    return idx ? idx->n : 0;
}

const nx_vfs_entry *nx_vfs_index_at(const nx_vfs_index *idx, size_t i)
{
    return (idx && i < idx->n) ? &idx->e[i] : NULL;
}

static size_t lower_bound(const nx_vfs_index *idx, const char *vpath)
{
    size_t lo = 0, hi = idx->n;

    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;
        if (cmp_key(&idx->e[mid], 0, vpath) < 0)
            lo = mid + 1;
        else
            hi = mid;
    }
    return lo;
}

const nx_vfs_entry *nx_vfs_resolve(const nx_vfs_index *idx, const char *game_path,
                                   size_t len, int active_slot)
{
    char v[NX_VFS_PATH_MAX + 1];
    const nx_vfs_entry *best = NULL;
    size_t i;

    if (!idx || !idx->sorted || !game_path)
        return NULL;
    if (nx_vfs_path_normalize(game_path, len, NX_VFS_FILE, v) != NX_VFS_OK)
        return NULL;
    for (i = lower_bound(idx, v); i < idx->n && cmp_key(&idx->e[i], 0, v) == 0; i++) {
        if (idx->e[i].slot == active_slot)
            return &idx->e[i];
        best = &idx->e[i];
    }
    return best;
}

nx_vfs_err nx_vfs_each_vpath(const nx_vfs_index *idx, int active_slot, nx_vfs_each_fn fn,
                             void *ctx)
{
    int *slots;
    size_t i = 0;

    if (!idx || !idx->sorted || !fn)
        return NX_VFS_E_ARG;
    slots = malloc((idx->nmods ? idx->nmods : 1) * sizeof *slots);
    if (!slots)
        return NX_VFS_E_NOMEM;
    while (i < idx->n && !idx->e[i].loader_only) {
        size_t j = i, k = 0, g;
        int has_active = 0;
        while (j < idx->n && cmp_key(&idx->e[j], 0, idx->e[i].vpath) == 0)
            j++;
        for (g = j; g > i; g--)
            if (idx->e[g - 1].slot == active_slot)
                has_active = 1;
        if (has_active)
            slots[k++] = active_slot;
        for (g = j; g > i; g--)
            if (idx->e[g - 1].slot != active_slot)
                slots[k++] = idx->e[g - 1].slot;
        fn(ctx, idx->e[i].vpath, slots, k);
        i = j;
    }
    free(slots);
    return NX_VFS_OK;
}

const char *nx_vfs__scan_root(const nx_vfs_index *idx, int slot, size_t i, int *skip)
{
    const mod_rec *m;
    const char *d;
    size_t j;

    *skip = 0;
    if (!nx_vfs__slot_ok(idx, slot))
        return NULL;
    m = &idx->mods[slot];
    if (i < N_READ_ROOTS)
        return read_roots[i];
    i -= N_READ_ROOTS;
    if (i >= m->ndirs)
        return NULL;
    d = m->dirs[i].dir;
    for (j = 0; j < N_READ_ROOTS; j++)
        if (under(d, read_roots[j]))
            *skip = 1;
    for (j = 0; j < m->ndirs; j++)
        if (j != i && under(d, m->dirs[j].dir) && (strlen(d) != strlen(m->dirs[j].dir) || j < i))
            *skip = 1;
    return d;
}
