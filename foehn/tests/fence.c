#include "check.h"

enum {
	FORK = 2, OPEN = 5, UNLINK = 10, EXEC = 11, RIGHTS = 15, OWN = 20, TRACE = 26, SHARED = 117, OLD_TIME = 30, KILL = 37, PIPE = 42, IOCTL = 54, FCNTL = 55, PARENT = 64, SYMLINK = 83, CLONE = 120, VFORK = 190, FCNTL64 = 221, THREAD_KILL = 238, PUT = 4, LIMIT = 340, ATTRIBUTE = 226, READ_ATTRIBUTE = 229, ADD_KEY = 286, ASK_KEY = 287, KEYS = 288, MAKE_QUEUE = 277, WATCH = 292, RIGHTS_AT = 306, TIME = 320, READ_OTHER = 347, WRITE_OTHER = 348, COMPARE = 349, FIND_MEMORY = 395, MAP_MEMORY = 397, FIND_QUEUE = 399, IN_MEMORY = 356, EXEC_AT = 358,
	OPEN_AT = 295, ONE_SOCKET = 359, PAIR = 360, OLD_CALLS = 102, LISTEN = 363, ABOUT = 197, OPEN_2 = 437, LONG_TIME = 412, QUEUE = 425, CLONE3 = 435, TAKE_FILE = 438, ADVISE = 440, LANDLOCK = 444,
	CLOSE = 6, THREAD = 224, MAKE_TIMER = 259, DROP_TIMER = 263, SLEEP_CLOCK = 267, LONG_SLEEP_CLOCK = 407, PERF = 336
};
enum { SETFL = 4, SETOWN = 8, SETSIG = 10, NOTIFY = 1026, SET_LEASE = 1024, SET_DELEGATION = 1040, FLAGS = 0x40046602, FLAGS_NOW = 0x80046601, MORE_FLAGS = 0x401C5820, MEMORY_MAP = 0xC0686611, ENTROPY = 0x80045200, SETOWN_EX = 15, WAIT_NOT = 04000, ASYNC = 020000, SIGNALS_ON = 0x5452, OWNER = 0x8901, OWNERS = 0x8902 };
enum { WRITE = 1, NEITHER = 3, CREATE = 0100, TYPE = 0x5412, REFUSED = -13, MISSING = -2, NOT_ALLOWED = -1, NOT_KNOWN = -38 };

static int call(int n, const void *a, int b, int c)
{
	int r;
	__asm__ volatile("int $0x80" : "=a"(r) : "a"(n), "b"(a), "c"(b), "d"(c), "S"(0) : "memory");
	return r;
}

static int start_opened(int fd, const char *const *argv)
{
	int r;
	__asm__ volatile("pushl %%edi\n\tmovl $0x1000, %%edi\n\tint $0x80\n\tpopl %%edi" : "=a"(r) : "a"(EXEC_AT), "b"(fd), "c"(""), "d"(argv), "S"(0) : "memory");
	return r;
}

static int call_as_64_bit(int n)
{
	int r;
	__asm__ volatile("lcall $0x33, $1f\n\tjmp 2f\n1:\t.byte 0x0F, 0x05, 0xCB\n2:" : "=a"(r) : "a"(n), "D"(0), "S"(0), "d"(0) : "ecx", "memory", "cc");
	return r;
}

static void check_output(void)
{
	static const char codes[] = "\033]11;?\007codes\n";
	for (int fd = 0; fd < 16; fd++) {
		unsigned about[24] = {};
		if (!call(ABOUT, (void *)fd, (int)about, 0) && (about[4] & 0170000) == 0140000) continue;
		int put = call(PUT, (void *)fd, (int)codes, sizeof codes - 1);
		CHECK((put == sizeof codes - 1) == (fd == 1 || fd == 2));
	}
}

static void check_programs(void)
{
	static const char *const argv[] = {"true", 0};
	int fd = call(OPEN, "/bin/true", 0, 0);
	CHECK(fd >= 0 && call(IN_MEMORY, "copy", 0, 0) >= 0);
	CHECK(call(EXEC, "/bin/true", (int)argv, 0) == NOT_ALLOWED && start_opened(fd, argv) == NOT_ALLOWED);
	CHECK(call(FORK, 0, 0, 0) == NOT_ALLOWED && call(VFORK, 0, 0, 0) == NOT_ALLOWED && call(CLONE, (void *)17, 0, 0) == NOT_ALLOWED);
	CHECK(call(CLONE3, 0, 0, 0) == NOT_KNOWN && call(500, 0, 0, 0) == NOT_KNOWN && call_as_64_bit(39) == NOT_KNOWN);
	CHECK(call(IOCTL, 0, TYPE, (int)"x") == NOT_ALLOWED);
}

static void check_spaces(void)
{
	static const int calls[] = {310, 346, 61, 217, 21, 22, 52, 430, 431, 432, 433, 428, 429, 442}, spaces[] = {0, 0x20000, 0x2000000, 0x4000000, 0x8000000, 0x10000000, 0x10020000, 0x20000000, 0x40000000};
	for (int i = 0; i < 14; i++) CHECK(call(calls[i], (void *)-1, (int)"gone", (int)"gone") == NOT_ALLOWED);
	for (int i = 0; i < 9; i++) CHECK(call(310, (void *)spaces[i], 0, 0) == NOT_ALLOWED);
}

static char *entry_of(const char *folder, int id, const char *name)
{
	static char path[64];
	char *c = path + 32;
	memcpy(c, name, length(name) + 1);
	for (; id; id /= 10) *--c = '0' + id % 10;
	for (int i = length(folder) - 1; i >= 0; i--) *--c = folder[i];
	return c;
}

static void check_file(const char *path, int readable, int optional)
{
	int fd = call(OPEN, path, 0, 0);
	if (optional && fd == MISSING) {
		say("fence: skipped missing "), say(path), say("\n");
		return;
	}
	if (fd >= 0) call(CLOSE, (void *)fd, 0, 0);
	if (readable ? fd >= 0 : fd == REFUSED) return;
	say(path), say(readable ? " should open\n" : " should give EACCES\n");
	CHECK(0);
}

static DWORD WINAPI check_thread(void *unused)
{
	(void)unused;
	int tid = call(THREAD, 0, 0, 0), pid = call(OWN, 0, 0, 0);
	CHECK(tid != pid);
	check_file(entry_of("/proc/", pid, "/status"), 1, 0);
	check_file(entry_of("/proc/", tid, "/status"), 0, 0);
	check_file("/proc/thread-self/status", 0, 0);
	check_file("/proc/thread-self/net/tcp", 0, 1);
	check_file(entry_of("/proc/self/task/", tid, "/net/tcp"), 0, 1);
	check_file(entry_of("/proc/", tid, "/net/tcp"), 0, 1);
	return 0;
}

static void check_counters(void)
{
	static const char *const closed[] = {
		"/proc/interrupts", "/proc/softirqs", "/proc/stat", "/proc/schedstat", "/proc/sched_debug", "/proc/timer_list",
		"/proc/loadavg", "/proc/pressure/cpu", "/proc/vmstat", "/proc/diskstats", "/proc/uptime", "/proc/locks",
		"/proc/net/tcp", "/proc/self/net/tcp", "/proc/self/net/udp", "/proc/self/net/unix", "/proc/thread-self/net/tcp",
		"/sys/kernel/irq", "/sys/kernel/debug", "/sys/fs/cgroup/cpu.stat"
	};
	static const char *const needed[] = {
		"/proc/cpuinfo", "/proc/meminfo", "/proc/mounts", "/proc/sys/kernel/osrelease", "/proc/self/maps", "/proc/self/task",
		"/proc/self/fd", "/proc/self/fdinfo", "/proc/self/auxv", "/proc/self/comm", "/proc/self/mountinfo", "/proc/self/uid_map", "/sys/devices"
	};
	static const char *const hardware[] = {
		"/sys/devices/system/cpu/online", "/sys/devices/system/cpu/possible", "/sys/devices/system/cpu/cpu0/topology/core_id",
		"/sys/devices/system/cpu/cpu0/cache/index0/size", "/sys/devices/system/cpu/cpu0/cpu_capacity", "/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq"
	};
	check_file("/proc", 0, 0);
	for (unsigned i = 0; i < sizeof closed / sizeof *closed; i++) check_file(closed[i], 0, 1);
	for (unsigned i = 0; i < sizeof needed / sizeof *needed; i++) check_file(needed[i], 1, 0);
	for (unsigned i = 0; i < sizeof hardware / sizeof *hardware; i++) check_file(hardware[i], 1, 1);
	CHECK(call(PERF, 0, 0, -1) == NOT_ALLOWED);
}

static void check_other_programs(void)
{
	static const char *const names[] = {"/status", "/stat", "/schedstat", "/cmdline"};
	static const int clocks[] = {265, 403}, sleeps[] = {SLEEP_CLOCK, LONG_SLEEP_CLOCK};
	static int time[4], zero[4], timer;
	const int parent = call(PARENT, 0, 0, 0), self = call(OWN, 0, 0, 0);
	const void *clock = (void *)(~(unsigned)parent << 3 | 2);
	for (int i = 0; i < 4; i++) {
		check_file(entry_of("/proc/", parent, names[i]), 0, 0);
		check_file(entry_of("/proc/", self, names[i]), 1, 0);
	}
	check_file(entry_of("/proc/", self, "/net/tcp"), 0, 1);
	check_file(entry_of("/proc/self/task/", self, "/children"), 1, 1);
	HANDLE thread = CreateThread(0, 0, check_thread, 0, 0, 0);
	CHECK(thread && WaitForSingleObject(thread, 5000) == WAIT_OBJECT_0 && CloseHandle(thread));
	for (int i = 0; i < 2; i++) {
		CHECK(call(clocks[i], clock, (int)time, 0) == NOT_ALLOWED && !call(clocks[i], (void *)2, (int)time, 0));
		CHECK(call(sleeps[i], clock, 0, (int)zero) == NOT_ALLOWED && !call(sleeps[i], (void *)1, 0, (int)zero));
	}
	CHECK(call(MAKE_TIMER, clock, 0, (int)&timer) == NOT_ALLOWED);
	CHECK(!call(MAKE_TIMER, (void *)1, 0, (int)&timer) && !call(DROP_TIMER, (void *)timer, 0, 0));
}

static void check_sockets(void)
{
	static const int allowed[] = {1, 2, 10}, refused[] = {3, 4, 5, 17, 20, 24, 29, 31, 38, 39, 40, 41, 42, 43, 44};
	static int old[] = {16, 2, 0, 0}, ends[2];
	for (int i = 0; i < 3; i++) CHECK(call(ONE_SOCKET, (void *)allowed[i], 2, 0) != NOT_ALLOWED);
	for (int protocol = 0; protocol < 32; protocol++) {
		int fd = call(ONE_SOCKET, (void *)16, 2, protocol);
		CHECK(protocol == 0 || protocol == 15 ? fd >= 0 : fd == NOT_ALLOWED);
		if (fd >= 0) call(CLOSE, (void *)fd, 0, 0);
		CHECK(call(PAIR, (void *)16, 2, protocol) == NOT_ALLOWED);
	}
	for (int i = 0; i < 15; i++) CHECK(call(ONE_SOCKET, (void *)refused[i], 5, 0) == NOT_ALLOWED && call(PAIR, (void *)refused[i], 5, 0) == NOT_ALLOWED);
	CHECK(call(OLD_CALLS, (void *)1, (int)old, 0) == NOT_ALLOWED && call(OLD_CALLS, (void *)8, (int)old, 0) == NOT_ALLOWED);
	const int door = call(ONE_SOCKET, (void *)2, 1, 0);
	old[0] = door;
	CHECK(door >= 0 && call(LISTEN, (void *)door, 1, 0) == NOT_ALLOWED && call(OLD_CALLS, (void *)4, (int)old, 0) == NOT_ALLOWED);
	int r;
	__asm__ volatile("int $0x80" : "=a"(r) : "a"(PAIR), "b"(1), "c"(1), "d"(0), "S"(ends) : "memory");
	CHECK(!r);
}

static void check_signals_by_file(void)
{
	static const int calls[] = {FCNTL, FCNTL64}, orders[] = {SIGNALS_ON, OWNER, OWNERS};
	int ends[2] = {-1, -1}, parent = call(PARENT, 0, 0, 0), owner[2] = {1, parent};
	CHECK(!call(PIPE, ends, 0, 0));
	void *end = (void *)ends[0];
	for (int i = 0; i < 2; i++) {
		CHECK(call(calls[i], end, SETOWN, parent) == NOT_ALLOWED && call(calls[i], end, SETOWN_EX, (int)owner) == NOT_ALLOWED);
		CHECK(call(calls[i], end, SETSIG, 9) == NOT_ALLOWED && call(calls[i], end, SETFL, ASYNC | WAIT_NOT) == NOT_ALLOWED);
		CHECK(!call(calls[i], end, SETFL, WAIT_NOT));
		CHECK(call(calls[i], end, SET_LEASE, 2) == NOT_ALLOWED && call(calls[i], end, SET_DELEGATION, 0) == NOT_ALLOWED);
	}
	for (int i = 0; i < 3; i++) CHECK(call(IOCTL, end, orders[i], (int)&owner[1]) == NOT_ALLOWED);
}

void start(void)
{
	int version = call(LANDLOCK, 0, 0, 1);
	if (version < 3) {
		say("fence: skipped, this kernel has no Landlock\n");
		ExitProcess(42);
	}
	if (call(OPEN, "../home/secret.txt", 0, 0) >= 0) ExitProcess(9);
	check_output();
	CHECK(call(OPEN, "../home/secret.txt", 0, 0) == REFUSED && call(OPEN, "../home/secret.txt", WRITE, 0) == REFUSED);
	CHECK(call(OPEN, "../home/made.txt", WRITE | CREATE, 0644) == REFUSED && call(OPEN, "../outside/secret.txt", 0, 0) == REFUSED);
	CHECK(call(UNLINK, "../home/secret.txt", 0, 0) == REFUSED && call(SYMLINK, "../home", (int)"way-out", 0) == REFUSED);
	CHECK(call(OPEN, "/etc/passwd", 0, 0) >= 0 && call(OPEN, "/etc/passwd", WRITE, 0) == REFUSED);
	CHECK(call(OPEN, "../home/.config/pulse/cookie", 0, 0) >= 0 && call(OPEN, "../home/.config/pulse/cookie", WRITE, 0) == REFUSED);
	CHECK(call(OPEN, "../home/.cache/foehn/new", WRITE | CREATE, 0644) >= 0);
	CHECK(call(OPEN, "../home/.cache/mesa_shader_cache/new", WRITE | CREATE, 0644) == REFUSED && call(OPEN, "../home/.nv/new", WRITE | CREATE, 0644) == REFUSED);
	CHECK(call(OPEN, "fence.txt", WRITE | CREATE, 0644) >= 0 && !call(UNLINK, "fence.txt", 0, 0));
	CHECK(call(OPEN, "/dev/null", WRITE, 0) >= 0 && call(OPEN, "/dev/urandom", 0, 0) >= 0 && call(OPEN, "/dev/input", 0, 0) != REFUSED);
	CHECK(call(OPEN, "/dev/ptmx", WRITE, 0) == REFUSED && call(OPEN, "/dev/pts", 0, 0) == REFUSED && call(OPEN, "/dev/shm", 0, 0) == REFUSED);
	check_programs();
	static const char secret[] = "../home/secret.txt";
	CHECK(call(RIGHTS, secret, 0666, 0) == NOT_ALLOWED && call(RIGHTS_AT, (void *)-100, (int)secret, 0666) == NOT_ALLOWED);
	CHECK(call(OLD_TIME, secret, 0, 0) == NOT_ALLOWED && call(TIME, (void *)-100, (int)secret, 0) == NOT_ALLOWED && call(LONG_TIME, (void *)-100, (int)secret, 0) == NOT_ALLOWED);
	CHECK(call(ATTRIBUTE, secret, (int)"user.mark", (int)"x") == NOT_ALLOWED && call(WATCH, 0, (int)"../home", 0x100) == NOT_ALLOWED && call(QUEUE, (void *)1, 0, 0) == NOT_ALLOWED);
	for (int n = READ_ATTRIBUTE; n < READ_ATTRIBUTE + 6; n++) CHECK(call(n, secret, (int)"user.mark", 0) == NOT_ALLOWED);
	void *parent = (void *)call(PARENT, 0, 0, 0), *self = (void *)call(OWN, 0, 0, 0);
	CHECK(call(KILL, parent, 0, 0) == NOT_ALLOWED && call(KILL, 0, 0, 0) == NOT_ALLOWED && call(THREAD_KILL, parent, 0, 0) == NOT_ALLOWED);
	CHECK(call(LIMIT, parent, 0, 0) == NOT_ALLOWED && !call(LIMIT, 0, 0, 0) && !call(LIMIT, self, 0, 0) && !call(KILL, self, 0, 0));
	CHECK(call(ADD_KEY, "user", (int)"foehn", (int)"x") == NOT_ALLOWED && call(ASK_KEY, "user", (int)"foehn", 0) == NOT_ALLOWED && call(KEYS, 0, -4, 0) == NOT_ALLOWED);
	CHECK(call(MAKE_QUEUE, "foehn", 0, 0) == NOT_ALLOWED && call(SHARED, (void *)23, 1, 0) == NOT_ALLOWED);
	CHECK(call(FIND_MEMORY, (void *)1, 0, 0) == NOT_ALLOWED && call(MAP_MEMORY, 0, 0, 0) == NOT_ALLOWED && call(FIND_QUEUE, (void *)1, 0, 0) == NOT_ALLOWED);
	void *cookie = (void *)call(OPEN, "../home/.config/pulse/cookie", 0, 0), *folder = (void *)call(OPEN, ".", 0, 0);
	static int flags[8], amount;
	static const char *const opened[] = {"/dev/ptmx", "../home/secret.txt", "fence.exe"};
	for (int i = 0; i < 3; i++) {
		CHECK(call(OPEN, opened[i], NEITHER | WAIT_NOT, 0) == NOT_ALLOWED && call(OPEN_AT, (void *)-100, (int)opened[i], NEITHER) == NOT_ALLOWED);
		CHECK(call(OPEN_2, (void *)-100, (int)opened[i], (int)flags) == NOT_KNOWN);
	}
	CHECK(call(OPEN, "/tmp", 0, 0) == REFUSED && call(OPEN, "/tmp/foehn-made.txt", WRITE | CREATE, 0644) == REFUSED);
	check_spaces();
	check_counters();
	check_other_programs();
	check_sockets();
	CHECK(!call(IOCTL, (void *)call(OPEN, "/dev/urandom", 0, 0), ENTROPY, (int)&amount) && amount > 0);
	CHECK(call(IOCTL, cookie, FLAGS, (int)flags) == NOT_ALLOWED && call(IOCTL, cookie, FLAGS_NOW, (int)flags) == NOT_ALLOWED && call(IOCTL, cookie, MORE_FLAGS, (int)flags) == NOT_ALLOWED);
	CHECK(call(IOCTL, (void *)call(OPEN, "/proc/self/maps", 0, 0), MEMORY_MAP, 0) != NOT_ALLOWED);
	CHECK(call(FCNTL, folder, NOTIFY, 4) == NOT_ALLOWED && call(FCNTL64, folder, NOTIFY, 4) == NOT_ALLOWED);
	static const int into_others[] = {READ_OTHER, WRITE_OTHER, COMPARE, TAKE_FILE, ADVISE};
	CHECK(call(TRACE, (void *)16, (int)parent, 0) == NOT_ALLOWED);
	for (int i = 0; i < 5; i++) CHECK(call(into_others[i], parent, 0, 0) == NOT_ALLOWED);
	check_signals_by_file();
	say("fence: pass\n");
	ExitProcess(42);
}
