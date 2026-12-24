#include <stdio.h>
#include <string.h>
#include <windows.h>

static void rec(const char *tag, const char *arg)
{
    char buf[200];
    DWORD w;
    int n = snprintf(buf, sizeof buf, "%s%s%s\n", tag, arg ? ":" : "", arg ? arg : "");
    HANDLE h = CreateFileA("fake_orig.log", FILE_APPEND_DATA, FILE_SHARE_READ, NULL, OPEN_ALWAYS,
                           FILE_ATTRIBUTE_NORMAL, NULL);
    if (h == INVALID_HANDLE_VALUE || n < 0)
        return;
    WriteFile(h, buf, (DWORD)strlen(buf), &w, NULL);
    CloseHandle(h);
}

int __cdecl steamStart(void)
{
    rec("start", NULL);
    return 11;
}

int __cdecl steamStop(void)
{
    rec("stop", NULL);
    return 12;
}

int __cdecl steamAch(const char *name)
{
    rec("ach", name);
    return 13;
}

int __cdecl steamDelAch(const char *name)
{
    rec("del", name);
    return 14;
}

int __cdecl steamResetAll(void)
{
    rec("reset", NULL);
    return 15;
}
