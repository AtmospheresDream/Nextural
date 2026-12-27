#include <winsock2.h>
#include <windows.h>
#include <winhttp.h>
#include <winternl.h>

enum { NEWER_LOAD_FLAGS = 0x1F00, NEWER_TIMER_FLAGS = 2, LAST_FILE_CLASS = 13, NO_INHERIT_SOCKET = 0x80, UP_TO_TLS_1 = 0xA8 };

static int refuse(DWORD why)
{
    SetLastError(why);
    return 0;
}

HANDLE WINAPI vista_FindFirstFileExW(LPCWSTR path, FINDEX_INFO_LEVELS level, LPVOID out, FINDEX_SEARCH_OPS op, LPVOID filter, DWORD flags)
{
    if (level != FindExInfoStandard || flags & ~(DWORD)FIND_FIRST_EX_CASE_SENSITIVE) {
        refuse(ERROR_INVALID_PARAMETER);
        return INVALID_HANDLE_VALUE;
    }
    return FindFirstFileExW(path, level, out, op, filter, flags);
}

HMODULE WINAPI vista_LoadLibraryExW(LPCWSTR path, HANDLE file, DWORD flags)
{
    if (flags & NEWER_LOAD_FLAGS) {
        refuse(ERROR_INVALID_PARAMETER);
        return NULL;
    }
    return LoadLibraryExW(path, file, flags);
}

BOOL WINAPI vista_SetFileInformationByHandle(HANDLE file, FILE_INFO_BY_HANDLE_CLASS kind, LPVOID data, DWORD size)
{
    return (int)kind > LAST_FILE_CLASS ? refuse(ERROR_INVALID_PARAMETER) : SetFileInformationByHandle(file, kind, data, size);
}

BOOL WINAPI vista_GetFileInformationByHandleEx(HANDLE file, FILE_INFO_BY_HANDLE_CLASS kind, LPVOID out, DWORD size)
{
    return (int)kind > LAST_FILE_CLASS ? refuse(ERROR_INVALID_PARAMETER) : GetFileInformationByHandleEx(file, kind, out, size);
}

static NTSTATUS check_name(const OBJECT_ATTRIBUTES *what)
{
    return what->ObjectName && what->ObjectName->Length ? 0 : (NTSTATUS)0xC0000033;
}

NTSTATUS NTAPI NtCreateNamedPipeFile(HANDLE *, ULONG, OBJECT_ATTRIBUTES *, IO_STATUS_BLOCK *, ULONG, ULONG, ULONG, ULONG, ULONG, ULONG,
                                     ULONG, ULONG, ULONG, LARGE_INTEGER *);

NTSTATUS NTAPI vista_NtCreateNamedPipeFile(HANDLE *out, ULONG access, OBJECT_ATTRIBUTES *what, IO_STATUS_BLOCK *told, ULONG share,
                                           ULONG how, ULONG options, ULONG type, ULONG mode, ULONG waits, ULONG most, ULONG in,
                                           ULONG back, LARGE_INTEGER *time)
{
    NTSTATUS wrong = check_name(what);
    return wrong ? wrong : NtCreateNamedPipeFile(out, access, what, told, share, how, options, type, mode, waits, most, in, back, time);
}

NTSTATUS NTAPI vista_NtOpenFile(HANDLE *out, ACCESS_MASK access, OBJECT_ATTRIBUTES *what, IO_STATUS_BLOCK *told, ULONG share, ULONG options)
{
    NTSTATUS wrong = what->RootDirectory && GetFileType(what->RootDirectory) == FILE_TYPE_PIPE ? check_name(what) : 0;
    return wrong ? wrong : NtOpenFile(out, access, what, told, share, options);
}

HANDLE WINAPI vista_CreateWaitableTimerExW(LPSECURITY_ATTRIBUTES security, LPCWSTR name, DWORD flags, DWORD access)
{
    if (flags & NEWER_TIMER_FLAGS) {
        refuse(ERROR_INVALID_PARAMETER);
        return NULL;
    }
    return CreateWaitableTimerExW(security, name, flags, access);
}

BOOL WINAPI vista_AssignProcessToJobObject(HANDLE job, HANDLE process)
{
    BOOL inside = FALSE;
    if (!IsProcessInJob(process, NULL, &inside) || inside)
        return refuse(ERROR_ACCESS_DENIED);
    return AssignProcessToJobObject(job, process);
}

BOOL WINAPI vista_WinHttpSetOption(HINTERNET handle, DWORD option, LPVOID value, DWORD size)
{
    if (option == WINHTTP_OPTION_SECURE_PROTOCOLS && *(DWORD *)value & ~(DWORD)UP_TO_TLS_1)
        return refuse(ERROR_INVALID_PARAMETER);
    return WinHttpSetOption(handle, option, value, size);
}

SOCKET WINAPI vista_WSASocketW(int family, int type, int protocol, LPWSAPROTOCOL_INFOW info, GROUP group, DWORD flags)
{
    if (flags & NO_INHERIT_SOCKET) {
        WSASetLastError(WSAEINVAL);
        return INVALID_SOCKET;
    }
    return WSASocketW(family, type, protocol, info, group, flags);
}

FARPROC WINAPI vista_GetProcAddress(HMODULE module, LPCSTR name)
{
    static const char *const later[] = {"SetThreadDescription", "GetSystemTimePreciseAsFileTime", "SetDefaultDllDirectories", "AddDllDirectory",
                                        "WaitOnAddress",        "CreateFile2",                    "GetTempPath2W",            "SetProcessDpiAwarenessContext",
                                        "SetProcessDpiAwareness", "GetDpiForWindow",
#include "later.inc"
    };
    if (HIWORD(name)) {
        for (size_t i = 0; i < sizeof later / sizeof *later; ++i)
            if (!lstrcmpA(name, later[i]))
                return (FARPROC)(INT_PTR)refuse(ERROR_PROC_NOT_FOUND);
        if (!lstrcmpA(name, "WinHttpSetOption"))
            return (FARPROC)(void (*)(void))vista_WinHttpSetOption;
        if (!lstrcmpA(name, "FindFirstFileExW"))
            return (FARPROC)(void (*)(void))vista_FindFirstFileExW;
        if (!lstrcmpA(name, "NtCreateNamedPipeFile"))
            return (FARPROC)(void (*)(void))vista_NtCreateNamedPipeFile;
        if (!lstrcmpA(name, "NtOpenFile"))
            return (FARPROC)(void (*)(void))vista_NtOpenFile;
    }
    return GetProcAddress(module, name);
}
