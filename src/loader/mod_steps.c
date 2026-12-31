#include "nx_engine.h"
#include "nx_hand.h"
#include "nx_state.h"
#include "nx_steps.h"
#include "nx_menu.h"
#include <math.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>

#define ANSWERS "mods/test_steps.log"
#define KEYS_LOG "mods/test_keys.log"
#define AGAIN "mods/test_again.log"
#define AGAIN_MAX (1 << 25)
#define STRAYED 24.0f
#define SHOWN 16
#define HUNTER_CHEST 90
#define ORDERS_MAX (1 << 18)
#define POINTS_MAX 1024
#define SKIPPED_MAX 32
#define PI 3.14159265f

#define TOP_SPEED 14.5f
#define WALK_SPEED 15.5f
#define RUN_SPEED 28.0f
#define AIR_SPEED 30.0f
#define GRAVITY 0.6f
#define CARRIED 200.0f
#define BRAKING 0.15f
#define KEPT 0.92f
#define EYE 141.0f
#define FOE_RANGE 1500
#define LEDGE 96.0f
#define VERSION 6
#define SHUNS_MAX 32
#define SETTLE 8
#define REST 20
#define TAP 4
#define TURN_AT_ONCE 0.15f
#define GONE_MS 60000
#define NEAR_WALL 200.0f
#define ASIDE 0.3f
#define RESTS 3.0f
#define RESTING 0.03f
#define OPENS 520.0f
#define COVERS 170.0f
#define GUARDED 165.0f
#define HEAVY_NEAR 1400.0f
#define PAIN 45

typedef struct {
    float x, y, z;
} vec;

typedef enum { RUNNING, DONE, STUCK, FELL, LATE, DIED, BAD, SENT, ASTRAY } outcome;
static const char *const outcome_names[] = {"running", "done", "stuck", "fell", "late", "died", "bad", "sent", "astray"};

enum { FORWARD, BACK, LEFT, RIGHT, JUMP, USE, KICK, HEAL, RUN, DUCK, GUNS, LAUNCHER = 4, KEYS = GUNS + 5 };
enum { FIRE = KEYS, ALT, CONTROLS };
static const struct {
    const char *name;
    int usual;
} bindings[KEYS] = {{"k_up ", 'W'}, {"k_down ", 'S'}, {"k_left ", 'A'}, {"k_right ", 'D'}, {"k_jump ", VK_SPACE},
                        {"k_use ", 'E'}, {"k_kick ", 'Q'}, {"k_hp ", VK_TAB}, {"k_run ", VK_LSHIFT}, {"k_crouch ", 'C'}, {"k_gun4 ", '4'}, {"k_gun3 ", '3'}, {"k_gun2 ", '2'}, {"k_gun7 ", '7'}, {"k_gun6 ", '6'}};
static const struct {
    int id, loaded;
} guns[KEYS - GUNS] = {{4, 4}, {3, 0}, {2, 5}, {7, 7}, {6, 6}};

typedef LRESULT(WINAPI *dispatch_fn)(const MSG *);
typedef BOOL(WINAPI *cursor_fn)(POINT *);
typedef HMODULE(WINAPI *library_fn)(const char *);
typedef BOOL(WINAPI *swap_fn)(HDC);
typedef BOOL(WINAPI *peek_fn)(MSG *, HWND, UINT, UINT, UINT);
typedef void(__fastcall *stand_fn)(void *player, float x, float y, float z);
static dispatch_fn game_dispatch;
static dispatch_fn play_dispatch;
static cursor_fn game_cursor;
static library_fn game_library;
static swap_fn game_swap;
static peek_fn game_peek;
static HWND window;
static POINT cursor;
static int cursor_set;

static int code[KEYS], held[CONTROLS], tapped[CONTROLS];
static uint32_t skipped[SKIPPED_MAX];
static nx_hand hand;

static struct {
    int route, over, told;
    char *text, *next;
    ULONGLONG heard;
    int count, began, last, elapsed;
    char verb[8];
    float level;
    vec points[POINTS_MAX];
    int point_count, point, limit;
    char until[8];
    vec at, before, speed, from;
    float nearest, health, target_health, lowest, hurt, blow;
    float keep, fills[2];
    int hit;
    int progress, phase, settled, shots, carried;
    uint32_t target;
    int target_since, skips, gun;
    int fast, kept_keys, holds, handed, shuns;
    vec shunned[SHUNS_MAX][2];
    int begins;
    char *record;
} run;

static vec sub(vec a, vec b)
{
    return (vec){a.x - b.x, a.y - b.y, a.z - b.z};
}

static float flat(vec a)
{
    return sqrtf(a.x * a.x + a.z * a.z);
}

static uint8_t *player(void)
{
    uint64_t ptr = 0;
    nx_game_ent me;
    if (!nx.api.player_get || !nx.api.player_get(nx.api.ctx, &me) || nx_game_call("ent.by_id", &me.index, 1, &ptr))
        return NULL;
    return (uint8_t *)(uintptr_t)(uint32_t)ptr;
}

static void *player_field(const char *id, size_t len)
{
    uint32_t offset = nx_addr_of(id);
    uint8_t *me = offset ? player() : NULL;
    return me && nx_mem_readable(me + offset, (uint32_t)len) ? me + offset : NULL;
}

static int number(const char *id, int index)
{
    const int *at = (const int *)(uintptr_t)nx_addr_of(id);
    return at ? at[index] : 0;
}

static float decimal(const char *id)
{
    const float *at = player_field(id, 4);
    return at ? *at : 0;
}

static void tell(UINT message, WPARAM w, LPARAM l)
{
    MSG m = {0};
    m.hwnd = window;
    m.message = message;
    m.wParam = w;
    m.lParam = l;
    if (m.hwnd && game_dispatch)
        game_dispatch(&m);
}

static void press(int control, int down)
{
    if (held[control] == down)
        return;
    held[control] = down;
    if (control == FIRE) {
        tell(down ? WM_LBUTTONDOWN : WM_LBUTTONUP, down ? MK_LBUTTON : 0, 0);
        return;
    }
    if (control == ALT) {
        tell(down ? WM_RBUTTONDOWN : WM_RBUTTONUP, down ? MK_RBUTTON : 0, 0);
        return;
    }
    static const int buttons[][2] = {{0, 0}, {WM_LBUTTONDOWN, WM_LBUTTONUP}, {WM_RBUTTONDOWN, WM_RBUTTONUP},
                                     {0, 0}, {WM_MBUTTONDOWN, WM_MBUTTONUP}};
    int key = code[control];
    if (key > 0 && key < 5 && buttons[key][0]) {
        tell((UINT)buttons[key][!down], 0, 0);
        return;
    }
    LPARAM extended = key == VK_RCONTROL || key == VK_RMENU ? 1 << 24 : 0;
    UINT scan = key == VK_RSHIFT ? 0x36 : key == VK_LSHIFT ? 0x2A : MapVirtualKeyA((UINT)key, 0);
    if (key >= VK_LSHIFT && key <= VK_RMENU)
        key = VK_SHIFT + (key - VK_LSHIFT) / 2;
    tell(down ? WM_KEYDOWN : WM_KEYUP, (WPARAM)key,
         (LPARAM)(1 | scan << 16 | (down ? 0u : 0xC0000000u)) | extended);
}

static void tap(int control)
{
    press(control, 0);
    press(control, 1);
    tapped[control] = TAP;
}

static void release_but(int tapped_since)
{
    for (int i = 0; i < CONTROLS; ++i) {
        if (tapped[i] >= tapped_since)
            continue;
        press(i, 0);
        tapped[i] = 0;
    }
}

static void release(void)
{
    release_but(TAP + 1);
}

static LRESULT WINAPI on_dispatch(const MSG *m)
{
    int typed = m->message >= WM_KEYFIRST && m->message <= WM_KEYLAST;
    int pointed = m->message >= WM_MOUSEFIRST && m->message <= WM_MOUSELAST;
    if (typed || pointed || m->message == WM_INPUT || m->message == WM_NCMOUSEMOVE)
        return 0;
    return game_dispatch(m);
}

static BOOL WINAPI on_cursor_get(POINT *at)
{
    if (!cursor_set)
        return game_cursor(at);
    *at = cursor;
    return TRUE;
}

static BOOL WINAPI on_cursor_set(int x, int y)
{
    cursor.x = x;
    cursor.y = y;
    cursor_set = 1;
    return TRUE;
}

static BOOL WINAPI on_clip(const RECT *area)
{
    (void)area;
    return TRUE;
}

static HMODULE WINAPI on_library(const char *name)
{
    if (name && !_strnicmp(name, "xinput", 6)) {
        SetLastError(ERROR_MOD_NOT_FOUND);
        return NULL;
    }
    return game_library(name);
}

static BOOL WINAPI on_swap(HDC device)
{
    static unsigned shown;
    window = WindowFromDC(device);
    return run.fast && ++shown % SHOWN ? TRUE : game_swap(device);
}

nx_fn nx_swap_import(const char *name, nx_fn with)
{
    uint8_t *base = (uint8_t *)GetModuleHandleW(NULL);
    const IMAGE_NT_HEADERS32 *head = (const void *)(base + ((const IMAGE_DOS_HEADER *)base)->e_lfanew);
    const IMAGE_DATA_DIRECTORY *where = &head->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT];
    if (!where->VirtualAddress)
        return NULL;
    for (const IMAGE_IMPORT_DESCRIPTOR *lib = (const void *)(base + where->VirtualAddress); lib->Name; ++lib) {
        const DWORD *names = (const DWORD *)(base + lib->OriginalFirstThunk);
        nx_fn *slots = (nx_fn *)(void *)(base + lib->FirstThunk);
        for (size_t i = 0; lib->OriginalFirstThunk && names[i]; ++i) {
            DWORD old;
            if (names[i] & IMAGE_ORDINAL_FLAG32 || strcmp((const char *)base + names[i] + 2, name))
                continue;
            nx_fn was = slots[i];
            if (!VirtualProtect(&slots[i], sizeof *slots, PAGE_READWRITE, &old))
                return NULL;
            slots[i] = with;
            VirtualProtect(&slots[i], sizeof *slots, old, &old);
            return was;
        }
    }
    return NULL;
}

static BOOL WINAPI on_peek(MSG *m, HWND from, UINT first, UINT last, UINT how)
{
    BOOL got = game_peek(m, from, first, last, how);
    if (!got) {
        nx_session_idle();
        nx_test_run_idle();
    }
    return got;
}

int nx_steps_begun(void) { return run.count > 0 && strcmp(run.verb, "from"); }

int nx_steps_idle_hook(void)
{
    if (!game_peek) {
        nx_fn was = nx_swap_import("PeekMessageA", (nx_fn)on_peek);
        memcpy(&game_peek, &was, sizeof was);
    }
    return game_peek != NULL;
}

enum { FREE_KEY, RELEASED_KEY, CHAT_KEY };
static struct {
    LPARAM press;
    int state;
} play_keys[256];

static void release_controls(const MSG *m)
{
    MSG up = *m;
    up.message = WM_KEYUP;
    for (unsigned i = 0; i < NX_COUNT(play_keys); ++i) {
        if (!play_keys[i].press)
            continue;
        up.wParam = i >= VK_LSHIFT && i <= VK_RMENU ? VK_SHIFT + (i - VK_LSHIFT) / 2 : i;
        up.lParam = play_keys[i].press | 0xc0000000u;
        play_dispatch(&up);
        play_keys[i].press = 0;
        play_keys[i].state = RELEASED_KEY;
    }
    static const UINT buttons[] = {WM_LBUTTONUP, WM_RBUTTONUP, WM_MBUTTONUP, WM_XBUTTONUP, WM_XBUTTONUP};
    for (unsigned i = 0; i < NX_COUNT(buttons); ++i) {
        up.message = buttons[i];
        up.wParam = i < 3 ? 0 : (i - 2) << 16;
        up.lParam = 0;
        play_dispatch(&up);
    }
}

static LRESULT WINAPI play_input(const MSG *m)
{
    static int skip_char;
    UINT msg = m->message;
    int down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    if ((down || msg == WM_KEYUP || msg == WM_SYSKEYUP) && m->wParam < NX_COUNT(play_keys)) {
        unsigned k = (unsigned)m->wParam;
        if (k == VK_SHIFT)
            k = ((m->lParam >> 16) & 255) == 0x36 ? VK_RSHIFT : VK_LSHIFT;
        else if (k == VK_CONTROL || k == VK_MENU)
            k = VK_LCONTROL + (k - VK_CONTROL) * 2 + ((m->lParam >> 24) & 1);
        if (!down) {
            play_keys[k].press = 0;
            play_keys[k].state = FREE_KEY;
            return play_dispatch(m);
        }
        int repeat = (m->lParam & (1u << 30)) != 0;
        if (!repeat)
            play_keys[k].state = FREE_KEY;
        if (k == VK_ESCAPE && !repeat && nx_menu_visit_escape())
            return 0;
        if ((k == VK_PRIOR || k == VK_NEXT) && msg == WM_KEYDOWN && nx_players_scroll(k == VK_PRIOR))
            return 0;
        if (!nx_chat_typing() && !repeat && msg == WM_KEYDOWN && nx_chat_begin((int)k)) {
            release_controls(m);
            play_keys[k].state = RELEASED_KEY;
        }
        skip_char = play_keys[k].state == RELEASED_KEY || (play_keys[k].state == CHAT_KEY && !nx_chat_typing());
        if (skip_char)
            return 0;
        if (nx_chat_typing()) {
            play_keys[k].state = CHAT_KEY;
            if (k == VK_ESCAPE || k == VK_RETURN || k == VK_BACK) {
                nx_chat_edit((int)k);
                skip_char = 1;
            } else if (k == VK_PRIOR || k == VK_NEXT)
                nx_chat_scroll(k == VK_PRIOR);
            return 0;
        }
        play_keys[k].press = m->lParam;
    }
    if (msg == WM_CHAR && skip_char) {
        skip_char = 0;
        return 0;
    }
    if (nx_chat_typing()) {
        if (msg == WM_INPUT)
            return DefWindowProcA(m->hwnd, msg, m->wParam, m->lParam);
        if (msg == WM_CHAR && m->wParam >= 32 && m->wParam <= 126)
            nx_chat_edit((int)m->wParam);
        if ((msg >= WM_KEYFIRST && msg <= WM_KEYLAST) || (msg >= WM_MOUSEFIRST && msg <= WM_MOUSELAST))
            return 0;
    }
    return play_dispatch(m);
}

void nx_steps_background(void)
{
    static int asked;
    if (!play_dispatch && !nx.ctx->test_run) {
        nx_fn was = nx_swap_import("DispatchMessageA", (nx_fn)play_input);
        memcpy(&play_dispatch, &was, sizeof was);
    }
    if (asked)
        return;
    asked = 1;
    nx_log("network: the session %s while the game's window is not in front",
           nx_steps_idle_hook() ? "goes on" : "stops");
}

static void every_step(void)
{
    int *mode = (int *)(uintptr_t)nx_addr_of("video.step_mode"), *leaves = (int *)(uintptr_t)nx_addr_of("video.leaves_out");
    if (mode && leaves) {
        *mode = 1;
        *leaves = 0;
    }
}

static VOID WINAPI on_sleep(DWORD time)
{
    if (!run.fast || !nx_main_thread())
        Sleep(time);
}

static BOOL WINAPI on_timer(HANDLE timer, const LARGE_INTEGER *due, LONG period, PTIMERAPCROUTINE call, void *with, BOOL wake)
{
    LARGE_INTEGER soon = {.QuadPart = -1};
    return SetWaitableTimer(timer, run.fast && nx_main_thread() ? &soon : due, period, call, with, wake);
}

static void hurry(int fast)
{
    static int swapped;
    if (fast && !swapped)
        swapped = nx_swap_import("Sleep", (nx_fn)on_sleep) && nx_swap_import("SetWaitableTimer", (nx_fn)on_timer);
    run.fast = fast && swapped;
}

static void take_input(void)
{
    nx_fn was;
    was = nx_swap_import("DispatchMessageA", (nx_fn)on_dispatch);
    memcpy(&game_dispatch, &was, sizeof was);
    was = nx_swap_import("GetCursorPos", (nx_fn)on_cursor_get);
    memcpy(&game_cursor, &was, sizeof was);
    was = nx_swap_import("LoadLibraryA", (nx_fn)on_library);
    memcpy(&game_library, &was, sizeof was);
    was = nx_swap_import("SwapBuffers", (nx_fn)on_swap);
    memcpy(&game_swap, &was, sizeof was);
    nx_swap_import("SetCursorPos", (nx_fn)on_cursor_set);
    nx_swap_import("ClipCursor", (nx_fn)on_clip);
    nx_log("test run: the game's own mouse and keyboard are %s",
           game_dispatch && game_cursor && game_library && game_swap ? "off" : "NOT off");
}

static void read_bindings(void)
{
    static char text[1 << 16];
    for (int i = 0; i < KEYS; ++i)
        code[i] = bindings[i].usual;
    nx_settings_text(text, sizeof text);
    for (char *line = text; line; line = strchr(line, '\n')) {
        line += *line == '\n';
        if (strncmp(line, "SETK ", 5))
            continue;
        for (int i = 0; i < KEYS; ++i) {
            size_t n = strlen(bindings[i].name);
            int key = strncmp(line + 5, bindings[i].name, n) ? 0 : atoi(line + 5 + n);
            if (key > 0 && key < 256)
                code[i] = key;
        }
    }
}

void nx_steps_hold(void) { run.holds = 1; }

void nx_steps_open(int route)
{
    memset(&run, 0, sizeof run);
    run.route = route;
    run.heard = GetTickCount64();
    take_input();
    read_bindings();
    if (route) {
        nx_file_io.remove_file(NULL, ANSWERS);
        nx_file_io.remove_file(NULL, KEYS_LOG);
    }
}

void nx_steps_awake(int playing)
{
    const uint8_t *inactive = (const uint8_t *)(uintptr_t)nx_addr_of("window.inactive");
    int *menu = (int *)(uintptr_t)nx_addr_of("menu.open");
    if (inactive && *inactive) {
        for (int i = 0; i < CONTROLS; ++i)
            held[i] = 1;
        release();
        tell(WM_ACTIVATE, WA_ACTIVE, 0);
    }
    if (playing && menu && *menu)
        *menu = 0;
}

static float wrapped(float a)
{
    while (a > PI)
        a -= 2 * PI;
    while (a < -PI)
        a += 2 * PI;
    return a;
}

static float limited(float v, float most)
{
    return v > most ? most : v < -most ? -most : v;
}

static float nearer(float goal, float turn, float most)
{
    return fabsf(turn) <= most ? goal : goal - turn + limited(turn, most);
}

static void turn_by_hand(float yaw, float pitch, int mode, float slack)
{
    float *yaws = player_field("player.yaw", 4), *pitches = player_field("player.pitch", 4);
    int left, up;
    if (!yaws || !pitches)
        return;
    nx_hand_move(&hand, *yaws, *pitches, yaw, limited(pitch, 1.4f), mode, slack, &left, &up);
    *yaws = wrapped(*yaws + (float)left * NX_HAND_COUNT);
    *pitches = limited(*pitches + (float)up * NX_HAND_COUNT, 1.5f);
}

static void steer(vec want, int run_key);

static void look(float yaw, float pitch)
{
    float *yaws = player_field("player.yaw", 4), *pitches = player_field("player.pitch", 4);
    if (run.handed) {
        turn_by_hand(yaw, pitch, NX_HAND_LOOK, 0.03f);
        return;
    }
    float most = run.kept_keys && strcmp(run.verb, "again") ? TURN_AT_ONCE : 2 * PI;
    if (yaws)
        *yaws = nearer(yaw, wrapped(yaw - *yaws), most);
    if (pitches)
        *pitches = nearer(limited(pitch, 1.5f), limited(pitch, 1.5f) - *pitches, most);
}

void nx_steps_view(float view[2])
{
    view[0] = decimal("player.yaw");
    view[1] = decimal("player.pitch");
}

void nx_steps_look(float yaw, float pitch) { look(yaw, pitch); }

static void look_at(vec to)
{
    vec way = sub(to, run.at);
    way.y -= EYE;
    look(atan2f(-way.x, -way.z), atan2f(way.y, flat(way)));
}

static void face(vec way)
{
    look(atan2f(-way.x, -way.z), 0);
}

static void push(float x, float z, vec ahead)
{
    if (run.handed) {
        if (x * x + z * z > 0.16f)
            face(ahead);
        steer((vec){run.speed.x * KEPT + x, 0, run.speed.z * KEPT + z}, held[RUN]);
        return;
    }
    int on = x * x + z * z > 0.16f, back = on && x * ahead.x + z * ahead.z < 0;
    if (on)
        face(back ? (vec){-x, 0, -z} : (vec){x, 0, z});
    press(FORWARD, on && !back);
    press(BACK, back);
}

static void toward(vec to, float speed)
{
    vec way = sub(to, run.at);
    float gap = flat(way);
    if (gap < 1)
        gap = 1;
    push(way.x / gap * speed - run.speed.x * KEPT, way.z / gap * speed - run.speed.z * KEPT, way);
}

static vec leg(void)
{
    return sub(run.points[run.point], run.point ? run.points[run.point - 1] : run.from);
}

static float corner(void)
{
    if (run.point + 1 >= run.point_count)
        return 0;
    vec here = run.points[run.point];
    vec in = leg();
    vec out = sub(run.points[run.point + 1], here);
    float long_in = flat(in), long_out = flat(out);
    if (long_in < 1 || long_out < 1)
        return TOP_SPEED;
    float along = (in.x * out.x + in.z * out.z) / (long_in * long_out);
    float ease = (1 + along) / 2;
    return TOP_SPEED * (ease < 0.2f ? 0.2f : ease);
}

static outcome blocked(int still)
{
    static const struct {
        int after, control;
    } tries[] = {{20, USE}, {45, KICK}, {70, JUMP}, {100, USE}, {130, JUMP}, {160, KICK}, {200, JUMP}, {250, USE}};
    if (run.phase < (int)NX_COUNT(tries) && still >= tries[run.phase].after) {
        face(sub(run.points[run.point], run.at));
        tap(tries[run.phase++].control);
    }
    return still > 330 ? STUCK : RUNNING;
}

static outcome go(void)
{
    vec to = run.points[run.point];
    vec way = sub(to, run.at);
    float gap = flat(way);
    int final = run.point + 1 == run.point_count;
    float reach = final ? 24.0f : 48.0f;
    if (gap < reach && fabsf(way.y) < 120) {
        if (!final) {
            ++run.point;
            run.nearest = 1e30f;
            return RUNNING;
        }
        push(-run.speed.x, -run.speed.z, leg());
        if (flat(run.speed) >= 1.5f)
            return RUNNING;
        if (flat(leg()) > 16)
            face(leg());
        return DONE;
    }
    if (way.y > 200 && gap < 200)
        return FELL;
    if (gap < run.nearest - 8) {
        run.nearest = gap;
        run.progress = run.last;
        run.phase = 0;
    }
    vec along = leg();
    float length = flat(along);
    if (way.y < -LEDGE && gap < LEDGE && length > 1) {
        to.x += along.x / length * LEDGE;
        to.z += along.z / length * LEDGE;
        gap = flat(sub(to, run.at));
    }
    float speed = corner() + gap * BRAKING;
    toward(to, speed > TOP_SPEED ? TOP_SPEED : speed);
    return blocked(run.last - run.progress);
}

static float landing_in(float rise)
{
    float up = run.speed.y, left = up * up - 2 * GRAVITY * rise;
    float steps = (up + (left > 0 ? sqrtf(left) : 0)) / GRAVITY;
    return steps < 1 ? 1 : steps;
}

static outcome leap(void)
{
    vec to = run.points[run.phase ? 1 : 0];
    float gap = flat(sub(to, run.at)), top = strcmp(run.verb, "sprint") ? WALK_SPEED : RUN_SPEED;
    press(RUN, top == RUN_SPEED);
    if (!run.phase) {
        toward(to, top);
        if (gap < 30 || (run.elapsed > 90 && gap < 60)) {
            run.phase = 1;
            tap(JUMP);
            run.progress = run.last;
        }
        return run.elapsed > 300 ? STUCK : RUNNING;
    }
    float speed = gap / landing_in(to.y - run.at.y);
    toward(to, run.settled ? gap * BRAKING : speed > AIR_SPEED ? AIR_SPEED : speed);
    if (run.last - run.progress > 10 && fabsf(run.speed.y) < 0.5f)
        ++run.settled;
    else
        run.settled = 0;
    if (run.settled < 5)
        return run.last - run.progress > 600 ? STUCK : RUNNING;
    if (gap < 90 && fabsf(to.y - run.at.y) < 120)
        return DONE;
    return to.y - run.at.y > 120 ? FELL : STUCK;
}

static outcome climb(void)
{
    vec to = run.points[0], way = sub(to, run.at);
    float gap = flat(way);
    int swims = !strcmp(run.verb, "swim");
    float tilt = swims ? atan2f(way.y, gap) : way.y > 0 ? 1.4f : -1.4f;
    if (fabsf(way.y) < 40 && gap < 64)
        return DONE;
    if (gap > 16)
        look(atan2f(-way.x, -way.z), fabsf(way.y) < 40 ? 0 : tilt);
    press(FORWARD, !run.handed || fabsf(wrapped(atan2f(-way.x, -way.z) - decimal("player.yaw"))) < 0.3f || gap <= 16);
    if (fabsf(way.y) + gap < run.nearest - 8) {
        run.nearest = fabsf(way.y) + gap;
        run.progress = run.last;
        run.phase = 0;
    }
    if (run.last - run.progress > 60 && !run.phase++)
        tap(JUMP);
    return run.last - run.progress > 240 ? STUCK : RUNNING;
}

static nx_game_ent all[2048];

static int living(uint32_t index, vec *at, double *hp)
{
    const char *kind = nx.api.ent_kind(nx.api.ctx, index);
    float p[3];
    if (!kind || !(strncmp(kind, "beast_", 6) == 0 || nx_gamedata_beast(kind)) ||
        !nx.api.ent_alive(nx.api.ctx, index) || !nx.api.ent_hp(nx.api.ctx, index, hp) || *hp <= 0 ||
        !nx.api.ent_pos(nx.api.ctx, index, p))
        return 0;
    *at = (vec){p[0], p[1] + (strcmp(kind, "beast_hunter") ? 0 : HUNTER_CHEST), p[2]};
    return 1;
}

static int foe(vec *where, float *health)
{
    size_t n = nx.api.find(nx.api.ctx, "*", all, NX_COUNT(all));
    float best = FOE_RANGE;
    uint32_t found = 0;
    *health = 0;
    for (size_t i = 0; i < n; ++i) {
        double hp = 0;
        vec at;
        int skip = 0;
        if (!living(all[i].index, &at, &hp))
            continue;
        for (int s = 0; s < run.skips && s < SKIPPED_MAX; ++s)
            skip |= skipped[s] == all[i].index;
        float gap = flat(sub(at, run.at)) + 2 * fabsf(at.y - run.at.y - 80);
        if (all[i].index == run.target)
            gap -= 300;
        if (skip || gap >= best)
            continue;
        nx_pose pose;
        if (nx_engine_pose(all[i], &pose) && !pose.shown)
            continue;
        best = gap;
        found = all[i].index;
        *where = at;
        *health = (float)hp;
    }
    if (found != run.target) {
        run.target = found;
        run.target_since = run.last;
        run.target_health = *health;
    }
    return found != 0;
}

static void weaken(void)
{
    size_t n = nx.api.find(nx.api.ctx, "*", all, NX_COUNT(all));
    double hp;
    vec at;
    for (size_t i = 0; i < n; ++i)
        if (living(all[i].index, &at, &hp) && hp > 1)
            nx.api.ent_set_hp(nx.api.ctx, all[i].index, 1);
}

static int list_foes(char *line, size_t size)
{
    size_t n = nx.api.find(nx.api.ctx, "*", all, NX_COUNT(all));
    int used = 0;
    double hp;
    vec at;
    for (size_t i = 0; i < n && (size_t)used + 64 < size; ++i)
        if (living(all[i].index, &at, &hp))
            used += snprintf(line + used, size - (size_t)used, " %u %.0f %.0f %.0f", (unsigned)all[i].index, at.x, at.y,
                             at.z);
    return used;
}

static void answer(outcome how)
{
    static char line[1 << 16];
    vec at;
    run.skips = 0;
    float health, foe_gap = foe(&at, &health) ? flat(sub(at, run.at)) : -1;
    int n = snprintf(line, sizeof line, "%d %s %d %.0f %.0f %.0f %.3f %.0f %.0f %.0f %.2f %d %d %.0f", run.count,
                     outcome_names[how], run.point, run.at.x, run.at.y, run.at.z, decimal("player.yaw"), run.health,
                     decimal("player.armour"), run.hurt, run.last / 60.0, number("level.end", 0), run.shots, foe_gap);
    static const struct {
        const char *id;
        int from, to;
    } counts[] = {{"player.keys", 0, 3}, {"player.guns", 2, 10}, {"player.ammo", 2, 10}, {"player.loaded", 0, 8}};
    for (size_t c = 0; c < NX_COUNT(counts); ++c)
        for (int i = counts[c].from; i < counts[c].to; ++i)
            n += snprintf(line + n, sizeof line - (size_t)n, " %d", number(counts[c].id, i));
    if (!strcmp(run.verb, "foes"))
        n += list_foes(line + n, sizeof line - (size_t)n - 1);
    line[n++] = '\n';
    nx_file_write(ANSWERS, line, (size_t)n, 1);
}

static int loaded(int gun)
{
    return number("player.guns", guns[gun].id) > 0 &&
           number("player.ammo", guns[gun].id) + number("player.loaded", guns[gun].loaded) > 0;
}

static int armed(void)
{
    for (int i = 0; i < LAUNCHER; ++i)
        if (loaded(i))
            return i;
    return -1;
}

static outcome fight(void)
{
    vec at;
    float health = 0;
    int gun = armed();
    if (gun != run.gun && gun >= 0)
        tap(GUNS + gun);
    run.gun = gun;
    if (!foe(&at, &health)) {
        press(FIRE, 0);
        return DONE;
    }
    if (health < run.target_health - 0.5f) {
        run.target_health = health;
        run.target_since = run.last;
    }
    if (run.last - run.target_since > (gun < 0 ? 300 : 120)) {
        skipped[run.skips++ % SKIPPED_MAX] = run.target;
        return RUNNING;
    }
    look_at(at);
    press(FORWARD, gun < 0 && flat(sub(at, run.at)) > 90);
    press(FIRE, run.elapsed % 12 < 9);
    return RUNNING;
}

static outcome await(void)
{
    vec moved = sub(run.at, run.from);
    float speed = sqrtf(flat(run.speed) * flat(run.speed) + run.speed.y * run.speed.y);
    vec at;
    float health;
    if (!strcmp(run.until, "moved"))
        return flat(moved) + fabsf(moved.y) > 40 ? DONE : RUNNING;
    if (!strcmp(run.until, "still")) {
        run.settled = speed < 0.3f ? run.settled + 1 : 0;
        return run.settled > 30 ? DONE : RUNNING;
    }
    if (!strcmp(run.until, "level"))
        return fabsf(run.at.y - run.level) < 40 && speed < 6 ? DONE : RUNNING;
    if (!strcmp(run.until, "clear"))
        return foe(&at, &health) ? RUNNING : DONE;
    return RUNNING;
}

int nx_steps_stand(const float feet[3])
{
    uint32_t place = nx_addr_of("vt.stand");
    uint8_t *me = player(), *table;
    stand_fn stand;
    if (!place || !me || !nx_mem_readable(me, sizeof table))
        return 0;
    memcpy(&table, me, sizeof table);
    if (!nx_mem_readable(table + place, sizeof stand))
        return 0;
    memcpy(&stand, table + place, sizeof stand);
    stand(me, feet[0], feet[1], feet[2]);
    return 1;
}

static outcome put(void)
{
    vec to = run.points[0];
    if (run.phase)
        return run.elapsed >= SETTLE ? DONE : RUNNING;
    run.phase = 1;
    return nx_steps_stand((float[3]){to.x, to.y, to.z}) ? RUNNING : BAD;
}

static outcome again(void)
{
    while (run.record && *run.record) {
        char *at = run.record;
        int step = (int)strtoul(at, &at, 10);
        unsigned down = (unsigned)strtoul(at, &at, 16);
        float v[5];
        if (step > run.last) {
            release();
            return RUNNING;
        }
        for (int i = 0; i < 5; ++i)
            v[i] = strtof(at, &at);
        at = strchr(at, '\n');
        run.record = at ? at + 1 : NULL;
        if (step < run.last)
            continue;
        for (int i = 0; i < CONTROLS; ++i)
            press(i, down >> i & 1);
        look(v[0], v[1]);
        return fabsf(v[2] - run.at.x) + fabsf(v[3] - run.at.y) + fabsf(v[4] - run.at.z) > STRAYED ? FELL : RUNNING;
    }
    return DONE;
}

#include "steps_dash.inc"

static int covered(vec eye, float yaw)
{
    size_t n = nx.api.find(nx.api.ctx, "*", all, NX_COUNT(all));
    for (size_t i = 0; i < n; ++i) {
        double hp;
        vec at;
        if (!living(all[i].index, &at, &hp))
            continue;
        vec to = sub(at, eye);
        if (flat(to) < (hp > 700 ? 2.2f * COVERS : COVERS) && fabsf(to.y) < 200 && fabsf(wrapped(atan2f(-to.x, -to.z) - yaw)) < 0.7f)
            return 1;
    }
    return 0;
}

static int in_danger(void)
{
    static const char *const heavy[] = {"bomb", "bloop", "boss", "launch", "rocket", "homing", "green", "sawbot", "plasm", "skull"};
    size_t n = nx.api.find(nx.api.ctx, "*", all, NX_COUNT(all));
    for (size_t i = 0; i < n; ++i) {
        double hp;
        vec at;
        if (!living(all[i].index, &at, &hp) || flat(sub(at, run.at)) > HEAVY_NEAR)
            continue;
        const char *kind = nx.api.ent_kind(nx.api.ctx, all[i].index);
        for (size_t k = 0; k < NX_COUNT(heavy); ++k)
            if (hp > 700 || strstr(kind, heavy[k]))
                return 1;
    }
    return 0;
}

int nx_steps_dull(void)
{
    static vec was;
    static float faced;
    nx_game_ent me;
    float p[3], yaw = decimal("player.yaw"), pitch = decimal("player.pitch");
    int walls = 0;
    if (!nx.api.player_get(nx.api.ctx, &me) || !nx.api.ent_pos(nx.api.ctx, me.index, p))
        return 0;
    vec eye = {p[0], p[1] - 80 + EYE, p[2]}, moved = sub(eye, was);
    was = eye;
    for (int i = -1; i <= 1; ++i) {
        float way = yaw + (float)i * ASIDE, low = cosf(pitch) * NEAR_WALL;
        walls += !(sight_of(eye, (vec){eye.x - sinf(way) * low, eye.y + sinf(pitch) * NEAR_WALL, eye.z - cosf(way) * low}) & 1);
    }
    int covers = covered(eye, yaw), opens = !covers && fabsf(wrapped(yaw - faced)) < RESTING && pitch > -0.25f && pitch < 0.3f;
    faced = yaw;
    for (int i = -1; i <= 1 && opens; ++i) {
        float way = yaw + (float)i * ASIDE, far_off = i ? OPENS / 2 : OPENS;
        opens = sight_of(eye, (vec){eye.x - sinf(way) * cosf(pitch) * far_off, eye.y + sinf(pitch) * far_off, eye.z - cosf(way) * cosf(pitch) * far_off}) & 1;
    }
    return (flat(moved) + fabsf(moved.y) < RESTS ? NX_STANDS : 0) | (walls > 1 ? NX_FACES_WALL : 0) | (covers ? NX_COVERED : 0) | (opens ? NX_OPEN_VIEW : 0);
}

static outcome step(void)
{
    const char *v = run.verb;
    int dashes = !strcmp(v, "dash");
    int leaps = !strcmp(v, "leap") || !strcmp(v, "sprint");
    int walks = !strcmp(v, "go") || !strcmp(v, "crawl");
    if (run.carried && !strcmp(v, "soar"))
        return SENT;
    if (run.carried && (leaps || walks || dashes || !strcmp(v, "climb") || !strcmp(v, "swim")))
        return SENT;
    if (walks) {
        press(DUCK, !strcmp(v, "crawl"));
        return go();
    }
    if (dashes)
        return dash();
    if (leaps)
        return leap();
    if (!strcmp(v, "press"))
        return push_button();
    if (!strcmp(v, "clear"))
        return clear_out();
    if (!strcmp(v, "ride"))
        return ride();
    if (!strcmp(v, "soar"))
        return soar();
    if (!strcmp(v, "again"))
        return again();
    if (!strcmp(v, "from"))
        return run.last >= run.begins ? DONE : RUNNING;
    if (!strcmp(v, "put"))
        return put();
    if (!strcmp(v, "climb") || !strcmp(v, "swim"))
        return climb();
    if (!strcmp(v, "fight"))
        return fight();
    if (!strcmp(v, "foes"))
        return DONE;
    if (!strcmp(v, "weaken"))
        return weaken(), DONE;
    if (!strcmp(v, "wait")) {
        if (run.kept_keys && !run.until[0] && run.limit > 2 * TURNS_BACK)
            look_round();
        if (run.handed && !strcmp(run.until, "still"))
            looks_ahead();
        return await();
    }
    if (!strcmp(v, "look")) {
        look_at(run.points[0]);
        return run.elapsed >= SETTLE ? DONE : RUNNING;
    }
    if (!strcmp(v, "shot")) {
        if (run.elapsed < 2)
            return RUNNING;
        run.shots = nx_test_run_shot();
        return DONE;
    }
    if (!strcmp(v, "fire")) {
        if (run.point_count && run.handed)
            return shoot_through();
        if (run.point_count)
            look_at(run.points[0]);
        press(FIRE, run.elapsed >= 2);
        return RUNNING;
    }
    int control = !strcmp(v, "use")    ? USE
                  : !strcmp(v, "jump") ? JUMP
                  : !strcmp(v, "kick") ? KICK
                  : !strcmp(v, "heal") ? HEAL
                                       : KEYS;
    if (control == KEYS)
        return BAD;
    int before = control == USE ? REST : 0;
    if (!run.phase && run.elapsed >= before) {
        run.phase = 1;
        tap(control);
    }
    return run.elapsed >= before + (control == JUMP ? 50 : 20) ? DONE : RUNNING;
}

static int word(char **line, char *out, size_t size)
{
    size_t n = strspn(*line, " \r"), len = strcspn(*line + n, " \r");
    if (!len || len >= size)
        return 0;
    memcpy(out, *line + n, len);
    out[len] = 0;
    *line += n + len;
    return 1;
}

static int value(char **line, float *out)
{
    char text[32];
    if (!word(line, text, sizeof text))
        return 0;
    *out = (float)atoi(text);
    return *out > -1e6f && *out < 1e6f;
}

static int read_record(void)
{
    unsigned char *data;
    size_t len;
    if (!nx_file_read(AGAIN, AGAIN_MAX, &data, &len))
        return 0;
    nx_file_io.remove_file(NULL, AGAIN);
    run.record = realloc(data, len + 1);
    if (run.record)
        run.record[len] = 0;
    return run.record != NULL;
}

static int parse(char *line)
{
    float limit = 60 * 60;
    vec p;
    run.point_count = run.point = run.phase = run.settled = 0;
    run.until[0] = 0;
    if (!word(&line, run.verb, sizeof run.verb))
        return 0;
    const char *v = run.verb;
    if (!strcmp(v, "keep")) {
        run.keep = 0;
        value(&line, &run.keep);
        if (!value(&line, &run.fills[0]) || !value(&line, &run.fills[1]))
            run.fills[0] = run.fills[1] = run.keep;
        return 0;
    }
    if (!strcmp(v, "fast"))
        return hurry(atoi(line)), 0;
    if (!strcmp(v, "keys"))
        return run.kept_keys = atoi(line), 0;
    if (!strcmp(v, "hold"))
        return run.holds = atoi(line), 0;
    if (!strcmp(v, "hand"))
        return nx_hand_take(&hand, (uint32_t)atoi(line)), run.handed = 1, 0;
    if (!strcmp(v, "shun")) {
        vec *box = run.shunned[run.shuns < SHUNS_MAX ? run.shuns : SHUNS_MAX - 1];
        for (int i = 0; i < 2; ++i)
            if (!value(&line, &box[i].x) || !value(&line, &box[i].y) || !value(&line, &box[i].z))
                return 0;
        run.shuns += run.shuns < SHUNS_MAX;
        return 0;
    }
    if (!strcmp(v, "end"))
        return run.over = 1, 0;
    int walks = !strcmp(v, "go") || !strcmp(v, "crawl");
    if (walks)
        limit = 60 * 300;
    if (!strcmp(v, "dash"))
        return run.limit = 60 * 300, read_track(&line);
    if (!strcmp(v, "from"))
        return run.limit = 60 * 60, run.begins = atoi(line), 1;
    if (!strcmp(v, "again"))
        return run.limit = 60 * 600, read_record();
    if (!strcmp(v, "press"))
        limit = 240;
    if (!strcmp(v, "ride")) {
        limit = 2400;
        if (!value(&line, &run.level))
            return 0;
    }
    if ((!strcmp(v, "wait") || !strcmp(v, "fire") || !strcmp(v, "fight") || !strcmp(v, "clear")) && !value(&line, &limit))
        return 0;
    run.limit = (int)limit;
    if (!strcmp(v, "wait"))
        return !word(&line, run.until, sizeof run.until) || strcmp(run.until, "level") || value(&line, &run.level);
    while (run.point_count < POINTS_MAX && value(&line, &p.x) && value(&line, &p.y) && value(&line, &p.z))
        run.points[run.point_count++] = p;
    if (!strcmp(v, "leap") || !strcmp(v, "sprint") || !strcmp(v, "soar"))
        return run.point_count == 2;
    int needs = walks || !strcmp(v, "climb") || !strcmp(v, "swim") || !strcmp(v, "look") ||
                !strcmp(v, "put") || !strcmp(v, "press") || !strcmp(v, "ride");
    return !needs || run.point_count > 0;
}

static void start(void)
{
    run.began = run.last;
    run.elapsed = 0;
    run.progress = run.last;
    run.nearest = 1e30f;
    run.from = run.at;
    run.target = 0;
    run.skips = 0;
    run.gun = -1;
    run.carried = 0;
    ++run.count;
}

static int silent(const char *verb)
{
    return !strcmp(verb, "keep") || !strcmp(verb, "fast") || !strcmp(verb, "keys") || !strcmp(verb, "hold") || !strcmp(verb, "hand") || !strcmp(verb, "shun");
}

static int more(void)
{
    unsigned char *data;
    size_t len;
    while (run.next && *run.next) {
        char *line = run.next;
        run.next = strchr(line, '\n');
        if (run.next)
            *run.next++ = 0;
        if (parse(line))
            return start(), 1;
        if (run.over)
            return 0;
        if (run.verb[0] && !silent(run.verb)) {
            start();
            answer(BAD);
        }
        run.verb[0] = 0;
    }
    if (GetTickCount64() - run.heard > GONE_MS) {
        nx_log("test run: no more steps came");
        run.over = 1;
    }
    if (!nx_file_read(NX_STEPS_ORDERS, ORDERS_MAX, &data, &len))
        return 0;
    if (!nx_file_io.remove_file(NULL, NX_STEPS_ORDERS)) {
        free(data);
        run.over = 1;
        return 0;
    }
    free(run.text);
    run.text = run.next = realloc(data, len + 1);
    if (run.text)
        run.text[len] = 0;
    run.heard = GetTickCount64();
    return more();
}

int nx_steps_fill(float health)
{
    float *left = player_field("ent.hp", 4);
    if (!left || !(*left > 0 && *left < health))
        return 0;
    *left = health;
    return 1;
}

static void watch(void)
{
    double hp = 0;
    nx_game_ent me;
    float p[3];
    int now = number("game.map_time", 0);
    int steps = run.last ? now - run.last : 1;
    if (steps < 0)
        release();
    if (!nx.api.player_get(nx.api.ctx, &me) || !nx.api.ent_pos(nx.api.ctx, me.index, p))
        return;
    vec at = {p[0], p[1] - 80, p[2]};
    if (steps > 0 && steps < 30) {
        vec moved = sub(at, run.at);
        run.carried |= flat(moved) + fabsf(moved.y) > CARRIED + AIR_SPEED * 2 * (float)steps;
        run.speed = (vec){moved.x / (float)steps, moved.y / (float)steps, moved.z / (float)steps};
    }
    run.at = at;
    run.last = now;
    nx.api.ent_hp(nx.api.ctx, me.index, &hp);
    if ((float)hp < run.health) {
        float blow = run.health - (float)hp;
        run.hurt += blow;
        run.blow = fmaxf(run.blow, blow);
        run.hit = now;
    }
    run.health = (float)hp;
    int calms = run.fills[1] > run.fills[0] && run.health >= run.keep && now - run.hit > PAIN;
    int guarded = calms && run.health < GUARDED && in_danger();
    if (run.health < run.keep || guarded || (calms && run.health <= run.blow)) {
        float part = (float)((uint32_t)now * 2654435761u >> 24) / 255, from = guarded ? GUARDED + 5 : fmaxf(run.fills[0], fminf(run.blow + 10, 190)), to = guarded ? 200 : fmaxf(run.fills[1], from);
        float full = floorf(from + (to - from) * part);
        if (nx_steps_fill(full))
            run.health = full;
    }
    for (int i = 0; i < CONTROLS; ++i)
        if (tapped[i] && (tapped[i] -= steps < tapped[i] ? steps : tapped[i]) == 0)
            press(i, 0);
}

static void keep_keys(int ends)
{
    static char text[1 << 14];
    static int used;
    if (run.kept_keys) {
        unsigned down = 0;
        for (int i = 0; i < CONTROLS; ++i)
            down |= (unsigned)(held[i] != 0) << i;
        used += snprintf(text + used, sizeof text - (size_t)used, "%d %x %.9g %.9g %.1f %.1f %.1f %d %d\n", run.last, down,
                         decimal("player.yaw"), decimal("player.pitch"), run.at.x, run.at.y, run.at.z, run.count, run.point);
    }
    if (used > (int)sizeof text - 160 || (used && (ends || !run.kept_keys || number("level.end", 0)))) {
        nx_file_write(KEYS_LOG, text, (size_t)used, 1);
        used = 0;
    }
}

static int flows_on(void)
{
    static const char *const verbs[] = {"dash ", "press ", "ride ", "soar ", "clear "};
    if (run.holds && !strcmp(run.verb, "again"))
        return 1;
    if (!run.next || (strcmp(run.verb, "dash") && strcmp(run.verb, "soar")))
        return 0;
    for (size_t i = 0; i < NX_COUNT(verbs); ++i)
        if (!strncmp(run.next, verbs[i], strlen(verbs[i])))
            return 1;
    return 0;
}

int nx_steps_frame(void)
{
    outcome how;
    if (!run.route)
        return 1;
    if (!run.told) {
        char line[32];
        run.told = 1;
        nx_file_write(ANSWERS, line, (size_t)snprintf(line, sizeof line, "ready %d %d\n", run.route, VERSION), 0);
    }
    every_step();
    int before = run.last;
    watch();
    if (run.last == before && !number("level.end", 0))
        return !run.over;
    while (!run.verb[0] && !more()) {
        if (run.over || !run.holds || number("level.end", 0))
            return !run.over;
        Sleep(1);
    }
    run.elapsed = run.last - run.began;
    how = run.health <= 0 ? DIED : step();
    if (how == RUNNING && number("level.end", 0))
        how = DONE;
    if (how == RUNNING && run.elapsed > run.limit)
        how = run.until[0] || (run.point_count && strcmp(run.verb, "fire")) || !strcmp(run.verb, "fight") || !strcmp(run.verb, "clear") || !strcmp(run.verb, "dash") ? LATE : DONE;
    if (how != RUNNING && (how != DONE || !flows_on()))
        release_but(TAP);
    keep_keys(how != RUNNING);
    if (how == RUNNING)
        return 1;
    answer(how);
    run.heard = GetTickCount64();
    run.verb[0] = 0;
    if (how != DONE)
        run.next = NULL;
    return 1;
}
