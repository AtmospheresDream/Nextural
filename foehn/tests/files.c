#include "check.h"

static HANDLE open_as(const char *name, DWORD access, DWORD how)
{
	return CreateFileA(name, access, FILE_SHARE_READ | FILE_SHARE_WRITE, 0, how, FILE_ATTRIBUTE_NORMAL, 0);
}

static int reads(const char *name, const char *text)
{
	char got[64];
	DWORD n = 0;
	HANDLE h = open_as(name, GENERIC_READ, OPEN_EXISTING);
	if (h == INVALID_HANDLE_VALUE) return 0;
	CHECK(ReadFile(h, got, sizeof got, &n, 0) && CloseHandle(h));
	int same = n == (DWORD)length(text);
	while (same && n--) same = got[n] == text[n];
	return same;
}

static int refused(const char *name, DWORD access, DWORD how, DWORD error)
{
	SetLastError(0);
	return open_as(name, access, how) == INVALID_HANDLE_VALUE && GetLastError() == error;
}

static void put(const char *name, DWORD how, const char *text)
{
	DWORD n;
	HANDLE h = open_as(name, GENERIC_WRITE, how);
	CHECK(h != INVALID_HANDLE_VALUE && WriteFile(h, text, length(text), &n, 0) && n == (DWORD)length(text) && CloseHandle(h));
}

static void names_case(void)
{
	static const char *const same[] = {
		"Data/Sub/File.TXT", "data\\sub\\file.txt", "DATA/SUB\\FILE.TXT", ".\\data\\.\\sub//file.txt", "data\\..\\data\\sub\\..\\..\\DATA\\sub\\file.txt",
		"missing\\..\\data\\sub\\file.txt", "data\\sub\\file.txt.", "data\\sub\\file.txt ", "..\\Game\\data\\sub\\file.txt", "link-in\\sub\\file.txt",
	};
	for (int i = 0; i < (int)(sizeof same / sizeof *same); i++)
		if (!reads(same[i], "hello")) say(same[i]), CHECK(0);
	char path[MAX_PATH + 32];
	int n = GetModuleFileNameA(0, path, MAX_PATH);
	while (n && path[n - 1] != '\\') n--;
	memcpy(path + n, "data\\sub\\file.txt", 18);
	CHECK(reads(path, "hello"));
	CHECK(refused("data\\sub\\none.txt", GENERIC_READ, OPEN_EXISTING, ERROR_FILE_NOT_FOUND));
	CHECK(refused("data\\none\\file.txt", GENERIC_READ, OPEN_EXISTING, ERROR_PATH_NOT_FOUND));
	CHECK(refused("data\\none\\new.txt", GENERIC_WRITE, CREATE_ALWAYS, ERROR_PATH_NOT_FOUND));
	CHECK(refused("data", GENERIC_READ, OPEN_EXISTING, ERROR_ACCESS_DENIED));
	CHECK(refused("", GENERIC_READ, OPEN_EXISTING, ERROR_PATH_NOT_FOUND));
	CHECK(refused("what?.txt", GENERIC_WRITE, CREATE_ALWAYS, ERROR_INVALID_NAME));
}

static void contents_case(void)
{
	char got[16];
	DWORD n;
	CHECK(CreateDirectoryA("Save", 0) && !CreateDirectoryA("save", 0) && GetLastError() == ERROR_ALREADY_EXISTS);
	CHECK(!CreateDirectoryA("none\\deeper", 0) && GetLastError() == ERROR_PATH_NOT_FOUND);
	put("save/Slot1.sav", CREATE_NEW, "one two");
	CHECK(refused("SAVE\\SLOT1.SAV", GENERIC_WRITE, CREATE_NEW, ERROR_FILE_EXISTS));
	put("save\\slot1.SAV", CREATE_ALWAYS, "three");
	CHECK(GetLastError() == ERROR_ALREADY_EXISTS && reads("Save\\Slot1.sav", "three"));
	put("save\\other.sav", OPEN_ALWAYS, "x");
	CHECK(!GetLastError() && refused("save\\third.sav", GENERIC_WRITE, TRUNCATE_EXISTING, ERROR_FILE_NOT_FOUND));
	put("save\\other.sav", TRUNCATE_EXISTING, "");
	CHECK(reads("save\\other.sav", ""));

	HANDLE h = open_as("save\\slot1.sav", GENERIC_READ | GENERIC_WRITE, OPEN_EXISTING);
	CHECK(GetFileType(h) == FILE_TYPE_DISK && SetFilePointer(h, 0, 0, FILE_END) == 5 && WriteFile(h, " four", 5, &n, 0));
	CHECK(SetFilePointer(h, -4, 0, FILE_CURRENT) == 6 && ReadFile(h, got, 16, &n, 0) && n == 4 && got[0] == 'f');
	CHECK(ReadFile(h, got, 16, &n, 0) && !n && SetFilePointer(h, 3, 0, FILE_BEGIN) == 3 && SetEndOfFile(h) && FlushFileBuffers(h));
	CHECK(CloseHandle(h) && !CloseHandle(h) && GetLastError() == ERROR_INVALID_HANDLE && reads("save\\slot1.sav", "thr"));
	CHECK(!WriteFile(h, "x", 1, &n, 0) && GetLastError() == ERROR_INVALID_HANDLE);
	CHECK(DeleteFileA("SAVE\\slot1.sav") && !DeleteFileA("SAVE\\slot1.sav") && GetLastError() == ERROR_FILE_NOT_FOUND);
	CHECK(!DeleteFileA("data") && GetLastError() == ERROR_ACCESS_DENIED);
}

static void sharing_case(void)
{
	enum { ALL = FILE_SHARE_READ | FILE_SHARE_WRITE };
	put("save\\log.txt", CREATE_NEW, "first");
	HANDLE log = CreateFileA("save\\log.txt", GENERIC_WRITE, FILE_SHARE_READ, 0, OPEN_EXISTING, 0, 0);
	CHECK(log != INVALID_HANDLE_VALUE && reads("save\\log.txt", "first"));
	CHECK(refused("save\\log.txt", GENERIC_WRITE, OPEN_EXISTING, ERROR_SHARING_VIOLATION));
	CHECK(refused("save\\log.txt", GENERIC_WRITE, CREATE_ALWAYS, ERROR_SHARING_VIOLATION));
	CHECK(CreateFileA("save\\log.txt", GENERIC_READ, FILE_SHARE_READ, 0, OPEN_EXISTING, 0, 0) == INVALID_HANDLE_VALUE);
	CHECK(!DeleteFileA("save\\log.txt") && GetLastError() == ERROR_SHARING_VIOLATION && reads("save\\log.txt", "first"));
	int bad = ((int (*)(void))(void *)GetProcAddress(LoadLibraryA("part.dll"), "sharing_case"))();
	if (bad) say("part.dll case "), say_number(bad), CHECK(0);
	CHECK(CloseHandle(log));
	HANDLE one = open_as("save\\log.txt", GENERIC_WRITE, OPEN_EXISTING), two = CreateFileA("save\\log.txt", GENERIC_WRITE, ALL, 0, CREATE_ALWAYS, 0, 0);
	CHECK(one != INVALID_HANDLE_VALUE && two != INVALID_HANDLE_VALUE && CloseHandle(one) && CloseHandle(two));
	CHECK(reads("save\\log.txt", "") && DeleteFileA("save\\log.txt"));
}

static int same_text(const char *a, const char *b)
{
	while (*a && *a == *b) a++, b++;
	return *a == *b;
}

static int find(const char *spec, const char *names)
{
	WIN32_FIND_DATAA d;
	char all[256];
	int n = 0;
	HANDLE h = FindFirstFileA(spec, &d);
	if (h == INVALID_HANDLE_VALUE) return same_text(names, "");
	do {
		CHECK(n + length(d.cFileName) + 2 < 256);
		if (d.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) all[n++] = '/';
		else if (same_text(d.cFileName, "File.TXT")) CHECK(d.nFileSizeLow == 5 && !d.nFileSizeHigh);
		memcpy(all + n, d.cFileName, length(d.cFileName));
		n += length(d.cFileName);
		all[n++] = ' ';
	} while (FindNextFileA(h, &d));
	CHECK(GetLastError() == ERROR_NO_MORE_FILES && FindClose(h));
	all[n] = 0;
	if (same_text(all, names)) return 1;
	say(spec), say(" found "), say(all), say("\n");
	return 0;
}

static void search_case(void)
{
	CHECK(find("data\\sub\\*", "/. /.. b_1.txt File.TXT first.png ") && find("DATA/sub/*.*", "/. /.. b_1.txt File.TXT first.png "));
	CHECK(find("data\\sub\\*.txt", "b_1.txt File.TXT ") && find("data\\sub\\fi?e.*", "File.TXT ") && find("data\\SUB", "/Sub "));
	CHECK(find("data\\sub\\file.txt", "File.TXT "));
	CHECK(find("data\\sub\\*.wav", "") && GetLastError() == ERROR_FILE_NOT_FOUND);
	CHECK(find("data\\none\\*", "") && GetLastError() == ERROR_PATH_NOT_FOUND);
}

static void escape_case(void)
{
	static const char *const outside[] = {
		"..\\outside\\secret.txt", "../outside/secret.txt", "data\\..\\..\\outside\\secret.txt", "save/../../outside/secret.txt", "link-out\\secret.txt",
		"file-out", "LINK-OUT\\SECRET.TXT", "link-in\\..\\..\\outside\\secret.txt", "C:\\windows\\win.ini", "Z:\\etc\\passwd", "\\etc\\passwd", "/etc/passwd",
		"\\\\?\\Z:\\etc\\passwd", "\\\\server\\share\\x", "...\\...\\outside\\secret.txt", ".. \\outside\\secret.txt", "..\\game2\\near.txt",
		"/proc/self/cwd/../outside/secret.txt",
	};
	static const char *const fresh[] = {"..\\made.txt", "link-out\\made.txt", "hang", "..\\outside\\made.txt", "/tmp/foehn-made.txt"};
	for (int i = 0; i < (int)(sizeof outside / sizeof *outside); i++) {
		HANDLE h = open_as(outside[i], GENERIC_READ, OPEN_EXISTING), w = open_as(outside[i], GENERIC_WRITE, OPEN_EXISTING);
		if (h != INVALID_HANDLE_VALUE || w != INVALID_HANDLE_VALUE) say(outside[i]), CHECK(0);
	}
	for (int i = 0; i < 5; i++)
		if (open_as(fresh[i], GENERIC_WRITE, CREATE_ALWAYS) != INVALID_HANDLE_VALUE) say(fresh[i]), CHECK(0);
	CHECK(!DeleteFileA("..\\outside\\secret.txt") && !DeleteFileA("link-out\\secret.txt"));
	CHECK(!CreateDirectoryA("..\\made", 0) && !CreateDirectoryA("link-out\\made", 0));
	CHECK(find("..\\*", "") && find("link-out\\*", "") && find("..\\outside\\*", "") && find("\\*", "") && find("/etc/*", ""));
	CHECK(find("*-out", "") && find("*-in", "/link-in "));
	CHECK(find("..\\Game\\link-in\\*", "/. /.. /Sub "));
	for (int i = 0; i < 3; i++)
		CHECK(refused("pipe", i == 0 ? GENERIC_READ : i == 1 ? GENERIC_WRITE : GENERIC_READ | GENERIC_WRITE, i == 1 ? CREATE_ALWAYS : OPEN_EXISTING, ERROR_ACCESS_DENIED));
	int bad = ((int (*)(void))(void *)GetProcAddress(LoadLibraryA("part.dll"), "outside_case"))();
	if (bad) say("part.dll case "), say_number(bad), CHECK(0);
}

void start(void)
{
	names_case();
	contents_case();
	sharing_case();
	search_case();
	if (!GetProcAddress(GetModuleHandleA("ntdll.dll"), "wine_get_version")) escape_case();
	say("files: pass\n");
	ExitProcess(42);
}
