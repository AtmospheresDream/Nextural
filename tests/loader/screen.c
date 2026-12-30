#include "nx_state.h"
#include <assert.h>
#include <stdarg.h>

typedef unsigned GLuint, GLenum, GLbitfield;
typedef int GLint, GLsizei, BOOL, HWND, HDC;
typedef void *HGLRC;
typedef uint64_t ULONGLONG;
enum { GL_RENDERER, GL_VENDOR, GL_VERSION, GL_EXTENSIONS, GL_RGBA, GL_UNSIGNED_BYTE, GL_COLOR_BUFFER_BIT, WS_CAPTION };
enum { GL_NO_ERROR, GL_INVALID_VALUE, FALSE = 0, TRUE };
#define WINAPI
#define APIENTRY
#define WindowFromDC(device) (device)
#define GetWindowLongA(...) 0
#define GetDeviceCaps(...) 0
#define GetTickCount64() 1000u
#define glGetString(i) names[i]
#define glGetIntegerv(...) ((void)0)
#define glReadPixels(x, y, ...) ((void)(x), (void)(y))
#define glGetError() GL_NO_ERROR
static HGLRC current_context;
#define wglGetCurrentContext() current_context
#define glBindTexture(...) ((void)0)
#define glGenTextures(...) ((void)0)
#define glTexParameteri(...) ((void)0)
#define glCopyTexImage2D(...) ((void)0)
#define glGetTexImage(...) ((void)0)

static const char *names[] = {"Card", "Vendor", "4.6", ""};
static int32_t screen_size[2] = {2560, 1440};
static char report[512];
uint32_t nx_addr_of(const char *id)
{
    assert(!strcmp(id, "ui.screen"));
    return (uint32_t)(uintptr_t)screen_size;
}

size_t nx_settings_text(char *out, size_t cap)
{
    assert(cap);
    *out = 0;
    return 0;
}

void nx_log(const char *fmt, ...)
{
    va_list args;
    va_start(args, fmt);
    vsnprintf(report, sizeof report, fmt, args);
    va_end(args);
}

#include "mod_screen.c"

nx_runtime nx;
static struct {
    HGLRC context;
    unsigned generation;
    unsigned char choice;
    int fault;
} shine;

static void release_rooms(void) {}

#include "engine_rooms.inc"

static void test_room_retry(void)
{
    nx_ctx ctx = {.in_level = 1};
    nx.ctx = &ctx;
    strcpy(nx.map, "room");
    nx.map_generation = 1;
    current_context = &ctx;
    assert(begin_rooms());
    shine.fault = 1;
    assert(!begin_rooms());
    ++nx.map_generation;
    assert(begin_rooms() && !shine.fault);
    shine.fault = 1;
    current_context = &nx;
    assert(begin_rooms() && !shine.fault);
    assert(!begin_rooms());
    nx.ctx = NULL;
    current_context = NULL;
}

static int covers(int w, int h, int height)
{
    screen_size[0] = w;
    screen_size[1] = h;
    nx_screen_text(320, 100, 150, 1.42 * height);
    area a = look.last;
    int middle = (int)(h - (100 + height / 2.0) * h / 480);
    assert(a.w == WIDE && a.h > 0 && a.h <= TALL);
    if (a.y <= middle && a.y + a.h > middle)
        return 1;
    printf("FAIL %dp: sampled %d..%d, letter centre %d\n", h, a.y, a.y + a.h - 1, middle);
    return 0;
}

int main(void)
{
    test_room_retry();
    int ok = covers(2560, 1440, 28);
    ok &= covers(3840, 2160, 20);
    ok &= covers(1920, 1080, 8);
    describe(1);
    assert(strstr(report, "Card, Vendor, OpenGL 4.6"));
    names[0] = names[1] = names[2] = NULL;
    report[0] = 0;
    describe(1);
    if (*report)
        printf("FAIL shutdown: %s\n", report);
    if (!ok || *report)
        return 1;
    puts("screen: letter centres and shutdown passed");
    return 0;
}
