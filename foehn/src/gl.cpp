#define GL_GLEXT_PROTOTYPES
#include "foehn.h"
#include "sdl.h"
#include <GL/gl.h>
#include <GL/glext.h>
#include <string.h>

enum {
#define G(n) I_##n,
#include "gl_names.inc"
#undef G
	GL_COUNT
};

static void *real[GL_COUNT];

template <int I, class F> struct Shim;
template <int I, class R, class... A> struct Shim<I, R(A...)> {
	static R API call(A... a) { return ((R(*)(A...))real[I])(a...); }
};

template <> struct Shim<I_glFinish, void()> {
	static void API call()
	{
		static PFNGLFENCESYNCPROC fence;
		static PFNGLCLIENTWAITSYNCPROC wait;
		static PFNGLDELETESYNCPROC done;
		if (!fence) {
			fence = (PFNGLFENCESYNCPROC)sdl.GL_GetProcAddress("glFenceSync");
			wait = (PFNGLCLIENTWAITSYNCPROC)sdl.GL_GetProcAddress("glClientWaitSync");
			done = (PFNGLDELETESYNCPROC)sdl.GL_GetProcAddress("glDeleteSync");
		}
		GLsync s = fence && wait && done ? fence(GL_SYNC_GPU_COMMANDS_COMPLETE, 0) : nullptr;
		if (!s) return ((void (*)())real[I_glFinish])();
		while (wait(s, GL_SYNC_FLUSH_COMMANDS_BIT, 1000000000) == GL_TIMEOUT_EXPIRED) {}
		done(s);
	}
};

const Export gl_exports[] = {
#define G(n) {#n, (void *)Shim<I_##n, decltype(n)>::call, false},
#include "gl_names.inc"
#undef G
	{},
};

void load_gl()
{
	for (int i = 0; i < GL_COUNT; i++) real[i] = sdl.GL_GetProcAddress(gl_exports[i].name);
}

void *gl_extension(const char *name)
{
	for (int i = 0; i < GL_COUNT; i++)
		if (!strcmp(gl_exports[i].name, name)) return real[i] ? gl_exports[i].fn : nullptr;
	return nullptr;
}
