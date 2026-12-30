#include "nx_state.h"
#include "engine_gamedata.h"
#include "mod_coop_rows.h"
#include "nx_sha256.h"
#include <stdlib.h>
#include <string.h>

enum { ASSETS = 6, SAVE_LIMIT = 128 << 20 };
static struct {
    uint8_t files[ASSETS][32], map[32];
    int reading, seen;
} selected;

static void add(nx_sha256_ctx *hash, const void *data, size_t len)
{
    uint32_t size = (uint32_t)len;
    nx_sha256_update(hash, &size, 4);
    if (len)
        nx_sha256_update(hash, data, len);
}

static uint32_t word(const uint8_t *data)
{
    uint32_t v;
    memcpy(&v, data, 4);
    return v;
}

static int geometry(nx_sha256_ctx *hash, const uint8_t *bytes, size_t size, int moving)
{
    uint32_t count = 1;
    if (moving) {
        if (size < 36 || (count = word(bytes + 32)) > (size - 36) / 32)
            return 0;
        add(hash, &count, 4);
        for (unsigned i = 0; i < count; ++i) {
            const uint8_t *name = bytes + 36 + i * 32, *end = memchr(name, 0, 32);
            if (!end)
                return 0;
            add(hash, name, (size_t)(end - name));
        }
        bytes += 36 + count * 32;
        size -= 36 + count * 32;
    }
    while (count--) {
        if (size < 80)
            return 0;
        uint32_t triangles = word(bytes), points = word(bytes + 4);
        if (80 + 12ull * triangles + 32ull * points > size)
            return 0;
        add(hash, bytes, 8);
        add(hash, bytes + 12, 24);
        add(hash, bytes + 80, 12 * triangles);
        bytes += 80 + 12 * triangles;
        for (unsigned i = 0; i < points; ++i)
            nx_sha256_update(hash, bytes + 32 * i, 12);
        bytes += 32 * points;
        size -= 80 + 12 * triangles + 32 * points;
    }
    return !size;
}

void nx_rows_begin(void)
{
    memset(&selected, 0, sizeof selected);
    memset(placements.lights, 0, sizeof placements.lights);
    selected.reading = 1;
}

void nx_rows_asset(const char *path, const void *bytes, size_t len)
{
    static const char *const files[] = {"map.mdx4", "moverdata.mdv4", "map.zone", "map.surf", "pathmover.pbin", "mover.script"};
    char key[NX_VFS_PATH_MAX + 1];
    if (!nx_main_thread() || !selected.reading || !path || !bytes ||
        nx_vfs_path_normalize(path, strlen(path), NX_VFS_FILE, key))
        return;
    const char *name = strrchr(key, '/');
    if (!name)
        return;
    ++name;
    for (unsigned i = 0; i < ASSETS; ++i) {
        if (strcmp(files[i], name))
            continue;
        nx_sha256_ctx hash;
        nx_sha256_init(&hash);
        if (len > SAVE_LIMIT || !nx_engine_gd_global((uint32_t)(uintptr_t)bytes, (uint32_t)len, 0) ||
            (i < 2 && !geometry(&hash, bytes, len, i != 0))) {
            placements.failed = 1;
            return;
        }
        if (i >= 2)
            add(&hash, bytes, len);
        nx_sha256_final(&hash, selected.files[i]);
        selected.seen |= 1 << i;
        return;
    }
}

static int map_digest(void)
{
    static const char *const rules[] = {
        "game.skill", "skill.state_ratio", "skill.max_creep", "skill.burn_damage", "skill.player_hurt",
        "skill.player_dmg", "skill.boss_health_ratio", "skill.boss_skill",
        "skill.run_and_gun", "skill.no_item_drop", "skill.auto_respawn"
    };
    nx_sha256_ctx hash;
    uint32_t seed = 0, floor = 0;
    if (placements.failed || (selected.seen & 5) != 5 || !placements.restore)
        return 0;
    nx_sha256_init(&hash);
    add(&hash, nx.map, strlen(nx.map));
    if (nx_registry_floor(nx.registry, nx.map, &seed, &floor)) {
        add(&hash, NX_VERSION, strlen(NX_VERSION));
        add(&hash, &seed, 4);
        add(&hash, &floor, 4);
    }
    add(&hash, selected.files, sizeof selected.files);
    for (unsigned i = 0; i < NX_COUNT(rules); ++i) {
        unsigned n = i < 8 ? 4 : 1;
        const void *p = nx_engine_gd_global(nx_addr_of(rules[i]), n, 0);
        if (!p)
            return 0;
        add(&hash, p, n);
    }
    nx_sha256_final(&hash, selected.map);
    return 1;
}

static int describe(const coop_row *rows, unsigned count, uint8_t digest[32])
{
    nx_sha256_ctx hash;
    nx_sha256_init(&hash);
    add(&hash, selected.map, 32);
    add(&hash, &count, 4);
    for (unsigned i = 0; i < count; ++i) {
        const coop_row *r = &rows[i];
        if (!r->seen || r->seen > 2 || (r->seen == 2 && r->roots) || !memchr(r->original, 0, 65) || !memchr(r->resolved, 0, 65) ||
            !memchr(r->name, 0, 65) || (r->ent.index && (r->roots != 1 || !*r->name)))
            return 0;
        add(&hash, &r->seen, 1);
        add(&hash, r->original, strlen(r->original));
        add(&hash, r->resolved, strlen(r->resolved));
        add(&hash, &r->skill, 4);
        add(&hash, &r->roots, 2);
        add(&hash, r->name, strlen(r->name));
    }
    nx_sha256_final(&hash, digest);
    return 1;
}

typedef struct {
    uint8_t magic[8], binding[32], proof[32], checksum[32];
    uint32_t count, charges[COOP_CHARGES];
    uint8_t gone[COOP_BITS];
    coop_row rows[];
} companion;

static int bind_save(int slot, char path[241], uint8_t result[32])
{
    nx_save_context ctx = nx_save_current();
    unsigned char *save;
    size_t n;
    if (!nx_slot_path(slot, path) || strlen(path) > 231 || !strrchr(path, '.') ||
        !nx_file_read(path, SAVE_LIMIT, &save, &n))
        return 0;
    nx_sha256_ctx hash;
    nx_sha256_init(&hash);
    add(&hash, &nx.ctx->build, sizeof nx.ctx->build);
    add(&hash, ctx.mod, ctx.mod ? strlen(ctx.mod) : 0);
    add(&hash, ctx.campaign, ctx.campaign ? strlen(ctx.campaign) : 0);
    add(&hash, selected.map, 32);
    add(&hash, save, n);
    free(save);
    nx_sha256_final(&hash, result);
    strcpy(strrchr(path, '.'), ".rows");
    return n != 0;
}

static void checksum(const companion *c, size_t len, uint8_t sum[32])
{
    nx_sha256_ctx hash;
    nx_sha256_init(&hash);
    add(&hash, c, offsetof(companion, checksum));
    add(&hash, &c->count, len - offsetof(companion, count));
    nx_sha256_final(&hash, sum);
}

void nx_rows_written(int slot)
{
    char path[241];
    size_t n = sizeof(companion) + placements.count * sizeof(coop_row);
    if (!placements.valid)
        return;
    int lights = memcmp(placements.lights, (uint8_t[128][6]){{0}}, sizeof placements.lights) != 0;
    if (lights)
        n += sizeof placements.lights;
    companion *c = calloc(1, n);
    if (!c || !bind_save(slot, path, c->binding)) {
        free(c);
        return;
    }
    memcpy(c->magic, "NXROWS\1", 8);
    memcpy(c->proof, placements.digest, 32);
    c->count = placements.count;
    memcpy(c->charges, placements.charges, sizeof c->charges);
    memcpy(c->gone, placements.gone, COOP_BITS);
    for (unsigned i = 0; i < c->count; ++i) {
        coop_row *r = &c->rows[i];
        nx_actor a;
        *r = placements.at[i];
        if (!coop_actor_at(i, &a)) {
            if (r->ent.gen)
                r->removed = 1;
            r->ent.index = 0;
        }
        r->ent.gen = 0;
    }
    if (lights) {
        c->magic[6] = 2;
        memcpy(c->rows + c->count, placements.lights, sizeof placements.lights);
    }
    checksum(c, n, c->checksum);
    if (!nx_file_publish(path, c, n))
        nx_log("co-op: could not write the rows for slot %d", slot);
    free(c);
}

static int restore(int slot)
{
    char path[241];
    uint8_t binding[32], sum[32], *bytes;
    size_t n;
    if (!bind_save(slot, path, binding) ||
        !nx_file_read(path, sizeof(companion) + COOP_ROWS * sizeof(coop_row) + sizeof placements.lights, &bytes, &n))
        return 0;
    const companion *c = (const companion *)bytes;
    int ok = 0;
    int lights = n >= sizeof *c && !memcmp(c->magic, "NXROWS\2", 8);
    if (n < sizeof *c || (!lights && memcmp(c->magic, "NXROWS\1", 8)) || memcmp(c->binding, binding, 32) ||
        c->count > COOP_ROWS || n != sizeof *c + c->count * sizeof(coop_row) + (lights ? sizeof placements.lights : 0))
        goto done;
    if (c->gone[COOP_BITS - 1] & 128)
        goto done;
    checksum(c, n, sum);
    if (memcmp(sum, c->checksum, 32) || !describe(c->rows, c->count, sum) || memcmp(sum, c->proof, 32))
        goto done;
    for (unsigned i = 0; i < c->count; ++i)
        if (c->rows[i].ent.gen || c->rows[i].ent.index > INT32_MAX || c->rows[i].kind >= PROP_COUNT ||
            c->rows[i].granted > 1 || c->rows[i].removed > 1 || (c->rows[i].removed && c->rows[i].ent.index))
            goto done;
    for (unsigned i = 0; i < COOP_CHARGES; ++i) {
        if (c->charges[i] > INT32_MAX)
            goto done;
        for (unsigned j = 0; c->charges[i] && j < i; ++j)
            if (c->charges[j] == c->charges[i])
                goto done;
    }
    placements.count = (uint16_t)c->count;
    memcpy(placements.charges, c->charges, sizeof c->charges);
    memcpy(placements.at, c->rows, c->count * sizeof(coop_row));
    memcpy(placements.digest, c->proof, 32);
    memcpy(placements.gone, c->gone, COOP_BITS);
    ok = placements.restore();
    if (ok && lights)
        memcpy(placements.lights, c->rows + c->count, sizeof placements.lights);
    if (!ok)
        placements.count = 0;
done:
    free(bytes);
    return ok;
}

void nx_rows_loaded(int slot)
{
    selected.reading = 0;
    int ok = map_digest();
    if (slot >= 0)
        ok = ok && restore(slot);
    else
        ok = ok && placements.count && (!placements.finish || placements.finish()) &&
             describe(placements.at, placements.count, placements.digest);
    placements.valid = (uint8_t)ok;
    placements.restored = slot >= 0;
    if (!ok && slot >= 0)
        nx_log("co-op: slot %d has no matching rows. Start a fresh map to share placements.", slot);
}
