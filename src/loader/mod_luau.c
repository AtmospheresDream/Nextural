#define NX_LUAU_NET_NAMESPACED
#include "nx_state.h"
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
    if (!m || !len)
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
    push(GL_ENABLE_BIT | GL_CURRENT_BIT | GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT | GL_TRANSFORM_BIT);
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

void nx_scripts_status(void)
{
    static unsigned char reported[NX_MODS_DISCOVERY_MAX], failed[NX_MODS_DISCOVERY_MAX];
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
        reported[i] = 1;
        snprintf(line, sizeof line, "Script stopped: %.40s.%s Details: mods/%s/log.txt", reason,
                 !strcmp(reason, NX_LUAU_DAMAGED) ? " Install the mod again."
                 : !strcmp(reason, NX_LUAU_FAILED) ? " The mod may need a newer Nextural."
                                                   : "",
                 m->folder);
        nx_warn((int)i, "%s", line);
        nx_log("%s: script %s stopped: %s", m->folder, m->manifest.script, reason);
        if (m->manifest.script_required) {
            char why[300];
            snprintf(why, sizeof why, "it cannot run without its script. %s", line);
            nx_stop_mod(m, why);
            continue;
        }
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

static void sink(void *user, const nx_luau_event *ev, double *amount)
{
    (void)user;
    if (nx_main_thread() && nx.host) {
        double local = amount ? *amount : 0;
        int authoritative = nx_session_state() != NX_LNET_JOINED;
        int cancelled = nx_luau_dispatch(nx.host, ev, authoritative ? amount : &local);
        if (authoritative && cancelled && amount)
            *amount = 0;
        nx_scripts_status();
    }
}

void nx_event(nx_luau_event_kind kind, const char *str, double num, int flag)
{
    nx_luau_event ev = {0};
    ev.kind = kind;
    ev.str = str;
    ev.num = num;
    ev.flag = flag;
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
static enum { VIEW_CLOSED, VIEW_OPEN, VIEW_KEPT } view;

static void view_copy(int restore)
{
#ifdef _WIN32
    static void(APIENTRY * copy)(GLenum, GLint, GLenum, GLint, GLint, GLsizei, GLsizei, GLint);
    static void(APIENTRY * parameter)(GLenum, GLenum, GLint);
    static void(APIENTRY * names)(GLsizei, GLuint *);
    static void(APIENTRY * disable)(GLenum);
    static void(APIENTRY * matrix)(GLenum);
    static void(APIENTRY * push)(void), (APIENTRY * pop)(void), (APIENTRY * identity)(void);
    static void(APIENTRY * begin)(GLenum), (APIENTRY * end)(void);
    static void(APIENTRY * corner)(GLfloat, GLfloat), (APIENTRY * vertex)(GLfloat, GLfloat);
    static GLuint picture;
    static const GLenum off[] = {GL_BLEND,     GL_ALPHA_TEST,   GL_FOG,          GL_LIGHTING,
                                 GL_CULL_FACE, GL_SCISSOR_TEST, GL_STENCIL_TEST, GL_DEPTH_TEST};
    const int32_t *screen = (const int32_t *)(uintptr_t)nx_addr_of("ui.screen");
    HMODULE gl = GetModuleHandleW(L"opengl32.dll");
    if (!names && gl) {
        copy = (void(APIENTRY *)(GLenum, GLint, GLenum, GLint, GLint, GLsizei, GLsizei, GLint))(
            nx_fn)GetProcAddress(gl, "glCopyTexImage2D");
        parameter = (void(APIENTRY *)(GLenum, GLenum, GLint))(nx_fn)GetProcAddress(gl, "glTexParameteri");
        disable = (void(APIENTRY *)(GLenum))(nx_fn)GetProcAddress(gl, "glDisable");
        matrix = (void(APIENTRY *)(GLenum))(nx_fn)GetProcAddress(gl, "glMatrixMode");
        push = (void(APIENTRY *)(void))(nx_fn)GetProcAddress(gl, "glPushMatrix");
        pop = (void(APIENTRY *)(void))(nx_fn)GetProcAddress(gl, "glPopMatrix");
        identity = (void(APIENTRY *)(void))(nx_fn)GetProcAddress(gl, "glLoadIdentity");
        begin = (void(APIENTRY *)(GLenum))(nx_fn)GetProcAddress(gl, "glBegin");
        end = (void(APIENTRY *)(void))(nx_fn)GetProcAddress(gl, "glEnd");
        corner = (void(APIENTRY *)(GLfloat, GLfloat))(nx_fn)GetProcAddress(gl, "glTexCoord2f");
        vertex = (void(APIENTRY *)(GLfloat, GLfloat))(nx_fn)GetProcAddress(gl, "glVertex2f");
        names = (void(APIENTRY *)(GLsizei, GLuint *))(nx_fn)GetProcAddress(gl, "glGenTextures");
    }
    if (!names || !copy || !parameter || !disable || !matrix || !push || !pop || !identity || !begin ||
        !end || !corner || !vertex || !screen || screen[0] <= 0 || screen[1] <= 0)
        return;
    if (!picture)
        names(1, &picture);
    if (!begin_image(picture))
        return;
    if (!restore) {
        parameter(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
        parameter(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
        copy(GL_TEXTURE_2D, 0, GL_RGB, 0, 0, screen[0], screen[1], 0);
    } else {
        for (size_t i = 0; i < NX_COUNT(off); ++i)
            disable(off[i]);
        for (int i = 0; i < 2; ++i) {
            matrix(i ? GL_PROJECTION : GL_MODELVIEW);
            push();
            identity();
        }
        begin(GL_QUADS);
        for (int i = 0; i < 4; ++i) {
            float x = i == 1 || i == 2, y = i > 1;
            corner(x, y);
            vertex(2 * x - 1, 2 * y - 1);
        }
        end();
        pop();
        matrix(GL_MODELVIEW);
        pop();
    }
    end_image();
    uint32_t none = UINT32_MAX;
    nx_call_special("ui.bind_texture", "eax=slot", &none, 1, NULL);
#else
    (void)restore;
#endif
}

static void view_keep(void)
{
    if (view == VIEW_OPEN) {
        view_copy(0);
        view = VIEW_KEPT;
    }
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

static void draw(void)
{
    orig_draw();
    const int *menu = (const int *)(uintptr_t)nx_addr_of("menu.open");
    const int *over = (const int *)(uintptr_t)nx_addr_of("level.end");
    if (!menu || !*menu) {
        view = VIEW_OPEN;
        nx_ui_text_seen = nx_coop_text_seen;
        if (nx.ctx->in_level && (!over || !*over))
            nx_event(NX_EV_UI_DRAW, NULL, 0, 0);
        nx_ui_text_seen = NULL;
        nx_coop_draw();
        nx_floor_draw();
        if (view == VIEW_OPEN)
            view = VIEW_CLOSED;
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

static int set_health(void *ctx, uint32_t id, double hp)
{
    return !nx_coop_person(id, NULL) && engine.ent_set_hp(ctx, id, hp);
}

static size_t find(void *ctx, const char *kind, nx_game_ent *out, size_t cap)
{
    size_t n = engine.find(ctx, kind, out, cap), kept = 0;
    for (size_t i = 0; i < n; ++i)
        if (!strcmp(kind, "*") || !nx_coop_person(out[i].index, NULL))
            out[kept++] = out[i];
    return strcmp(kind, "player") ? kept : kept + nx_coop_people(out + kept, cap - kept);
}

static void friends_are_players(nx_game_api *api)
{
    engine = *api;
    if (api->ui_text && api->ui_rect) {
        api->ui_text = text;
        api->ui_rect = rect;
    }
    if (!api->ent_kind || !api->ent_alive || !api->ent_hp || !api->ent_set_hp || !api->find)
        return;
    api->ent_kind = kind_of;
    api->ent_alive = alive;
    api->ent_hp = health;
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

static int init(nx_ctx *ctx)
{
    nx_luau_mod_config mods[NX_MODS_DISCOVERY_MAX];
    nx_luau_config cfg = {0};
    name_kinds();
    nx_engine_fill_api(&nx.api);
    friends_are_players(&nx.api);
    nx.api.ctx = &nx;
    nx.api.map_info = map_info;
    nx.api.ui_image = image;
    nx.api.read_file = nx_mod_read;
    nx.api.log_write = write_log;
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
    (void)ctx;
    cfg.game = &nx.api;
    cfg.net = nx_session_api();
    cfg.session_seed = nx_luau_clock_us();
    if (nx_net_random(&cfg.hash_key, sizeof cfg.hash_key))
        cfg.hash_key = nx_luau_clock_us();
    nx.host = nx_luau_create(&cfg, mods, nx.set.enabled_count);
    if (nx.host) {
        nx_luau_set_branch(nx.host, nx_campaign_branch);
        nx_engine_set_sink(sink, NULL);
        nx_store_live(1);
        nx_luau_run_main(nx.host);
        nx_scripts_status();
    } else {
        for (size_t i = 0; i < nx.set.enabled_count; ++i)
            if (mods[i].script)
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
    if (in_map && nx.ctx->in_level) {
        nx_luau_tick_begin(nx.host, 1.0 / 60.0);
        nx_scripts_status();
    } else {
        if (view == VIEW_KEPT)
            view_copy(1);
        view = VIEW_CLOSED;
        nx_luau_tick_end(nx.host);
        flush_log();
    }
}

static void shutdown(nx_ctx *ctx)
{
    (void)ctx;
    nx_engine_set_sink(NULL, NULL);
    nx_store_live(0);
    nx_luau_destroy(nx.host);
    flush_log();
    nx.host = NULL;
    for (size_t i = 0; i < NX_COUNT(images); ++i)
        free(images[i].list);
}

static const nx_hook_bind binds[] = {{"frame.hud_drawn", NX_CONV_STDCALL, NULL, draw, &orig_draw}};
const nx_module nx_mod_luau = {"luau", binds, NX_COUNT(binds), init, frame, shutdown};
