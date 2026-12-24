#include "check.h"

void start(void)
{
	const char *name = GetCommandLineA();
	int quotes = 0;
	while (quotes < 2 && *name) quotes += *name++ == '"';
	while (*name == ' ') name++;
	say("loading "), say(name), say("\n");
	HMODULE m = LoadLibraryA(name);
	if (!m) ExitProcess(GetLastError());
	static const char *const names[] = {"attach_count", "forwarded", "absent", "", (char *)1, (char *)77, (char *)60000};
	for (int i = 0; i < 7; i++) GetProcAddress(m, names[i]);
	ExitProcess(42);
}
