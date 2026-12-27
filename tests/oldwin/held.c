#include <windows.h>

int main(void)
{
    STARTUPINFOW start = {.cb = sizeof start};
    PROCESS_INFORMATION child;
    DWORD code = 99;
    wchar_t *at = GetCommandLineW();
    HANDLE job = CreateJobObjectW(NULL, NULL);
    BOOL quoted = *at == L'"';
    at += quoted;
    while (*at && *at != (quoted ? L'"' : L' '))
        ++at;
    at += quoted && *at;
    while (*at == L' ')
        ++at;
    if (!AssignProcessToJobObject(job, GetCurrentProcess()) || !CreateProcessW(NULL, at, NULL, NULL, TRUE, 0, NULL, NULL, &start, &child))
        return 98;
    WaitForSingleObject(child.hProcess, INFINITE);
    GetExitCodeProcess(child.hProcess, &code);
    return (int)code;
}
