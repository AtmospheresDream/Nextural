#include "luau_int.h"

#include <float.h>
#include <stdio.h>
#include <math.h>
#include <string.h>

static const char *const type_names[] = {"bool", "u8", "u16", "u32", "i32", "f32", "str",
                                         "vec3", NULL};

static int name_ok(const char *s, size_t len)
{
    size_t i;
    if (len < 1 || len > NX_NET_NAME_MAX || s[0] < 'a' || s[0] > 'z')
        return 0;
    for (i = 1; i < len; i++)
        if (!((s[i] >= 'a' && s[i] <= 'z') || (s[i] >= '0' && s[i] <= '9') || s[i] == '_'))
            return 0;
    return 1;
}

size_t nx_luau_net_encoded_size(const nx_net_value *v, size_t n)
{
    size_t i, total = 0;
    for (i = 0; i < n; i++) {
        switch (v[i].type) {
        case NX_NET_BOOL:
        case NX_NET_U8:
            total += 1;
            break;
        case NX_NET_U16:
            total += 2;
            break;
        case NX_NET_STR:
            total += 1 + v[i].as.s.len;
            break;
        case NX_NET_VEC3:
            total += 12;
            break;
        default:
            total += 4;
            break;
        }
    }
    return total;
}

int nx_luau_net_check(const nx_net_schema *sc, const nx_net_value *v, size_t n)
{
    size_t i;
    if (!sc || n != sc->nfields || (n && !v))
        return 0;
    for (i = 0; i < n; i++) {
        if (v[i].type != sc->fields[i].type)
            return 0;
        switch (v[i].type) {
        case NX_NET_BOOL:
            if (v[i].as.u > 1)
                return 0;
            break;
        case NX_NET_U8:
            if (v[i].as.u > 0xFFu)
                return 0;
            break;
        case NX_NET_U16:
            if (v[i].as.u > 0xFFFFu)
                return 0;
            break;
        case NX_NET_F32:
            if (!nx_finite(v[i].as.f))
                return 0;
            break;
        case NX_NET_VEC3:
            if (!nx_finite(v[i].as.v[0]) || !nx_finite(v[i].as.v[1]) || !nx_finite(v[i].as.v[2]))
                return 0;
            break;
        case NX_NET_STR:
            if (v[i].as.s.len > NX_NET_STR_MAX || (v[i].as.s.len && !v[i].as.s.p) ||
                (v[i].as.s.len && memchr(v[i].as.s.p, 0, v[i].as.s.len)) ||
                !nx_utf8_ok(v[i].as.s.p, v[i].as.s.len))
                return 0;
            break;
        case NX_NET_U32:
        case NX_NET_I32:
            break;
        default:
            return 0;
        }
    }
    return nx_luau_net_encoded_size(v, n) <= NX_NET_MESSAGE_MAX;
}

static nx_mod *net_mod(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    if (!m->net)
        luaL_errorL(L, "net not declared");
    return m;
}

#define NETAPI(m) (&(m)->h->net)

static int n_state(lua_State *L)
{
    static const char *const names[] = {"none", "hosting", "joining", "joined"};
    nx_mod *m = net_mod(L);
    int s = NX_NET_NONE;
    if (nx_api_enter(L, m) && m->h->has_net && NETAPI(m)->state)
        s = NETAPI(m)->state(NETAPI(m)->ctx);
    lua_pushstring(L, names[s >= 0 && s <= 3 ? s : 0]);
    return 1;
}

static int n_is_host(lua_State *L)
{
    nx_mod *m = net_mod(L);
    lua_pushboolean(L, nx_api_enter(L, m) && m->h->has_net && NETAPI(m)->is_host &&
                           NETAPI(m)->is_host(NETAPI(m)->ctx));
    return 1;
}

static int n_self(lua_State *L)
{
    nx_mod *m = net_mod(L);
    uint32_t id = 0;
    if (nx_api_enter(L, m) && m->h->has_net && NETAPI(m)->self &&
        NETAPI(m)->self(NETAPI(m)->ctx, &id))
        lua_pushnumber(L, id);
    else
        lua_pushnil(L);
    return 1;
}

static int n_peers(lua_State *L)
{
    nx_mod *m = net_mod(L);
    nx_net_peer peers[NX_NET_PEERS_MAX];
    size_t n = 0, i;
    if (nx_api_enter(L, m) && m->h->has_net && NETAPI(m)->peers)
        n = NETAPI(m)->peers(NETAPI(m)->ctx, peers, NX_NET_PEERS_MAX);
    if (n > NX_NET_PEERS_MAX)
        n = NX_NET_PEERS_MAX;
    lua_createtable(L, (int)n, 0);
    for (i = 0; i < n; i++) {
        size_t nl = 0;
        char clean[NX_NET_PEER_NAME_MAX + 1];
        while (nl < NX_NET_PEER_NAME_MAX && peers[i].name[nl]) {
            unsigned char c = (unsigned char)peers[i].name[nl];
            clean[nl] = (char)(c >= 0x20 && c < 0x7F ? c : '?');
            nl++;
        }
        lua_createtable(L, 0, 3);
        lua_pushnumber(L, peers[i].id);
        lua_setfield(L, -2, "id");
        lua_pushlstring(L, clean, nl);
        lua_setfield(L, -2, "name");
        lua_pushnumber(L, nx_finite(peers[i].ping) ? peers[i].ping : 0.0);
        lua_setfield(L, -2, "ping");
        lua_rawseti(L, -2, (int)i + 1);
    }
    return 1;
}

static int n_request_host(lua_State *L)
{
    nx_mod *m = net_mod(L);
    if (nx_api_enter(L, m) && m->h->has_net && NETAPI(m)->request_host)
        NETAPI(m)->request_host(NETAPI(m)->ctx, m->index);
    return 0;
}

static int find_schema(nx_mod *m, const char *name, size_t len)
{
    size_t i;
    for (i = 0; i < m->nschemas; i++)
        if (strlen(m->schemas[i].name) == len && memcmp(m->schemas[i].name, name, len) == 0)
            return (int)i;
    return -1;
}

static int field_cmp(const nx_net_field *a, const nx_net_field *b)
{
    return strcmp(a->name, b->name);
}

static int define(lua_State *L, int rpc)
{
    nx_mod *m = net_mod(L);
    size_t len, i, j;
    const char *name = luaL_checklstring(L, 1, &len);
    nx_net_schema sc;
    int reliable = rpc;
    if (!rpc && !lua_isnoneornil(L, 3)) {
        luaL_checktype(L, 3, LUA_TTABLE);
        lua_getfield(L, 3, "reliable");
        reliable = lua_toboolean(L, -1);
        lua_pop(L, 1);
    }
    if (!m->in_main)
        luaL_errorL(L, "net.define works only in the main chunk");
    if (!name_ok(name, len))
        luaL_argerrorL(L, 1, "message name must match [a-z][a-z0-9_]{0,31}");
    if (find_schema(m, name, len) >= 0)
        luaL_argerrorL(L, 1, "message already defined");
    if (m->nschemas >= NX_NET_NAMES_MAX)
        luaL_errorL(L, "at most 16 message names per mod");
    luaL_checktype(L, 2, LUA_TTABLE);
    memset(&sc, 0, sizeof sc);
    memcpy(sc.name, name, len);
    lua_pushnil(L);
    while (lua_next(L, 2) != 0) {
        size_t fl, tl;
        const char *f, *t;
        int k;
        if (lua_type(L, -2) != LUA_TSTRING || lua_type(L, -1) != LUA_TSTRING)
            luaL_errorL(L, "schema maps field names to type names");
        f = lua_tolstring(L, -2, &fl);
        t = lua_tolstring(L, -1, &tl);
        if (!name_ok(f, fl))
            luaL_errorL(L, "field names must match [a-z][a-z0-9_]{0,31}");
        if (sc.nfields >= NX_NET_FIELDS_MAX)
            luaL_errorL(L, "at most 32 fields per message");
        for (k = 0; type_names[k]; k++)
            if (strlen(type_names[k]) == tl && memcmp(type_names[k], t, tl) == 0)
                break;
        if (!type_names[k])
            luaL_errorL(L, "unknown field type");
        memcpy(sc.fields[sc.nfields].name, f, fl);
        sc.fields[sc.nfields].type = (uint8_t)(k + 1);
        sc.nfields++;
        lua_pop(L, 1);
    }
    for (i = 1; i < sc.nfields; i++)
        for (j = i; j > 0 && field_cmp(&sc.fields[j - 1], &sc.fields[j]) > 0; j--) {
            nx_net_field tmp = sc.fields[j];
            sc.fields[j] = sc.fields[j - 1];
            sc.fields[j - 1] = tmp;
        }
    sc.rpc = rpc;
    sc.reliable = reliable;
    m->schemas[m->nschemas] = sc;
    if (m->h->has_net && NETAPI(m)->define &&
        !NETAPI(m)->define(NETAPI(m)->ctx, m->index, (int)m->nschemas, &sc))
        luaL_errorL(L, "net.define refused by the transport");
    m->nschemas++;
    return 0;
}

static int n_define(lua_State *L) { return define(L, 0); }

static int to_value(lua_State *L, int idx, uint8_t type, nx_net_value *v)
{
    double d;
    v->type = type;
    switch (type) {
    case NX_NET_BOOL:
        if (lua_type(L, idx) != LUA_TBOOLEAN)
            return 0;
        v->as.u = lua_toboolean(L, idx) ? 1u : 0u;
        return 1;
    case NX_NET_STR:
        if (lua_type(L, idx) != LUA_TSTRING)
            return 0;
        v->as.s.p = lua_tolstring(L, idx, &v->as.s.len);
        return 1;
    case NX_NET_VEC3: {
        const float *f = lua_tovector(L, idx);
        if (!f)
            return 0;
        memcpy(v->as.v, f, sizeof v->as.v);
        return 1;
    }
    default:
        break;
    }
    if (lua_type(L, idx) != LUA_TNUMBER)
        return 0;
    d = lua_tonumber(L, idx);
    switch (type) {
    case NX_NET_F32:
        if (!nx_finite(d) || fabs(d) > FLT_MAX)
            return 0;
        v->as.f = (float)d;
        return 1;
    case NX_NET_I32:
        if (d != floor(d) || d < -2147483648.0 || d > 2147483647.0)
            return 0;
        v->as.i = (int32_t)d;
        return 1;
    default:
        if (d != floor(d) || d < 0.0 ||
            d > (type == NX_NET_U8 ? 255.0 : type == NX_NET_U16 ? 65535.0 : 4294967295.0))
            return 0;
        v->as.u = (uint32_t)d;
        return 1;
    }
}

static int n_send(lua_State *L)
{
    nx_mod *m = net_mod(L);
    nx_net_value vals[NX_NET_FIELDS_MAX];
    const nx_net_schema *sc;
    size_t len, i, count = 0;
    const char *name;
    int to = NX_NET_TO_PEER, slot;
    uint32_t peer = 0;
    if (lua_type(L, 1) == LUA_TSTRING) {
        const char *t = lua_tolstring(L, 1, &len);
        if (len == 3 && memcmp(t, "all", 3) == 0)
            to = NX_NET_TO_ALL;
        else if (len == 4 && memcmp(t, "host", 4) == 0)
            to = NX_NET_TO_HOST;
        else
            luaL_argerrorL(L, 1, "expected a peer id, \"all\" or \"host\"");
    } else {
        double d = luaL_checknumber(L, 1);
        if (d != floor(d) || d < 1.0 || d > NX_NET_PEERS_MAX)
            luaL_argerrorL(L, 1, "invalid peer id");
        peer = (uint32_t)d;
    }
    name = luaL_checklstring(L, 2, &len);
    luaL_checktype(L, 3, LUA_TTABLE);
    slot = find_schema(m, name, len);
    if (!nx_api_enter(L, m) || slot < 0 || !m->h->has_net || !NETAPI(m)->send) {
        lua_pushboolean(L, 0);
        return 1;
    }
    sc = &m->schemas[slot];
    lua_pushnil(L);
    while (lua_next(L, 3) != 0) {
        lua_pop(L, 1);
        if (++count > sc->nfields) {
            lua_pop(L, 1);
            break;
        }
    }
    if (count != sc->nfields) {
        lua_pushboolean(L, 0);
        return 1;
    }
    for (i = 0; i < sc->nfields; i++) {
        lua_rawgetfield(L, 3, sc->fields[i].name);
        if (!to_value(L, lua_gettop(L), sc->fields[i].type, &vals[i])) {
            lua_pushboolean(L, 0);
            return 1;
        }
    }
    if (!nx_luau_net_check(sc, vals, sc->nfields)) {
        lua_pushboolean(L, 0);
        return 1;
    }
    lua_pushboolean(L, NETAPI(m)->send(NETAPI(m)->ctx, m->index, slot, to, peer, vals,
                                       sc->nfields) != 0);
    return 1;
}

static int n_on(lua_State *L)
{
    nx_mod *m = net_mod(L);
    size_t len;
    const char *name = luaL_checklstring(L, 1, &len);
    int slot = find_schema(m, name, len), n;
    if (slot < 0)
        luaL_argerrorL(L, 1, "message not defined with net.define");
    luaL_checktype(L, 2, LUA_TFUNCTION);
    lua_getref(L, m->ref_nethandlers);
    lua_rawgeti(L, -1, slot + 1);
    if (!lua_istable(L, -1)) {
        lua_pop(L, 1);
        lua_newtable(L);
        lua_pushvalue(L, -1);
        lua_rawseti(L, -3, slot + 1);
    }
    n = lua_objlen(L, -1);
    if (n >= 64)
        luaL_errorL(L, "too many handlers for one message");
    lua_pushvalue(L, 2);
    lua_rawseti(L, -2, n + 1);
    return 0;
}

static int n_kick(lua_State *L)
{
    nx_mod *m = net_mod(L);
    double d = luaL_checknumber(L, 1);
    if (d != floor(d) || d < 1.0 || d > NX_NET_PEERS_MAX)
        luaL_argerrorL(L, 1, "invalid peer id");
    lua_pushboolean(L, nx_api_enter(L, m) && m->h->has_net && NETAPI(m)->kick &&
                           NETAPI(m)->kick(NETAPI(m)->ctx, (uint32_t)d));
    return 1;
}

static void push_value(lua_State *L, const nx_net_value *v);

static const char *sync_name(lua_State *L)
{
    size_t len;
    const char *name = luaL_checklstring(L, 1, &len);
    if (!name_ok(name, len))
        luaL_argerrorL(L, 1, "invalid sync name");
    return name;
}

static int sync_var(lua_State *L)
{
    nx_mod *m = net_mod(L);
    nx_net_value in = {0}, out = {0};
    const char *name = sync_name(L);
    int set = !lua_isnoneornil(L, 2);
    if (set) {
        switch (lua_type(L, 2)) {
        case LUA_TBOOLEAN:
            in.type = NX_NET_BOOL;
            in.as.u = (unsigned)lua_toboolean(L, 2);
            break;
        case LUA_TNUMBER:
            in.type = NX_LNET_NUMBER;
            in.as.number = lua_tonumber(L, 2);
            if (!nx_finite(in.as.number))
                luaL_argerrorL(L, 2, "number must be finite");
            break;
        case LUA_TSTRING:
            in.type = NX_NET_STR;
            in.as.s.p = lua_tolstring(L, 2, &in.as.s.len);
            break;
        default:
            luaL_argerrorL(L, 2, "invalid sync value");
        }
    }
    if (nx_api_enter(L, m) && m->h->sync.var &&
        m->h->sync.var(m->index, name, set ? &in : NULL, &out))
        push_value(L, &out);
    else
        lua_pushnil(L);
    return 1;
}

static int sync_on_var(lua_State *L)
{
    nx_mod *m = net_mod(L);
    const char *name = sync_name(L);
    luaL_checktype(L, 2, LUA_TFUNCTION);
    lua_getref(L, m->ref_nethandlers);
    lua_pushvalue(L, 2);
    lua_setfield(L, -2, name);
    return 0;
}

static int sync_rpc(lua_State *L)
{
    luaL_checktype(L, 3, LUA_TFUNCTION);
    lua_settop(L, 3);
    define(L, 1);
    lua_remove(L, 2);
    return n_on(L);
}

static int sync_call(lua_State *L)
{
    nx_mod *m = net_mod(L);
    const char *name = sync_name(L);
    int slot = find_schema(m, name, strlen(name));
    if (slot < 0 || !m->schemas[slot].rpc) {
        lua_pushboolean(L, 0);
        return 1;
    }
    lua_pushliteral(L, "host");
    lua_insert(L, 1);
    return n_send(L);
}

static int sync_entity(lua_State *L)
{
    nx_mod *m = net_mod(L);
    nx_game_ent ent;
    const void *ud = lua_touserdatatagged(L, 1, NX_TAG_ENT);
    unsigned fields = 7;
    int rate = 15, id = 0;
    if (!ud)
        luaL_argerrorL(L, 1, "expected an entity");
    memcpy(&ent, ud, sizeof ent);
    if (!lua_isnoneornil(L, 2)) {
        luaL_checktype(L, 2, LUA_TTABLE);
        lua_getfield(L, 2, "rate");
        double d = luaL_optnumber(L, -1, 15);
        if (!(d >= 1 && d <= 30 && d == floor(d)))
            luaL_argerrorL(L, 2, "invalid sync rate");
        rate = (int)d;
        lua_pop(L, 1);
        lua_getfield(L, 2, "fields");
        if (!lua_isnil(L, -1)) {
            size_t len;
            const char *s = luaL_checklstring(L, -1, &len);
            fields = 0;
            while (len) {
                size_t n = 0;
                while (n < len && s[n] != ',')
                    ++n;
                if (n == 3 && !memcmp(s, "pos", 3))
                    fields |= 1;
                else if (n == 3 && !memcmp(s, "ori", 3))
                    fields |= 2;
                else if (n == 2 && !memcmp(s, "hp", 2))
                    fields |= 4;
                else
                    luaL_argerrorL(L, 2, "invalid sync field");
                if (n == len)
                    break;
                s += n + 1;
                len -= n + 1;
            }
        }
    }
    if (nx_api_enter(L, m) && m->h->sync.entity)
        id = m->h->sync.entity(m->index, ent.index, ent.gen, fields, rate);
    if (id)
        lua_pushinteger(L, id);
    else
        lua_pushnil(L);
    return 1;
}

void nx_luau_set_sync(nx_luau *h, const nx_luau_sync_api *api)
{
    if (h && api)
        h->sync = *api;
}

typedef struct {
    nx_mod *m;
    const char *name;
    const nx_net_value *value;
} var_event;

static int var_handler(lua_State *L)
{
    var_event *e = lua_touserdata(L, 1);
    lua_getref(L, e->m->ref_msgh);
    int msgh = lua_gettop(L);
    lua_getref(L, e->m->ref_nethandlers);
    lua_getfield(L, -1, e->name);
    uint64_t budget = nx_call_budget(e->m);
    if (budget && lua_isfunction(L, -1)) {
        push_value(L, e->value);
        nx_call(e->m, L, 1, 0, msgh, budget, "sync.on_var");
    }
    return 0;
}

static int enter_for_net(nx_mod *m, lua_CFunction fn, void *ud)
{
    int ok;
    m->spare = NX_LUAU_TICK_BUDGET_US;
    m->payer = NULL;
    m->h->net_mod = m;
    ok = nx_enter_mod(m, fn, ud);
    m->h->net_mod = NULL;
    return ok;
}

void nx_luau_net_frame(nx_luau *h)
{
    if (h && !h->depth)
        nx_settle(h);
    if (h)
        h->heard = h->busy >= NX_LUAU_HELD_US / 2 && h->heard > NX_LUAU_TICK_BUDGET_US ? h->heard - NX_LUAU_TICK_BUDGET_US : 0;
    for (size_t i = 0; h && i < h->nmods; i++) {
        nx_mod *m = &h->mods[i];
        m->net_used = m->net_used > NX_LUAU_TICK_BUDGET_US ? m->net_used - NX_LUAU_TICK_BUDGET_US : 0;
        if (!h->in_tick)
            m->used = 0;
    }
}

void nx_luau_net_remote(nx_luau *h, int on)
{
    if (h)
        h->remote = on;
}

int nx_luau_net_ready(const nx_luau *h, int mod)
{
    return !h || mod < 0 || (size_t)mod >= h->nmods || h->mods[mod].status != NX_LUAU_RUNNING ||
           (h->mods[mod].net_used < NX_LUAU_TICK_BUDGET_US && h->accounts[NX_HEARD].us < NX_LUAU_STALL_US / 2 &&
            !nx_heard_enough(h, NX_LUAU_TICK_BUDGET_US));
}

void nx_luau_var_changed(nx_luau *h, int mod, const char *name, const nx_net_value *value)
{
    if (!h || h->depth || mod < 0 || (size_t)mod >= h->nmods)
        return;
    nx_mod *m = &h->mods[mod];
    var_event ev = {m, name, value};
    if (m->status == NX_LUAU_RUNNING && m->active && m->net)
        enter_for_net(m, var_handler, &ev);
}

void nx_net_open(lua_State *L, nx_mod *m, int builtins)
{
    static const luaL_Reg net[] = {{"state", n_state},   {"is_host", n_is_host},
                                   {"self", n_self},     {"peers", n_peers},
                                   {"request_host", n_request_host},
                                   {"define", n_define}, {"send", n_send},
                                   {"on", n_on},         {"kick", n_kick},
                                   {NULL, NULL}};
    static const luaL_Reg sync[] = {{"entity", sync_entity}, {"var", sync_var},
                                    {"on_var", sync_on_var}, {"rpc", sync_rpc},
                                    {"call", sync_call},     {NULL, NULL}};
    const luaL_Reg *r;
    (void)m;
    lua_newtable(L);
    for (r = net; r->name; r++) {
        nx_push_api(L, r);
        lua_setfield(L, -2, r->name);
    }
    lua_pushvalue(L, -1);
    lua_setfield(L, builtins, "net");
    lua_setglobal(L, "net");
    lua_newtable(L);
    for (r = sync; r->name; ++r) {
        nx_push_api(L, r);
        lua_setfield(L, -2, r->name);
    }
    lua_setreadonly(L, -1, 1);
    lua_setfield(L, builtins, "sync");
}

typedef struct nx_net_call {
    nx_mod *m;
    int slot;
    uint32_t from;
    const nx_net_value *values;
    size_t n;
} nx_net_call;

static void push_value(lua_State *L, const nx_net_value *v)
{
    switch (v->type) {
    case NX_NET_BOOL:
        lua_pushboolean(L, v->as.u != 0);
        break;
    case NX_NET_STR:
        lua_pushlstring(L, v->as.s.p ? v->as.s.p : "", v->as.s.len);
        break;
    case NX_NET_VEC3:
        lua_pushvector(L, v->as.v[0], v->as.v[1], v->as.v[2]);
        break;
    case NX_LNET_NUMBER:
        lua_pushnumber(L, v->as.number);
        break;
    case NX_NET_F32:
        lua_pushnumber(L, v->as.f);
        break;
    case NX_NET_I32:
        lua_pushnumber(L, v->as.i);
        break;
    default:
        lua_pushnumber(L, v->as.u);
        break;
    }
}

static int deliver_fn(lua_State *L)
{
    nx_net_call *c = (nx_net_call *)lua_touserdata(L, 1);
    nx_mod *m = c->m;
    const nx_net_schema *sc = &m->schemas[c->slot];
    int list, count, i, data, msgh;
    size_t k;
    char what[48];
    lua_getref(L, m->ref_msgh);
    msgh = lua_gettop(L);
    lua_getref(L, m->ref_nethandlers);
    lua_rawgeti(L, -1, c->slot + 1);
    if (!lua_istable(L, -1))
        return 0;
    list = lua_gettop(L);
    count = lua_objlen(L, list);
    lua_createtable(L, 0, (int)c->n);
    for (k = 0; k < c->n; k++) {
        push_value(L, &c->values[k]);
        lua_setfield(L, -2, sc->fields[k].name);
    }
    lua_setreadonly(L, -1, 1);
    data = lua_gettop(L);
    snprintf(what, sizeof what, "net handler for %s", sc->name);
    for (i = 1; i <= count && m->status == NX_LUAU_RUNNING; i++) {
        uint64_t budget = nx_call_budget(m);
        if (!budget)
            break;
        lua_rawgeti(L, list, i);
        lua_pushnumber(L, c->from);
        lua_pushvalue(L, data);
        nx_call(m, L, 2, 0, msgh, budget, what);
        lua_settop(L, data);
    }
    return 0;
}

size_t nx_luau_net_schema_count(const struct nx_luau *h, int mod)
{
    return h && mod >= 0 && (size_t)mod < h->nmods ? h->mods[mod].nschemas : 0;
}

const nx_net_schema *nx_luau_net_schema(const struct nx_luau *h, int mod, int slot)
{
    if (!h || mod < 0 || (size_t)mod >= h->nmods || slot < 0 ||
        (size_t)slot >= h->mods[mod].nschemas)
        return NULL;
    return &h->mods[mod].schemas[slot];
}

int nx_luau_net_deliver(struct nx_luau *h, int mod, int slot, uint32_t from,
                        const nx_net_value *values, size_t n)
{
    nx_net_call c;
    nx_mod *m;
    const nx_net_schema *sc = nx_luau_net_schema(h, mod, slot);
    if (!sc || h->depth || !nx_luau_net_check(sc, values, n))
        return 0;
    m = &h->mods[mod];
    if (m->status != NX_LUAU_RUNNING || !m->active || !m->T || !m->net)
        return 0;
    c.m = m;
    c.slot = slot;
    c.from = from;
    c.values = values;
    c.n = n;
    return enter_for_net(m, deliver_fn, &c);
}
