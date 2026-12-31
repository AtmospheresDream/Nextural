#include "nx_update.h"

#ifdef _WIN32
#include <stdio.h>
#include <stdlib.h>
#include <wchar.h>
#include <windows.h>

enum { PATH_W = 1024, LINE_W = 4096, END_MS = 20000 };
#define AFTER "NEXTURAL_AFTER"
#define OF_WINDOWS(dll, name) ((__typeof__(&name))(void (*)(void))GetProcAddress(GetModuleHandleW(L##dll), #name))

typedef int(__stdcall *foehn_again_fn)(int now);

static FARPROC foehn(const char *name) { return GetProcAddress(GetModuleHandleW(L"kernel32.dll"), name); }

static int foehn_again(int now)
{
    foehn_again_fn again = (foehn_again_fn)(void (*)(void))foehn("FoehnAgain");
    return again && again(now);
}

static int start_another(void)
{
    wchar_t exe[PATH_W], line[LINE_W];
    char own[16];
    STARTUPINFOW how = {.cb = sizeof how};
    PROCESS_INFORMATION it;
    __typeof__(&CreateProcessW) create = OF_WINDOWS("kernel32.dll", CreateProcessW);
    __typeof__(&AllowSetForegroundWindow) allow = OF_WINDOWS("user32.dll", AllowSetForegroundWindow);
    DWORD n = GetModuleFileNameW(NULL, exe, PATH_W);
    int done;
    if (!create || !n || n >= PATH_W || wcslen(GetCommandLineW()) >= LINE_W)
        return 0;
    wcscpy(line, GetCommandLineW());
    snprintf(own, sizeof own, "%lu", GetCurrentProcessId());
    SetEnvironmentVariableA(AFTER, own);
    done = create(exe, line, NULL, NULL, FALSE, 0, NULL, NULL, &how, &it);
    SetEnvironmentVariableA(AFTER, NULL);
    if (done) {
        if (allow)
            allow(it.dwProcessId);
        CloseHandle(it.hThread);
        CloseHandle(it.hProcess);
    }
    return done;
}

int nx_again_can(void) { return !foehn("FoehnFetchStart") || foehn_again(0); }

int nx_again(void)
{
    HWND window = WindowFromDC(wglGetCurrentDC());
    if (!window || !(foehn("FoehnFetchStart") ? foehn_again(1) : start_another()))
        return 0;
    PostMessageW(window, WM_CLOSE, 0, 0);
    return 1;
}

int nx_again_box(const char *text)
{
    return MessageBoxA(NULL, text, "Nextural", MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND | MB_TOPMOST) == IDYES;
}

static int after;

int nx_again_returning(void)
{
    wchar_t mode[16];
    if (foehn("FoehnAgain"))
        return GetEnvironmentVariableW(L"FOEHN_AFTER", mode, 16) == 1 ||
               (GetEnvironmentVariableW(L"FOEHN_AGAIN", mode, 16) == 2 && !wcscmp(mode, L"on"));
    return after;
}

void nx_again_wait(void)
{
    wchar_t old[16];
    __typeof__(&OpenProcess) open = OF_WINDOWS("kernel32.dll", OpenProcess);
    DWORD n = GetEnvironmentVariableW(L"" AFTER, old, 16);
    HANDLE it;
    if (!open || !n || n >= 16)
        return;
    SetEnvironmentVariableA(AFTER, NULL);
    after = 1;
    it = open(SYNCHRONIZE, FALSE, wcstoul(old, NULL, 10));
    if (!it)
        return;
    WaitForSingleObject(it, END_MS);
    CloseHandle(it);
}
#endif
