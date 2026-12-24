#include <windows.h>

typedef void (*fn)(void);
typedef int(__cdecl *fn0)(void);
typedef int(__cdecl *fn1)(const char *);

static void say(const char *text)
{
    DWORD n = 0, written;
    while (text[n])
        ++n;
    WriteFile(GetStdHandle(STD_OUTPUT_HANDLE), text, n, &written, NULL);
}

static void fail(const char *what)
{
    say(what);
    ExitProcess(1);
}

void start(void)
{
    static const struct {
        const char *name, *arg;
    } calls[] = {{"steamStart", NULL},
                 {"steamAch", "ACH_ACCEPT"},
                 {"steamDelAch", "DEL_ACCEPT"},
                 {"steamResetAll", NULL},
                 {"steamStop", NULL}};
    HMODULE dll = LoadLibraryA("wsteam.dll");
    if (!dll)
        fail("wsteam.dll not loaded\n");
    for (size_t i = 0; i < sizeof calls / sizeof calls[0]; ++i) {
        fn f = (fn)GetProcAddress(dll, calls[i].name);
        if (!f)
            fail("missing export\n");
        unsigned value = (unsigned)(calls[i].arg ? ((fn1)f)(calls[i].arg) : ((fn0)f)());
        char digits[12] = {0};
        size_t at = sizeof digits - 2;
        digits[at] = '\n';
        do
            digits[--at] = (char)('0' + value % 10);
        while (value /= 10);
        say(calls[i].name);
        say(" ");
        say(digits + at);
    }
    ExitProcess(0);
}
