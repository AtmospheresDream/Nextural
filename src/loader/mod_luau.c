#define NX_LUAU_NET_NAMESPACED
#include "nx_state.h"
#include "nx_moving.h"
#include "mod_coop_view.h"
#include "mod_coop_state.h"
#include "../net/nx_net.h"
#include <limits.h>
#include <math.h>
#ifdef _WIN32
#include <windows.h>
#include <GL/gl.h>
#endif
#include <stdlib.h>
#include <string.h>

static nx_fn orig_draw;
typedef struct {
    uint32_t name;
    char path[241];
} texture;
typedef struct {
    texture *list;
    size_t count, bytes;
} texture_cache;
static texture_cache images[NX_MODS_DISCOVERY_MAX];

static int log_opened[NX_MODS_DISCOVERY_MAX];

static int map_info(void *ctx, nx_game_map_info *out)
{
    const nx_mod_record *m = nx_slot(nx.active_slot);
    (void)ctx;
    memset(out, 0, sizeof *out);
    if (!nx.map[0])
        return 0;
    out->name = nx.map;
    if (m && m->enabled) {
        const char *split = strstr(nx.map, "__"), *listed = strstr(nx_registry_listed(nx.registry, nx.map), "__");
        out->mod = m->folder;
        out->campaign = nx_registry_active_campaign(nx.registry);
        out->local_name = split ? split + 2 : nx.map;
        for (size_t i = 0; i < m->manifest.episode_count; ++i)
            for (size_t j = 0; j < m->manifest.episodes[i].map_count; ++j)
                if (listed && !strcmp(listed + 2, m->manifest.episodes[i].maps[j]))
                    out->episode = m->manifest.episodes[i].id;
    }
    return 1;
}

enum { LOG_DIRECT_LINES = 8 };

static char log_text[16384];
static size_t log_len;
static int log_mod, log_direct;

static void flush_log(void)
{
    char path[80];
    nx_mod_record *m = nx_slot(log_mod);
    size_t len = log_len;
    log_len = 0;
    if (!m || !len || nx.ctx->visiting)
        return;
    snprintf(path, sizeof path, "mods/%s/log.txt", m->folder);
    if (!log_opened[log_mod]) {
        if (!nx_file_io.remove_file(NULL, path))
            return;
        log_opened[log_mod] = 1;
    }
    nx_file_write(path, log_text, len, 1);
}

static void write_log(void *ctx, int mod, const char *line, size_t len)
{
    (void)ctx;
    if (mod != log_mod)
        log_direct = 0;
    if (mod != log_mod || len > sizeof log_text - log_len)
        flush_log();
    if (len > sizeof log_text)
        return;
    log_mod = mod;
    memcpy(log_text + log_len, line, len);
    log_len += len;
    if (log_direct < LOG_DIRECT_LINES) {
        log_direct++;
        flush_log();
    }
}

#ifdef _WIN32
static void(APIENTRY *end_image)(void);
static void(APIENTRY *remove_textures)(GLsizei, const GLuint *);
static int begin_image(uint32_t name)
{
    static void(APIENTRY * push)(GLbitfield);
    static void(APIENTRY * bind)(GLenum, GLuint);
    static void(APIENTRY * enable)(GLenum), (APIENTRY * disable)(GLenum);
    static void(APIENTRY * blend)(GLenum, GLenum);
    static void(APIENTRY * depth)(GLboolean);
    static void(APIENTRY * color)(GLfloat, GLfloat, GLfloat, GLfloat);
    if (!push) {
        HMODULE gl = GetModuleHandleW(L"opengl32.dll");
        if (!gl)
            return 0;
        push = (void(APIENTRY *)(GLbitfield))(nx_fn)GetProcAddress(gl, "glPushAttrib");
        bind = (void(APIENTRY *)(GLenum, GLuint))(nx_fn)GetProcAddress(gl, "glBindTexture");
        remove_textures = (void(APIENTRY *)(GLsizei, const GLuint *))(nx_fn)GetProcAddress(
            gl, "glDeleteTextures");
        end_image = (void(APIENTRY *)(void))(nx_fn)GetProcAddress(gl, "glPopAttrib");
        enable = (void(APIENTRY *)(GLenum))(nx_fn)GetProcAddress(gl, "glEnable");
        disable = (void(APIENTRY *)(GLenum))(nx_fn)GetProcAddress(gl, "glDisable");
        blend = (void(APIENTRY *)(GLenum, GLenum))(nx_fn)GetProcAddress(gl, "glBlendFunc");
        depth = (void(APIENTRY *)(GLboolean))(nx_fn)GetProcAddress(gl, "glDepthMask");
        color = (void(APIENTRY *)(GLfloat, GLfloat, GLfloat, GLfloat))(nx_fn)GetProcAddress(
            gl, "glColor4f");
    }
    if (!push || !bind || !remove_textures || !end_image || !enable || !disable || !blend || !depth || !color)
        return 0;
    push(GL_ENABLE_BIT | GL_CURRENT_BIT | GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
    enable(GL_TEXTURE_2D);
    enable(GL_BLEND);
    disable(GL_DEPTH_TEST);
    depth(GL_FALSE);
    blend(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
    color(1, 1, 1, 1);
    bind(GL_TEXTURE_2D, name);
    return 1;
}
#endif

void nx_images_release(void)
{
    for (size_t i = 0; i < NX_COUNT(images); ++i) {
        texture_cache *cache = &images[i];
#ifdef _WIN32
        for (size_t j = 0; j < cache->count; ++j)
            if (cache->list[j].name && remove_textures)
                remove_textures(1, &(GLuint){cache->list[j].name});
#endif
        cache->count = cache->bytes = 0;
    }
}

static uint32_t load_image(texture_cache *cache, int mod, const char *path)
{
    unsigned char *data;
    size_t len;
    uint32_t name = 0;
    if (!nx_mod_read(NULL, mod, path, NX_VFS_FILE_SIZE_MAX, &data, &len))
        return 0;
    uint64_t bytes = nx_content_picture(data, len);
    uint32_t upload[4] = {(uint32_t)len, (uint32_t)(uintptr_t)data, 1, 0};
    if (bytes && bytes <= 64u * 1024u * 1024u - cache->bytes &&
        nx_call_special("ui.texture_from_png", "ecx=len,pop=0", upload, 4, &name) && name)
        cache->bytes += (size_t)bytes;
    free(data);
    return name;
}

static void view_keep(void);

static int image(void *ctx, int mod, const char *path, float x, float y, float w, float h)
{
    const int32_t *screen = (const int32_t *)(uintptr_t)nx_addr_of("ui.screen");
    if (!screen || !nx_slot(mod))
        return 0;
    double width = nx_screen_width(screen);
    float quad[8] = {
        (float)(320 - width / 2 + width * x), 480 * y, (float)(width * w), 480 * h, 0, 0, 1, 1};
    for (int j = 0; j < 4; ++j)
        if (!isfinite(quad[j]) || (double)quad[j] < INT_MIN || (double)quad[j] > INT_MAX)
            return 0;
    texture_cache *cache = &images[mod];
    uint32_t args[8];
    size_t i;
    (void)ctx;
    if (width <= 0 || !nx_main_thread() || !nx_hook_ok("ui.bind_texture") || !nx_hook_ok("ui.draw_image"))
        return 0;
    for (i = 0; i < cache->count; ++i)
        if (!strcmp(cache->list[i].path, path))
            break;
    if (i == cache->count) {
        texture *list = i < 64 ? realloc(cache->list, (i + 1) * sizeof *list) : NULL;
        if (!list)
            return 0;
        cache->list = list;
        list[i].name = load_image(cache, mod, path);
        strcpy(list[i].path, path);
        ++cache->count;
        if (!list[i].name)
            nx_log("%s: ui.image cannot use %s", nx_slot(mod)->folder, path);
    }
    if (!cache->list[i].name)
        return 0;
    view_keep();
    memcpy(args, quad, sizeof quad);
#ifdef _WIN32
    if (!begin_image(cache->list[i].name))
        return 0;
#endif
    int drawn = nx_game_call("ui.draw_image", args, 8, NULL) == 0;
#ifdef _WIN32
    end_image();
#endif
    args[0] = UINT32_MAX;
    nx_call_special("ui.bind_texture", "eax=slot", args, 1, NULL);
    return drawn;
}

int nx_script_stopped(int slot)
{
    const nx_mod_record *m = nx_slot(slot);
    if (!m || !m->manifest.script[0])
        return 0;
    nx_luau_status s = nx_luau_mod_status(nx.host, (size_t)slot);
    return s == NX_LUAU_DISABLED || s == NX_LUAU_NOT_STARTED;
}

static unsigned char reported[NX_MODS_DISCOVERY_MAX], failed[NX_MODS_DISCOVERY_MAX];
static struct {
    unsigned char *data;
    size_t len;
} stores[NX_MODS_DISCOVERY_MAX];

void nx_scripts_status(void)
{
    flush_log();
    for (size_t i = 0; i < nx_luau_mod_count(nx.host); ++i) {
        nx_mod_record *m = nx_slot((int)i);
        const char *reason = nx_luau_mod_reason(nx.host, i);
        const char *where = nx_luau_mod_error(nx.host, i);
        char line[256];
        if (where && !failed[i]) {
            failed[i] = 1;
            nx_warn((int)i, "Script error in %s. Details: mods/%s/log.txt", where, m->folder);
            nx_log("%s: script error in %s, see mods/%s/log.txt", m->folder, where, m->folder);
        }
        if (reported[i] || !m->enabled || !nx_script_stopped((int)i))
            continue;
        nx_coop_set_down(NULL, (int)i, 0);
        reported[i] = 1;
        snprintf(line, sizeof line, "Script stopped: %.40s.%s Details: mods/%s/log.txt", reason,
                 !strcmp(reason, NX_LUAU_DAMAGED) ? " Install the mod again."
                 : !strcmp(reason, NX_LUAU_FAILED) ? " The mod may need a newer Nextural."
                                                   : "",
                 m->folder);
        nx_warn((int)i, "%s", line);
        nx_log("%s: script %s stopped: %s", m->folder, m->manifest.script, reason);
        if (m->manifest.script_required && !nx_author()) {
            char why[300];
            snprintf(why, sizeof why, "it cannot run without its script. %s", line);
            nx_stop_mod(m, why);
            continue;
        }
        if (!nx_author())
            nx.set_changed = 1;
        snprintf(line, sizeof line, "%.48s: script stopped (%.40s), the rest of the mod stays on",
                 m->manifest.title, reason);
        nx_notice(line);
    }
}

void nx_scripts_report(void)
{
    char line[NX_LUAU_UI_MESSAGE_MAX + 1];
    size_t n = 0;
    for (size_t i = 0; i < nx_luau_mod_count(nx.host); ++i) {
        const nx_mod_record *m = nx_slot((int)i);
        if (nx_script_stopped((int)i) &&
            (m->manifest.scope == NX_MOD_GLOBAL || nx.active_slot == (int)i) && !n++)
            snprintf(line, sizeof line, "%.48s: script stopped (%.40s)", m->manifest.title,
                     nx_luau_mod_reason(nx.host, i));
    }
    if (n > 1)
        snprintf(line, sizeof line, "%u scripts are stopped, see MODS", (unsigned)n);
    if (n && nx.api.ui_message)
        nx.api.ui_message(nx.api.ctx, line, strlen(line));
}

static int is_me(nx_game_ent ent)
{
    nx_game_ent me;
    return nx.api.player_get && nx.api.player_get(nx.api.ctx, &me) && me.index == ent.index && me.gen == ent.gen;
}

static int is_over(nx_game_ent ent)
{
    double hp;
    return is_me(ent) && nx.api.ent_hp && nx.api.ent_hp(nx.api.ctx, ent.index, &hp) && hp <= 0;
}

static int told_of(const nx_luau_event *ev, int host)
{
    if (is_over(ev->ent))
        return 0;
    int by_me = is_me(ev->ent2);
    int by_friend = nx_coop_person(ev->ent2.index, NULL);
    if (strcmp(ev->str, "script") &&
        ((by_friend && ev->num == 0) || ((by_me || by_friend) && nx_coop_person(ev->ent.index, NULL))))
        return 0;
    return host || by_me || is_me(ev->ent);
}

static int sink(void *user, const nx_luau_event *ev, double *amount)
{
    (void)user;
    if (nx_main_thread() && nx.host) {
        int authoritative = nx_session_state() != NX_LNET_JOINED;
        if ((ev->kind == NX_EV_DAMAGE && !told_of(ev, authoritative)) ||
            (ev->kind == NX_EV_SPAWN && nx_coop_making_body()))
            return 0;
        int decides = authoritative || (ev->kind == NX_EV_DAMAGE && is_me(ev->ent));
        double before = amount ? *amount : 0;
        int cancelled = nx_luau_dispatch(nx.host, ev, decides ? amount : NULL);
        if (decides && nx.api.mark_run && (cancelled || (amount && before != *amount)))
            nx.api.mark_run(NULL, NX_RUN_RULES);
        nx_scripts_status();
        return decides && cancelled;
    }
    return 0;
}

static unsigned held;

void nx_event(nx_luau_event_kind kind, const char *str, double num, int flag)
{
    nx_luau_event ev = {0};
    ev.kind = kind;
    ev.str = str;
    ev.num = num;
    ev.flag = flag;
    if (kind == NX_EV_MAP_START)
        held = 0;
    if (kind == NX_EV_NET_SESSION_START || kind == NX_EV_NET_SESSION_END)
        nx_coop_reset_down();
    if (kind == NX_EV_NET_SESSION_START)
        nx_run_session(flag);
    if (kind == NX_EV_MAP_END) {
        ev.str = nx.map;
        ev.str2 = str;
    }
    sink(NULL, &ev, NULL);
}

void nx_scripts_scope(void)
{
    for (size_t i = 0; i < nx_luau_mod_count(nx.host); ++i) {
        nx_mod_record *m = nx_slot((int)i);
        nx_luau_set_active(nx.host, i,
                           m->enabled &&
                               (m->manifest.scope == NX_MOD_GLOBAL || nx.active_slot == (int)i));
    }
    nx_store_live(1);
}

static nx_game_api engine;
static int drawing;

static const char *const actions[] = {"input.forward", "input.back", "input.left", "input.right",
                                      "input.jump", "input.run", "input.crouch", "input.use", "input.reload",
                                      "input.kick", "input.heal", "input.fire", "input.altfire",
                                      "input.nightvision", "input.flashlight"};
static const uint8_t *keys[NX_COUNT(actions)];
static const int32_t *console;
static int want_input;

static void want(void *ctx, int event)
{
    if (event == NX_EV_INPUT)
        want_input = !(nx.api.missing_events & (1u << NX_EV_INPUT));
    else if (engine.want)
        engine.want(ctx, event);
}

static void poll_input(void)
{
    unsigned down = 0;
    if (!want_input)
        return;
    if (!*console)
        for (unsigned i = 0; i < NX_COUNT(keys); ++i)
            if (*keys[i])
                down |= 1u << i;
    unsigned changed = down ^ held;
    held = down;
    for (unsigned i = 0; i < NX_COUNT(keys); ++i)
        if (changed & (1u << i))
            nx_event(NX_EV_INPUT, actions[i] + 6, 0, (down >> i) & 1);
}

static int project(void *ctx, const float at[3], float out[2])
{
    coop_view v;
    (void)ctx;
    return at && out && nx_main_thread() && coop_read_view(&v) && coop_view_point(&v, at, out) > 0 &&
           out[0] >= -0.5f && out[0] <= 1.5f && out[1] >= -0.5f && out[1] <= 1.5f;
}

static void view_keep(void)
{
    if (drawing)
        nx_screen_ours();
}

static void text(void *ctx, float x, float y, const char *s, size_t len, float size, uint32_t color,
                 int align)
{
    view_keep();
    engine.ui_text(ctx, x, y, s, len, size, color, align);
}

static void rect(void *ctx, float x, float y, float w, float h, uint32_t color)
{
    view_keep();
    engine.ui_rect(ctx, x, y, w, h, color);
}

static void text_of_mods(double left, double top, double wide, double tall)
{
    nx_coop_text_seen(left, top, wide, tall);
    nx_screen_text(left, top, wide, tall);
}

static void draw(void)
{
    const int *menu = (const int *)(uintptr_t)nx_addr_of("menu.open");
    const int *over = (const int *)(uintptr_t)nx_addr_of("level.end");
    nx_screen_new((!menu || !*menu) && nx.ctx->in_level && (!over || !*over || coop_holds_exit()));
    orig_draw();
    if (!menu || !*menu) {
        drawing = 1;
        nx_ui_text_seen = text_of_mods;
        if (nx.ctx->in_level && (!over || !*over || coop_holds_exit()))
            nx_event(NX_EV_UI_DRAW, NULL, 0, 0);
        nx_ui_text_seen = nx_screen_text;
        nx_coop_draw();
        nx_floor_draw();
        nx_ui_text_seen = NULL;
        drawing = 0;
    }
#ifdef _WIN32
    nx_test_run_frame();
#endif
}

static const char *kind_of(void *ctx, uint32_t id)
{
    return nx_coop_person(id, NULL) ? "player" : engine.ent_kind(ctx, id);
}

static int alive(void *ctx, uint32_t id)
{
    double hp;
    return nx_coop_person(id, &hp) ? hp > 0 : engine.ent_alive(ctx, id);
}

static int health(void *ctx, uint32_t id, double *out)
{
    return nx_coop_person(id, out) || engine.ent_hp(ctx, id, out);
}

static int health_max(void *ctx, uint32_t id, double *out)
{
    return !nx_coop_person(id, NULL) && engine.ent_hp_max(ctx, id, out);
}

static int set_health(void *ctx, uint32_t id, double hp)
{
    return !nx_coop_person(id, NULL) && engine.ent_set_hp(ctx, id, hp);
}

static int set_position(void *ctx, uint32_t id, const float pos[3])
{
    return !nx_coop_person(id, NULL) && engine.ent_set_pos(ctx, id, pos);
}

static size_t find(void *ctx, const char *kind, nx_game_ent *out, size_t cap)
{
    size_t n = engine.find(ctx, kind, out, cap), kept = 0;
    int all = !strcmp(kind, "*");
    for (size_t i = 0; i < n; ++i) {
        double hp;
        if (!nx_coop_person(out[i].index, &hp) || (all && hp > 0))
            out[kept++] = out[i];
    }
    if (all)
        return kept;
    const char *star = strchr(kind, '*');
    if (!strcmp(kind, "player") || (star && !strncmp(kind, "player", (size_t)(star - kind))))
        kept += nx_coop_people(out + kept, cap - kept);
    return kept;
}

static int velocity(void *ctx, uint32_t id, float out[3])
{
    return !nx_coop_person(id, NULL) && engine.ent_vel(ctx, id, out);
}

static int awake(void *ctx, uint32_t id, int *out)
{
    return !nx_coop_person(id, NULL) && engine.ent_awake(ctx, id, out);
}

static int order(void *ctx, const nx_game_order *o)
{
    return o && (o->what == NX_GAME_HURT || !nx_coop_person(o->ent.index, NULL)) && engine.ent_order(ctx, o);
}

static void friends_are_players(nx_game_api *api)
{
    engine = *api;
    if (api->ent_set_pos)
        api->ent_set_pos = set_position;
    if (api->ent_vel)
        api->ent_vel = velocity;
    if (api->ent_awake)
        api->ent_awake = awake;
    if (api->ent_order)
        api->ent_order = order;
    if (api->ui_text && api->ui_rect) {
        api->ui_text = text;
        api->ui_rect = rect;
    }
    if (!api->ent_kind || !api->ent_alive || !api->ent_hp || !api->ent_set_hp || !api->find)
        return;
    api->ent_kind = kind_of;
    api->ent_alive = alive;
    api->ent_hp = health;
    if (engine.ent_hp_max)
        api->ent_hp_max = health_max;
    api->ent_set_hp = set_health;
    api->find = find;
}

static void name_kinds(void)
{
    static const char *names[96][2];
    size_t n = 0;
    nx_gd_row row;
    nx_gd_binding use;
    for (uint32_t i = 0; n < NX_COUNT(names) && nx_gd_v1_key(i, &row, &use); ++i)
        if (use.class_name && !strcmp(row.key, "health")) {
            names[n][0] = row.section;
            names[n++][1] = use.class_name;
        }
    nx_engine_kinds((const char *const (*)[2])names, n);
}

static nx_luau *create(void)
{
    nx_luau_mod_config mods[NX_MODS_DISCOVERY_MAX];
    nx_luau_config cfg = {0};
    for (size_t i = 0; i < nx.set.enabled_count; ++i) {
        nx_mod_record *m = nx_slot((int)i);
        mods[i] =
            (nx_luau_mod_config){m->folder,
                                 m->manifest.title,
                                 m->enabled && m->manifest.script[0] ? m->manifest.script : NULL,
                                 m->manifest.memory_mb,
                                 m->manifest.net != NX_MOD_NET_NONE,
                                 m->manifest.scope == NX_MOD_GLOBAL};
    }
    cfg.game = &nx.api;
    cfg.net = nx_session_api();
    cfg.session_seed = nx_luau_clock_us();
    if (nx_net_random(&cfg.hash_key, sizeof cfg.hash_key))
        cfg.hash_key = nx_luau_clock_us();
    nx_luau *host = nx_luau_create(&cfg, mods, nx.set.enabled_count);
    if (host)
        nx_luau_set_branch(host, nx_campaign_branch);
    return host;
}

void nx_scripts_keep(void)
{
    if (!nx_author())
        return;
    for (size_t i = 0; i < nx_luau_mod_count(nx.host); ++i) {
        free(stores[i].data);
        stores[i].data = NULL;
        stores[i].len = 0;
        if (!nx_luau_store_export(nx.host, i, &stores[i].data, &stores[i].len))
            stores[i].data = NULL;
    }
}

const char *nx_scripts_again(void)
{
    if (!nx_author() || !nx.host)
        return "scripts are not running";
    nx_luau *fresh = create(), *old = nx.host;
    if (!fresh)
        return "out of memory";
    nx_author_errors(1);
    if (nx.ctx->in_level) {
        nx_engine_tell(1);
        nx_event(NX_EV_MAP_END, "other", 0, 0);
    } else
        nx_scripts_keep();
    for (size_t i = 0; i < nx_luau_mod_count(old); ++i) {
        nx_game_ent made[NX_LUAU_LIVE_SPAWNS];
        size_t n = nx_luau_spawned(old, i, made, NX_COUNT(made));
        while (n--)
            nx_engine_actor_set(&(nx_actor){.ent = made[n]}, NX_ACTOR_REMOVE);
        if (stores[i].data)
            nx_luau_store_import(fresh, i, stores[i].data, stores[i].len);
    }
    nx.host = fresh;
    nx_luau_destroy(old);
    nx_images_release();
    memset(reported, 0, sizeof reported);
    memset(failed, 0, sizeof failed);
    nx.notice[0] = 0;
    nx_warn_again();
    nx_session_scripts(0);
    nx_luau_run_main(nx.host);
    nx_scripts_status();
    nx_session_scripts(1);
    if (nx.ctx->in_level) {
        nx_scripts_scope();
        nx_registry_map_load(nx.registry, nx.map);
        nx_event(NX_EV_MAP_START, nx.map, 0, 0);
    }
    return NULL;
}

static int init(nx_ctx *ctx)
{
    name_kinds();
    nx_engine_fill_api(&nx.api);
    friends_are_players(&nx.api);
    nx.api.ctx = &nx;
    nx.api.map_info = map_info;
    nx.api.light_set = nx_light_set;
    nx.api.ent_peer = nx_coop_peer;
    nx.api.player_set_down = nx_coop_set_down;
    nx.api.ui_project = nx_hook_ok("view.matrix") && nx_hook_ok("view.projection") ? project : NULL;
    nx.api.want = want;
    want_input = held = 0;
    console = nx_engine_gd_global(nx_addr_of("console.open"), 4, 0);
    if (!console)
        nx.api.missing_events |= 1u << NX_EV_INPUT;
    for (size_t i = 0; i < NX_COUNT(keys); ++i) {
        keys[i] = nx_engine_gd_global(nx_addr_of(actions[i]), 1, 0);
        if (!keys[i])
            nx.api.missing_events |= 1u << NX_EV_INPUT;
    }
    nx.api.ui_image = image;
    nx.api.read_file = nx_mod_read;
    nx.api.log_write = write_log;
    nx.api.script_error = nx_author() ? nx_author_error : NULL;
    nx_runs_init();
    (void)ctx;
    nx.host = create();
    if (nx.host) {
        nx_engine_set_sink(sink, NULL);
        nx_store_live(1);
        nx_luau_run_main(nx.host);
        nx_scripts_status();
    } else {
        for (size_t i = 0; i < nx.set.enabled_count; ++i)
            if (nx_slot((int)i)->enabled && nx_slot((int)i)->manifest.script[0])
                nx_stop_mod(nx_slot((int)i), "Luau host unavailable");
    }
    if (nx.set_changed) {
        nx_campaign_script();
        nx_refresh_hash();
        nx_conflicts();
    }
    return nx.host ? 0 : -1;
}

static void frame(nx_ctx *ctx, int in_map)
{
    (void)ctx;
    log_direct = 0;
    nx_run_poll();
    if (in_map && nx.ctx->in_level) {
        nx_luau_tick_begin(nx.host, 1.0 / 60.0);
        poll_input();
        nx_engine_tell(0);
        nx_scripts_status();
    } else {
        nx_luau_tick_end(nx.host);
        flush_log();
    }
}

static void shutdown(nx_ctx *ctx)
{
    (void)ctx;
    nx_screen_report();
    nx_run_leave("quit");
    nx_engine_set_sink(NULL, NULL);
    nx_store_live(0);
    nx_luau_destroy(nx.host);
    flush_log();
    nx.host = NULL;
    for (size_t i = 0; i < NX_COUNT(images); ++i) {
        free(images[i].list);
        free(stores[i].data);
        stores[i].data = NULL;
    }
}

static const nx_hook_bind binds[] = {
    {"frame.hud_drawn", NX_CONV_STDCALL, NULL, draw, &orig_draw},
    {"run.menu", NX_CONV_NOTIFY, NULL, (nx_fn)nx_run_menu, NULL},
    {"run.step", NX_CONV_NOTIFY, NULL, (nx_fn)nx_run_step, NULL},
    {"run.finish", NX_CONV_NOTIFY, NULL, (nx_fn)nx_run_finish, NULL}};
const nx_module nx_mod_luau = {"luau", binds, NX_COUNT(binds), init, frame, shutdown};
