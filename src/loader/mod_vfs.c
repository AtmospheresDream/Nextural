#include "nx_state.h"
#include "mod_coop_rows.h"
#include <stdlib.h>
#include <string.h>
#include <strings.h>

static void index_error(void *ctx, int slot, const char *path, nx_vfs_err e)
{
    nx_mod_record *m = nx_slot(slot);
    unsigned char *bad = ctx;
    nx_log("%s/%s: %s", m ? m->folder : "mods", path, nx_vfs_strerror(e));
    if (m && (e == NX_VFS_E_FOLDER || e == NX_VFS_E_PLACE))
        nx_warn(slot, "%.100s: %s", path, nx_vfs_strerror(e));
    if (m && (e == NX_VFS_E_SIZE || e == NX_VFS_E_MOD_SIZE || e == NX_VFS_E_ESCAPE ||
              e == NX_VFS_E_LINKS || e == NX_VFS_E_REPARSE || e == NX_VFS_E_DOT))
        bad[m - nx.set.mods] = 1;
}

static int init(nx_ctx *ctx)
{
    for (;;) {
        unsigned char bad[NX_MODS_DISCOVERY_MAX] = {0};
        size_t i;
        int retry = 0;
        nx_warn_again();
        nx_mod_error err = nx_mod_build_index(&nx.set, &nx.index, index_error, bad);
        if (err)
            break;
        for (i = 0; i < nx.set.count; ++i) {
            nx_mod_record *m = &nx.set.mods[i];
            if (bad[i] && m->enabled) {
                nx_stop_mod(m, "unsafe or oversized file in mod directory");
                retry = 1;
            }
        }
        if (!retry) {
            err = nx_mod_set_hash(&nx.set, nx.index, nx.hash);
            if (!err) {
                nx.set_changed = 0;
                ctx->enabled_mods = (unsigned)nx.set.enabled_count;
                return 0;
            }
        }
        nx_vfs_index_free(nx.index);
        nx.index = NULL;
        if ((!retry && err != NX_MOD_IO) || nx_mod_resolve(&nx.set, NULL, NULL))
            break;
    }
    for (size_t i = 0; i < nx.set.count; ++i)
        nx_stop_mod(&nx.set.mods[i], "VFS index unavailable");
    return -1;
}

int nx_author_index(void)
{
    if (!nx_author() || nx.set.enabled_count != 1 || nx.active_slot != 0)
        return 0;
    nx_mod_record *m = nx_slot(0);
    nx_vfs_mapdir dirs[NX_MAPS_MAX];
    size_t count = 0;
    int slot;
    if (!m || m->manifest.map_count > NX_COUNT(dirs))
        return 0;
    for (size_t i = 0; i < m->manifest.map_count; ++i)
        if (m->manifest.maps[i].explicit_dir)
            dirs[count++] = (nx_vfs_mapdir){m->manifest.maps[i].dir, m->manifest.maps[i].id};
    unsigned char bad[NX_MODS_DISCOVERY_MAX] = {0};
    nx_vfs_index *next = nx_vfs_index_new();
    if (!next)
        return 0;
    if (nx_vfs_index_add_mod(next, m->folder, dirs, count, &slot) ||
        nx_vfs_index_scan(next, slot, m->root, index_error, bad) || bad[m - nx.set.mods]) {
        nx_vfs_index_free(next);
        return 0;
    }
    nx_vfs_index_finish(next, NULL, NULL);
    size_t n = nx_vfs_index_count(next);
    unsigned char *allowed = calloc(n + 1, 1);
    if (!allowed) {
        nx_vfs_index_free(next);
        return 0;
    }
    for (size_t i = 0; i < n; ++i)
        allowed[i] = !nx_vfs_index_at(next, i)->loader_only;
    nx_write_lock();
    nx_vfs_index_free(nx.index);
    free(nx.admitted);
    nx.admitted = allowed;
    nx.index = next;
    nx_write_unlock();
    return 1;
}

enum { ASSET_MISSING = -2, ASSET_EPISODES = -1 };

static int usable(size_t entry) { return nx.admitted[entry] && nx.admitted[entry] != NX_FILE_FULL; }

static size_t find(const char *key)
{
    size_t lo = 0, hi = nx_vfs_index_count(nx.index);
    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;
        const nx_vfs_entry *e = nx_vfs_index_at(nx.index, mid);
        if (!e->loader_only && strcmp(e->vpath, key) < 0)
            lo = mid + 1;
        else
            hi = mid;
    }
    return lo;
}

int nx_map_present(const char *map)
{
    char key[241];
    const nx_vfs_entry *e;
    uint32_t seed, number;
    if (nx_registry_floor(nx.registry, map, &seed, &number))
        return 1;
    snprintf(key, sizeof key, "custom/map_%s/map.mdx4", map);
    e = nx_vfs_index_at(nx.index, find(key));
    return e && !e->loader_only && !strcmp(e->vpath, key);
}

static int read_asset(const char *path, size_t size, unsigned char **buf, size_t *len)
{
    char key[241];
    size_t lo, begin;
    *buf = NULL;
    *len = 0;
    if (!nx.admitted || nx_vfs_path_normalize(path, size, NX_VFS_FILE, key))
        return ASSET_MISSING;
    if (!strcmp(key, NX_EPISODE_FILE) && nx.episodes && nx.episode_bytes) {
        *buf = malloc(nx.episode_bytes);
        if (!*buf)
            return ASSET_MISSING;
        memcpy(*buf, nx.episodes, nx.episode_bytes);
        *len = nx.episode_bytes;
        return ASSET_EPISODES;
    }
    int made = nx_floor_read(key, buf, len);
    if (made >= 0)
        return made;
    begin = lo = find(key);
    for (;;) {
        const nx_vfs_entry *e = nx_vfs_index_at(nx.index, lo);
        if (!e || e->loader_only || strcmp(e->vpath, key))
            break;
        if (usable(lo) && e->slot == nx.active_slot && nx_checked_read(e, SIZE_MAX, buf, len))
            return e->slot;
        ++lo;
    }
    while (lo > begin) {
        const nx_vfs_entry *e = nx_vfs_index_at(nx.index, --lo);
        if (usable(lo) && e->slot != nx.active_slot && nx_checked_read(e, SIZE_MAX, buf, len))
            return e->slot;
    }
    return ASSET_MISSING;
}

int nx_asset_read(const char *path, size_t size, unsigned char **buf, size_t *len)
{
    return read_asset(path, size, buf, len) != ASSET_MISSING;
}

static nx_fn original_open, original_exists;
typedef struct {
    uint32_t words[7];
} game_string;

typedef struct {
    char local[NX_VFS_PATH_MAX + 1], result[64];
    char *path;
    int trace;
} request;

int nx_archive_read(const char *path, unsigned char **buf, size_t *len)
{
    game_string s;
    uint32_t size = 0, block;
    if (nx_gstr_make(&s, path, (uint32_t)strlen(path)))
        return 0;
    block = nx_str28_call(original_open, &size, &s);
    if (!block)
        return 0;
    *buf = malloc((size_t)size + 1);
    if (*buf) {
        memcpy(*buf, (void *)(uintptr_t)block, size);
        *len = size;
    }
    nx_game_call("crt.free", &block, 1, NULL);
    return *buf != NULL;
}

static struct {
    uint64_t most, taken, lasting;
    const char *why;
} rooms[] = {{NX_CONTENT_PICTURES_MAX, 0, 0, "the pictures of mods would unpack to more than 1 GiB in this map"},
             {NX_CONTENT_SOUNDS_MAX, 0, 0, "the sounds of mods would take more than 512 MiB in this map"}};

static int is_sound(const char *path) { return !strncmp(path, "data3/sound", 11); }

void nx_room_reset(void)
{
    for (size_t i = 0; i < NX_COUNT(rooms); ++i)
        rooms[i].taken = rooms[i].lasting;
    for (size_t i = 0; nx.admitted && i < nx_vfs_index_count(nx.index); ++i)
        if (nx.admitted[i] == NX_FILE_FULL)
            nx.admitted[i] = 1;
}

uint64_t nx_room_needed(const char *path, const unsigned char *data, size_t len)
{
    return is_sound(path) ? nx_content_sound(data, len) : nx_content_picture(data, len);
}

int nx_room_for(const char *path, uint64_t bytes)
{
    int kind = is_sound(path);
    if (bytes <= rooms[kind].most - rooms[kind].taken)
        return 1;
    nx_log("%s: not used, %s", path, rooms[kind].why);
    return 0;
}

int nx_room_take(const char *path, uint64_t bytes, int lasts)
{
    int kind = is_sound(path);
    if (!nx_room_for(path, bytes))
        return 0;
    rooms[kind].taken += bytes;
    if (lasts)
        rooms[kind].lasting += bytes;
    return 1;
}

static int bones_fit(const char *path, size_t size)
{
    static const char *const ends[] = {".xskb", "_anim.xska"};
    char key[241], name[2][256];
    unsigned char *buf[2] = {NULL, NULL};
    size_t len[2] = {0}, n;
    int from[2], half = -1;
    nx_content_err err = NX_CONTENT_OK;
    if (nx_vfs_path_normalize(path, size, NX_VFS_FILE, key))
        return 1;
    n = strlen(key);
    for (int i = 0; i < 2; ++i)
        if (n > strlen(ends[i]) && !strcmp(key + n - strlen(ends[i]), ends[i]))
            half = i;
    if (half < 0)
        return 1;
    n -= strlen(ends[half]);
    for (int i = 0; i < 2; ++i) {
        snprintf(name[i], sizeof name[i], "%.*s%s", (int)n, key, ends[i]);
        from[i] = read_asset(name[i], strlen(name[i]), &buf[i], &len[i]);
    }
    for (int i = 0; i < 2 && (from[0] >= 0 || from[1] >= 0); ++i)
        if (from[i] < 0)
            nx_archive_read(name[i], &buf[i], &len[i]);
    if (buf[0] && buf[1])
        err = nx_content_bones(buf[0], len[0], buf[1], len[1]);
    free(buf[0]);
    free(buf[1]);
    if (err)
        nx_log("%s: not used, %s", name[half], nx_content_strerror(err));
    return !err;
}

static int lookup(request *r, const game_string *str, uint8_t hook, unsigned char **buf, size_t *len)
{
    size_t cap = sizeof r->local;
    r->path = r->local;
    if (nx.trace_vfs && str->words[5] >= cap && str->words[5] < 32768) {
        cap = (size_t)str->words[5] + 1;
        r->path = malloc(cap);
        if (!r->path)
            return ASSET_MISSING;
    }
    long n = nx_gstr_read(str, r->path, cap);
    if (n < 0)
        return ASSET_MISSING;
    r->trace = nx.trace_vfs && nx_vfs_trace_first(r->path, (size_t)n, hook);
    nx_read_lock();
    int slot = read_asset(r->path, (size_t)n, buf, len);
    if (slot >= 0 && !bones_fit(r->path, (size_t)n)) {
        free(*buf);
        *buf = NULL;
        slot = ASSET_MISSING;
    }
    if (r->trace && slot >= 0)
        snprintf(r->result, sizeof r->result, "served by mod %s", nx_slot(slot)->folder);
    else if (r->trace && slot == ASSET_EPISODES)
        strcpy(r->result, "generated campaign script");
    nx_read_unlock();
    return slot;
}

static void finish_request(request *r, const char *hook, const char *fallback)
{
    if (r->trace)
        nx_log("trace_vfs %s %s path=%s", hook, fallback ? fallback : r->result, r->path);
    if (r->path != r->local)
        free(r->path);
}

typedef struct {
    unsigned count;
    nx_content_err why;
} dropped_lines;

static void count_line(void *ctx, uint64_t line, nx_content_err why)
{
    dropped_lines *dropped = ctx;
    (void)line;
    ++dropped->count;
    dropped->why = why;
}

static int check_pair(const char *path, int slot, unsigned char **buf, size_t *len)
{
    static const char mover[] = "mover.script", zone[] = "map.zone";
    char key[241], mesh_path[256];
    unsigned char *meshes = NULL;
    const char *name;
    size_t mesh_len = 0;
    dropped_lines dropped = {0};
    if (!path || nx_vfs_path_normalize(path, strlen(path), NX_VFS_FILE, key) ||
        !(name = strrchr(key, '/')) || (strcmp(++name, mover) && strcmp(name, zone)))
        return slot;
    snprintf(mesh_path, sizeof mesh_path, "%.*smoverdata.mdv4", (int)(name - key), key);
    int mesh_slot = read_asset(mesh_path, strlen(mesh_path), &meshes, &mesh_len);
    if (slot < 0 && (mesh_slot < 0 || !nx_archive_read(key, buf, len))) {
        free(meshes);
        return slot;
    }
    if (mesh_slot < 0)
        nx_archive_read(mesh_path, &meshes, &mesh_len);
    if (slot < 0)
        slot = mesh_slot;
    nx_content_err err;
    if (!strcmp(name, zone)) {
        err = nx_content_zone(*buf, *len, meshes, mesh_len, count_line, &dropped);
    } else {
        nx_content_script out = {0};
        err = nx_content_mover(*buf, *len, meshes, mesh_len, nx_slot(slot)->folder, &out,
                               count_line, &dropped);
        free(*buf);
        *buf = out.data;
        *len = out.len;
    }
    if (err)
        nx_log("%s: %s", key, nx_content_strerror(err));
    else if (dropped.count && strcmp(name, zone))
        nx_log("%s: %u lines do not match %s", key, dropped.count, mesh_path);
    else if (dropped.count)
        nx_log("%s: %u rows are left out: %s", key, dropped.count, nx_content_strerror(dropped.why));
    free(meshes);
    return slot;
}

static uint32_t end_text(const char *path, uint32_t text, uint32_t size)
{
    size_t len = strlen(path);
    void *copy = len > 7 && !strcasecmp(path + len - 7, ".script") ? nx_game_buffer((const void *)(uintptr_t)text, size) : NULL;
    if (!copy)
        return text;
    nx_game_call("crt.free", &text, 1, NULL);
    return (uint32_t)(uintptr_t)copy;
}

static uint32_t open_read(uint32_t *size, void *str)
{
    unsigned char *buf;
    size_t len;
    request r = {0};
    int slot = lookup(&r, str, 1, &buf, &len);
    nx_read_lock();
    slot = check_pair(r.path, slot, &buf, &len);
    nx_read_unlock();
    char key[241];
    if (slot >= 0 && size && !nx_vfs_path_normalize(r.path, strlen(r.path), NX_VFS_FILE, key) &&
        !nx_room_take(key, nx_room_needed(key, buf, len),
                      is_sound(key) && strncmp(key + 11, "_dyn/", 5))) {
        free(buf);
        slot = ASSET_MISSING;
    }
    if (slot != ASSET_MISSING) {
        void *game = size ? nx_game_buffer(buf, (uint32_t)len) : NULL;
        free(buf);
        if (game) {
            nx_gstr_free(str);
            *size = (uint32_t)len;
            nx_rows_asset(r.path, game, len);
            nx_run_bytes(r.path, game, len);
            if (slot == ASSET_EPISODES)
                nx_campaign_script_opened();
            finish_request(&r, "fs.open_read", r.result[0] ? NULL : "game archive");
            return (uint32_t)(uintptr_t)game;
        }
    }
    uint32_t game = nx_str28_call(original_open, size, str);
    if (game && size) {
        game = end_text(r.path, game, *size);
        nx_rows_asset(r.path, (void *)(uintptr_t)game, *size);
        nx_run_bytes(r.path, (const void *)(uintptr_t)game, *size);
    }
    finish_request(&r, "fs.open_read", game ? "game archive" : "missing");
    return game;
}

static __thread int *loose_probe;

static unsigned char game_exists(game_string path, int *loose)
{
    int *previous = loose_probe;
    loose_probe = loose;
    unsigned char present = ((unsigned char (*)(game_string))original_exists)(path);
    loose_probe = previous;
    return present;
}

void nx_trace_loose_open(const char *path, const char *mode, int present)
{
    if (!path || !mode || mode[0] != 'r')
        return;
    if (loose_probe) {
        *loose_probe |= present;
        return;
    }
    if (present)
        nx_run_bytes(path, NULL, 0);
    if (nx.trace_vfs && nx_vfs_trace_first(path, strlen(path), 4))
        nx_log("trace_vfs save.path %s path=%s", present ? "loose file" : "missing", path);
}

int nx_early_kept(const char *path)
{
    static const char *const kept[][2] = {
        {"hud/", "bloop bombarm detonator endarm firstaid flame grenadearm kgst kick "
                 "launcher mult pistol railgunalt remote rlaunch screenmesh shotgunarm "
                 "sub trip"},
        {"beast/", "biginsect bloop brainprime brainsucker/ bruteflame brutex bule/ "
                   "ceilturret/ creep dino fem fishy flamebot floater globule greenbrute "
                   "gunbot hollow hunter/ insect invader jumpbrute jumpmach launchbot "
                   "launchbrute/ megabloop minibloop minigun monsthand plasmbot rocketb "
                   "rocketslug sawbot shotbrute/ spider turret/ uncyb8 wasp/"},
        {"debris/", "bloopgib botgib braingib gib0 gib1 gib2 gib3 gib4 gib5 gib6 gib7 "
                    "gib8 gibman pumpkin sawbotgib slate"},
        {"deco/", "dcam plant smallpalm tallpalm"},
        {"door/", "button exitbutton fnswitch heavyball knob pipeswitch switch. switch_ "
                  "wallswitch"},
        {"item/", "food_burger food_soda"},
        {"bull/", "shield toolthrow"},
        {"test/", "splaser tripmine."}};
    size_t n = strlen(path);
    if (n > 4 && !strcmp(path + n - 4, ".xms"))
        return 1;
    if (n > 4 && !strcmp(path + n - 4, ".png"))
        return 0;
    for (size_t i = 0; !strncmp(path, "data/mesh_", 10) && i < NX_COUNT(kept); ++i) {
        size_t folder = strlen(kept[i][0]);
        if (strncmp(path + 10, kept[i][0], folder))
            continue;
        for (const char *word = kept[i][1]; *word; word += strspn(word, " ")) {
            size_t len = strcspn(word, " ");
            if (!strncmp(path + 10 + folder, word, len))
                return 1;
            word += len;
        }
    }
    if (nx.admitted && (!strncmp(path, "data3/sound", 11) || !strncmp(path, "data/font/", 10)))
        for (size_t i = 0; i < nx_vfs_index_count(nx.index); ++i)
            if (nx.admitted[i] == NX_FILE_UNUSED && !strcmp(nx_vfs_index_at(nx.index, i)->vpath, path))
                return 1;
    return 0;
}

static int base_present(const char *path)
{
    game_string s;
    int loose = 0;
    if (!original_exists || nx_gstr_make(&s, path, (uint32_t)strlen(path)))
        return 0;
    return game_exists(s, &loose);
}

unsigned nx_base_file(void *ctx, const char *path)
{
    int map = !strncmp(path, "data/map_", 9);
    (void)ctx;
    if (base_present(path))
        return NX_MOD_BASE_FILE | (map ? NX_MOD_BASE_MAP : 0u) |
               (nx_early_kept(path) ? NX_MOD_BASE_KEPT : 0u);
    const char *file = map ? strchr(path + 9, '/') : NULL;
    if (file && strcmp(file, "/map.mdx4")) {
        char mesh[NX_VFS_PATH_MAX + 1];
        int n = snprintf(mesh, sizeof mesh, "%.*s/map.mdx4", (int)(file - path), path);
        if (n > 0 && (size_t)n < sizeof mesh && base_present(mesh))
            return NX_MOD_BASE_MAP;
    }
    return 0;
}

static unsigned char exists(game_string path)
{
    unsigned char *buf;
    size_t len;
    request r = {0};
    if (lookup(&r, &path, 2, &buf, &len) != ASSET_MISSING) {
        free(buf);
        nx_gstr_free(&path);
        finish_request(&r, "fs.exists", NULL);
        return 1;
    }
    int loose = 0;
    unsigned char present = game_exists(path, &loose);
    finish_request(&r, "fs.exists", !present ? "missing" : loose ? "loose file" : "game archive");
    return present;
}

static const nx_hook_bind binds[] = {
    {"fs.open_read", NX_CONV_CUSTOM, NX_CUSTOM_STR28, (nx_fn)open_read, &original_open},
    {"fs.exists", NX_CONV_CDECL, NULL, (nx_fn)exists, &original_exists}};

static void frame(nx_ctx *ctx, int in_map)
{
    (void)ctx;
    (void)in_map;
#ifdef _WIN32
    static int refreshed;
    if (!in_map && !refreshed) {
        refreshed = 1;
        nx_textures_refresh();
        nx_early_refresh();
    }
#endif
}

static void shutdown(nx_ctx *ctx)
{
    (void)ctx;
    nx_write_lock();
    nx_vfs_index_free(nx.index);
    nx.index = NULL;
    nx_floors_free();
    nx_write_unlock();
}

const nx_module nx_mod_vfs = {"vfs", binds, NX_COUNT(binds), init, frame, shutdown};
