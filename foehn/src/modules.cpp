#include "modules.h"
#include <fcntl.h>
#include <limits.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/mman.h>
#include <unistd.h>

Module modules[MAX_MODULES];

enum { ATTACH = 1, THREAD_ATTACH = 2, THREAD_DETACH = 3 };
enum { FILE_NOT_FOUND = 2, OUT_OF_MEMORY = 8, PROC_NOT_FOUND = 127, INIT_FAILED = 1114 };

struct Thread {
	Teb *teb;
	void *data[MAX_MODULES];
	void *fls[32];
	Thread *next;
};

static Thread *threads;
static void(API *fls_callbacks[32])(void *);
static pthread_mutex_t load_lock = PTHREAD_RECURSIVE_MUTEX_INITIALIZER_NP, thread_lock = PTHREAD_MUTEX_INITIALIZER;

static bool read_tls(Module *m, uint32_t number)
{
	uint32_t at = pe_dir(m->base, 9), base = (uint32_t)m->base;
	if (!at) return true;
	if (!within(m->size, at, sizeof(TlsDirectory))) return false;
	TlsDirectory d = *(TlsDirectory *)(m->base + at);
	if (d.end < d.start || (d.end > d.start && !within(m->size, d.start - base, d.end - d.start)) || d.zeros > 0x1000000) return false;
	if (d.index - base < HEADER || !within(m->size, d.index - base, 4)) return false;
	*(uint32_t *)d.index = number;
	for (uint32_t f = d.callbacks - base; d.callbacks; f += 4) {
		if (!within(m->size, f, 4)) return false;
		uint32_t to = *(uint32_t *)(m->base + f);
		if (!to) break;
		if (to - base >= m->size) return false;
	}
	m->tls = d;
	return true;
}

static void add_tls_block(Thread *t, int i)
{
	const TlsDirectory &d = modules[i].tls;
	if (!d.index || t->data[i]) return;
	size_t n = d.end - d.start;
	t->data[i] = calloc(1, n + d.zeros + 16);
	if (!t->data[i]) die("no memory for a thread");
	if (n) memcpy(t->data[i], (void *)d.start, n);
}

static int call_entry(Module *m, DWORD reason)
{
	if (m->tls.callbacks)
		for (auto *f = (void(API **)(void *, DWORD, void *))m->tls.callbacks; *f; f++) (*f)(m->base, reason, nullptr);
	uint32_t entry = pe32(m->base, 0x28);
	return entry ? ((int(API *)(void *, DWORD, void *))(m->base + entry))(m->base, reason, nullptr) : 1;
}

static void tell_modules(DWORD reason)
{
	for (int i = 1; i < MAX_MODULES; i++)
		if (modules[i].attached && !modules[i].quiet) call_entry(&modules[i], reason);
}

void thread_started(Teb *teb)
{
	Thread *t = (Thread *)calloc(1, sizeof *t);
	t->teb = teb;
	teb->thread_data = t->data;
	pthread_mutex_lock(&thread_lock);
	t->next = threads;
	threads = t;
	for (int i = 1; i < MAX_MODULES; i++)
		if (modules[i].attached) add_tls_block(t, i);
	pthread_mutex_unlock(&thread_lock);
	tell_modules(THREAD_ATTACH);
}

static Thread *this_thread() { return (Thread *)((uint8_t *)teb()->thread_data - offsetof(Thread, data)); }

void thread_ended(Teb *)
{
	Thread *t = this_thread();
	for (int i = 0; i < 32; i++)
		if (void *v = t->fls[i]) {
			t->fls[i] = nullptr;
			if (fls_callbacks[i]) fls_callbacks[i](v);
		}
	tell_modules(THREAD_DETACH);
	pthread_mutex_lock(&thread_lock);
	Thread **at = &threads;
	while (*at != t) at = &(*at)->next;
	*at = t->next;
	pthread_mutex_unlock(&thread_lock);
	for (void *p : t->data) free(p);
	free(t);
}

static const char *base_name(const char *path)
{
	const char *s = path;
	for (const char *c = path; *c; c++)
		if (*c == '/' || *c == '\\') s = c + 1;
	return s;
}

static const char *with_extension(const char *name, char *out, size_t room)
{
	size_t n = snprintf(out, room, "%s%s", name, strchr(base_name(name), '.') ? "" : ".dll");
	if (n && n < room && out[n - 1] == '.') out[n - 1] = 0;
	return out;
}

static void *const NATIVE = (void *)0x10000;

bool is_native(const char *dll)
{
	static const char *const known[] = {
		"kernel32", "user32", "gdi32", "opengl32", "winmm", "xinput1_4", "openal32",
		"msvcrt", "ntdll", "ws2_32", "bcrypt", "bcryptprimitives", "userenv", "api-ms-win-core-synch-l1-2-0",
	};
	for (const char *k : known) {
		size_t n = strlen(k);
		if (!strncasecmp(dll, k, n) && (!dll[n] || !strcasecmp(dll + n, ".dll"))) return true;
	}
	return false;
}

static Module *find_module(const char *name)
{
	char want[PATH_MAX];
	with_extension(name, want, sizeof want);
	for (Module &m : modules)
		if (m.base && !strcasecmp(base_name(want), base_name(m.path))) return &m;
	return nullptr;
}

Module *module_at(const void *p)
{
	for (Module &m : modules)
		if (m.base && (uintptr_t)p - (uintptr_t)m.base < m.size) return &m;
	return nullptr;
}

static Module *refuse(DWORD error)
{
	teb()->last_error = error;
	return nullptr;
}

static Module *load_locked(const char *name)
{
	char want[PATH_MAX], path[PATH_MAX], full[PATH_MAX];
	if (Module *m = find_module(name)) return m;
	if (!strcasecmp(base_name(name), "steam_api.dll")) {
		note("modules", "the Windows Steam library cannot reach a Linux Steam client, not loaded");
		return refuse(MOD_NOT_FOUND);
	}
	with_extension(name, want, sizeof want);
	size_t n = base_name(want) == want ? base_name(image_path) - image_path : 0;
	if ((size_t)snprintf(full, sizeof full, "%.*s%s", (int)n, image_path, want) >= sizeof full) return refuse(MOD_NOT_FOUND);
	int i = 1;
	while (i < MAX_MODULES && modules[i].path) i++;
	if (i == MAX_MODULES) return refuse(OUT_OF_MEMORY);
	int fd = resolve(full, path) ? open_beneath(path, O_RDONLY) : -1;
	if (fd < 0 || !realpath(path, full)) {
		if (fd >= 0) close(fd);
		note("modules", "no file %s", path);
		return refuse(MOD_NOT_FOUND);
	}
	Module *m = &modules[i];
	uint8_t *base = map_image(fd, full, &m->size);
	if (!base) return refuse(BAD_EXE_FORMAT);
	m->path = strdup(full);
	m->base = base;
	DWORD error = bind_imports(m, true);
	if (!error && !read_tls(m, i)) error = BAD_EXE_FORMAT;
	if (error == BAD_EXE_FORMAT) refuse_image(full, "the file is damaged");
	if (!error) {
		protect_image(base, m->size);
		pthread_mutex_lock(&thread_lock);
		for (Thread *t = threads; t; t = t->next) add_tls_block(t, i);
		m->attached = true;
		pthread_mutex_unlock(&thread_lock);
		if (!call_entry(m, ATTACH)) error = INIT_FAILED;
	}
	if (!error) return m;
	note("modules", "%s did not start (%u)", full, error);
	m->attached = false;
	m->base = nullptr;
	if (error != INIT_FAILED) munmap(base, m->size);
	return refuse(error);
}

Module *load_module(const char *name)
{
	pthread_mutex_lock(&load_lock);
	Module *m = load_locked(name);
	pthread_mutex_unlock(&load_lock);
	return m;
}

void *module_export(Module *m, const char *name, int depth)
{
	uint32_t at = pe_dir(m->base, 0), size = pe32(m->base, 0x7C);
	if (!at || !within(m->size, at, 40)) return nullptr;
	const uint32_t *d = (uint32_t *)(m->base + at);
	uint32_t first = d[4], count = d[5], named = d[6], i = count;
	if (!within(m->size, d[7], 4ull * count) || !within(m->size, d[8], 4ull * named) || !within(m->size, d[9], 2ull * named)) return nullptr;
	const uint32_t *names = (uint32_t *)(m->base + d[8]);
	const WORD *ordinals = (WORD *)(m->base + d[9]);
	if ((uintptr_t)name >> 16) {
		for (uint32_t k = 0; k < named && i == count; k++) {
			const char *s = image_text(m, names[k]);
			if (s && !strcmp(s, name)) i = ordinals[k];
		}
	} else {
		i = (uintptr_t)name - first;
	}
	uint32_t rva = i < count ? ((uint32_t *)(m->base + d[7]))[i] : 0;
	if (!rva || rva >= m->size) return nullptr;
	if (rva - at >= size) return m->base + rva;
	const char *forward = image_text(m, rva);
	if (!forward || depth == 8) return nullptr;
	char target[256];
	snprintf(target, sizeof target, "%s", forward);
	char *dot = strrchr(target, '.');
	if (!dot) return nullptr;
	*dot = 0;
	const char *symbol = dot[1] == '#' ? (char *)(strtoul(dot + 2, nullptr, 10) & 0xFFFF) : dot + 1;
	if (is_native(target)) {
		const Export *e = (uintptr_t)symbol >> 16 ? lookup(symbol, true) : nullptr;
		return e ? e->fn : nullptr;
	}
	Module *to = load_module(target);
	return to ? module_export(to, symbol, depth + 1) : nullptr;
}

static void *get_module(const char *name)
{
	if (!name) return image_base;
	if (Module *m = find_module(name)) return m->base;
	if (is_native(name)) return NATIVE;
	note("modules", "no module %s", name);
	return refuse(MOD_NOT_FOUND);
}

static void *load_library(const char *name)
{
	if (!find_module(name) && is_native(base_name(name))) return NATIVE;
	Module *m = load_module(name);
	return m ? m->base : nullptr;
}

static void *API GetModuleHandleA(const char *name) { return get_module(name); }
static void *API LoadLibraryA(const char *name) { return load_library(name); }
static void *API LoadLibraryExA(const char *name, HANDLE, DWORD) { return load_library(name); }

struct Utf8 {
	char s[PATH_MAX];
	const char *arg;
	Utf8(const uint16_t *w) : arg(w ? s : nullptr) { if (w) to_utf8(w, s, sizeof s); }
};

static void *API GetModuleHandleW(const uint16_t *name) { return get_module(Utf8(name).arg); }
static void *API LoadLibraryW(const uint16_t *name) { return load_library(Utf8(name).arg); }
static void *API LoadLibraryExW(const uint16_t *name, HANDLE, DWORD) { return load_library(Utf8(name).arg); }

static int module_handle_ex(DWORD flags, const void *address, const char *name, void **out)
{
	Module *m = flags & 4 ? module_at(address) : nullptr;
	*out = m ? m->base : flags & 4 ? nullptr : get_module(name);
	return *out ? 1 : (refuse(MOD_NOT_FOUND), 0);
}

static int API GetModuleHandleExA(DWORD flags, const char *name, void **out) { return module_handle_ex(flags, name, name, out); }

static int API GetModuleHandleExW(DWORD flags, const uint16_t *name, void **out)
{
	return module_handle_ex(flags, name, flags & 4 ? nullptr : Utf8(name).arg, out);
}

static int API FreeLibrary(void *) { return 1; }

static int API DisableThreadLibraryCalls(void *h)
{
	Module *m = module_at(h);
	if (!m || m->tls.index) return refuse(MOD_NOT_FOUND), 0;
	return m->quiet = true;
}

static void *API GetProcAddress(void *h, const char *name)
{
	Module *m = module_at(h), *caller = module_at(__builtin_return_address(0));
	void *p = nullptr;
	if (m && m->base == h) {
		p = module_export(m, name);
	} else if ((uintptr_t)name >> 16) {
		const Export *e = lookup(name, caller && caller != modules);
		p = e ? e->fn : nullptr;
	}
	if (!p) {
		note("modules", "no export %s", (uintptr_t)name >> 16 ? name : "by ordinal");
		refuse(PROC_NOT_FOUND);
	}
	return p;
}

static bool file_name(void *h, char *out)
{
	Module *m = h ? module_at(h) : modules;
	if (!m) return refuse(MOD_NOT_FOUND), false;
	dos_path(m->path, out, PATH_MAX);
	return true;
}

static DWORD API GetModuleFileNameA(void *h, char *out, DWORD room)
{
	char path[PATH_MAX];
	if (!file_name(h, path) || !room) return 0;
	size_t n = snprintf(out, room, "%s", path);
	return n < room ? n : (teb()->last_error = 122, room);
}

static DWORD API GetModuleFileNameW(void *h, uint16_t *out, DWORD room)
{
	char path[PATH_MAX];
	uint16_t wide[PATH_MAX];
	if (!file_name(h, path) || !room) return 0;
	size_t n = to_utf16(path, wide, PATH_MAX);
	size_t keep = n < room ? n : room - 1;
	memcpy(out, wide, keep * 2);
	out[keep] = 0;
	return n < room ? n : (teb()->last_error = 122, room);
}

static uint32_t fls_used;

static DWORD API FlsAlloc(void(API *callback)(void *))
{
	for (DWORD i = 0; i < 32; i++)
		if (!(__atomic_fetch_or(&fls_used, 1u << i, __ATOMIC_SEQ_CST) >> i & 1)) {
			fls_callbacks[i] = callback;
			return i;
		}
	return 0xFFFFFFFF;
}

static int API FlsFree(DWORD i)
{
	if (i >= 32) return 0;
	fls_callbacks[i] = nullptr;
	__atomic_fetch_and(&fls_used, ~(1u << i), __ATOMIC_SEQ_CST);
	return 1;
}

static void *API FlsGetValue(DWORD i) { return i < 32 ? this_thread()->fls[i] : nullptr; }

static int API FlsSetValue(DWORD i, void *v)
{
	if (i >= 32) return 0;
	this_thread()->fls[i] = v;
	return 1;
}

const Export module_exports[] = {
	FN(GetModuleHandleA), FN(LoadLibraryA), FN(GetProcAddress), FN(GetModuleFileNameA),
	{},
};

const Export module_dll_exports[] = {
	FN(GetModuleHandleW), FN(GetModuleHandleExA), FN(GetModuleHandleExW), FN(LoadLibraryW), FN(LoadLibraryExA), FN(LoadLibraryExW),
	FN(GetModuleFileNameW), FN(FreeLibrary), FN(DisableThreadLibraryCalls), FN(FlsAlloc), FN(FlsFree), FN(FlsGetValue), FN(FlsSetValue),
	{},
};
