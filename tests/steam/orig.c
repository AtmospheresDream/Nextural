#include <windows.h>

__declspec(dllimport) int __cdecl SteamAPI_Init(void);

int __cdecl steamStart(void) { return SteamAPI_Init() & 0xff; }
int __cdecl steamStop(void) { return 0; }
int __cdecl steamAch(const char *name) { return name != NULL; }
int __cdecl steamDelAch(const char *name) { return name != NULL; }
int __cdecl steamResetAll(void) { return 0; }
