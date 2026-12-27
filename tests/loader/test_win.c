#pragma GCC diagnostic ignored "-Wattributes"

#include "nx_loader.h"
#include "nx_sha256.h"
#include "victims.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>

static int fails, checks;

#define CHECK(c)                                                                  \
    do {                                                                          \
        checks++;                                                                 \
        if (!(c)) {                                                               \
            fails++;                                                              \
            printf("FAIL %s:%d: %s\n", __FILE__, __LINE__, #c);                   \
        }                                                                         \
    } while (0)

#define VF(type, off) ((type)(uintptr_t)(NX_VICTIM_BASE + (off)))

typedef int(__cdecl *f_cd0)(void);
typedef int(__cdecl *f_cd1)(int);
typedef int(__cdecl *f_cd2)(int, int);
typedef int(__stdcall *f_sd1)(int);
typedef int(__stdcall *f_sd2)(int, int);
typedef int(__thiscall *f_th)(int *, int);
typedef int(__fastcall *f_fc3)(int, int, int);
typedef int(__cdecl *e0)(void);
typedef int(__cdecl *e1)(const char *);

static char g_dir[MAX_PATH], g_exe[MAX_PATH];

static int map_victims(void)
{
    DWORD old;
    uint8_t *v = VirtualAlloc((void *)(uintptr_t)NX_VICTIM_BASE, 0x1000, MEM_RESERVE | MEM_COMMIT,
                              PAGE_READWRITE);
    if (v != (uint8_t *)(uintptr_t)NX_VICTIM_BASE)
        return -1;
    memset(v, 0xCC, 0x1000);
    memcpy(v, nx_victims, NX_VICTIM_SIZE);
    if (!VirtualProtect(v, 0x1000, PAGE_EXECUTE_READ, &old))
        return -1;
    FlushInstructionCache(GetCurrentProcess(), v, 0x1000);
    return 0;
}

static void poke(uint32_t off, uint8_t b)
{
    DWORD old, tmp;
    uint8_t *p = VF(uint8_t *, off);
    VirtualProtect(p, 1, PAGE_EXECUTE_READWRITE, &old);
    *p = b;
    VirtualProtect(p, 1, old, &tmp);
}

static f_cd2 t_add;
static f_sd2 t_sub;
static f_th t_this;
static f_fc3 t_fast;
static uint32_t seen[4];

static int __cdecl h_add(int a, int b)
{
    return t_add(a, b) * 10;
}

static int __stdcall h_sub(int a, int b)
{
    return t_sub(a, b) + 1;
}

static int __thiscall h_this(int *s, int a)
{
    return t_this(s, a) + 1;
}

static int __fastcall h_fast(int a, int b, int c)
{
    return t_fast(a, b, c) * 3;
}

static void n_seen(nx_regs *r)
{
    seen[0] = r->ecx;
    seen[1] = r->edx;
    seen[2] = nx_stack(r)[1];
    seen[3] = r->eflags & 0x400;
}

static void n_bump(nx_regs *r)
{
    nx_stack(r)[1] += 1;
}

static nx_fn t_str28;
static uint32_t inner_left;

static uint32_t h_str28_fwd(uint32_t *size_out, void *str)
{
    uint64_t r = nx_call_str28_raw(t_str28, size_out, str);
    inner_left = (uint32_t)(r >> 32);
    return (uint32_t)r + 1000;
}

static uint32_t h_str28_serve(uint32_t *size_out, void *str)
{
    *size_out = 77;
    return ((const uint8_t *)str)[4];
}

static void make_str(uint8_t s[NX_GSTR_SIZE])
{
    memset(s, 0, NX_GSTR_SIZE);
    memcpy(s + 4, "data/a.txt", 10);
    s[20] = 10;
    s[24] = 15;
}

static void str28_tests(void)
{
    uint8_t s[NX_GSTR_SIZE];
    uint32_t sz = 0;
    uint64_t r;
    nx_detour x;
    nx_fn ct;
    int i, ok = 1;
    make_str(s);
    r = nx_call_str28_raw(VF(nx_fn, 0x210), &sz, s);
    CHECK((uint32_t)r == 42 && (r >> 32) == 0 && sz == 10);
    CHECK(nx_thunk_custom("ecx=size_out", (nx_fn)h_str28_fwd) == NULL);
    CHECK(nx_thunk_custom(NX_CUSTOM_STR28, NULL) == NULL);
    ct = nx_thunk_custom(NX_CUSTOM_STR28, (nx_fn)h_str28_fwd);
    CHECK(ct && nx_detour_install(&x, VF(void *, 0x210), 6, ct, NULL, &t_str28) == 0);
    for (i = 0; i < 1000; i++) {
        sz = 0;
        inner_left = 99;
        r = nx_call_str28_raw(VF(nx_fn, 0x210), &sz, s);
        if ((uint32_t)r != 1042 || (r >> 32) != 0 || sz != 10 || inner_left != 0)
            ok = 0;
    }
    CHECK(ok);
    CHECK(nx_detour_remove(&x) == 0);
    ct = nx_thunk_custom(NX_CUSTOM_STR28, (nx_fn)h_str28_serve);
    CHECK(ct && nx_detour_install(&x, VF(void *, 0x210), 6, ct, NULL, NULL) == 0);
    sz = 0;
    r = nx_call_str28_raw(VF(nx_fn, 0x210), &sz, s);
    CHECK((uint32_t)r == 0x64 && (r >> 32) == 0 && sz == 77);
    CHECK(nx_detour_remove(&x) == 0);
    r = nx_call_str28_raw(VF(nx_fn, 0x210), &sz, s);
    CHECK((uint32_t)r == 42 && (r >> 32) == 0 && sz == 10);
}

static void engine_tests(void)
{
    static uint8_t data_page[64];
    nx_detour d[4], x;
    uint8_t h[32], want[32];
    int seven = 7, ten = 10, i, sum;
    uint32_t a3[3] = {1, 2, 3}, a4[4] = {1, 2, 3, 4}, th[3];
    nx_fn noop;

    nx_sha256(nx_victims, NX_VICTIM_SIZE, want);
    CHECK(nx_mem_hash(NX_VICTIM_BASE, NX_VICTIM_SIZE, h) == 0 && memcmp(h, want, 32) == 0);
    CHECK(nx_mem_hash(NX_VICTIM_BASE + 0x1000, 16, h) != 0);
    CHECK(nx_mem_hash(0, 16, h) != 0);
    CHECK(nx_mem_hash(0xFFFFFFF0u, 32, h) != 0);
    CHECK(nx_mem_hash(NX_VICTIM_BASE, 0, h) != 0);

    th[0] = (uint32_t)(uintptr_t)&seven;
    th[1] = 2;
    th[2] = 3;
    CHECK((uint32_t)nx_call_raw(VF(nx_fn, 0x160), 0, a3, 3) == 123);
    CHECK((uint32_t)nx_call_raw(VF(nx_fn, 0x100), 0, a3, 3) == 123);
    CHECK((uint32_t)nx_call_raw(VF(nx_fn, 0x120), 1, th, 3) == 723);
    CHECK((uint32_t)nx_call_raw(VF(nx_fn, 0x140), 2, a4, 4) == 1234);
    CHECK((uint32_t)nx_call_raw(VF(nx_fn, 0x80), 0, NULL, 0) == 7);

    CHECK(nx_detour_install(&d[0], VF(void *, 0x00), 6, (nx_fn)h_add, NULL, (nx_fn *)&t_add) == 0);
    CHECK(nx_detour_install(&d[1], VF(void *, 0x20), 6, (nx_fn)h_sub, NULL, (nx_fn *)&t_sub) == 0);
    CHECK(nx_detour_install(&d[2], VF(void *, 0x40), 5, (nx_fn)h_this, NULL, (nx_fn *)&t_this) == 0);
    CHECK(nx_detour_install(&d[3], VF(void *, 0x60), 5, (nx_fn)h_fast, NULL, (nx_fn *)&t_fast) == 0);
    CHECK(VF(f_cd2, 0x00)(2, 3) == 50);
    CHECK(VF(f_sd2, 0x20)(9, 4) == 6);
    CHECK(VF(f_th, 0x40)(&ten, 1) == 12);
    CHECK(VF(f_fc3, 0x60)(10, 3, 1) == 24);
    CHECK(t_add(2, 3) == 5 && t_sub(9, 4) == 5 && t_this(&ten, 1) == 11 && t_fast(10, 3, 1) == 8);

    CHECK(nx_detour_install(&x, VF(void *, 0x00), 6, (nx_fn)h_add, NULL, NULL) != 0);
    CHECK(nx_detour_install(&x, VF(void *, 0x02), 5, (nx_fn)h_add, NULL, NULL) != 0);
    CHECK(nx_detour_install(&x, VF(void *, 0x80), 4, (nx_fn)h_add, NULL, NULL) != 0);
    CHECK(nx_detour_install(&x, VF(void *, 0x80), 33, (nx_fn)h_add, NULL, NULL) != 0);
    CHECK(nx_detour_install(&x, data_page, 8, (nx_fn)h_add, NULL, NULL) != 0);
    CHECK(nx_detour_install(&x, NULL, 8, (nx_fn)h_add, NULL, NULL) != 0);
    CHECK(nx_detour_install(&x, VF(void *, 0x80), 8, NULL, NULL, NULL) != 0);
    CHECK(nx_detour_install(&x, VF(void *, 0xFFC), 8, (nx_fn)h_add, NULL, NULL) != 0);

    for (i = 0; i < 4; i++)
        CHECK(nx_detour_remove(&d[i]) == 0);
    CHECK(nx_detour_remove(&d[0]) != 0);
    CHECK(memcmp(VF(void *, 0), nx_victims, NX_VICTIM_SIZE) == 0);
    CHECK(VF(f_cd2, 0x00)(2, 3) == 5 && VF(f_sd2, 0x20)(9, 4) == 5);
    CHECK(VF(f_th, 0x40)(&ten, 1) == 11 && VF(f_fc3, 0x60)(10, 3, 1) == 8);

    CHECK(nx_detour_install(&d[0], VF(void *, 0x60), 5, NULL, n_seen, NULL) == 0);
    CHECK(VF(f_fc3, 0x60)(10, 3, 1) == 8);
    CHECK(seen[0] == 10 && seen[1] == 3 && seen[2] == 1 && seen[3] == 0);
    CHECK(nx_detour_install(&d[1], VF(void *, 0xA0), 6, NULL, n_bump, NULL) == 0);
    CHECK(VF(f_cd1, 0xA0)(1) == 2);

    noop = nx_thunk_noop(4);
    CHECK(noop && nx_detour_install(&d[2], VF(void *, 0x1A0), 8, noop, NULL, NULL) == 0);
    for (i = 0, sum = 0; i < 1000; i++)
        sum += VF(f_sd1, 0x1A0)(5);
    CHECK(sum == 0 && seven == 7);
    poke(0x1A5, 0x90);
    CHECK(nx_detour_remove(&d[2]) != 0);
    poke(0x1A5, 0xCC);
    for (i = 0; i < 3; i++)
        CHECK(nx_detour_remove(&d[i]) == 0);
    CHECK(memcmp(VF(void *, 0), nx_victims, NX_VICTIM_SIZE) == 0);
    CHECK(VF(f_sd1, 0x1A0)(5) == 1 && VF(f_cd1, 0xA0)(1) == 1);
    str28_tests();
    CHECK(memcmp(VF(void *, 0), nx_victims, NX_VICTIM_SIZE) == 0);
}

#define FWD "start=11 ach=13 del=14 reset=15 stop=12"
#define BLK "start=11 ach=0 del=0 reset=0 stop=12"
#define ZERO "start=0 ach=0 del=0 reset=0 stop=0"
#define VAN "f0=5 f1=5 f2=11 f3=8 f5=1 fC=1 fD=1 fE=9 fS=42/10/0 fW=5"
#define MENU "f0=5 f1=5 f2=11 f3=108 f5=2 fC=1 fD=1 fE=9 fS=42/10/0 fW=5"
#define MENU_SAVES "f0=5 f1=10 f2=11 f3=108 f5=2 fC=1 fD=1 fE=9 fS=42/10/0 fW=5"
#define MOD "f0=1005 f1=10 f2=16 f3=108 f5=2 fC=0 fD=0 fE=9 fS=1042/10/0 fW=1005"
#define MOD_NO_LUAU "f0=1005 f1=10 f2=11 f3=108 f5=2 fC=0 fD=0 fE=9 fS=1042/10/0 fW=1005"
#define MOD_NO_BUILD "f0=1005 f1=10 f2=16 f3=108 f5=1 fC=0 fD=0 fE=9 fS=1042/10/0 fW=1005"
#define FAKE_ALL "fake=start,ach:ACH_TEST,del:y,reset,stop"
#define FAKE_MOD "fake=start,stop"

typedef struct scen {
    const char *name, *dll, *tag, *flags;
    int nomods, no_orig;
    const char *mode, *want, *log_has;
} scen;

static const scen g_scen[] = {
    {"release dll, unknown exe", "wsteam.dll", "-", "", 0, 0, "vanilla",
     FWD " lock=00 " VAN " " FAKE_ALL, "unknown game build|wsteam_orig.dll loaded"},
    {"release dll, no wsteam_orig.dll", "wsteam.dll", "-", "", 0, 1, "vanilla",
     ZERO " lock=00 " VAN " fake=", "wsteam_orig.dll not loaded"},
    {"-nomods", "wsteam_t.dll", "A", "nxtest_enabled", 1, 0, "vanilla",
     FWD " lock=00 " VAN " " FAKE_ALL, "-nomods on the command line|testupdate how=0 self=0 game=1|testupdate reached|testupdate end"},
    {"menu-only, no enabled mod", "wsteam_t.dll", "A", "", 0, 0, "menu-only",
     FWD " lock=00 " MENU_SAVES " " FAKE_ALL,
     "no enabled mod|entry t.unverified MISSING|entry fs.open_read verified|menu: hook menu.frame installed|"
     "campaign: hook save.path installed"},
    {"modded", "wsteam_t.dll", "A", "nxtest_enabled", 0, 0, "modded",
     BLK " lock=10 " MOD " " FAKE_MOD,
     "testcall cdecl=123 stdcall=123 thiscall=723 fastcall=1234 custom=-1 badcount=-1|"
     "testbuf abc term=1 bad=11|testupdate how=2 self=0 game=1|testupdate reached|testupdate end|"
     "testgstr short=5 long=26:a path longer than fifteen cap=26 small=-1 freed=0|"
     "testthread main=1 worker=0 hook=1 alloc=1|vfs: hook t.open_str28 installed|"
     "luau: hook t.open_str28 refused: custom convention differs from the table|"
     "testaddr map.name=30000200 ent.hp=36 missing=0|blocked steamAch ACH_TEST|blocked steamDelAch y|"
     "blocked steamResetAll|start-up complete at first menu frame|luau: hook t.unverified missing|"
     "luau: hook t.call_cdecl refused: entry is not a detour|"
     "luau: hook fs.open_read refused: already hooked|core: hook ach.unlock installed|"
     "core: hook ach.reset_all installed|core: hook frame.tick installed|call t.custom refused"},
    {"safe mode", "wsteam_t.dll", "A", "nxtest_enabled,startup.lock", 0, 0, "menu-only",
     FWD " lock=00 " MENU_SAVES " " FAKE_ALL, "notice: " NX_MSG_SAFE_MODE "|mode menu-only: safe mode"},
    {"core hook missing", "wsteam_t.dll", "B", "nxtest_enabled", 0, 0, "menu-only",
     FWD " lock=00 " MENU " " FAKE_ALL, "notice: " NX_MSG_UNSUPPORTED "|entry save.path MISSING"},
    {"menu.main_build missing", "wsteam_t.dll", "D", "nxtest_enabled", 0, 0, "modded",
     BLK " lock=10 " MOD_NO_BUILD " " FAKE_MOD,
     "entry menu.main_build MISSING|menu: hook menu.main_build missing, not installed|"
     "menu: hook menu.frame installed"},
    {"menu hook missing", "wsteam_t.dll", "C", "nxtest_enabled", 0, 0, "vanilla",
     FWD " lock=00 " VAN " " FAKE_ALL, "menu hooks failed verification"},
    {"menu init fails", "wsteam_t.dll", "A", "nxtest_menu_fail", 0, 0, "vanilla",
     FWD " lock=00 " VAN " " FAKE_ALL, "menu: hook menu.frame removed|menu: hook menu.main_build removed"},
    {"luau init fails", "wsteam_t.dll", "A", "nxtest_enabled,nxtest_luau_fail", 0, 0, "modded",
     BLK " lock=10 " MOD_NO_LUAU " " FAKE_MOD, "luau: init failed|luau: hook map.load_begin removed"},
    {"unknown build", "wsteam_t.dll", "Z", "nxtest_enabled", 0, 0, "vanilla",
     FWD " lock=00 " VAN " " FAKE_ALL, "unknown game build|testupdate how=1 self=0 game=1|testupdate reached"},
    {"empty folder for a log", "wsteam_t.dll", "A", "nxtest_enabled,loader.log/", 0, 0, "modded",
     BLK " lock=10 " MOD " " FAKE_MOD, "start-up complete at first menu frame"},
    {"full folder for a log", "wsteam_t.dll", "A", "nxtest_enabled,loader.log/,loader.log/x", 0, 0, NULL,
     BLK " lock=10 " MOD " " FAKE_MOD, ""},
    {"read-only log", "wsteam_t.dll", "A", "nxtest_enabled,loader.log/,loader.log/x,loader-2.log", 0, 0, NULL,
     BLK " lock=10 " MOD " " FAKE_MOD, ""},
    {"shared log", "wsteam_t.dll", "A", "nxtest_enabled,loader.log", 0, 0, NULL,
     BLK " lock=10 " MOD " " FAKE_MOD, ""},
    {"pending log", "wsteam_t.dll", "A", "nxtest_enabled,loader.log/,loader.log/x,loader-2.log", 0, 0, NULL,
     BLK " lock=10 " MOD " " FAKE_MOD, ""},
    {"lock cannot be written", "wsteam_t.dll", "A", "nxtest_enabled,nxtest_lock_fail", 0, 0, "menu-only",
     FWD " lock=11 " MENU_SAVES " " FAKE_ALL, "notice: " NX_MSG_LOCK_STAYS "|could not write mods/startup.lock"},
    {"empty folder for a lock", "wsteam_t.dll", "A", "nxtest_enabled,startup.lock/", 0, 0, "modded",
     BLK " lock=10 " MOD " " FAKE_MOD, "start-up complete at first menu frame"},
    {"full folder for a lock", "wsteam_t.dll", "A", "nxtest_enabled,startup.lock/,startup.lock/x", 0, 0, "menu-only",
     FWD " lock=11 " MENU_SAVES " " FAKE_ALL, "notice: " NX_MSG_LOCK_STAYS "|could not delete mods/startup.lock"},
    {"discovery fails", "wsteam_t.dll", "A", "nxtest_enabled,nxtest_mods_fail", 0, 0, "vanilla",
     FWD " lock=00 " VAN " " FAKE_ALL, "mods: init failed|mode vanilla: loader error"},
    {"full folders for every log", "wsteam_t.dll", "A",
     "nxtest_enabled,loader.log/,loader.log/x,loader-2.log/,loader-2.log/x,loader-3.log/,loader-3.log/x,"
     "loader-4.log/,loader-4.log/x", 0, 0, NULL,
     FWD " lock=00 " MENU_SAVES " " FAKE_ALL, ""},
};

static void path(char *out, const char *rel)
{
    snprintf(out, MAX_PATH, "%s%s", g_dir, rel);
}

static int exists(const char *rel)
{
    char p[MAX_PATH];
    path(p, rel);
    return GetFileAttributesA(p) != INVALID_FILE_ATTRIBUTES;
}

static void del(const char *rel)
{
    char p[MAX_PATH];
    path(p, rel);
    DeleteFileA(p);
}

static int put(const char *rel, const void *data, size_t n)
{
    char p[MAX_PATH];
    FILE *f;
    path(p, rel);
    f = fopen(p, "wb");
    if (!f)
        return -1;
    if (n)
        fwrite(data, 1, n, f);
    return fclose(f);
}

static size_t slurp(const char *rel, char *buf, size_t cap)
{
    char p[MAX_PATH];
    FILE *f;
    size_t n = 0;
    path(p, rel);
    buf[0] = 0;
    f = fopen(p, "rb");
    if (!f)
        return 0;
    n = fread(buf, 1, cap - 1, f);
    fclose(f);
    buf[n] = 0;
    return n;
}

static void set_malloc_slot(void)
{
    DWORD old, tmp;
    uint32_t m = (uint32_t)(uintptr_t)&malloc;
    uint8_t *p = VF(uint8_t *, 0x1F8);
    VirtualProtect(p, 4, PAGE_EXECUTE_READWRITE, &old);
    memcpy(p, &m, 4);
    VirtualProtect(p, 4, old, &tmp);
}

static DWORD WINAPI w_call(void *p)
{
    *(int *)p = VF(f_cd2, 0x00)(2, 3);
    return 0;
}

static int child(char **argv)
{
    char dll[MAX_PATH], out[1024], fake[512], buf[512];
    uint8_t exe[NX_VICTIM_SIZE + 1];
    HMODULE h;
    e0 p_start, p_stop, p_reset;
    e1 p_ach, p_del;
    int start, stop, ach, dach, reset, lk1, lk2, ten = 10, f0, f1, f2, f3, f5, fc, fd, fe, fw = -1;
    uint8_t s28[NX_GSTR_SIZE];
    uint32_t sz = 0;
    uint64_t r28;
    HANDLE wt;
    size_t i, n;
    if (map_victims() != 0)
        return 3;
    set_malloc_slot();
    if (argv[3][0] != '-') {
        memcpy(exe, nx_victims, NX_VICTIM_SIZE);
        exe[NX_VICTIM_SIZE] = (uint8_t)argv[3][0];
        if (put("nxtest_exe.bin", exe, sizeof exe) != 0)
            return 3;
        path(buf, "nxtest_exe.bin");
        SetEnvironmentVariableA("NXTEST_EXE", buf);
    }
    path(dll, argv[2]);
    h = LoadLibraryA(dll);
    if (!h)
        return 4;
    p_start = (e0)(nx_fn)GetProcAddress(h, "steamStart");
    p_stop = (e0)(nx_fn)GetProcAddress(h, "steamStop");
    p_ach = (e1)(nx_fn)GetProcAddress(h, "steamAch");
    p_del = (e1)(nx_fn)GetProcAddress(h, "steamDelAch");
    p_reset = (e0)(nx_fn)GetProcAddress(h, "steamResetAll");
    if (!p_start || !p_stop || !p_ach || !p_del || !p_reset)
        return 5;
    start = p_start();
    lk1 = exists("mods\\startup.lock");
    VF(f_cd0, 0x80)();
    f0 = VF(f_cd2, 0x00)(2, 3);
    f1 = VF(f_sd2, 0x20)(9, 4);
    f2 = VF(f_th, 0x40)(&ten, 1);
    f3 = VF(f_fc3, 0x60)(10, 3, 1);
    lk2 = exists("mods\\startup.lock");
    f5 = VF(f_cd1, 0xA0)(1);
    fc = VF(f_cd1, 0x180)(0);
    fd = VF(f_sd1, 0x1A0)(5);
    fe = VF(f_cd0, 0x1C0)();
    make_str(s28);
    r28 = nx_call_str28_raw(VF(nx_fn, 0x210), &sz, s28);
    wt = CreateThread(NULL, 0, w_call, &fw, 0, NULL);
    if (wt) {
        WaitForSingleObject(wt, 10000);
        CloseHandle(wt);
    }
    ach = p_ach("ACH_TEST");
    dach = p_del("y");
    reset = p_reset();
    stop = p_stop();
    n = slurp("fake_orig.log", fake, sizeof fake);
    for (i = 0; i < n; i++)
        if (fake[i] == '\n')
            fake[i] = ',';
    if (n && fake[n - 1] == ',')
        fake[n - 1] = 0;
    n = (size_t)snprintf(out, sizeof out,
                         "start=%d ach=%d del=%d reset=%d stop=%d lock=%d%d f0=%d f1=%d f2=%d f3=%d "
                         "f5=%d fC=%d fD=%d fE=%d fS=%u/%u/%u fW=%d fake=%s",
                         start, ach, dach, reset, stop, lk1, lk2, f0, f1, f2, f3, f5, fc, fd, fe,
                         (unsigned)(uint32_t)r28, (unsigned)sz, (unsigned)(uint32_t)(r28 >> 32), fw, fake);
    return put("child.out", out, n) == 0 ? 0 : 6;
}

static const char *last_mode(char *log)
{
    char *p = log, *last = NULL;
    while ((p = strstr(p, "mode ")) != NULL) {
        if (p == log || p[-1] == '\n')
            last = p;
        p += 5;
    }
    return last;
}

static void run_scen(const scen *s)
{
    static const char *const scrub[] = {"mods\\loader.log", "mods\\loader-2.log", "mods\\startup.lock", "mods\\nxtest_enabled",
                                        "mods\\nxtest_mods_fail", "mods\\nxtest_menu_fail",
                                        "mods\\nxtest_luau_fail", "mods\\nxtest_lock_fail", "fake_orig.log", "child.out",
                                        "nxtest_exe.bin"};
    char cmd[2 * MAX_PATH], got[1024], log[65536], flags[256], *f, *tok, orig[MAX_PATH], off[MAX_PATH];
    char want_mode[64], has[2048];
    const char *lm;
    STARTUPINFOA si;
    PROCESS_INFORMATION pi;
    DWORD code = 99;
    size_t i;
    int ok = 1;
    for (i = 0; i < sizeof scrub / sizeof scrub[0]; i++)
        del(scrub[i]);
    RemoveDirectoryA("mods\\loader.log\\x");
    RemoveDirectoryA("mods\\loader.log");
    RemoveDirectoryA("mods\\startup.lock\\x");
    RemoveDirectoryA("mods\\startup.lock");
    CreateDirectoryA("mods", NULL);
    snprintf(flags, sizeof flags, "%s", s->flags);
    for (tok = strtok(flags, ","); tok; tok = strtok(NULL, ",")) {
        char rel[MAX_PATH];
        snprintf(rel, sizeof rel, "mods\\%s", tok);
        if (strchr(rel, '/'))
            CreateDirectoryA(rel, NULL);
        else
            put(rel, "x", 1);
    }
    HANDLE held = INVALID_HANDLE_VALUE;
    int pending = !strcmp(s->name, "pending log"), protected_log = !strcmp(s->name, "read-only log");
    if (protected_log)
        CHECK(SetFileAttributesA("mods\\loader-2.log", FILE_ATTRIBUTE_READONLY));
    if (pending || !strcmp(s->name, "shared log")) {
        held = CreateFileA(pending ? "mods\\loader-2.log" : "mods\\loader.log", GENERIC_READ,
                           FILE_SHARE_READ | (pending ? FILE_SHARE_DELETE : 0), NULL, OPEN_EXISTING, 0, NULL);
        CHECK(held != INVALID_HANDLE_VALUE);
    }
    path(orig, "wsteam_orig.dll");
    path(off, "wsteam_orig.off");
    if (s->no_orig)
        MoveFileA(orig, off);
    snprintf(cmd, sizeof cmd, "\"%s\" child %s %s%s", g_exe, s->dll, s->tag, s->nomods ? " -nomods" : "");
    memset(&si, 0, sizeof si);
    si.cb = sizeof si;
    if (CreateProcessA(NULL, cmd, NULL, NULL, FALSE, 0, NULL, g_dir, &si, &pi)) {
        if (WaitForSingleObject(pi.hProcess, 60000) != WAIT_OBJECT_0)
            TerminateProcess(pi.hProcess, 98);
        GetExitCodeProcess(pi.hProcess, &code);
        CloseHandle(pi.hProcess);
        CloseHandle(pi.hThread);
    }
    if (s->no_orig)
        MoveFileA(off, orig);
    if (held != INVALID_HANDLE_VALUE)
        CloseHandle(held);
    if (protected_log)
        CHECK(SetFileAttributesA("mods\\loader-2.log", FILE_ATTRIBUTE_NORMAL));
    if (protected_log || pending)
        CHECK(exists("mods\\loader-3.log"));
    if (!strcmp(s->name, "shared log"))
        CHECK(exists("mods\\loader-2.log"));
    del("mods\\loader-3.log");
    slurp("child.out", got, sizeof got);
    slurp("mods\\loader.log", log, sizeof log);
    if (code != 0) {
        printf("FAIL %s: child exit %lu\n", s->name, (unsigned long)code);
        ok = 0;
    } else if (strcmp(got, s->want) != 0) {
        printf("FAIL %s:\n  got  %s\n  want %s\n", s->name, got, s->want);
        ok = 0;
    }
    snprintf(want_mode, sizeof want_mode, "mode %s:", s->mode ? s->mode : "?");
    lm = last_mode(log);
    if (s->mode && (!lm || strncmp(lm, want_mode, strlen(want_mode)) != 0)) {
        printf("FAIL %s: last mode line is '%.60s', want '%s'\n", s->name, lm ? lm : "(none)", want_mode);
        ok = 0;
    }
    snprintf(has, sizeof has, "%s", s->log_has);
    for (f = strtok(has, "|"); f; f = strtok(NULL, "|"))
        if (!strstr(log, f)) {
            printf("FAIL %s: loader.log lacks '%s'\n", s->name, f);
            ok = 0;
        }
    if (!ok)
        printf("---- loader.log\n%s----\n", log);
    checks++;
    if (!ok)
        fails++;
    else
        printf("ok   %s\n", s->name);
}

int main(int argc, char **argv)
{
    char *s;
    size_t i;
    DWORD n = GetModuleFileNameA(NULL, g_exe, MAX_PATH);
    if (n == 0 || n >= MAX_PATH)
        return 2;
    memcpy(g_dir, g_exe, n + 1);
    s = strrchr(g_dir, '\\');
    if (!s)
        return 2;
    s[1] = 0;
    SetCurrentDirectoryA(g_dir);
    if (argc >= 4 && strcmp(argv[1], "child") == 0)
        return child(argv);
    if (map_victims() != 0) {
        printf("FAIL: cannot map the victim block at %08x\n", NX_VICTIM_BASE);
        return 1;
    }
    engine_tests();
    printf("engine: %d checks, %d failures\n", checks, fails);
    for (i = 0; i < sizeof g_scen / sizeof g_scen[0]; i++)
        run_scen(&g_scen[i]);
    printf("loader wine tests: %d checks, %d failures\n", checks, fails);
    return fails ? 1 : 0;
}
