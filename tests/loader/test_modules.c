#pragma GCC diagnostic ignored "-Wattributes"

#include "nx_modules.h"
#include "../../src/get/nx_update_start.h"
#include "engine_gamedata.h"

#include <windows.h>

void (*nx_ui_text_seen)(double left, double top, double wide, double tall);

void nx_update_start(const char *game, int self, nx_update_how how)
{
    nx_log("testupdate how=%d self=%d game=%d", how, self, game[0] != 0);
}

void nx_update_reached(int quiet) { nx_log(quiet ? "testupdate quiet" : "testupdate reached"); }
void nx_again_wait(void) {}

double nx_gamedata_ratio(const char *name) { return name[0] != 0; }

void nx_update_end(void) { nx_log("testupdate end"); }

static int flag(const nx_ctx *c, const wchar_t *name)
{
    wchar_t p[1100];
    if (!c->mods_dir || wcslen(c->mods_dir) + wcslen(name) >= 1100)
        return 0;
    wcscpy(p, c->mods_dir);
    wcscat(p, name);
    return GetFileAttributesW(p) != INVALID_FILE_ATTRIBUTES;
}

static int(__cdecl *o_open)(int, int);
static int __cdecl h_open(int a, int b)
{
    return o_open(a, b) + 1000;
}

static int(__stdcall *o_save)(int, int);
static int __stdcall h_save(int a, int b)
{
    return o_save(a, b) * 2;
}

typedef int(__thiscall *load_fn)(int *, int);
static load_fn o_load;
static int __thiscall h_load(int *self, int a)
{
    return o_load(self, a) + 5;
}

static int(__fastcall *o_menu)(int, int, int);
static int __fastcall h_menu(int a, int b, int c)
{
    int result = o_menu(a, b, c) + 100;
    nx_menu_presented();
    return result;
}

static void n_main_build(nx_regs *r)
{
    nx_stack(r)[1] += 1;
}

static nx_fn o_str28;
static uint32_t h_str28(uint32_t *size_out, void *str)
{
    return nx_str28_call(o_str28, size_out, str) + 1000;
}

static DWORD WINAPI worker(void *p)
{
    int *o = p;
    void *b;
    nx_read_lock();
    nx_read_lock();
    o[0] = nx_main_thread();
    o[1] = nx_hook_ok("save.path");
    nx_read_unlock();
    nx_read_unlock();
    b = nx_game_buffer("w", 1);
    o[2] = b != NULL;
    return 0;
}

static int mods_init(nx_ctx *c)
{
    wchar_t lock[1024];
    c->enabled_mods = flag(c, L"nxtest_enabled") ? 1 : 0;
    if (flag(c, L"nxtest_lock_fail") && wcslen(c->mods_dir) < 1000)
        CreateDirectoryW(wcscat(wcscpy(lock, c->mods_dir), L"startup.lock"), NULL);
    return flag(c, L"nxtest_mods_fail") ? -1 : 0;
}

static int menu_init(nx_ctx *c)
{
    return flag(c, L"nxtest_menu_fail") ? -1 : 0;
}

static int luau_init(nx_ctx *c)
{
    uint32_t a3[3] = {1, 2, 3}, a4[4] = {1, 2, 3, 4}, th[3], one[1] = {5};
    uint64_t r1 = 0, r2 = 0, r3 = 0, r4 = 0;
    int seven = 7, custom, bad, wo[3] = {-1, -1, -1};
    uint8_t s1[NX_GSTR_SIZE], s2[NX_GSTR_SIZE];
    char rd[64], rd2[64];
    long n1, n2, n3, n4;
    unsigned cap2;
    char *buf;
    HANDLE wt;
    th[0] = (uint32_t)(uintptr_t)&seven;
    th[1] = 2;
    th[2] = 3;
    nx_game_call("t.call_cdecl", a3, 3, &r1);
    nx_game_call("t.call_stdcall", a3, 3, &r2);
    nx_game_call("t.call_thiscall", th, 3, &r3);
    nx_game_call("t.call_fastcall", a4, 4, &r4);
    custom = nx_game_call("t.custom", one, 1, NULL);
    bad = nx_game_call("t.call_cdecl", a3, 2, NULL);
    nx_log("testcall cdecl=%u stdcall=%u thiscall=%u fastcall=%u custom=%d badcount=%d", (unsigned)r1,
           (unsigned)r2, (unsigned)r3, (unsigned)r4, custom, bad);
    buf = nx_game_buffer("abc", 3);
    nx_log("testbuf %s term=%d bad=%d%d", buf ? buf : "(null)", buf ? buf[3] == 0 : -1,
           nx_game_buffer(NULL, 5) == NULL, nx_game_buffer("x", 0x7FFFFFFFu) == NULL);
    nx_gstr_make(s1, "short", 5);
    n1 = nx_gstr_read(s1, rd, sizeof rd);
    nx_gstr_make(s2, "a path longer than fifteen", 26);
    n2 = nx_gstr_read(s2, rd2, sizeof rd2);
    n3 = nx_gstr_read(s2, rd, 10);
    cap2 = s2[24];
    nx_gstr_free(s2);
    n4 = nx_gstr_read(s2, rd, sizeof rd);
    nx_log("testgstr short=%ld long=%ld:%s cap=%u small=%ld freed=%ld", n1, n2, rd2, cap2, n3, n4);
    wt = CreateThread(NULL, 0, worker, wo, 0, NULL);
    if (wt) {
        WaitForSingleObject(wt, 10000);
        CloseHandle(wt);
    }
    nx_log("testthread main=%d worker=%d hook=%d alloc=%d", nx_main_thread(), wo[0], wo[1], wo[2]);
    nx_log("testaddr map.name=%08x ent.hp=%u missing=%u", (unsigned)nx_addr_of("map.name"),
           (unsigned)nx_addr_of("ent.hp"), (unsigned)nx_addr_of("t.unverified"));
    return flag(c, L"nxtest_luau_fail") ? -1 : 0;
}

static const nx_hook_bind vfs_binds[] = {
    {"fs.open_read", NX_CONV_CDECL, NULL, (nx_fn)h_open, (nx_fn *)&o_open},
    {"t.open_str28", NX_CONV_CUSTOM, NX_CUSTOM_STR28, (nx_fn)h_str28, &o_str28},
};
static const nx_hook_bind campaign_binds[] = {
    {"save.path", NX_CONV_STDCALL, NULL, (nx_fn)h_save, (nx_fn *)&o_save},
};
static const nx_hook_bind menu_binds[] = {
    {"menu.frame", NX_CONV_FASTCALL, NULL, (nx_fn)h_menu, (nx_fn *)&o_menu},
    {"menu.main_build", NX_CONV_NOTIFY, NULL, (nx_fn)n_main_build, NULL},
};
static const nx_hook_bind luau_binds[] = {
    {"map.load_begin", NX_CONV_THISCALL, NULL, (nx_fn)h_load, (nx_fn *)&o_load},
    {"t.unverified", NX_CONV_CDECL, NULL, (nx_fn)h_open, NULL},
    {"t.call_cdecl", NX_CONV_CDECL, NULL, (nx_fn)h_open, NULL},
    {"fs.open_read", NX_CONV_CDECL, NULL, (nx_fn)h_open, NULL},
    {"t.open_str28", NX_CONV_CUSTOM, "ecx=size_out", (nx_fn)h_str28, NULL},
};

const nx_module nx_mod_mods = {"mods", NULL, 0, mods_init, NULL, NULL};
const nx_module nx_mod_vfs = {"vfs", vfs_binds, 2, NULL, NULL, NULL};
const nx_module nx_mod_campaign = {"campaign", campaign_binds, 1, NULL, NULL, NULL};
const nx_module nx_mod_menu = {"menu", menu_binds, 2, menu_init, NULL, NULL};
const nx_module nx_mod_luau = {"luau", luau_binds, 5, luau_init, NULL, NULL};

const nx_module nx_mod_gamedata = {"gamedata", NULL, 0, NULL, NULL, NULL};
const nx_module nx_mod_filter = {"filter", NULL, 0, NULL, NULL, NULL};
const nx_module nx_mod_net = {"net", NULL, 0, NULL, NULL, NULL};
const nx_module nx_mod_online = {"online", NULL, 0, NULL, NULL, NULL};
