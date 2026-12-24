#include "luau_int.h"
#include "nx_sha256.h"

#include <math.h>
#include <string.h>

static const char *const kept[] = {
    "string", "table", "math", "utf8", "bit32", "vector", "buffer", "coroutine",
    "assert", "error", "ipairs", "pairs", "next", "select", "type", "typeof",
    "tonumber", "rawequal", "rawget", "rawset", "rawlen", "setmetatable", "getmetatable",
    "pcall", "xpcall", "unpack", NULL};

const char *nx_safe_tostring(lua_State *L, int idx, size_t *len)
{
    if (idx < 0 && idx > LUA_REGISTRYINDEX)
        idx = lua_gettop(L) + idx + 1;
    if (luaL_callmeta(L, idx, "__tostring")) {
        if (lua_type(L, -1) != LUA_TSTRING && lua_type(L, -1) != LUA_TNUMBER)
            luaL_errorL(L, "'__tostring' must return a string");
        return lua_tolstring(L, -1, len);
    }
    switch (lua_type(L, idx)) {
    case LUA_TNIL:
    case LUA_TBOOLEAN:
    case LUA_TNUMBER:
    case LUA_TVECTOR:
    case LUA_TSTRING:
        return luaL_tolstring(L, idx, len);
    default:
        lua_pushstring(L, luaL_typename(L, idx));
        return lua_tolstring(L, -1, len);
    }
}

static int f_tostring(lua_State *L)
{
    luaL_checkany(L, 1);
    nx_safe_tostring(L, 1, NULL);
    return 1;
}

static int join_args(lua_State *L)
{
    int n = lua_gettop(L), i, parts = 0;
    size_t total = 0;
    luaL_checkstack(L, 4, "too many arguments");
    lua_pushliteral(L, "");
    parts = 1;
    for (i = 1; i <= n && total <= NX_LUAU_LOG_LINE_MAX; i++) {
        size_t l;
        if (i > 1) {
            lua_pushliteral(L, "\t");
            parts++;
            total++;
        }
        nx_safe_tostring(L, i, &l);
        parts++;
        total += l;
        if (parts >= 3) {
            lua_concat(L, parts);
            parts = 1;
        }
    }
    if (parts > 1)
        lua_concat(L, parts);
    return 1;
}

static int f_print(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    size_t len;
    const char *s;
    if (!nx_api_enter(L, m))
        return 0;
    join_args(L);
    s = lua_tolstring(L, -1, &len);
    nx_luau_log(m, "info", s, len);
    return 0;
}

static int f_collectgarbage(lua_State *L)
{
    size_t len;
    const char *o = luaL_optlstring(L, 1, "collect", &len);
    int kb, b;
    if (len != 5 || memcmp(o, "count", 5) != 0)
        luaL_errorL(L, "collectgarbage: only \"count\" is allowed");
    kb = lua_gc(L, LUA_GCCOUNT, 0);
    b = lua_gc(L, LUA_GCCOUNTB, 0);
    lua_pushnumber(L, kb + b / 1024.0);
    return 1;
}

static uint32_t rotl(uint32_t x, int k)
{
    return (x << k) | (x >> (32 - k));
}

static uint32_t rng_next(uint32_t *s)
{
    uint32_t r = rotl(s[1] * 5u, 7) * 9u, t = s[1] << 9;
    s[2] ^= s[0];
    s[3] ^= s[1];
    s[1] ^= s[2];
    s[0] ^= s[3];
    s[2] ^= t;
    s[3] = rotl(s[3], 11);
    return r;
}

void nx_rng_seed(nx_mod *m, uint64_t seed)
{
    nx_sha256_ctx c;
    uint8_t out[NX_SHA256_LEN], le[8];
    int i;
    for (i = 0; i < 8; i++)
        le[i] = (uint8_t)(seed >> (8 * i));
    nx_sha256_init(&c);
    nx_sha256_update(&c, m->id, strlen(m->id));
    nx_sha256_update(&c, "\0", 1);
    nx_sha256_update(&c, le, sizeof le);
    nx_sha256_final(&c, out);
    for (i = 0; i < 4; i++)
        m->rng[i] = (uint32_t)out[4 * i] | (uint32_t)out[4 * i + 1] << 8 |
                    (uint32_t)out[4 * i + 2] << 16 | (uint32_t)out[4 * i + 3] << 24;
    if (!(m->rng[0] | m->rng[1] | m->rng[2] | m->rng[3]))
        m->rng[0] = 1;
}

static int64_t check_int(lua_State *L, int arg)
{
    double d = luaL_checknumber(L, arg);
    if (!(d >= -2147483648.0 && d <= 2147483647.0))
        luaL_argerrorL(L, arg, "number out of range");
    return (int64_t)d;
}

static int f_random(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    int64_t lo, hi;
    uint64_t range, x, lim;
    switch (lua_gettop(L)) {
    case 0: {
        uint64_t a = rng_next(m->rng), b = rng_next(m->rng);
        lua_pushnumber(L, (double)(((a << 32) | b) >> 11) * (1.0 / 9007199254740992.0));
        return 1;
    }
    case 1:
        lo = 1;
        hi = check_int(L, 1);
        break;
    case 2:
        lo = check_int(L, 1);
        hi = check_int(L, 2);
        break;
    default:
        luaL_errorL(L, "wrong number of arguments");
    }
    if (lo > hi)
        luaL_argerrorL(L, lua_gettop(L), "interval is empty");
    range = (uint64_t)(hi - lo) + 1u;
    lim = (UINT64_C(1) << 32) - (UINT64_C(1) << 32) % range;
    do
        x = rng_next(m->rng);
    while (x >= lim);
    lua_pushnumber(L, (double)(lo + (int64_t)(x % range)));
    return 1;
}

static int f_randomseed(lua_State *L)
{
    (void)L;
    return 0;
}

static int call_wrapped(lua_State *L)
{
    lua_pushvalue(L, lua_upvalueindex(1));
    lua_insert(L, 1);
    lua_call(L, lua_gettop(L) - 1, LUA_MULTRET);
    return lua_gettop(L);
}

static int f_pattern(lua_State *L)
{
    size_t sl, pl;
    luaL_checklstring(L, 1, &sl);
    luaL_checklstring(L, 2, &pl);
    if (sl > NX_LUAU_PATTERN_SUBJECT_MAX)
        luaL_errorL(L, "subject string over %u bytes for pattern matching",
                    NX_LUAU_PATTERN_SUBJECT_MAX);
    if (pl > NX_LUAU_PATTERN_MAX)
        luaL_errorL(L, "pattern over %u bytes", NX_LUAU_PATTERN_MAX);
    return call_wrapped(L);
}

static int f_rep(lua_State *L)
{
    size_t l;
    double n;
    luaL_checklstring(L, 1, &l);
    n = luaL_checknumber(L, 2);
    if (l == 0 || !(n >= 1.0)) {
        lua_pushliteral(L, "");
        return 1;
    }
    if (n > (double)NX_LUAU_REP_MAX || (double)l * floor(n) > (double)NX_LUAU_REP_MAX)
        luaL_errorL(L, "string.rep result over %u bytes", NX_LUAU_REP_MAX);
    lua_settop(L, 2);
    lua_pushvalue(L, lua_upvalueindex(1));
    lua_insert(L, 1);
    lua_call(L, 2, 1);
    return 1;
}

static int f_format(lua_State *L)
{
    int n = lua_gettop(L), i;
    for (i = 2; i <= n; i++) {
        int t = lua_type(L, i);
        if (t != LUA_TNIL && t != LUA_TBOOLEAN && t != LUA_TNUMBER && t != LUA_TSTRING &&
            t != LUA_TVECTOR) {
            nx_safe_tostring(L, i, NULL);
            lua_replace(L, i);
        }
    }
    lua_pushvalue(L, lua_upvalueindex(1));
    lua_insert(L, 1);
    lua_call(L, n, LUA_MULTRET);
    return lua_gettop(L);
}

static int f_bulk(lua_State *L)
{
    uint64_t live = nx_mod_of(L)->live, ns = 0;
    size_t len;
    int i;
    for (i = 1; i <= lua_gettop(L); i++) {
        len = 0;
        if (lua_type(L, i) == LUA_TSTRING)
            lua_tolstring(L, i, &len);
        else if (lua_type(L, i) == LUA_TBUFFER)
            lua_tobuffer(L, i, &len);
        else if (lua_type(L, i) == LUA_TTABLE)
            ns += (uint64_t)lua_objlen(L, i) * 100u + live / 8u;
        ns += (uint64_t)len * 10u;
    }
    nx_bulk(L, 0, ns);
    return call_wrapped(L);
}

static int f_sort(lua_State *L)
{
    uint64_t n, steps;
    luaL_checktype(L, 1, LUA_TTABLE);
    n = (uint64_t)lua_objlen(L, 1);
    for (steps = n; n > 1; n >>= 1)
        steps += (uint64_t)lua_objlen(L, 1);
    nx_bulk(L, lua_isLfunction(L, 2) ? 0 : steps / 256u, steps * 200u);
    return call_wrapped(L);
}

static int f_split(lua_State *L)
{
    size_t len, sep;
    luaL_checklstring(L, 1, &len);
    luaL_optlstring(L, 2, ",", &sep);
    if (sep > NX_LUAU_SEPARATOR_MAX)
        luaL_errorL(L, "separator over %u bytes", NX_LUAU_SEPARATOR_MAX);
    nx_bulk(L, (uint64_t)len * (1u + sep / 16u) / 2048u, (uint64_t)len * 100u);
    return call_wrapped(L);
}

static int f_move(lua_State *L)
{
    int from = luaL_checkinteger(L, 2), to = luaL_checkinteger(L, 3);
    uint64_t count = to >= from ? (uint64_t)((int64_t)to - from + 1) : 0;
    nx_bulk(L, count / 256u, count * 100u);
    return call_wrapped(L);
}

static int f_tonumber(lua_State *L)
{
    size_t len = 0;
    if (lua_type(L, 1) == LUA_TSTRING)
        lua_tolstring(L, 1, &len);
    if (len >= NX_LUAU_NUMBER_MAX) {
        lua_pushnil(L);
        return 1;
    }
    return call_wrapped(L);
}

static void wrap(lua_State *L, int tbl, const char *name, lua_CFunction fn)
{
    lua_getfield(L, tbl, name);
    lua_pushcclosure(L, fn, name, 1);
    lua_setfield(L, tbl, name);
}

static int is_kept(const char *s, size_t len)
{
    int i;
    for (i = 0; kept[i]; i++)
        if (strlen(kept[i]) == len && memcmp(kept[i], s, len) == 0)
            return 1;
    return 0;
}

static void open_lib(lua_State *L, lua_CFunction fn, const char *name)
{
    lua_pushcfunction(L, fn, NULL);
    lua_pushstring(L, name);
    lua_call(L, 1, 0);
}

void nx_env_open(lua_State *L, nx_mod *m)
{
    static const char *const bulk[][2] = {
        {"string", "lower"},   {"string", "upper"},   {"string", "reverse"}, {"table", "clear"},
        {"table", "clone"},    {"table", "concat"},   {"table", "find"},     {"table", "foreach"},
        {"table", "foreachi"}, {"table", "insert"},   {"table", "maxn"},     {"table", "remove"},
        {"utf8", "codepoint"}, {"utf8", "len"},       {"utf8", "offset"},    {"buffer", "copy"},
        {"buffer", "fill"},    {"buffer", "writestring"}};
    size_t i;
    int str;
    (void)m;
    open_lib(L, luaopen_base, "");
    open_lib(L, luaopen_coroutine, LUA_COLIBNAME);
    open_lib(L, luaopen_table, LUA_TABLIBNAME);
    open_lib(L, luaopen_string, LUA_STRLIBNAME);
    open_lib(L, luaopen_math, LUA_MATHLIBNAME);
    open_lib(L, luaopen_utf8, LUA_UTF8LIBNAME);
    open_lib(L, luaopen_bit32, LUA_BITLIBNAME);
    open_lib(L, luaopen_buffer, LUA_BUFFERLIBNAME);
    open_lib(L, luaopen_vector, LUA_VECLIBNAME);

    lua_pushnil(L);
    while (lua_next(L, LUA_GLOBALSINDEX) != 0) {
        size_t len = 0;
        const char *k = lua_type(L, -2) == LUA_TSTRING ? lua_tolstring(L, -2, &len) : NULL;
        lua_pop(L, 1);
        if (!k || !is_kept(k, len)) {
            lua_pushvalue(L, -1);
            lua_pushnil(L);
            lua_rawset(L, LUA_GLOBALSINDEX);
        }
    }

    lua_pushcfunction(L, f_tostring, "tostring");
    lua_setglobal(L, "tostring");
    lua_pushcfunction(L, f_print, "print");
    lua_setglobal(L, "print");
    lua_pushcfunction(L, f_collectgarbage, "collectgarbage");
    lua_setglobal(L, "collectgarbage");

    lua_getglobal(L, "math");
    lua_pushcfunction(L, f_random, "random");
    lua_setfield(L, -2, "random");
    lua_pushcfunction(L, f_randomseed, "randomseed");
    lua_setfield(L, -2, "randomseed");
    lua_pop(L, 1);

    wrap(L, LUA_GLOBALSINDEX, "tonumber", f_tonumber);
    for (i = 0; i < sizeof bulk / sizeof *bulk; i++) {
        lua_getglobal(L, bulk[i][0]);
        wrap(L, lua_gettop(L), bulk[i][1], f_bulk);
        lua_pop(L, 1);
    }

    lua_getglobal(L, "table");
    wrap(L, lua_gettop(L), "sort", f_sort);
    wrap(L, lua_gettop(L), "move", f_move);
    lua_pop(L, 1);

    lua_getglobal(L, "string");
    str = lua_gettop(L);
    wrap(L, str, "find", f_pattern);
    wrap(L, str, "match", f_pattern);
    wrap(L, str, "gmatch", f_pattern);
    wrap(L, str, "gsub", f_pattern);
    wrap(L, str, "rep", f_rep);
    wrap(L, str, "format", f_format);
    wrap(L, str, "split", f_split);
    lua_pushnil(L);
    lua_setfield(L, str, "dump");
    lua_pop(L, 1);
}
