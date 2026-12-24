#include "addr.h"
#include "check.h"

int throw_round(int seed);
int game_throw_round(void);
void throw_uncaught(void);

void *(*game_malloc)(unsigned) = (void *)GAME_MALLOC;
int (*game_file_exists)() = (void *)GAME_FILE_EXISTS;
static BYTE *const open_read = (BYTE *)GAME_OPEN_READ;

void *game_throw, *game_handler;
__asm__(".globl __CxxThrowException@8, ___CxxFrameHandler3\n__CxxThrowException@8: jmp *_game_throw\n___CxxFrameHandler3: jmp *_game_handler\n"
	".data\n.globl \"??_7type_info@@6B@\"\n\"??_7type_info@@6B@\": .long 0\n.text");

static BYTE *base;
static DWORD image_size;

static BYTE *search(BYTE *from, BYTE *end, const void *what, int n)
{
	for (; from + n <= end; from++) {
		int i = 0;
		while (i < n && from[i] == ((const BYTE *)what)[i]) i++;
		if (i == n) return from;
	}
	return 0;
}

static void find_runtime(void)
{
	static const DWORD exception[] = {0xE06D7363, 1, 0, 0, 3, 0x19930520};
	CHECK(open_read[0] == 0x6A && open_read[1] == 0xFF && open_read[2] == 0x68);
	BYTE *thunk = *(BYTE **)(open_read + 3), *jump = thunk;
	while (jump < thunk + 64 && !(jump[0] == 0xB8 && jump[5] == 0xE9)) jump++;
	CHECK(jump < thunk + 64 && (**(DWORD **)(jump + 1) & 0x1FFFFFFF) - 0x19930520 < 3);
	game_handler = jump + 10 + *(int *)(jump + 6);
	BYTE load[5] = {0xBE};
	*(BYTE **)(load + 1) = search(base, base + image_size, exception, sizeof exception);
	CHECK(*(DWORD *)(load + 1));
	BYTE *use = search(base, base + image_size, load, 5);
	CHECK(use);
	while (!(use[0] == 0x55 && use[1] == 0x8B && use[2] == 0xEC)) use--;
	game_throw = use;
}

static DWORD WINAPI rounds(void *seed)
{
	for (int i = 0; i < 500; i++) {
		int bad = throw_round((int)seed + i);
		if (!bad) bad = game_throw_round();
		if (bad) say("tests/throw.cpp:"), say_number(bad), say("\n"), ExitProcess(1);
	}
	return 0;
}

static void run_tests(void)
{
	find_runtime();
	if (GetCommandLineA()[length(GetCommandLineA()) - 1] == '!') throw_uncaught();
	rounds(0);
	HANDLE t[2] = {CreateThread(0, 0, rounds, (void *)1000, 0, 0), CreateThread(0, 0, rounds, (void *)2000, 0, 0)};
	rounds((void *)3000);
	CHECK(WaitForMultipleObjects(2, t, TRUE, INFINITE) == WAIT_OBJECT_0);
	say("C++ exceptions in the game's own runtime: pass\n");
	ExitProcess(42);
}

static int is_past_start(const char *dll, const char *name)
{
	static const char *const first[] = {"AllocConsole", "LoadLibraryA", "SetProcessAffinityMask", "CreateWaitableTimerA", "CreateFileA"};
	if ((dll[0] | 32) != 'k') return 1;
	for (int i = 0; i < 5; i++)
		if (search((BYTE *)name, (BYTE *)name + length(first[i]) + 1, first[i], length(first[i]) + 1)) return 1;
	return 0;
}

void start(void)
{
	static BYTE head[4096];
	DWORD n;
	HANDLE h = CreateFileA("game.exe", GENERIC_READ, FILE_SHARE_READ, 0, OPEN_EXISTING, 0, 0);
	CHECK(h != INVALID_HANDLE_VALUE && ReadFile(h, head, sizeof head, &n, 0));
	IMAGE_NT_HEADERS *pe = (IMAGE_NT_HEADERS *)(head + ((IMAGE_DOS_HEADER *)head)->e_lfanew);
	image_size = pe->OptionalHeader.SizeOfImage;
	base = VirtualAlloc((void *)pe->OptionalHeader.ImageBase, image_size, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
	CHECK((DWORD)base == pe->OptionalHeader.ImageBase);
	memcpy(base, head, sizeof head);
	IMAGE_SECTION_HEADER *s = IMAGE_FIRST_SECTION(pe);
	for (int i = 0; i < pe->FileHeader.NumberOfSections; i++, s++) {
		SetFilePointer(h, s->PointerToRawData, 0, FILE_BEGIN);
		CHECK(ReadFile(h, base + s->VirtualAddress, s->SizeOfRawData, &n, 0) && n == s->SizeOfRawData);
	}
	for (IMAGE_IMPORT_DESCRIPTOR *d = (void *)(base + pe->OptionalHeader.DataDirectory[1].VirtualAddress); d->Name; d++) {
		const char *dll = (char *)base + d->Name;
		HMODULE m = LoadLibraryA(dll);
		DWORD *names = (DWORD *)(base + (d->OriginalFirstThunk ? d->OriginalFirstThunk : d->FirstThunk)), *table = (DWORD *)(base + d->FirstThunk);
		for (; *names; names++, table++) {
			const char *name = (char *)base + *names + 2;
			*table = is_past_start(dll, name) ? (DWORD)run_tests : (DWORD)GetProcAddress(m, name);
			if (!*table) say(name), CHECK(0);
		}
	}
	((void (*)(void))(base + pe->OptionalHeader.AddressOfEntryPoint))();
	CHECK(0);
}
