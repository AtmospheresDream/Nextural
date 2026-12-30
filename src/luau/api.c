#include "luau_int.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct nx_ent_ud {
    uint32_t index;
    uint32_t gen;
} nx_ent_ud;

#define GAME(m) ((m)->in_game = NX_GAME_CALL, &(m)->h->game)
#define DRAW(m) ((m)->in_game = NX_DRAWING, &(m)->h->game)
#define CTX(m) ((m)->h->game.ctx)

int nx_api_enter(lua_State *L, nx_mod *m)
{
    (void)L;
    if (m->api_calls >= NX_LUAU_API_CALLS) {
        nx_warn_once(m, NX_WARN_API, "API call limit for this tick reached, calls fail");
        return 0;
    }
    m->api_calls++;
    return 1;
}

static int api_call(lua_State *L)
{
    int n = ((const luaL_Reg *)lua_tolightuserdata(L, lua_upvalueindex(1)))->func(L);
    nx_game_done(nx_mod_of(L));
    return n;
}

void nx_push_api(lua_State *L, const luaL_Reg *fn)
{
    union {
        const luaL_Reg *fn;
        void *p;
    } u;
    u.fn = fn;
    lua_pushlightuserdata(L, u.p);
    lua_pushcclosure(L, api_call, fn->name, 1);
}

static size_t bounded_len(const char *s, size_t cap)
{
    size_t n = 0;
    while (s && n < cap && s[n])
        n++;
    return n;
}

static void push_cstr(lua_State *L, const char *s)
{
    if (s)
        lua_pushlstring(L, s, bounded_len(s, NX_LUAU_EVENT_STR_MAX));
    else
        lua_pushnil(L);
}

static double check_finite(lua_State *L, int arg)
{
    double d = luaL_checknumber(L, arg);
    if (!nx_finite(d))
        luaL_argerrorL(L, arg, "number must be finite");
    return d;
}

static float to_float(double d, double lim)
{
    return (float)(d < -lim ? -lim : d > lim ? lim : d);
}

static void check_vec(lua_State *L, int arg, float out[3])
{
    const float *v = luaL_checkvector(L, arg);
    int i;
    for (i = 0; i < 3; i++) {
        if (!nx_finite(v[i]))
            luaL_argerrorL(L, arg, "vector components must be finite");
        out[i] = v[i];
    }
}

static void clamp_pos(nx_mod *m, float p[3])
{
    float mn[3], mx[3];
    int i;
    if (!GAME(m)->map_bounds || !GAME(m)->map_bounds(CTX(m), mn, mx))
        return;
    for (i = 0; i < 3; i++)
        p[i] = p[i] < mn[i] ? mn[i] : p[i] > mx[i] ? mx[i] : p[i];
}

static const char *check_name(lua_State *L, int arg, size_t max)
{
    size_t len;
    const char *s = luaL_checklstring(L, arg, &len);
    if (len == 0 || len > max || memchr(s, 0, len))
        luaL_argerrorL(L, arg, "string empty, too long or contains NUL");
    return s;
}

static void unsupported(nx_mod *m, unsigned bit, const char *kind, const char *name)
{
    if (!(m->unsupported & bit))
        nx_logf(m, "warn", "%s%s is not supported on this game build", kind, name);
    m->unsupported |= bit;
}

static void unknown(nx_mod *m, const char *call, const char *name, const char *hint)
{
    uint32_t id = 2166136261u;
    for (int part = 0; part < 2; ++part)
        for (const char *p = part ? name : call; *p; ++p)
            id = (id ^ (unsigned char)*p) * 16777619u;
    for (unsigned i = 0; i < m->nunknown; ++i)
        if (m->unknown[i] == id)
            return;
    if (m->nunknown == NX_UNKNOWN_NAMES)
        return;
    m->unknown[m->nunknown++] = id;
    nx_logf(m, "warn", "%s: \"%s\" %s", call, name, hint);
}

static int known_kind(nx_mod *m, const char *kind)
{
    return !GAME(m)->kind_registered || GAME(m)->kind_registered(CTX(m), kind);
}

static const char no_kind[] = "is not a kind of thing in this game, see the names of things in the scripting guide";
static const char no_pickups[] = "is a pick-up. Use world.pickup or player.give";

static void need_map(lua_State *L, nx_mod *m)
{
    if (!GAME(m)->in_map)
        luaL_errorL(L, "game API unavailable");
    if (!GAME(m)->in_map(CTX(m)))
        luaL_errorL(L, "not in a map");
}

static int fail_nil(lua_State *L)
{
    lua_pushnil(L);
    return 1;
}

static int fail_false(lua_State *L)
{
    lua_pushboolean(L, 0);
    return 1;
}

void nx_push_ent(lua_State *L, nx_mod *m, nx_game_ent e)
{
    nx_ent_ud *u;
    (void)m;
    if (!e.gen) {
        lua_pushnil(L);
        return;
    }
    u = (nx_ent_ud *)lua_newuserdatataggedwithmetatable(L, sizeof *u, NX_TAG_ENT);
    u->index = e.index;
    u->gen = e.gen;
}

static nx_ent_ud *check_ent(lua_State *L, int arg)
{
    nx_ent_ud *u = (nx_ent_ud *)lua_touserdatatagged(L, arg, NX_TAG_ENT);
    if (!u)
        luaL_typeerrorL(L, arg, "Entity");
    return u;
}

static int ent_live(nx_mod *m, const nx_ent_ud *u)
{
    return u->gen && GAME(m)->ent_gen && GAME(m)->ent_gen(CTX(m), u->index) == u->gen;
}

static int key_is(const char *k, size_t n, const char *lit)
{
    return strlen(lit) == n && memcmp(k, lit, n) == 0;
}

static int finite_vec(const float v[3])
{
    return nx_finite(v[0]) && nx_finite(v[1]) && nx_finite(v[2]);
}

static int push_vec(lua_State *L, int ok, const float v[3])
{
    if (!ok || !finite_vec(v))
        lua_pushnil(L);
    else
        lua_pushvector(L, v[0], v[1], v[2]);
    return 1;
}

static int ent_field(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    nx_ent_ud *u = (nx_ent_ud *)lua_touserdatatagged(L, 1, NX_TAG_ENT);
    const char *k;
    size_t n;
    float v[3] = {0, 0, 0};
    double hp;
    int live;
    if (!u || lua_type(L, 2) != LUA_TSTRING)
        return fail_nil(L);
    k = lua_tolstring(L, 2, &n);
    if (key_is(k, n, "set_hp")) {
        lua_pushvalue(L, lua_upvalueindex(1));
        return 1;
    }
    if (key_is(k, n, "set_pos")) {
        lua_pushvalue(L, lua_upvalueindex(2));
        return 1;
    }
    if (key_is(k, n, "hurt")) {
        lua_pushvalue(L, lua_upvalueindex(3));
        return 1;
    }
    if (key_is(k, n, "kill")) {
        lua_pushvalue(L, lua_upvalueindex(4));
        return 1;
    }
    if (key_is(k, n, "push")) {
        lua_pushvalue(L, lua_upvalueindex(5));
        return 1;
    }
    if (key_is(k, n, "id")) {
        lua_pushnumber(L, (double)u->index);
        return 1;
    }
    if (!nx_api_enter(L, m))
        return fail_nil(L);
    live = ent_live(m, u);
    if (key_is(k, n, "alive")) {
        lua_pushboolean(L, live && GAME(m)->ent_alive && GAME(m)->ent_alive(CTX(m), u->index));
        return 1;
    }
    if (!live)
        return fail_nil(L);
    if (key_is(k, n, "peer") && GAME(m)->ent_peer) {
        int peer = GAME(m)->ent_peer(CTX(m), (nx_game_ent){u->index, u->gen});
        if (!peer)
            return fail_nil(L);
        lua_pushinteger(L, peer);
    } else if (key_is(k, n, "kind"))
        push_cstr(L, GAME(m)->ent_kind ? GAME(m)->ent_kind(CTX(m), u->index) : NULL);
    else if (key_is(k, n, "pos"))
        push_vec(L, GAME(m)->ent_pos && GAME(m)->ent_pos(CTX(m), u->index, v), v);
    else if (key_is(k, n, "ori"))
        push_vec(L, GAME(m)->ent_ori && GAME(m)->ent_ori(CTX(m), u->index, v), v);
    else if (key_is(k, n, "vel")) {
        if (!GAME(m)->ent_vel)
            unsupported(m, 1u << 28, "", "ent.vel");
        push_vec(L, GAME(m)->ent_vel && GAME(m)->ent_vel(CTX(m), u->index, v), v);
    } else if (key_is(k, n, "awake")) {
        int awake;
        if (!GAME(m)->ent_awake)
            unsupported(m, 1u << 29, "", "ent.awake");
        if (!GAME(m)->ent_awake || !GAME(m)->ent_awake(CTX(m), u->index, &awake))
            return fail_nil(L);
        lua_pushboolean(L, awake != 0);
    } else if (key_is(k, n, "hp_max") && GAME(m)->ent_hp_max &&
               GAME(m)->ent_hp_max(CTX(m), u->index, &hp) && nx_finite(hp) && hp > 0)
        lua_pushnumber(L, hp);
    else if (key_is(k, n, "hp") && GAME(m)->ent_hp && GAME(m)->ent_hp(CTX(m), u->index, &hp) &&
             nx_finite(hp))
        lua_pushnumber(L, hp);
    else
        lua_pushnil(L);
    return 1;
}

static int ent_index(lua_State *L)
{
    int n = ent_field(L);
    nx_game_done(nx_mod_of(L));
    return n;
}

static int ent_newindex(lua_State *L)
{
    luaL_errorL(L, "Entity fields cannot be set");
}

static int ent_eq(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    nx_ent_ud *a = (nx_ent_ud *)lua_touserdatatagged(L, 1, NX_TAG_ENT);
    nx_ent_ud *b = (nx_ent_ud *)lua_touserdatatagged(L, 2, NX_TAG_ENT);
    lua_pushboolean(L, a && b && a->index == b->index && a->gen == b->gen && ent_live(m, a));
    return 1;
}

static int ent_tostring(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    nx_ent_ud *u = check_ent(L, 1);
    const char *kind = NULL;
    if (ent_live(m, u) && GAME(m)->ent_kind)
        kind = GAME(m)->ent_kind(CTX(m), u->index);
    if (kind)
        lua_pushfstringL(L, "Entity(%.*s#%u)", (int)bounded_len(kind, 64), kind,
                         (unsigned)u->index);
    else
        lua_pushfstringL(L, "Entity(stale#%u)", (unsigned)u->index);
    return 1;
}

static int changed_world(nx_mod *m, int changed)
{
    if (changed && m->h->game.mark_run)
        m->h->game.mark_run(CTX(m), NX_RUN_RULES);
    return changed;
}

static int ent_set_hp(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    nx_ent_ud *u = check_ent(L, 1);
    double hp = check_finite(L, 2);
    if (nx_joined(m->h) || !nx_api_enter(L, m) || !ent_live(m, u) || !GAME(m)->ent_set_hp)
        return fail_false(L);
    lua_pushboolean(L, changed_world(m, GAME(m)->ent_set_hp(CTX(m), u->index, hp < 0.0 ? 0.0 : hp)));
    return 1;
}

static int ent_set_pos(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    nx_ent_ud *u = check_ent(L, 1);
    float p[3];
    check_vec(L, 2, p);
    if (!nx_api_enter(L, m) || !ent_live(m, u) || !GAME(m)->ent_set_pos)
        return fail_false(L);
    clamp_pos(m, p);
    int moved = GAME(m)->ent_set_pos(CTX(m), u->index, p);
    if (moved && GAME(m)->mark_run) {
        nx_game_ent me;
        int player = GAME(m)->player_get && GAME(m)->player_get(CTX(m), &me) &&
                     me.index == u->index && me.gen == u->gen;
        GAME(m)->mark_run(CTX(m), player ? NX_RUN_MOVED : NX_RUN_RULES);
    }
    lua_pushboolean(L, moved);
    return 1;
}

static int ent_order(lua_State *L, int what)
{
    nx_mod *m = nx_mod_of(L);
    nx_ent_ud *u = check_ent(L, 1), *source = NULL;
    nx_game_order order = {0};
    if (what == NX_GAME_PUSH)
        check_vec(L, 2, order.value);
    else {
        int arg = what == NX_GAME_HURT ? 3 : 2;
        if (!lua_isnoneornil(L, arg))
            source = check_ent(L, arg);
        if (what == NX_GAME_HURT) {
            luaL_checktype(L, 2, LUA_TNUMBER);
            double amount = check_finite(L, 2);
            if (amount <= 0 || amount > 1e6 || (float)amount == 0)
                return fail_false(L);
            order.value[0] = (float)amount;
        }
    }
    if (!nx_api_enter(L, m) || !ent_live(m, u) || (source && !ent_live(m, source)))
        return fail_false(L);
    if (!GAME(m)->ent_order) {
        const char *name = what == NX_GAME_HURT ? "hurt" : what == NX_GAME_KILL ? "kill" : "push";
        unsupported(m, 1u << (22 + what), "ent:", name);
        return fail_false(L);
    }
    if (nx_joined(m->h)) {
        nx_game_ent player;
        if (what != NX_GAME_PUSH || !GAME(m)->player_get || !GAME(m)->player_get(CTX(m), &player) ||
            player.index != u->index || player.gen != u->gen)
            return fail_false(L);
    }
    if (m->h->order_depth > NX_LUAU_DEPTH) {
        nx_warn_once(m, NX_WARN_DEPTH, "damage chain too deep, order refused");
        return fail_false(L);
    }
    if (m->orders >= NX_LUAU_ORDERS) {
        nx_warn_once(m, NX_WARN_ORDERS, "hurt, kill and push limit for this tick reached");
        return fail_false(L);
    }
    m->orders++;
    order.what = what;
    order.by = m->index + 1;
    order.depth = m->h->order_depth;
    order.ent = (nx_game_ent){u->index, u->gen};
    if (source)
        order.source = (nx_game_ent){source->index, source->gen};
    lua_pushboolean(L, changed_world(m, GAME(m)->ent_order(CTX(m), &order)));
    return 1;
}

static int ent_hurt(lua_State *L) { return ent_order(L, NX_GAME_HURT); }
static int ent_kill(lua_State *L) { return ent_order(L, NX_GAME_KILL); }
static int ent_push(lua_State *L) { return ent_order(L, NX_GAME_PUSH); }

static int w_map_name(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    nx_game_map_info mi;
    if (!nx_api_enter(L, m))
        return fail_nil(L);
    need_map(L, m);
    memset(&mi, 0, sizeof mi);
    if (!GAME(m)->map_info || !GAME(m)->map_info(CTX(m), &mi) || !mi.name)
        return fail_nil(L);
    push_cstr(L, mi.name);
    return 1;
}

static int w_map_info(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    nx_game_map_info mi;
    if (!nx_api_enter(L, m))
        return fail_nil(L);
    need_map(L, m);
    memset(&mi, 0, sizeof mi);
    if (!GAME(m)->map_info || !GAME(m)->map_info(CTX(m), &mi))
        return fail_nil(L);
    lua_createtable(L, 0, 5);
    push_cstr(L, mi.name);
    lua_setfield(L, -2, "name");
    push_cstr(L, mi.mod);
    lua_setfield(L, -2, "mod");
    push_cstr(L, mi.local_name);
    lua_setfield(L, -2, "local_name");
    push_cstr(L, mi.campaign);
    lua_setfield(L, -2, "campaign");
    push_cstr(L, mi.episode);
    lua_setfield(L, -2, "episode");
    return 1;
}

static int give_prefix_ok(const char *k)
{
    static const char *const pre[] = {"item_", "ammo_", "gun_", "armor_", "food_", "powerup_",
                                      NULL};
    int i;
    for (i = 0; pre[i]; i++)
        if (strncmp(k, pre[i], strlen(pre[i])) == 0 && k[strlen(pre[i])])
            return 1;
    return 0;
}

static int w_secrets(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    int32_t found, total;
    if (!nx_api_enter(L, m))
        return fail_nil(L);
    need_map(L, m);
    if (!GAME(m)->secrets || !GAME(m)->secrets(CTX(m), &found, &total))
        return fail_nil(L);
    lua_pushinteger(L, found);
    lua_pushinteger(L, total);
    return 2;
}

static int w_find(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    const char *kind = check_name(L, 1, 64);
    const char *star = strchr(kind, '*');
    nx_game_ent *buf = m->h->found;
    size_t n = 0, i;
    if (!nx_api_enter(L, m))
        return fail_nil(L);
    need_map(L, m);
    if (star && star[1])
        luaL_argerrorL(L, 1, "only one * at the end of a kind is allowed");
    if (GAME(m)->find)
        n = GAME(m)->find(CTX(m), kind, buf, NX_LUAU_FIND_MAX);
    if (n > NX_LUAU_FIND_MAX)
        luaL_errorL(L, "too many entities");
    if (n > 256)
        nx_bulk(L, n / 256u, 0);
    if (!n && !star && strcmp(kind, "player") && !give_prefix_ok(kind) && !known_kind(m, kind))
        unknown(m, "world.find", kind, no_kind);
    lua_createtable(L, (int)n, 0);
    for (i = 0; i < n; i++) {
        if (i && i % 512 == 0)
            nx_bulk(L, 0, 0);
        nx_push_ent(L, m, buf[i]);
        lua_rawseti(L, -2, (int)i + 1);
    }
    return 1;
}

static int w_raycast(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    float a[3], b[3], hit[3] = {0, 0, 0};
    nx_game_ent e = {0, 0};
    nx_ent_ud *ignore = NULL;
    double length = 0;
    check_vec(L, 1, a);
    check_vec(L, 2, b);
    if (!lua_isnoneornil(L, 3))
        ignore = check_ent(L, 3);
    if (!nx_api_enter(L, m))
        return fail_false(L);
    need_map(L, m);
    if (!GAME(m)->raycast) {
        unsupported(m, 1u << 30, "", "world.raycast");
        return fail_false(L);
    }
    if (m->rays >= NX_LUAU_RAYS) {
        nx_warn_once(m, NX_WARN_RAYS, "world.raycast call limit for this tick reached");
        return fail_false(L);
    }
    m->rays++;
    for (int i = 0; i < 3; i++) {
        double d = (double)b[i] - a[i];
        length += d * d;
    }
    length = sqrt(length);
    if (length > NX_LUAU_RAY_MAX || length > NX_LUAU_RAY_TOTAL - m->ray_length) {
        nx_warn_once(m, NX_WARN_RAYS, "world.raycast exceeds the length limit");
        return fail_false(L);
    }
    m->ray_length += length;
    uint32_t id = ignore && ent_live(m, ignore) ? ignore->index : 0;
    if (!GAME(m)->raycast(CTX(m), a, b, id, hit, &e) || !finite_vec(hit))
        return fail_false(L);
    lua_pushboolean(L, 1);
    lua_pushvector(L, hit[0], hit[1], hit[2]);
    nx_push_ent(L, m, e);
    return 3;
}

static int light_value(lua_State *L, int arg, int maximum)
{
    double n = check_finite(L, arg);
    if (n < 0 || n > maximum || n != floor(n))
        luaL_argerrorL(L, arg, maximum == 100 ? "expected a whole percentage from 0 to 100" :
                                               "expected a whole colour value from 0 to 255");
    return (int)n;
}

static int light_set(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    int n = lua_gettop(L);
    if (n != 2 && n != 5 && n != 6)
        luaL_errorL(L, "light.set needs a name and brightness, optionally red, green, blue and flicker");
    const char *name = check_name(L, 1, 64);
    int power = light_value(L, 2, 100), rgb[3];
    for (int i = 0; n >= 5 && i < 3; ++i)
        rgb[i] = light_value(L, i + 3, 255);
    int flicker = n == 6 ? light_value(L, 6, 100) : 0;
    if (!nx_api_enter(L, m))
        return fail_false(L);
    need_map(L, m);
    lua_pushboolean(L, GAME(m)->light_set && GAME(m)->light_set(CTX(m), name, power, n >= 5 ? rgb : NULL, flicker));
    return 1;
}

static int w_trigger(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    const char *tag = check_name(L, 1, 128);
    if (!nx_api_enter(L, m))
        return fail_false(L);
    need_map(L, m);
    int done = changed_world(m, GAME(m)->trigger && GAME(m)->trigger(CTX(m), tag));
    if (!done) {
        int negative = *tag == '-';
        const char *digits = tag + negative;
        unsigned long value = strtoul(digits, NULL, 10);
        if (digits[strspn(digits, "0123456789")] || !value || value > (unsigned long)INT32_MAX + negative)
            unknown(m, "world.trigger", tag, "is not a tag. Use a whole number from -2147483648 to 2147483647 except 0");
    }
    lua_pushboolean(L, done);
    return 1;
}

static size_t live_spawns(nx_mod *m)
{
    size_t i, o = 0;
    for (i = 0; i < m->nspawned; i++) {
        nx_ent_ud u;
        u.index = m->spawned[i].index;
        u.gen = m->spawned[i].gen;
        if (ent_live(m, &u))
            m->spawned[o++] = m->spawned[i];
    }
    m->nspawned = o;
    return o;
}

size_t nx_luau_spawned(nx_luau *h, size_t mod, nx_game_ent *out, size_t cap)
{
    size_t n = h && mod < h->nmods ? live_spawns(&h->mods[mod]) : 0;
    if (n > cap)
        n = cap;
    if (n)
        memcpy(out, h->mods[mod].spawned, n * sizeof *out);
    return n;
}

static int may_place(nx_mod *m)
{
    size_t i, all = 0;
    if (m->spawns >= NX_LUAU_SPAWNS) {
        nx_warn_once(m, NX_WARN_SPAWN, "world.spawn limit for this tick reached, which player.give shares");
        return 0;
    }
    m->spawns++;
    if (live_spawns(m) >= NX_LUAU_LIVE_SPAWNS) {
        nx_warn_once(m, NX_WARN_LIVE, "live spawned entity limit reached, which player.give shares");
        return 0;
    }
    for (i = 0; i < m->h->nmods; i++)
        all += live_spawns(&m->h->mods[i]);
    if (all >= NX_LUAU_LIVE_SPAWNS_ALL) {
        nx_warn_once(m, NX_WARN_LIVE, "live spawned entity limit of all mods together reached");
        return 0;
    }
    return 1;
}

static int w_control(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    nx_ent_ud *u = check_ent(L, 1);
    const char *action = check_name(L, 2, 32);
    if (!nx_api_enter(L, m) || !ent_live(m, u) || !GAME(m)->control)
        return fail_false(L);
    need_map(L, m);
    if (nx_joined(m->h) && (!strcmp(action, "freeze") || !strcmp(action, "wake")))
        return fail_false(L);
    nx_game_ent e = {u->index, u->gen};
    lua_pushboolean(L, changed_world(m, GAME(m)->control(CTX(m), e, action)));
    return 1;
}

static int w_pickup(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    const char *kind = check_name(L, 1, 64);
    float pos[3];
    nx_game_ent e = {0, 0};
    check_vec(L, 2, pos);
    if (!nx_api_enter(L, m))
        return fail_nil(L);
    need_map(L, m);
    if (!GAME(m)->pickup || !give_prefix_ok(kind) || !may_place(m))
        return fail_nil(L);
    clamp_pos(m, pos);
    if (!GAME(m)->pickup(CTX(m), kind, pos, &e) || !e.gen)
        return fail_nil(L);
    changed_world(m, 1);
    m->spawned[m->nspawned++] = e;
    nx_push_ent(L, m, e);
    return 1;
}

static int w_spawn(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    const char *kind = check_name(L, 1, 64);
    float pos[3], ori[3] = {0, 0, 0};
    nx_game_ent e = {0, 0};
    check_vec(L, 2, pos);
    if (!lua_isnoneornil(L, 3))
        check_vec(L, 3, ori);
    if (!nx_api_enter(L, m))
        return fail_nil(L);
    need_map(L, m);
    if (nx_joined(m->h))
        return fail_nil(L);
    if (!GAME(m)->kind_registered || !GAME(m)->spawn)
        return fail_nil(L);
    if (!known_kind(m, kind)) {
        unknown(m, "world.spawn", kind, give_prefix_ok(kind) ? no_pickups : no_kind);
        return fail_nil(L);
    }
    if (!may_place(m))
        return fail_nil(L);
    clamp_pos(m, pos);
    if (!GAME(m)->spawn(CTX(m), kind, pos, ori, &e) || !e.gen)
        return fail_nil(L);
    changed_world(m, 1);
    m->spawned[m->nspawned++] = e;
    nx_push_ent(L, m, e);
    return 1;
}

void nx_luau_set_branch(nx_luau *h, int (*choose)(int, const char *))
{
    if (h)
        h->choose = choose;
}

static int w_set_next_map(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    const char *name = check_name(L, 1, NX_VFS_PATH_MAX);
    if (!nx_api_enter(L, m))
        return fail_false(L);
    need_map(L, m);
    int done = m->h->choose ? m->h->choose(m->index, name)
                            : GAME(m)->set_next_map && GAME(m)->set_next_map(CTX(m), name);
    if (!done)
        unknown(m, "world.set_next_map", name, "is not a map of the campaign that is being played");
    lua_pushboolean(L, done);
    return 1;
}

static int p_get(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    nx_game_ent e = {0, 0};
    if (!GAME(m)->in_map || !GAME(m)->player_get)
        luaL_errorL(L, "player API unavailable");
    if (!nx_api_enter(L, m) || !GAME(m)->in_map(CTX(m)))
        return fail_nil(L);
    if (!GAME(m)->player_get(CTX(m), &e))
        return fail_nil(L);
    nx_push_ent(L, m, e);
    return 1;
}

static int p_set_down(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    int on = luaL_checkboolean(L, 1);
    nx_game_ent e;
    if (!nx_api_enter(L, m) || !GAME(m)->in_map || !GAME(m)->in_map(CTX(m)) ||
        !GAME(m)->player_get || !GAME(m)->player_get(CTX(m), &e) ||
        !GAME(m)->ent_alive || !GAME(m)->ent_alive(CTX(m), e.index) || !GAME(m)->player_set_down)
        return fail_false(L);
    GAME(m)->player_set_down(CTX(m), m->index, on);
    lua_pushboolean(L, 1);
    return 1;
}

static int p_view(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    float eye[3], dir[3];
    if (!nx_api_enter(L, m))
        return fail_nil(L);
    if (!GAME(m)->player_view)
        unsupported(m, 1u << 26, "", "player.view");
    if (!GAME(m)->player_view || !GAME(m)->in_map || !GAME(m)->in_map(CTX(m)) ||
        !GAME(m)->player_view(CTX(m), eye, dir) || !finite_vec(eye) || !finite_vec(dir))
        return fail_nil(L);
    lua_pushvector(L, eye[0], eye[1], eye[2]);
    lua_pushvector(L, dir[0], dir[1], dir[2]);
    return 2;
}

static int stock(lua_State *L, int operation)
{
    nx_mod *m = nx_mod_of(L);
    const char *kind = check_name(L, 1, 64);
    double n = operation == NX_STOCK_READ ? 0 : check_finite(L, 2);
    int result;
    if (n < 0 || n > 9999 || n != floor(n))
        luaL_argerrorL(L, 2, "use a whole number from 0 to 9999");
    if (!nx_api_enter(L, m))
        return operation == NX_STOCK_READ ? fail_nil(L) : fail_false(L);
    need_map(L, m);
    int done = GAME(m)->inventory && GAME(m)->inventory(CTX(m), kind, operation, (int)n, &result);
    if (operation == NX_STOCK_READ) {
        if (!done)
            return fail_nil(L);
        lua_pushinteger(L, result);
    } else
        lua_pushboolean(L, changed_world(m, done));
    return 1;
}

static int p_inventory(lua_State *L) { return stock(L, NX_STOCK_READ); }
static int p_set_inventory(lua_State *L) { return stock(L, NX_STOCK_SET); }
static int p_take(lua_State *L) { return stock(L, NX_STOCK_TAKE); }

static int p_give(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    const char *kind = check_name(L, 1, 64);
    if (!nx_api_enter(L, m))
        return fail_false(L);
    need_map(L, m);
    if (!GAME(m)->player_give)
        unsupported(m, 1u << 31, "", "player.give");
    nx_game_ent player, item = {0, 0};
    int known = give_prefix_ok(kind) && GAME(m)->player_give;
    if (known && !may_place(m))
        return fail_false(L);
    int done = known && GAME(m)->player_give(CTX(m), kind, &item) && item.gen;
    if (changed_world(m, done))
        m->spawned[m->nspawned++] = item;
    if (!done && GAME(m)->player_give && GAME(m)->player_get && GAME(m)->player_get(CTX(m), &player) &&
        (!GAME(m)->ent_alive || GAME(m)->ent_alive(CTX(m), player.index)))
        unknown(m, "player.give", kind, "cannot be given, see the give names in the scripting guide");
    lua_pushboolean(L, done);
    return 1;
}

static int g_skill(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    const char *name = NULL;
    int id = 0;
    if (!GAME(m)->skill)
        luaL_errorL(L, "game skill unavailable");
    if (!nx_api_enter(L, m) || !GAME(m)->skill(CTX(m), &name, &id))
        return fail_nil(L);
    push_cstr(L, name ? name : "");
    lua_pushnumber(L, id);
    return 2;
}

static int g_time(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    double t;
    if (!nx_api_enter(L, m))
        return fail_nil(L);
    if (!GAME(m)->time)
        luaL_errorL(L, "game time unavailable");
    t = GAME(m)->time(CTX(m));
    lua_pushnumber(L, nx_finite(t) ? t : 0.0);
    return 1;
}

static int g_steps(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    if (!nx_api_enter(L, m) || !GAME(m)->steps)
        return fail_nil(L);
    int n = GAME(m)->steps(CTX(m));
    if (n < 0)
        return fail_nil(L);
    lua_pushinteger(L, n);
    return 1;
}

static int g_practice(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    if (nx_api_enter(L, m) && GAME(m)->mark_run)
        GAME(m)->mark_run(CTX(m), NX_RUN_PRACTICE);
    return 0;
}

static int track_step(lua_State *L)
{
    double n = check_finite(L, 1);
    if (n < 1 || n > NX_GHOST_STEPS || n != (int)n)
        luaL_argerrorL(L, 1, "expected a whole step from 1 to 108000");
    return (int)n;
}

static int ghost_race(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    int limit = track_step(L);
    const char *mode = lua_isnoneornil(L, 2) ? "last" : check_name(L, 2, 4);
    if (strcmp(mode, "best") && strcmp(mode, "last"))
        luaL_argerrorL(L, 2, "expected 'best' or 'last'");
    if (!nx_api_enter(L, m) || !GAME(m)->race)
        return fail_nil(L);
    int n = GAME(m)->race(CTX(m), m->index, limit, !strcmp(mode, "best"));
    if (n < 0)
        return fail_nil(L);
    lua_pushinteger(L, n);
    return 1;
}

static int ghost_pose(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    int step = lua_isnoneornil(L, 1) ? 0 : track_step(L);
    float pos[3], ori[3];
    if (!nx_api_enter(L, m) || !GAME(m)->ghost_pose ||
        !GAME(m)->ghost_pose(CTX(m), m->index, step, pos, ori) || !finite_vec(pos) || !finite_vec(ori))
        return fail_nil(L);
    lua_pushvector(L, pos[0], pos[1], pos[2]);
    lua_pushvector(L, ori[0], ori[1], ori[2]);
    return 2;
}

static int ghost_status(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    if (!nx_api_enter(L, m) || !GAME(m)->ghost_status)
        return fail_nil(L);
    push_cstr(L, GAME(m)->ghost_status(CTX(m), m->index));
    return 1;
}

static int g_build(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    if (!nx_api_enter(L, m))
        return fail_nil(L);
    if (!GAME(m)->build)
        luaL_errorL(L, "game build unavailable");
    lua_pushnumber(L, GAME(m)->build(CTX(m)));
    return 1;
}

static int draw_enter(lua_State *L, nx_mod *m)
{
    if (!m->h->in_ui_draw)
        luaL_errorL(L, "not in ui_draw");
    if (!nx_api_enter(L, m))
        return 0;
    if (m->draws >= NX_LUAU_DRAWS) {
        nx_warn_once(m, NX_WARN_DRAW, "draw call limit for this frame reached");
        return 0;
    }
    m->draws++;
    return 1;
}

static uint32_t check_color(lua_State *L, int arg)
{
    double c = check_finite(L, arg);
    if (c < 0.0 || c > 4294967295.0 || c != floor(c))
        luaL_argerrorL(L, arg, "colour must be an integer 0x00000000-0xFFFFFFFF");
    if ((c == 0.0 || c > 255.0) && c <= 0xFFFFFF && ((uint32_t)c & 255) != 255) {
        char text[160];
        snprintf(text, sizeof text,
                 "colour 0x%06X is read as 0x%08X, which is %u%% opaque: colours need eight digits, "
                 "0xRRGGBBAA, with FF at the end for a solid colour",
                 (unsigned)c, (unsigned)c, ((unsigned)c & 255) * 100 / 255);
        nx_warn_once(nx_mod_of(L), NX_WARN_COLOR, text);
    }
    return (uint32_t)c;
}

static void printable(char *dst, const char *src, size_t n)
{
    size_t i;
    for (i = 0; i < n; i++) {
        unsigned char c = (unsigned char)src[i];
        dst[i] = (char)(c >= 0x20 && c < 0x7F ? c : '?');
    }
    dst[n] = 0;
}

static int u_text(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    float x = to_float(check_finite(L, 1), 1e6), y = to_float(check_finite(L, 2), 1e6);
    size_t len;
    const char *s = luaL_checklstring(L, 3, &len);
    double size = 0.03;
    uint32_t color = 0xFFFFFFFFu;
    int align = NX_GAME_ALIGN_LEFT;
    char buf[NX_LUAU_UI_TEXT_MAX + 1];
    if (len > NX_LUAU_UI_TEXT_MAX)
        luaL_argerrorL(L, 3, "text over 256 bytes");
    if (!lua_isnoneornil(L, 4)) {
        luaL_checktype(L, 4, LUA_TTABLE);
        lua_getfield(L, 4, "size");
        if (!lua_isnil(L, -1)) {
            size = check_finite(L, -1);
            size = size < 0.01 ? 0.01 : size > 0.2 ? 0.2 : size;
        }
        lua_getfield(L, 4, "color");
        if (!lua_isnil(L, -1))
            color = check_color(L, lua_gettop(L));
        lua_getfield(L, 4, "align");
        if (!lua_isnil(L, -1)) {
            size_t al;
            const char *a = luaL_checklstring(L, lua_gettop(L), &al);
            if (key_is(a, al, "left"))
                align = NX_GAME_ALIGN_LEFT;
            else if (key_is(a, al, "center"))
                align = NX_GAME_ALIGN_CENTER;
            else if (key_is(a, al, "right"))
                align = NX_GAME_ALIGN_RIGHT;
            else
                luaL_errorL(L, "align must be left, center or right");
        }
    }
    if (!GAME(m)->ui_text)
        luaL_errorL(L, "ui.text unavailable");
    if (!draw_enter(L, m))
        return 0;
    printable(buf, s, len);
    DRAW(m)->ui_text(CTX(m), x, y, buf, len, (float)size, color, align);
    return 0;
}

static int u_rect(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    float x = to_float(check_finite(L, 1), 1e6), y = to_float(check_finite(L, 2), 1e6);
    float w = to_float(check_finite(L, 3), 1e6), hh = to_float(check_finite(L, 4), 1e6);
    uint32_t color = check_color(L, 5);
    if (!GAME(m)->ui_rect)
        luaL_errorL(L, "ui.rect unavailable");
    if (!draw_enter(L, m))
        return 0;
    DRAW(m)->ui_rect(CTX(m), x, y, w, hh, color);
    return 0;
}

static int norm_path(lua_State *L, int arg, char out[NX_VFS_PATH_MAX + 1])
{
    size_t len;
    const char *s = luaL_checklstring(L, arg, &len);
    return nx_vfs_path_normalize(s, len, NX_VFS_FILE, out) == NX_VFS_OK;
}

static int has_ext(const char *p, const char *ext)
{
    size_t n = strlen(p), e = strlen(ext);
    return n > e + 1 && p[n - e - 1] == '.' && memcmp(p + n - e, ext, e) == 0;
}

static int u_image(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    char path[NX_VFS_PATH_MAX + 1];
    float x, y, w, hh;
    if (!norm_path(L, 1, path) || !has_ext(path, "png"))
        luaL_argerrorL(L, 1, "not a valid png path in this mod");
    x = to_float(check_finite(L, 2), 1e6);
    y = to_float(check_finite(L, 3), 1e6);
    w = to_float(check_finite(L, 4), 1e6);
    hh = to_float(check_finite(L, 5), 1e6);
    if (!GAME(m)->ui_image)
        luaL_errorL(L, "ui.image unavailable");
    if (!draw_enter(L, m))
        return 0;
    DRAW(m)->ui_image(CTX(m), m->index, path, x, y, w, hh);
    return 0;
}

static int u_aspect(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    if (!nx_api_enter(L, m) || !GAME(m)->ui_aspect)
        return fail_nil(L);
    double aspect = GAME(m)->ui_aspect(CTX(m));
    if (!nx_finite(aspect) || aspect <= 0)
        return fail_nil(L);
    lua_pushnumber(L, aspect);
    return 1;
}

static int u_project(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    float at[3], xy[2];
    check_vec(L, 1, at);
    if (!m->h->in_ui_draw)
        luaL_errorL(L, "not in ui_draw");
    if (!nx_api_enter(L, m))
        return fail_nil(L);
    if (!GAME(m)->ui_project)
        unsupported(m, 1u << 27, "", "ui.project");
    if (!GAME(m)->ui_project || !DRAW(m)->ui_project(CTX(m), at, xy) ||
        !nx_finite(xy[0]) || !nx_finite(xy[1]))
        return fail_nil(L);
    lua_pushnumber(L, xy[0]);
    lua_pushnumber(L, xy[1]);
    return 2;
}

static int u_message(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    size_t len;
    const char *s = luaL_checklstring(L, 1, &len);
    char buf[NX_LUAU_UI_MESSAGE_MAX + 1];
    uint64_t now;
    if (len > NX_LUAU_UI_MESSAGE_MAX)
        luaL_argerrorL(L, 1, "message over 128 bytes");
    if (!GAME(m)->ui_message)
        luaL_errorL(L, "ui.message unavailable");
    if (!nx_api_enter(L, m))
        return 0;
    if (GAME(m)->in_map && !GAME(m)->in_map(CTX(m))) {
        nx_warn_once(m, NX_WARN_NO_MAP, "ui.message shows nothing while no map is running, call it in a handler");
        return 0;
    }
    now = nx_now(m->h);
    if (m->nmsgs == NX_LUAU_UI_MESSAGES_PER_S && now - m->msgs[0] < 1000000u) {
        nx_warn_once(m, NX_WARN_MESSAGE, "ui.message rate limit reached, message dropped");
        return 0;
    }
    nx_window_hit(m->msgs, &m->nmsgs, NX_LUAU_UI_MESSAGES_PER_S, now, 1000000u);
    printable(buf, s, len);
    GAME(m)->ui_message(CTX(m), buf, len);
    return 0;
}

static int a_read_text(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    char path[NX_VFS_PATH_MAX + 1];
    unsigned char *buf = NULL;
    size_t len = 0;
    if (!nx_api_enter(L, m)) {
        lua_pushnil(L);
        lua_pushliteral(L, "API call limit reached");
        return 2;
    }
    if (!norm_path(L, 1, path)) {
        lua_pushnil(L);
        lua_pushliteral(L, "invalid path");
        return 2;
    }
    if (!has_ext(path, "txt") && !has_ext(path, "gd") && !has_ext(path, "script") &&
        !has_ext(path, "luau")) {
        lua_pushnil(L);
        lua_pushliteral(L, "file type not readable");
        return 2;
    }
    m->bulk_ns += 100000u;
    if (!GAME(m)->read_file ||
        !GAME(m)->read_file(CTX(m), m->index, path, NX_LUAU_READ_TEXT_MAX, &buf, &len) ||
        len > NX_LUAU_READ_TEXT_MAX) {
        free(buf);
        lua_pushnil(L);
        lua_pushliteral(L, "not found or unreadable");
        return 2;
    }
    free(m->scratch);
    m->scratch = (char *)buf;
    m->bulk_ns += (uint64_t)len * 4u;
    lua_pushlstring(L, (const char *)buf, len);
    free(m->scratch);
    m->scratch = NULL;
    return 1;
}

static int log_level(lua_State *L, const char *level)
{
    nx_mod *m = nx_mod_of(L);
    size_t len;
    const char *s;
    int n = lua_gettop(L), i;
    if (!nx_api_enter(L, m))
        return 0;
    luaL_checkstack(L, 4, "too many arguments");
    lua_pushliteral(L, "");
    for (i = 1; i <= n; i++) {
        if (i > 1) {
            lua_pushliteral(L, "\t");
            lua_concat(L, 2);
        }
        nx_safe_tostring(L, i, NULL);
        lua_concat(L, 2);
        if (lua_objlen(L, -1) > (int)NX_LUAU_LOG_LINE_MAX)
            break;
    }
    s = lua_tolstring(L, -1, &len);
    nx_luau_log(m, level, s, len);
    return 0;
}

static int l_info(lua_State *L)
{
    return log_level(L, "info");
}

static int l_warn(lua_State *L)
{
    return log_level(L, "warn");
}

static int f_on(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    size_t len;
    const char *ev = luaL_checklstring(L, 1, &len);
    int idx = nx_event_index(ev, len), n;
    if (idx < 0)
        luaL_argerrorL(L, 1, "unknown event");
    luaL_checktype(L, 2, LUA_TFUNCTION);
    if (m->h->game.missing_events & 1u << idx)
        unsupported(m, 1u << idx, "event ", ev);
    lua_getref(L, m->ref_handlers);
    lua_rawgeti(L, -1, idx + 1);
    if (!lua_istable(L, -1)) {
        lua_pop(L, 1);
        lua_newtable(L);
        lua_pushvalue(L, -1);
        lua_rawseti(L, -3, idx + 1);
    }
    n = lua_objlen(L, -1);
    if (n >= 1024)
        luaL_errorL(L, "too many handlers for one event");
    lua_pushvalue(L, 2);
    lua_rawseti(L, -2, n + 1);
    if (m->h->game.want && !(m->h->wanted & 1u << idx)) {
        m->h->wanted |= 1u << idx;
        m->h->game.want(CTX(m), idx);
    }
    return 0;
}

int nx_require(lua_State *L)
{
    nx_mod *m = nx_mod_of(L);
    size_t len;
    const char *name = luaL_checklstring(L, 1, &len);
    char rel[NX_VFS_PATH_MAX + 1], path[NX_VFS_PATH_MAX + 32];
    char norm[NX_VFS_PATH_MAX + 1];
    const char *err = NULL;
    int r;
    if (len > 3 && memcmp(name, "zt/", 3) == 0) {
        lua_getref(L, m->ref_builtins);
        lua_pushlstring(L, name + 3, len - 3);
        lua_rawget(L, -2);
        if (lua_isnil(L, -1))
            luaL_errorL(L, "unknown built-in module '%s'", name);
        return 1;
    }
    if (len == 0 || len > 200 || nx_vfs_path_normalize(name, len, 0, rel) != NX_VFS_OK)
        luaL_errorL(L, "invalid module name");
    memcpy(path, "scripts/", 8);
    memcpy(path + 8, rel, strlen(rel));
    memcpy(path + 8 + strlen(rel), ".luau", 6);
    if (nx_vfs_path_normalize(path, strlen(path), NX_VFS_FILE, norm) != NX_VFS_OK)
        luaL_errorL(L, "invalid module name");
    lua_getref(L, m->ref_loaded);
    lua_getfield(L, -1, norm);
    if (!lua_isnil(L, -1))
        return 1;
    lua_pop(L, 1);
    lua_getref(L, m->ref_loading);
    lua_getfield(L, -1, norm);
    if (lua_type(L, -1) == LUA_TSTRING)
        lua_error(L);
    if (!lua_isnil(L, -1))
        luaL_errorL(L, "require cycle at '%s'", norm);
    lua_pop(L, 1);
    lua_pushboolean(L, 1);
    lua_setfield(L, -2, norm);
    if (m->chunks++ > 0)
        lua_setsafeenv(L, LUA_GLOBALSINDEX, 0);
    m->in_game = NX_GAME_CALL;
    r = nx_load_chunk(L, m, norm, &err);
    nx_game_done(m);
    if (r == 0)
        lua_pushfstringL(L, "cannot load module '%s': %s", norm, err);
    if (r <= 0) {
        lua_pushvalue(L, -1);
        lua_setfield(L, -3, norm);
        lua_error(L);
    }
    r = lua_pcall(L, 0, 1, 0);
    if (r != 0) {
        lua_pushnil(L);
        lua_setfield(L, -3, norm);
        lua_error(L);
    }
    if (lua_isnil(L, -1)) {
        lua_pop(L, 1);
        lua_pushboolean(L, 1);
    }
    lua_pushnil(L);
    lua_setfield(L, -3, norm);
    lua_pushvalue(L, -1);
    lua_setfield(L, -4, norm);
    return 1;
}

static void new_lib(lua_State *L, int builtins, const char *name, const luaL_Reg *fns)
{
    lua_newtable(L);
    for (; fns->name; fns++) {
        nx_push_api(L, fns);
        lua_setfield(L, -2, fns->name);
    }
    lua_pushvalue(L, -1);
    lua_setfield(L, builtins, name);
    lua_setglobal(L, name);
}

static int ref_new_table(lua_State *L)
{
    int r;
    lua_newtable(L);
    r = lua_ref(L, -1);
    lua_pop(L, 1);
    return r;
}

void nx_api_open(lua_State *L, nx_mod *m)
{
    static const luaL_Reg light[] = {{"set", light_set}, {NULL, NULL}};
    static const luaL_Reg world[] = {
        {"map_name", w_map_name}, {"map_info", w_map_info}, {"find", w_find}, {"secrets", w_secrets},
        {"raycast", w_raycast},   {"trigger", w_trigger},   {"spawn", w_spawn},
        {"control", w_control}, {"pickup", w_pickup},
        {"set_next_map", w_set_next_map}, {NULL, NULL}};
    static const luaL_Reg player[] = {
        {"inventory", p_inventory}, {"set_inventory", p_set_inventory}, {"take", p_take},
        {"get", p_get}, {"give", p_give}, {"view", p_view}, {"set_down", p_set_down}, {NULL, NULL}};
    static const luaL_Reg game[] = {
        {"skill", g_skill}, {"time", g_time}, {"build", g_build}, {"steps", g_steps},
        {"practice", g_practice}, {NULL, NULL}};
    static const luaL_Reg ghost[] = {
        {"race", ghost_race}, {"pose", ghost_pose}, {"status", ghost_status}, {NULL, NULL}};
    static const luaL_Reg ui[] = {{"text", u_text},
                                  {"rect", u_rect},
                                  {"aspect", u_aspect},
                                  {"image", u_image},
                                  {"project", u_project},
                                  {"message", u_message},
                                  {NULL, NULL}};
    static const luaL_Reg assets[] = {{"read_text", a_read_text}, {NULL, NULL}};
    static const luaL_Reg log[] = {{"info", l_info}, {"warn", l_warn}, {NULL, NULL}};
    static const luaL_Reg ent[] = {
        {"set_hp", ent_set_hp}, {"set_pos", ent_set_pos}, {"hurt", ent_hurt},
        {"kill", ent_kill}, {"push", ent_push}, {"__tostring", ent_tostring}};
    int builtins;

    m->ref_handlers = ref_new_table(L);
    m->ref_loaded = ref_new_table(L);
    m->ref_loading = ref_new_table(L);
    m->ref_nethandlers = ref_new_table(L);

    lua_createtable(L, 0, 8);
    for (int i = 0; i < 5; i++)
        nx_push_api(L, &ent[i]);
    lua_pushcclosure(L, ent_index, "__index", 5);
    lua_setfield(L, -2, "__index");
    lua_pushcfunction(L, ent_newindex, "__newindex");
    lua_setfield(L, -2, "__newindex");
    lua_pushcfunction(L, ent_eq, "__eq");
    lua_setfield(L, -2, "__eq");
    nx_push_api(L, &ent[5]);
    lua_setfield(L, -2, "__tostring");
    lua_pushliteral(L, "Entity");
    lua_setfield(L, -2, "__type");
    lua_pushliteral(L, "locked");
    lua_setfield(L, -2, "__metatable");
    lua_setreadonly(L, -1, 1);
    lua_setuserdatametatable(L, NX_TAG_ENT);

    lua_newtable(L);
    builtins = lua_gettop(L);
    new_lib(L, builtins, "light", light);
    new_lib(L, builtins, "world", world);
    new_lib(L, builtins, "player", player);
    new_lib(L, builtins, "game", game);
    new_lib(L, builtins, "ghost", ghost);
    new_lib(L, builtins, "ui", ui);
    new_lib(L, builtins, "assets", assets);
    new_lib(L, builtins, "log", log);
    nx_store_open(L);
    lua_pushvalue(L, -1);
    lua_setfield(L, builtins, "store");
    lua_setglobal(L, "store");
    nx_net_open(L, m, builtins);
    lua_setreadonly(L, builtins, 1);
    m->ref_builtins = lua_ref(L, builtins);
    lua_pop(L, 1);

    lua_pushcfunction(L, f_on, "on");
    lua_setglobal(L, "on");
    lua_pushcfunction(L, nx_require, "require");
    lua_setglobal(L, "require");
}
