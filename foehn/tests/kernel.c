#include "check.h"

static DWORD clock_ms(void)
{
	ULARGE_INTEGER t;
	GetSystemTimeAsFileTime((FILETIME *)&t);
	DWORD whole = t.HighPart % 10000;
	__asm__("divl %2" : "+a"(t.LowPart), "+d"(whole) : "r"(10000) : "cc");
	return t.LowPart;
}

static HANDLE gate, done;
static CRITICAL_SECTION lock;
static LONG plain, atomic;

static DWORD WINAPI count_up(void *turns)
{
	CHECK(WaitForSingleObject(gate, INFINITE) == WAIT_OBJECT_0);
	for (int i = 0; i < (int)turns; i++) {
		EnterCriticalSection(&lock);
		EnterCriticalSection(&lock);
		plain = plain + 1;
		LeaveCriticalSection(&lock);
		LeaveCriticalSection(&lock);
		InterlockedIncrement(&atomic);
	}
	return 0;
}

static DWORD WINAPI finish(void *arg)
{
	*(volatile int *)arg = 1;
	SetEvent(done);
	return 0;
}

static void threads_case(void)
{
	HANDLE t[4];
	DWORD id;
	InitializeCriticalSection(&lock);
	gate = CreateEventA(0, TRUE, FALSE, 0);
	for (int i = 0; i < 4; i++) t[i] = CreateThread(0, 0, count_up, (void *)20000, 0, 0);
	CHECK(WaitForMultipleObjects(4, t, FALSE, 30) == WAIT_TIMEOUT);
	SetEvent(gate);
	CHECK(WaitForMultipleObjects(4, t, TRUE, INFINITE) == WAIT_OBJECT_0);
	CHECK(plain == 80000 && atomic == 80000);
	for (int i = 0; i < 4; i++) CHECK(WaitForSingleObject(t[i], 0) == WAIT_OBJECT_0 && CloseHandle(t[i]));
	CHECK(!CloseHandle(t[0]) && GetLastError() == ERROR_INVALID_HANDLE);
	CHECK(WaitForSingleObject(t[0], 0) == WAIT_FAILED && GetLastError() == ERROR_INVALID_HANDLE);

	volatile int ran = 0;
	done = CreateEventA(0, FALSE, FALSE, 0);
	HANDLE s = CreateThread(0, 0, finish, (void *)&ran, CREATE_SUSPENDED, &id);
	CHECK(s && id && id != GetCurrentThreadId() && WaitForSingleObject(done, 40) == WAIT_TIMEOUT && !ran);
	CHECK(ResumeThread(s) == 1 && WaitForSingleObject(done, INFINITE) == WAIT_OBJECT_0 && ran);
	CHECK(WaitForSingleObject(s, INFINITE) == WAIT_OBJECT_0);
	CloseHandle(s);
	for (int i = 0; i < 2000; i++) {
		HANDLE h = CreateThread(0, 0, finish, (void *)&ran, 0, 0);
		CHECK(h);
		if (i & 1) CloseHandle(h);
		CHECK(WaitForSingleObject(done, INFINITE) == WAIT_OBJECT_0);
		if (!(i & 1)) CloseHandle(h);
	}
}

static void events_case(void)
{
	HANDLE once = CreateEventA(0, FALSE, TRUE, 0), stays = CreateEventA(0, TRUE, TRUE, 0);
	HANDLE both[2] = {once, stays};
	CHECK(WaitForSingleObject(once, 0) == WAIT_OBJECT_0 && WaitForSingleObject(once, 0) == WAIT_TIMEOUT);
	CHECK(WaitForSingleObject(stays, 0) == WAIT_OBJECT_0 && WaitForSingleObject(stays, 0) == WAIT_OBJECT_0);
	CHECK(WaitForMultipleObjects(2, both, TRUE, 10) == WAIT_TIMEOUT && WaitForMultipleObjects(2, both, FALSE, 0) == WAIT_OBJECT_0 + 1);
	SetEvent(once);
	CHECK(WaitForMultipleObjects(2, both, TRUE, 0) == WAIT_OBJECT_0 && WaitForSingleObject(once, 0) == WAIT_TIMEOUT);
	SetEvent(once);
	CHECK(ResetEvent(once) && WaitForSingleObject(once, 0) == WAIT_TIMEOUT);
	ResetEvent(stays);
	DWORD t = clock_ms();
	CHECK(WaitForSingleObject(stays, 60) == WAIT_TIMEOUT && clock_ms() - t >= 59 && clock_ms() - t < 1000);
	CloseHandle(once);
	CloseHandle(stays);
}

static DWORD timed(HANDLE h, DWORD limit, DWORD answer)
{
	DWORD t = clock_ms();
	CHECK(WaitForSingleObject(h, limit) == answer);
	return clock_ms() - t;
}

static void timers_case(void)
{
	HANDLE t = CreateWaitableTimerA(0, FALSE, 0), held = CreateWaitableTimerA(0, TRUE, 0);
	LARGE_INTEGER due;
	DWORD ms;
	CHECK(timed(t, 20, WAIT_TIMEOUT) >= 19);
	due.QuadPart = -50 * 10000;
	SetWaitableTimer(t, &due, 0, 0, 0, FALSE);
	SetWaitableTimer(held, &due, 0, 0, 0, FALSE);
	CHECK(timed(t, 10, WAIT_TIMEOUT) < 45);
	ms = timed(t, INFINITE, WAIT_OBJECT_0);
	CHECK(ms >= 20 && ms < 1000);
	CHECK(timed(t, 20, WAIT_TIMEOUT) >= 19);
	timed(held, INFINITE, WAIT_OBJECT_0);
	timed(held, 0, WAIT_OBJECT_0);
	SetWaitableTimer(held, &due, 0, 0, 0, FALSE);
	timed(held, 0, WAIT_TIMEOUT);

	GetSystemTimeAsFileTime((FILETIME *)&due);
	due.QuadPart += 60 * 10000;
	SetWaitableTimer(t, &due, 0, 0, 0, FALSE);
	ms = timed(t, INFINITE, WAIT_OBJECT_0);
	CHECK(ms >= 40 && ms < 1000);

	due.QuadPart = -10000;
	SetWaitableTimer(t, &due, 40, 0, 0, FALSE);
	Sleep(210);
	CHECK(timed(t, INFINITE, WAIT_OBJECT_0) < 20);
	ms = clock_ms();
	for (int i = 0; i < 5; i++) timed(t, INFINITE, WAIT_OBJECT_0);
	ms = clock_ms() - ms;
	CHECK(ms >= 150 && ms < 1000);
	CloseHandle(t);
	CloseHandle(held);
}

static void memory_case(void)
{
	Frame f;
	BYTE *p = VirtualAlloc(0, 0x30000, MEM_RESERVE, PAGE_NOACCESS);
	CHECK(p && !((DWORD)p & 0xFFFF) && !((DWORD)p >> 31));
	CATCH(f, p[0x1000] = 1);
	CHECK(f.seen.ExceptionCode == EXCEPTION_ACCESS_VIOLATION && f.seen.ExceptionInformation[1] == (DWORD)p + 0x1000);
	CHECK(VirtualAlloc(p + 0x1000, 0x2000, MEM_COMMIT, PAGE_READWRITE) == p + 0x1000);
	p[0x1000] = 7;
	CHECK(VirtualAlloc(p + 0x1000, 0x1000, MEM_COMMIT, PAGE_READWRITE) == p + 0x1000 && p[0x1000] == 7);
	CHECK(VirtualFree(p + 0x1000, 0x1000, MEM_DECOMMIT));
	CATCH(f, p[0x1000] = 1);
	CHECK(f.seen.ExceptionCode == EXCEPTION_ACCESS_VIOLATION);
	CHECK(VirtualAlloc(p + 0x1000, 0x1000, MEM_COMMIT, PAGE_READWRITE) && !p[0x1000]);
	CHECK(!VirtualFree(p + 0x1000, 0, MEM_RELEASE) && !VirtualFree(p, 0x1000, MEM_RELEASE));
	CHECK(VirtualFree(p, 0, MEM_RELEASE) && !VirtualFree(p, 0, MEM_RELEASE));
	CHECK(VirtualAlloc(p, 0x10000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE) == p && !p[0]);
	CHECK(!VirtualAlloc(p, 0x10000, MEM_RESERVE, PAGE_READWRITE) && GetLastError() == ERROR_INVALID_ADDRESS);
	CHECK(VirtualFree(p, 0, MEM_RELEASE));
}

static DWORD digest(const void *data, int n)
{
	DWORD h = 2166136261u;
	for (const BYTE *b = data; n--; b++) h = (h ^ *b) * 16777619;
	return h;
}

static int refused(void *p)
{
	SetLastError(0);
	return !HeapFree(GetProcessHeap(), 0, p) && GetLastError() == ERROR_INVALID_PARAMETER;
}

static void heap_case(void)
{
	HANDLE heap = GetProcessHeap();
	BYTE *p = HeapAlloc(heap, 0, 100), *q = HeapAlloc(heap, HEAP_ZERO_MEMORY, 1000);
	CHECK(p && q && p != q && !q[0] && !q[999] && HeapSize(heap, 0, p) >= 100);
	p[99] = 5;
	p = HeapReAlloc(heap, 0, p, 5000);
	CHECK(p && p[99] == 5 && HeapFree(heap, 0, q) && HeapFree(heap, 0, 0));
	CHECK(refused(q) && refused(p + 4) && refused(p + 16) && refused((void *)0xFF36383B) && refused(heap_case));
	CHECK(GetProcAddress(GetModuleHandleA("ntdll.dll"), "wine_get_version") || refused((void *)0x43400000));
	CHECK(p[99] == 5 && HeapFree(heap, 0, p));
}

static void text_case(void)
{
	char all[256], back[256];
	WCHAR wide[256];
	WORD kinds[256], wide_kinds[256];
	BOOL lost;
	CPINFO info;
	for (int i = 0; i < 256; i++) all[i] = i;
	CHECK(GetACP() == 1252 && GetCPInfo(1252, &info) && info.MaxCharSize == 1 && info.DefaultChar[0] == '?' && !info.LeadByte[0]);
	CHECK(MultiByteToWideChar(1252, 0, all, 256, wide, 256) == 256 && wide[0x80] == 0x20AC && wide[0xE9] == 0xE9);
	CHECK(WideCharToMultiByte(1252, 0, wide, 256, back, 256, 0, &lost) == 256 && !lost && digest(back, 256) == digest(all, 256));
	CHECK(WideCharToMultiByte(1252, 0, L"\x4E00", 1, back, 1, 0, &lost) == 1 && lost && back[0] == '?');
	CHECK(!MultiByteToWideChar(1252, 0, all, 256, wide, 10) && GetLastError() == ERROR_INSUFFICIENT_BUFFER);
	CHECK(MultiByteToWideChar(1252, 0, "ab", -1, 0, 0) == 3);
	CHECK(GetStringTypeA(0x409, CT_CTYPE1, all, 256, kinds) && GetStringTypeW(CT_CTYPE1, wide, 256, wide_kinds));
	CHECK(digest(kinds, 512) == digest(wide_kinds, 512));
	for (int i = 0; i < 128; i++) CHECK(!!(kinds[i] & C1_ALPHA) == ((i | 32) >= 'a' && (i | 32) <= 'z') && !!(kinds[i] & C1_DIGIT) == (i >= '0' && i <= '9'));
	CHECK(kinds[0xE9] & C1_LOWER && kinds[0xC9] & C1_UPPER && kinds['\t'] & C1_SPACE && kinds[' '] & C1_BLANK && kinds['f'] & C1_XDIGIT && kinds['!'] & C1_PUNCT);
	CHECK(digest(kinds, 512) == 0xDF4F4ACB);
	CHECK(LCMapStringA(0x409, LCMAP_UPPERCASE, "az\xE9\xFF\x9C\xF7!", -1, back, 256) == 8 && digest(back, 8) == digest("AZ\xC9\x9F\x8C\xF7!", 8));
	CHECK(LCMapStringA(0x409, LCMAP_LOWERCASE, "AZ\xC9\x9F\x8C\xD7!", -1, back, 256) == 8 && digest(back, 8) == digest("az\xE9\xFF\x9C\xD7!", 8));
	CHECK(LCMapStringW(0x409, LCMAP_UPPERCASE, L"x\x153", 2, wide, 4) == 2 && wide[0] == 'X' && wide[1] == 0x152);
	CHECK(CompareStringA(0x409, 0, "abc", -1, "abd", -1) == CSTR_LESS_THAN && CompareStringA(0x409, 0, "Zoo", -1, "apple", -1) == CSTR_GREATER_THAN);
	CHECK(CompareStringA(0x409, 0, "a", -1, "A", -1) == CSTR_LESS_THAN && CompareStringA(0x409, NORM_IGNORECASE, "MAP", -1, "map", -1) == CSTR_EQUAL);
	CHECK(CompareStringA(0x409, 0, "map2", 4, "map", 3) == CSTR_GREATER_THAN && CompareStringW(0x409, 0, L"_a", -1, L"1a", -1) == CSTR_LESS_THAN);
	CHECK(GetLocaleInfoA(0x409, LOCALE_SDECIMAL, back, 256) == 2 && back[0] == '.' && GetLocaleInfoA(0x409, LOCALE_IDEFAULTANSICODEPAGE, back, 256) == 5);
	CHECK(SetEnvironmentVariableA("FOEHN_CHECK", "1") && SetEnvironmentVariableA("FOEHN_CHECK", 0));
}

static void console_case(void)
{
	DWORD n = 0;
	HANDLE out = GetStdHandle(STD_OUTPUT_HANDLE), nul = CreateFileA("nul", GENERIC_WRITE, 0, 0, OPEN_EXISTING, 0, 0);
	CHECK(nul != INVALID_HANDLE_VALUE && SetStdHandle(STD_OUTPUT_HANDLE, nul) && GetStdHandle(STD_OUTPUT_HANDLE) == nul);
	CHECK(WriteFile(nul, "gone", 4, &n, 0) && n == 4 && SetStdHandle(STD_OUTPUT_HANDLE, out) && CloseHandle(nul));
}

void start(void)
{
	threads_case();
	events_case();
	timers_case();
	memory_case();
	heap_case();
	text_case();
	console_case();
	say("threads, events, timers, memory and text: pass\n");
	ExitProcess(42);
}
