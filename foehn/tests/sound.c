__declspec(dllimport) int alGetError(void);
__declspec(dllimport) void __stdcall ExitProcess(unsigned code);

void start(void)
{
	int (*volatile fn)(void) = alGetError;
	ExitProcess(fn ? 42 : 1);
}
