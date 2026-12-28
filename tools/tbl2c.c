#include <errno.h>
#include <math.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define TBL_FILE_MAX (4u << 20)
#define TBL_LINE_MAX 1024
#define TBL_ENTRIES_MAX 4096
#define TBL_ID_MAX 63
#define TBL_CUSTOM_MAX 64
#define TBL_TOKENS 12
#define TBL_PROV_MAX 8192

enum { K_DETOUR = 1, K_CALL, K_FIELD, K_DATA, K_GD, K_NUM };
enum { NUM_HERE = 1, NUM_CELL, NUM_LIVE };
enum { C_NONE = 0, C_CDECL, C_STDCALL, C_THISCALL, C_FASTCALL, C_CUSTOM };
enum { T_NONE = 0, T_I32, T_U32, T_F32, T_F64, T_PTR, T_VEC3F, T_CSTR, T_GSTR, T_U8, T_I8 };

typedef struct tent {
    char id[TBL_ID_MAX + 1];
    int kind, conv, type, writable, mode;
    char custom[TBL_CUSTOM_MAX + 1];
    uint32_t addr, check_addr, check_len, type_len;
    unsigned arg_bytes, steal;
    double min, max;
    uint8_t check[32];
    int line;
} tent;

typedef struct tsite {
    uint32_t addr;
    char id[TBL_ID_MAX + 1], reg[4];
    int line;
} tsite;

typedef struct ttab {
    char name[64];
    uint32_t build;
    uint8_t hash[32];
    int have_format, have_build, have_hash;
    tent *e;
    size_t n, cap;
    tsite *sites;
    size_t nsites, site_cap;
} ttab;

typedef struct tprov {
    char (*id)[TBL_ID_MAX + 1];
    size_t n, cap;
} tprov;

static int tbl_err(char *err, size_t errlen, const char *file, int line, const char *fmt, ...)
{
    va_list ap;
    int k = snprintf(err, errlen, "%s:%d: ", file, line);
    if (k < 0 || (size_t)k >= errlen)
        return -1;
    va_start(ap, fmt);
    vsnprintf(err + k, errlen - (size_t)k, fmt, ap);
    va_end(ap);
    return -1;
}

static int is_id_char(int c)
{
    return (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '_';
}

static int valid_id(const char *s, int provenance)
{
    size_t i, n = strlen(s);
    int dot = 0;
    if (n < 3 || n > TBL_ID_MAX || !(s[0] >= 'a' && s[0] <= 'z') || s[n - 1] == '.')
        return 0;
    for (i = 0; i < n; i++) {
        if (s[i] == '.') {
            if (s[i - 1] == '.')
                return 0;
            dot = 1;
        } else if (provenance && i == n - 1 && s[i] == '*' && s[i - 1] == '.') {
            return 1;
        } else if (!is_id_char((unsigned char)s[i])) {
            return 0;
        }
    }
    return dot;
}

static int hexval(int c)
{
    if (c >= '0' && c <= '9')
        return c - '0';
    if (c >= 'a' && c <= 'f')
        return c - 'a' + 10;
    if (c >= 'A' && c <= 'F')
        return c - 'A' + 10;
    return -1;
}

static int parse_sha(const char *s, uint8_t out[32])
{
    size_t i;
    if (strlen(s) != 64)
        return -1;
    for (i = 0; i < 32; i++) {
        int a = hexval((unsigned char)s[2 * i]), b = hexval((unsigned char)s[2 * i + 1]);
        if (a < 0 || b < 0)
            return -1;
        out[i] = (uint8_t)(a * 16 + b);
    }
    return 0;
}

static int parse_hex32(const char *s, uint32_t *out)
{
    uint64_t v = 0;
    size_t i, n = strlen(s);
    if (n < 3 || n > 10 || s[0] != '0' || (s[1] != 'x' && s[1] != 'X'))
        return -1;
    for (i = 2; i < n; i++) {
        int h = hexval((unsigned char)s[i]);
        if (h < 0)
            return -1;
        v = v * 16 + (uint64_t)h;
    }
    *out = (uint32_t)v;
    return 0;
}

static int parse_dec(const char *s, uint64_t max, uint64_t *out)
{
    uint64_t v = 0;
    size_t i, n = strlen(s);
    if (n == 0 || n > 10)
        return -1;
    for (i = 0; i < n; i++) {
        if (s[i] < '0' || s[i] > '9')
            return -1;
        v = v * 10 + (uint64_t)(s[i] - '0');
    }
    if (v > max)
        return -1;
    *out = v;
    return 0;
}

static int parse_u32(const char *s, uint64_t max, uint32_t *out)
{
    uint64_t v;
    if (parse_hex32(s, out) == 0)
        return *out <= max ? 0 : -1;
    if (parse_dec(s, max, &v) != 0)
        return -1;
    *out = (uint32_t)v;
    return 0;
}

static int parse_conv(const char *s, tent *e)
{
    static const char *const names[] = {"cdecl", "stdcall", "thiscall", "fastcall"};
    size_t i, n;
    for (i = 0; i < 4; i++)
        if (strcmp(s, names[i]) == 0) {
            e->conv = (int)i + C_CDECL;
            return 0;
        }
    if (strncmp(s, "custom:", 7) != 0)
        return -1;
    n = strlen(s + 7);
    if (n == 0 || n > TBL_CUSTOM_MAX)
        return -1;
    for (i = 0; i < n; i++) {
        int c = (unsigned char)s[7 + i];
        if (!is_id_char(c) && !(c >= 'A' && c <= 'Z') && !strchr(",=+:-", c))
            return -1;
    }
    e->conv = C_CUSTOM;
    memcpy(e->custom, s + 7, n + 1);
    return 0;
}

static int parse_type(const char *s, tent *e)
{
    static const char *const names[] = {"i32", "u32", "f32", "f64", "ptr", "vec3f"};
    size_t i, n = strlen(s);
    uint64_t v;
    char num[16];
    for (i = 0; i < 6; i++)
        if (strcmp(s, names[i]) == 0) {
            e->type = (int)i + T_I32;
            return 0;
        }
    if (strcmp(s, "u8") == 0) {
        e->type = T_U8;
        return 0;
    }
    if (n < 6 || n > 10 || (strncmp(s, "cstr<", 5) != 0 && strncmp(s, "gstr<", 5) != 0) ||
        s[n - 1] != '>')
        return -1;
    memcpy(num, s + 5, n - 6);
    num[n - 6] = 0;
    if (parse_dec(num, 4096, &v) != 0 || v == 0)
        return -1;
    e->type = s[0] == 'c' ? T_CSTR : T_GSTR;
    e->type_len = (uint32_t)v;
    return 0;
}

static int parse_double(const char *s, double *out)
{
    char *end;
    double v;
    if (!*s || strlen(s) > 64)
        return -1;
    errno = 0;
    v = strtod(s, &end);
    if (*end || errno != 0 || !isfinite(v))
        return -1;
    *out = v;
    return 0;
}

static int parse_check(char **tok, tent *e, int is_hook)
{
    uint64_t len;
    if (!is_hook && (parse_hex32(tok[0], &e->check_addr) != 0 || e->check_addr == 0))
        return -1;
    if (parse_dec(tok[1], 4096, &len) != 0 || len == 0)
        return -1;
    e->check_len = (uint32_t)len;
    if ((uint64_t)e->check_addr + len > UINT64_C(0x100000000))
        return -1;
    return parse_sha(tok[2], e->check);
}

static unsigned operand_size(const tent *e)
{
    return e->kind == K_NUM ? (e->type == T_I8 ? 1u : 4u) : e->steal;
}

static int overlaps(const tent *a, const tent *b)
{
    unsigned na = operand_size(a), nb = operand_size(b);
    return (a->kind == K_NUM || b->kind == K_NUM) && na && nb &&
           a->addr < (uint64_t)b->addr + nb && b->addr < (uint64_t)a->addr + na;
}

static int parse_entry(const char *key, char **tok, int ntok, tent *e, const char **why)
{
    uint64_t v;
    *why = "wrong number of fields";
    if (strcmp(key, "hook") == 0) {
        if (ntok != 8)
            return -1;
        *why = "bad kind (detour or call)";
        if (strcmp(tok[1], "detour") == 0)
            e->kind = K_DETOUR;
        else if (strcmp(tok[1], "call") == 0)
            e->kind = K_CALL;
        else
            return -1;
        *why = "bad address";
        if (parse_hex32(tok[2], &e->addr) != 0 || e->addr == 0)
            return -1;
        *why = "bad convention";
        if (parse_conv(tok[3], e) != 0)
            return -1;
        *why = "bad argument bytes (0-256, multiple of 4)";
        if (parse_dec(tok[4], 256, &v) != 0 || v % 4 != 0)
            return -1;
        e->arg_bytes = (unsigned)v;
        if (e->kind == K_DETOUR) {
            *why = "bad steal length (5-32)";
            if (parse_dec(tok[5], 32, &v) != 0 || v < 5)
                return -1;
            e->steal = (unsigned)v;
        } else {
            *why = "steal must be - or 0 for a call";
            if (strcmp(tok[5], "-") != 0 && strcmp(tok[5], "0") != 0)
                return -1;
        }
        e->check_addr = e->addr;
        *why = "bad check (length 1-4096, 64 hex digits)";
        if (parse_check(tok + 5, e, 1) != 0)
            return -1;
        *why = "check length shorter than the steal length";
        if (e->check_len < e->steal)
            return -1;
        return 0;
    }
    if (strcmp(key, "num") == 0) {
        if (ntok != 9)
            return -1;
        e->kind = K_NUM;
        *why = "bad number location or type";
        if (!strcmp(tok[2], "i8"))
            e->type = T_I8;
        else if (parse_type(tok[2], e))
            return -1;
        if (!strcmp(tok[1], "here") && (e->type == T_I8 || e->type == T_I32 || e->type == T_F32))
            e->mode = NUM_HERE;
        else if (!strcmp(tok[1], "cell") && (e->type == T_F32 || e->type == T_F64))
            e->mode = NUM_CELL;
        else if (!strcmp(tok[1], "live") && e->type == T_I32)
            e->mode = NUM_LIVE;
        else
            return -1;
        *why = "bad operand address";
        if (parse_hex32(tok[3], &e->addr) || !e->addr ||
            (uint64_t)e->addr + operand_size(e) > UINT64_C(0x100000000))
            return -1;
        *why = "bad factor or addend";
        if (parse_double(tok[4], &e->min) || parse_double(tok[5], &e->max))
            return -1;
        *why = "bad check";
        if (parse_check(tok + 6, e, 0))
            return -1;
        *why = "check does not cover the operand";
        if (e->mode != NUM_LIVE && (e->addr < e->check_addr ||
            (uint64_t)e->addr + operand_size(e) > (uint64_t)e->check_addr + e->check_len))
            return -1;
        return 0;
    }
    if (strcmp(key, "field") == 0) {
        if (ntok != 3)
            return -1;
        e->kind = K_FIELD;
        *why = "bad offset (0-0xfffff)";
        if (parse_u32(tok[1], 0xFFFFF, &e->addr) != 0)
            return -1;
        *why = "bad type";
        return parse_type(tok[2], e);
    }
    if (strcmp(key, "data") == 0 || strcmp(key, "gd") == 0) {
        int gd = key[0] == 'g';
        if (ntok != (gd ? 8 : 7))
            return -1;
        e->kind = gd ? K_GD : K_DATA;
        *why = "bad address";
        if (parse_hex32(tok[1], &e->addr) != 0 || e->addr == 0)
            return -1;
        *why = "bad type";
        if (parse_type(tok[2], e) != 0)
            return -1;
        if (gd) {
            *why = "bad min or max";
            if (parse_double(tok[3], &e->min) != 0 || parse_double(tok[4], &e->max) != 0 ||
                e->min > e->max)
                return -1;
            e->writable = 1;
        } else {
            *why = "bad access (r or rw)";
            if (strcmp(tok[3], "rw") == 0)
                e->writable = 1;
            else if (strcmp(tok[3], "r") != 0)
                return -1;
        }
        *why = "bad check (address, length 1-4096, 64 hex digits)";
        return parse_check(tok + (gd ? 5 : 4), e, 0);
    }
    *why = "unknown key";
    return -1;
}

static int tokenize(char *v, char **tok)
{
    int n = 0;
    for (;;) {
        while (*v == ' ' || *v == '\t')
            *v++ = 0;
        if (!*v)
            return n;
        if (n == TBL_TOKENS)
            return -1;
        tok[n++] = v;
        while (*v && *v != ' ' && *v != '\t')
            v++;
    }
}

static const char *parse_sites(ttab *t, char **tok, int ntok, int line)
{
    tsite s = {.line = line, .id = "site."};
    char *reg = strchr(tok[0], ':');
    if (ntok < 2)
        return "missing site address";
    if (reg) {
        *reg++ = 0;
        if (strcmp(reg, "ebp") && strcmp(reg, "esi") && strcmp(reg, "edi") && strcmp(reg, "ebx"))
            return "bad site register";
        strcpy(s.reg, reg);
    }
    if (!*tok[0] || strlen(tok[0]) > TBL_ID_MAX - 5 ||
        tok[0][strspn(tok[0], "abcdefghijklmnopqrstuvwxyz_")])
        return "bad site kind";
    strcpy(s.id + 5, tok[0]);
    for (int i = 1; i < ntok; ++i) {
        if (parse_hex32(tok[i], &s.addr) || !s.addr)
            return "bad site address";
        if (t->nsites == TBL_ENTRIES_MAX)
            return "too many sites";
        if (t->nsites == t->site_cap) {
            size_t cap = t->site_cap ? t->site_cap * 2 : 16;
            tsite *sites = realloc(t->sites, cap * sizeof *sites);
            if (!sites)
                return "out of memory";
            t->sites = sites;
            t->site_cap = cap;
        }
        t->sites[t->nsites++] = s;
    }
    return NULL;
}

static int site_order(const void *a, const void *b)
{
    const tsite *x = a, *y = b;
    return (x->addr > y->addr) - (x->addr < y->addr);
}

static int add_entry(ttab *t, tent e, char *err, size_t errlen)
{
    for (size_t i = 0; i < t->n; i++) {
        if (strcmp(t->e[i].id, e.id) == 0)
            return tbl_err(err, errlen, t->name, e.line, "duplicate id %s", e.id);
        if (overlaps(&t->e[i], &e))
            return tbl_err(err, errlen, t->name, e.line, "%s overlaps %s", e.id, t->e[i].id);
    }
    if (t->n == TBL_ENTRIES_MAX)
        return tbl_err(err, errlen, t->name, e.line, "more than %d entries", TBL_ENTRIES_MAX);
    if (t->n == t->cap) {
        size_t cap = t->cap ? t->cap * 2 : 16;
        tent *ne = realloc(t->e, cap * sizeof *ne);
        if (!ne)
            return tbl_err(err, errlen, t->name, e.line, "out of memory");
        t->e = ne;
        t->cap = cap;
    }
    t->e[t->n++] = e;
    return 0;
}

int tbl_parse(const char *name, const char *buf, size_t len, ttab *t, char *err, size_t errlen)
{
    size_t pos = 0;
    int line = 0;
    memset(t, 0, sizeof *t);
    if (strlen(name) >= sizeof t->name)
        return tbl_err(err, errlen, name, 0, "file name too long");
    memcpy(t->name, name, strlen(name) + 1);
    if (len > TBL_FILE_MAX)
        return tbl_err(err, errlen, name, 0, "file larger than 4 MiB");
    if (len >= 3 && memcmp(buf, "\xEF\xBB\xBF", 3) == 0)
        pos = 3;
    while (pos < len) {
        char ln[TBL_LINE_MAX + 1], *p, *key, *val, *tok[TBL_TOKENS];
        size_t n = 0, kl;
        int ntok;
        line++;
        while (pos + n < len && buf[pos + n] != '\n')
            n++;
        if (n > 0 && buf[pos + n - 1] == '\r' && pos + n < len)
            n--;
        if (n > TBL_LINE_MAX)
            return tbl_err(err, errlen, name, line, "line longer than %d bytes", TBL_LINE_MAX);
        memcpy(ln, buf + pos, n);
        ln[n] = 0;
        pos += n;
        if (pos < len && buf[pos] == '\r')
            pos++;
        if (pos < len && buf[pos] == '\n')
            pos++;
        for (kl = 0; kl < n; kl++) {
            unsigned char c = (unsigned char)ln[kl];
            if ((c < 0x20 && c != '\t') || c >= 0x7F)
                return tbl_err(err, errlen, name, line, "control or non-ASCII byte 0x%02x", c);
        }
        p = ln;
        while (*p == ' ' || *p == '\t')
            p++;
        if (!*p || *p == '#')
            continue;
        key = p;
        if (!(*p >= 'a' && *p <= 'z'))
            return tbl_err(err, errlen, name, line, "expected key = value");
        while (is_id_char((unsigned char)*p))
            p++;
        kl = (size_t)(p - key);
        while (*p == ' ' || *p == '\t')
            p++;
        if (*p != '=' || kl > 32)
            return tbl_err(err, errlen, name, line, "expected key = value");
        key[kl] = 0;
        val = p + 1;
        ntok = tokenize(val, tok);
        if (ntok <= 0)
            return tbl_err(err, errlen, name, line, "missing or too many values");
        if (strcmp(key, "format") == 0 || strcmp(key, "build") == 0 ||
            strcmp(key, "exe_sha256") == 0) {
            uint64_t v;
            int *have = key[0] == 'f' ? &t->have_format : key[0] == 'b' ? &t->have_build : &t->have_hash;
            if (*have)
                return tbl_err(err, errlen, name, line, "%s given twice", key);
            *have = 1;
            if (ntok != 1)
                return tbl_err(err, errlen, name, line, "%s takes one value", key);
            if (key[0] == 'f' && strcmp(tok[0], "1") != 0)
                return tbl_err(err, errlen, name, line, "format must be 1");
            if (key[0] == 'b') {
                if (parse_dec(tok[0], 0xFFFFFFFFu, &v) != 0)
                    return tbl_err(err, errlen, name, line, "bad build number");
                t->build = (uint32_t)v;
            }
            if (key[0] == 'e' && parse_sha(tok[0], t->hash) != 0)
                return tbl_err(err, errlen, name, line, "exe_sha256 must be 64 hex digits");
        } else if (!strcmp(key, "site")) {
            const char *why = parse_sites(t, tok, ntok, line);
            if (why)
                return tbl_err(err, errlen, name, line, "%s", why);
        } else {
            tent e;
            const char *why;
            int alias = !strcmp(key, "hook") && ntok == 10 && !strcmp(tok[8], "call");
            memset(&e, 0, sizeof e);
            e.line = line;
            if (!valid_id(tok[0], 0) || (alias && !valid_id(tok[9], 0)))
                return tbl_err(err, errlen, name, line, "bad id");
            memcpy(e.id, tok[0], strlen(tok[0]) + 1);
            if (parse_entry(key, tok, alias ? 8 : ntok, &e, &why) != 0)
                return tbl_err(err, errlen, name, line, "%s: %s", e.id, why);
            if (add_entry(t, e, err, errlen))
                return -1;
            if (alias) {
                e.kind = K_CALL;
                e.steal = 0;
                memcpy(e.id, tok[9], strlen(tok[9]) + 1);
                if (add_entry(t, e, err, errlen))
                    return -1;
            }
        }
    }
    if (!t->have_format || !t->have_build || !t->have_hash)
        return tbl_err(err, errlen, name, line, "format, build and exe_sha256 are required");
    if (t->nsites)
        qsort(t->sites, t->nsites, sizeof *t->sites, site_order);
    for (size_t i = 1; i < t->nsites; ++i)
        if (t->sites[i - 1].addr == t->sites[i].addr)
            return tbl_err(err, errlen, name, t->sites[i].line, "duplicate site address 0x%x",
                           (unsigned)t->sites[i].addr);
    return 0;
}

void tbl_free(ttab *t)
{
    free(t->e);
    free(t->sites);
    memset(t, 0, sizeof *t);
}

int tbl_prov_load(const char *buf, size_t len, tprov *p, char *err, size_t errlen)
{
    size_t pos = 0;
    int line = 0;
    memset(p, 0, sizeof *p);
    if (len > TBL_FILE_MAX)
        return tbl_err(err, errlen, "PROVENANCE.md", 0, "file larger than 4 MiB");
    while (pos < len) {
        size_t n = 0, cells = 0, filled = 0;
        const char *l = buf + pos, *c, *end;
        char first[TBL_ID_MAX + 1];
        size_t fl = 0;
        int is_sep = 1;
        line++;
        while (pos + n < len && buf[pos + n] != '\n')
            n++;
        pos += n + (pos + n < len);
        end = l + n;
        while (l < end && (*l == ' ' || *l == '\t'))
            l++;
        if (l == end || *l != '|')
            continue;
        first[0] = 0;
        c = l + 1;
        while (c < end) {
            const char *s = c, *e2;
            while (c < end && *c != '|') {
                if (*c == '\\' && c + 1 < end)
                    c++;
                c++;
            }
            if (c == end)
                break;
            e2 = c;
            while (s < e2 && (*s == ' ' || *s == '\t' || *s == '`'))
                s++;
            while (e2 > s && (e2[-1] == ' ' || e2[-1] == '\t' || e2[-1] == '`' || e2[-1] == '\r'))
                e2--;
            if (cells == 0) {
                fl = (size_t)(e2 - s);
                if (fl <= TBL_ID_MAX) {
                    memcpy(first, s, fl);
                    first[fl] = 0;
                }
            }
            if (cells < 5 && e2 > s)
                filled++;
            while (s < e2) {
                if (*s != '-' && *s != ':')
                    is_sep = 0;
                s++;
            }
            cells++;
            c++;
        }
        if (is_sep || cells < 5 || filled < 5 || fl > TBL_ID_MAX)
            continue;
        if (!valid_id(first, 1))
            continue;
        if (p->n == TBL_PROV_MAX)
            return tbl_err(err, errlen, "PROVENANCE.md", line, "too many rows");
        if (p->n == p->cap) {
            size_t cap = p->cap ? p->cap * 2 : 16;
            char (*ni)[TBL_ID_MAX + 1] = realloc(p->id, cap * sizeof *ni);
            if (!ni)
                return tbl_err(err, errlen, "PROVENANCE.md", line, "out of memory");
            p->id = ni;
            p->cap = cap;
        }
        memcpy(p->id[p->n++], first, fl + 1);
    }
    return 0;
}

void tbl_prov_free(tprov *p)
{
    free(p->id);
    p->id = NULL;
    p->n = 0;
}

int tbl_prov_check(const ttab *t, const tprov *p, char *err, size_t errlen)
{
    size_t i, j;
    for (i = 0; i < t->n + t->nsites; i++) {
        const char *id = i < t->n ? t->e[i].id : t->sites[i - t->n].id;
        int line = i < t->n ? t->e[i].line : t->sites[i - t->n].line;
        int num = i < t->n && t->e[i].kind == K_NUM;
        for (j = 0; j < p->n; j++) {
            size_t len = strlen(p->id[j]);
            if (strcmp(p->id[j], id) == 0 ||
                (num && p->id[j][len - 1] == '*' && !strncmp(p->id[j], id, len - 1)))
                break;
        }
        if (j == p->n)
            return tbl_err(err, errlen, t->name, line, "%s has no provenance row", id);
    }
    return 0;
}

static void emit_bytes(FILE *f, const uint8_t *b)
{
    int i;
    fputc('{', f);
    for (i = 0; i < 32; i++)
        fprintf(f, "%s0x%02x", i ? "," : "", b[i]);
    fputc('}', f);
}

int tbl_emit(FILE *f, const ttab *tabs, size_t n)
{
    size_t i, j;
    fprintf(f, "#include \"nx_addr.h\"\n\n");
    for (i = 0; i < n; i++) {
        fprintf(f, "static const nx_addr_entry nx_e%u[%u] = {\n", (unsigned)i,
                (unsigned)(tabs[i].n ? tabs[i].n : 1));
        for (j = 0; j < tabs[i].n; j++) {
            const tent *e = &tabs[i].e[j];
            fprintf(f, "    {\"%s\", %d, %d, %d, %d, ", e->id, e->kind, e->conv, e->type, e->writable);
            if (e->conv == C_CUSTOM)
                fprintf(f, "\"%s\", ", e->custom);
            else
                fprintf(f, "0, ");
            fprintf(f, "0x%08xu, 0x%08xu, %uu, %u, %u, %uu, %.17g, %.17g, ", (unsigned)e->addr,
                    (unsigned)e->check_addr, (unsigned)e->check_len, e->arg_bytes, e->steal,
                    (unsigned)e->type_len, e->min, e->max);
            emit_bytes(f, e->check);
            fprintf(f, ", %d},\n", e->mode);
        }
        if (!tabs[i].n)
            fprintf(f, "    {\"\", 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, {0}, 0},\n");
        fprintf(f, "};\n\n");
        if (tabs[i].nsites) {
            fprintf(f, "static const nx_addr_site nx_s%u[] = {\n", (unsigned)i);
            for (j = 0; j < tabs[i].nsites; ++j) {
                const tsite *s = &tabs[i].sites[j];
                fprintf(f, "    {0x%08xu, \"%s\", \"%s\"},\n", (unsigned)s->addr, s->id + 5, s->reg);
            }
            fprintf(f, "};\n\n");
        }
    }
    fprintf(f, "const nx_addr_table nx_addr_tables[%u] = {\n", (unsigned)(n ? n : 1));
    for (i = 0; i < n; i++) {
        fprintf(f, "    {\"%s\", %uu, ", tabs[i].name, (unsigned)tabs[i].build);
        emit_bytes(f, tabs[i].hash);
        fprintf(f, ", nx_e%u, %u, ", (unsigned)i, (unsigned)tabs[i].n);
        if (tabs[i].nsites)
            fprintf(f, "nx_s%u, %u},\n", (unsigned)i, (unsigned)tabs[i].nsites);
        else
            fprintf(f, "0, 0},\n");
    }
    if (!n)
        fprintf(f, "    {\"none\", 0, {0}, 0, 0, 0, 0},\n");
    fprintf(f, "};\n\nconst size_t nx_addr_ntables = %u;\n", (unsigned)n);
    return ferror(f) ? -1 : 0;
}

#ifndef TBL2C_NO_MAIN
static char *read_file(const char *path, size_t *len)
{
    FILE *f = fopen(path, "rb");
    char *buf;
    size_t n = 0;
    if (!f)
        return NULL;
    buf = malloc(TBL_FILE_MAX + 1);
    if (buf)
        n = fread(buf, 1, TBL_FILE_MAX + 1, f);
    if (!buf || ferror(f)) {
        free(buf);
        fclose(f);
        return NULL;
    }
    fclose(f);
    *len = n;
    return buf;
}

static const char *base_name(const char *p)
{
    const char *s = strrchr(p, '/');
    return s ? s + 1 : p;
}

static int valid_name(const char *s)
{
    size_t i, n = strlen(s);
    if (n == 0 || n > 60)
        return 0;
    for (i = 0; i < n; i++)
        if (!is_id_char((unsigned char)s[i]) && !(s[i] >= 'A' && s[i] <= 'Z') && s[i] != '.' &&
            s[i] != '-')
            return 0;
    return 1;
}

int main(int argc, char **argv)
{
    const char *out = NULL, *provp = NULL;
    char err[512], tmp[4096];
    ttab *tabs;
    tprov prov;
    size_t ntab = 0, i, j;
    int a, rc = 1;
    FILE *f;
    memset(&prov, 0, sizeof prov);
    for (a = 1; a < argc && argv[a][0] == '-'; a++) {
        if (strcmp(argv[a], "-o") == 0 && a + 1 < argc)
            out = argv[++a];
        else if (strcmp(argv[a], "-p") == 0 && a + 1 < argc)
            provp = argv[++a];
        else
            break;
    }
    if (!out) {
        fprintf(stderr, "usage: tbl2c -o out.c [-p PROVENANCE.md] table.tbl...\n");
        return 2;
    }
    tabs = calloc((size_t)(argc - a) + 1, sizeof *tabs);
    if (!tabs)
        return 1;
    if (a < argc) {
        size_t plen;
        char *pbuf = provp ? read_file(provp, &plen) : NULL;
        if (!pbuf) {
            fprintf(stderr, "tbl2c: cannot read provenance file %s\n", provp ? provp : "(none given)");
            goto done;
        }
        if (tbl_prov_load(pbuf, plen, &prov, err, sizeof err) != 0) {
            fprintf(stderr, "tbl2c: %s\n", err);
            free(pbuf);
            goto done;
        }
        free(pbuf);
    }
    for (; a < argc; a++) {
        size_t len;
        char *buf = read_file(argv[a], &len);
        const char *bn = base_name(argv[a]);
        if (!buf) {
            fprintf(stderr, "tbl2c: cannot read %s\n", argv[a]);
            goto done;
        }
        if (!valid_name(bn)) {
            fprintf(stderr, "tbl2c: bad table file name %s\n", argv[a]);
            free(buf);
            goto done;
        }
        if (tbl_parse(bn, buf, len, &tabs[ntab], err, sizeof err) != 0 ||
            tbl_prov_check(&tabs[ntab], &prov, err, sizeof err) != 0) {
            fprintf(stderr, "tbl2c: %s\n", err);
            free(buf);
            ntab++;
            goto done;
        }
        free(buf);
        for (j = 0; j < ntab; j++)
            if (memcmp(tabs[j].hash, tabs[ntab].hash, 32) == 0) {
                fprintf(stderr, "tbl2c: %s and %s have the same exe_sha256\n", tabs[j].name,
                        tabs[ntab].name);
                ntab++;
                goto done;
            }
        ntab++;
    }
    if ((size_t)snprintf(tmp, sizeof tmp, "%s.tmp", out) >= sizeof tmp)
        goto done;
    f = fopen(tmp, "w");
    if (!f) {
        fprintf(stderr, "tbl2c: cannot write %s\n", tmp);
        goto done;
    }
    if (tbl_emit(f, tabs, ntab) != 0 || fclose(f) != 0 || rename(tmp, out) != 0) {
        fprintf(stderr, "tbl2c: write failed for %s\n", out);
        remove(tmp);
        goto done;
    }
    rc = 0;
done:
    for (i = 0; i < ntab; i++)
        tbl_free(&tabs[i]);
    free(tabs);
    tbl_prov_free(&prov);
    return rc;
}
#endif
