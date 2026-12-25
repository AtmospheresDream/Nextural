#include "foehn.h"
#include "modules.h"
#include <errno.h>
#include <malloc.h>
#include <pthread.h>
#include <sched.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/epoll.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>

static const uint64_t EPOCH_1601 = 116444736000000000ull;
static const uint64_t NEVER = ~0ull;
static const DWORD INFINITE = 0xFFFFFFFF, WAIT_TIMEOUT = 0x102, WAIT_FAILED = 0xFFFFFFFF;
static const uintptr_t OBJECT_TAG = 0x40000;
static const size_t STACK_SIZE = 8 << 20;

static uint64_t now_ns(clockid_t c = CLOCK_MONOTONIC)
{
	struct timespec t;
	clock_gettime(c, &t);
	return t.tv_sec * 1000000000ull + t.tv_nsec;
}

static struct timespec to_timespec(uint64_t ns)
{
	struct timespec t;
	t.tv_sec = ns / 1000000000;
	t.tv_nsec = ns % 1000000000;
	return t;
}

DWORD now_ms() { return now_ns() / 1000000; }

static void sleep_until(uint64_t ns)
{
	struct timespec t = to_timespec(ns);
	while (clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &t, nullptr) == EINTR) {}
}

static DWORD API GetTickCount() { return now_ms(); }

static int API QueryPerformanceCounter(uint64_t *v)
{
	*v = now_ns();
	return 1;
}

static void API GetSystemTimeAsFileTime(uint64_t *ft) { *ft = now_ns(CLOCK_REALTIME) / 100 + EPOCH_1601; }

static DWORD API GetTimeZoneInformation(int32_t *tz)
{
	time_t t = time(nullptr);
	struct tm lt;
	localtime_r(&t, &lt);
	memset(tz, 0, 172);
	tz[0] = -lt.tm_gmtoff / 60;
	return 0;
}

struct Object {
	int refs;
	bool signaled, manual;
	uint64_t due, period;
	DWORD(API *entry)(void *);
	void *arg;
	DWORD tid, suspended;
};

static pthread_mutex_t objects_lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t objects_changed = PTHREAD_COND_INITIALIZER;
static Object *objects[16384];

struct Locked {
	Locked() { pthread_mutex_lock(&objects_lock); }
	~Locked() { pthread_mutex_unlock(&objects_lock); }
};

static __thread bool game_thread;
static int working;

static void rest()
{
	Locked lock;
	if (!--working && window_gone) pthread_cond_broadcast(&objects_changed);
}

static void work()
{
	Locked lock;
	while (window_gone) pthread_cond_wait(&objects_changed, &objects_lock);
	working++;
}

void window_ended(bool gone)
{
	Locked lock;
	window_gone = gone;
	pthread_cond_broadcast(&objects_changed);
	struct timespec limit = to_timespec(now_ns() + 2000000000ull);
	while (window_gone && working > game_thread)
		if (pthread_cond_clockwait(&objects_changed, &objects_lock, CLOCK_MONOTONIC, &limit)) {
			note("process", "a thread of the game still works after the window");
			break;
		}
}

static void API Sleep(DWORD ms)
{
	if (game_thread) rest();
	if (ms) sleep_until(now_ns() + ms * 1000000ull);
	else sched_yield();
	if (game_thread) work();
}

static int refuse(DWORD error)
{
	teb()->last_error = error;
	return 0;
}

static Object **slot_of(HANDLE h)
{
	uintptr_t v = (uintptr_t)h - OBJECT_TAG;
	Object **slot = v % 4 || v / 4 >= sizeof objects / sizeof *objects ? nullptr : &objects[v / 4];
	return slot && *slot ? slot : nullptr;
}

static HANDLE add_object(Object *o)
{
	Locked lock;
	for (Object *&slot : objects)
		if (!slot) {
			slot = o;
			return (HANDLE)(OBJECT_TAG + 4 * (&slot - objects));
		}
	refuse(4);
	return nullptr;
}

static Object *new_object(bool manual, bool signaled)
{
	Object *o = (Object *)calloc(1, sizeof *o);
	o->refs = 1;
	o->manual = manual;
	o->signaled = signaled;
	o->due = NEVER;
	return o;
}

static void drop(Object *o)
{
	if (!--o->refs) free(o);
}

bool close_object(HANDLE h)
{
	Locked lock;
	Object **slot = slot_of(h);
	if (!slot) return refuse(6);
	drop(*slot);
	*slot = nullptr;
	return true;
}

static void set_signal(Object *o, bool on)
{
	o->signaled = on;
	pthread_cond_broadcast(&objects_changed);
}

static pthread_t start_thread(void *(*fn)(void *), void *arg)
{
	pthread_t t = 0;
	pthread_attr_t a;
	pthread_attr_init(&a);
	pthread_attr_setstacksize(&a, STACK_SIZE);
	int e = pthread_create(&t, &a, fn, arg);
	pthread_attr_destroy(&a);
	return e ? 0 : t;
}

static void *run_thread(void *p)
{
	Object *o = (Object *)p;
	enter_thread();
	{
		Locked lock;
		o->tid = teb()->tid;
		pthread_cond_broadcast(&objects_changed);
		while (o->suspended) pthread_cond_wait(&objects_changed, &objects_lock);
		game_thread = (uint32_t)o->entry - (uint32_t)image_base < pe32(image_base, 0x50);
		working += game_thread;
	}
	o->entry(o->arg);
	if (game_thread) rest();
	leave_thread();
	Locked lock;
	set_signal(o, true);
	drop(o);
	return nullptr;
}

static HANDLE API CreateThread(void *, DWORD, void *entry, void *arg, DWORD flags, DWORD *tid)
{
	Object *o = new_object(true, false);
	o->entry = (DWORD(API *)(void *))entry;
	o->arg = arg;
	o->suspended = flags >> 2 & 1;
	o->refs = 3;
	HANDLE h = add_object(o);
	pthread_t t = h ? start_thread(run_thread, o) : 0;
	if (t) pthread_detach(t);
	Locked lock;
	while (t && !o->tid) pthread_cond_wait(&objects_changed, &objects_lock);
	if (tid) *tid = o->tid;
	drop(o);
	if (t) return h;
	if (h) *slot_of(h) = nullptr;
	free(o);
	refuse(8);
	return nullptr;
}

static DWORD API ResumeThread(HANDLE h)
{
	Locked lock;
	Object **slot = slot_of(h);
	if (!slot) return refuse(6), WAIT_FAILED;
	DWORD was = (*slot)->suspended;
	(*slot)->suspended = 0;
	pthread_cond_broadcast(&objects_changed);
	return was;
}

static Teb *program;

bool outlived_game() { return closing && teb() != program; }

static void *run_entry(void *entry)
{
	enter_thread();
	program = teb();
	DWORD code = ((DWORD(*)())entry)();
	note("process", "the program returned %u", code);
	fflush(nullptr);
	leave(code);
}

void run_program(void *entry)
{
	pthread_t t = start_thread(run_entry, entry);
	if (!t) die("cannot start the main thread");
	pthread_join(t, nullptr);
	leave(1);
}

static HANDLE API CreateEventA(void *, int manual, int signaled, const char *) { return add_object(new_object(manual, signaled)); }
static HANDLE API CreateWaitableTimerA(void *, int manual, const char *) { return add_object(new_object(manual, false)); }

static int change_event(HANDLE h, bool on)
{
	Locked lock;
	Object **slot = slot_of(h);
	if (!slot) return refuse(6);
	set_signal(*slot, on);
	return 1;
}

static int API SetEvent(HANDLE h) { return change_event(h, true); }
static int API ResetEvent(HANDLE h) { return change_event(h, false); }

static Object *watched[0x10000];
static int watch_queue = -1;

static void *signal_arrivals(void *)
{
	struct epoll_event got[16];
	for (;;) {
		int n = epoll_wait(watch_queue, got, 16, -1);
		Locked lock;
		for (int i = 0; i < n; i++) {
			Object *o = watched[got[i].data.fd];
			if (o && !o->signaled) set_signal(o, true);
		}
	}
	return nullptr;
}

bool watch_arrivals(int fd, HANDLE event)
{
	Locked lock;
	if ((unsigned)fd >= sizeof watched / sizeof *watched) return false;
	Object **slot = event ? slot_of(event) : nullptr;
	if (event && !slot) return false;
	if (watched[fd]) {
		epoll_ctl(watch_queue, EPOLL_CTL_DEL, fd, nullptr);
		drop(watched[fd]);
		watched[fd] = nullptr;
	}
	if (!event) return true;
	if (watch_queue < 0) {
		watch_queue = epoll_create1(EPOLL_CLOEXEC);
		pthread_t t = watch_queue < 0 ? 0 : start_thread(signal_arrivals, nullptr);
		if (!t) die("cannot watch sockets");
		pthread_detach(t);
	}
	struct epoll_event want = {};
	want.events = EPOLLIN | EPOLLET;
	want.data.fd = fd;
	(*slot)->refs++;
	watched[fd] = *slot;
	if (!epoll_ctl(watch_queue, EPOLL_CTL_ADD, fd, &want)) return true;
	drop(watched[fd]);
	watched[fd] = nullptr;
	return false;
}

static int API SetWaitableTimer(HANDLE h, const int64_t *due, int period, void *, void *, int)
{
	Locked lock;
	Object **slot = slot_of(h);
	if (!slot) return refuse(6);
	int64_t delay = *due < 0 ? -*due : *due - (int64_t)(now_ns(CLOCK_REALTIME) / 100 + EPOCH_1601);
	(*slot)->due = now_ns() + (delay > 0 ? delay * 100ull : 0);
	(*slot)->period = period * 1000000ull;
	set_signal(*slot, false);
	return 1;
}

static bool ready(Object *o, uint64_t now, uint64_t *wake)
{
	if (o->due <= now) {
		o->signaled = true;
		o->due = o->period ? o->due + ((now - o->due) / o->period + 1) * o->period : NEVER;
	}
	if (!o->signaled && o->due < *wake) *wake = o->due;
	return o->signaled;
}

static DWORD API WaitForMultipleObjects(DWORD n, const HANDLE *handles, int all, DWORD ms)
{
	Object *o[64];
	Locked lock;
	for (DWORD i = 0; i < n || !n; i++) {
		Object **slot = i < 64 && n ? slot_of(handles[i]) : nullptr;
		if (!slot) return refuse(n && n <= 64 ? 6 : 87), WAIT_FAILED;
		o[i] = *slot;
	}
	for (DWORD i = 0; i < n; i++) o[i]->refs++;
	uint64_t limit = ms == INFINITE ? NEVER : now_ns() + ms * 1000000ull;
	DWORD answer = WAIT_TIMEOUT;
	for (;;) {
		uint64_t now = now_ns(), wake = limit;
		DWORD count = 0, first = 0;
		for (DWORD i = n; i--;)
			if (ready(o[i], now, &wake)) count++, first = i;
		if (all ? count == n : count) {
			for (DWORD i = all ? 0 : first; i < (all ? n : first + 1); i++)
				if (!o[i]->manual) o[i]->signaled = false;
			answer = all ? 0 : first;
			break;
		}
		if (now >= limit) break;
		struct timespec t = to_timespec(wake);
		if (wake == NEVER) pthread_cond_wait(&objects_changed, &objects_lock);
		else pthread_cond_clockwait(&objects_changed, &objects_lock, CLOCK_MONOTONIC, &t);
	}
	for (DWORD i = 0; i < n; i++) drop(o[i]);
	return answer;
}

static DWORD API WaitForSingleObject(HANDLE h, DWORD ms) { return WaitForMultipleObjects(1, &h, 0, ms); }

static_assert(sizeof(pthread_mutex_t) == 24, "a mutex must fit CRITICAL_SECTION");

static void API InitializeCriticalSection(pthread_mutex_t *m)
{
	pthread_mutexattr_t a;
	pthread_mutexattr_init(&a);
	pthread_mutexattr_settype(&a, PTHREAD_MUTEX_RECURSIVE);
	pthread_mutex_init(m, &a);
}

static void API EnterCriticalSection(pthread_mutex_t *m) { pthread_mutex_lock(m); }
static void API LeaveCriticalSection(pthread_mutex_t *m) { pthread_mutex_unlock(m); }
static void API DeleteCriticalSection(pthread_mutex_t *m) { pthread_mutex_destroy(m); }

static int32_t API InterlockedIncrement(int32_t *p) { return __atomic_add_fetch(p, 1, __ATOMIC_SEQ_CST); }
static int32_t API InterlockedDecrement(int32_t *p) { return __atomic_sub_fetch(p, 1, __ATOMIC_SEQ_CST); }
static int32_t API InterlockedExchange(int32_t *p, int32_t v) { return __atomic_exchange_n(p, v, __ATOMIC_SEQ_CST); }

static uint64_t tls_used;

static DWORD API TlsAlloc()
{
	for (DWORD i = 0; i < 64; i++)
		if (!(__atomic_fetch_or(&tls_used, 1ull << i, __ATOMIC_SEQ_CST) >> i & 1)) return i;
	return 0xFFFFFFFF;
}

static int API TlsFree(DWORD i)
{
	__atomic_fetch_and(&tls_used, ~(1ull << i), __ATOMIC_SEQ_CST);
	return 1;
}

static void *API TlsGetValue(DWORD i)
{
	teb()->last_error = 0;
	return i < 64 ? teb()->tls[i] : nullptr;
}

static int API TlsSetValue(DWORD i, void *v)
{
	if (i >= 64) return 0;
	teb()->tls[i] = v;
	return 1;
}

static DWORD API GetLastError() { return teb()->last_error; }
static void API SetLastError(DWORD e) { teb()->last_error = e; }
static DWORD API GetCurrentThreadId() { return teb()->tid; }
static DWORD API GetCurrentProcessId() { return teb()->pid; }

static const size_t HEAP_TAIL = 16;

extern uint32_t live_blocks[1 << 23];
uint32_t live_blocks[1 << 23];

static void *mark_block(void *p)
{
	uint32_t slot = (uint32_t)p / 16;
	if (p) __atomic_fetch_or(&live_blocks[slot / 32], 1u << slot % 32, __ATOMIC_RELAXED);
	return p;
}

static bool is_block(void *p, bool release)
{
	uint32_t slot = (uint32_t)p / 16, bit = 1u << slot % 32, *word = &live_blocks[slot / 32];
	if ((uint32_t)p % 16 == 0 && (release ? __atomic_fetch_and(word, ~bit, __ATOMIC_RELAXED) : *word) & bit) return true;
	note("heap", "%p is not a live block", p);
	teb()->last_error = 87;
	return false;
}

static void *API HeapAlloc(HANDLE, DWORD, size_t n) { return n > 0xFFFFFFE0 ? nullptr : mark_block(calloc(1, n + HEAP_TAIL)); }

static void *API HeapReAlloc(HANDLE, DWORD flags, void *p, size_t n)
{
	if (n > 0xFFFFFFE0 || !is_block(p, true)) return nullptr;
	size_t old = malloc_usable_size(p);
	if (flags & 0x10) {
		mark_block(p);
		return n + HEAP_TAIL <= old ? p : nullptr;
	}
	bool keep = closing;
	uint8_t *q = (uint8_t *)realloc(keep ? nullptr : p, n + HEAP_TAIL);
	if (!q) {
		mark_block(p);
		return nullptr;
	}
	if (keep) memcpy(q, p, n + HEAP_TAIL < old ? n + HEAP_TAIL : old);
	if (n + HEAP_TAIL > old) memset(q + old, 0, n + HEAP_TAIL - old);
	memset(q + n, 0, HEAP_TAIL);
	return mark_block(q);
}

static int API HeapFree(HANDLE, DWORD, void *p)
{
	if (p && !is_block(p, true)) return 0;
	if (!closing) free(p);
	return 1;
}

static size_t API HeapSize(HANDLE, DWORD, void *p) { return is_block(p, false) ? malloc_usable_size(p) - HEAP_TAIL : (size_t)-1; }

static void *API EncodePointer(void *p) { return p; }
static void *API DecodePointer(void *p) { return p; }

static char *API GetCommandLineA() { return command_line; }

static void API GetStartupInfoA(DWORD *si)
{
	memset(si, 0, 68);
	si[0] = 68;
}

static int API GetVersionExA(DWORD *v)
{
	memset(v + 1, 0, v[0] - 4);
	v[1] = 6;
	v[2] = 1;
	v[3] = 7601;
	v[4] = 2;
	return 1;
}

static void *API GetEnvironmentStringsW()
{
	teb()->last_error = 120;
	return nullptr;
}

static const char *API GetEnvironmentStrings() { return "\0"; }
static int API SetEnvironmentVariableA(const char *name, const char *value) { return !(value ? setenv(name, value, 1) : unsetenv(name)); }

struct Region {
	uint8_t *base;
	size_t size;
};

static Region regions[256];
static pthread_mutex_t regions_lock = PTHREAD_MUTEX_INITIALIZER;

static int protection(DWORD page)
{
	static const struct { DWORD page; int prot; } map[] = {
		{0x01, PROT_NONE}, {0x02, PROT_READ}, {0x04, PROT_READ | PROT_WRITE}, {0x08, PROT_READ | PROT_WRITE}, {0x10, PROT_EXEC},
		{0x20, PROT_READ | PROT_EXEC}, {0x40, PROT_READ | PROT_WRITE | PROT_EXEC}, {0x80, PROT_READ | PROT_WRITE | PROT_EXEC},
	};
	for (auto &m : map)
		if (m.page == (page & 0xFF)) return m.prot;
	return -1;
}

static Region *region_of(uint8_t *p, size_t n)
{
	for (Region &r : regions)
		if (r.base && p >= r.base && p < r.base + r.size && n <= (size_t)(r.base + r.size - p)) return &r;
	return nullptr;
}

static uint8_t *map_low(uint8_t *want, size_t n)
{
	uintptr_t at = want ? (uintptr_t)want & ~0xFFFF : 0x60000000, last = want ? at : 0x7FFE0000;
	for (; at <= last && n < 0x7FFF0000 - at; at += 0x10000) {
		void *p = mmap((void *)at, n, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE | MAP_FIXED_NOREPLACE, -1, 0);
		if (p == (void *)at) return (uint8_t *)p;
	}
	return nullptr;
}

static void *virtual_alloc(uint8_t *at, size_t n, DWORD type, DWORD page)
{
	int prot = protection(page);
	if (!n || n > 0x7FFE0000 || prot < 0 || type & ~0x103000 || !(type & 0x3000)) return refuse(87), nullptr;
	uint8_t *start = (uint8_t *)((uintptr_t)at & ~0xFFF);
	n = (at - start + n + 0xFFF) & ~0xFFF;
	if (type & 0x2000 || !at) {
		Region *slot = regions;
		while (slot < regions + 256 && slot->base) slot++;
		if (slot == regions + 256) return refuse(8), nullptr;
		size_t lead = (uintptr_t)start & 0xFFFF;
		uint8_t *base = map_low(start, n + lead);
		if (!base) return refuse(at ? 487 : 8), nullptr;
		*slot = {base, n + lead};
		start = base;
		n += lead;
	}
	if (type & 0x1000 && (!region_of(start, n) || mprotect(start, n, prot))) return refuse(487), nullptr;
	return start;
}

static void *API VirtualAlloc(uint8_t *at, size_t n, DWORD type, DWORD page)
{
	pthread_mutex_lock(&regions_lock);
	void *p = virtual_alloc(at, n, type, page);
	pthread_mutex_unlock(&regions_lock);
	return p;
}

static int virtual_free(uint8_t *at, size_t n, DWORD type)
{
	Region *r = region_of(at, n);
	if (!r) return refuse(487);
	if (type == 0x8000) {
		if (n || at != r->base) return refuse(n ? 87 : 487);
		munmap(r->base, r->size);
		*r = {};
		return 1;
	}
	if (type != 0x4000) return refuse(87);
	uint8_t *start = (uint8_t *)((uintptr_t)at & ~0xFFF), *end = (uint8_t *)(((uintptr_t)at + n + 0xFFF) & ~0xFFF);
	if (!n) start = r->base, end = r->base + r->size;
	mmap(start, end - start, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE | MAP_FIXED, -1, 0);
	return 1;
}

static int API VirtualFree(uint8_t *at, size_t n, DWORD type)
{
	pthread_mutex_lock(&regions_lock);
	int ok = virtual_free(at, n, type);
	pthread_mutex_unlock(&regions_lock);
	return ok;
}

static void API ExitProcess(DWORD code)
{
	note("process", "exit %u", code);
	fflush(nullptr);
	leave(code & 0xFF ? code : code != 0);
}

static int API TerminateProcess(HANDLE, DWORD code)
{
	ExitProcess(code);
	return 0;
}

const Export kernel_exports[] = {
	FN(Sleep), FN(GetTickCount), FN(QueryPerformanceCounter), FN(GetSystemTimeAsFileTime), FN(GetTimeZoneInformation),
	FN(CreateThread), FN(ResumeThread), FN(CreateEventA), FN(SetEvent), FN(ResetEvent), FN(CreateWaitableTimerA), FN(SetWaitableTimer),
	FN(WaitForSingleObject), FN(WaitForMultipleObjects),
	FN(InitializeCriticalSection), FN(EnterCriticalSection), FN(LeaveCriticalSection), FN(DeleteCriticalSection),
	FN(InterlockedIncrement), FN(InterlockedDecrement), FN(InterlockedExchange),
	FN(TlsAlloc), FN(TlsFree), FN(TlsGetValue), FN(TlsSetValue),
	FN(GetLastError), FN(SetLastError), FN(GetCurrentThreadId), FN(GetCurrentProcessId),
	FN(HeapAlloc), FN(HeapReAlloc), FN(HeapFree), FN(HeapSize),
	FN(EncodePointer), FN(DecodePointer),
	FN(GetCommandLineA), FN(GetStartupInfoA), FN(GetVersionExA), FN(GetEnvironmentStringsW), FN(GetEnvironmentStrings),
	FN(SetEnvironmentVariableA), FN(VirtualAlloc), FN(VirtualFree), FN(ExitProcess), FN(TerminateProcess),
	STUB(GetCurrentProcess, -1), STUB(GetProcessHeap, 0x20000), STUB(HeapCreate, 0x20000, DWORD, DWORD, DWORD),
	STUB(HeapDestroy, 1, HANDLE), STUB(FreeEnvironmentStringsA, 1, void *), STUB(FreeEnvironmentStringsW, 1, void *), STUB(IsDebuggerPresent, 0),
	STUB(SetProcessAffinityMask, 1, HANDLE, DWORD), STUB(SetHandleCount, 256, DWORD),
	{},
};
