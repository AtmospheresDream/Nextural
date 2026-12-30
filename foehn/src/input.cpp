#include "sdl.h"
#include <stdio.h>
#include <string.h>
#include <unistd.h>

enum {
	WM_NCMOUSEMOVE = 0xA0, WM_INPUT = 0xFF, WM_KEYDOWN = 0x100, WM_KEYUP = 0x101, WM_CHAR = 0x102,
	WM_MOUSEMOVE = 0x200, WM_MOUSEWHEEL = 0x20A, HTCAPTION = 2,
};

struct Msg {
	Window *window;
	DWORD message;
	uintptr_t wparam, lparam;
	DWORD time;
	int x, y;
};

struct Key {
	WORD sdl, vk, scan;
	const char *name;
};

static const Key keys[] = {
#define K(s, vk, scan, name) {SDL_SCANCODE_##s, vk, scan, name},
#include "keys.inc"
#undef K
};

static Msg queue[64];
static int queued, taken;
static int cursor_x, cursor_y;
static uintptr_t told;
static bool clipped, captured, inactive;

static void post(DWORD message, uintptr_t wp, uintptr_t lp)
{
	if (message < WM_KEYDOWN || message > WM_CHAR)
		note("input", "message %x %x %x", message, wp, lp);
	if (queued < 64) queue[queued++] = {main_window, message, wp, lp, now_ms(), cursor_x, cursor_y};
}

static const Key *find_key(const SDL_Keysym &k)
{
	const Key *here = nullptr;
	for (const Key &r : keys) {
		if (!r.name[1] && k.sym == (r.name[0] >= 'A' && r.name[0] <= 'Z' ? r.name[0] + 32 : r.name[0])) return &r;
		if (r.sdl == k.scancode) here = &r;
	}
	return here;
}

static DWORD either_side(DWORD vk) { return vk >= 0xA0 && vk <= 0xA5 ? 0x10 + (vk - 0xA0) / 2 : vk; }

static void key_event(const SDL_KeyboardEvent &e)
{
	static const uint8_t no_numlock[] = {0x2D, 0x23, 0x28, 0x22, 0x25, 0x0C, 0x27, 0x24, 0x26, 0x21};
	const Key *k = find_key(e.keysym);
	if (!k) return;
	DWORD vk = either_side(k->vk);
	if (!(e.keysym.mod & KMOD_NUM)) {
		if (vk >= 0x60 && vk <= 0x69) vk = no_numlock[vk - 0x60];
		if (vk == 0x6E) vk = 0x2E;
	}
	uintptr_t lp = 1 | k->scan << 16;
	if (e.type == SDL_KEYUP) return post(WM_KEYUP, vk, lp | 0xC0000000);
	lp |= e.repeat ? 0x40000000 : 0;
	post(WM_KEYDOWN, vk, lp);
	if (vk == 8 || vk == 9 || vk == 13 || vk == 27) post(WM_CHAR, vk, lp);
}

static void button_event(const SDL_MouseButtonEvent &e)
{
	static const WORD down[] = {0, 0x201, 0x207, 0x204, 0x20B, 0x20B};
	if (e.button < 1 || e.button > 5) return;
	post(down[e.button] + (e.type == SDL_MOUSEBUTTONUP), e.button > 3 ? (e.button - 3) << 16 : 0, pack(cursor_x, cursor_y));
}

static int clamp(int v, int top) { return v < 0 ? 0 : v > top ? top : v; }

static void tell_cursor()
{
	told = pack(cursor_x, cursor_y);
	post(WM_MOUSEMOVE, 0, told);
}

static void motion_event(const SDL_MouseMotionEvent &e)
{
	if (captured) {
		post(WM_INPUT, 0, pack(e.xrel, e.yrel));
		cursor_x = clamp(cursor_x + e.xrel, main_window->cx - 1);
		cursor_y = clamp(cursor_y + e.yrel, main_window->cy - 1);
	} else {
		cursor_x = e.x;
		cursor_y = e.y;
	}
	tell_cursor();
}

static void capture(bool on)
{
	if (captured == on) return;
	captured = on;
	note("input", "mouse %s", on ? "captured" : "free");
	if (sdl.SetRelativeMouseMode((SDL_bool)on)) note("input", "relative mouse: %s", sdl.GetError());
}

static bool waiting()
{
	return main_window && main_window->inside && !main_window->playing;
}

static void control(bool play)
{
	Window *w = main_window;
	if (w->playing == play) return;
	w->playing = play;
	clipped = false;
	capture(false);
	inactive = !play;
	w->proc(w, WM_ACTIVATE, play, 0);
	sdl.ShowCursor(!play);
	if (play) tell_cursor();
}

static void window_event(const SDL_WindowEvent &e)
{
	Window *w = main_window;
	switch (e.event) {
	case SDL_WINDOWEVENT_SIZE_CHANGED: return tell_size(w);
	case SDL_WINDOWEVENT_MOVED: w->proc(w, WM_MOVE, 0, pack(e.data1, e.data2)); return;
	case SDL_WINDOWEVENT_LEAVE:
		if (!captured) post(WM_NCMOUSEMOVE, HTCAPTION, 0);
		return;
	case SDL_WINDOWEVENT_FOCUS_GAINED:
	case SDL_WINDOWEVENT_FOCUS_LOST:
		if (w->inside) {
			if (e.event == SDL_WINDOWEVENT_FOCUS_LOST) control(false);
			return;
		}
		note("input", "focus %s", e.event == SDL_WINDOWEVENT_FOCUS_GAINED ? "gained" : "lost");
		clipped = false;
		capture(false);
		inactive = e.event == SDL_WINDOWEVENT_FOCUS_LOST;
		w->proc(w, WM_ACTIVATE, !inactive, 0);
	}
}

struct PadState {
	DWORD packet;
	WORD buttons;
	uint8_t triggers[2];
	int16_t sticks[4];
};

static SDL_GameController *pad;
static PadState pad_state;

static void find_pad()
{
	if (pad && sdl.GameControllerGetAttached(pad)) return;
	if (pad) sdl.GameControllerClose(pad);
	pad = nullptr;
	for (int i = 0; i < sdl.NumJoysticks() && !pad; i++)
		if (sdl.IsGameController(i)) pad = sdl.GameControllerOpen(i);
	note("input", "gamepad: %s", pad ? sdl.GameControllerName(pad) : "none");
}

static void read_pad()
{
	static const WORD bits[] = {0x1000, 0x2000, 0x4000, 0x8000, 0x20, 0, 0x10, 0x40, 0x80, 0x100, 0x200, 1, 2, 4, 8};
	PadState s = {pad_state.packet + 1, 0, {}, {}};
	if (pad) {
		for (int i = 0; i < 15; i++)
			if (sdl.GameControllerGetButton(pad, (SDL_GameControllerButton)i)) s.buttons |= bits[i];
		for (int i = 0; i < 4; i++) {
			int v = sdl.GameControllerGetAxis(pad, (SDL_GameControllerAxis)i);
			s.sticks[i] = i & 1 ? -1 - v : v;
		}
		for (int i = 0; i < 2; i++) s.triggers[i] = sdl.GameControllerGetAxis(pad, (SDL_GameControllerAxis)(4 + i)) >> 7;
	}
	pad_state = s;
}

static DWORD API XInputGetState(DWORD user, PadState *out)
{
	*out = user ? PadState{} : pad_state;
	return user || !pad ? 1167 : 0;
}

void test_hook() __attribute__((weak));

static void translate(const SDL_Event &e)
{
	if (e.type == SDL_CONTROLLERDEVICEADDED || e.type == SDL_CONTROLLERDEVICEREMOVED) find_pad();
	if (!main_window) return;
	if (main_window->inside && e.type != SDL_WINDOWEVENT && e.type != SDL_QUIT) {
		if (waiting()) {
			if (e.type == SDL_MOUSEBUTTONDOWN && e.button.button == SDL_BUTTON_LEFT) {
				inside_focus(true);
				control(true);
			}
			return;
		}
		if (e.type == SDL_KEYDOWN && e.key.keysym.scancode == SDL_SCANCODE_F10) {
			control(false);
			inside_focus(false);
			return;
		}
	}
	switch (e.type) {
	case SDL_QUIT: return post(WM_CLOSE, 0, 0);
	case SDL_WINDOWEVENT: return window_event(e.window);
	case SDL_KEYDOWN:
	case SDL_KEYUP: return key_event(e.key);
	case SDL_TEXTINPUT:
		for (const char *c = e.text.text; *c; c++)
			if (*c > 0) post(WM_CHAR, *c, 1);
		return;
	case SDL_MOUSEMOTION: return motion_event(e.motion);
	case SDL_MOUSEBUTTONDOWN:
	case SDL_MOUSEBUTTONUP: return button_event(e.button);
	case SDL_MOUSEWHEEL:
		if (e.wheel.y) post(WM_MOUSEWHEEL, (e.wheel.y * 120) << 16, 0);
	}
}

static int API PeekMessageA(Msg *m, Window *, DWORD, DWORD, DWORD)
{
	SDL_Event e;
	if (!sdl.PollEvent) return 0;
	if (main_window && main_window->inside) {
		static DWORD last;
		DWORD now = now_ms();
		if (now - last >= 40) {
			int w, h;
			last = now;
			if (inside_size(&w, &h) && (w != main_window->cx || h != main_window->cy)) inside_fit(w, h);
		}
	}
	while (taken == queued) {
		taken = queued = 0;
		if (captured != clipped) {
			capture(clipped);
			if (!clipped && main_window) sdl.WarpMouseInWindow(main_window->sdl, cursor_x, cursor_y);
		}
		if (!captured && main_window && told != pack(cursor_x, cursor_y)) {
			tell_cursor();
			continue;
		}
		if (test_hook) test_hook();
		if (!sdl.PollEvent(&e)) {
			if (waiting()) pad_state = {};
			else read_pad();
			if (inactive) usleep(4000);
			return 0;
		}
		translate(e);
	}
	*m = queue[taken++];
	return 1;
}

static int API DispatchMessageA(const Msg *m)
{
	return m->window && m->window == main_window ? m->window->proc(m->window, m->message, m->wparam, m->lparam) : 0;
}

static DWORD API GetRawInputData(uintptr_t raw, DWORD, void *out, DWORD *size, DWORD)
{
	int data[10] = {0, sizeof data};
	data[7] = (int16_t)raw;
	data[8] = (int16_t)(raw >> 16);
	if (!out) {
		*size = sizeof data;
		return 0;
	}
	if (*size < sizeof data) return -1;
	memcpy(out, data, sizeof data);
	return sizeof data;
}

static int API GetCursorPos(int *p)
{
	int x = 0, y = 0;
	if (main_window) window_corner(main_window, &x, &y);
	p[0] = x + cursor_x;
	p[1] = y + cursor_y;
	return 1;
}

static int API ScreenToClient(Window *w, int *p)
{
	int x, y;
	window_corner(w, &x, &y);
	p[0] -= x;
	p[1] -= y;
	return 1;
}

static int API SetCursorPos(int x, int y)
{
	if (waiting()) return 1;
	int p[] = {x, y};
	if (!main_window) return 0;
	ScreenToClient(main_window, p);
	cursor_x = p[0];
	cursor_y = p[1];
	if (!captured) sdl.WarpMouseInWindow(main_window->sdl, cursor_x, cursor_y);
	return 1;
}

static int API ClipCursor(const int *rect)
{
	clipped = rect && !waiting();
	return 1;
}

static int API ShowCursor(int on)
{
	static int count;
	count += on ? 1 : -1;
	if (sdl.ShowCursor) sdl.ShowCursor(waiting() || count >= 0);
	return count;
}

static DWORD API MapVirtualKeyA(DWORD code, DWORD type)
{
	if (type == 0 && code >= 0x10 && code <= 0x12) code = 0xA0 + (code - 0x10) * 2;
	for (const Key &k : keys) {
		if (type == 0 && k.vk == code) return k.scan & 0xFF;
		if ((type == 1 || type == 3) && k.scan == code) return type == 1 ? either_side(k.vk) : k.vk;
	}
	if (type > 3 || type == 2) note("input", "MapVirtualKeyA type %u is not supported", type);
	return 0;
}

static int API GetKeyNameTextA(DWORD lparam, char *out, int size)
{
	const char *name = "";
	for (const Key &k : keys)
		if (k.scan == (lparam >> 16 & 0x1FF)) name = k.name;
	snprintf(out, size, "%s", name);
	note("input", "key name %x is %s", lparam, name);
	return strlen(out);
}

const Export input_exports[] = {
	FN(PeekMessageA), FN(DispatchMessageA), FN(GetRawInputData), FN(GetCursorPos), FN(ScreenToClient), FN(SetCursorPos),
	FN(ClipCursor), FN(ShowCursor), FN(MapVirtualKeyA), FN(GetKeyNameTextA), FN(XInputGetState),
	STUB(TranslateMessage, 0, void *), STUB(RegisterRawInputDevices, 1, void *, DWORD, DWORD),
	STUB(SetCapture, 0, void *), STUB(ReleaseCapture, 1),
	STUB(joyGetNumDevs, 0), STUB(joyGetPosEx, 167, DWORD, void *),
	{},
};
