#include "nx_state.h"
#include "mod_coop_rows.h"
#include "nx_moving.h"
#include <stdio.h>
#include <math.h>
#include <stdlib.h>

nx_sources nx_lamps;

static int shared_body(const nx_emitter *e)
{
    if (!e->linked || e->base.row >= placements.count)
        return 0;
    const coop_row *r = &placements.at[e->base.row];
    if (r->removed || r->roots != 1 || r->ent.index != e->ent.index || r->ent.gen != e->ent.gen)
        return 0;
    switch (r->kind) {
    case PROP_CRATE:
    case PROP_OIL:
    case PROP_BAG:
    case PROP_BARREL:
    case PROP_FIRE:
    case PROP_TRASH:
    case PROP_ICE:
    case PROP_CHAIR:
    case PROP_BASKET:
    case PROP_FOOTBALL:
    case PROP_BEACH:
        return 1;
    default:
        return 0;
    }
}

static size_t light_page(uint8_t *b, unsigned step)
{
    if (!nx_lamps.n || nx_lamps.generation != nx.map_generation || !placements.valid)
        return 0;
    size_t used = 1;
    b[0] = 0;
    for (size_t k = 0; k < nx_lamps.n && b[0] < 24; k++) {
        size_t i = nx_lamps.cursor++ % nx_lamps.n;
        nx_emitter *e = &nx_lamps.sources[i];
        if (e->base.flags & 64)
            continue;
        nx_actor a;
        float q[4];
        int pose = shared_body(e) && nx_engine_actor(e->ent, &a) && nx_engine_glow(e->ent, NULL, q, 0, 0);
        if (!pose && !placements.lights[i][0] && step % 60)
            continue;
        b[used++] = (uint8_t)i;
        b[used++] = (uint8_t)lroundf(e->level * 100);
        for (int j = 0; j < 3; ++j)
            b[used++] = (uint8_t)lroundf(e->rgb[j] * 255);
        b[used++] = (uint8_t)lroundf(e->flicker * 100);
        b[used++] = (uint8_t)pose;
        if (pose) {
            memcpy(b + used, a.pos, 12);
            memcpy(b + used + 12, q, 16);
            used += 28;
        }
        ++b[0];
    }
    return b[0] ? used : 0;
}

static void apply_light(nx_emitter *e, const uint8_t *v)
{
    e->level = (float)v[1] * 0.01f;
    e->flicker = (float)v[5] * 0.01f;
    for (int j = 0; j < 3; ++j)
        e->rgb[j] = (float)v[j + 2] / 255;
}

static void read_lights(const uint8_t *b, uint32_t step)
{
    if (nx_lamps.generation != nx.map_generation || !placements.valid ||
        (nx_lamps.heard && (int32_t)(step - nx_lamps.heard) <= 0))
        return;
    nx_lamps.heard = step;
    int count = *b++;
    while (count--) {
        size_t i = b[0];
        if (i < nx_lamps.n) {
            nx_emitter *e = &nx_lamps.sources[i];
            uint8_t *v = placements.lights[i];
            v[0] = 1;
            memcpy(v + 1, b + 1, sizeof placements.lights[i] - 1);
            apply_light(e, v);
            nx_actor a;
            if (b[6] && shared_body(e) && nx_engine_actor(e->ent, &a)) {
                float q[4];
                memcpy(a.pos, b + 7, 12);
                memcpy(q, b + 19, 16);
                if (nx_engine_actor_set(&a, NX_ACTOR_POS)) {
                    memcpy(e->last, a.pos, 12);
                    nx_engine_glow(e->ent, NULL, q, 1, 0);
                }
            }
        }
        b += b[6] ? 35 : 7;
    }
}

static void flash(nx_game_ent ent, const char *kind)
{
    if (!kind || nx_lamps.generation != nx.map_generation || kind[0] != 'x')
        return;
    nx_emitter fx = {0};
    fx.ent = ent;
    fx.linked = 1;
    fx.base.flags = 1;
    fx.level = fx.base.power = 1;
    fx.base.light.reach = 320;
    if (!strcmp(kind, "xRocket") || !strcmp(kind, "xBruteRocket") || !strcmp(kind, "xGrenadeRocket") ||
        !strcmp(kind, "xFlameBomb") || !strcmp(kind, "xFireBull") || !strcmp(kind, "xFlameBull") ||
        !strcmp(kind, "xFire") || !strcmp(kind, "xFlameArea") || !strcmp(kind, "xFlameFx") ||
        !strcmp(kind, "xExploHelper")) {
        fx.rgb[0] = 1;
        fx.rgb[1] = 0.33f;
        fx.rgb[2] = 0.06f;
        if (!strcmp(kind, "xFlameFx"))
            fx.base.light.reach = 150;
        if (!strcmp(kind, "xExploHelper"))
            fx.base.light.reach = 520;
    } else if (!strcmp(kind, "xPurpBall") || !strcmp(kind, "xPlasmBull") || !strcmp(kind, "xOrbBull") ||
               !strcmp(kind, "xBlastBull")) {
        fx.rgb[0] = 0.39f;
        fx.rgb[1] = 0.4f;
        fx.rgb[2] = 1;
    } else {
        return;
    }
    nx_lamps.shots[nx_lamps.next] = fx;
    nx_lamps.next = (nx_lamps.next + 1) % NX_COUNT(nx_lamps.shots);
    if (nx_lamps.live < NX_COUNT(nx_lamps.shots))
        ++nx_lamps.live;
}

void nx_light_load(void)
{
    nx_light_added = NULL;
    memset(&nx_lamps, 0, sizeof nx_lamps);
    nx_lamps.generation = nx.map_generation;
    placements.light_page = light_page;
    placements.read_lights = read_lights;
    char path[280];
    int n = snprintf(path, sizeof path, "custom/map_%s/map.zone", nx.map);
    unsigned char *data;
    size_t len;
    if (n <= 0 || (size_t)n >= sizeof path || !nx_asset_read(path, (size_t)n, &data, &len))
        return;
    nx_fixture entries[NX_SOURCES];
    nx_light_added = flash;
    nx_lamps.n = nx_fixtures(data, len, entries, NX_SOURCES);
    free(data);
    for (size_t i = 0; i < nx_lamps.n; i++) {
        nx_emitter *e = &nx_lamps.sources[i];
        e->base = entries[i];
        if ((e->base.flags & 3) && placements.valid && e->base.row < placements.count) {
            const coop_row *r = &placements.at[e->base.row];
            if (r->roots == 1 && !r->removed && r->ent.gen && !strcmp(r->original, e->base.kind)) {
                e->ent = r->ent;
                e->linked = 1;
                memcpy(e->last, r->start, sizeof e->last);
                nx_engine_glow(e->ent, NULL, NULL, 0, e->base.flags);
            }
        }
        e->level = 1;
        memcpy(e->rgb, e->base.light.colour, sizeof e->rgb);
        const uint8_t *v = placements.lights[i];
        if (placements.valid && placements.restored && v[0] == 1 && v[1] <= 100 && v[5] <= 100)
            apply_light(e, v);
    }
}

int nx_light_set(void *ctx, const char *name, int power, const int *rgb, int flicker)
{
    (void)ctx;
    if (nx_lamps.generation != nx.map_generation || !name || !*name || power < 0 || power > 100 || flicker < 0 ||
        flicker > 100)
        return 0;
    nx_emitter *target = NULL;
    for (size_t i = 0; i < nx_lamps.n; ++i) {
        nx_emitter *e = &nx_lamps.sources[i];
        if (strcmp(name, e->base.name))
            continue;
        if (target || (e->base.flags & 64))
            return 0;
        target = e;
    }
    if (!target)
        return 0;
    for (int j = 0; rgb && j < 3; ++j)
        if (rgb[j] < 0 || rgb[j] > 255)
            return 0;
    target->level = (float)power * 0.01f;
    target->flicker = (float)flicker * 0.01f;
    for (int j = 0; rgb && j < 3; ++j)
        target->rgb[j] = (float)rgb[j] / 255;
    uint8_t *v = placements.lights[target - nx_lamps.sources];
    v[0] = 1;
    v[1] = (uint8_t)power;
    for (int j = 0; j < 3; ++j)
        v[j + 2] = (uint8_t)lroundf(target->rgb[j] * 255);
    v[5] = (uint8_t)flicker;
    return 1;
}
