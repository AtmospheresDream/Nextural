#include "nx_moving.h"
#include "nx_menu.h"
#include "mod_coop_rows.h"
#include <stdlib.h>
#include <string.h>
#include <limits.h>
#include <math.h>
#ifdef _WIN32
#include <windows.h>
#endif

typedef struct {
    char *s;
    size_t n, cap;
} script_part;
typedef struct {
    uint32_t words[7];
} game_string;
static nx_fn orig_episodes, orig_written, orig_loaded, orig_end, orig_choose, orig_before;
static int loading_slot = -1;
static int selected_load;
static nx_mod_id load_mod;
static nx_mod_name load_campaign;
static int registering, registered, first_menu;
enum { NX_LISTED_SLOTS = 9, NX_SLOT_TITLE = 13 };

static int append(script_part *p, const char *s, size_t n)
{
    size_t need = p->n + n + 1;
    if (need > 1048577)
        return 0;
    if (need > p->cap) {
        size_t cap = need * 2;
        char *mem = realloc(p->s, cap);
        if (!mem)
            return 0;
        p->s = mem;
        p->cap = cap;
    }
    if (n)
        memcpy(p->s + p->n, s, n);
    p->n += n;
    p->s[p->n] = 0;
    return 1;
}

static int register_mod(nx_registry *registry, nx_mod_manifest *m, script_part parts[3])
{
    nx_campaign_def *cs = calloc(m->campaign_count, sizeof *cs);
    nx_episode_def *es = calloc(m->episode_count, sizeof *es);
    nx_map_def *ms = calloc(m->map_count, sizeof *ms);
    const size_t room = NX_EPISODE_MAPS_MAX + 1;
    const char **names = calloc(m->episode_count * room, sizeof *names);
    char(*resources)[2][48] = calloc(m->map_count, sizeof *resources);
    nx_campaign_mod def = {m->id, cs, m->campaign_count, es, m->episode_count, ms, m->map_count};
    nx_registry *local = nx_registry_new();
    char *raw = malloc(1048577);
    nx_content_script filtered = {0};
    size_t n, i, j, k, old[3] = {parts[0].n, parts[1].n, parts[2].n};
    int ok = 0;
    if (!cs || !es || !ms || !names || !resources || !raw || !local)
        goto done;
    for (i = 0; i < m->campaign_count; ++i) {
        cs[i] = (nx_campaign_def){m->campaigns[i].id, m->campaigns[i].title, m->campaigns[i].endless};
        for (j = 0; j < m->campaigns[i].episode_count; ++j)
            for (k = 0; k < m->episode_count; ++k)
                if (!strcmp(m->episodes[k].id, m->campaigns[i].episodes[j]))
                    es[k].campaign = cs[i].id;
    }
    for (i = 0; i < m->episode_count; ++i) {
        nx_mod_episode *e = &m->episodes[i];
        es[i].id = e->id;
        es[i].title = e->title;
        es[i].map_count = e->map_count;
        es[i].maps = names + i * room;
        if (e->map_count > room)
            goto done;
        for (j = 0; j < e->map_count; ++j)
            names[i * room + j] = e->maps[j];
    }
    for (i = 0; i < m->map_count; ++i) {
        nx_mod_map *v = &m->maps[i];
        ms[i].id = v->id;
        snprintf(resources[i][0], 48, "%s%s", v->custom_bgm ? "@music/" : "", v->bgm);
        snprintf(resources[i][1], 48, "%s%s", v->custom_sky ? "@sky/" : "", v->sky);
        ms[i].bgm = v->bgm[0] ? resources[i][0] : NULL;
        ms[i].sky = v->sky[0] ? resources[i][1] : NULL;
        ms[i].plane = v->plane;
        ms[i].has_sun = v->has_sun;
        memcpy(ms[i].sun, v->sun, sizeof v->sun);
    }
    if (!nx_registry_add(local, &def) || !nx_registry_script(local, raw, 1048577, &n) ||
        nx_content_filter(raw, n, m->id, &filtered, NULL, NULL) || filtered.len != n)
        goto done;
    for (i = 0; i < n; i += j) {
        const char *s = (char *)filtered.data + i;
        const char *end = memchr(s, '\n', n - i);
        if (!end)
            goto done;
        j = (size_t)(end - s) + 1;
        if (!append(&parts[!strncmp(s, "ADDCUSTOMEP ", 12) ? 0
                           : !strncmp(s, "ADDMAP ", 7)     ? 1
                                                           : 2],
                    s, j))
            goto done;
    }
    ok = nx_registry_add(registry, &def);
done:
    if (!ok)
        for (i = 0; i < 3; ++i)
            parts[i].n = old[i];
    nx_content_script_free(&filtered);
    nx_registry_free(local);
    free(raw);
    free(resources);
    free(names);
    free(ms);
    free(es);
    free(cs);
    return ok;
}

void nx_campaign_script(void)
{
    script_part p[3] = {{0}};
    size_t i;
    nx_registry *registry = nx_registry_new();
    for (i = 0; i < nx.set.enabled_count; ++i) {
        nx_mod_record *m = nx_slot((int)i);
        if (m->enabled && m->manifest.campaign_count &&
            (!registry || !register_mod(registry, &m->manifest, p)))
            nx_stop_mod(m, "campaign registration failed");
    }
    if (!append(&p[0], p[1].s, p[1].n) || !append(&p[0], p[2].s, p[2].n)) {
        free(p[0].s);
        p[0] = (script_part){0};
        nx_registry_free(registry);
        registry = NULL;
        for (i = 0; i < nx.set.enabled_count; ++i)
            if (nx_slot((int)i)->manifest.campaign_count)
                nx_stop_mod(nx_slot((int)i), "cannot assemble campaign scripts");
    }
    nx_write_lock();
    nx_registry_free(nx.registry);
    free(nx.episodes);
    nx.episodes = p[0].s;
    nx.episode_bytes = p[0].n;
    nx.registry = registry;
    nx_write_unlock();
    free(p[1].s);
    free(p[2].s);
}

nx_save_context nx_save_current(void)
{
    if (nx_main_thread() && selected_load)
        return (nx_save_context){load_mod, load_campaign};
    return (nx_save_context){nx_registry_active_mod(nx.registry),
                             nx_registry_active_campaign(nx.registry)};
}

static void finish_selection(void)
{
    if (!selected_load)
        return;
    nx_write_lock();
    selected_load = 0;
    nx_write_unlock();
}

static void replace_string(void *object, const char *text)
{
    uint32_t args[7];
    if (!nx_gstr_make(args, text, (uint32_t)strlen(text))) {
        nx_gstr_free(object);
        memcpy(object, args, sizeof args);
    }
}

static size_t save_head(const char *path, char head[257], char **note)
{
    size_t n = nx_file_head(path, head, 256);
    head[n] = 0;
    if ((*note = strstr(head, "<desc>")) != NULL) {
        **note = 0;
        *note += 6;
    }
    return n;
}

void nx_menu_describe(nx_save_context c, nx_menu_slot *slot)
{
    char source[40], path[241], head[257], *note, *skill;
    snprintf(source, sizeof source, "save/slot%d.sav", slot->number);
    slot->title[0] = slot->when[0] = slot->skill[0] = 0;
    if (nx_save_redirect(1, c, NX_SAVE_SLOT, source, path) != NX_SAVE_REDIRECTED || !save_head(path, head, &note))
        return;
    snprintf(slot->title, sizeof slot->title, "%.39s", head);
    if (!note)
        return;
    note += strspn(note, " ");
    snprintf(slot->when, sizeof slot->when, "%.16s", note);
    if ((skill = strstr(note, "Skill: ")) != NULL)
        snprintf(slot->skill, sizeof slot->skill, "%.23s", skill + 7);
}

static void list_saves(void)
{
    game_string *titles = (game_string *)(uintptr_t)nx_addr_of("save.titles");
    game_string *notes = (game_string *)(uintptr_t)nx_addr_of("save.notes");
    unsigned char *used = (unsigned char *)(uintptr_t)nx_addr_of("save.used");
    int *picture = (int *)(uintptr_t)nx_addr_of("save.picture");
    for (int slot = 0; titles && notes && used && slot < NX_LISTED_SLOTS; ++slot) {
        char path[241], head[257], *note = NULL;
        size_t n = nx_slot_path(slot, path) ? save_head(path, head, &note) : 0;
        replace_string(&titles[slot], n ? head : "empty");
        replace_string(&notes[slot], note ? note : "");
        used[slot] = n != 0;
    }
    if (picture)
        *picture = -1;
}

int nx_menu_load(nx_save_context c, int slot)
{
    int *pending = (int *)(uintptr_t)nx_addr_of("save.pending_slot");
    if (!pending || !c.mod || !c.campaign || !nx_hook_ok("save.before_load") ||
        !nx_hook_ok("save.loaded")) {
        nx_notice("Saves cannot be loaded from this page on this version of the game.");
        return 0;
    }
    nx_write_lock();
    strcpy(load_mod, c.mod);
    strcpy(load_campaign, c.campaign);
    selected_load = 1;
    nx_write_unlock();
    if (!nx_slot_allowed(slot)) {
        finish_selection();
        return 0;
    }
    *pending = slot;
    return 1;
}

void nx_campaign_map(const char *name)
{
    nx_save_context c;
    size_t i;
    char last[sizeof nx.set.active.last_campaign] = "";
    nx_write_lock();
    snprintf(nx.map, sizeof nx.map, "%s", name);
    nx_registry_map_load(nx.registry, name);
    nx.active_slot = -1;
    c = (nx_save_context){nx_registry_active_mod(nx.registry),
                          nx_registry_active_campaign(nx.registry)};
    for (i = 0; c.mod && i < nx.set.enabled_count; ++i)
        if (!strcmp(nx_slot((int)i)->folder, c.mod))
            nx.active_slot = (int)i;
    nx_write_unlock();
    list_saves();
    if (c.mod) {
        snprintf(last, sizeof last, "%s:%s", c.mod, c.campaign);
        if (strcmp(last, nx.set.active.last_campaign)) {
            strcpy(nx.set.active.last_campaign, last);
            if (!nx_active_save(&nx.set.active))
                nx_notice("Could not save last campaign");
        }
    }
}

static int carried;

static void end_level(const char *reason)
{
    if (!nx.ctx->in_level)
        return;
    nx_coop_rules(0);
    carried = !strcmp(reason, "exit") || !strcmp(reason, "death");
    nx_engine_tell(1);
    nx.ctx->in_level = 0;
    nx_event(NX_EV_MAP_END, reason, 0, 0);
    nx_run_leave(reason);
    nx_store_live(0);
    nx_engine_frame(nx.ctx, 0);
}

static int restoring = -1;
static int in_restore;

static void begin(nx_regs *r)
{
    char name[241] = "";
    int follows;
    (void)r;
    if (!nx_main_thread())
        return;
    follows = nx_session_followed() || nx_session_state() == NX_NET_JOINED;
    end_level("load");
    if (nx.replay) {
        nx.replay = 0;
        if (nx.host && nx_scripts_again())
            nx_log("test run: restart needed");
    }
    nx_engine_map_reset();
    nx_rows_begin();
    nx_images_release();
    nx_room_reset();
    void *map = (void *)(uintptr_t)nx_addr_of("map.name");
    nx_gstr_read(map, name, sizeof name);
    if (nx_floor_enter(name, sizeof name))
        replace_string(map, name);
    const char *before = nx_registry_active_campaign(nx.registry);
    nx_campaign_map(name);
#ifdef _WIN32
    nx_pages_begin(name);
#endif
    if (nx_registry_active_campaign(nx.registry) != before && restoring < 0 && !follows)
        nx_store_new_run(nx.active_slot);
    nx_gamedata_map();
    nx_scripts_scope();
    nx_run_prepare();
}

void nx_title_fit(const char *title, const int32_t screen[2], char out[49])
{
    int room = (int)(nx_screen_width(screen) * 86 / 32) - 527 - 32, used = 0;
    size_t n, keep = 0;
    for (n = 0; title[n] && used <= room; ++n) {
        used += (int)nx_glyph_advance(title[n] >= 'a' && title[n] <= 'z' ? title[n] - 32 : title[n]);
        if (used + 3 * 33 <= room)
            keep = n + 1;
    }
    if (used <= room)
        keep = n;
    while (used > room && keep && title[keep - 1] == ' ')
        --keep;
    snprintf(out, 49, "%.*s%s", (int)keep, title, used > room ? "..." : "");
}

int nx_campaign_title(char out[64])
{
    const nx_mod_record *m = nx_slot(nx.active_slot);
    const char *title = strstr(nx_registry_listed(nx.registry, nx.map), "__");
    uint32_t seed, number;
    if (!m || !title)
        return 0;
    title += 2;
    for (size_t i = 0; i < m->manifest.map_count; ++i)
        if (!strcmp(title, m->manifest.maps[i].id) && m->manifest.maps[i].title[0]) {
            title = m->manifest.maps[i].title;
            break;
        }
    if (nx_registry_floor(nx.registry, nx.map, &seed, &number) && number)
        snprintf(out, 64, "%s %u", title, (unsigned)number);
    else
        snprintf(out, 64, "%s", title);
    return 1;
}

static void set_title(size_t longest)
{
    void *object = (void *)(uintptr_t)nx_addr_of("map.title");
    const int32_t *screen = (const int32_t *)(uintptr_t)nx_addr_of("ui.screen");
    char text[49], title[64];
    if (!object || !screen || screen[0] <= 0 || screen[1] <= 0 || !nx_campaign_title(title))
        return;
    nx_title_fit(title, screen, text);
    if (strlen(text) > longest) {
        size_t keep = longest - 3;
        while (keep && title[keep - 1] == ' ')
            --keep;
        snprintf(text, sizeof text, "%.*s...", (int)keep, title);
    }
    replace_string(object, text);
}

int nx_title_scene(const char *map)
{
    return !strncmp(map, "menu", 4) && map[4] >= '0' && map[4] <= '9' && !map[5];
}

int nx_level_runs(void)
{
    char map[sizeof nx.map];
    const void *name = (const void *)(uintptr_t)nx_addr_of("map.name");
    return nx.ctx->in_level || (name && nx_gstr_read(name, map, sizeof map) > 0 && !nx_title_scene(map));
}

static void loaded_map(void)
{
    orig_end();
    if (nx_main_thread()) {
        ++nx.map_generation;
        nx_log("map.load_end map=%s", nx.map);
        if (nx_title_scene(nx.map)) {
            carried = 0;
            nx_run_leave("title");
            return;
        }
        set_title(SIZE_MAX);
        nx_engine_frame(nx.ctx, 1);
        nx.ctx->in_level = 1;
        nx_rows_loaded(restoring);
        nx_light_load();
        nx_session_map(!carried && restoring < 0);
        carried = 0;
        int from_save = restoring >= 0;
        if (from_save)
            nx_slot_stores(restoring);
        restoring = -1;
        nx_floor_say();
        nx_scripts_keep();
        nx_run_start(in_restore);
        nx_event(NX_EV_MAP_START, nx.map, 0, from_save);
        nx_run_started();
        nx_scripts_report();
    }
}

int nx_campaign_branch(int mod, const char *name)
{
    nx_mod_record *m = nx_slot(mod);
    return m && m->enabled &&
           nx_registry_set_next(nx.registry, m->folder, name,
                                orig_choose && nx_hook_ok("map.name") && nx_hook_ok("game.state"));
}

static void go_on(const char *next)
{
    char chosen[sizeof nx.map];
    uint32_t args[7];
    void *map = (void *)(uintptr_t)nx_addr_of("map.name");
    int *state = (int *)(uintptr_t)nx_addr_of("game.state");
    if (!next && state && (*state == -3 || *state == -2))
        return;
    end_level("exit");
    orig_choose();
    if (!map || !state || (*state != -3 && *state != -25))
        return;
    if (!next)
        next = nx_registry_next(nx.registry);
    if (next && !nx_gstr_make(args, next, (uint32_t)strlen(next))) {
        nx_gstr_free(map);
        memcpy(map, args, sizeof args);
        *state = !strcmp(next, "ending") ? -25 : -3;
    }
    if (nx_gstr_read(map, chosen, sizeof chosen) >= 0) {
        nx_log("map.choose_next map=%s state=%d", chosen, *state);
        carried = *state == -3;
        nx_session_next(chosen);
    }
}

void nx_campaign_next(const char *map)
{
    int *open = (int *)(uintptr_t)nx_addr_of("menu.open"), *page = (int *)(uintptr_t)nx_addr_of("menu.page");
    if (open && page)
        *open = *page = 0;
    go_on(map);
}

static void choose_next(void)
{
    if (!nx_main_thread())
        orig_choose();
    else if (nx_coop_goes_on())
        go_on(NULL);
}

static void observe_state(nx_ctx *ctx, int tick)
{
    const int *state = (const int *)(uintptr_t)nx_addr_of("game.state");
    (void)ctx;
    if (tick || !nx.ctx->in_level || !state)
        return;
    switch (*state) {
    case -5:
        end_level("exit");
        break;
    case -8:
        end_level("death");
        break;
    case -10:
        end_level("quit");
        nx_session_quit();
        break;
    case -6:
        end_level("other");
        break;
    default:
        break;
    }
}

void nx_campaign_script_opened(void)
{
    if (nx_main_thread() && registering)
        registered = 1;
}

static void register_episodes(const char *source)
{
    uint32_t args[7];
    if (registered || !nx.episode_bytes)
        return;
    nx_log("campaign registration via %s: %s (%lu bytes)", source, NX_EPISODE_FILE,
           (unsigned long)nx.episode_bytes);
    if (nx_gstr_make(args, NX_EPISODE_FILE, sizeof NX_EPISODE_FILE - 1))
        return;
    registering = 1;
    if (nx_game_call("script.run_text", args, 7, NULL)) {
        nx_gstr_free(args);
        nx_log("campaign registration: script.run_text unavailable");
    } else if (!registered)
        nx_log("campaign registration: script.run_text did not read %s", NX_EPISODE_FILE);
    registering = 0;
}

static void episodes(void)
{
    orig_episodes();
    if (nx_main_thread()) {
        register_episodes("script.custom_episodes_loaded");
        nx_conflicts_archives_ready();
    }
}

void nx_campaign_menu_ready(void)
{
    if (first_menu || nx.ctx->mode != NX_MODE_MODDED)
        return;
    first_menu = 1;
    register_episodes("first main menu");
    nx_conflicts_archives_ready();
}

static int slot_file(const char *path, const char *extension)
{
    char key[241], *end;
    unsigned long v;
    if (nx_vfs_path_normalize(path, strlen(path), 0, key) || strncmp(key, "save/slot", 9) || key[9] < '0' ||
        key[9] > '9')
        return -1;
    v = strtoul(key + 9, &end, 10);
    return v <= INT_MAX && !strcmp(end, extension) ? (int)v : -1;
}

static int slot_number(game_string *str)
{
    char path[241];
    return nx_gstr_read(str, path, sizeof path) < 0 ? -1 : slot_file(path, ".sav");
}

static int can_write(const char *path)
{
    int missing = nx_file_missing(path), ok = nx_file_write(path, "", 0, 1) && nx_save_reachable(path);
    if (missing)
        nx_file_io.remove_file(NULL, path);
    return ok;
}

static int refused_slot = -1, refused_unread;

static void refuse_save(int slot)
{
    const char *line = nx_author() ? "Not saved: this is a test of your map"
                                   : "Not saved: the save folder is read-only";
    uint32_t args[7];
    nx_notice(nx_author() ? "Not saved: a test run writes no saves."
                          : "Not saved: the game cannot write to its save folder. "
                            "Allow writing in the game folder, then save again.");
    refused_slot = slot;
    refused_unread = slot == 0;
    if (!nx_gstr_make(args, line, (uint32_t)strlen(line)) && nx_game_call("ui.message", args, 7, NULL))
        nx_gstr_free(args);
}

static int leads_away(const char *path)
{
    char plain[NX_VFS_PATH_MAX + 1], key[NX_VFS_PATH_MAX + 1];
    size_t n = strlen(path);
    if (n > NX_VFS_PATH_MAX)
        return 1;
    for (size_t i = 0; i < n; ++i)
        plain[i] = (char)((unsigned char)path[i] > 0x7f ? '_' : path[i]);
    return nx_vfs_path_normalize(plain, n, 0, key) || !strncmp(key, "mods/", 5) || !strncmp(key, "modsaves/", 9) ||
           !strncmp(key, "online/", 7);
}

const char *nx_refused_file(const char *path, int writing)
{
    static int told;
    if (path && leads_away(path)) {
        if (told < 20 && ++told)
            nx_log("%.200s: not opened, the name leads out of the folders of the game", path);
        return NULL;
    }
    if (!path || refused_slot < 0)
        return path;
    if (writing)
        return slot_file(path, ".png") == refused_slot ? "NUL" : path;
    if (!nx_main_thread() || !refused_unread)
        return path;
    refused_unread = 0;
    return slot_file(path, ".sav") ? path : NULL;
}

static void write_save(game_string str)
{
    nx_engine_scenery_rest(1);
    nx_engine_beasts_rest(1);
    nx_coop_people_out();
    ((void (*)(game_string))orig_written)(str);
    nx_engine_beasts_rest(0);
    nx_engine_scenery_rest(0);
    nx_coop_rules(1);
}

static void written(game_string str)
{
    int slot = slot_number(&str), tainted = nx.ctx->tainted;
    char path[241], temporary[241] = "tempsave.sav";
    if (nx_author()) {
        if (nx_main_thread())
            refuse_save(slot);
        nx_gstr_free(&str);
        return;
    }
    int temp = tainted && nx_save_redirect(1, nx_save_current(), NX_SAVE_TEMP, "tempsave.sav", temporary) ==
                              NX_SAVE_REDIRECTED;
    if (nx_main_thread()) {
        int blocked;
        refused_slot = -1;
        if (!strncmp(nx.notice, "Not saved", 9))
            nx.notice[0] = 0;
        if (tainted)
            blocked = (slot >= 0 && nx_slot_path(slot, path) && !can_write(path)) ||
                      (temp && (!nx_file_write(temporary, "", 0, 1) || !nx_save_reachable(temporary)));
        else
            blocked = (nx_gstr_read(&str, path, sizeof path) > 0 && !nx_loose_writable(path)) ||
                      !nx_loose_writable(temporary);
        if (blocked) {
            refuse_save(slot);
            nx_gstr_free(&str);
            return;
        }
    }
    if (!tainted) {
        write_save(str);
        return;
    }
    uint64_t before = slot >= 0 && nx_slot_path(slot, path) ? nx_file_stamp(path) : 0;
    set_title(NX_SLOT_TITLE);
    write_save(str);
    set_title(SIZE_MAX);
    if (temp)
        nx_file_io.remove_file(NULL, temporary);
    uint64_t after = slot >= 0 && nx_slot_path(slot, path) ? nx_file_stamp(path) : 0;
    if (after && after != before)
        nx_slot_written(slot);
}

static void loaded(game_string str)
{
    int slot = loading_slot >= 0 ? loading_slot : slot_number(&str);
    unsigned gen = nx.map_generation;
    int *state = (int *)(uintptr_t)nx_addr_of("game.state");
    restoring = slot;
    ++in_restore;
    ((void (*)(game_string))orig_loaded)(str);
    --in_restore;
    if (gen != nx.map_generation) {
        nx_coop_clean_map();
        set_title(SIZE_MAX);
        if (restoring >= 0)
            nx_slot_stores(slot);
        if (slot >= 0)
            nx_event(NX_EV_LOAD, NULL, slot, 0);
        if (slot >= 0 && state && !nx_slot_floor(slot)) {
            nx_log("slot %d: %s is not the floor that was saved, so it starts again", slot, nx.map);
            nx_floor_changed();
            *state = -3;
        }
    }
    restoring = -1;
    finish_selection();
}

static void before_load(void)
{
    int *slot = (int *)(uintptr_t)nx_addr_of("save.pending_slot");
    if (slot && *slot >= 0) {
        if (!nx_slot_allowed(*slot))
            *slot = -1;
        else {
            loading_slot = *slot;
            end_level("load");
        }
    }
    orig_before();
    loading_slot = -1;
    finish_selection();
}

#ifdef _WIN32
static nx_fn orig_save_open;
static void *save_open(const char *path, const char *mode, int share)
{
    const char *target = nx_refused_file(path, mode && (*mode == 'w' || *mode == 'a'));
    void *file = target ? nx_save_open(orig_save_open, target, mode, share) : NULL;
    nx_trace_loose_open(path, mode, file != NULL);
    return file;
}
#endif

enum { MAP_FAULTS_MAX = 100 };
uint64_t nx_map_check_us = 1000000;

typedef struct {
    const nx_mod_record *mod;
    uint64_t end;
    unsigned faults;
    int late;
} map_look;

static int has_file(void *ctx, const char *path)
{
    map_look *look = ctx;
    look->late |= nx_luau_clock_us() >= look->end;
    return look->late || look->faults >= MAP_FAULTS_MAX || nx_vfs_resolve(nx.index, path, strlen(path), -1) ||
           (nx_base_file(NULL, path) & NX_MOD_BASE_FILE);
}

static void map_fault(void *ctx, nx_mod_map_state state, const char *text)
{
    map_look *look = ctx;
    (void)state;
    nx_log("%s: %s", look->mod->folder, text);
    nx_warn(look->mod->slot, "%s", text);
    if (++look->faults == MAP_FAULTS_MAX)
        nx_log("%s: more faults of its maps are not listed here, nextural-check names all of them", look->mod->folder);
}

void nx_check_maps(void)
{
    map_look look = {NULL, nx_luau_clock_us() + nx_map_check_us, 0, 0};
    for (size_t i = 0; i < nx.set.enabled_count; ++i) {
        nx_mod_record *m = nx_slot((int)i);
        look.mod = m;
        look.faults = 0;
        for (size_t j = 0; m->enabled && j < m->manifest.map_count && look.faults < MAP_FAULTS_MAX; ++j) {
            const nx_mod_map *map = &m->manifest.maps[j];
            unsigned char *surf = NULL;
            size_t len = 0;
            uint32_t seed, number;
            char path[NX_VFS_PATH_MAX + 1], name[NX_NAMESPACE_MAX + 1];
            if (nx_namespace(m->folder, map->id, name) && nx_registry_floor(nx.registry, name, &seed, &number))
                continue;
            int n = snprintf(path, sizeof path, "custom/map_%s__%s/map.surf", m->folder, map->id);
            nx_asset_read(path, (size_t)n, &surf, &len);
            nx_mod_map_check(map, m->folder, surf, len, has_file, map_fault, &look);
            free(surf);
            if (look.late) {
                nx_log("%s: looking for missing files of maps takes long, so the rest is not looked for", m->folder);
                return;
            }
        }
    }
}

static const nx_hook_bind binds[] = {
#ifdef _WIN32
    {"save.path", NX_CONV_CDECL, NULL, (nx_fn)save_open, &orig_save_open},
#endif
    {"save.written", NX_CONV_CDECL, NULL, (nx_fn)written, &orig_written},
    {"save.loaded", NX_CONV_CDECL, NULL, (nx_fn)loaded, &orig_loaded},
    {"save.before_load", NX_CONV_STDCALL, NULL, before_load, &orig_before},
    {"map.choose_next", NX_CONV_STDCALL, NULL, choose_next, &orig_choose},
    {"script.custom_episodes_loaded", NX_CONV_STDCALL, NULL, episodes, &orig_episodes},
    {"map.load_begin", NX_CONV_NOTIFY, NULL, (nx_fn)begin, NULL},
    {"map.load_end", NX_CONV_STDCALL, NULL, loaded_map, &orig_end}};

enum { PROGRESS_ROWS = 25, PROGRESS_MAX = 65536 };

static void raise_to(int *value, int least)
{
    if (*value < least)
        *value = least;
}

static int numbers(const char *line, const char *word, int *out, int count)
{
    size_t n = strlen(word);
    if (strncmp(line, word, n))
        return 0;
    line += n;
    for (int i = 0; i < count; ++i) {
        char *end;
        unsigned long v = strtoul(line, &end, 10);
        if (*line != ' ' || end == line || v > 9999)
            return 0;
        out[i] = (int)v;
        line = end;
    }
    return 1;
}

static void restore_progress(void)
{
    int *reach = (int *)(uintptr_t)nx_addr_of("map.reach");
    int(*records)[4] = (int(*)[4])(uintptr_t)nx_addr_of("map.records");
    unsigned char *data = NULL;
    size_t len = 0;
    char path[241], line[64];
    if (!reach || !records ||
        nx_save_redirect(1, (nx_save_context){NULL, NULL}, NX_SAVE_PROGRESS, "globsave.save", path) !=
            NX_SAVE_REDIRECTED ||
        !nx_file_read(path, PROGRESS_MAX, &data, &len))
        return;
    for (size_t at = 0, n; at < len; at += n + 1) {
        int v[4];
        const unsigned char *end = memchr(data + at, '\n', len - at);
        n = end ? (size_t)(end - data) - at : len - at;
        snprintf(line, sizeof line, "%.*s", (int)(n < sizeof line ? n : sizeof line - 1), (const char *)data + at);
        if (numbers(line, "SETREACH", v, 1) && v[0] < PROGRESS_ROWS)
            raise_to(reach, v[0]);
        else if (numbers(line, "SETMAPSTAT", v, 4) && v[0] < PROGRESS_ROWS) {
            records[v[0]][0] = 1;
            for (int i = 1; i < 4; ++i)
                raise_to(&records[v[0]][i], v[i]);
        }
    }
    free(data);
}

static int init(nx_ctx *ctx)
{
    (void)ctx;
    registered = first_menu = 0;
    restore_progress();
    nx_campaign_script();
    return 0;
}

static void shutdown(nx_ctx *ctx)
{
    (void)ctx;
    nx_write_lock();
    free(nx.episodes);
    nx.episodes = NULL;
    nx.episode_bytes = 0;
    nx_registry_free(nx.registry);
    nx.registry = NULL;
    nx_write_unlock();
}

const nx_module nx_mod_campaign = {"campaign", binds,         NX_COUNT(binds),
                                   init,       observe_state, shutdown};
