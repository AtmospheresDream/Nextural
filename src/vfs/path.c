#include "nx_vfs.h"
#include "vfs_int.h"

#include <string.h>

static const char *const ext_allow[] = {
    "png", "ogg", "wav", "mdx4", "xskb", "xska", "xms", "xfnt", "script",
    "surf", "zone", "xcm", "xca", "mdv4", "pbin", "luau", "gd", "txt",
};

static const char *const err_text[] = {
    "ok",
    "bad argument",
    "empty path or empty final component",
    "path longer than 240 bytes",
    "'.' or '..' component",
    "absolute path",
    "UNC or device path",
    "drive letter",
    "':' in path",
    "NUL, control or non-ASCII byte",
    "reserved character",
    "component ends in '.' or space",
    "8.3 short name",
    "device name",
    "extension not allowed",
    "folder too deep",
    "bad mod id or local name",
    "not in a read folder",
    "file too large",
    "mod too large",
    "too many files",
    "duplicate path in one mod",
    "out of memory",
    "not found",
    "I/O error",
    "not a regular file",
    "symlink or reparse point",
    "more than one hard link",
    "path escapes the mod folder",
    "file changed after indexing",
};

static int lower(int c)
{
    return (c >= 'A' && c <= 'Z') ? c + ('a' - 'A') : c;
}

static int is_sep(int c)
{
    return c == '/' || c == '\\';
}

static int is_alpha(int c)
{
    c = lower(c);
    return c >= 'a' && c <= 'z';
}

static int is_digit(int c)
{
    return c >= '0' && c <= '9';
}

static int eq(const char *s, size_t n, const char *lit)
{
    return strlen(lit) == n && memcmp(s, lit, n) == 0;
}

const char *nx_vfs_strerror(nx_vfs_err err)
{
    if ((size_t)err >= sizeof err_text / sizeof err_text[0])
        return "unknown error";
    return err_text[err];
}

int nx_vfs_ext_allowed(const char *ext, size_t len)
{
    char buf[8];
    size_t i;

    if (!ext || len == 0 || len >= sizeof buf)
        return 0;
    for (i = 0; i < len; i++)
        buf[i] = (char)lower((unsigned char)ext[i]);
    for (i = 0; i < sizeof ext_allow / sizeof ext_allow[0]; i++)
        if (eq(buf, len, ext_allow[i]))
            return 1;
    return 0;
}

static int is_device(const char *c, size_t n)
{
    char s[8];
    size_t b = 0, i;

    while (b < n && c[b] != '.')
        b++;
    while (b > 0 && c[b - 1] == ' ')
        b--;
    if (b < 3 || b > 7)
        return 0;
    for (i = 0; i < b; i++)
        s[i] = (char)lower((unsigned char)c[i]);
    if (b == 3)
        return eq(s, 3, "con") || eq(s, 3, "prn") || eq(s, 3, "aux") || eq(s, 3, "nul");
    if (b == 4)
        return (eq(s, 3, "com") || eq(s, 3, "lpt")) && is_digit(s[3]);
    return eq(s, b, "conin$") || eq(s, b, "conout$");
}

static nx_vfs_err check_component(const char *c, size_t n)
{
    size_t j;

    if (eq(c, n, ".") || eq(c, n, ".."))
        return NX_VFS_E_DOT;
    for (j = 0; j < n; j++) {
        unsigned char u = (unsigned char)c[j];
        if (u < 0x20 || u >= 0x7f)
            return NX_VFS_E_BYTE;
        if (u == ':')
            return NX_VFS_E_COLON;
        if (u == '<' || u == '>' || u == '"' || u == '|' || u == '?' || u == '*')
            return NX_VFS_E_CHAR;
        if (u == '~' && j + 1 < n && is_digit((unsigned char)c[j + 1]))
            return NX_VFS_E_SHORTNAME;
    }
    if (c[n - 1] == '.' || c[n - 1] == ' ')
        return NX_VFS_E_TRAILING;
    if (is_device(c, n))
        return NX_VFS_E_DEVICE;
    return NX_VFS_OK;
}

nx_vfs_err nx_vfs_path_normalize(const char *in, size_t len, unsigned flags,
                                 char out[NX_VFS_PATH_MAX + 1])
{
    size_t i = 0, o = 0, last = 0;
    nx_vfs_err e;

    if (!out)
        return NX_VFS_E_ARG;
    out[0] = '\0';
    if (!in || len == 0)
        return NX_VFS_E_EMPTY;
    if (len >= 2 && is_alpha((unsigned char)in[0]) && in[1] == ':')
        return NX_VFS_E_DRIVE;
    if (is_sep((unsigned char)in[0]))
        return (len >= 2 && is_sep((unsigned char)in[1])) ? NX_VFS_E_UNC : NX_VFS_E_ABSOLUTE;
    if (is_sep((unsigned char)in[len - 1]))
        return NX_VFS_E_EMPTY;

    while (i < len) {
        size_t s = i, n, k;

        while (i < len && !is_sep((unsigned char)in[i]))
            i++;
        n = i - s;
        if (i < len)
            i++;
        if (n == 0)
            continue;
        e = check_component(in + s, n);
        if (e != NX_VFS_OK)
            goto fail;
        if (o + (o ? 1 : 0) + n > NX_VFS_PATH_MAX) {
            e = NX_VFS_E_TOO_LONG;
            goto fail;
        }
        if (o)
            out[o++] = '/';
        last = o;
        for (k = 0; k < n; k++)
            out[o++] = (flags & NX_VFS_KEEP_CASE) ? in[s + k]
                                                  : (char)lower((unsigned char)in[s + k]);
    }
    out[o] = '\0';

    if (flags & NX_VFS_FILE) {
        size_t dot = o;
        while (dot > last && out[dot - 1] != '.')
            dot--;
        if (dot <= last + 1 || !nx_vfs_ext_allowed(out + dot, o - dot)) {
            e = NX_VFS_E_EXT;
            goto fail;
        }
    }
    return NX_VFS_OK;

fail:
    out[0] = '\0';
    return e;
}

static int name_chars(const char *s, size_t len)
{
    size_t i;

    for (i = 0; i < len; i++) {
        char c = s[i];
        if (!((c >= 'a' && c <= 'z') || is_digit((unsigned char)c) || c == '_'))
            return 0;
        if (c == '_' && i > 0 && s[i - 1] == '_')
            return 0;
    }
    return 1;
}

int nx_vfs_valid_mod_id(const char *s, size_t len)
{
    return s && len >= 2 && len <= NX_VFS_MOD_ID_MAX && s[0] >= 'a' && s[0] <= 'z' &&
           name_chars(s, len);
}

int nx_vfs_valid_local_name(const char *s, size_t len)
{
    return s && len >= 1 && len <= NX_VFS_LOCAL_NAME_MAX && s[0] != '_' && name_chars(s, len);
}

static int put(char *out, size_t *o, const char *s, size_t n)
{
    if (*o + n > NX_VFS_PATH_MAX)
        return 0;
    memcpy(out + *o, s, n);
    *o += n;
    out[*o] = '\0';
    return 1;
}

static int has_suffix(const char *s, size_t n, const char *suf)
{
    size_t k = strlen(suf);
    return n > k && memcmp(s + n - k, suf, k) == 0;
}

static nx_vfs_err build(char *out, const char *a, const char *id, const char *name,
                        size_t name_len, const char *b, const char *rest)
{
    size_t o = 0;

    out[0] = '\0';
    if (!put(out, &o, a, strlen(a)) || !put(out, &o, id, strlen(id)) ||
        !put(out, &o, "__", 2) || !put(out, &o, name, name_len) ||
        !put(out, &o, b, strlen(b)) || !put(out, &o, rest, strlen(rest))) {
        out[0] = '\0';
        return NX_VFS_E_TOO_LONG;
    }
    return NX_VFS_OK;
}

static int map_name_ok(const char *s, size_t n)
{
    return nx_vfs_valid_local_name(s, n) && !eq(s, n, "ending");
}

nx_vfs_err nx_vfs_map_path(const char *mod_id, const nx_vfs_mapdir *dirs, size_t ndirs,
                           const char *p, char vpath[NX_VFS_PATH_MAX + 1], int *loader_only)
{
    const char *s1, *s2;
    size_t n0, n1, plen, i;

    if (!vpath || !loader_only)
        return NX_VFS_E_ARG;
    vpath[0] = '\0';
    *loader_only = 0;
    if (!mod_id || !p || (ndirs && !dirs))
        return NX_VFS_E_ARG;
    if (!nx_vfs_valid_mod_id(mod_id, strlen(mod_id)))
        return NX_VFS_E_NAME;
    plen = strlen(p);
    if (plen == 0 || plen > NX_VFS_PATH_MAX)
        return NX_VFS_E_ARG;

    for (i = 0; i < ndirs; i++) {
        size_t dl;
        if (!dirs[i].dir || !dirs[i].name || !map_name_ok(dirs[i].name, strlen(dirs[i].name)))
            return NX_VFS_E_NAME;
        dl = strlen(dirs[i].dir);
        if (dl > 0 && dl < plen && memcmp(p, dirs[i].dir, dl) == 0 && p[dl] == '/')
            return build(vpath, "custom/map_", mod_id, dirs[i].name, strlen(dirs[i].name), "/",
                         p + dl + 1);
    }

    s1 = strchr(p, '/');
    if (!s1)
        return NX_VFS_E_FOLDER;
    n0 = (size_t)(s1 - p);
    s2 = strchr(s1 + 1, '/');
    n1 = s2 ? (size_t)(s2 - s1 - 1) : strlen(s1 + 1);

    if (eq(p, n0, "assets")) {
        if (s2 && (eq(s1 + 1, n1, "data") || eq(s1 + 1, n1, "data3") || eq(s1 + 1, n1, "data5"))) {
            memcpy(vpath, s1 + 1, plen - n0);
            return NX_VFS_OK;
        }
        return NX_VFS_E_FOLDER;
    }
    if (eq(p, n0, "maps")) {
        if (!s2 || n1 < 5 || memcmp(s1 + 1, "map_", 4) != 0)
            return NX_VFS_E_FOLDER;
        if (!map_name_ok(s1 + 5, n1 - 4))
            return NX_VFS_E_NAME;
        return build(vpath, "custom/map_", mod_id, s1 + 5, n1 - 4, "/", s2 + 1);
    }
    if (eq(p, n0, "music")) {
        if (s2 || !has_suffix(s1 + 1, n1, ".ogg"))
            return NX_VFS_E_FOLDER;
        if (!nx_vfs_valid_local_name(s1 + 1, n1 - 4))
            return NX_VFS_E_NAME;
        return build(vpath, "custom/", mod_id, s1 + 1, n1 - 4, ".ogg", "");
    }
    if (eq(p, n0, "sky")) {
        if (!s2)
            return NX_VFS_E_FOLDER;
        if (!nx_vfs_valid_local_name(s1 + 1, n1))
            return NX_VFS_E_NAME;
        return build(vpath, "custom/sky/", mod_id, s1 + 1, n1, "/", s2 + 1);
    }
    if (eq(p, n0, "mapskin")) {
        i = 0;
        if (!put(vpath, &i, "custom/mapskin/", 15) || !put(vpath, &i, s1 + 1, plen - n0 - 1)) {
            vpath[0] = '\0';
            return NX_VFS_E_TOO_LONG;
        }
        return NX_VFS_OK;
    }
    if ((eq(p, n0, "scripts") && has_suffix(p, plen, ".luau")) ||
        (eq(p, n0, "gamedata") && has_suffix(p, plen, ".gd"))) {
        memcpy(vpath, p, plen + 1);
        *loader_only = 1;
        return NX_VFS_OK;
    }
    return NX_VFS_E_FOLDER;
}

void nx_vfs__report(nx_vfs_log_fn log, void *ctx, int slot, const char *path, size_t len,
                    nx_vfs_err err)
{
    char buf[NX_VFS_PATH_MAX + 4];
    size_t i, n = len > NX_VFS_PATH_MAX ? NX_VFS_PATH_MAX : len;

    if (!log)
        return;
    for (i = 0; i < n; i++) {
        unsigned char u = (unsigned char)path[i];
        buf[i] = (u >= 0x20 && u < 0x7f) ? (char)u : '?';
    }
    if (n < len)
        memcpy(buf + n, "...", 3), n += 3;
    buf[n] = '\0';
    log(ctx, slot, buf, err);
}
