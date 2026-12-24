#include "mods_int.h"
#include <stdarg.h>
#include <string.h>

typedef struct {
    const nx_mod_map *map;
    const char *mod;
    nx_mod_has_fn has;
    nx_mod_map_fn tell;
    void *ctx;
} map_check;

static int find(const map_check *c, const char *const *patterns, const char *name)
{
    int found = 0;
    for (size_t i = 0; patterns[i]; ++i) {
        char path[NX_VFS_PATH_MAX + 1], *star;
        int n = snprintf(path, sizeof path, "%s", patterns[i]), here;
        star = strchr(path, '*');
        if (!star || (size_t)n + strlen(name) > sizeof path)
            continue;
        snprintf(star, sizeof path - (size_t)(star - path), "%s%s", name, strchr(patterns[i], '*') + 1);
        here = c->has(c->ctx, path);
        if (here > 0)
            return 1;
        if (here < 0)
            found = -1;
    }
    return found;
}

static void say(const map_check *c, nx_mod_map_state state, const char *format, ...)
{
    char text[320];
    va_list args;
    va_start(args, format);
    vsnprintf(text, sizeof text, format, args);
    va_end(args);
    c->tell(c->ctx, state, text);
}

static void game_name(const map_check *c, int found, const char *name, const char *missing)
{
    if (found < 0)
        say(c, NX_MOD_MAP_UNKNOWN, "%s", name);
    else if (!found)
        say(c, NX_MOD_MAP_FAULT, missing, c->map->id, name);
}

static int own(const map_check *c, const char *file)
{
    char name[NX_VFS_PATH_MAX + 1];
    snprintf(name, sizeof name, "%s__%s/%s", c->mod, c->map->id, file);
    return find(c, (const char *const[]){"custom/map_*", NULL}, name);
}

static void skin(void *opaque, const char *name)
{
    static const char *const folders[] = {"data/mapskin", "data/custom/mapskin", "custom", "custom/mapskin"};
    const map_check *c = opaque;
    char file[80], path[NX_VFS_PATH_MAX + 1];
    int found = 0;
    if (!*name || !strcmp(name, "none") || !strcmp(name, "sky") ||
        snprintf(file, sizeof file, "%s.png", name) >= (int)sizeof file || own(c, file) > 0)
        return;
    for (size_t i = 0; found <= 0 && i < sizeof folders / sizeof *folders; ++i) {
        int here;
        snprintf(path, sizeof path, "%s/%s", folders[i], file);
        here = c->has(c->ctx, path);
        found = here ? here : found;
    }
    game_name(c, found, name,
              "map %s: no picture %s.png for its walls, neither in the mod nor among those of the game");
}

void nx_mod_map_check(const nx_mod_map *map, const char *mod, const unsigned char *surf, size_t surf_len,
                      nx_mod_has_fn has, nx_mod_map_fn tell, void *ctx)
{
    map_check c = {map, mod, has, tell, ctx};
    int mesh = own(&c, "map.mdx4"), zone = own(&c, "map.zone"), look = own(&c, "map.surf");
    if (!mesh && !zone && !look) {
        say(&c, NX_MOD_MAP_EMPTY, "map %s cannot be played yet, %s holds no map", map->id, map->dir);
        return;
    }
    if (!mesh)
        say(&c, NX_MOD_MAP_FAULT, "map %s cannot be played, %s/map.mdx4 is missing", map->id, map->dir);
    if (!zone)
        say(&c, NX_MOD_MAP_FAULT, "map %s has no start, no things and no exit, %s/map.zone is missing", map->id, map->dir);
    if (!look)
        say(&c, NX_MOD_MAP_FAULT, "map %s has no pictures on its walls, %s/map.surf is missing", map->id, map->dir);
    if (*map->bgm && map->custom_bgm) {
        char name[80];
        snprintf(name, sizeof name, "%s__%s", mod, map->bgm);
        if (!find(&c, (const char *const[]){"custom/*.ogg", NULL}, name))
            say(&c, NX_MOD_MAP_FAULT, "map %s is silent, music/%s.ogg is missing", map->id, map->bgm);
    } else if (*map->bgm) {
        game_name(&c, find(&c, (const char *const[]){"data5/bgm/*.ogg", "data5/bgm/*.bgm", "custom/*.ogg",
                                                     NULL}, map->bgm),
                  map->bgm, "map %s is silent, the game has no music %s");
    }
    if (*map->sky && map->custom_sky) {
        char name[80];
        snprintf(name, sizeof name, "%s__%s", mod, map->sky);
        if (!find(&c, (const char *const[]){"custom/sky/*/sky_up.png", NULL}, name))
            say(&c, NX_MOD_MAP_FAULT, "map %s shows another sky, sky/%s/sky_up.png is missing", map->id, map->sky);
    } else if (*map->sky) {
        game_name(&c, find(&c, (const char *const[]){"data/sky/*/sky_up.png", "custom/sky/*/sky_up.png",
                                                     "custom/*/sky_up.png", NULL}, map->sky),
                  map->sky, "map %s shows another sky, the game has no sky %s");
    }
    nx_mod_skins(surf, surf_len, skin, &c);
}
