#include "sdl.h"
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

Sdl sdl;
Window *main_window;
bool closing;

struct WndClass {
	DWORD style;
	WndProc proc;
	int class_extra, window_extra;
	void *instance, *icon, *cursor, *brush;
	const char *menu, *name;
};

struct Class {
	char name[64];
	WndProc proc;
};

enum {
	WM_CREATE = 1, WM_DESTROY = 2, WM_NCCREATE = 0x81, GWL_STYLE = -16, GWL_USERDATA = -21,
	WS_THICKFRAME = 0x40000, WS_CAPTION = 0xC00000, WS_VISIBLE = 0x10000000,
	WGL_SAMPLES_ARB = 0x2042,
};

static Class classes[8];
static int best_samples;

static void load_sdl()
{
	void *lib = dlopen("libSDL2-2.0.so.0", RTLD_NOW);
	if (!lib) die("%s", dlerror());
#define X(n) if (!(sdl.n = (decltype(sdl.n))dlsym(lib, "SDL_" #n))) die("SDL_" #n " is missing");
	SDL_CALLS(X)
#undef X
	if (sdl.Init(SDL_INIT_VIDEO | SDL_INIT_GAMECONTROLLER)) die("SDL: %s", sdl.GetError());
	sdl.GL_SetAttribute(SDL_GL_DEPTH_SIZE, 24);
	sdl.GL_SetAttribute(SDL_GL_STENCIL_SIZE, 8);
	sdl.GL_SetAttribute(SDL_GL_ALPHA_SIZE, 8);
}

static void need_sdl()
{
	if (!sdl.Init) load_sdl();
}

static WORD API RegisterClassA(const WndClass *wc)
{
	for (int i = 0; i < 8; i++)
		if (!classes[i].proc) {
			snprintf(classes[i].name, sizeof classes[i].name, "%s", wc->name);
			classes[i].proc = wc->proc;
			return 0xC000 + i;
		}
	return 0;
}

static Class *find_class(const char *name)
{
	for (Class &c : classes)
		if (c.proc && ((uintptr_t)name >> 16 ? !strcmp(c.name, name) : (uintptr_t)name == 0xC000u + (&c - classes))) return &c;
	return nullptr;
}

static int API UnregisterClassA(const char *name, void *)
{
	Class *c = find_class(name);
	if (c) c->proc = nullptr;
	closing = !main_window;
	return c != nullptr;
}

void main_screen(int *x, int *y)
{
	SDL_Rect r = {};
	if (sdl.GetDisplayBounds(0, &r)) r = {};
	*x = r.x;
	*y = r.y;
}

void window_corner(Window *w, int *x, int *y)
{
	int left, top;
	main_screen(&left, &top);
	sdl.GetWindowPosition(w->sdl, x, y);
	*x -= left;
	*y -= top;
}

void tell_size(Window *w)
{
	int cx, cy;
	sdl.GetWindowSize(w->sdl, &cx, &cy);
	if (cx == w->cx && cy == w->cy) return;
	w->cx = cx;
	w->cy = cy;
	note("window", "size %dx%d", cx, cy);
	w->proc(w, WM_SIZE, 0, pack(cx, cy));
}

static int API ShowWindow(Window *w, int how)
{
	enum { HIDE = 0, NORMAL = 1, MINIMIZED = 2, MAXIMIZE = 3, MINIMIZE = 6, RESTORE = 9 };
	note("window", "show %d", how);
	if (w->inside) {
		sdl.ShowWindow(w->sdl);
		tell_size(w);
		return 1;
	}
	if (how == HIDE) sdl.HideWindow(w->sdl);
	else if (how == MINIMIZED || how == MINIMIZE) sdl.MinimizeWindow(w->sdl);
	else {
		sdl.ShowWindow(w->sdl);
		if (how == MAXIMIZE) sdl.MaximizeWindow(w->sdl);
		if (how == RESTORE || how == NORMAL) sdl.RestoreWindow(w->sdl);
		tell_size(w);
	}
	return 1;
}

static SDL_Window *make_window(const char *title, int x, int y, int cx, int cy, DWORD flags, int samples)
{
	sdl.GL_SetAttribute(SDL_GL_MULTISAMPLEBUFFERS, samples > 0);
	sdl.GL_SetAttribute(SDL_GL_MULTISAMPLESAMPLES, samples);
	return sdl.CreateWindow(title, x, y, cx, cy, SDL_WINDOW_OPENGL | SDL_WINDOW_HIDDEN | flags);
}

static DWORD frame_flags(DWORD style)
{
	return (style & WS_CAPTION ? 0 : SDL_WINDOW_BORDERLESS) | (style & WS_THICKFRAME ? SDL_WINDOW_RESIZABLE : 0);
}

static Window *API CreateWindowExA(DWORD ex, const char *cls, const char *title, DWORD style, int x, int y, int cx, int cy,
	void *parent, void *menu, void *instance, void *param)
{
	need_sdl();
	Class *c = find_class(cls);
	if (!c) return nullptr;
	note("window", "create %dx%d at %d,%d style %x", cx, cy, x, y, style);
	Window *w = (Window *)calloc(1, sizeof *w);
	w->proc = c->proc;
	w->style = style;
	int left, top;
	main_screen(&left, &top);
	w->sdl = make_window(title, left + x, top + y, cx, cy, frame_flags(style), best_samples);
	w->samples = best_samples;
	if (!w->sdl) die("SDL window: %s", sdl.GetError());
	w->inside = inside_open(w->sdl);
	if (!w->inside) sdl.SetWindowMinimumSize(w->sdl, 320, 240);
	main_window = w;
	closing = false;
	uintptr_t create[] = {(uintptr_t)param, (uintptr_t)instance, (uintptr_t)menu, (uintptr_t)parent, (uintptr_t)cy, (uintptr_t)cx,
		(uintptr_t)y, (uintptr_t)x, style, (uintptr_t)title, (uintptr_t)cls, ex};
	w->proc(w, WM_NCCREATE, 0, (uintptr_t)create);
	w->proc(w, WM_CREATE, 0, (uintptr_t)create);
	if (style & WS_VISIBLE) ShowWindow(w, 1);
	return w;
}

static int API DestroyWindow(Window *w)
{
	w->proc(w, WM_DESTROY, 0, 0);
	sdl.DestroyWindow(w->sdl);
	if (main_window == w) main_window = nullptr;
	w->sdl = nullptr;
	return 1;
}

static int API DefWindowProcA(Window *w, DWORD msg, uintptr_t, uintptr_t)
{
	if (msg == WM_CLOSE) DestroyWindow(w);
	return msg == WM_NCCREATE;
}

static int *window_long(Window *w, int i)
{
	if (i == GWL_STYLE) return &w->style;
	if (i == GWL_USERDATA) return &w->user_data;
	die("window long %d is not supported", i);
}

static int API GetWindowLongA(Window *w, int i) { return *window_long(w, i); }

static int API SetWindowLongA(Window *w, int i, int v)
{
	int old = *window_long(w, i);
	*window_long(w, i) = v;
	return old;
}

static int screen(int what)
{
	SDL_DisplayMode m;
	int display = main_window ? sdl.GetWindowDisplayIndex(main_window->sdl) : 0;
	if (sdl.GetCurrentDisplayMode(display < 0 ? 0 : display, &m)) return 0;
	return what ? m.h : m.w;
}

static int API SetWindowPos(Window *w, void *, int x, int y, int cx, int cy, DWORD flags)
{
	enum { NOSIZE = 1, NOMOVE = 2 };
	if (w->inside) return 1;
	bool full = !(w->style & WS_CAPTION) && !(flags & NOSIZE) && cx >= screen(0) && cy >= screen(1);
	note("window", "%s %dx%d at %d,%d flags %x", full ? "fullscreen" : "place", cx, cy, x, y, flags);
	if (sdl.SetWindowFullscreen(w->sdl, full ? SDL_WINDOW_FULLSCREEN_DESKTOP : 0)) note("window", "fullscreen: %s", sdl.GetError());
	if (!full) {
		DWORD frame = frame_flags(w->style);
		sdl.SetWindowBordered(w->sdl, (SDL_bool)!(frame & SDL_WINDOW_BORDERLESS));
		sdl.SetWindowResizable(w->sdl, (SDL_bool)!!(frame & SDL_WINDOW_RESIZABLE));
		if (!(flags & NOSIZE)) sdl.SetWindowSize(w->sdl, cx, cy);
		int left, top;
		main_screen(&left, &top);
		if (!(flags & NOMOVE)) sdl.SetWindowPosition(w->sdl, left + x, top + y);
	}
	tell_size(w);
	return 1;
}

static int API SetWindowTextA(Window *w, const char *s)
{
	sdl.SetWindowTitle(w->sdl, s);
	return 1;
}

static int API GetSystemMetrics(int what)
{
	need_sdl();
	return what < 2 ? screen(what) : 0;
}

static int API GetWindowRect(Window *w, int *r)
{
	if (!w) {
		r[0] = r[1] = 0;
		r[2] = GetSystemMetrics(0);
		r[3] = GetSystemMetrics(1);
		return 1;
	}
	window_corner(w, &r[0], &r[1]);
	sdl.GetWindowSize(w->sdl, &r[2], &r[3]);
	r[2] += r[0];
	r[3] += r[1];
	return 1;
}

static int API MessageBoxA(void *, const char *text, const char *title, DWORD type)
{
	enum { ASKS = 4, KIND = 15, YES = 6, NO = 7 };
	fprintf(stderr, "foehn: message box \"%s\": %s\n", title ? title : "", text ? text : "");
	if ((type & KIND) != ASKS) return 1;
	const SDL_MessageBoxButtonData buttons[] = {{SDL_MESSAGEBOX_BUTTON_ESCAPEKEY_DEFAULT, NO, "No"}, {SDL_MESSAGEBOX_BUTTON_RETURNKEY_DEFAULT, YES, "Yes"}};
	const SDL_MessageBoxData box = {SDL_MESSAGEBOX_INFORMATION, nullptr, title ? title : "", text ? text : "", 2, buttons, nullptr};
	int answer = NO;
	return !sdl.ShowMessageBox(&box, &answer) && answer == YES ? YES : NO;
}

static void *API GetDC(Window *w) { return w; }

static int API GetDeviceCaps(void *, int what)
{
	enum { VREFRESH = 116, DESKTOPVERTRES, DESKTOPHORZRES };
	SDL_DisplayMode m;
	if (what != VREFRESH) return what == DESKTOPHORZRES || what == DESKTOPVERTRES ? screen(what == DESKTOPVERTRES) : 0;
	return sdl.GetCurrentDisplayMode(0, &m) ? 0 : m.refresh_rate;
}

static int API SwapBuffers(Window *w)
{
	static unsigned frames, last;
	sdl.GL_SwapWindow(w->sdl);
	frames++;
	if (now_ms() - last >= 5000) {
		last = now_ms();
		note("frames", "%u", frames);
	}
	return 1;
}

static void *API wglCreateContext(Window *w)
{
	void *c = sdl.GL_CreateContext(w->sdl);
	if (!c) die("GL context: %s", sdl.GetError());
	sdl.GL_LoadLibrary(nullptr);
	load_gl();
	return c;
}

static Window *drawn;
static void *API wglGetCurrentDC() { return drawn; }

static int API wglMakeCurrent(Window *w, void *c)
{
	drawn = w;
	return !sdl.GL_MakeCurrent(w ? w->sdl : nullptr, c);
}

static int API wglDeleteContext(void *c)
{
	sdl.GL_DeleteContext(c);
	return 1;
}

static int API wglSwapIntervalEXT(int n) { return !sdl.GL_SetSwapInterval(n); }

static int API wglChoosePixelFormatARB(Window *, const int *attr, const float *, DWORD room, int *formats, DWORD *found)
{
	*found = 0;
	int want = 0;
	for (; *attr; attr += 2)
		if (*attr == WGL_SAMPLES_ARB) want = attr[1];
	SDL_Window *probe = make_window("", 0, 0, 64, 64, 0, want);
	note("window", "%d samples: %s", want, probe ? "available" : sdl.GetError());
	if (!probe) return 1;
	sdl.DestroyWindow(probe);
	if (want > best_samples) best_samples = want;
	if (room) formats[(*found)++] = want + 1;
	return 1;
}

static int API SetPixelFormat(Window *w, int format, void *)
{
	note("window", "pixel format %d on a window with %d samples", format, w->samples);
	return 1;
}

static void *API wglGetProcAddress(const char *name)
{
	const Export own[] = {FN(wglSwapIntervalEXT), FN(wglChoosePixelFormatARB)};
	for (const Export &e : own)
		if (!strcmp(e.name, name)) return e.fn;
	void *p = gl_extension(name);
	if (!p) note("modules", "no GL extension function %s", name);
	return p;
}

static DWORD API timeGetTime() { return now_ms(); }

static DWORD API timeEndPeriod(DWORD)
{
	closing = true;
	return 0;
}

const Export user_exports[] = {
	FN(RegisterClassA), FN(UnregisterClassA), FN(CreateWindowExA), FN(DestroyWindow), FN(ShowWindow), FN(DefWindowProcA),
	FN(GetWindowLongA), FN(SetWindowLongA), FN(SetWindowPos), FN(SetWindowTextA),
	FN(GetWindowRect), FN(GetSystemMetrics),
	FN(MessageBoxA), FN(GetDC), FN(GetDeviceCaps), FN(SwapBuffers), FN(wglGetCurrentDC), FN(timeGetTime),
	FN(wglCreateContext), FN(wglMakeCurrent), FN(wglDeleteContext), FN(wglGetProcAddress),
	STUB(ReleaseDC, 1, void *, void *), STUB(AdjustWindowRectEx, 1, int *, DWORD, int, DWORD),
	STUB(LoadIconA, 1, void *, void *), STUB(LoadCursorA, 1, void *, void *), STUB(GetDesktopWindow, 0),
	STUB(SetForegroundWindow, 1, void *), STUB(SetFocus, 0, void *),
	STUB(GetStockObject, 1, int), STUB(ChoosePixelFormat, 1, void *, void *), FN(SetPixelFormat),
	STUB(timeBeginPeriod, 0, DWORD), FN(timeEndPeriod),
	{},
};
