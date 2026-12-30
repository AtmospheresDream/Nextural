#pragma once
#include "foehn.h"
#include <SDL2/SDL.h>

#define SDL_CALLS(X) \
	X(Init) X(GetError) X(PollEvent) X(CreateWindow) X(DestroyWindow) X(ShowWindow) X(HideWindow) X(SetWindowTitle) \
	X(SetWindowSize) X(SetWindowPosition) X(GetWindowSize) X(GetWindowPosition) X(GetCurrentDisplayMode) X(GetDisplayBounds) \
	X(MinimizeWindow) X(MaximizeWindow) X(RestoreWindow) X(SetWindowFullscreen) X(SetWindowBordered) X(SetWindowResizable) \
	X(SetWindowMinimumSize) X(GetWindowDisplayIndex) \
	X(WarpMouseInWindow) X(SetRelativeMouseMode) X(ShowCursor) \
	X(NumJoysticks) X(IsGameController) X(GameControllerOpen) X(GameControllerClose) X(GameControllerGetAttached) \
	X(GameControllerGetAxis) X(GameControllerGetButton) X(GameControllerName) \
	X(GL_SetAttribute) X(GL_CreateContext) X(GL_DeleteContext) X(GL_MakeCurrent) X(GL_GetCurrentContext) X(GL_SwapWindow) \
	X(GL_SetSwapInterval) X(GL_GetProcAddress) X(GL_LoadLibrary) X(SetClipboardText) X(GetClipboardText) X(free) X(ShowMessageBox)

struct Sdl {
#define X(n) decltype(&SDL_##n) n;
	SDL_CALLS(X)
#undef X
};

extern Sdl sdl;

enum { WM_MOVE = 3, WM_SIZE = 5, WM_ACTIVATE = 6, WM_CLOSE = 0x10 };

struct Window;
typedef int(API *WndProc)(Window *, DWORD, uintptr_t, uintptr_t);

struct Window {
	SDL_Window *sdl;
	WndProc proc;
	int style, user_data, samples, cx, cy;
	bool inside, playing;
};

extern Window *main_window;

static inline uintptr_t pack(int x, int y) { return (y & 0xFFFF) << 16 | (x & 0xFFFF); }

void tell_size(Window *w);
void main_screen(int *x, int *y);
void window_corner(Window *w, int *x, int *y);

bool inside_open(SDL_Window *window);
bool inside_size(int *wide, int *tall);
void inside_focus(bool play);
void inside_fit(int wide, int tall);
