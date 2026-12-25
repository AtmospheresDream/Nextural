#include <windows.h>

int __cdecl steamStart(void)
{
#ifdef CRASHES
    ExitProcess(9);
#endif
    return NUMBER;
}

int __cdecl steamStop(void) { return NUMBER; }

int __cdecl steamAch(const char *name) { return name ? NUMBER : 0; }

int __cdecl steamDelAch(const char *name) { return name ? NUMBER : 0; }

int __cdecl steamResetAll(void) { return NUMBER; }
