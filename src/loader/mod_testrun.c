#include "nx_film.h"
#include "nx_menu.h"
#include "nx_steps.h"
#include <GL/gl.h>
#include <math.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>

#include "quarry.inc"

#define PLAN "mods/test_run.txt"
#define HEADER 54
#define MENU_MS 1500
#define LOAD_MS 120000
#define CLOSE_MS 10000
#define ORDERS_MS 100
#define IDLE_MS 250
#define DEGREE 0.017453293f
#define AFTER_MS 2000

static enum { OFF, WAIT_MENU, LOADING, PLAYING, CLOSING, CLOSED } phase;
static HANDLE report;
static ULONGLONG reported;
static struct {
    char map[241];
    int skill, seconds, shots, taken, route, author, has_place, has_view, again;
    int pause_after, blocked, menu_was_open, embedded;
    int film, holds, from, secrets, over, whole, keep;
    float place[3], view[2];
    unsigned generation, placed, filmed;
    ULONGLONG since, read, framed, ended;
} plan;

static void enter(int next)
{
    phase = next;
    plan.since = GetTickCount64();
}

static int bounded(int v, int low, int high)
{
    return v < low ? low : v > high ? high : v;
}

static int decimals(const char *text, float *out, int count)
{
    char *end;
    for (int i = 0; i < count; ++i, text = end) {
        out[i] = strtof(text, &end);
        if (end == text || !isfinite(out[i]))
            return 0;
    }
    return 1;
}

void nx_test_run_open(void)
{
    unsigned char *data;
    char text[1025] = "";
    size_t len;
    phase = OFF;
    memset(&plan, 0, sizeof plan);
    if (!nx_file_read(PLAN, sizeof text - 1, &data, &len))
        return;
    memcpy(text, data, len);
    free(data);
    if (!nx_file_io.remove_file(NULL, PLAN)) {
        nx_log("test run: cannot remove %s, plan ignored", PLAN);
        return;
    }
    if (!GetEnvironmentVariableW(L"NEXTURAL_RUN", NULL, 0)) {
        nx_log("test run: no tool has started this game, %s ignored", PLAN);
        return;
    }
    for (char *line = text, *next; line; line = next) {
        next = strchr(line, '\n');
        if (next)
            *next++ = 0;
        char *value = strstr(line, " = ");
        if (!value)
            continue;
        *value = 0;
        value += 3;
        value[strcspn(value, "\r")] = 0;
        int number = (int)strtoul(value, NULL, 10);
        if (!strcmp(line, "map"))
            snprintf(plan.map, sizeof plan.map, "%s", value);
        else if (!strcmp(line, "skill"))
            plan.skill = number;
        else if (!strcmp(line, "seconds"))
            plan.seconds = number;
        else if (!strcmp(line, "shots"))
            plan.shots = number;
        else if (!strcmp(line, "route"))
            plan.route = number;
        else if (!strcmp(line, "play"))
            plan.author = number == 1;
        else if (!strcmp(line, "hold"))
            plan.holds = number == 1;
        else if (!strcmp(line, "film"))
            plan.film = number == 1;
        else if (!strcmp(line, "keep"))
            plan.keep = bounded(number, 0, 200);
        else if (!strcmp(line, "at"))
            plan.has_place = decimals(value, plan.place, 3);
        else if (!strcmp(line, "view"))
            plan.has_view = decimals(value, plan.view, 2);
    }
    plan.skill = bounded(plan.skill, 0, 7);
    plan.seconds = bounded(plan.seconds, 1, 600);
    plan.shots = bounded(plan.shots, 0, 16);
    nx.ctx->test_run = plan.author ? NX_RUN_AUTHOR : NX_RUN_TOOL;
    enter(WAIT_MENU);
    if (plan.author) {
        if (GetEnvironmentVariableW(L"QUARRY_PLAY", NULL, 0)) {
            quarry_window();
            const char *view = "mods/test_view.txt";
            nx_file_io.remove_file(NULL, view);
            report = nx_file_create(view);
            if (report) {
                nx_log("test run: reporting to Quarry");
                nx_log("test run: live edits");
            }
            if (pane || GetEnvironmentVariableW(L"QUARRY_X11", NULL, 0))
                nx_film_own_settings();
        }
        nx_log("test run: map=%s skill=%d, the author plays, Steam left out, nothing is saved",
               plan.map[0] ? plan.map : "(first)", plan.skill);
        if (plan.keep)
            nx_log("test run: health is filled up to %d", plan.keep);
        if (!nx_steps_idle_hook())
            nx_log("test run: scripts are read again only while the game's window is in front");
        if (plan.film)
            nx_film_open();
        return;
    }
    nx_steps_open(plan.route);
    if (plan.holds)
        nx_steps_hold();
    if (plan.route)
        nx_film_own_settings();
    if (plan.film)
        nx_film_open();
    nx_log("test run: map=%s skill=%d seconds=%d shots=%d, Steam left out",
           plan.map[0] ? plan.map : "(first)", plan.skill, plan.seconds, plan.shots);
}

static void put32(unsigned char *p, uint32_t v)
{
    memcpy(p, &v, 4);
}

static struct {
    void(APIENTRY *integers)(GLenum, GLint *);
    void(APIENTRY *pixels)(GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, void *);
    HDC(WINAPI *device)(void);
} gl;

typedef char one_entry_per_name[sizeof gl == 3 * sizeof(nx_fn) ? 1 : -1];

static int gl_ready(void)
{
    static const char *const names[] = {"glGetIntegerv", "glReadPixels", "wglGetCurrentDC"};
    HMODULE lib = GetModuleHandleW(L"opengl32.dll");
    nx_fn found[NX_COUNT(names)] = {0};
    for (size_t i = 0; lib && i < NX_COUNT(names); ++i)
        found[i] = (nx_fn)GetProcAddress(lib, names[i]);
    memcpy(&gl, found, sizeof gl);
    return gl.integers && gl.pixels;
}

int nx_test_run_shot(void)
{
    GLint view[4] = {0}, row = 0;
    char path[32];
    if (!gl_ready())
        return plan.taken;
    gl.integers(GL_VIEWPORT, view);
    gl.integers(GL_PACK_ROW_LENGTH, &row);
    view[2] &= ~7;
    if (row || view[2] < 1 || view[3] < 1 || view[2] > 8192 || view[3] > 8192)
        return plan.taken;
    size_t size = (size_t)view[2] * 3 * (size_t)view[3];
    unsigned char *bmp = calloc(1, HEADER + size);
    if (!bmp)
        return plan.taken;
    memcpy(bmp, "BM", 2);
    put32(bmp + 2, (uint32_t)(HEADER + size));
    put32(bmp + 10, HEADER);
    put32(bmp + 14, 40);
    put32(bmp + 18, (uint32_t)view[2]);
    put32(bmp + 22, (uint32_t)view[3]);
    put32(bmp + 26, 1 | 24 << 16);
    put32(bmp + 34, (uint32_t)size);
    const char *version = (const char *)glGetString(GL_VERSION);
    if (version && strncmp(version, "1.2", 3) >= 0)
        gl.pixels(view[0], view[1], view[2], view[3], 0x80E0, GL_UNSIGNED_BYTE, bmp + HEADER);
    else {
        gl.pixels(view[0], view[1], view[2], view[3], GL_RGB, GL_UNSIGNED_BYTE, bmp + HEADER);
        for (size_t i = HEADER; i < HEADER + size; i += 3) {
            unsigned char red = bmp[i];
            bmp[i] = bmp[i + 2];
            bmp[i + 2] = red;
        }
    }
    snprintf(path, sizeof path, "mods/test_shot_%d.bmp", ++plan.taken);
    nx_file_io.remove_file(NULL, path);
    nx_log("test run: %s %s", path,
           nx_file_write(path, bmp, HEADER + size, 0) ? "written" : "not written");
    free(bmp);
    return plan.taken;
}

static int on_its_map(void);

static void replay(const char *order)
{
    nx_game_ent me;
    if (phase != PLAYING || !on_its_map() || nx_session_state() || !nx_author_index())
        goto failed;
    plan.blocked = !strcmp(order, "blocked");
    plan.has_place = !strcmp(order, "replay") && nx.api.player_get && nx.api.ent_pos &&
                     nx.api.player_get(nx.api.ctx, &me) && nx.api.ent_pos(nx.api.ctx, me.index, plan.place);
    plan.has_view = plan.has_place;
    if (plan.has_view) {
        nx_steps_view(plan.view);
        plan.view[0] /= DEGREE;
        plan.view[1] /= DEGREE;
    }
    plan.generation = nx.map_generation;
    plan.again = 0;
    enter(LOADING);
    nx_author_begin(plan.map);
    nx.replay = 1;
    nx_log("test run: reloading %s", plan.map);
    if (nx_menu_start(plan.map, plan.skill)) {
        uint8_t *inactive = (uint8_t *)(uintptr_t)nx_addr_of("window.inactive");
        if (inactive && *inactive) {
            plan.pause_after = 1;
            *inactive = 0;
        }
        return;
    }
failed:
    nx.replay = 0;
    nx_log("test run: restart needed");
}

static void read_orders(void)
{
    char text[32] = "";
    unsigned char *data;
    size_t len;
    ULONGLONG now = GetTickCount64();
    fit_child(now);
    if (plan.embedded && phase == PLAYING) {
        const uint8_t *inactive = (const uint8_t *)(uintptr_t)nx_addr_of("window.inactive");
        int *menu = (int *)(uintptr_t)nx_addr_of("menu.open");
        if (inactive && menu) {
            if (!*inactive)
                plan.menu_was_open = *menu;
            else if (!plan.menu_was_open && *menu == 1)
                *menu = 0;
        }
    }
    if (report && phase < CLOSING && phase != LOADING && now - reported >= 125 &&
        (phase != PLAYING || plan.placed == nx.map_generation || !on_its_map())) {
        nx_game_ent me;
        float at[3] = {0};
        int here = phase == PLAYING && nx.ctx->in_level && nx.api.player_get && nx.api.ent_pos &&
                   nx.api.player_get(nx.api.ctx, &me) && nx.api.ent_pos(nx.api.ctx, me.index, at);
        int inside_game = child || GetEnvironmentVariableW(L"QUARRY_ATTACHED", NULL, 0);
        plan.embedded = inside_game;
        DWORD wrote;
        char row[384] = "";
        reported = now;
        if (inside_game) {
            const int32_t *size = (const int32_t *)(uintptr_t)nx_addr_of("ui.screen");
            HWND window = (gl.device || gl_ready()) && gl.device ? WindowFromDC(gl.device()) : NULL;
            RECT view;
            if (window && size && GetClientRect(window, &view) && view.right > 0 && view.bottom > 0 &&
                (view.right != size[0] || view.bottom != size[1]))
                PostMessageW(window, WM_SIZE, SIZE_RESTORED, MAKELPARAM(view.right, view.bottom));
        }
        float view[2] = {0};
        if (here)
            nx_steps_view(view);
        snprintf(row, sizeof row, "%lu %d %.2f %.2f %.2f %s %lu\n%.3f %.3f %lu\n",
                 (unsigned long)now, inside_game, at[0], at[1] - 80.0f, at[2], here ? nx.map : "-",
                 (unsigned long)now, view[0] / DEGREE, view[1] / DEGREE, (unsigned long)now);
        if (SetFilePointer(report, 0, NULL, FILE_BEGIN) == 0)
            WriteFile(report, row, sizeof row, &wrote, NULL);
    }
    if (now - plan.read >= ORDERS_MS) {
        plan.read = now;
        if (nx_file_read(NX_STEPS_ORDERS, report ? 16400 : sizeof text - 1, &data, &len)) {
            if (!nx_file_io.remove_file(NULL, NX_STEPS_ORDERS)) {
                free(data);
                return;
            }
            memcpy(text, data, len < sizeof text ? len : sizeof text - 1);
            if (report && !strncmp(text, "try\n", 4)) {
                int ok = phase == PLAYING && on_its_map() && nx_session_state() != NX_NET_JOINED &&
                         nx_luau_trial(nx.host, nx.active_slot, data + 4, len - 4);
                nx_log("test run: rule %s", ok ? "queued" : "unavailable");
            }
            free(data);
            if (!strncmp(text, "end", 3))
                enter(CLOSING);
            else if (report && (!strcmp(text, "replay") || !strcmp(text, "restart") || !strcmp(text, "blocked")))
                replay(text);
            else if (!strncmp(text, "scripts", 7))
                plan.again = 1;
        }
    }
    if (!plan.again || phase != PLAYING)
        return;
    plan.again = 0;
    const char *why = nx_scripts_again();
    if (why)
        nx_log("test run: scripts not read again: %s", why);
    else
        nx_log("test run: scripts read again, errors %u", nx_author_errors(0));
}

static int on_its_map(void)
{
    return nx.ctx->in_level && (!plan.map[0] || !strcmp(plan.map, nx.map) ||
                                !strcmp(plan.map, nx_registry_listed(nx.registry, nx.map)));
}

static void put_down(void)
{
    nx_game_ent me;
    float feet[3];
    if (plan.placed == nx.map_generation || !on_its_map() || !nx.api.player_get ||
        !nx.api.player_get(nx.api.ctx, &me))
        return;
    plan.placed = nx.map_generation;
    reported = 0;
    const char *why = plan.blocked ? "the old position is now blocked" :
                      plan.has_place ? nx_author_floor(plan.place, feet) : "no place was given";
    if (!why && !nx_steps_stand(feet))
        why = "the player cannot be moved";
    if (why) {
        nx_log("test run: start point of the map: %s", why);
        return;
    }
    if (plan.has_view)
        nx_steps_look(plan.view[0] * DEGREE, plan.view[1] * DEGREE);
    nx_log("test run: standing at %.1f %.1f %.1f", feet[0], feet[1], feet[2]);
}

static int game_number(const char *id)
{
    const int *at = (const int *)(uintptr_t)nx_addr_of(id);
    return at ? *at : 0;
}

static int filmed(void)
{
    int step = nx_film_step(), secrets = game_number("secret.count");
    if (!on_its_map())
        return 0;
    if (plan.filmed != nx.map_generation) {
        if (step < 1 || step == plan.from || (!plan.author && !nx_steps_begun())) {
            plan.from = step;
            return 0;
        }
        plan.filmed = nx.map_generation;
        plan.secrets = secrets;
        plan.over = plan.whole = 0;
        nx_log("test run: film from step %d", step);
        nx_film_begin();
    }
    for (; plan.secrets < secrets; ++plan.secrets) {
        nx_game_ent me;
        float at[3] = {0};
        if (nx.api.player_get(nx.api.ctx, &me))
            nx.api.ent_pos(nx.api.ctx, me.index, at);
        nx_log("test run: secret at step %d place %.0f %.0f %.0f", step, at[0], at[1], at[2]);
    }
    for (; plan.author && !plan.over && step - plan.from >= (plan.whole + 1) * 60; ++plan.whole)
        nx_log("test run: played to step %d", plan.from + (plan.whole + 1) * 60);
    if (!plan.over && game_number("level.end")) {
        plan.over = 1;
        plan.ended = GetTickCount64();
        nx_log("test run: level ended at step %d", step);
        nx_film_end();
    }
    return plan.over && GetTickCount64() - plan.ended >= AFTER_MS;
}

void nx_test_run_idle(void)
{
    const uint8_t *inactive = (const uint8_t *)(uintptr_t)nx_addr_of("window.inactive");
    if (phase == OFF || !plan.author || !nx_main_thread() || !inactive || !*inactive ||
        GetTickCount64() - plan.framed < IDLE_MS)
        return;
    if (phase == LOADING)
        plan.since = GetTickCount64();
    read_orders();
    if (phase == CLOSING || phase == CLOSED) {
        nx_test_run_frame();
        return;
    }
    Sleep(10);
}

void nx_test_run_menu(void)
{
    plan.framed = GetTickCount64();
    if (plan.author)
        read_orders();
    else if (phase != OFF)
        nx_steps_awake(0);
    if (nx.ctx->mode != NX_MODE_MODDED) {
        if (phase == WAIT_MENU)
            enter(CLOSING);
        nx_test_run_frame();
        return;
    }
    if (plan.author && phase == PLAYING && !nx.ctx->in_level) {
        nx_log("test run: back in the main menu");
        enter(CLOSING);
    }
    if (plan.author && phase >= CLOSING) {
        nx_test_run_frame();
        return;
    }
    if (phase != WAIT_MENU || (!plan.author && GetTickCount64() - plan.since < MENU_MS))
        return;
    plan.generation = nx.map_generation;
    if (plan.author)
        nx_author_begin(plan.map);
    if (nx_menu_start(plan.map, plan.skill)) {
        enter(LOADING);
        return;
    }
    enter(CLOSING);
}

void nx_test_run_frame(void)
{
    ULONGLONG spent = GetTickCount64() - plan.since;
    HWND window;
    plan.framed = GetTickCount64();
    if (plan.author) {
        read_orders();
        spent = GetTickCount64() - plan.since;
    } else if (phase != OFF && !plan.author)
        nx_steps_awake(phase == PLAYING);
    switch (phase) {
    case LOADING:
        if (nx.map_generation != plan.generation && on_its_map()) {
            nx_log("test run: playing %s", nx.map);
            enter(PLAYING);
        } else if (spent > LOAD_MS) {
            nx_log("test run: no map after %d seconds", LOAD_MS / 1000);
            enter(CLOSING);
        }
        break;
    case PLAYING:
        if (plan.film && filmed()) {
            enter(CLOSING);
            break;
        }
        if (plan.author) {
            put_down();
            if (plan.pause_after && plan.placed == nx.map_generation) {
                uint8_t *inactive = (uint8_t *)(uintptr_t)nx_addr_of("window.inactive");
                if (inactive && !controls)
                    *inactive = 1;
                plan.menu_was_open = 0;
                plan.pause_after = 0;
            }
            nx_steps_fill((float)plan.keep);
            break;
        }
        if (plan.taken < plan.shots &&
            spent >= (ULONGLONG)(plan.seconds * 1000 / (plan.shots + 1) * (plan.taken + 1)))
            nx_test_run_shot();
        if (spent >= (ULONGLONG)plan.seconds * 1000 || !nx_steps_frame())
            enter(CLOSING);
        break;
    case CLOSING:
        nx_film_end();
        if (plan.shots && !plan.taken)
            nx_test_run_shot();
        nx_log("test run: done");
        window = gl_ready() && gl.device ? WindowFromDC(gl.device()) : NULL;
        if (!window)
            ExitProcess(0);
        PostMessageW(window, WM_CLOSE, 0, 0);
        enter(CLOSED);
        break;
    case CLOSED:
        if (spent > CLOSE_MS)
            ExitProcess(0);
        break;
    default:
        break;
    }
}
