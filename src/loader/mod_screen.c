#include "nx_film.h"
#include "nx_state.h"
#include "nx_steps.h"
#include <math.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <windows.h>
#include <GL/gl.h>
#endif

enum { REPORT_MS = 60000, LOOK_MS = 5000, BLINK = 12, WIDE = 96, TALL = 24, SAMPLES = 0x80A9 };

typedef struct {
    int x, y, w, h;
} area;

#ifdef _WIN32
static int hook_world(void);
#include "engine_pages.inc"
#include "engine_reflections.inc"
#endif

static BOOL(WINAPI *game_swap)(HDC);
static BOOL(WINAPI *game_delete)(HGLRC);
static void(APIENTRY *game_clear)(GLbitfield);
static void(APIENTRY *game_read)(GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, void *);
static GLuint picture;
static HGLRC context;
static unsigned char *copy;
static size_t capacity;
static GLint limit;
static int kept[2], made, ours, playing;
static struct {
    ULONGLONG since;
    unsigned map, all, with, blinks, empty, looked, gone;
    int away;
} count;
static struct {
    area last, at;
    ULONGLONG next;
    int on;
    unsigned char before[4 * WIDE * TALL], after[4 * WIDE * TALL];
} look;

static const int32_t *screen(void)
{
    const int32_t *size = (const int32_t *)(uintptr_t)nx_addr_of("ui.screen");
    return size && size[0] > 0 && size[1] > 0 ? size : NULL;
}

static void unbind(void)
{
    uint32_t none = UINT32_MAX;
    nx_call_special("ui.bind_texture", "eax=slot", &none, 1, NULL);
}

static int setting(const char *text, const char *name)
{
    const char *at = strstr(text, name);
    return at ? atoi(at + strlen(name)) : -1;
}

static void describe(HDC device)
{
    static char told[400], file[1 << 16];
    char now[sizeof told];
    const char *part[3];
    static const GLenum parts[] = {GL_RENDERER, GL_VENDOR, GL_VERSION};
    const int32_t *size = screen();
    HWND window = WindowFromDC(device);
    GLint samples = 0;
    if (!size || !window)
        return;
    for (int i = 0; i < 3; ++i)
        if (!(part[i] = (const char *)glGetString(parts[i])))
            return;
    if (strncmp(part[2], "1.3", 3) >= 0)
        glGetIntegerv(SAMPLES, &samples);
    nx_settings_text(file, sizeof file);
    snprintf(now, sizeof now,
             "screen: %.100s, %.60s, OpenGL %.80s; %s %dx%d on a display of %dx%d at %d Hz; "
             "frame option %d, skipping %d, vertical sync %d, antialiasing %d of %d",
             part[0], part[1], part[2], GetWindowLongA(window, GWL_STYLE) & WS_CAPTION ? "window" : "full screen",
             (int)size[0], (int)size[1], GetDeviceCaps(device, DESKTOPHORZRES), GetDeviceCaps(device, DESKTOPVERTRES),
             GetDeviceCaps(device, VREFRESH), setting(file, "SETFRAMEMODE "), setting(file, "SETFRAMEAUTO "),
             setting(file, "VSYNC "), setting(file, "SETMSAMP "), (int)samples);
    if (strcmp(now, told))
        nx_log("%s", strcpy(told, now));
}

void nx_screen_report(void)
{
    ULONGLONG ms = GetTickCount64() - count.since;
    if (count.all > BLINK)
        nx_log("screen: %u pictures in %u s, %u of them with names, texts or pictures of Nextural and mods; "
               "these were away for a moment %u times; %u swaps without a new picture; "
               "looked %u times right before a swap, drawing gone %u times",
               count.all, (unsigned)(ms / 1000), count.with, count.blinks, count.empty, count.looked, count.gone);
    memset(&count, 0, sizeof count);
}

static void watch(HDC device)
{
    if (count.all && (count.map != nx.map_generation || GetTickCount64() - count.since >= REPORT_MS)) {
        describe(device);
        nx_screen_report();
    }
    if (!playing)
        return;
    if (!count.all) {
        count.since = GetTickCount64();
        count.map = nx.map_generation;
    }
    ++count.all;
    count.empty += !made;
    if (!ours)
        ++count.away;
    else {
        count.blinks += count.with && count.away && count.away <= BLINK;
        count.away = 0;
        ++count.with;
    }
    if (look.on && !memcmp(&look.at, &look.last, sizeof look.at)) {
        glReadPixels(look.at.x, look.at.y, look.at.w, look.at.h, GL_RGBA, GL_UNSIGNED_BYTE, look.after);
        ++count.looked;
        count.gone += !memcmp(look.before, look.after, (size_t)(4 * look.at.w * look.at.h));
        look.next = GetTickCount64() + LOOK_MS;
    }
}

static BOOL WINAPI on_swap(HDC device)
{
    static int told;
    if (nx_main_thread()) {
#ifdef _WIN32
        pages_tick();
        if (shine.map)
            nx_light_next_frame(shine.map);
#endif
        if (!told++)
            describe(device);
        watch(device);
        made = ours = look.on = 0;
    }
    return game_swap(device);
}

static void APIENTRY on_clear(GLbitfield what)
{
    if (what & GL_COLOR_BUFFER_BIT)
        kept[0] = 0;
    game_clear(what);
}

int nx_gl_has(const char *list, const char *name)
{
    size_t n = strlen(name);
    for (const char *p = list; p && (p = strstr(p, name)); p += n)
        if ((p == list || p[-1] == ' ') && (!p[n] || p[n] == ' '))
            return 1;
    return 0;
}

static int readable(void)
{
    const char *version = (const char *)glGetString(GL_VERSION);
    if (!version)
        return 0;
    if (strncmp(version, "2.1", 3) < 0) {
        const char *extensions = (const char *)glGetString(GL_EXTENSIONS);
        if (!nx_gl_has(extensions, "GL_ARB_pixel_buffer_object") && !nx_gl_has(extensions, "GL_EXT_pixel_buffer_object"))
            return 1;
    }
    GLint buffer = 0;
    glGetIntegerv(0x88ED, &buffer);
    return !buffer;
}

static void APIENTRY on_read(GLint x, GLint y, GLsizei w, GLsizei h, GLenum format, GLenum type, void *out)
{
    if (!kept[0] || x || y || w != kept[0] || h != kept[1] || format != GL_RGBA || type != GL_UNSIGNED_BYTE ||
        context != wglGetCurrentContext() || !readable()) {
        game_read(x, y, w, h, format, type, out);
        return;
    }
    if (w > limit || h > limit) {
        size_t bytes = (size_t)w * h * 4;
        memcpy(out, copy, bytes);
        for (size_t i = 3; i < bytes; i += 4)
            ((unsigned char *)out)[i] = 255;
        return;
    }
    glBindTexture(GL_TEXTURE_2D, picture);
    glGetTexImage(GL_TEXTURE_2D, 0, format, type, out);
    unbind();
}

static BOOL WINAPI on_delete(HGLRC gone)
{
    if (!game_delete(gone))
        return FALSE;
    if (gone == context) {
        context = NULL;
        picture = 0;
        kept[0] = limit = 0;
    }
#ifdef _WIN32
    if (gone == shine.context) {
        shine.context = NULL;
        release_rooms();
        shine.generation = 0;
    }
#endif
    nx_film_forget(gone);
    return TRUE;
}

void nx_screen_new(int in_play)
{
    static int open;
    if (!open) {
        nx_fn was = nx_swap_import("SwapBuffers", (nx_fn)on_swap);
        memcpy(&game_swap, &was, sizeof was);
        was = nx_swap_import("wglDeleteContext", (nx_fn)on_delete);
        memcpy(&game_delete, &was, sizeof was);
        was = nx_swap_import("glClear", (nx_fn)on_clear);
        memcpy(&game_clear, &was, sizeof was);
        was = game_clear ? nx_swap_import("glReadPixels", (nx_fn)on_read) : NULL;
        memcpy(&game_read, &was, sizeof was);
        if (!game_swap || !game_read)
            nx_log("screen: the game's %s is not reachable", game_swap ? "picture of the pause menu" : "swap");
        open = 1;
    }
#ifdef _WIN32
    if (in_play) {
        prepare_rooms();
    } else if (!nx.ctx->in_level && shine.map) {
        release_rooms();
        shine.generation = 0;
    }
#endif
    ours = look.on = 0;
    playing = in_play;
    ++made;
}

int nx_screen_read(unsigned char **pixels, size_t *room, int x, int y, int w, int h)
{
    GLint row = 0, skip = 0, rows = 0, alignment = 0;
    if (w < 1 || h < 1 || w > 8192 || h > 8192)
        return 0;
    glGetIntegerv(GL_PACK_ROW_LENGTH, &row);
    glGetIntegerv(GL_PACK_SKIP_PIXELS, &skip);
    glGetIntegerv(GL_PACK_SKIP_ROWS, &rows);
    glGetIntegerv(GL_PACK_ALIGNMENT, &alignment);
    if (row || skip || rows || (alignment > 4 && w % 2) || !readable())
        return 0;
    size_t bytes = (size_t)w * h * 4;
    if (*room < bytes) {
        unsigned char *larger = realloc(*pixels, bytes);
        if (!larger)
            return 0;
        *pixels = larger;
        *room = bytes;
    }
    while (glGetError() != GL_NO_ERROR)
        ;
    glReadPixels(x, y, w, h, GL_RGBA, GL_UNSIGNED_BYTE, *pixels);
    return glGetError() == GL_NO_ERROR;
}

static int keep(const int32_t size[2])
{
    HGLRC now = wglGetCurrentContext();
    if (now != context) {
        context = now;
        picture = 0;
        kept[0] = limit = 0;
    }
    if (!now)
        return 0;
    if (!limit) {
        const char *version = (const char *)glGetString(GL_VERSION);
        glGetIntegerv(GL_MAX_TEXTURE_SIZE, &limit);
        if (!version || version[0] < '2')
            limit = -1;
    }
    if (size[0] > limit || size[1] > limit)
        return nx_screen_read(&copy, &capacity, 0, 0, size[0], size[1]);
    while (glGetError() != GL_NO_ERROR)
        ;
    if (!picture)
        glGenTextures(1, &picture);
    if (!picture)
        return 0;
    glBindTexture(GL_TEXTURE_2D, picture);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
    glCopyTexImage2D(GL_TEXTURE_2D, 0, GL_RGB, 0, 0, size[0], size[1], 0);
    GLenum error = glGetError();
    unbind();
    if (error == GL_INVALID_VALUE) {
        limit = -1;
        return nx_screen_read(&copy, &capacity, 0, 0, size[0], size[1]);
    }
    return error == GL_NO_ERROR;
}

void nx_screen_ours(void)
{
    const int32_t *size = screen();
    if (ours || !size)
        return;
    ours = 1;
    kept[0] = 0;
    if (keep(size))
        memcpy(kept, size, sizeof kept);
    look.at = look.last;
    look.last.w = 0;
    if (playing && look.at.w && GetTickCount64() >= look.next) {
        glReadPixels(look.at.x, look.at.y, look.at.w, look.at.h, GL_RGBA, GL_UNSIGNED_BYTE, look.before);
        look.on = 1;
    }
}

void nx_screen_text(double left, double top, double wide, double tall)
{
    const int32_t *size = screen();
    if (!size)
        return;
    double across = size[0] / nx_screen_width(size), down = size[1] / 480.0;
    double height = tall * down / 1.42;
    int h = (int)fmin(TALL, height);
    int x = (int)((left - 320) * across + size[0] / 2.0);
    int y = (int)(size[1] - top * down - (height + h) / 2);
    area a = {x, y, (int)fmin(WIDE, wide * across), h};
    if (a.x >= 0 && a.y >= 0 && a.w > 0 && a.h > 0 && a.x + a.w <= size[0] && a.y + a.h <= size[1])
        look.last = a;
}
