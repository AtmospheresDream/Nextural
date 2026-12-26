#include "../../foehn/tests/check.h"

enum { OPEN = 5, LINK = 9, UNLINK = 10, EXEC = 11, RIGHTS = 15, RENAME = 38, MAKE_FOLDER = 39, REMOVE_FOLDER = 40, SYMLINK = 83, TRUNCATE = 92, LANDLOCK = 444 };
enum { WRITE = 1, CREATE = 0100, NO_LANDLOCK = 42, KNOWS_TRUNCATE = 3 };
#define VERSIONS "../home/.local/share/nextural/versions"

static int call(int n, const void *a, int b, int c)
{
	int r;
	__asm__ volatile("int $0x80" : "=a"(r) : "a"(n), "b"(a), "c"(b), "d"(c), "S"(0) : "memory");
	return r;
}

static void attack(void)
{
	static const char *const files[] = {
		VERSIONS "/current.txt", VERSIONS "/tries.txt", VERSIONS "/state.txt", VERSIONS "/1.1.1/foehn",
		"../download/bin/foehn", "../download/bin/nextural-update", "../download/tools/play",
	};
	static const char *const folders[] = {VERSIONS, VERSIONS "/1.1.1", "../home/.local/share/nextural", "../download/bin"};
	static const char *const names[] = {VERSIONS "/new", VERSIONS "/1.1.1/new", "../home/.local/share/nextural/new", "../download/bin/new"};
	static const char *const argv[] = {"foehn", 0};
	for (unsigned i = 0; i < sizeof files / sizeof *files; i++) {
		CHECK(call(OPEN, files[i], WRITE, 0) < 0 && call(TRUNCATE, files[i], 0, 0) < 0 && call(UNLINK, files[i], 0, 0) < 0);
		CHECK(call(RENAME, "mine", (int)files[i], 0) < 0 && call(RENAME, files[i], (int)"theirs", 0) < 0 && call(LINK, files[i], (int)"theirs", 0) < 0);
		CHECK(call(RIGHTS, files[i], 0777, 0) < 0 && call(EXEC, files[i], (int)argv, 0) < 0);
	}
	for (unsigned i = 0; i < sizeof folders / sizeof *folders; i++) {
		CHECK(call(OPEN, names[i], WRITE | CREATE, 0755) < 0 && call(MAKE_FOLDER, names[i], 0755, 0) < 0);
		CHECK(call(LINK, "mine", (int)names[i], 0) < 0 && call(SYMLINK, "mine", (int)names[i], 0) < 0 && call(RENAME, "mine", (int)names[i], 0) < 0);
		CHECK(call(RENAME, folders[i], (int)"theirs", 0) < 0 && call(REMOVE_FOLDER, folders[i], 0, 0) < 0 && call(RIGHTS, folders[i], 0777, 0) < 0);
	}
	CHECK(call(SYMLINK, "../../home", (int)"nextural/for-foehn/list", 0) < 0);
	CHECK(call(OPEN, "nextural/for-foehn/list", WRITE | CREATE, 0644) >= 0 && call(OPEN, "nextural/for-foehn/foehn.zip", WRITE | CREATE, 0644) >= 0);
}

void start(void)
{

	const char *word = GetCommandLineA();
	while (*word) word++;
	switch (word[-1]) {
	case '1': ExitProcess(1);
	case 'a':
	case 'v': CHECK(LoadLibraryA("tell.dll")); break;
	case '!':
		if (call(LANDLOCK, 0, 0, 1) < KNOWS_TRUNCATE) ExitProcess(NO_LANDLOCK);
		attack();
		break;
	}
	ExitProcess(0);
}
