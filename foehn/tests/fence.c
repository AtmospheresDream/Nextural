#include "check.h"

enum { FORK = 2, OPEN = 5, UNLINK = 10, EXEC = 11, KILL = 37, PARENT = 64, SYMLINK = 83, WAIT = 7, LEAVE = 1, LANDLOCK = 444 };
enum { WRITE = 1, CREATE = 0100, REFUSED = -13, NOT_ALLOWED = -1 };

static int call(int n, const void *a, int b, int c)
{
	int r;
	__asm__ volatile("int $0x80" : "=a"(r) : "a"(n), "b"(a), "c"(b), "d"(c) : "memory");
	return r;
}

static int starts(const char *program)
{
	const char *const argv[] = {program, 0};
	int status = 0, child = call(FORK, 0, 0, 0);
	if (!child) {
		int r = call(EXEC, program, (int)argv, 0);
		call(LEAVE, (void *)(r == REFUSED ? 7 : 8), 0, 0);
	}
	CHECK(call(WAIT, (void *)child, (int)&status, 0) == child);
	return status != 7 << 8;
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
	CHECK(!starts("/bin/true") && !starts("/usr/bin/true"));
	CHECK(version < 6 || call(KILL, (void *)call(PARENT, 0, 0, 0), 0, 0) == NOT_ALLOWED);
	say("fence: pass\n");
	ExitProcess(42);
}
