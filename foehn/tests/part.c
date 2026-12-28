#include <winsock2.h>
#include <windows.h>
#include <errno.h>
#include <fcntl.h>
#include <io.h>
#include <setjmp.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>

__thread int per_thread = 5;
static int attached, threads;
static int *volatile moved = &attached;

BOOL WINAPI DllMain(HINSTANCE self, DWORD why, LPVOID reserved)
{
	(void)self, (void)reserved;
	if (why == DLL_PROCESS_ATTACH) attached++;
	if (why == DLL_THREAD_ATTACH) InterlockedIncrement((LONG *)&threads);
	if (why == DLL_THREAD_DETACH) InterlockedExchangeAdd((LONG *)&threads, 100);
	return TRUE;
}

int attach_count(void) { return *moved; }
int thread_count(void) { return threads; }
int next_in_thread(void) { return ++per_thread; }
int by_number(void) { return 1234; }

int jump_back(void)
{
	jmp_buf back;
	volatile int kept = 7;
	if (_setjmp3(back, 0)) return kept;
	kept = 42;
	longjmp(back, 1);
	return 0;
}

int print_into(char *out, size_t room) { return _snprintf(out, room, "%I64d %-4s| %.3f", -5000000000ll, "ab", 1.5); }

static const int fixed = 9;
static int writable;

static DWORD protection(const void *p)
{
	MEMORY_BASIC_INFORMATION m;
	if (VirtualQuery(p, &m, sizeof m) != sizeof m || m.State != MEM_COMMIT) return 0;
	return (char *)p >= (char *)m.BaseAddress && (char *)p < (char *)m.BaseAddress + m.RegionSize ? m.Protect : 0;
}

static int memory_case(void)
{
	if (!(protection(&fixed) == PAGE_READONLY && protection((void *)(uintptr_t)by_number) == PAGE_EXECUTE_READ)) return 22;
	if (!(protection(&writable) & (PAGE_READWRITE | PAGE_WRITECOPY))) return 23;
	MEMORY_BASIC_INFORMATION m;
	if (!(VirtualQuery((void *)0x1000, &m, sizeof m) && m.State == MEM_FREE)) return 24;
	DWORD start = GetTickCount();
	for (int i = 0; i < 20000; i++) protection(&writable);
	if (!(GetTickCount() - start < 1000)) return 25;
	return 0;
}

static int lock_case(void)
{
	OVERLAPPED at = {0};
	HANDLE h[3];
	for (int i = 0; i < 3; i++) {
		h[i] = CreateFileW(L"use.lock", GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, 0, OPEN_ALWAYS, 0, 0);
		if (h[i] == INVALID_HANDLE_VALUE) return 80;
	}
	if (!LockFileEx(h[0], LOCKFILE_FAIL_IMMEDIATELY, 0, 1, 0, &at) || !LockFileEx(h[1], 0, 0, 1, 0, &at)) return 81;
	if (LockFileEx(h[2], LOCKFILE_FAIL_IMMEDIATELY | LOCKFILE_EXCLUSIVE_LOCK, 0, 1, 0, &at) || GetLastError() != ERROR_LOCK_VIOLATION) return 82;
	if (!UnlockFileEx(h[0], 0, 1, 0, &at) || !CloseHandle(h[1])) return 83;
	if (!LockFileEx(h[2], LOCKFILE_FAIL_IMMEDIATELY | LOCKFILE_EXCLUSIVE_LOCK, 0, 1, 0, &at)) return 84;
	if (LockFileEx(h[0], LOCKFILE_FAIL_IMMEDIATELY, 0, 1, 0, &at) || GetLastError() != ERROR_LOCK_VIOLATION) return 85;
	at.Offset = 1;
	if (!LockFileEx(h[0], LOCKFILE_FAIL_IMMEDIATELY, 0, 1, 0, &at)) return 86;
	CloseHandle(h[0]), CloseHandle(h[2]);
	return DeleteFileW(L"use.lock") ? 0 : 87;
}

static int folder_case(void)
{
	static const WCHAR *const made[] = {L"disk", L"disk\\old", L"disk\\new", L"disk\\new\\deep", L"disk\\other"};
	static const DWORD through = MOVEFILE_WRITE_THROUGH;
	ULARGE_INTEGER room = {.QuadPart = 0};
	for (int i = 0; i < 5; i++)
		if (!CreateDirectoryW(made[i], 0)) return 90;
	HANDLE h = CreateFileW(L"disk\\new\\deep\\a.txt", GENERIC_WRITE, 0, 0, CREATE_NEW, 0, 0);
	if (h == INVALID_HANDLE_VALUE || !CloseHandle(h)) return 91;
	if (MoveFileExW(L"disk\\new", L"disk\\other", through) || GetLastError() != ERROR_ALREADY_EXISTS) return 92;
	if (!MoveFileExW(L"disk\\new", L"disk\\old\\moved", through) || GetFileAttributesW(L"disk\\old\\moved\\deep\\a.txt") == INVALID_FILE_ATTRIBUTES) return 93;
	if (MoveFileExW(L"disk\\new", L"disk\\again", through) || GetLastError() != ERROR_FILE_NOT_FOUND) return 94;
	if (!GetDiskFreeSpaceExW(L"disk\\old", &room, 0, 0) || !room.QuadPart) return 95;
	if (GetDiskFreeSpaceExW(L"disk\\absent", &room, 0, 0)) return 96;
	if (RemoveDirectoryW(L"disk\\old") || GetLastError() != ERROR_DIR_NOT_EMPTY) return 97;
	if (!DeleteFileW(L"disk\\old\\moved\\deep\\a.txt") || !RemoveDirectoryW(L"disk\\old\\moved\\deep") || !RemoveDirectoryW(L"disk\\old\\moved")) return 98;
	return RemoveDirectoryW(L"disk\\old") && RemoveDirectoryW(L"disk\\other") && RemoveDirectoryW(L"disk") ? 0 : 99;
}

static int long_file_case(void)
{
	enum { LINES = 3000, EACH = 9, BESIDE = 1 << 16 };
	char line[16], *beside = NULL;
	HANDLE h = CreateFileW(L"long.txt", GENERIC_READ | GENERIC_WRITE, 0, 0, CREATE_NEW, 0, 0);
	int fd = h == INVALID_HANDLE_VALUE ? -1 : _open_osfhandle((intptr_t)h, _O_BINARY);
	FILE *f = fd < 0 ? NULL : _fdopen(fd, "wb");
	if (!f) return 45;
	for (int i = 0; i < LINES; i++) {
		if (__mingw_fprintf(f, "%05d\t%s", i, "ab") != 8 || fputc('\n', f) != '\n') return 46;
		if (!i && !(beside = calloc(1, BESIDE))) return 46;
	}
	for (int i = 0; i < BESIDE; i++)
		if (beside[i]) return 46;
	free(beside);
	if (fflush(f) || ferror(f) || _fileno(f) != fd || fclose(f)) return 47;
	fd = _open("long.txt", _O_RDONLY | _O_BINARY);
	for (int i = 0; i < LINES; i++) {
		char want[16];
		_snprintf(want, sizeof want, "%05d\tab\n", i);
		line[EACH] = 0;
		if (_read(fd, line, EACH) != EACH || strcmp(line, want)) return 48;
	}
	return _read(fd, line, 1) || _close(fd) || remove("long.txt") ? 49 : 0;
}

static ULONGLONG ran(void)
{
	FILETIME born, gone, kernel;
	ULARGE_INTEGER user;
	return GetThreadTimes(GetCurrentThread(), &born, &gone, &kernel, (FILETIME *)&user) ? user.QuadPart : 0;
}

static int running_time_case(void)
{
	ULONGLONG before = ran();
	DWORD start = GetTickCount();
	Sleep(60);
	if (!before || ran() - before > 300000) return 26;
	for (before = ran(); ran() - before < 100000;)
		if (GetTickCount() - start > 10000) return 27;
	return 0;
}

static SRWLOCK arrivals_lock;
static HANDLE arrivals[2];
static SOCKET listener;
static int counted, last;

static DWORD WINAPI count_arrivals(void *unused)
{
	char text[8];
	(void)unused;
	while (WaitForMultipleObjects(2, arrivals, FALSE, INFINITE) == WAIT_OBJECT_0 + 1)
		while (recvfrom(listener, text, sizeof text, 0, 0, 0) >= 0) {
			AcquireSRWLockExclusive(&arrivals_lock);
			counted++;
			ReleaseSRWLockExclusive(&arrivals_lock);
		}
	last = WSAGetLastError();
	return 0;
}

static int arrival_case(const SOCKET *s, const struct sockaddr_in *to)
{
	int seen = 0;
	InitializeSRWLock(&arrivals_lock);
	listener = s[1];
	arrivals[0] = CreateEventW(NULL, TRUE, FALSE, NULL);
	arrivals[1] = CreateEventW(NULL, FALSE, FALSE, NULL);
	if (!(arrivals[0] && arrivals[1] && !WSAEventSelect(listener, arrivals[1], FD_READ))) return 38;
	if (!(WaitForSingleObject(arrivals[1], 30) == WAIT_TIMEOUT)) return 39;
	HANDLE t = CreateThread(NULL, 0, count_arrivals, NULL, 0, NULL);
	for (int i = 1; i <= 500; i++) {
		sendto(s[0], "tick", 5, 0, (const void *)to, sizeof *to);
		for (int tries = 0; i % 10 == 0 && seen < i && tries < 2000; tries++) {
			Sleep(1);
			AcquireSRWLockExclusive(&arrivals_lock);
			seen = counted;
			ReleaseSRWLockExclusive(&arrivals_lock);
		}
	}
	SetEvent(arrivals[0]);
	if (!(WaitForSingleObject(t, 2000) == WAIT_OBJECT_0)) return 40;
	if (!(seen == 500 && last == WSAEWOULDBLOCK)) return 41;
	if (!(!WSAEventSelect(listener, arrivals[1], 0))) return 42;
	ResetEvent(arrivals[1]);
	sendto(s[0], "tick", 5, 0, (const void *)to, sizeof *to);
	if (!(WaitForSingleObject(arrivals[1], 30) == WAIT_TIMEOUT)) return 43;
	CloseHandle(t), CloseHandle(arrivals[0]), CloseHandle(arrivals[1]);
	return 0;
}

static int socket_case(void)
{
	WSADATA data;
	SOCKET s[2];
	struct sockaddr_in at[2], from;
	int n = sizeof from;
	u_long on = 1;
	char text[8] = {0};
	if (!(!WSAStartup(0x202, &data))) return 30;
	for (int i = 0; i < 2; i++) {
		int size = sizeof at[i];
		at[i] = (struct sockaddr_in){.sin_family = AF_INET, .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
		s[i] = socket(AF_INET, SOCK_DGRAM, 0);
		if (!(s[i] != INVALID_SOCKET && !bind(s[i], (void *)&at[i], size) && !getsockname(s[i], (void *)&at[i], &size))) return 31;
	}
	static const int linux_only[] = {0, 1, 10, 16, 17, 38, 40};
	for (int i = 0; i < 7; i++)
		if (socket(linux_only[i], SOCK_DGRAM, 0) != INVALID_SOCKET || WSAGetLastError() != WSAEAFNOSUPPORT) return 44;
	if (!(!ioctlsocket(s[1], FIONBIO, &on))) return 32;
	if (!(recvfrom(s[1], text, sizeof text, 0, 0, 0) < 0 && WSAGetLastError() == WSAEWOULDBLOCK)) return 33;
	if (!(bind(s[0], (void *)&at[1], sizeof at[1]) < 0)) return 34;
	if (!(sendto(s[0], "hello", 6, 0, (void *)&at[1], sizeof at[1]) == 6)) return 35;
	fd_set ready;
	FD_ZERO(&ready);
	FD_SET(s[1], &ready);
	struct timeval wait = {2, 0};
	if (!(select(0, &ready, 0, 0, &wait) == 1 && FD_ISSET(s[1], &ready))) return 36;
	if (!(recvfrom(s[1], text, sizeof text, 0, (void *)&from, &n) == 6 && !strcmp(text, "hello") && from.sin_port == at[0].sin_port)) return 37;
	int bad = arrival_case(s, &at[1]);
	closesocket(s[0]), closesocket(s[1]);
	return bad;
}

int sharing_case(void)
{
	static const WCHAR log[] = L"save\\log.txt", other[] = L"save\\new.txt";
	HANDLE h = CreateFileW(log, GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL, CREATE_ALWAYS, 0, NULL);
	if (h != INVALID_HANDLE_VALUE || GetLastError() != ERROR_SHARING_VIOLATION) return 80;
	if (DeleteFileW(log) || GetLastError() != ERROR_SHARING_VIOLATION) return 81;
	h = CreateFileW(other, GENERIC_WRITE, 0, NULL, CREATE_NEW, 0, NULL);
	if (h == INVALID_HANDLE_VALUE || MoveFileExW(other, log, MOVEFILE_REPLACE_EXISTING) || !CloseHandle(h)) return 82;
	if (MoveFileExW(other, log, MOVEFILE_REPLACE_EXISTING) || !DeleteFileW(other)) return 83;
	h = CreateFileW(log, FILE_READ_ATTRIBUTES, 0, NULL, OPEN_EXISTING, 0, NULL);
	return h == INVALID_HANDLE_VALUE || !CloseHandle(h) ? 84 : 0;
}

int outside_case(void)
{
	static const char *const outside[] = {"link-out\\secret.txt", "..\\outside\\secret.txt", "file-out", "C:\\windows\\win.ini", "/etc/passwd"};
	static const char *const fresh[] = {"link-out\\made.txt", "hang", "..\\outside\\made.txt", "..\\made.txt"};
	char text[8] = {0};
	for (int i = 0; i < 5; i++)
		if (_open(outside[i], _O_RDONLY) != -1 || _open(outside[i], _O_WRONLY) != -1) return 50 + i;
	if (!remove("link-out\\secret.txt") || !remove("..\\outside\\secret.txt")) return 55;
	for (int i = 0; i < 4; i++)
		if (_open(fresh[i], _O_CREAT | _O_WRONLY, _S_IREAD | _S_IWRITE) != -1) return 60 + i;
	if (GetFileAttributesW(L"\\\\?\\unix\\") != INVALID_FILE_ATTRIBUTES || LoadLibraryW(L"\\\\?\\part2.dll")) return 66;
	WCHAR whole[MAX_PATH + 8] = L"\\\\?\\";
	GetModuleFileNameW(GetModuleHandleW(L"part.dll"), whole + 4, MAX_PATH);
	wcscpy(wcsrchr(whole, L'\\') + 1, L"part2.dll");
	if (GetFileAttributesW(whole) == INVALID_FILE_ATTRIBUTES || !LoadLibraryW(whole)) return 67;
	if (LoadLibraryA("linked.dll")) return 68;
	static const WCHAR *const leaving[] = {L"link-out", L"file-out", L"hang", L"linked.dll"};
	for (int i = 0; i < 4; i++) {
		WIN32_FIND_DATAW found;
		HANDLE search = FindFirstFileW(leaving[i], &found);
		if (search == INVALID_HANDLE_VALUE || wcscmp(found.cFileName, leaving[i]) || !(found.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT)) return 74 + i;
		if (found.nFileSizeLow || found.nFileSizeHigh || FindNextFileW(search, &found) || !FindClose(search)) return 78 + i;
	}
	HANDLE h = CreateFileA("pipe", GENERIC_WRITE, 0, 0, OPEN_EXISTING, 0, 0);
	if (h != INVALID_HANDLE_VALUE || _open("pipe", _O_RDONLY) != -1 || _open("pipe", _O_WRONLY) != -1) return 65;
	int fd = _open("link-in\\crt.txt", _O_CREAT | _O_EXCL | _O_RDWR, _S_IREAD | _S_IWRITE);
	if (fd == -1 || _close(fd)) return 70;
	if (_open("DATA\\crt.txt", _O_CREAT | _O_EXCL | _O_RDWR, _S_IREAD | _S_IWRITE) != -1 || errno != EEXIST) return 71;
	if (remove("data\\crt.txt") || !remove("data\\crt.txt") || errno != ENOENT || !remove("data\\sub")) return 72;
	fd = _open("data\\sub\\file.txt", _O_RDONLY | _O_BINARY);
	if (fd == -1 || _read(fd, text, sizeof text) != 5 || strcmp(text, "hello") || _close(fd)) return 73;
	return 0;
}

int inside(void)
{
	int bad = memory_case();
	if (!bad) bad = lock_case();
	if (!bad) bad = folder_case();
	if (!bad) bad = long_file_case();
	if (!bad) bad = running_time_case();
	return bad ? bad : socket_case();
}
