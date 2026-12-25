#include "nx_menu.h"
#include "nx_steps.h"
#include <GL/gl.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>

#define PLAN "mods/test_run.txt"
#define HEADER 54
#define MENU_MS 1500
#define LOAD_MS 120000
#define CLOSE_MS 10000

static enum { OFF, WAIT_MENU, LOADING, PLAYING, CLOSING, CLOSED } phase;
static struct {
    char map[241];
    int skill, seconds, shots, taken, route;
    unsigned generation;
    ULONGLONG since;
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
    }
    plan.skill = bounded(plan.skill, 0, 7);
    plan.seconds = bounded(plan.seconds, 1, 600);
    plan.shots = bounded(plan.shots, 0, 16);
    nx.ctx->test_run = 1;
    nx_steps_open(plan.route);
    enter(WAIT_MENU);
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
    gl.pixels(view[0], view[1], view[2], view[3], 0x80E0, GL_UNSIGNED_BYTE, bmp + HEADER);
    snprintf(path, sizeof path, "mods/test_shot_%d.bmp", ++plan.taken);
    nx_file_io.remove_file(NULL, path);
    nx_log("test run: %s %s", path,
           nx_file_write(path, bmp, HEADER + size, 0) ? "written" : "not written");
    free(bmp);
    return plan.taken;
}

void nx_test_run_menu(void)
{
    if (phase != OFF)
        nx_steps_awake(0);
    if (nx.ctx->mode != NX_MODE_MODDED) {
        if (phase == WAIT_MENU)
            enter(CLOSING);
        nx_test_run_frame();
        return;
    }
    if (phase != WAIT_MENU || GetTickCount64() - plan.since < MENU_MS)
        return;
    plan.generation = nx.map_generation;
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
    if (phase != OFF)
        nx_steps_awake(phase == PLAYING);
    switch (phase) {
    case LOADING:
        if (nx.map_generation != plan.generation && nx.ctx->in_level &&
            (!plan.map[0] || !strcmp(plan.map, nx.map) || !strcmp(plan.map, nx_registry_listed(nx.registry, nx.map)))) {
            nx_log("test run: playing %s", nx.map);
            enter(PLAYING);
        } else if (spent > LOAD_MS) {
            nx_log("test run: no map after %d seconds", LOAD_MS / 1000);
            enter(CLOSING);
        }
        break;
    case PLAYING:
        if (plan.taken < plan.shots &&
            spent >= (ULONGLONG)(plan.seconds * 1000 / (plan.shots + 1) * (plan.taken + 1)))
            nx_test_run_shot();
        if (spent >= (ULONGLONG)plan.seconds * 1000 || !nx_steps_frame())
            enter(CLOSING);
        break;
    case CLOSING:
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
