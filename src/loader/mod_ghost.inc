enum { GHOST_MODS = 8 };
typedef struct {
    float pos[3], yaw, pitch;
} sample;

typedef struct {
    uint8_t magic[4], key[32], sum[32];
    uint32_t count;
    sample at[];
} track;

typedef struct {
    int slot, limit, best;
    char path[128];
    const char *status;
    track *previous;
} race_entry;

static nx_sha256_ctx map_hash;
static int hashing, geometry, zones;
static uint8_t key[32];
static track *route;
static int capacity;
static race_entry races[GHOST_MODS];
static size_t nraces;

static void release_tracks(void)
{
    for (size_t i = 0; i < nraces; ++i)
        free(races[i].previous);
    nraces = 0;
    free(route);
    route = NULL;
    capacity = 0;
}

void nx_run_bytes(const char *path, const void *data, size_t len)
{
    static const char *const files[] = {"map.mdx4", "map.zone", "map.surf", "moverdata.mdv4",
                                         "pathmover.pbin", "mover.script", "light.script"};
    if (!nx_main_thread() || !hashing || !path)
        return;
    const char *base = path;
    for (const char *p = path; *p; ++p)
        if (*p == '/' || *p == '\\')
            base = p + 1;
    for (size_t i = 0; i < NX_COUNT(files); ++i) {
        const char *p = base, *q = files[i];
        while (*q && (*p == *q || (*p >= 'A' && *p <= 'Z' && *p + 32 == *q))) {
            ++p;
            ++q;
        }
        if (*p || *q)
            continue;
        unsigned char *loose = NULL;
        if (!data) {
            nx_vfs_root *root;
            if (!nx_vfs_root_open(".", &root)) {
                nx_vfs_read(root, path, NX_VFS_SIZE_ANY, &loose, &len);
                nx_vfs_root_close(root);
            }
            data = loose;
        }
        if (!data || (!len && !strstr(files[i], ".script")) || len > NX_VFS_FILE_SIZE_MAX) {
            free(loose);
            hashing = geometry = zones = 0;
            return;
        }
        geometry |= i == 0;
        zones |= i == 1;
        uint32_t tag[] = {(uint32_t)i, (uint32_t)len};
        nx_sha256_update(&map_hash, tag, sizeof tag);
        nx_sha256_update(&map_hash, data, len);
        free(loose);
        break;
    }
}

static void track_key(void)
{
    nx_sha256_update(&map_hash, nx.map, strlen(nx.map) + 1);
    nx_sha256_update(&map_hash, &nx.ctx->build, sizeof nx.ctx->build);
    nx_sha256_update(&map_hash, run.initial, sizeof run.initial);
    nx_sha256_update(&map_hash, nx.hash, 64);
    for (size_t i = 0; i < nx.set.enabled_count; ++i) {
        const nx_mod_record *m = nx_slot((int)i);
        if (m->enabled)
            nx_sha256_update(&map_hash, m->folder, strlen(m->folder) + 1);
    }
    nx_sha256_final(&map_hash, key);
}

static int valid_sample(const sample *s)
{
    return isfinite(s->pos[0]) && isfinite(s->pos[1]) && isfinite(s->pos[2]) &&
           isfinite(s->yaw) && isfinite(s->pitch);
}

static size_t track_size(unsigned n) { return sizeof(track) + n * sizeof(sample); }

static int read_track(const race_entry *r, track **out)
{
    unsigned char *data = NULL;
    size_t len = 0;
    uint8_t digest[32];
    if (!nx_file_read(r->path, track_size((unsigned)r->limit), &data, &len))
        return nx_file_missing(r->path);
    track *t = (track *)data;
    if (len < sizeof *t || memcmp(t->magic, "NXG1", 4) || memcmp(t->key, key, sizeof key) ||
        !t->count || t->count > (unsigned)r->limit || len != track_size(t->count))
        goto bad;
    nx_sha256(t->at, t->count * sizeof(sample), digest);
    if (memcmp(digest, t->sum, sizeof digest))
        goto bad;
    for (unsigned i = 0; i < t->count; ++i)
        if (!valid_sample(&t->at[i]))
            goto bad;
    *out = t;
    return 1;
bad:
    free(data);
    return 0;
}

static race_entry *racer(int slot)
{
    for (size_t i = 0; i < nraces; ++i)
        if (races[i].slot == slot)
            return &races[i];
    return NULL;
}

static int invalid_track(void)
{
    return !run.active || run.interrupted || (run.flags & (NX_RUN_LOAD | NX_RUN_JUMP | NX_RUN_CONSOLE |
            NX_RUN_GAP | NX_RUN_SESSION)) || *demo || nx_session_state();
}

static int race(void *ctx, int slot, int limit, int best)
{
    const nx_mod_record *m = nx_slot(slot);
    (void)ctx;
    if (!run.starting || run.done || !m || !m->enabled || limit <= 0 || limit > NX_GHOST_STEPS ||
        *demo || nx_session_state())
        return -1;
    mark(NULL, NX_RUN_PRACTICE);
    if (nraces == GHOST_MODS || racer(slot) || invalid_track() || !geometry || !zones || strlen(nx.hash) != 64 ||
        !nx.api.player_get || !nx.api.ent_alive || !nx.api.ent_pos || !nx.api.ent_ori)
        return -1;
    race_entry *r = &races[nraces++];
    *r = (race_entry){.slot = slot, .limit = limit, .best = best, .status = "error"};
    char hex[65];
    nx_sha256_hex(key, hex);
    snprintf(r->path, sizeof r->path, "modsaves/%s/%s-%s.nxg", m->folder, best ? "best" : "last", hex);
    if (limit > capacity) {
        track *bigger = realloc(route, track_size((unsigned)limit));
        if (!bigger)
            return -1;
        route = bigger;
        capacity = limit;
    }
    if (!read_track(r, &r->previous)) {
        nx_log("%s: cannot read the ghost, keeping the file", m->folder);
        return -1;
    }
    r->status = "recording";
    return r->previous ? (int)r->previous->count : 0;
}

static const char *ghost_status(void *ctx, int slot)
{
    race_entry *r = racer(slot);
    (void)ctx;
    if (!r || nx_session_state())
        return "off";
    if (invalid_track())
        return "invalid";
    return run.steps > r->limit ? "full" : r->status;
}

static int ghost_pose(void *ctx, int slot, int step, float pos[3], float ori[3])
{
    race_entry *r = racer(slot);
    (void)ctx;
    if (!step)
        step = run.steps;
    if (!r || invalid_track() || !r->previous || step < 1 || (unsigned)step > r->previous->count)
        return 0;
    const sample *s = &r->previous->at[step - 1];
    memcpy(pos, s->pos, sizeof s->pos);
    ori[0] = s->yaw;
    ori[1] = s->pitch;
    ori[2] = 0;
    return 1;
}

static void record_pose(void)
{
    nx_game_ent me;
    float ori[3];
    if (run.steps > capacity || invalid_track())
        return;
    sample *s = &route->at[run.steps - 1];
    if (!nx.api.player_get(nx.api.ctx, &me) || !nx.api.ent_pos(nx.api.ctx, me.index, s->pos) ||
        !nx.api.ent_ori(nx.api.ctx, me.index, ori)) {
        mark(NULL, NX_RUN_GAP);
        return;
    }
    if (!nx.api.ent_alive(nx.api.ctx, me.index))
        run.interrupted = 1;
    s->yaw = ori[0];
    s->pitch = ori[1];
    if (!valid_sample(s))
        mark(NULL, NX_RUN_GAP);
}

static int publish(const char *path)
{
    char temp[144];
    const nx_save_io *io = &nx_file_io;
    snprintf(temp, sizeof temp, "%s.tmp", path);
    if (!io->remove_file(io->ctx, temp))
        return 0;
    if (io->write_temp(io->ctx, temp, route, track_size(route->count)) &&
        io->replace_file(io->ctx, temp, path))
        return 1;
    io->remove_file(io->ctx, temp);
    return 0;
}

static void save_tracks(void)
{
    if (!run.steps || run.steps > capacity || invalid_track())
        return;
    route->count = (uint32_t)run.steps;
    memcpy(route->magic, "NXG1", 4);
    memcpy(route->key, key, sizeof key);
    nx_sha256(route->at, route->count * sizeof(sample), route->sum);
    for (size_t i = 0; i < nraces; ++i) {
        race_entry *r = &races[i];
        if (run.steps > r->limit || strcmp(r->status, "recording") || nx_script_stopped(r->slot))
            continue;
        char path[144];
        snprintf(path, sizeof path, "%s.lock", r->path);
        void *lock = nx_file_lock(path);
        track *current = NULL;
        r->status = "error";
        if (lock) {
            if (read_track(r, &current)) {
                if (r->best && current && current->count <= route->count)
                    r->status = "kept";
                else if (publish(r->path))
                    r->status = "saved";
            }
            free(current);
            nx_file_unlock(lock);
        }
        if (!strcmp(r->status, "error"))
            nx_log("%s: could not save the ghost", nx_slot(r->slot)->folder);
    }
}
