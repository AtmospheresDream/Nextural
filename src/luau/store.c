#include "luau_int.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

enum { V_FALSE = 1, V_TRUE = 2, V_NUMBER = 3, V_STRING = 4, V_TABLE = 5 };

static void put_u16(unsigned char *p, uint32_t v)
{
    p[0] = (unsigned char)v;
    p[1] = (unsigned char)(v >> 8);
}

static void put_u32(unsigned char *p, uint32_t v)
{
    put_u16(p, v & 0xFFFFu);
    put_u16(p + 2, v >> 16);
}

static uint32_t get_u16(const unsigned char *p)
{
    return (uint32_t)p[0] | (uint32_t)p[1] << 8;
}

static uint32_t get_u32(const unsigned char *p)
{
    return get_u16(p) | get_u16(p + 2) << 16;
}

static void put_f64(unsigned char *p, double d)
{
    uint64_t u;
    int i;
    memcpy(&u, &d, sizeof u);
    for (i = 0; i < 8; i++)
        p[i] = (unsigned char)(u >> (8 * i));
}

static double get_f64(const unsigned char *p)
{
    uint64_t u = 0;
    double d;
    int i;
    for (i = 0; i < 8; i++)
        u |= (uint64_t)p[i] << (8 * i);
    memcpy(&d, &u, sizeof d);
    return d;
}

static size_t scalar_size(lua_State *L, int idx, int key)
{
    size_t len;
    switch (lua_type(L, idx)) {
    case LUA_TBOOLEAN:
        return key ? 0 : 1;
    case LUA_TNUMBER:
        return nx_finite(lua_tonumber(L, idx)) ? 9 : 0;
    case LUA_TSTRING:
        lua_tolstring(L, idx, &len);
        return len <= NX_LUAU_STORE_VALUE_MAX ? 5 + len : NX_LUAU_STORE_VALUE_MAX + 1;
    default:
        return 0;
    }
}

static size_t value_size(lua_State *L, int idx, const char **why)
{
    size_t total = 3, n = 0;
    if (lua_type(L, idx) != LUA_TTABLE) {
        size_t s = scalar_size(L, idx, 0);
        if (!s)
            *why = "value must be a boolean, finite number, string or flat table";
        return s;
    }
    lua_pushnil(L);
    while (lua_next(L, idx) != 0) {
        size_t ks = scalar_size(L, -2, 1), vs = scalar_size(L, -1, 0);
        if (!ks || !vs || ++n > NX_LUAU_STORE_TABLE_MAX) {
            lua_pop(L, 2);
            *why = n > NX_LUAU_STORE_TABLE_MAX ? "table has over 256 entries"
                                               : "table keys must be strings or finite numbers, "
                                                 "values booleans, finite numbers or strings";
            return 0;
        }
        total += ks + vs;
        lua_pop(L, 1);
        if (total > NX_LUAU_STORE_VALUE_MAX) {
            lua_pop(L, 1);
            *why = "value over 16 KiB";
            return 0;
        }
    }
    return total;
}

static unsigned char *write_scalar(lua_State *L, int idx, unsigned char *p)
{
    size_t len;
    const char *s;
    switch (lua_type(L, idx)) {
    case LUA_TBOOLEAN:
        *p++ = lua_toboolean(L, idx) ? V_TRUE : V_FALSE;
        return p;
    case LUA_TNUMBER:
        *p++ = V_NUMBER;
        put_f64(p, lua_tonumber(L, idx));
        return p + 8;
    default:
        s = lua_tolstring(L, idx, &len);
        *p++ = V_STRING;
        put_u32(p, (uint32_t)len);
        memcpy(p + 4, s, len);
        return p + 4 + len;
    }
}

static void write_value(lua_State *L, int idx, unsigned char *p)
{
    uint32_t n = 0;
    unsigned char *cnt;
    if (lua_type(L, idx) != LUA_TTABLE) {
        write_scalar(L, idx, p);
        return;
    }
    *p++ = V_TABLE;
    cnt = p;
    p += 2;
    lua_pushnil(L);
    while (lua_next(L, idx) != 0) {
        p = write_scalar(L, -2, p);
        p = write_scalar(L, -1, p);
        n++;
        lua_pop(L, 1);
    }
    put_u16(cnt, n);
}

static size_t parse_scalar(const unsigned char *p, size_t left, int key)
{
    double d;
    uint32_t len;
    if (left < 1)
        return 0;
    switch (p[0]) {
    case V_FALSE:
    case V_TRUE:
        return key ? 0 : 1;
    case V_NUMBER:
        if (left < 9)
            return 0;
        d = get_f64(p + 1);
        return nx_finite(d) ? 9 : 0;
    case V_STRING:
        if (left < 5)
            return 0;
        len = get_u32(p + 1);
        return len <= NX_LUAU_STORE_VALUE_MAX && (size_t)len <= left - 5 ? 5 + (size_t)len : 0;
    default:
        return 0;
    }
}

static size_t parse_value(const unsigned char *p, size_t left)
{
    size_t used = 3;
    uint32_t n, i;
    if (left >= 1 && p[0] != V_TABLE)
        return parse_scalar(p, left, 0);
    if (left < 3)
        return 0;
    n = get_u16(p + 1);
    if (n > NX_LUAU_STORE_TABLE_MAX)
        return 0;
    for (i = 0; i < n; i++) {
        size_t k = parse_scalar(p + used, left - used, 1), v;
        if (!k)
            return 0;
        used += k;
        v = parse_scalar(p + used, left - used, 0);
        if (!v)
            return 0;
        used += v;
    }
    return used;
}

static size_t push_scalar(lua_State *L, const unsigned char *p)
{
    uint32_t len;
    switch (p[0]) {
    case V_FALSE:
    case V_TRUE:
        lua_pushboolean(L, p[0] == V_TRUE);
        return 1;
    case V_NUMBER:
        lua_pushnumber(L, get_f64(p + 1));
        return 9;
    default:
        len = get_u32(p + 1);
        lua_pushlstring(L, (const char *)p + 5, len);
        return 5 + (size_t)len;
    }
}

static void push_value(lua_State *L, const unsigned char *p)
{
    uint32_t n, i;
    size_t o = 3;
    if (p[0] != V_TABLE) {
        push_scalar(L, p);
        return;
    }
    n = get_u16(p + 1);
    lua_createtable(L, 0, (int)n);
    for (i = 0; i < n; i++) {
        o += push_scalar(L, p + o);
        o += push_scalar(L, p + o);
        lua_rawset(L, -3);
    }
}

static int find_key(const nx_store *s, const char *k, size_t kl, size_t *pos)
{
    size_t lo = 0, hi = s->n;
    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;
        const nx_store_entry *e = &s->e[mid];
        size_t c = e->klen < kl ? e->klen : kl;
        int r = memcmp(e->key, k, c);
        if (r == 0)
            r = e->klen < kl ? -1 : e->klen > kl ? 1 : 0;
        if (r == 0) {
            *pos = mid;
            return 1;
        }
        if (r < 0)
            lo = mid + 1;
        else
            hi = mid;
    }
    *pos = lo;
    return 0;
}

static uint64_t entry_bytes(const nx_store_entry *e)
{
    return 1u + e->klen + (uint64_t)e->vlen;
}

static void remove_at(nx_store *s, size_t pos)
{
    s->bytes -= entry_bytes(&s->e[pos]);
    free(s->e[pos].val);
    memmove(&s->e[pos], &s->e[pos + 1], (s->n - pos - 1) * sizeof *s->e);
    s->n--;
    if (!s->n)
        s->bytes = 0;
}

static const char *store_put(nx_store *s, const char *k, size_t kl, unsigned char *val,
                             uint32_t vlen)
{
    size_t pos;
    int found = find_key(s, k, kl, &pos);
    uint64_t base = s->n ? s->bytes : 8u, add = 1u + kl + (uint64_t)vlen;
    if (found)
        base -= entry_bytes(&s->e[pos]);
    if (base + add > NX_LUAU_STORE_TOTAL_MAX)
        return "store over 256 KiB";
    if (!found && s->n >= NX_LUAU_STORE_ENTRIES_MAX)
        return "store has 4096 entries";
    if (found) {
        free(s->e[pos].val);
    } else {
        if (s->n == s->cap) {
            size_t nc = s->cap ? s->cap * 2 : 16;
            nx_store_entry *ne = (nx_store_entry *)realloc(s->e, nc * sizeof *ne);
            if (!ne)
                return "out of memory";
            s->e = ne;
            s->cap = nc;
        }
        memmove(&s->e[pos + 1], &s->e[pos], (s->n - pos) * sizeof *s->e);
        s->n++;
        s->e[pos].klen = (uint8_t)kl;
        memcpy(s->e[pos].key, k, kl);
    }
    s->e[pos].val = val;
    s->e[pos].vlen = vlen;
    s->bytes = base + add;
    return NULL;
}

static int key_ok(const char *k, size_t kl)
{
    return kl >= 1 && kl <= NX_LUAU_STORE_KEY_MAX && !memchr(k, 0, kl) && nx_utf8_ok(k, kl);
}

static const char *check_key(lua_State *L, int arg, size_t *kl)
{
    const char *k = luaL_checklstring(L, arg, kl);
    if (!key_ok(k, *kl))
        luaL_argerrorL(L, arg, "key must be 1-64 bytes of UTF-8 without a zero byte");
    return k;
}

static int s_get(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    size_t kl, pos;
    const char *k = check_key(L, 1, &kl);
    if (!nx_api_enter(L, m) || !find_key(&m->store, k, kl, &pos)) {
        lua_pushnil(L);
        return 1;
    }
    push_value(L, m->store.e[pos].val);
    return 1;
}

static int s_set(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    size_t kl, sz;
    const char *k = check_key(L, 1, &kl), *why = NULL;
    unsigned char *val;
    luaL_checkany(L, 2);
    lua_settop(L, 2);
    if (!nx_api_enter(L, m)) {
        lua_pushboolean(L, 0);
        lua_pushliteral(L, "API call limit reached");
        return 2;
    }
    sz = value_size(L, 2, &why);
    if (!sz || sz > NX_LUAU_STORE_VALUE_MAX) {
        lua_pushboolean(L, 0);
        lua_pushstring(L, why ? why : "value over 16 KiB");
        return 2;
    }
    val = (unsigned char *)malloc(sz);
    if (!val) {
        lua_pushboolean(L, 0);
        lua_pushliteral(L, "out of memory");
        return 2;
    }
    write_value(L, 2, val);
    why = store_put(&m->store, k, kl, val, (uint32_t)sz);
    if (why) {
        free(val);
        lua_pushboolean(L, 0);
        lua_pushstring(L, why);
        return 2;
    }
    lua_pushboolean(L, 1);
    return 1;
}

static int s_del(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    size_t kl, pos;
    const char *k = check_key(L, 1, &kl);
    if (nx_api_enter(L, m) && find_key(&m->store, k, kl, &pos))
        remove_at(&m->store, pos);
    return 0;
}

void nx_store_open(lua_State *L)
{
    lua_createtable(L, 0, 3);
    lua_pushcfunction(L, s_get, "get");
    lua_setfield(L, -2, "get");
    lua_pushcfunction(L, s_set, "set");
    lua_setfield(L, -2, "set");
    lua_pushcfunction(L, s_del, "del");
    lua_setfield(L, -2, "del");
}

void nx_store_free(nx_store *s)
{
    size_t i;
    for (i = 0; i < s->n; i++)
        free(s->e[i].val);
    free(s->e);
    memset(s, 0, sizeof *s);
}

void nx_luau_store_clear(nx_luau *h, size_t mod)
{
    if (h && mod < h->nmods)
        nx_store_free(&h->mods[mod].store);
}

int nx_luau_store_export(const nx_luau *h, size_t mod, unsigned char **buf, size_t *len)
{
    const nx_store *s;
    unsigned char *p, *o;
    size_t i, total;
    if (!h || mod >= h->nmods || !buf || !len)
        return 0;
    s = &h->mods[mod].store;
    total = 8;
    for (i = 0; i < s->n; i++)
        total += (size_t)entry_bytes(&s->e[i]);
    p = (unsigned char *)malloc(total);
    if (!p)
        return 0;
    memcpy(p, "NXS1", 4);
    put_u32(p + 4, (uint32_t)s->n);
    o = p + 8;
    for (i = 0; i < s->n; i++) {
        *o++ = s->e[i].klen;
        memcpy(o, s->e[i].key, s->e[i].klen);
        o += s->e[i].klen;
        memcpy(o, s->e[i].val, s->e[i].vlen);
        o += s->e[i].vlen;
    }
    *buf = p;
    *len = total;
    return 1;
}

int nx_luau_store_import(nx_luau *h, size_t mod, const unsigned char *buf, size_t len)
{
    nx_store fresh;
    uint32_t count, i;
    size_t o = 8;
    if (!h || mod >= h->nmods)
        return 0;
    memset(&fresh, 0, sizeof fresh);
    if (!buf || len < 8 || len > NX_LUAU_STORE_TOTAL_MAX || memcmp(buf, "NXS1", 4) != 0)
        return 0;
    count = get_u32(buf + 4);
    if (count > NX_LUAU_STORE_ENTRIES_MAX)
        return 0;
    for (i = 0; i < count; i++) {
        size_t kl, vl;
        unsigned char *val;
        if (o >= len)
            goto bad;
        kl = buf[o++];
        if (kl > len - o || !key_ok((const char *)buf + o, kl))
            goto bad;
        vl = parse_value(buf + o + kl, len - o - kl);
        if (!vl || vl > NX_LUAU_STORE_VALUE_MAX)
            goto bad;
        val = (unsigned char *)malloc(vl);
        if (!val)
            goto bad;
        memcpy(val, buf + o + kl, vl);
        if (store_put(&fresh, (const char *)buf + o, kl, val, (uint32_t)vl)) {
            free(val);
            goto bad;
        }
        o += kl + vl;
    }
    if (o != len)
        goto bad;
    nx_store_free(&h->mods[mod].store);
    h->mods[mod].store = fresh;
    return 1;
bad:
    nx_store_free(&fresh);
    return 0;
}
