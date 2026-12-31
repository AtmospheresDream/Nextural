#include "nx_loader.h"
#include "nx_sha256.h"
#include "nx_engine.h"
#include "../get/nx_update_start.h"
#include "../vfs/nx_vfs.h"

#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>

#define PATH_W 1024

enum {
    M_CORE,
    M_MODS,
    M_VFS,
    M_FILTER,
    M_CAMPAIGN,
    M_GAMEDATA,
    M_ENGINE,
    M_MENU,
    M_LUAU,
    M_NET,
    M_ONLINE,
    M_COUNT
};
enum { LOCK_AT_MENU = 1, LOCK_AT_TICK, LOCK_AT_START };
enum { MODS_CLOSED = 1, MODS_LINKED, MODS_NO_LOG };

typedef struct det_rec {
    nx_detour d;
    int owner;
    long idx;
} det_rec;

static nx_ctx g_ctx;
static HANDLE g_log = INVALID_HANDLE_VALUE;
static uint32_t g_log_bytes;
static int g_log_full, g_started, g_stopped;
static wchar_t g_game_dir[PATH_W], g_mods_dir[PATH_W], g_lock[PATH_W];
static const nx_addr_table *g_tab;
static uint8_t *g_ok, *g_hooked;
static int g_lock_written, g_lock_released, g_lock_at, g_nomods;
static det_rec g_det[NX_MAX_DETOURS];
static size_t g_ndet;
static int g_on[M_COUNT];
static SRWLOCK g_rw = SRWLOCK_INIT, g_logl = SRWLOCK_INIT;
static DWORD g_main_tid, g_tls = TLS_OUT_OF_INDEXES;

static void on_tick(nx_regs *r);
static void on_menu_tick(nx_regs *r);

static const nx_hook_bind core_binds[] = {
    {"frame.tick", NX_CONV_NOTIFY, NULL, (nx_fn)on_tick, NULL},
    {"frame.menu_tick", NX_CONV_NOTIFY, NULL, (nx_fn)on_menu_tick, NULL},
    {"ach.unlock", NX_CONV_NOOP, NULL, NULL, NULL},
    {"ach.reset_all", NX_CONV_NOOP, NULL, NULL, NULL},
};
static const nx_module nx_mod_core = {"core", core_binds, 4, NULL, NULL, NULL};
static nx_module engine = {"engine", NULL, 0, nx_engine_init, nx_engine_frame, nx_engine_shutdown};
static const nx_module *const g_mods[M_COUNT] = {
    &nx_mod_core,     &nx_mod_mods, &nx_mod_vfs,  &nx_mod_filter, &nx_mod_campaign,
    &nx_mod_gamedata, &engine,      &nx_mod_menu, &nx_mod_luau,   &nx_mod_net,
    &nx_mod_online};

void nx_log(const char *fmt, ...)
{
    char buf[NX_LOG_LINE + 1];
    va_list ap;
    int n, i;
    DWORD w, err;
    if (g_log == INVALID_HANDLE_VALUE)
        return;
    err = GetLastError();
    va_start(ap, fmt);
    n = vsnprintf(buf, NX_LOG_LINE, fmt, ap);
    va_end(ap);
    if (n < 0)
        return;
    if (n >= NX_LOG_LINE)
        n = NX_LOG_LINE - 1;
    for (i = 0; i < n; i++)
        if ((unsigned char)buf[i] < 0x20 || buf[i] == 0x7F)
            buf[i] = '?';
    buf[n++] = '\n';
    AcquireSRWLockExclusive(&g_logl);
    if (!g_log_full && g_log_bytes + (uint32_t)n > NX_LOG_MAX - 16) {
        WriteFile(g_log, "log full\n", 9, &w, NULL);
        g_log_full = 1;
    } else if (!g_log_full && WriteFile(g_log, buf, (DWORD)n, &w, NULL)) {
        g_log_bytes += w;
    }
    ReleaseSRWLockExclusive(&g_logl);
    SetLastError(err);
}

int nx_main_thread(void)
{
    return g_main_tid != 0 && GetCurrentThreadId() == g_main_tid;
}

void nx_read_lock(void)
{
    DWORD err = GetLastError();
    uintptr_t d = (uintptr_t)TlsGetValue(g_tls);
    if (d == 0)
        AcquireSRWLockShared(&g_rw);
    TlsSetValue(g_tls, (void *)(d + 1));
    SetLastError(err);
}

void nx_read_unlock(void)
{
    DWORD err = GetLastError();
    uintptr_t d = (uintptr_t)TlsGetValue(g_tls);
    if (d > 1) {
        TlsSetValue(g_tls, (void *)(d - 1));
    } else {
        TlsSetValue(g_tls, NULL);
        ReleaseSRWLockShared(&g_rw);
    }
    SetLastError(err);
}

void nx_write_lock(void) { AcquireSRWLockExclusive(&g_rw); }

void nx_write_unlock(void) { ReleaseSRWLockExclusive(&g_rw); }

static int mods_path(wchar_t *out, const wchar_t *name)
{
    if (wcslen(g_mods_dir) + wcslen(name) >= PATH_W)
        return -1;
    wcscpy(out, g_mods_dir);
    wcscat(out, name);
    return 0;
}

static int dirs_init(void)
{
    wchar_t *s, mods[PATH_W];
    DWORD n = GetModuleFileNameW(NULL, g_game_dir, PATH_W);
    if (n == 0 || n >= PATH_W - 32)
        return -1;
    s = wcsrchr(g_game_dir, L'\\');
    if (!s)
        return -1;
    s[1] = 0;
    wcscpy(g_mods_dir, g_game_dir);
    wcscat(g_mods_dir, L"mods\\");
    if (mods_path(g_lock, L"startup.lock") != 0)
        return -1;
    g_ctx.game_dir = g_game_dir;
    g_ctx.mods_dir = g_mods_dir;
    wcscpy(mods, g_mods_dir);
    mods[wcslen(mods) - 1] = 0;
    int taken = !CreateDirectoryW(mods, NULL) && GetLastError() == ERROR_ALREADY_EXISTS;
    DWORD attrs = GetFileAttributesW(mods);
    if (attrs == INVALID_FILE_ATTRIBUTES)
        return taken ? MODS_LINKED : MODS_CLOSED;
    if ((attrs & FILE_ATTRIBUTE_REPARSE_POINT) || !nx_vfs_unlinked(g_game_dir, mods))
        return MODS_LINKED;
    return attrs & FILE_ATTRIBUTE_DIRECTORY ? 0 : MODS_CLOSED;
}

static int delete_file(const wchar_t *path)
{
    if (nx_vfs_unlinked(g_game_dir, path))
        return RemoveDirectoryW(path) || DeleteFileW(path);
    SetLastError(ERROR_ACCESS_DENIED);
    return 0;
}

static int archive_name(const wchar_t *name)
{
    const wchar_t *form = L"loader-########-######Z.log";
    for (; *form; ++form, ++name)
        if (*form == L'#' ? *name < L'0' || *name > L'9' : *name != *form)
            return 0;
    return !*name || (name[0] == L'.' && name[1] >= L'0' && name[1] <= L'9' &&
                      name[2] >= L'0' && name[2] <= L'9' && !name[3]);
}

static void discard_log(const wchar_t *name)
{
    wchar_t p[PATH_W];
    if (mods_path(p, name) || !nx_vfs_unlinked(g_game_dir, p))
        return;
    DWORD a = GetFileAttributesW(p);
    if (a == INVALID_FILE_ATTRIBUTES || (a & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT)))
        return;
    if (DeleteFileW(p) || !(a & FILE_ATTRIBUTE_READONLY) || GetLastError() != ERROR_ACCESS_DENIED)
        return;
    typedef BOOL(WINAPI *set_fn)(LPCWSTR, DWORD);
    set_fn set = (set_fn)(nx_fn)GetProcAddress(GetModuleHandleW(L"kernel32.dll"), "SetFileAttributesW");
    if (!set)
        return;
    HANDLE file = CreateFileW(p, FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                              NULL, OPEN_EXISTING, FILE_FLAG_OPEN_REPARSE_POINT, NULL);
    if (file == INVALID_HANDLE_VALUE)
        return;
    BY_HANDLE_FILE_INFORMATION info;
    int single = GetFileInformationByHandle(file, &info) && info.nNumberOfLinks == 1 &&
                 !(info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT);
    CloseHandle(file);
    DWORD writable = a & ~FILE_ATTRIBUTE_READONLY;
    if (single && set(p, writable ? writable : FILE_ATTRIBUTE_NORMAL) && !DeleteFileW(p))
        set(p, a);
}

static void log_keep(void)
{
    wchar_t p[PATH_W], old[PATH_W], spec[PATH_W], wide[40];
    char name[40];
    WIN32_FILE_ATTRIBUTE_DATA a;
    if (mods_path(p, L"loader.log") || !nx_vfs_unlinked(g_game_dir, p) ||
        !GetFileAttributesExW(p, GetFileExInfoStandard, &a) ||
        (a.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT)))
        return;
    uint64_t s = ((uint64_t)a.ftLastWriteTime.dwHighDateTime << 32 | a.ftLastWriteTime.dwLowDateTime) / 10000000;
    uint32_t day = (uint32_t)(s / 86400 - 134774 + 719468), of = (uint32_t)(s % 86400);
    uint32_t era = day / 146097, doe = day % 146097;
    uint32_t yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    uint32_t doy = doe - (365 * yoe + yoe / 4 - yoe / 100), mp = (5 * doy + 2) / 153;
    uint32_t month = mp < 10 ? mp + 3 : mp - 9;
    int n = snprintf(name, sizeof name, "loader-%04u%02u%02u-%02u%02u%02uZ.log", (unsigned)(yoe + era * 400 + (month <= 2)),
                     (unsigned)month, (unsigned)(doy - (153 * mp + 2) / 5 + 1), (unsigned)(of / 3600),
                     (unsigned)(of / 60 % 60), (unsigned)(of % 60));
    for (int i = 0; i <= n; ++i)
        wide[i] = (wchar_t)name[i];
    if (mods_path(spec, wide) || wcslen(spec) + 1 >= PATH_W)
        return;
    wcscat(spec, L"*");
    WIN32_FIND_DATAW f;
    HANDLE h = FindFirstFileW(spec, &f);
    if (h != INVALID_HANDLE_VALUE) {
        int next = 0;
        do {
            if (wcsncmp(f.cFileName, wide, (size_t)n) || !archive_name(f.cFileName))
                continue;
            int copy = f.cFileName[n] ? (f.cFileName[n + 1] - L'0') * 10 + f.cFileName[n + 2] - L'0' : 0;
            if (copy >= next)
                next = copy + 1;
        } while (FindNextFileW(h, &f));
        FindClose(h);
        if (next >= 100)
            return;
        if (next) {
            wide[n] = L'.';
            wide[n + 1] = (wchar_t)(L'0' + next / 10);
            wide[n + 2] = (wchar_t)(L'0' + next % 10);
            wide[n + 3] = 0;
        }
    }
    if (mods_path(old, wide) || !MoveFileExW(p, old, 0) || mods_path(spec, L"loader-*Z.log*"))
        return;
    h = FindFirstFileW(spec, &f);
    if (h == INVALID_HANDLE_VALUE)
        return;
    wchar_t kept[NX_LOGS_OLD + 1][sizeof wide / sizeof *wide];
    int count = 0;
    do {
        if ((f.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT)) ||
            !archive_name(f.cFileName) || mods_path(p, f.cFileName) || !nx_vfs_unlinked(g_game_dir, p))
            continue;
        int i = count;
        while (i && wcscmp(f.cFileName, kept[i - 1]) > 0) {
            wcscpy(kept[i], kept[i - 1]);
            --i;
        }
        wcscpy(kept[i], f.cFileName);
        if (count < NX_LOGS_OLD)
            ++count;
        else
            discard_log(kept[count]);
    } while (FindNextFileW(h, &f));
    FindClose(h);
}

static int log_open(void)
{
    static const wchar_t *const names[] = {L"loader.log", L"loader-2.log", L"loader-3.log",
                                           L"loader-4.log"};
    wchar_t p[PATH_W];
    log_keep();
    for (size_t i = 0; i < sizeof names / sizeof names[0]; ++i) {
        if (mods_path(p, names[i]) != 0)
            return MODS_CLOSED;
        int removed = delete_file(p);
        if (!removed && GetLastError() != ERROR_FILE_NOT_FOUND)
            continue;
        g_log = CreateFileW(p, GENERIC_WRITE, FILE_SHARE_READ, NULL, CREATE_NEW,
                            FILE_ATTRIBUTE_NORMAL, NULL);
        if (g_log != INVALID_HANDLE_VALUE)
            return 0;
        DWORD error = GetLastError();
        if (!removed && error != ERROR_FILE_EXISTS && error != ERROR_ALREADY_EXISTS &&
            error != ERROR_DELETE_PENDING && error != ERROR_SHARING_VIOLATION)
            return MODS_CLOSED;
    }
    return MODS_NO_LOG;
}

static int exe_hash(uint8_t out[32])
{
    static uint8_t buf[65536];
    wchar_t path[PATH_W];
    nx_sha256_ctx c;
    HANDLE h;
    DWORD n = 0;
#ifdef NX_TEST_BUILD
    n = GetEnvironmentVariableW(L"NXTEST_EXE", path, PATH_W);
    if (n >= PATH_W)
        n = 0;
#endif
    if (n == 0) {
        n = GetModuleFileNameW(NULL, path, PATH_W);
        if (n == 0 || n >= PATH_W)
            return -1;
    }
    h = CreateFileW(path, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                    NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
    if (h == INVALID_HANDLE_VALUE)
        return -1;
    nx_sha256_init(&c);
    for (;;) {
        DWORD got;
        if (!ReadFile(h, buf, sizeof buf, &got, NULL)) {
            CloseHandle(h);
            return -1;
        }
        if (got == 0)
            break;
        nx_sha256_update(&c, buf, got);
    }
    CloseHandle(h);
    nx_sha256_final(&c, out);
    return 0;
}

static int write_lock(void)
{
    DWORD w;
    int ok;
    HANDLE h = CreateFileW(g_lock, GENERIC_WRITE, 0, NULL, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, NULL);
    if (h == INVALID_HANDLE_VALUE)
        return 0;
    ok = WriteFile(h, "nextural start-up\n", 18, &w, NULL) && w == 18 && FlushFileBuffers(h);
    CloseHandle(h);
    return ok;
}

static void release_lock(const char *where)
{
    if (!g_lock_written || g_lock_released)
        return;
    g_lock_released = 1;
    if (delete_file(g_lock))
        nx_log("start-up complete at %s: mods/startup.lock removed", where);
    else
        nx_log("error: could not remove mods/startup.lock (%lu)", GetLastError());
}

static void set_mode(nx_mode m, nx_reason why)
{
    nx_write_lock();
    g_ctx.mode = m;
    nx_write_unlock();
    nx_log("mode %s: %s", nx_mode_name(m), nx_reason_text(why));
}

static int run_init(int mi)
{
    const nx_module *m = g_mods[mi];
    int rc = m->init ? m->init(&g_ctx) : 0;
    g_on[mi] = rc == 0;
    if (rc != 0)
        nx_log("%s: init failed (%d), feature off", m->name, rc);
    return rc;
}

static void install_selected(int mi, nx_mode mode, const char *only)
{
    const nx_module *m = g_mods[mi];
    size_t i;
    for (i = 0; i < m->nbinds; i++) {
        const nx_hook_bind *b = &m->binds[i];
        const nx_addr_entry *e;
        const char *why;
        nx_fn h = b->handler, tramp = NULL;
        nx_notify_fn nf = NULL;
        long k;
        if ((only && strcmp(b->id, only)) || !nx_bind_allowed(mode, b->id))
            continue;
        k = nx_addr_index(g_tab, b->id);
        if (k < 0 || !g_ok[k]) {
            nx_log("%s: hook %s missing, not installed", m->name, b->id);
            continue;
        }
        e = &g_tab->entries[k];
        if (!nx_bind_check(e, b->conv, b->custom, &why)) {
            nx_log("%s: hook %s refused: %s", m->name, b->id, why);
            continue;
        }
        if (g_hooked[k]) {
            size_t j = 0;
            while (j < g_ndet && (g_det[j].idx != k || !g_det[j].d.target))
                ++j;
            if (j < g_ndet && g_det[j].owner == mi)
                continue;
        }
        if (g_hooked[k] || g_ndet == NX_MAX_DETOURS) {
            nx_log("%s: hook %s refused: already hooked", m->name, b->id);
            continue;
        }
        if (b->conv == NX_CONV_NOTIFY) {
            nf = (nx_notify_fn)b->handler;
            h = NULL;
        } else if (b->conv == NX_CONV_NOOP) {
            h = nx_thunk_noop((unsigned)nx_noop_pop(e));
        } else if (b->conv == NX_CONV_CUSTOM) {
            h = nx_thunk_custom(b->custom, b->handler);
        }
        if ((!h && !nf) || nx_detour_install(&g_det[g_ndet].d, (void *)(uintptr_t)e->addr, e->steal,
                                             h, nf, b->orig ? b->orig : &tramp) != 0) {
            nx_log("%s: hook %s install failed", m->name, b->id);
            nx_write_lock();
            g_ok[k] = 0;
            nx_write_unlock();
            continue;
        }
        g_det[g_ndet].owner = mi;
        g_det[g_ndet].idx = k;
        g_ndet++;
        nx_write_lock();
        g_hooked[k] = 1;
        nx_write_unlock();
        nx_log("%s: hook %s installed", m->name, b->id);
    }
}

static void install_binds(int mi) { install_selected(mi, g_ctx.mode, NULL); }

static int remove_binds(int mi)
{
    size_t i;
    int rc = 0;
    for (i = 0; i < g_ndet; i++) {
        if (g_det[i].owner != mi || !g_det[i].d.target)
            continue;
        if (nx_detour_remove(&g_det[i].d) == 0) {
            nx_write_lock();
            g_hooked[g_det[i].idx] = 0;
            nx_write_unlock();
            nx_log("%s: hook %s removed", g_mods[mi]->name, g_tab->entries[g_det[i].idx].id);
        } else {
            nx_log("error: %s: hook %s could not be removed", g_mods[mi]->name,
                   g_tab->entries[g_det[i].idx].id);
            rc = -1;
        }
    }
    return rc;
}

static void frame_all(int in_map)
{
    int mi;
    for (mi = 0; mi < M_COUNT; mi++)
        if (g_on[mi] && g_mods[mi]->frame && (mi != M_ENGINE || in_map == g_ctx.in_level))
            g_mods[mi]->frame(&g_ctx, in_map);
}

static void on_tick(nx_regs *r)
{
    (void)r;
    if (!nx_main_thread())
        return;
    if (g_lock_at == LOCK_AT_TICK)
        release_lock("first map frame");
    frame_all(1);
}

static void on_menu_tick(nx_regs *r)
{
    (void)r;
    if (!nx_main_thread())
        return;
    frame_all(0);
}

void nx_menu_presented(void)
{
    static int reached;
    if (!nx_main_thread())
        return;
    release_lock("first menu frame");
    if (!reached)
        nx_update_reached(g_ctx.test_run || g_ctx.visiting);
    reached = 1;
}

static void update_start(nx_update_how how)
{
    static const wchar_t version[] = L"nextural\\" L"" NX_VERSION L"\\nextural.dll";
    static int started;
    wchar_t own[PATH_W], installed[PATH_W];
    char game[3 * PATH_W];
    HMODULE self = NULL;
    DWORD n = 0;
    if (started || !WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, g_game_dir, -1, game,
                                        sizeof game, NULL, NULL))
        return;
    started = 1;
    if (GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                               GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                           (const wchar_t *)&started, &self))
        n = GetModuleFileNameW(self, own, PATH_W);
    if (!n || n >= PATH_W || wcslen(g_game_dir) + sizeof version / sizeof *version > PATH_W)
        own[0] = installed[0] = 0;
    else
        wcscat(wcscpy(installed, g_game_dir), version);
    nx_update_start(game, own[0] && !_wcsicmp(own, installed), how);
}

static void menu_only(nx_reason why)
{
    set_mode(NX_MODE_MENU_ONLY, why);
    g_on[M_MENU] = 1;
    install_binds(M_MENU);
    if (run_init(M_MENU) == 0) {
        install_binds(M_CAMPAIGN);
        return;
    }
    if (remove_binds(M_MENU) == 0)
        set_mode(NX_MODE_VANILLA, NX_R_ERROR);
    else
        nx_log("error: menu hooks still installed; menu-only with the menu off");
}

static int verify_table(void)
{
    size_t i;
    uint8_t *ok = calloc(g_tab->n ? g_tab->n : 1, 1), *hooked = calloc(g_tab->n ? g_tab->n : 1, 1);
    if (!ok || !hooked) {
        free(ok);
        free(hooked);
        return -1;
    }
    nx_addr_verify(g_tab, nx_mem_hash, ok);
    nx_write_lock();
    g_ok = ok;
    g_hooked = hooked;
    nx_write_unlock();
    unsigned numbers = 0, verified = 0;
    for (i = 0; i < g_tab->n; i++) {
        if (g_tab->entries[i].kind == NX_K_NUM) {
            ++numbers;
            if (g_ok[i]) {
                ++verified;
                continue;
            }
        }
        nx_log("entry %s %s", g_tab->entries[i].id, g_ok[i] ? "verified" : "MISSING (check failed)");
    }
    if (numbers)
        nx_log("num: %u of %u verified", verified, numbers);
    return 0;
}

static void log_windows(void)
{
    typedef LONG(WINAPI * ask)(OSVERSIONINFOW *);
    OSVERSIONINFOW v = {.dwOSVersionInfoSize = sizeof v};
    ask version = (ask)(void (*)(void))GetProcAddress(GetModuleHandleW(L"ntdll.dll"), "RtlGetVersion");
    if (version && !version(&v))
        nx_log("Windows %lu.%lu.%lu", v.dwMajorVersion, v.dwMinorVersion, v.dwBuildNumber);
}

static void begin(void)
{
    uint8_t hash[32];
    char hex[65];
    nx_reason why;
    int m, mi, read_only, menu_ok = 0, core_ok = 0, lock_present = 0;
    g_main_tid = GetCurrentThreadId();
    g_tls = TlsAlloc();
    g_ctx.mode = NX_MODE_VANILLA;
    read_only = dirs_init();
    if (read_only < 0) {
        g_game_dir[0] = 0;
        return;
    }
    if (!read_only)
        read_only = log_open();
    nx_log("Nextural %s", NX_VERSION);
    log_windows();
    if (g_tls == TLS_OUT_OF_INDEXES)
        return;
    g_nomods = nx_cmdline_has_nomods((const uint16_t *)GetCommandLineW());
    if (!g_nomods) {
        if (exe_hash(hash) != 0) {
            set_mode(NX_MODE_VANILLA, NX_R_ERROR);
            nx_log("error: cannot read the game executable");
            return;
        }
        nx_sha256_hex(hash, hex);
        g_tab = nx_addr_find(nx_addr_tables, nx_addr_ntables, hash);
        nx_log("game executable sha256 %s", hex);
        if (g_tab) {
            nx_log("address table %s, build %u, %u entries", g_tab->name, (unsigned)g_tab->build,
                   (unsigned)g_tab->n);
            if (verify_table() != 0) {
                set_mode(NX_MODE_VANILLA, NX_R_ERROR);
                return;
            }
            menu_ok = nx_addr_menu_ok(g_tab, g_ok);
            core_ok = nx_addr_core_ok(g_tab, g_ok);
            DWORD lock = GetFileAttributesW(g_lock);
            lock_present = read_only != MODS_LINKED && lock != INVALID_FILE_ATTRIBUTES &&
                           !((lock & FILE_ATTRIBUTE_DIRECTORY) && delete_file(g_lock));
        }
    }
    m = nx_decide_early(g_nomods, g_tab != NULL, menu_ok, lock_present, core_ok, &why);
    if (m == NX_MODE_VANILLA) {
        set_mode(NX_MODE_VANILLA, why);
        return;
    }
    g_ctx.table = g_tab;
    g_ctx.build = g_tab->build;
    g_ctx.ach_hooks_missing = !nx_hook_ok("ach.unlock") || !nx_hook_ok("ach.reset_all");
    if (m == NX_MODE_MENU_ONLY) {
        if (why == NX_R_SAFE_MODE) {
            g_ctx.safe_mode = 1;
            g_ctx.notice = NX_MSG_SAFE_MODE;
            if (!delete_file(g_lock)) {
                nx_log("error: could not delete mods/startup.lock (%lu)", GetLastError());
                g_ctx.notice = NX_MSG_LOCK_STAYS;
            }
        } else {
            g_ctx.unsupported = 1;
            g_ctx.notice = NX_MSG_UNSUPPORTED;
        }
        nx_log("notice: %s", g_ctx.notice);
        update_start(NX_UPDATE_MENU);
        run_init(M_MODS);
        menu_only(why);
        return;
    }
    update_start(NX_UPDATE_MENU);
    if (run_init(M_MODS) != 0 && !read_only) {
        set_mode(NX_MODE_VANILLA, NX_R_ERROR);
        return;
    }
    nx_log("enabled mods: %u", g_ctx.enabled_mods);
    g_lock_released = g_ctx.test_run == NX_RUN_AUTHOR || g_ctx.visiting;
    g_lock_written = g_ctx.enabled_mods && !read_only ? g_lock_released || write_lock() : 0;
    if (nx_decide_late(g_ctx.enabled_mods, g_lock_written, &why) == NX_MODE_MENU_ONLY) {
        if (read_only || why == NX_R_LOCK_FAILED) {
            g_ctx.notice = read_only == MODS_LINKED   ? NX_MSG_LINKED
                           : read_only == MODS_NO_LOG ? NX_MSG_NO_LOG
                           : read_only                ? NX_MSG_READ_ONLY
                                                      : NX_MSG_LOCK_STAYS;
            nx_log("notice: %s", g_ctx.notice);
        }
        menu_only(why);
        return;
    }
    static const char *const critical[] = {"save.path", "fs.open_read", "map.load_begin"};
    for (size_t i = 0; i < sizeof critical / sizeof critical[0]; ++i) {
        long k = nx_addr_index(g_tab, critical[i]);
        for (mi = M_MODS; k >= 0 && !g_hooked[k] && mi < M_COUNT; ++mi)
            install_selected(mi, NX_MODE_MODDED, critical[i]);
        if (k < 0 || !g_hooked[k]) {
            for (mi = M_MODS; mi < M_COUNT; ++mi)
                remove_binds(mi);
            release_lock("core hook unavailable");
            g_ctx.unsupported = 1;
            g_ctx.notice = NX_MSG_UNSUPPORTED;
            menu_only(NX_R_CORE_HOOKS);
            return;
        }
    }
    g_ctx.tainted = 1;
    set_mode(NX_MODE_MODDED, why);
    engine.binds = nx_engine_binds;
    engine.nbinds = nx_engine_nbinds;
    g_on[M_ENGINE] = nx_engine_init(&g_ctx) != 0;
    run_init(M_VFS);
    run_init(M_FILTER);
    run_init(M_CAMPAIGN);
    run_init(M_GAMEDATA);
    g_on[M_CORE] = g_on[M_MENU] = g_on[M_LUAU] = g_on[M_NET] = g_on[M_ONLINE] = 1;
    for (mi = 0; mi < M_COUNT; mi++)
        if (g_on[mi])
            install_binds(mi);
    g_lock_at =
        nx_hook_ok("menu.frame") && g_hooked[nx_addr_index(g_tab, "menu.frame")]   ? LOCK_AT_MENU
        : nx_hook_ok("frame.tick") && g_hooked[nx_addr_index(g_tab, "frame.tick")] ? LOCK_AT_TICK
                                                                                   : LOCK_AT_START;
    g_ctx.ach_hooks_missing = !nx_hook_ok("ach.unlock") || !nx_hook_ok("ach.reset_all");
    if (g_ctx.ach_hooks_missing)
        nx_log("note: achievement hooks missing; the game may show unlock pop-ups that do nothing");
    for (mi = M_MENU; mi <= M_ONLINE; mi++)
        if (run_init(mi) != 0)
            remove_binds(mi);
    if (!g_on[M_MENU])
        g_lock_at = nx_hook_ok("frame.tick") ? LOCK_AT_TICK : LOCK_AT_START;
    if (g_lock_at == LOCK_AT_START)
        release_lock("end of start-up (no frame hook)");
}

void nx_startup(void)
{
    if (g_started)
        return;
    g_started = 1;
    nx_again_wait();
    begin();
    if (g_ctx.mode == NX_MODE_VANILLA && g_game_dir[0]) {
        update_start(g_nomods ? NX_UPDATE_QUIET : NX_UPDATE_ALONE);
        nx_update_reached(0);
    }
}

void nx_shutdown(void)
{
    int mi;
    if (g_stopped)
        return;
    g_stopped = 1;
    for (mi = M_COUNT - 1; mi >= 0; mi--)
        if (g_on[mi] && g_mods[mi]->shutdown)
            g_mods[mi]->shutdown(&g_ctx);
    nx_update_end();
    memset(g_on, 0, sizeof g_on);
    nx_log("shutdown");
}

int nx_tainted(void)
{
    return g_ctx.tainted;
}

int nx_test_running(void) { return g_ctx.test_run; }

int nx_hook_ok(const char *id)
{
    long k;
    int r;
    nx_read_lock();
    k = nx_addr_index(g_tab, id);
    r = k >= 0 && g_ok && g_ok[k];
    nx_read_unlock();
    return r;
}

uint32_t nx_addr_of(const char *id)
{
    long k;
    uint32_t a;
    nx_read_lock();
    k = nx_addr_index(g_tab, id);
    a = k >= 0 && g_ok && g_ok[k] ? g_tab->entries[k].addr : 0;
    nx_read_unlock();
    return a;
}

int nx_game_call(const char *id, const uint32_t *args, unsigned n, uint64_t *ret)
{
    const nx_addr_entry *e = NULL;
    const char *why = NULL;
    uint64_t r;
    long k;
    nx_read_lock();
    k = nx_addr_index(g_tab, id);
    if (g_ctx.mode != NX_MODE_VANILLA && k >= 0 && g_ok && g_ok[k] && (!n || args))
        e = &g_tab->entries[k];
    nx_read_unlock();
    if (!e)
        return -1;
    if (!nx_call_check(e, n, &why)) {
        nx_log("call %s refused: %s", id, why);
        return -1;
    }
    r = nx_call_raw((nx_fn)(uintptr_t)e->addr, nx_call_regs((nx_conv)e->conv, n), args, n);
    if (ret)
        *ret = r;
    return 0;
}

int nx_call_special(const char *id, const char *convention, const uint32_t *args, unsigned n,
                    uint32_t *ret)
{
    long i = nx_addr_index(g_tab, id);
    const nx_addr_entry *e;
    uint32_t value;
    if (!nx_main_thread() || !args || !n || i < 0 || !nx_hook_ok(id))
        return 0;
    e = &g_tab->entries[i];
    if (e->kind != NX_K_CALL || e->conv != NX_CONV_CUSTOM || !e->custom ||
        strcmp(e->custom, convention))
        return 0;
    if ((!strcmp(convention, "ecx=len,pop=0") && n == 4 && e->arg_bytes == 12) ||
        (!strcmp(convention, "ecx=table,stack=str28,pop=0") && n == 8 && e->arg_bytes == 28))
        value = (uint32_t)nx_call_raw((nx_fn)(uintptr_t)e->addr, 1, args, n);
    else if ((!strcmp(convention, "eax=level") || !strcmp(convention, "eax=slot")) && n == 1 &&
             !e->arg_bytes) {
        typedef void(__attribute__((regparm(1))) * eax_call)(uint32_t);
        ((eax_call)(uintptr_t)e->addr)(args[0]);
        value = 0;
    } else
        return 0;
    if (ret)
        *ret = value;
    return 1;
}

void *nx_game_buffer(const void *data, uint32_t len)
{
    uint32_t a[1];
    uint64_t r = 0;
    uint8_t *p;
    if ((len && !data) || len >= 0x7FFFFFFFu)
        return NULL;
    a[0] = len + 1;
    if (nx_game_call("crt.malloc", a, 1, &r) != 0 || (uint32_t)r == 0)
        return NULL;
    p = (uint8_t *)(uintptr_t)(uint32_t)r;
    if (len)
        memcpy(p, data, len);
    p[len] = 0;
    return p;
}

static void put32(uint8_t *p, uint32_t v)
{
    memcpy(p, &v, 4);
}

long nx_gstr_read(const void *str, char *out, size_t cap)
{
    const uint8_t *o = str, *src;
    uint32_t len, heap;
    int k;
    if (!out || cap == 0)
        return -1;
    out[0] = 0;
    if (!o || !nx_mem_readable(o, NX_GSTR_SIZE))
        return -1;
    k = nx_gstr_view(o, &len, &heap);
    if (k < 0 || (uint64_t)len + 1 > cap)
        return -1;
    src = k == 0 ? o + 4 : (const uint8_t *)(uintptr_t)heap;
    if (k == 1 && len && !nx_mem_readable(src, len))
        return -1;
    memcpy(out, src, len);
    out[len] = 0;
    return (long)len;
}

int nx_gstr_make(void *str, const char *s, uint32_t len)
{
    uint8_t *o = str;
    void *heap;
    if (!o)
        return -1;
    memset(o, 0, NX_GSTR_SIZE);
    put32(o + 24, NX_GSTR_INLINE);
    if (len && !s)
        return -1;
    if (len <= NX_GSTR_INLINE) {
        if (len)
            memcpy(o + 4, s, len);
    } else {
        heap = nx_game_buffer(s, len);
        if (!heap)
            return -1;
        put32(o + 4, (uint32_t)(uintptr_t)heap);
        put32(o + 24, len);
    }
    put32(o + 20, len);
    return 0;
}

void nx_gstr_free(void *str)
{
    uint8_t *o = str;
    uint32_t len, heap, a[1];
    if (!o || !nx_mem_readable(o, NX_GSTR_SIZE))
        return;
    if (nx_gstr_view(o, &len, &heap) == 1) {
        a[0] = heap;
        nx_game_call("crt.free", a, 1, NULL);
    }
    memset(o, 0, NX_GSTR_SIZE);
    put32(o + 24, NX_GSTR_INLINE);
}

uint32_t nx_str28_call(nx_fn orig, uint32_t *size_out, const void *str)
{
    uint64_t r;
    if (!orig || !str)
        return 0;
    r = nx_call_str28_raw(orig, size_out, str);
    if ((uint32_t)(r >> 32) != 0)
        nx_log("error: game string call left %u stack bytes", (unsigned)(uint32_t)(r >> 32));
    return (uint32_t)r;
}
