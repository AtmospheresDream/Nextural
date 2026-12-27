#include "check.h"
#include "server.h"
#include "../../src/get/nx_fetch.h"

enum { OPEN = 5, READ = 3, KILL = 37, OWN = 20, TRACE = 26, READ_MEMORY = 347, WRITE_MEMORY = 348, TAKE_FILE = 438, REFUSED = -13, NOT_ALLOWED = -1 };

static nx_foehn_start_fn fetch_start;
static nx_foehn_read_fn fetch_read;
static nx_foehn_stop_fn fetch_stop;

static int call(int n, int a, const void *b, int c)
{
	int r;
	__asm__ volatile("int $0x80" : "=a"(r) : "a"(n), "b"(a), "c"(b), "d"(c), "S"(0) : "memory");
	return r;
}

static char *add(char *to, const char *text)
{
	while (*text) *to++ = *text++;
	*to = 0;
	return to;
}

static char *add_number(char *to, int v)
{
	if (v > 9) to = add_number(to, v / 10);
	*to = '0' + v % 10;
	to[1] = 0;
	return to + 1;
}

static char *add_process(char *to, int pid) { return add_number(add(to, "/proc/"), pid); }

static int find_helper(void)
{
	char path[64], text[32] = "";
	int self = call(OWN, 0, 0, 0), pid = 0;
	add(add_number(add(add_process(path, self), "/task/"), self), "/children");
	int fd = call(OPEN, (int)path, 0, 0);
	CHECK(fd >= 0 && call(READ, fd, text, 31) > 0);
	for (const char *c = text; *c >= '0' && *c <= '9'; c++) pid = pid * 10 + *c - '0';
	CHECK(pid > 1);
	return pid;
}

static void check_helper_is_out_of_reach(void)
{
	char path[64];
	int pid = find_helper();
	add(add_process(path, pid), "/mem");
	CHECK(call(OPEN, (int)path, 0, 0) == REFUSED && call(OPEN, (int)path, (void *)2, 0) == REFUSED);
	CHECK(call(KILL, pid, 0, 0) == NOT_ALLOWED && call(KILL, pid, (void *)9, 0) == NOT_ALLOWED);
	CHECK(call(TRACE, 16, (void *)pid, 0) == NOT_ALLOWED && call(READ_MEMORY, pid, path, 0) == NOT_ALLOWED && call(WRITE_MEMORY, pid, path, 0) == NOT_ALLOWED);
	CHECK(call(TAKE_FILE, 0, (void *)3, 0) == NOT_ALLOWED);
}

static int fetch(uint32_t kind, const uint8_t *sha256, uint32_t size)
{
	static uint8_t part[8192];
	uint32_t got = 0;
	int ticket = fetch_start(kind, sha256, size), n;
	CHECK(ticket > 0);
	while ((n = fetch_read(ticket, part, sizeof part, 1000)) > 0 || n == NX_FETCH_WAIT)
		for (int i = 0; i < n; i++, got++) CHECK(part[i] == pattern(got));
	fetch_stop(ticket);
	CHECK(n || got == size);
	return n;
}

static void run(WCHAR part)
{
	uint8_t file[32] = {WHOLE, 0, 0, 0x20}, endless[32] = {ENDLESS};
	uint8_t byte;
	HMODULE k = GetModuleHandleA("kernel32.dll");
	fetch_start = (nx_foehn_start_fn)(void *)GetProcAddress(k, "FoehnFetchStart");
	fetch_read = (nx_foehn_read_fn)(void *)GetProcAddress(k, "FoehnFetchRead");
	fetch_stop = (nx_foehn_stop_fn)(void *)GetProcAddress(k, "FoehnFetchStop");
	CHECK(fetch_start && fetch_read && fetch_stop);
	if (part == 'n') {
		CHECK(fetch_start(NX_FETCH_LIST, 0, 65536) == NX_FETCH_BROKEN && fetch_read(1, &byte, 1, 0) == NX_FETCH_BROKEN);
		fetch_stop(1);
	} else if (part == 'g') {
		CHECK(!fetch(NX_FETCH_LIST, 0, LIST_SIZE) && !fetch(NX_FETCH_OPEN, 0, OPEN_SIZE) && !fetch(NX_FETCH_ARCHIVE, file, 0x200000) && fetch(NX_FETCH_ARCHIVE, endless, 100000) == NX_FETCH_TOO_BIG);
		check_helper_is_out_of_reach();
		CHECK(!fetch(NX_FETCH_LIST, 0, LIST_SIZE));
	} else {
		int ticket = fetch_start(NX_FETCH_ARCHIVE, endless, 60000000);
		if (ticket > 0) while (fetch_read(ticket, &byte, 1, 1000) != 1) {}
		say("waiting\n");
		Sleep(INFINITE);
	}
	ExitProcess(42);
}

BOOL WINAPI start(HINSTANCE self, DWORD why, LPVOID unused)
{
	WCHAR part[16] = {0};
	(void)self, (void)unused;
	if (why != DLL_PROCESS_ATTACH) return TRUE;
	CHECK(GetEnvironmentVariableW(L"GET_CASE", part, 16));
	run(part[0]);
	return TRUE;
}
