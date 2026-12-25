#include "nx_loader.h"

#include <windows.h>

#define PATH_W 1024

typedef int (*fn0)(void);
typedef int (*fn1)(const char *);

static HMODULE g_orig;
static int g_orig_tried;
static nx_fn g_fn[NX_EXP_COUNT];
static const char *const g_names[NX_EXP_COUNT] = {"steamStart", "steamStop", "steamAch",
                                                  "steamDelAch", "steamResetAll"};
__attribute__((used)) static const char stamp[] = "nextural version " NX_VERSION;

static void orig_load(void)
{
    wchar_t path[PATH_W], *s;
    DWORD n;
    int i;
    if (g_orig_tried)
        return;
    g_orig_tried = 1;
    n = GetModuleFileNameW(NULL, path, PATH_W);
    if (n == 0 || n >= PATH_W - 20 || !(s = wcsrchr(path, L'\\'))) {
        nx_log("error: cannot build the wsteam_orig.dll path; Steam exports return 0");
        return;
    }
    wcscpy(s + 1, L"wsteam_orig.dll");
    g_orig = LoadLibraryExW(path, NULL, LOAD_WITH_ALTERED_SEARCH_PATH);
    if (!g_orig) {
        nx_log("wsteam_orig.dll not loaded (%lu); Steam exports return 0", GetLastError());
        return;
    }
    for (i = 0; i < NX_EXP_COUNT; i++) {
        g_fn[i] = (nx_fn)GetProcAddress(g_orig, g_names[i]);
        if (!g_fn[i])
            nx_log("wsteam_orig.dll has no %s; it returns 0", g_names[i]);
    }
    nx_log("wsteam_orig.dll loaded");
}

static int fwd0(nx_export e)
{
    if (nx_test_running())
        return 0;
    orig_load();
    return g_fn[e] ? ((fn0)g_fn[e])() : 0;
}

static int fwd1(nx_export e, const char *name)
{
    if (nx_test_running())
        return 0;
    orig_load();
    return g_fn[e] ? ((fn1)g_fn[e])(name) : 0;
}

static int blocked(nx_export e, const char *name)
{
    char s[NX_ACH_NAME_MAX + 1];
    if (nx_proxy_forwards(e, nx_tainted()))
        return 0;
    if (e == NX_EXP_RESET) {
        nx_log("blocked %s", g_names[e]);
    } else {
        nx_sanitize_name(name, s);
        nx_log("blocked %s %s", g_names[e], s);
    }
    return 1;
}

int __cdecl steamStart(void)
{
    nx_startup();
    return fwd0(NX_EXP_START);
}

int __cdecl steamStop(void)
{
    nx_shutdown();
    return fwd0(NX_EXP_STOP);
}

int __cdecl steamAch(const char *name)
{
    return blocked(NX_EXP_ACH, name) ? 0 : fwd1(NX_EXP_ACH, name);
}

int __cdecl steamDelAch(const char *name)
{
    return blocked(NX_EXP_DELACH, name) ? 0 : fwd1(NX_EXP_DELACH, name);
}

int __cdecl steamResetAll(void)
{
    return blocked(NX_EXP_RESET, NULL) ? 0 : fwd0(NX_EXP_RESET);
}

BOOL WINAPI DllMain(HINSTANCE h, DWORD reason, LPVOID reserved)
{
    (void)reserved;
    if (reason == DLL_PROCESS_ATTACH)
        DisableThreadLibraryCalls(h);
    return TRUE;
}
