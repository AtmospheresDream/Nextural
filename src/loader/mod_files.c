#include "nx_menu.h"
#include <limits.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>
#include <sddl.h>

typedef struct {
    wchar_t path[1536];
    HANDLE dirs[NX_VFS_DEPTH_MAX + 2];
    size_t depth;
    int saves;
} guarded_path;

static void release(guarded_path *p)
{
    while (p->depth)
        CloseHandle(p->dirs[--p->depth]);
}

static int parents(guarded_path *p, const char *path, int create)
{
    char key[241];
    size_t n = wcslen(nx.ctx->game_dir);
    memset(p, 0, sizeof *p);
    if (nx_vfs_path_normalize(path, strlen(path), 0, key) ||
        (strncmp(key, "mods/", 5) && strncmp(key, "modsaves/", 9) && strncmp(key, "online/", 7)) ||
        n + strlen(key) >= NX_COUNT(p->path))
        return 0;
    p->saves = key[4] == 'a';
    wcscpy(p->path, nx.ctx->game_dir);
    for (size_t i = 0; key[i]; ++i) {
        if (key[i] == '/') {
            BY_HANDLE_FILE_INFORMATION info;
            HANDLE h;
            p->path[n] = 0;
            if (!nx_vfs_unlinked(nx.ctx->game_dir, p->path))
                goto fail;
            if (create)
                CreateDirectoryW(p->path, NULL);
            h = CreateFileW(p->path, FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL,
                            OPEN_EXISTING,
                            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, NULL);
            if (h == INVALID_HANDLE_VALUE)
                goto fail;
            p->dirs[p->depth++] = h;
            if (!GetFileInformationByHandle(h, &info) ||
                (info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) ||
                !(info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) ||
                p->depth >= NX_COUNT(p->dirs))
                goto fail;
            p->path[n++] = L'\\';
        } else {
            p->path[n++] = (wchar_t)(unsigned char)key[i];
        }
    }
    p->path[n] = 0;
    if (nx_vfs_unlinked(nx.ctx->game_dir, p->path))
        return 1;
fail:
    release(p);
    return 0;
}

static HANDLE regular(guarded_path *p, DWORD access, DWORD creation, DWORD sharing)
{
    BY_HANDLE_FILE_INFORMATION i;
    HANDLE h = CreateFileW(p->path, access, sharing, NULL, creation == OPEN_ALWAYS ? OPEN_EXISTING : creation,
                           FILE_FLAG_OPEN_REPARSE_POINT, NULL);
    if (h == INVALID_HANDLE_VALUE && creation == OPEN_ALWAYS && GetLastError() == ERROR_FILE_NOT_FOUND)
        h = CreateFileW(p->path, access, sharing, NULL, CREATE_NEW, FILE_FLAG_OPEN_REPARSE_POINT, NULL);
    if (h != INVALID_HANDLE_VALUE &&
        (GetFileType(h) != FILE_TYPE_DISK || !GetFileInformationByHandle(h, &i) ||
         (i.nNumberOfLinks != 1 && !(p->saves && creation == OPEN_EXISTING)) ||
         (i.dwFileAttributes & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DIRECTORY)))) {
        CloseHandle(h);
        return INVALID_HANDLE_VALUE;
    }
    return h;
}

void *nx_file_lock(const char *path)
{
    guarded_path p;
    if (!parents(&p, path, 1))
        return NULL;
    HANDLE h;
    for (int tries = 0; ; ++tries) {
        h = regular(&p, GENERIC_WRITE, OPEN_ALWAYS, 0);
        if (h != INVALID_HANDLE_VALUE || tries == 50)
            break;
        DWORD error = GetLastError();
        if (error != ERROR_SHARING_VIOLATION && error != ERROR_FILE_EXISTS)
            break;
        Sleep(5);
    }
    release(&p);
    return h == INVALID_HANDLE_VALUE ? NULL : h;
}

void nx_file_unlock(void *lock) { CloseHandle(lock); }

static void own_copy(guarded_path *p)
{
    BY_HANDLE_FILE_INFORMATION i;
    wchar_t copy[NX_COUNT(p->path) + 4];
    char part[4096];
    DWORD got = 0, wrote;
    int ok;
    HANDLE to, from = p->saves ? regular(p, GENERIC_READ, OPEN_EXISTING, FILE_SHARE_READ) : INVALID_HANDLE_VALUE;
    if (from == INVALID_HANDLE_VALUE)
        return;
    if (!GetFileInformationByHandle(from, &i) || i.nNumberOfLinks == 1) {
        CloseHandle(from);
        return;
    }
    wcscpy(copy, p->path);
    wcscat(copy, L".own");
    DeleteFileW(copy);
    to = CreateFileW(copy, GENERIC_WRITE, 0, NULL, CREATE_NEW, FILE_FLAG_OPEN_REPARSE_POINT, NULL);
    ok = to != INVALID_HANDLE_VALUE;
    while (ok && (ok = ReadFile(from, part, sizeof part, &got, NULL)) && got)
        ok = WriteFile(to, part, got, &wrote, NULL) && wrote == got;
    CloseHandle(from);
    if (to == INVALID_HANDLE_VALUE)
        return;
    CloseHandle(to);
    if (!ok || !MoveFileExW(copy, p->path, MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH))
        DeleteFileW(copy);
}

static int newest(const void *left, const void *right)
{
    const nx_menu_slot *a = left, *b = right;
    return a->stamp != b->stamp ? (a->stamp > b->stamp ? -1 : 1)
                                : (a->number > b->number) - (a->number < b->number);
}

size_t nx_menu_slots(nx_save_context context, nx_menu_slot *out, size_t cap)
{
    guarded_path p;
    char target[241];
    WIN32_FIND_DATAW f;
    size_t n = 0;
    if (!cap ||
        nx_save_redirect(1, context, NX_SAVE_SLOT, "save/slot0.sav", target) !=
            NX_SAVE_REDIRECTED ||
        !parents(&p, target, 0))
        return 0;
    wchar_t *base = wcsrchr(p.path, L'\\');
    wcscpy(base + 1, L"slot*.sav");
    HANDLE h = FindFirstFileW(p.path, &f);
    if (h != INVALID_HANDLE_VALUE) {
        do {
            wchar_t *end;
            if ((f.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT)) ||
                wcsncmp(f.cFileName, L"slot", 4) || f.cFileName[4] < L'0' || f.cFileName[4] > L'9')
                continue;
            unsigned long v = wcstoul(f.cFileName + 4, &end, 10);
            if (v > INT_MAX || _wcsicmp(end, L".sav"))
                continue;
            nx_menu_slot s = {.number = (int)v,
                              .stamp = ((uint64_t)f.ftLastWriteTime.dwHighDateTime << 32) |
                                       f.ftLastWriteTime.dwLowDateTime};
            size_t j = n;
            if (j == cap) {
                if (newest(&s, &out[j - 1]) >= 0)
                    continue;
                --j;
            } else
                ++n;
            while (j && newest(&s, &out[j - 1]) < 0) {
                out[j] = out[j - 1];
                --j;
            }
            out[j] = s;
        } while (FindNextFileW(h, &f));
        FindClose(h);
    }
    release(&p);
    return n;
}

int nx_file_unlinked(const char *path)
{
    guarded_path p;
    int ok = parents(&p, path, 0);
    release(&p);
    return ok;
}

uint64_t nx_file_stamp(const char *path)
{
    guarded_path p;
    FILETIME t;
    uint64_t stamp = 0;
    HANDLE h;
    if (!parents(&p, path, 0))
        return 0;
    h = regular(&p, FILE_READ_ATTRIBUTES, OPEN_EXISTING, FILE_SHARE_READ | FILE_SHARE_WRITE);
    if (h != INVALID_HANDLE_VALUE) {
        if (GetFileTime(h, NULL, NULL, &t))
            stamp = ((uint64_t)t.dwHighDateTime << 32) | t.dwLowDateTime;
        CloseHandle(h);
    }
    release(&p);
    return stamp;
}

static int in_game_folder(wchar_t out[1536], const char *path)
{
    size_t n = wcslen(nx.ctx->game_dir), len = strlen(path);
    if (n + len >= 1536)
        return 0;
    wcscpy(out, nx.ctx->game_dir);
    for (size_t i = 0; i <= len; ++i)
        out[n + i] = (unsigned char)path[i];
    return 1;
}

int nx_file_missing(const char *path)
{
    wchar_t full[1536];
    DWORD error;
    if (!in_game_folder(full, path) || GetFileAttributesW(full) != INVALID_FILE_ATTRIBUTES)
        return 0;
    error = GetLastError();
    return error == ERROR_FILE_NOT_FOUND || error == ERROR_PATH_NOT_FOUND;
}

int nx_file_read(const char *path, size_t cap, unsigned char **data, size_t *len)
{
    guarded_path p;
    LARGE_INTEGER size;
    DWORD got;
    HANDLE h;
    *data = NULL;
    *len = 0;
    if (!parents(&p, path, 0))
        return 0;
    h = regular(&p, GENERIC_READ, OPEN_EXISTING, FILE_SHARE_READ);
    release(&p);
    if (h == INVALID_HANDLE_VALUE)
        return 0;
    if (GetFileSizeEx(h, &size) && (uint64_t)size.QuadPart <= cap &&
        (*data = malloc(size.LowPart ? size.LowPart : 1)) &&
        ReadFile(h, *data, size.LowPart, &got, NULL) && got == size.LowPart) {
        *len = got;
        CloseHandle(h);
        return 1;
    }
    free(*data);
    *data = NULL;
    CloseHandle(h);
    return 0;
}

size_t nx_file_head(const char *path, void *out, size_t cap)
{
    guarded_path p;
    DWORD got = 0;
    HANDLE h;
    if (!parents(&p, path, 0))
        return 0;
    h = regular(&p, GENERIC_READ, OPEN_EXISTING, FILE_SHARE_READ);
    release(&p);
    if (h == INVALID_HANDLE_VALUE)
        return 0;
    if (!ReadFile(h, out, (DWORD)cap, &got, NULL))
        got = 0;
    CloseHandle(h);
    return got;
}

size_t nx_settings_text(char *out, size_t cap)
{
    wchar_t path[1536];
    DWORD n = 0;
    HANDLE h = INVALID_HANDLE_VALUE;
    if (in_game_folder(path, "settings.conf"))
        h = CreateFileW(path, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL, OPEN_EXISTING, 0, NULL);
    if (h != INVALID_HANDLE_VALUE) {
        if (!ReadFile(h, out, (DWORD)cap - 1, &n, NULL))
            n = 0;
        CloseHandle(h);
    }
    out[n] = 0;
    return n;
}

int nx_file_write(const char *path, const void *data, size_t len, int append)
{
    guarded_path p;
    DWORD wrote;
    int ok;
    HANDLE h;
    if (!parents(&p, path, 1))
        return 0;
    if (append)
        own_copy(&p);
    h = regular(&p, GENERIC_WRITE, append ? OPEN_ALWAYS : CREATE_NEW, FILE_SHARE_READ);
    release(&p);
    if (h == INVALID_HANDLE_VALUE)
        return 0;
    ok = (!append || SetFilePointer(h, 0, NULL, FILE_END) != INVALID_SET_FILE_POINTER) &&
         WriteFile(h, data, (DWORD)len, &wrote, NULL) && wrote == len;
    CloseHandle(h);
    return ok;
}

void *nx_file_create(const char *path)
{
    guarded_path p;
    HANDLE h;
    if (!parents(&p, path, 1))
        return NULL;
    h = regular(&p, GENERIC_WRITE, CREATE_NEW, FILE_SHARE_READ);
    release(&p);
    return h == INVALID_HANDLE_VALUE ? NULL : h;
}

static int remove_file(void *ctx, const char *path)
{
    guarded_path p;
    int ok;
    (void)ctx;
    if (!parents(&p, path, 1))
        return 0;
    ok = DeleteFileW(p.path) || GetLastError() == ERROR_FILE_NOT_FOUND;
    release(&p);
    return ok;
}

static int replace_file(void *ctx, const char *from, const char *to)
{
    guarded_path a, b;
    int ok = 0;
    (void)ctx;
    if (parents(&a, from, 0)) {
        if (parents(&b, to, 1)) {
            ok = MoveFileExW(a.path, b.path, MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) !=
                 0;
            release(&b);
        }
        release(&a);
    }
    return ok;
}

static int write_temp(void *ctx, const char *path, const void *data, size_t len)
{
    (void)ctx;
    return nx_file_write(path, data, len, 0);
}

const nx_save_io nx_file_io = {NULL, remove_file, write_temp, replace_file};

#define ACCESS_CALLS(X)                                       \
    X(OpenProcessToken) X(GetTokenInformation) X(ConvertSidToStringSidW) \
    X(ConvertStringSecurityDescriptorToSecurityDescriptorW)

static SECURITY_ATTRIBUTES *owner_only(void)
{
#define MEMBER(name) __typeof__(name) *name;
    struct {
        ACCESS_CALLS(MEMBER)
    } f = {0};
#undef MEMBER
    static SECURITY_ATTRIBUTES rights = {.nLength = sizeof rights};
    union {
        TOKEN_USER user;
        BYTE room[256];
    } who;
    wchar_t *sid, text[256] = L"O:SYD:P(A;;FRFW;;;SY)";
    HANDLE token;
    DWORD n;
    HMODULE m = rights.lpSecurityDescriptor ? NULL : LoadLibraryW(L"advapi32.dll");
    if (!m)
        return &rights;
#define LOOK_UP(name) f.name = (__typeof__(f.name))(void (*)(void))GetProcAddress(m, #name);
    ACCESS_CALLS(LOOK_UP)
#undef LOOK_UP
    if (!f.OpenProcessToken || !f.GetTokenInformation || !f.ConvertSidToStringSidW ||
        !f.ConvertStringSecurityDescriptorToSecurityDescriptorW)
        return &rights;
    if (!GetProcAddress(GetModuleHandleW(L"ntdll.dll"), "wine_get_version")) {
        if (!f.OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &token))
            return &rights;
        int known = f.GetTokenInformation(token, TokenUser, &who, sizeof who, &n) &&
                    f.ConvertSidToStringSidW(who.user.User.Sid, &sid) && wcslen(sid) <= 200;
        CloseHandle(token);
        if (!known)
            return &rights;
        wcscpy(text, L"D:P(A;;FA;;;");
        wcscat(text, sid);
        wcscat(text, L")");
    }
    f.ConvertStringSecurityDescriptorToSecurityDescriptorW(text, SDDL_REVISION_1, &rights.lpSecurityDescriptor, NULL);
    return &rights;
}

int nx_file_private(const char *path, const void *data, size_t len)
{
    char fresh[241];
    guarded_path p;
    DWORD wrote;
    HANDLE h;
    int ok;
    if (snprintf(fresh, sizeof fresh, "%s.new", path) >= (int)sizeof fresh || !remove_file(NULL, fresh) ||
        !parents(&p, fresh, 1))
        return 0;
    h = CreateFileW(p.path, GENERIC_WRITE, 0, owner_only(), CREATE_NEW, FILE_FLAG_OPEN_REPARSE_POINT, NULL);
    release(&p);
    if (h == INVALID_HANDLE_VALUE)
        return 0;
    ok = WriteFile(h, data, (DWORD)len, &wrote, NULL) && wrote == len && FlushFileBuffers(h);
    CloseHandle(h);
    ok = ok && replace_file(NULL, fresh, path);
    if (!ok)
        remove_file(NULL, fresh);
    return ok;
}

int nx_loose_writable(const char *path)
{
    int had = GetFileAttributesA(path) != INVALID_FILE_ATTRIBUTES;
    HANDLE h = CreateFileA(path, GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL, OPEN_ALWAYS,
                           FILE_ATTRIBUTE_NORMAL, NULL);
    if (h == INVALID_HANDLE_VALUE)
        return 0;
    CloseHandle(h);
    if (!had)
        DeleteFileA(path);
    return 1;
}

static int same_file(HANDLE one, HANDLE other)
{
    BY_HANDLE_FILE_INFORMATION a, b;
    return one != INVALID_HANDLE_VALUE && other != INVALID_HANDLE_VALUE && GetFileInformationByHandle(one, &a) &&
           GetFileInformationByHandle(other, &b) && a.dwVolumeSerialNumber == b.dwVolumeSerialNumber &&
           a.nFileIndexHigh == b.nFileIndexHigh && a.nFileIndexLow == b.nFileIndexLow;
}

static HANDLE pin_for_game(guarded_path *p, const char *path, int writing, char name[4096])
{
    BOOL used = FALSE;
    HANDLE pin, near_by;
    if (!parents(p, path, writing))
        return INVALID_HANDLE_VALUE;
    if (writing)
        own_copy(p);
    pin = regular(p, 0, writing ? OPEN_ALWAYS : OPEN_EXISTING, FILE_SHARE_READ | FILE_SHARE_WRITE);
    if (pin == INVALID_HANDLE_VALUE) {
        release(p);
        return pin;
    }
    snprintf(name, 4096, "%s", path);
    near_by = CreateFileA(name, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL, OPEN_EXISTING, FILE_FLAG_OPEN_REPARSE_POINT,
                          NULL);
    if (same_file(pin, near_by) || (WideCharToMultiByte(CP_ACP, WC_NO_BEST_FIT_CHARS, p->path, -1, name, 4096, NULL, &used) &&
                                    !used)) {
        if (near_by != INVALID_HANDLE_VALUE)
            CloseHandle(near_by);
        return pin;
    }
    if (near_by != INVALID_HANDLE_VALUE)
        CloseHandle(near_by);
    CloseHandle(pin);
    release(p);
    return INVALID_HANDLE_VALUE;
}

int nx_save_reachable(const char *path)
{
    guarded_path p;
    char name[4096];
    HANDLE pin = pin_for_game(&p, path, 0, name);
    if (pin == INVALID_HANDLE_VALUE)
        return 0;
    CloseHandle(pin);
    release(&p);
    return 1;
}

typedef void *(*open_fn)(const char *, const char *, int);

static int written_by_saving(const char *path, nx_save_kind *kind)
{
    if (!path)
        return 0;
    if (!_strnicmp(path, "save/", 5) || !_strnicmp(path, "save\\", 5))
        *kind = NX_SAVE_SLOT;
    else if (!_strnicmp(path, "demo/", 5) || !_strnicmp(path, "demo\\", 5))
        *kind = NX_SAVE_DEMO;
    else if (!_stricmp(path, "globsave.save"))
        *kind = NX_SAVE_PROGRESS;
    else if (!_stricmp(path, "tempsave.sav"))
        *kind = NX_SAVE_TEMP;
    else
        return 0;
    return 1;
}

static void *open_target(nx_fn orig, const char *path, const char *mode, int share, int writing, int *refused)
{
    char redirected[241], name[4096];
    guarded_path p;
    void *file;
    HANDLE pin;
    nx_save_kind kind;
    if (!nx.ctx->tainted || !written_by_saving(path, &kind))
        return ((open_fn)orig)(path, mode, share);
    nx_read_lock();
    nx_save_result result = nx_save_redirect(1, nx_save_current(), kind, path, redirected);
    nx_read_unlock();
    *refused = result != NX_SAVE_REDIRECTED;
    if (*refused || (pin = pin_for_game(&p, redirected, writing, name)) == INVALID_HANDLE_VALUE)
        return NULL;
    file = ((open_fn)orig)(name, mode, share);
    CloseHandle(pin);
    release(&p);
    return file;
}

void *nx_save_open(nx_fn orig, const char *path, const char *mode, int share)
{
    int writing = mode && (*mode == 'w' || *mode == 'a'), refused = 0;
    nx_save_kind kind;
    if (writing && nx_author() && written_by_saving(path, &kind))
        return ((open_fn)orig)("NUL", mode, share);
    void *file = open_target(orig, path, mode, share, writing, &refused);
    return file || !writing || refused ? file : ((open_fn)orig)("NUL", mode, share);
}
