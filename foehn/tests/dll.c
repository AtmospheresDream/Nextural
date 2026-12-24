#include <windows.h>

static void expect(int ok, int code)
{
	if (!ok) ExitProcess(code);
}

static int same(const char *a, const char *b)
{
	while (*a && *a == *b) a++, b++;
	return *a == *b;
}

typedef int (*Call)(void);
static Call next_in_thread, thread_count;
static volatile int result;

static DWORD WINAPI worker(void *arg)
{
	(void)arg;
	return result = next_in_thread();
}

static void modules_case(void)
{
	HMODULE a = LoadLibraryA("part.dll"), b = LoadLibraryA("part2.dll");
	expect(a && b && a != b && LoadLibraryA("PART") == a && GetModuleHandleA("part.dll") == a, 10);
	expect(((Call)GetProcAddress(a, "attach_count"))() == 1 && ((Call)GetProcAddress(b, "attach_count"))() == 1, 11);
	expect(((Call)GetProcAddress(a, (char *)77))() == 1234 && !GetProcAddress(a, "by_number"), 12);
	expect(GetProcAddress(a, "forwarded") == GetProcAddress(GetModuleHandleA("kernel32"), "GetTickCount"), 13);
	expect(((Call)GetProcAddress(b, "jump_back"))() == 42, 14);
	char text[64];
	((int (*)(char *, size_t))GetProcAddress(a, "print_into"))(text, sizeof text);
	expect(same(text, "-5000000000 ab  | 1.500"), 15);
	next_in_thread = (Call)GetProcAddress(b, "next_in_thread");
	thread_count = (Call)GetProcAddress(b, "thread_count");
	expect(next_in_thread() == 6 && next_in_thread() == 7, 16);
	HANDLE t = CreateThread(0, 0, worker, 0, 0, 0);
	WaitForSingleObject(t, INFINITE);
	expect(result == 6 && next_in_thread() == 8 && thread_count() == 101, 17);
	expect(!LoadLibraryA("absent.dll") && GetLastError() == ERROR_MOD_NOT_FOUND, 18);
}

void start(void)
{
	modules_case();
	int bad = ((Call)GetProcAddress(LoadLibraryA("part2.dll"), "inside"))();
	expect(!bad, bad);
	ExitProcess(42);
}
