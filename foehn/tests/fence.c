#include "check.h"

enum {
	FORK = 2, OPEN = 5, UNLINK = 10, EXEC = 11, RIGHTS = 15, OWN = 20, TRACE = 26, SHARED = 117, OLD_TIME = 30, KILL = 37, PIPE = 42, IOCTL = 54, FCNTL = 55, PARENT = 64, SYMLINK = 83, CLONE = 120, VFORK = 190, FCNTL64 = 221, THREAD_KILL = 238, PUT = 4, LIMIT = 340, ATTRIBUTE = 226, READ_ATTRIBUTE = 229, ADD_KEY = 286, ASK_KEY = 287, KEYS = 288, MAKE_QUEUE = 277, WATCH = 292, RIGHTS_AT = 306, TIME = 320, READ_OTHER = 347, WRITE_OTHER = 348, COMPARE = 349, FIND_MEMORY = 395, MAP_MEMORY = 397, FIND_QUEUE = 399, IN_MEMORY = 356, EXEC_AT = 358,
	OPEN_AT = 295, ONE_SOCKET = 359, PAIR = 360, OLD_CALLS = 102, LISTEN = 363, ABOUT = 197, OPEN_2 = 437, LONG_TIME = 412, QUEUE = 425, CLONE3 = 435, TAKE_FILE = 438, ADVISE = 440, LANDLOCK = 444
};
enum { SETFL = 4, SETOWN = 8, SETSIG = 10, NOTIFY = 1026, SET_LEASE = 1024, SET_DELEGATION = 1040, FLAGS = 0x40046602, FLAGS_NOW = 0x80046601, MORE_FLAGS = 0x401C5820, MEMORY_MAP = 0xC0686611, ENTROPY = 0x80045200, SETOWN_EX = 15, WAIT_NOT = 04000, ASYNC = 020000, SIGNALS_ON = 0x5452, OWNER = 0x8901, OWNERS = 0x8902 };
enum { WRITE = 1, NEITHER = 3, CREATE = 0100, TYPE = 0x5412, REFUSED = -13, NOT_ALLOWED = -1, NOT_KNOWN = -38 };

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

static char *entry_of(int id, const char *name)
{
	static char path[40];
	char *c = path + 20;
	for (int i = 0; i < 20 && (c[i] = name[i]); i++) {}
	for (; id; id /= 10) *--c = '0' + id % 10;
	for (int i = 5; i >= 0; i--) *--c = "/proc/"[i];
	return c;
}

static void check_other_programs(void)
{
	static const char *const names[] = {"/status", "/stat", "/schedstat", "/cmdline"}, *const closed[] = {"/proc", "/proc/interrupts", "/proc/stat", "/sys/kernel/irq"}, *const needed[] = {"/proc/cpuinfo", "/proc/meminfo", "/proc/self/maps", "/proc/sys/kernel/osrelease", "/sys/devices"};
	static const int clocks[] = {265, 403};
	static int time[4];
	const int parent = call(PARENT, 0, 0, 0), self = call(OWN, 0, 0, 0);
	for (int i = 0; i < 4; i++) {
		CHECK(call(OPEN, entry_of(parent, names[i]), 0, 0) == REFUSED && call(OPEN, entry_of(self, names[i]), 0, 0) >= 0);
		CHECK(call(OPEN, closed[i], 0, 0) < 0);
	}
	for (int i = 0; i < 5; i++) CHECK(call(OPEN, needed[i], 0, 0) >= 0);
	for (int i = 0; i < 2; i++) CHECK(call(clocks[i], (void *)(~parent << 3 | 2), (int)time, 0) == NOT_ALLOWED && !call(clocks[i], (void *)2, (int)time, 0));
}

static void check_sockets(void)
{
	static const int allowed[] = {1, 2, 10, 16}, refused[] = {3, 4, 5, 17, 20, 24, 29, 31, 38, 39, 40, 41, 42, 43, 44};
	static int old[] = {38, 5, 0, 0}, ends[2];
	for (int i = 0; i < 4; i++) CHECK(call(ONE_SOCKET, (void *)allowed[i], 2, 0) != NOT_ALLOWED);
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
