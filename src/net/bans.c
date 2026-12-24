#include "net_int.h"

#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/stat.h>
#include <time.h>
#ifdef _WIN32
#include <io.h>
#include <windows.h>
#else
#include <unistd.h>
#endif

extern int nxn_ban_line(const uint8_t *bytes, size_t length, size_t *used, nxn_ban *record);

static void host_log(nx_net *n, const char *line)
{
    if (n->cb.host_log)
        n->cb.host_log(n->cb.user, line);
    else
        fprintf(stderr, "%s\n", line);
}

static uint64_t unix_time(void)
{
#ifdef _WIN32
    __time64_t t = _time64(NULL);
#else
    time_t t = time(NULL);
#endif
    return t < 0 ? 0 : (uint64_t)t;
}

static int expired(uint64_t timestamp, uint64_t now)
{
    return now >= timestamp && now - timestamp >= NXN_IP_BAN_SECONDS;
}

int nxn_banned(const nx_net *n, uint64_t steam_id, uint32_t ip)
{
    uint64_t now = unix_time();
    for (int i = 0; i < n->nbans; i++) {
        const nxn_ban *b = &n->bans[i];
        if (steam_id) {
            if (b->steam_id == steam_id)
                return 1;
        } else if (b->ip == ip && (ip || !b->steam_id) && b->time <= now && !expired(b->time, now)) {
            return 1;
        }
    }
    return 0;
}

static void erase(nx_net *n, int index)
{
    n->nbans--;
    memmove(n->bans + index, n->bans + index + 1, (size_t)(n->nbans - index) * sizeof *n->bans);
}

static void prune(nx_net *n, uint64_t now)
{
    int count = 0;
    for (int i = 0; i < n->nbans; i++) {
        if (!n->bans[i].steam_id && expired(n->bans[i].time, now))
            continue;
        n->bans[count++] = n->bans[i];
    }
    n->nbans = count;
}

static int evict_first(const nxn_ban *a, const nxn_ban *b)
{
    if (!!a->steam_id != !!b->steam_id)
        return !a->steam_id;
    return a->time < b->time;
}

static void insert(nx_net *n, const nxn_ban *record, uint64_t now, int loading)
{
    for (int i = 0; i < n->nbans; i++) {
        nxn_ban *old = &n->bans[i];
        if (old->steam_id == record->steam_id && (old->steam_id || old->ip == record->ip)) {
            if (!old->steam_id && old->time != record->time && (old->time > now || record->time > now))
                continue;
            if (record->time >= old->time)
                *old = *record;
            return;
        }
    }
    if (n->nbans == NXN_BANS) {
        int oldest = 0;
        for (int i = 1; i < n->nbans; i++)
            if (evict_first(&n->bans[i], &n->bans[oldest]))
                oldest = i;
        if (loading && evict_first(record, &n->bans[oldest]))
            return;
        erase(n, oldest);
    }
    n->bans[n->nbans++] = *record;
}

#ifdef _WIN32
static wchar_t *wide(const char *path)
{
    int n = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path, -1, NULL, 0);
    wchar_t *name = n > 0 ? malloc((size_t)n * sizeof *name) : NULL;
    if (name)
        MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path, -1, name, n);
    return name;
}

static HANDLE open_file(const char *path, DWORD access, DWORD share, DWORD how, DWORD flags)
{
    wchar_t *name = wide(path);
    HANDLE handle = name ? CreateFileW(name, access, share, NULL, how, flags, NULL) : INVALID_HANDLE_VALUE;
    DWORD error = name ? GetLastError() : ERROR_INVALID_NAME;
    free(name);
    SetLastError(error);
    return handle;
}

static void remove_file(const char *path)
{
    wchar_t *name = wide(path);
    if (name)
        DeleteFileW(name);
    free(name);
}

static int replace_file(const char *from, const char *to)
{
    wchar_t *old = wide(from), *name = wide(to);
    int ok = old && name && MoveFileExW(old, name, MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH);
    free(old);
    free(name);
    return ok;
}
#else
#define remove_file remove
#define replace_file(from, to) (!rename(from, to))
#endif

enum file_status { MISSING, READABLE, OVERSIZE, UNREADABLE, CHANGED };

static enum file_status open_source(const char *path, size_t *length, FILE **stream)
{
    int fd;
    enum file_status status = READABLE;
#ifdef _WIN32
    HANDLE handle = open_file(path, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, OPEN_EXISTING,
                              FILE_FLAG_OPEN_REPARSE_POINT);
    if (handle == INVALID_HANDLE_VALUE) {
        DWORD error = GetLastError();
        return error == ERROR_FILE_NOT_FOUND || error == ERROR_PATH_NOT_FOUND ? MISSING : UNREADABLE;
    }
    BY_HANDLE_FILE_INFORMATION data;
    if (GetFileType(handle) != FILE_TYPE_DISK || !GetFileInformationByHandle(handle, &data) ||
        (data.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT)))
        status = UNREADABLE;
    else if (data.nFileSizeHigh || data.nFileSizeLow > NXN_BAN_FILE_MAX)
        status = OVERSIZE;
    else
        *length = data.nFileSizeLow;
    if (status != READABLE) {
        CloseHandle(handle);
        return status;
    }
    fd = _open_osfhandle((intptr_t)handle, _O_RDONLY | _O_BINARY);
    if (fd < 0) {
        CloseHandle(handle);
        return UNREADABLE;
    }
#else
    fd = open(path, O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC);
    if (fd < 0)
        return errno == ENOENT ? MISSING : UNREADABLE;
    struct stat st;
    if (fstat(fd, &st) || !S_ISREG(st.st_mode) || st.st_size < 0)
        status = UNREADABLE;
    else if ((uint64_t)st.st_size > NXN_BAN_FILE_MAX)
        status = OVERSIZE;
    else
        *length = (size_t)st.st_size;
    if (status != READABLE) {
        close(fd);
        return status;
    }
#endif
    *stream = fdopen(fd, "rb");
    if (!*stream) {
        close(fd);
        return UNREADABLE;
    }
    return READABLE;
}

static void disable_writes(nx_net *n, enum file_status status)
{
    n->bans_readonly = 1;
    host_log(n, status == OVERSIZE ? "net bans: file exceeds 128 KiB; using session memory" :
                status == CHANGED ? "net bans: file changed since loading; using session memory" :
                                    "net bans: unreadable file; using session memory");
}

void nxn_bans_load(nx_net *n)
{
    size_t length = 0, offset = 0;
    uint64_t now = unix_time();
    int malformed = 0;
    n->nbans = 0;
    n->retained_size = 0;
    n->bans_readonly = 0;
    n->bans_file_present = 0;
    if (!*n->bans_path)
        return;
    FILE *f = NULL;
    enum file_status status = open_source(n->bans_path, &length, &f);
    if (status == MISSING)
        return;
    if (status != READABLE) {
        disable_writes(n, status);
        return;
    }
    int ok = fread(n->retained, 1, length, f) == length && fgetc(f) == EOF && !ferror(f);
    if (fclose(f) || !ok) {
        disable_writes(n, UNREADABLE);
        return;
    }
    nx_sha256(n->retained, length, n->bans_file_hash);
    n->bans_file_present = 1;
    while (offset < length) {
        nxn_ban record;
        size_t used = 0;
        int kind = nxn_ban_line(n->retained + offset, length - offset, &used, &record);
        if (!used || used > length - offset) {
            n->nbans = 0;
            disable_writes(n, UNREADABLE);
            return;
        }
        if (kind == 1) {
            if (record.steam_id || !expired(record.time, now))
                insert(n, &record, now, 1);
        } else {
            malformed |= kind < 0;
            memmove(n->retained + n->retained_size, n->retained + offset, used);
            n->retained_size += used;
        }
        offset += used;
    }
    if (malformed)
        host_log(n, "net bans: ignored malformed or unknown lines; preserving their bytes");
}

static FILE *open_temp(char *path)
{
#ifdef _WIN32
    uint32_t suffix;
    if (nx_net_random(&suffix, sizeof suffix))
        return NULL;
    sprintf(path + strlen(path) - 8, "%08x", (unsigned)suffix);
    HANDLE handle = open_file(path, GENERIC_WRITE, 0, CREATE_NEW, FILE_ATTRIBUTE_NORMAL);
    int fd = handle == INVALID_HANDLE_VALUE ? -1 : _open_osfhandle((intptr_t)handle, _O_BINARY | _O_WRONLY);
    if (fd < 0 && handle != INVALID_HANDLE_VALUE) {
        CloseHandle(handle);
        remove_file(path);
    }
#else
    int fd = mkstemp(path);
#endif
    if (fd < 0)
        return NULL;
    FILE *f = fdopen(fd, "wb");
    if (!f) {
        close(fd);
        remove_file(path);
    }
    return f;
}

static enum file_status check_source(const nx_net *n)
{
    FILE *f;
    size_t remaining = 0;
    enum file_status status = open_source(n->bans_path, &remaining, &f);
    if (status == MISSING)
        return n->bans_file_present ? CHANGED : MISSING;
    if (status != READABLE)
        return status;
    nx_sha256_ctx hash;
    uint8_t buf[4096], digest[NX_SHA256_LEN];
    nx_sha256_init(&hash);
    while (remaining) {
        size_t chunk = remaining < sizeof buf ? remaining : sizeof buf;
        if (fread(buf, 1, chunk, f) != chunk)
            break;
        nx_sha256_update(&hash, buf, chunk);
        remaining -= chunk;
    }
    int ok = !remaining && fgetc(f) == EOF && !ferror(f);
    if (fclose(f) || !ok)
        return UNREADABLE;
    nx_sha256_final(&hash, digest);
    return n->bans_file_present && !memcmp(n->bans_file_hash, digest, sizeof digest) ? READABLE : CHANGED;
}

static int write_contents(nx_net *n, FILE *f, uint8_t digest[NX_SHA256_LEN])
{
    size_t total = n->retained_size;
    nx_sha256_ctx hash;
    nx_sha256_init(&hash);
    for (int i = 0; i < n->nbans; i++) {
        const nxn_ban *b = &n->bans[i];
        char line[96];
        int size;
        if (b->steam_id)
            size = snprintf(line, sizeof line, "steam %llu %llu %s\n", (unsigned long long)b->steam_id,
                            (unsigned long long)b->time, b->name);
        else
            size = snprintf(line, sizeof line, "ip %u.%u.%u.%u %llu %s\n", (unsigned)(b->ip >> 24),
                            (unsigned)(b->ip >> 16 & 255), (unsigned)(b->ip >> 8 & 255), (unsigned)(b->ip & 255),
                            (unsigned long long)b->time, b->name);
        if (size < 0 || (size_t)size >= sizeof line || (size_t)size > NXN_BAN_FILE_MAX - total ||
            fwrite(line, 1, (size_t)size, f) != (size_t)size)
            return 0;
        total += (size_t)size;
        nx_sha256_update(&hash, line, (size_t)size);
    }
    if (fwrite(n->retained, 1, n->retained_size, f) != n->retained_size)
        return 0;
    nx_sha256_update(&hash, n->retained, n->retained_size);
    nx_sha256_final(&hash, digest);
    return 1;
}

static void persist(nx_net *n)
{
    if (n->bans_readonly || !*n->bans_path)
        return;
    size_t length = strlen(n->bans_path);
    char *tmp = malloc(length + sizeof ".tmp-XXXXXXXX");
    int ok = 0;
    if (tmp) {
        sprintf(tmp, "%s.tmp-XXXXXXXX", n->bans_path);
        FILE *f = open_temp(tmp);
        if (f) {
            uint8_t digest[NX_SHA256_LEN];
            ok = write_contents(n, f, digest) && !fflush(f);
#ifdef _WIN32
            ok = ok && !_commit(_fileno(f));
#else
            ok = ok && !fsync(fileno(f));
#endif
            if (fclose(f))
                ok = 0;
            if (ok) {
                enum file_status status = check_source(n);
                if (status != MISSING && status != READABLE) {
                    disable_writes(n, status);
                    ok = 0;
                }
            }
            ok = ok && replace_file(tmp, n->bans_path);
            if (ok) {
                n->bans_file_present = 1;
                memcpy(n->bans_file_hash, digest, sizeof digest);
            } else
                remove_file(tmp);
        }
        free(tmp);
    }
    if (!ok && !n->bans_readonly)
        host_log(n, "net bans: atomic write failed; ban changes are in session memory");
}

void nxn_ban_peer(nx_net *n, const nxn_peer *p, const char *reason)
{
    nxn_ban record = {p->steam_id, unix_time(), p->ip, {0}};
    char line[160], identity[24] = "unverified";
    memcpy(record.name, p->name, sizeof record.name);
    prune(n, record.time);
    insert(n, &record, record.time, 0);
    persist(n);
    if (p->steam_id)
        snprintf(identity, sizeof identity, "%llu", (unsigned long long)p->steam_id);
    snprintf(line, sizeof line, "net ban (%s) name=%s steam=%s ip=%u.%u.%u.%u", reason, p->name, identity,
             (unsigned)(p->ip >> 24), (unsigned)(p->ip >> 16 & 255), (unsigned)(p->ip >> 8 & 255),
             (unsigned)(p->ip & 255));
    host_log(n, line);
}

int nx_net_bans(const nx_net *n, nx_net_ban *out, int max)
{
    uint64_t now = unix_time();
    int count = 0;
    if (!n || !n->is_host || !out)
        return 0;
    for (int i = 0; i < n->nbans && count < max; i++) {
        const nxn_ban *b = &n->bans[i];
        if (!b->steam_id && expired(b->time, now))
            continue;
        out[count].index = i;
        out[count].kind = b->steam_id ? NX_NET_BAN_STEAM : NX_NET_BAN_IP;
        out[count].time = b->time;
        memcpy(out[count++].name, b->name, sizeof b->name);
    }
    return count;
}

int nx_net_remove_ban(nx_net *n, int index)
{
    if (!n || !n->is_host || index < 0 || index >= n->nbans)
        return 0;
    erase(n, index);
    prune(n, unix_time());
    persist(n);
    return 1;
}
