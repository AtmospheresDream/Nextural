#include "../../foehn/tests/check.h"
#include "../../src/get/nx_fetch.h"

static void ask_for_another_start(void)
{
	typedef int(__stdcall *again_fn)(int now);
	again_fn again = (again_fn)(void *)GetProcAddress(GetModuleHandleA("kernel32.dll"), "FoehnAgain");
	CHECK(again);
	if (!again(0)) say("nobody starts it again\n");
	else if (!CreateDirectoryW(L"started", 0)) say("started again\n");
	else CHECK(again(1));
}

BOOL WINAPI start(HINSTANCE self, DWORD why, void *more)
{
	(void)self, (void)more;
	if (why != DLL_PROCESS_ATTACH) return TRUE;
	const char *word = GetCommandLineA();
	if (word[length(word) - 1] == 'a') return ask_for_another_start(), TRUE;
	nx_foehn_build_fn build = (nx_foehn_build_fn)(void *)GetProcAddress(GetModuleHandleA("kernel32.dll"), "FoehnBuild");
	uint16_t v[4];
	CHECK(build);
	if (!build(v)) return say("version none\n"), TRUE;
	for (int i = 0; i < 4; i++) say(i ? "." : "version "), say_number(v[i]);
	say("\n");
	return TRUE;
}
