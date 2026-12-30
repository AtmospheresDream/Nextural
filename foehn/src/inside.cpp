#include <SDL2/SDL_syswm.h>
#include <dlfcn.h>
#include <stdlib.h>
#include <stdio.h>

static Display *display;
static Window game, pane, editor;
static decltype(&XGetGeometry) geometry;
static decltype(&XSetInputFocus) focus;
static decltype(&XFlush) flush;
static decltype(&XMoveResizeWindow) resize;

bool inside_size(int *wide, int *tall)
{
	Window root;
	int x, y;
	unsigned w, h, border, depth;
	if (!game || !geometry(display, pane, &root, &x, &y, &w, &h, &border, &depth)) return false;
	*wide = (int)w;
	*tall = (int)h;
	return true;
}

void inside_fit(int wide, int tall)
{
	resize(display, game, 0, 0, wide, tall);
	flush(display);
}

void inside_focus(bool play)
{
	focus(display, play ? game : editor, RevertToParent, CurrentTime);
	flush(display);
}

bool inside_open(SDL_Window *window)
{
	game = 0;
	const char *name = getenv("QUARRY_X11");
	if (!name || !getenv("NEXTURAL_RUN") || sscanf(name, "%lu %lu", &pane, &editor) != 2 || !pane || !editor) return false;
	void *lib = dlopen("libSDL2-2.0.so.0", RTLD_NOW | RTLD_NOLOAD);
	void *x11 = dlopen("libX11.so.6", RTLD_NOW | RTLD_NOLOAD);
	if (!lib || !x11) return false;
	auto info = (decltype(&SDL_GetWindowWMInfo))dlsym(lib, "SDL_GetWindowWMInfo");
	auto place = (decltype(&XReparentWindow))dlsym(x11, "XReparentWindow");
	focus = (decltype(focus))dlsym(x11, "XSetInputFocus");
	geometry = (decltype(geometry))dlsym(x11, "XGetGeometry");
	flush = (decltype(flush))dlsym(x11, "XFlush");
	resize = (decltype(resize))dlsym(x11, "XMoveResizeWindow");
	SDL_SysWMinfo wm = {};
	SDL_VERSION(&wm.version);
	if (!info || !place || !focus || !geometry || !flush || !resize || !info(window, &wm) || wm.subsystem != SDL_SYSWM_X11) return false;
	display = wm.info.x11.display;
	game = wm.info.x11.window;
	place(display, game, pane, 0, 0);
	int w, h;
	if (!inside_size(&w, &h)) return false;
	inside_fit(w, h);
	setenv("QUARRY_ATTACHED", "1", 1);
	return true;
}
