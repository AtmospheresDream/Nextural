#include "check.h"

enum {
	FORK = 2, OPEN = 5, UNLINK = 10, EXEC = 11, RIGHTS = 15, OWN = 20, TRACE = 26, SHARED = 117, OLD_TIME = 30, KILL = 37, PIPE = 42, IOCTL = 54, FCNTL = 55, PARENT = 64, SYMLINK = 83, CLONE = 120, VFORK = 190, FCNTL64 = 221, THREAD_KILL = 238, LIMIT = 340, ATTRIBUTE = 226, ADD_KEY = 286, ASK_KEY = 287, KEYS = 288, MAKE_QUEUE = 277, WATCH = 292, RIGHTS_AT = 306, TIME = 320, READ_OTHER = 347, WRITE_OTHER = 348, COMPARE = 349, FIND_MEMORY = 395, MAP_MEMORY = 397, FIND_QUEUE = 399, IN_MEMORY = 356, EXEC_AT = 358,
	LONG_TIME = 412, QUEUE = 425, CLONE3 = 435, TAKE_FILE = 438, ADVISE = 440, LANDLOCK = 444
};
enum { SETFL = 4, SETOWN = 8, SETSIG = 10, NOTIFY = 1026, FLAGS = 0x40046602, FLAGS_NOW = 0x80046601, MORE_FLAGS = 0x401C5820, MEMORY_MAP = 0xC0686611, SETOWN_EX = 15, WAIT_NOT = 04000, ASYNC = 020000, SIGNALS_ON = 0x5452, OWNER = 0x8901, OWNERS = 0x8902 };
enum { WRITE = 1, CREATE = 0100, TYPE = 0x5412, REFUSED = -13, NOT_ALLOWED = -1, NOT_KNOWN = -38 };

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
	CHECK(call(OPEN, "../home/secret.txt", 0, 0) == REFUSED && call(OPEN, "../home/secret.txt", WRITE, 0) == REFUSED);
	CHECK(call(OPEN, "../home/made.txt", WRITE | CREATE, 0644) == REFUSED && call(OPEN, "../outside/secret.txt", 0, 0) == REFUSED);
	CHECK(call(UNLINK, "../home/secret.txt", 0, 0) == REFUSED && call(SYMLINK, "../home", (int)"way-out", 0) == REFUSED);
	CHECK(call(OPEN, "/etc/passwd", 0, 0) >= 0 && call(OPEN, "/etc/passwd", WRITE, 0) == REFUSED);
	CHECK(call(OPEN, "../home/.config/pulse/cookie", 0, 0) >= 0 && call(OPEN, "../home/.config/pulse/cookie", WRITE, 0) == REFUSED);
	CHECK(call(OPEN, "../home/.cache/mesa_shader_cache/new", WRITE | CREATE, 0644) >= 0);
	CHECK(call(OPEN, "fence.txt", WRITE | CREATE, 0644) >= 0 && !call(UNLINK, "fence.txt", 0, 0));
	CHECK(call(OPEN, "/dev/null", WRITE, 0) >= 0 && call(OPEN, "/dev/urandom", 0, 0) >= 0 && call(OPEN, "/dev/input", 0, 0) != REFUSED);
	CHECK(call(OPEN, "/dev/ptmx", WRITE, 0) == REFUSED && call(OPEN, "/dev/pts", 0, 0) == REFUSED && call(OPEN, "/dev/shm", 0, 0) == REFUSED);
	check_programs();
	static const char secret[] = "../home/secret.txt";
	CHECK(call(RIGHTS, secret, 0666, 0) == NOT_ALLOWED && call(RIGHTS_AT, (void *)-100, (int)secret, 0666) == NOT_ALLOWED);
	CHECK(call(OLD_TIME, secret, 0, 0) == NOT_ALLOWED && call(TIME, (void *)-100, (int)secret, 0) == NOT_ALLOWED && call(LONG_TIME, (void *)-100, (int)secret, 0) == NOT_ALLOWED);
	CHECK(call(ATTRIBUTE, secret, (int)"user.mark", (int)"x") == NOT_ALLOWED && call(WATCH, 0, (int)"../home", 0x100) == NOT_ALLOWED && call(QUEUE, (void *)1, 0, 0) == NOT_ALLOWED);
	void *parent = (void *)call(PARENT, 0, 0, 0), *self = (void *)call(OWN, 0, 0, 0);
	CHECK(call(KILL, parent, 0, 0) == NOT_ALLOWED && call(KILL, 0, 0, 0) == NOT_ALLOWED && call(THREAD_KILL, parent, 0, 0) == NOT_ALLOWED);
	CHECK(call(LIMIT, parent, 0, 0) == NOT_ALLOWED && !call(LIMIT, 0, 0, 0) && !call(LIMIT, self, 0, 0) && !call(KILL, self, 0, 0));
	CHECK(call(ADD_KEY, "user", (int)"foehn", (int)"x") == NOT_ALLOWED && call(ASK_KEY, "user", (int)"foehn", 0) == NOT_ALLOWED && call(KEYS, 0, -4, 0) == NOT_ALLOWED);
	CHECK(call(MAKE_QUEUE, "foehn", 0, 0) == NOT_ALLOWED && call(SHARED, (void *)23, 1, 0) == NOT_ALLOWED);
	CHECK(call(FIND_MEMORY, (void *)1, 0, 0) == NOT_ALLOWED && call(MAP_MEMORY, 0, 0, 0) == NOT_ALLOWED && call(FIND_QUEUE, (void *)1, 0, 0) == NOT_ALLOWED);
	void *cookie = (void *)call(OPEN, "../home/.config/pulse/cookie", 0, 0), *folder = (void *)call(OPEN, "/tmp", 0, 0);
	static int flags[8];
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
