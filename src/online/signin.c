#include "nx_callback.h"
#include "../get/nx_http.h"
#include "../net/nx_net.h"

#include <objbase.h>
#include <shellapi.h>
#include <stdlib.h>

static struct {
    int(__stdcall *start)(void);
    int(__stdcall *look)(char *text);
    void(__stdcall *stop)(void);
} foehn;

typedef struct visit {
    LONG left, stop, state;
    nx_callback door;
    char address[NX_SIGN_TEXT];
} visit;

static visit *now_open;

static int in_foehn(void)
{
    HMODULE m = GetModuleHandleW(L"kernel32.dll");
    foehn.start = (__typeof__(foehn.start))(void (*)(void))GetProcAddress(m, "FoehnSignStart");
    foehn.look = (__typeof__(foehn.look))(void (*)(void))GetProcAddress(m, "FoehnSignLook");
    foehn.stop = (__typeof__(foehn.stop))(void (*)(void))GetProcAddress(m, "FoehnSignStop");
    return foehn.start && foehn.look && foehn.stop;
}

static void drop(visit *v)
{
    if (InterlockedExchange(&v->left, 1))
        free(v);
}

static void open_browser(const char *address)
{
    wchar_t wide[NX_SIGN_TEXT];
    HMODULE ole = LoadLibraryW(L"ole32.dll"), shell = LoadLibraryW(L"shell32.dll");
    __typeof__(&CoInitializeEx) begin = ole ? (__typeof__(&CoInitializeEx))(void (*)(void))GetProcAddress(ole, "CoInitializeEx") : NULL;
    __typeof__(&ShellExecuteW) open = shell ? (__typeof__(&ShellExecuteW))(void (*)(void))GetProcAddress(shell, "ShellExecuteW") : NULL;
    if (begin)
        begin(NULL, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    if (open && MultiByteToWideChar(CP_ACP, 0, address, -1, wide, NX_SIGN_TEXT))
        open(NULL, L"open", wide, NULL, NULL, SW_SHOWNORMAL);
}

static __attribute__((force_align_arg_pointer)) DWORD WINAPI wait_for_code(LPVOID arg)
{
    visit *v = arg;
    LONG state = NX_SIGN_WAITING;
    open_browser(v->address);
    while (state == NX_SIGN_WAITING && !InterlockedCompareExchange(&v->stop, 0, 0)) {
        const nx_socket s = v->door.guest == NX_NO_SOCKET ? v->door.door : v->door.guest;
        struct timeval most = {0, 100000};
        fd_set ready;
        FD_ZERO(&ready);
        FD_SET(s, &ready);
        select(0, &ready, NULL, NULL, &most);
        const uint32_t now = (uint32_t)GetTickCount64();
        if (nx_callback_step(&v->door, now))
            state = NX_SIGN_CODE;
        else if (now - v->door.opened >= NX_CALLBACK_MS)
            state = NX_SIGN_LATE;
    }
    nx_callback_close(&v->door);
    WSACleanup();
    InterlockedExchange(&v->state, state);
    drop(v);
    return 0;
}

int nx_sign_start(void)
{
    uint8_t chance[NX_CALLBACK_STATE / 2];
    WSADATA w;
    if (in_foehn())
        return foehn.start();
    if (nx_http_is_too_old())
        return -1;
    nx_sign_stop();
    visit *v = calloc(1, sizeof *v);
    if (!v || nx_net_random(chance, sizeof chance) || WSAStartup(MAKEWORD(2, 2), &w)) {
        free(v);
        return 0;
    }
    if (nx_callback_open(&v->door, chance, (uint32_t)GetTickCount64())) {
        nx_callback_address(&v->door, v->address);
        v->state = NX_SIGN_WAITING;
        HANDLE thread = CreateThread(NULL, 0, wait_for_code, v, 0, NULL);
        if (thread) {
            CloseHandle(thread);
            now_open = v;
            return 1;
        }
        nx_callback_close(&v->door);
    }
    WSACleanup();
    free(v);
    return 0;
}

int nx_sign_look(char text[NX_SIGN_TEXT])
{
    if (foehn.look)
        return foehn.look(text);
    if (!now_open)
        return NX_SIGN_FAILED;
    const int state = (int)InterlockedCompareExchange(&now_open->state, 0, 0);
    strcpy(text, state == NX_SIGN_CODE ? now_open->door.code : now_open->address);
    if (state != NX_SIGN_WAITING)
        nx_sign_stop();
    return state;
}

void nx_sign_stop(void)
{
    if (foehn.stop) {
        foehn.stop();
    } else if (now_open) {
        InterlockedExchange(&now_open->stop, 1);
        drop(now_open);
        now_open = NULL;
    }
}
