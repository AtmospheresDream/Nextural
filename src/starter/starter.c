#include "nx_sha256.h"

#include <stdio.h>
#include <string.h>
#include <windows.h>

#define PATH_W 1024
#define NAME_LEN 32
#define SUM_LEN 64
#define TRIED_OK 3

typedef void (*fn)(void);
typedef int(__cdecl *fn0)(void);
typedef int(__cdecl *fn1)(const char *);

enum { START, STOP, ACH, DELACH, RESET, COUNT };

typedef struct entry {
    char name[NAME_LEN + 1], value[SUM_LEN + 1];
} entry;

__attribute__((used)) static const char known_by[1 << 20] = "nextural start-up";
static fn g_fn[COUNT];
static char g_why[1024];

static int path_of(wchar_t *out, const char *file)
{
    wchar_t *s;
    DWORD n = GetModuleFileNameW(NULL, out, PATH_W);
    if (!n || n >= PATH_W || !(s = wcsrchr(out, L'\\')) ||
        (size_t)(++s - out) + strlen(file) >= PATH_W)
        return 0;
    while ((*s++ = (wchar_t)*file++))
        ;
    return 1;
}

static HANDLE open_file(const wchar_t *path)
{
    return CreateFileW(path, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING,
                       FILE_ATTRIBUTE_NORMAL, NULL);
}

static void read_text(const char *file, char *out, DWORD cap)
{
    wchar_t path[PATH_W];
    DWORD n = 0, got;
    HANDLE h = path_of(path, file) ? open_file(path) : INVALID_HANDLE_VALUE;
    if (h != INVALID_HANDLE_VALUE) {
        while (n < cap - 1 && ReadFile(h, out + n, cap - 1 - n, &got, NULL) && got)
            n += got;
        CloseHandle(h);
    }
    out[n] = 0;
}

static int write_text(const char *file, const char *text)
{
    wchar_t path[PATH_W];
    DWORD n = (DWORD)strlen(text), put;
    HANDLE h;
    int ok;
    if (!path_of(path, file))
        return 0;
    h = CreateFileW(path, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (h == INVALID_HANDLE_VALUE)
        return 0;
    ok = WriteFile(h, text, n, &put, NULL) && put == n && FlushFileBuffers(h);
    CloseHandle(h);
    return ok;
}

static const char *read_entry(const char *at, entry *out)
{
    static const char of_names[] =
        "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz.-";
    size_t name = strspn(at, of_names), value;
    if (!name || name > NAME_LEN || *at == '.' || *at == '-' || at[name] != ' ')
        return NULL;
    memcpy(out->name, at, name);
    out->name[name] = 0;
    at += name + 1;
    value = strcspn(at, "\n");
    if (value > SUM_LEN)
        return NULL;
    memcpy(out->value, at, value);
    out->value[value] = 0;
    at += value;
    return *at == '\n' ? at + 1 : NULL;
}

static void why(const char *name, const char *text)
{
    size_t n = strlen(g_why);
    snprintf(g_why + n, sizeof g_why - n, "%s: %s\n", name, text);
}

static HANDLE open_checked(const wchar_t *path, const char *sum)
{
    static uint8_t buf[65536];
    uint8_t hash[NX_SHA256_LEN];
    char hex[SUM_LEN + 1];
    nx_sha256_ctx c;
    DWORD got;
    HANDLE h = open_file(path);
    if (h == INVALID_HANDLE_VALUE)
        return h;
    nx_sha256_init(&c);
    while (ReadFile(h, buf, sizeof buf, &got, NULL)) {
        if (got) {
            nx_sha256_update(&c, buf, got);
            continue;
        }
        nx_sha256_final(&c, hash);
        nx_sha256_hex(hash, hex);
        if (!strcmp(hex, sum))
            return h;
        break;
    }
    CloseHandle(h);
    return INVALID_HANDLE_VALUE;
}

static int load(const wchar_t *path, int all)
{
    static const char *const names[COUNT] = {"steamStart", "steamStop", "steamAch", "steamDelAch",
                                             "steamResetAll"};
    HMODULE dll = LoadLibraryExW(path, NULL, LOAD_WITH_ALTERED_SEARCH_PATH);
    int i, found = 0;
    if (!dll)
        return 0;
    for (i = 0; i < COUNT; ++i) {
        g_fn[i] = (fn)GetProcAddress(dll, names[i]);
        found += g_fn[i] != NULL;
    }
    if (found == COUNT || !all)
        return 1;
    memset(g_fn, 0, sizeof g_fn);
    FreeLibrary(dll);
    return 0;
}

static int count_try(const char *name, int tried)
{
    char text[NAME_LEN + 8];
    if (tried >= 2)
        return 1;
    snprintf(text, sizeof text, "%.*s %d\n", NAME_LEN, name, tried + 1);
    return write_text("nextural\\tries.txt", text);
}

static int start_entry(const entry *e, int first, int last, int tried)
{
    char file[NAME_LEN + 32];
    wchar_t path[PATH_W];
    HANDLE h;
    int ok;
    if (first && !last && tried == 2) {
        why(e->name, "did not reach the main menu twice");
        return 0;
    }
    snprintf(file, sizeof file, "nextural\\%.*s\\nextural.dll", NAME_LEN, e->name);
    h = path_of(path, file) ? open_checked(path, e->value) : INVALID_HANDLE_VALUE;
    if (h == INVALID_HANDLE_VALUE) {
        why(e->name, "nextural.dll is missing, cannot be read or is another file");
        return 0;
    }
    ok = !first || count_try(e->name, tried) || last;
    if (!ok)
        why(e->name, "nextural/tries.txt cannot be written");
    else if (!(ok = load(path, 1)))
        why(e->name, "nextural.dll does not load");
    CloseHandle(h);
    return ok;
}

static int read_tries(const char *name)
{
    char text[64];
    entry e;
    read_text("nextural\\tries.txt", text, sizeof text);
    if (!read_entry(text, &e) || strcmp(e.name, name))
        return 0;
    if (!strcmp(e.value, "ok"))
        return TRIED_OK;
    return !strcmp(e.value, "1") ? 1 : !strcmp(e.value, "2") ? 2 : 0;
}

static void choose(void)
{
    char text[512];
    wchar_t path[PATH_W];
    entry e[2];
    const char *at = text;
    int i, n = 0, tried;
    read_text("nextural\\current.txt", text, sizeof text);
    while (n < 2 && *at && (at = read_entry(at, &e[n])) &&
           strspn(e[n].value, "0123456789abcdef") == SUM_LEN)
        ++n;
    if (!n)
        why("nextural/current.txt", "names no version");
    tried = n ? read_tries(e[0].name) : 0;
    for (i = 0; i < n; ++i)
        if (start_entry(&e[i], i == 0, i == n - 1, tried))
            break;
    if (n && !i)
        return;
    if (i < n) {
        why(e[i].name, "runs instead");
    } else {
        why("wsteam_orig.dll", "trying to start the game without Nextural");
        if (!path_of(path, "wsteam_orig.dll") || !load(path, 0))
            why("wsteam_orig.dll", "does not load");
    }
    write_text("nextural\\starter.log", g_why);
}

static fn chosen(int i)
{
    static int done;
    if (!done) {
        done = 1;
        choose();
    }
    return g_fn[i];
}

static int call0(int i)
{
    fn f = chosen(i);
    return f ? ((fn0)f)() : 0;
}

static int call1(int i, const char *name)
{
    fn f = chosen(i);
    return f ? ((fn1)f)(name) : 0;
}

int __cdecl steamStart(void) { return call0(START); }

int __cdecl steamStop(void) { return call0(STOP); }

int __cdecl steamAch(const char *name) { return call1(ACH, name); }

int __cdecl steamDelAch(const char *name) { return call1(DELACH, name); }

int __cdecl steamResetAll(void) { return call0(RESET); }
