#include "foehn.h"
#include <dlfcn.h>
#include <pthread.h>
#include <stdio.h>
#include <string.h>

enum { AL_SOURCE_STATE = 0x1010, AL_STOPPED = 0x1014, AL_FREQUENCY = 0x2001, AL_BITS = 0x2002, AL_CHANNELS = 0x2003, AL_INVALID_OPERATION = 0xA004 };

template <int V> static int quiet() { return V; }

static void make_names(int n, unsigned *out)
{
	static unsigned next;
	for (int i = 0; i < n; i++) out[i] = __atomic_add_fetch(&next, 1, __ATOMIC_SEQ_CST);
}

static void alGetSourcei(unsigned, int what, int *out) { *out = what == AL_SOURCE_STATE ? AL_STOPPED : 0; }

static void alGetBufferi(unsigned, int what, int *out)
{
	*out = what == AL_FREQUENCY ? 44100 : what == AL_BITS ? 16 : what == AL_CHANNELS ? 1 : 0;
}

static const char *alcGetString(void *, int) { return "Foehn silent\0"; }

#define QUIET(n, v) {#n, (void *)quiet<v>, true}

Export al_exports[] = {
	{"alGenBuffers", (void *)make_names, true}, {"alGenSources", (void *)make_names, true},
	{"alGetSourcei", (void *)alGetSourcei, true}, {"alGetBufferi", (void *)alGetBufferi, true},
	{"alcGetString", (void *)alcGetString, true},
	QUIET(alcOpenDevice, 1), QUIET(alcCreateContext, 1), QUIET(alcMakeContextCurrent, 1), QUIET(alcDestroyContext, 0),
	QUIET(alcCloseDevice, 1), QUIET(alGetError, 0), QUIET(alIsSource, 1), QUIET(alDistanceModel, 0),
	QUIET(alDeleteBuffers, 0), QUIET(alDeleteSources, 0), QUIET(alBufferData, 0),
	QUIET(alListenerf, 0), QUIET(alListenerfv, 0), QUIET(alSourcef, 0), QUIET(alSource3f, 0), QUIET(alSourcei, 0),
	QUIET(alSourcePlay, 0), QUIET(alSourcePause, 0), QUIET(alSourceStop, 0),
	QUIET(alSourceQueueBuffers, 0), QUIET(alSourceUnqueueBuffers, 0),
	{},
};

static int (*real_get_error)();
static void (*real_delete_buffers)(int, const unsigned *);
static void *(*real_open_device)(const char *);
static pthread_mutex_t buffers_lock = PTHREAD_MUTEX_INITIALIZER;
static unsigned refused[256];
static int refused_count, pending_error;

static void *open_device(const char *name)
{
	refused_count = 0;
	return real_open_device(name);
}

static int get_error()
{
	int e = real_get_error(), p = __atomic_exchange_n(&pending_error, 0, __ATOMIC_SEQ_CST);
	return p ? p : e;
}

static void delete_buffers(int n, const unsigned *ids)
{
	pthread_mutex_lock(&buffers_lock);
	int before = real_get_error(), kept = 0;
	for (int i = 0; i < refused_count; i++) {
		bool asked = false;
		for (int j = 0; j < n; j++) asked |= ids[j] == refused[i];
		if (asked) continue;
		real_delete_buffers(1, &refused[i]);
		if (real_get_error() == AL_INVALID_OPERATION) refused[kept++] = refused[i];
	}
	refused_count = kept;
	real_delete_buffers(n, ids);
	int e = real_get_error();
	for (int j = 0; e == AL_INVALID_OPERATION && j < n && refused_count < 256; j++) refused[refused_count++] = ids[j];
	if (before || e) {
		int none = 0;
		__atomic_compare_exchange_n(&pending_error, &none, before ? before : e, false, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST);
	}
	pthread_mutex_unlock(&buffers_lock);
}

static const struct {
	const char *name;
	void *fn, **real;
} shims[] = {
	{"alGetError", (void *)get_error, (void **)&real_get_error},
	{"alDeleteBuffers", (void *)delete_buffers, (void **)&real_delete_buffers},
	{"alcOpenDevice", (void *)open_device, (void **)&real_open_device},
};

void load_al()
{
	void *lib = dlopen("libopenal.so.1", RTLD_NOW);
	if (!lib) {
		fprintf(stderr, "foehn: no sound: %s. Install the 32-bit OpenAL library: libopenal1:i386 on Debian and Ubuntu, lib32-openal on Arch, openal-soft.i686 on Fedora\n",
			dlerror());
		return;
	}
	for (Export *e = al_exports; e->name; e++) {
		e->fn = dlsym(lib, e->name);
		e->stub = false;
		if (!e->fn) die("%s is missing from the OpenAL library", e->name);
		for (auto &shim : shims) {
			if (strcmp(e->name, shim.name)) continue;
			*shim.real = e->fn;
			e->fn = shim.fn;
		}
	}
}
