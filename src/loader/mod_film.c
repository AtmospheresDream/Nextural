#include "mod_body.h"
#include "nx_film.h"
#include "nx_state.h"
#include "nx_steps.h"
#include <GL/gl.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>

#ifndef WIDE
#define WIDE 960
#define TALL 540
#define RATE 30
#define LYING 4
#endif
#define STEPS 60
#define SECONDS_MAX 600
#define LIGHT (WIDE * TALL)
#define PICTURE (LIGHT * 3 / 2)
#define PIXELS (LIGHT * 4)
#define FLYING 3
#define QUEUE 4
#define PATIENCE_MS 10000
#define HITS_EVERY 10
#define GUN_COMES 90
#define SETTINGS "mods/test_film_settings.conf"
#ifndef WINDOW_WIDE
#define WINDOW_WIDE 1280
#define WINDOW_TALL 720
#endif
#define RESIZE_AT 10

#define FRAMEBUFFER 0x8D40
#define FRAMEBUFFER_READ 0x8CA8
#define FRAMEBUFFER_DRAW 0x8CA9
#define FRAMEBUFFER_DRAW_BOUND 0x8CA6
#define FRAMEBUFFER_READ_BOUND 0x8CAA
#define FRAMEBUFFER_PICTURE 0x8CE0
#define FRAMEBUFFER_WHOLE 0x8CD5
#define PACK_BUFFER 0x88EB
#define PACK_BUFFER_BOUND 0x88ED
#define STREAM_READ 0x88E1
#define BGRA 0x80E1

typedef BOOL(WINAPI *swap_fn)(HDC);
typedef BOOL(WINAPI *show_fn)(HWND, int);
typedef HANDLE(WINAPI *create_fn)(const char *, DWORD, DWORD, SECURITY_ATTRIBUTES *, DWORD, DWORD, HANDLE);

static swap_fn game_swap;
static create_fn game_create;
static show_fn game_show;

static struct {
    void(APIENTRY *integers)(GLenum, GLint *);
    void(APIENTRY *names)(GLsizei, GLuint *);
    void(APIENTRY *bind)(GLenum, GLuint);
    void(APIENTRY *parameter)(GLenum, GLenum, GLint);
    void(APIENTRY *image)(GLenum, GLint, GLint, GLsizei, GLsizei, GLint, GLenum, GLenum, const void *);
    void(APIENTRY *copy)(GLenum, GLint, GLenum, GLint, GLint, GLsizei, GLsizei, GLint);
    void(APIENTRY *pixels)(GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, void *);
    nx_fn(WINAPI *more)(const char *);
} gl;

static struct {
    void(APIENTRY *frame_names)(GLsizei, GLuint *);
    void(APIENTRY *frame_bind)(GLenum, GLuint);
    void(APIENTRY *frame_texture)(GLenum, GLenum, GLenum, GLuint, GLint);
    GLenum(APIENTRY *frame_whole)(GLenum);
    void(APIENTRY *blit)(GLint, GLint, GLint, GLint, GLint, GLint, GLint, GLint, GLbitfield, GLenum);
    void(APIENTRY *buffer_names)(GLsizei, GLuint *);
    void(APIENTRY *buffer_bind)(GLenum, GLuint);
    void(APIENTRY *buffer_data)(GLenum, ptrdiff_t, const void *, GLenum);
    void(APIENTRY *buffer_read)(GLenum, ptrdiff_t, ptrdiff_t, void *);
} more;

typedef char one_entry_per_name[sizeof gl == 8 * sizeof(nx_fn) && sizeof more == 9 * sizeof(nx_fn) ? 1 : -1];

static struct {
    HGLRC context;
    int on, from, given, hits, watched, gun, gun_since;
    float health;
    GLuint window, small, frames[2], buffers[FLYING];
    GLint size[2], limit;
    int flying[FLYING], hit[FLYING], changing[FLYING], dull[FLYING], next;
} film;

typedef struct {
    enum { SHOW, BEGIN, END, CANCEL } what;
    int times, hits, changing, dull;
    unsigned char *pixels;
} job;

static struct {
    job jobs[QUEUE];
    volatile LONG put, taken;
    HANDLE thread, filled, emptied, piece;
    const char *volatile failed;
    unsigned char *picture;
    int number, count, first, hits, changing, stands, walls, covered, opens, told;
} work;

int nx_film_step(void)
{
    const int *at = (const int *)(uintptr_t)nx_addr_of("game.map_time");
    return at ? *at : 0;
}

static void piece_path(char out[48], int n, const char *end)
{
    snprintf(out, 48, "mods/test_film_%d.%s", n, end);
}

static void drop_piece(void)
{
    char path[48];
    if (!work.piece)
        return;
    CloseHandle(work.piece);
    work.piece = NULL;
    piece_path(path, work.number--, "part");
    nx_file_io.remove_file(NULL, path);
}

static int write_all(const void *data, DWORD len)
{
    DWORD wrote;
    if (WriteFile(work.piece, data, len, &wrote, NULL) && wrote == len)
        return 1;
    work.failed = "the disk is full";
    return 0;
}

static int new_piece(void)
{
    char path[48];
    ULONGLONG since = GetTickCount64();
    piece_path(path, work.number + 1 - LYING, "yuv");
    while (work.number >= LYING && !nx_file_missing(path)) {
        if (GetTickCount64() - since > PATIENCE_MS) {
            work.failed = "nobody reads the pieces";
            return 0;
        }
        Sleep(10);
    }
    piece_path(path, ++work.number, "part");
    nx_file_io.remove_file(NULL, path);
    work.piece = nx_file_create(path);
    if (!work.piece)
        work.failed = "a piece cannot be written";
    return work.piece != NULL;
}

static void close_piece(int last)
{
    char part[48], whole[48];
    int dull = work.walls * 2 > RATE || work.covered * 3 > RATE || (work.stands * 2 > RATE && !work.hits);
    unsigned char tail[2] = {(unsigned char)(work.first | last << 1 | work.changing << 2 | dull << 3 | work.opens << 4), (unsigned char)(work.hits > 255 ? 255 : work.hits)};
    if (!write_all(tail, sizeof tail)) {
        drop_piece();
        return;
    }
    CloseHandle(work.piece);
    work.piece = NULL;
    piece_path(part, work.number, "part");
    piece_path(whole, work.number, "yuv");
    if (!nx_file_io.replace_file(NULL, part, whole))
        work.failed = "a piece cannot be written";
    work.count = work.first = work.hits = work.stands = work.walls = work.covered = 0;
}

static void convert(const unsigned char *from, unsigned char *to)
{
    unsigned char *u = to + LIGHT, *v = u + LIGHT / 4;
    for (int y = 0; y < TALL; y += 2, u += WIDE / 2, v += WIDE / 2) {
        const unsigned char *a = from + (size_t)y * WIDE * 4, *b = a + WIDE * 4;
        unsigned char *up = to + (size_t)y * WIDE, *low = up + WIDE;
        for (int x = 0; x < WIDE; ++x) {
            up[x] = (unsigned char)((4064 * a[4 * x] + 40254 * a[4 * x + 1] + 11966 * a[4 * x + 2] + (16 << 16) + (1 << 15)) >> 16);
            low[x] = (unsigned char)((4064 * b[4 * x] + 40254 * b[4 * x + 1] + 11966 * b[4 * x + 2] + (16 << 16) + (1 << 15)) >> 16);
        }
        for (int x = 0; x < WIDE / 2; ++x) {
            const unsigned char *p = a + (size_t)x * 8, *q = b + (size_t)x * 8;
            int blue = p[0] + p[4] + q[0] + q[4], green = p[1] + p[5] + q[1] + q[5], red = p[2] + p[6] + q[2] + q[6];
            u[x] = (unsigned char)((28785 * blue - 22189 * green - 6596 * red + (128 << 18) + (1 << 17)) >> 18);
            v[x] = (unsigned char)((28784 * red - 26145 * green - 2639 * blue + (128 << 18) + (1 << 17)) >> 18);
        }
    }
}

static void show(int times, int dull)
{
    for (; times > 0 && !work.failed; --times) {
        if (!work.piece && !new_piece())
            return;
        if (!write_all(work.picture, PICTURE))
            return;
        work.stands += (dull & NX_STANDS) != 0;
        work.walls += (dull & NX_FACES_WALL) != 0;
        work.covered += (dull & NX_COVERED) != 0;
        if (++work.count == RATE)
            close_piece(0);
    }
}

static void act(const job *j)
{
    if (j->what == BEGIN || j->what == CANCEL) {
        drop_piece();
        work.count = work.hits = work.stands = work.walls = work.covered = 0;
        work.first = 1;
    } else if (j->what == SHOW) {
        convert(j->pixels, work.picture);
        if (!work.piece)
            work.changing = j->changing, work.opens = (j->dull & NX_OPEN_VIEW) != 0;
        work.hits += j->hits;
        show(j->times, j->dull);
    } else {
        if (!work.piece)
            new_piece();
        while (work.piece && !work.failed && work.count < RATE) {
            if (write_all(work.picture, PICTURE))
                ++work.count;
        }
        if (work.piece && !work.failed)
            close_piece(1);
    }
    if (work.failed)
        drop_piece();
}

static DWORD WINAPI labour(void *nothing)
{
    (void)nothing;
    while (WaitForSingleObject(work.filled, 100) != WAIT_FAILED)
        while (work.taken != work.put) {
            if (!work.failed)
                act(&work.jobs[work.taken % QUEUE]);
            InterlockedIncrement(&work.taken);
            SetEvent(work.emptied);
        }
    return 0;
}

static job *room(void)
{
    while (work.put - work.taken == QUEUE)
        WaitForSingleObject(work.emptied, 100);
    return &work.jobs[work.put % QUEUE];
}

static void hand_over(int what)
{
    room()->what = what;
    InterlockedIncrement(&work.put);
    SetEvent(work.filled);
}

static void stopped(const char *why)
{
    if (!work.told++)
        nx_log("test run: film stopped: %s", why);
    if (film.on)
        hand_over(CANCEL);
    film.on = 0;
}

void nx_film_forget(void *context)
{
    if (context != film.context)
        return;
    if (film.on)
        stopped("the graphics context changed");
    memset(&film, 0, sizeof film);
}

static int current(void)
{
    HGLRC now = wglGetCurrentContext();
    if (!now || (film.context && film.context != now)) {
        nx_film_forget(film.context);
        return 0;
    }
    film.context = now;
    return 1;
}

static int look_up(HMODULE lib)
{
    static const char *const names[] = {"glGetIntegerv", "glGenTextures",    "glBindTexture", "glTexParameteri",
                                        "glTexImage2D",  "glCopyTexImage2D", "glReadPixels",  "wglGetProcAddress"};
    static const char *const others[] = {"glGenFramebuffersEXT",        "glBindFramebufferEXT", "glFramebufferTexture2DEXT",
                                         "glCheckFramebufferStatusEXT", "glBlitFramebufferEXT", "glGenBuffersARB",
                                         "glBindBufferARB",             "glBufferDataARB",      "glGetBufferSubDataARB"};
    static const char *const newer[] = {"glGenFramebuffers",        "glBindFramebuffer", "glFramebufferTexture2D",
                                        "glCheckFramebufferStatus", "glBlitFramebuffer", "glGenBuffers",
                                        "glBindBuffer",             "glBufferData",      "glGetBufferSubData"};
    nx_fn found[NX_COUNT(others)];
    const char *version = (const char *)glGetString(GL_VERSION);
    if (!version || strncmp(version, "2.1", 3) < 0)
        return 0;
    const char *extensions = (const char *)glGetString(GL_EXTENSIONS);
    int ext = nx_gl_has(extensions, "GL_EXT_framebuffer_object") && nx_gl_has(extensions, "GL_EXT_framebuffer_blit");
    int core = version[0] >= '3' || nx_gl_has(extensions, "GL_ARB_framebuffer_object");
    int arb = nx_gl_has(extensions, "GL_ARB_vertex_buffer_object");
    if (!ext && !core)
        return 0;
    for (size_t i = 0; i < NX_COUNT(names); ++i)
        if (!lib || !(found[i] = (nx_fn)GetProcAddress(lib, names[i])))
            return 0;
    memcpy(&gl, found, sizeof gl);
    for (size_t i = 0; i < NX_COUNT(others); ++i) {
        found[i] = (i < 5 ? ext : arb) ? gl.more(others[i]) : NULL;
        if ((uintptr_t)found[i] + 1 <= 4 && (i >= 5 || core))
            found[i] = gl.more(newer[i]);
        if ((uintptr_t)found[i] + 1 <= 4)
            return 0;
    }
    memcpy(&more, found, sizeof more);
    return 1;
}

static void texture(GLuint name, GLenum filter)
{
    gl.bind(GL_TEXTURE_2D, name);
    gl.parameter(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, (GLint)filter);
    gl.parameter(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, (GLint)filter);
}

static int prepare(void)
{
    if (film.limit < 0)
        return 0;
    if (film.window)
        return 1;
    film.limit = -1;
    if (!look_up(GetModuleHandleW(L"opengl32.dll")))
        return 0;
    gl.integers(GL_MAX_TEXTURE_SIZE, &film.limit);
    GLint bound = 0;
    gl.integers(PACK_BUFFER_BOUND, &bound);
    gl.names(1, &film.small);
    more.frame_names(2, film.frames);
    more.buffer_names(FLYING, film.buffers);
    for (int i = 0; i < FLYING; ++i) {
        more.buffer_bind(PACK_BUFFER, film.buffers[i]);
        more.buffer_data(PACK_BUFFER, PIXELS, NULL, STREAM_READ);
    }
    more.buffer_bind(PACK_BUFFER, (GLuint)bound);
    gl.names(1, &film.window);
    return film.window != 0;
}

static void fit(const GLint view[4], int *wide, int *tall)
{
    *wide = WIDE;
    *tall = TALL;
    if ((LONGLONG)view[2] * TALL >= (LONGLONG)view[3] * WIDE)
        *tall = (int)((LONGLONG)WIDE * view[3] / view[2]);
    else
        *wide = (int)((LONGLONG)TALL * view[2] / view[3]);
}

static int scale(const GLint view[4])
{
    int wide, tall;
    fit(view, &wide, &tall);
    int left = (WIDE - wide) / 2, low = (TALL - tall) / 2, fits = 1;
    texture(film.window, GL_LINEAR);
    gl.copy(GL_TEXTURE_2D, 0, GL_RGBA8, view[0], view[1], view[2], view[3], 0);
    if (glGetError() != GL_NO_ERROR)
        return 0;
    if (film.size[0] != view[2] || film.size[1] != view[3]) {
        void *black = calloc(1, PIXELS);
        texture(film.small, GL_LINEAR);
        gl.image(GL_TEXTURE_2D, 0, GL_RGBA8, WIDE, TALL, 0, BGRA, GL_UNSIGNED_BYTE, black);
        free(black);
        for (int i = 0; i < 2; ++i) {
            more.frame_bind(FRAMEBUFFER, film.frames[i]);
            more.frame_texture(FRAMEBUFFER, FRAMEBUFFER_PICTURE, GL_TEXTURE_2D, i ? film.small : film.window, 0);
            fits &= more.frame_whole(FRAMEBUFFER) == FRAMEBUFFER_WHOLE;
        }
        if (glGetError() != GL_NO_ERROR || !fits)
            return 0;
        film.size[0] = view[2];
        film.size[1] = view[3];
    }
    more.frame_bind(FRAMEBUFFER_READ, film.frames[0]);
    more.frame_bind(FRAMEBUFFER_DRAW, film.frames[1]);
    more.blit(0, 0, view[2], view[3], left, low + tall, left + wide, low, GL_COLOR_BUFFER_BIT, GL_LINEAR);
    more.frame_bind(FRAMEBUFFER, film.frames[1]);
    more.buffer_bind(PACK_BUFFER, film.buffers[film.next]);
    gl.pixels(0, 0, WIDE, TALL, BGRA, GL_UNSIGNED_BYTE, NULL);
    return glGetError() == GL_NO_ERROR;
}

static int land(int i)
{
    if (!film.flying[i])
        return 1;
    job *j = room();
    more.buffer_bind(PACK_BUFFER, film.buffers[i]);
    more.buffer_read(PACK_BUFFER, 0, PIXELS, j->pixels);
    if (glGetError() != GL_NO_ERROR)
        return 0;
    j->times = film.flying[i];
    j->hits = film.hit[i];
    j->changing = film.changing[i];
    j->dull = film.dull[i];
    film.flying[i] = 0;
    hand_over(SHOW);
    return 1;
}

static int drain(void)
{
    for (int i = 0; i < FLYING; ++i)
        if (!land((film.next + i) % FLYING))
            return 0;
    return 1;
}

static void read_window(const GLint view[4], int times)
{
    static size_t capacity;
    static unsigned char *pixels;
    if (!nx_screen_read(&pixels, &capacity, view[0], view[1], view[2], view[3])) {
        stopped("the picture cannot be read");
        return;
    }
    int wide, tall;
    fit(view, &wide, &tall);
    job *j = room();
    memset(j->pixels, 0, PIXELS);
    for (int y = 0; y < tall; ++y) {
        int row = view[3] - 1 - (2 * y + 1) * view[3] / (2 * tall);
        unsigned char *out = j->pixels + 4 * (((TALL - tall) / 2 + y) * WIDE + (WIDE - wide) / 2);
        for (int x = 0; x < wide; ++x, out += 4) {
            int column = (2 * x + 1) * view[2] / (2 * wide);
            const unsigned char *p = pixels + 4 * (row * view[2] + column);
            out[0] = p[2];
            out[1] = p[1];
            out[2] = p[0];
        }
    }
    j->times = times;
    j->hits = film.hits;
    j->changing = nx_film_step() - film.gun_since < GUN_COMES;
    j->dull = nx_steps_dull();
    film.hits = 0;
    hand_over(SHOW);
}

static void picture(int times)
{
    if (!current())
        return;
    GLint view[4] = {0}, bound = 0, draw = 0, read = 0, buffer = 0, row = 0;
    glGetIntegerv(GL_VIEWPORT, view);
    if (view[2] <= 0 || view[3] <= 0) {
        film.given -= times;
        return;
    }
    glGetIntegerv(GL_PACK_ROW_LENGTH, &row);
    if (row || view[2] > 8192 || view[3] > 8192) {
        stopped("the picture cannot be read");
        return;
    }
    while (glGetError() != GL_NO_ERROR)
        ;
    if (!prepare()) {
        read_window(view, times);
        return;
    }
    gl.integers(GL_TEXTURE_BINDING_2D, &bound);
    gl.integers(FRAMEBUFFER_DRAW_BOUND, &draw);
    gl.integers(FRAMEBUFFER_READ_BOUND, &read);
    gl.integers(PACK_BUFFER_BOUND, &buffer);
    int at = film.next, ok = land(at);
    int fits = ok && !draw && view[2] <= film.limit && view[3] <= film.limit && WIDE <= film.limit && scale(view);
    if (fits) {
        film.flying[at] = times;
        film.hit[at] = film.hits;
        film.changing[at] = nx_film_step() - film.gun_since < GUN_COMES;
        film.dull[at] = nx_steps_dull();
        film.hits = 0;
        film.next = (at + 1) % FLYING;
    } else if (ok) {
        ok = drain();
        film.limit = -1;
    }
    more.buffer_bind(PACK_BUFFER, (GLuint)buffer);
    more.frame_bind(FRAMEBUFFER_READ, (GLuint)read);
    more.frame_bind(FRAMEBUFFER_DRAW, (GLuint)draw);
    gl.bind(GL_TEXTURE_2D, (GLuint)bound);
    if (!ok)
        stopped("the picture cannot be read");
    else if (!fits)
        read_window(view, times);
}

static void watch_fights(int step)
{
    static nx_game_ent all[2048];
    if (step / HITS_EVERY == film.watched)
        return;
    film.watched = step / HITS_EVERY;
    float sum = 0;
    size_t n = nx.api.find(nx.api.ctx, "*", all, NX_COUNT(all));
    for (size_t i = 0; i < n; ++i) {
        const char *kind = nx.api.ent_kind(nx.api.ctx, all[i].index);
        double hp = 0;
        if (kind && (!strncmp(kind, "beast_", 6) || nx_gamedata_beast(kind)) &&
            nx.api.ent_alive(nx.api.ctx, all[i].index) && nx.api.ent_hp(nx.api.ctx, all[i].index, &hp) && hp > 0)
            sum += (float)hp;
    }
    film.hits += sum < film.health - 0.5f;
    film.health = sum;
}

static void watch_gun(int step)
{
    uint32_t ammo = nx_addr_of("player.ammo");
    int gun = ammo ? *(const int *)(uintptr_t)(ammo - GUN_BEFORE_AMMO) : 0;
    if (gun != film.gun && film.gun >= 0)
        film.gun_since = step;
    film.gun = gun;
}

static void take(void)
{
    int step = nx_film_step();
    if (work.failed) {
        stopped(work.failed);
        return;
    }
    watch_fights(step);
    watch_gun(step);
    int due = (step - film.from) * RATE / STEPS + 1 - film.given;
    if (due <= 0)
        return;
    if (film.given + due > SECONDS_MAX * RATE) {
        stopped("ten minutes are over");
        return;
    }
    film.given += due;
    picture(due);
}

static BOOL WINAPI on_show(HWND window, int how)
{
    return how == SW_MINIMIZE || how == SW_SHOWMINIMIZED ? TRUE : game_show(window, how);
}

static void resize(HWND window)
{
    RECT desk, place = {0, 0, WINDOW_WIDE, WINDOW_TALL};
    LONG style = GetWindowLongA(window, GWL_STYLE) | WS_CAPTION | WS_THICKFRAME;
    if (!GetWindowRect(GetDesktopWindow(), &desk) || !AdjustWindowRectEx(&place, (DWORD)style, FALSE, 0))
        return;
    int wide = place.right - place.left, tall = place.bottom - place.top;
    int left = desk.left + (desk.right - desk.left - wide) / 2, top = desk.top + (desk.bottom - desk.top - tall) / 2;
    SetWindowLongA(window, GWL_STYLE, style);
    SetWindowPos(window, NULL, left, top < desk.top ? desk.top : top, wide, tall, SWP_NOZORDER | SWP_FRAMECHANGED);
}

static BOOL WINAPI on_swap(HDC device)
{
    static int seen;
    if (seen < RESIZE_AT && ++seen == RESIZE_AT)
        resize(WindowFromDC(device));
    if (film.on && nx_main_thread())
        take();
    return game_swap(device);
}

static HANDLE WINAPI on_create(const char *path, DWORD access, DWORD share, SECURITY_ATTRIBUTES *rights, DWORD how,
                               DWORD flags, HANDLE like)
{
    const char *name = path;
    for (const char *at = path; at && *at; ++at)
        if (*at == '/' || *at == '\\')
            name = at + 1;
    if (access & GENERIC_WRITE && name && !_stricmp(name, "settings.conf"))
        path = SETTINGS;
    return game_create(path, access, share, rights, how, flags, like);
}

void nx_film_own_settings(void)
{
    if (game_create)
        return;
    nx_file_io.remove_file(NULL, SETTINGS);
    nx_fn was = nx_swap_import("CreateFileA", (nx_fn)on_create);
    memcpy(&game_create, &was, sizeof was);
}

void nx_film_open(void)
{
    nx_fn was;
    nx_film_own_settings();
    was = nx_swap_import("ShowWindow", (nx_fn)on_show);
    memcpy(&game_show, &was, sizeof was);
    work.picture = calloc(1, PICTURE);
    work.filled = CreateEventA(NULL, FALSE, FALSE, NULL);
    work.emptied = CreateEventA(NULL, FALSE, FALSE, NULL);
    for (int i = 0; i < QUEUE; ++i)
        if (!(work.jobs[i].pixels = malloc(PIXELS)))
            work.failed = "there is not enough memory";
    if (!work.picture || !work.filled || !work.emptied)
        work.failed = "there is not enough memory";
    was = nx_swap_import("SwapBuffers", (nx_fn)on_swap);
    memcpy(&game_swap, &was, sizeof was);
    if (!work.failed)
        work.thread = CreateThread(NULL, 0, labour, NULL, 0, NULL);
    if (!work.thread)
        work.failed = work.failed ? work.failed : "there is not enough memory";
}

void nx_film_begin(void)
{
    work.told = 0;
    if (work.failed || !game_swap) {
        stopped(work.failed ? work.failed : "the game draws in another way");
        return;
    }
    current();
    memset(film.flying, 0, sizeof film.flying);
    film.from = nx_film_step();
    film.given = film.hits = film.watched = 0;
    film.health = 0;
    film.gun = -1;
    film.gun_since = -GUN_COMES;
    hand_over(BEGIN);
    film.on = 1;
}

void nx_film_end(void)
{
    if (!film.on || !current())
        return;
    GLint buffer = 0;
    if (film.window) {
        while (glGetError() != GL_NO_ERROR)
            ;
        gl.integers(PACK_BUFFER_BOUND, &buffer);
        int ok = drain();
        more.buffer_bind(PACK_BUFFER, (GLuint)buffer);
        if (!ok) {
            stopped("the picture cannot be read");
            return;
        }
    }
    hand_over(END);
    while (work.taken != work.put)
        WaitForSingleObject(work.emptied, 100);
    if (work.failed)
        stopped(work.failed);
    film.on = 0;
}
