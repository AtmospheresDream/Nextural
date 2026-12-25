#include "../../foehn/tests/check.h"
#include "../../src/get/nx_fetch.h"

BOOL WINAPI start(HINSTANCE self, DWORD why, void *more)
{
	(void)self, (void)more;
	if (why != DLL_PROCESS_ATTACH) return TRUE;
	nx_foehn_version_fn version = (nx_foehn_version_fn)(void *)GetProcAddress(GetModuleHandleA("kernel32.dll"), "FoehnVersion");
	uint16_t v[3];
	CHECK(version);
	version(v);
	for (int i = 0; i < 3; i++) say(i ? "." : "version "), say_number(v[i]);
	say("\n");
	return TRUE;
}
