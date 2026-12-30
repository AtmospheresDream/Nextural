#include "nx_moving.h"
#include "nx_engine.h"
#include "engine_platform.h"
#include "engine_gamedata.h"

#include <float.h>
#include <limits.h>
#include <math.h>
#include <stdlib.h>
#include <string.h>

enum entry {
    LIST,
    BY_ID,
    ID,
    DEAD,
    TYPE,
    TYPE_NAME,
    NAMES,
    POS,
    ORI,
    HP,
    HP_MAX,
    BOUNDS,
    BOUNDS_MAX,
    CREATE,
    ADD,
    SPAWNED,
    FREED,
    PICKUP,
    PLAYER,
    TRIGGER,
    COUNT,
    TOTAL,
    SKILL,
    SKILL_NAME,
    MAP_TIME,
    SCREEN,
    DRAW_TEXT,
    DRAW_RECT,
    MESSAGE,
    BASE_DAMAGE,
    BEAST_PLACE,
    PLACEMENT_TYPE,
    ITEM_TYPE,
    ASLEEP,
    MONSTER,
    TARGET,
    BODY,
    FRAME,
    VT_KILL,
    VT_PLACE,
    VT_LINK,
    VT_USE,
    VT_UPDATE,
    VT_HURT,
    VT_PUSH,
    PARAM,
    RIDDEN,
    LIFT_WAIT,
    LIFT_STILL,
    LIFT_UP,
    TAG,
    SENDS,
    FIELD_OFF,
    ENT_NAME,
    LOOK_YAW,
    LOOK_PITCH,
    VT_APPLY,
    ENT_KIND,
    PLAYER_DEAD,
    ARMOUR_FIELD,
    VIEW_PLACE,
    VIEW_ROTATION,
    VIEW_FOLLOW,
    LEVEL,
    TRACE_LEVEL,
    TRACE_ENTITY,
    MOVER_SHAPE,
    VT_SHAPE,
    CONTACT,
    FLAGS,
    HAND,
    BARREL,
    AMMO,
    SHELLS,
    PISTOL_CLIP,
    SMG_CLIP,
    LAUNCHER_CLIP,
    FLAME_CLIP,
    ALT_FIRE,
    DEMO,
    GUNS,
    KEYS,
    NENTRIES
};

static const struct {
    const char *id;
    nx_kind kind;
    unsigned type_or_conv;
    unsigned bytes;
    const char *custom;
} schema[NENTRIES] = {{"ent.list", NX_K_DATA, NX_T_PTR, 0, NULL},
                      {"ent.by_id", NX_K_CALL, NX_CONV_CDECL, 4, NULL},
                      {"ent.id", NX_K_FIELD, NX_T_I32, 0, NULL},
                      {"ent.dead", NX_K_FIELD, NX_T_U8, 0, NULL},
                      {"ent.type", NX_K_FIELD, NX_T_PTR, 0, NULL},
                      {"ent.type_name", NX_K_CALL, NX_CONV_THISCALL, 8, NULL},
                      {"type.names", NX_K_DATA, NX_T_PTR, 0, NULL},
                      {"ent.pos", NX_K_FIELD, NX_T_VEC3F, 0, NULL},
                      {"ent.ori", NX_K_FIELD, NX_T_F32, 0, NULL},
                      {"ent.hp", NX_K_FIELD, NX_T_F32, 0, NULL},
                      {"ent.hp_max", NX_K_FIELD, NX_T_F32, 0, NULL},
                      {"map.bounds", NX_K_DATA, NX_T_VEC3F, 0, NULL},
                      {"map.bounds_max", NX_K_DATA, NX_T_VEC3F, 0, NULL},
                      {"ent.create", NX_K_CALL, NX_CONV_CDECL, 28, NULL},
                      {"ent.add", NX_K_CALL, NX_CONV_CDECL, 4, NULL},
                      {"ent.spawned", NX_K_DETOUR, NX_CONV_CDECL, 4, NULL},
                      {"ent.freed", NX_K_DETOUR, NX_CONV_CUSTOM, 0, "eax=id_ptr"},
                      {"item.pickup", NX_K_DETOUR, NX_CONV_CUSTOM, 0, "eax=item"},
                      {"player.entity", NX_K_DATA, NX_T_I32, 0, NULL},
                      {"world.trigger", NX_K_CALL, NX_CONV_CDECL, 36, NULL},
                      {"secret.count", NX_K_DATA, NX_T_I32, 0, NULL},
                      {"secret.total", NX_K_DATA, NX_T_I32, 0, NULL},
                      {"game.skill", NX_K_DATA, NX_T_I32, 0, NULL},
                      {"game.skill_name", NX_K_CALL, NX_CONV_CUSTOM, 0, "eax=skill,esi=out"},
                      {"game.map_time", NX_K_DATA, NX_T_I32, 0, NULL},
                      {"ui.screen", NX_K_DATA, NX_T_I32, 0, NULL},
                      {"ui.draw_text", NX_K_CALL, NX_CONV_CDECL, 56, NULL},
                      {"ui.draw_rect", NX_K_CALL, NX_CONV_CDECL, 32, NULL},
                      {"ui.message", NX_K_CALL, NX_CONV_CDECL, 28, NULL},
                      {"ent.base_damage", NX_K_FIELD, NX_T_F32, 0, NULL},
                      {"beast.place", NX_K_CALL, NX_CONV_CDECL, 4, NULL},
                      {"placement.type", NX_K_FIELD, NX_T_GSTR, 0, NULL},
                      {"item.type", NX_K_FIELD, NX_T_GSTR, 0, NULL},
                      {"ent.asleep", NX_K_FIELD, NX_T_U8, 0, NULL},
                      {"ent.monster", NX_K_FIELD, NX_T_U8, 0, NULL},
                      {"ent.target", NX_K_FIELD, NX_T_I32, 0, NULL},
                      {"ent.body", NX_K_FIELD, NX_T_VEC3F, 0, NULL},
                      {"ent.frame", NX_K_FIELD, NX_T_F32, 0, NULL},
                      {"vt.kill", NX_K_FIELD, NX_T_PTR, 0, NULL},
                      {"vt.place", NX_K_FIELD, NX_T_PTR, 0, NULL},
                      {"vt.link", NX_K_FIELD, NX_T_PTR, 0, NULL},
                      {"vt.use", NX_K_FIELD, NX_T_PTR, 0, NULL},
                      {"vt.update", NX_K_FIELD, NX_T_PTR, 0, NULL},
                      {"vt.hurt", NX_K_FIELD, NX_T_PTR, 0, NULL},
                      {"vt.push", NX_K_FIELD, NX_T_PTR, 0, NULL},
                      {"ent.param", NX_K_FIELD, NX_T_GSTR, 0, NULL},
                      {"ent.ridden", NX_K_FIELD, NX_T_I32, 0, NULL},
                      {"lift.wait", NX_K_FIELD, NX_T_I32, 0, NULL},
                      {"lift.still", NX_K_FIELD, NX_T_U8, 0, NULL},
                      {"lift.up", NX_K_FIELD, NX_T_U8, 0, NULL},
                      {"ent.tag", NX_K_FIELD, NX_T_I32, 0, NULL},
                      {"ent.sends", NX_K_FIELD, NX_T_I32, 0, NULL},
                      {"field.off", NX_K_FIELD, NX_T_U8, 0, NULL},
                      {"ent.name", NX_K_FIELD, NX_T_GSTR, 0, NULL},
                      {"player.yaw", NX_K_FIELD, NX_T_F32, 0, NULL},
                      {"player.pitch", NX_K_FIELD, NX_T_F32, 0, NULL},
                      {"vt.apply", NX_K_FIELD, NX_T_PTR, 0, NULL},
                      {"ent.kind", NX_K_FIELD, NX_T_I32, 0, NULL},
                      {"player.dead", NX_K_FIELD, NX_T_U8, 0, NULL},
                      {"player.armour", NX_K_FIELD, NX_T_F32, 0, NULL},
                      {"view.place", NX_K_DATA, NX_T_VEC3F, 0, NULL},
                      {"view.rotation", NX_K_DATA, NX_T_F32, 0, NULL},
                      {"view.follow", NX_K_DATA, NX_T_I32, 0, NULL},
                      {"world.level", NX_K_DATA, NX_T_U8, 0, NULL},
                      {"world.trace_level", NX_K_CALL, NX_CONV_THISCALL, 24, NULL},
                      {"world.trace_entity", NX_K_CALL, NX_CONV_CDECL, 48, NULL},
                      {"mover.shape", NX_K_CALL, NX_CONV_THISCALL, 32, NULL},
                      {"vt.shape", NX_K_FIELD, NX_T_PTR, 0, NULL},
                      {"mover.contact", NX_K_FIELD, NX_T_F32, 0, NULL},
                      {"ent.flags", NX_K_FIELD, NX_T_U32, 0, NULL},
                      {"player.hand", NX_K_DATA, NX_T_I32, 0, NULL},
                      {"player.barrel", NX_K_DATA, NX_T_I32, 0, NULL},
                      {"player.ammo", NX_K_DATA, NX_T_I32, 0, NULL},
                      {"player.loaded", NX_K_DATA, NX_T_I32, 0, NULL},
                      {"player.pistol_clip", NX_K_DATA, NX_T_I32, 0, NULL},
                      {"player.smg_clip", NX_K_DATA, NX_T_I32, 0, NULL},
                      {"player.launcher_clip", NX_K_DATA, NX_T_I32, 0, NULL},
                      {"player.flame_clip", NX_K_DATA, NX_T_I32, 0, NULL},
                      {"input.altfire", NX_K_DATA, NX_T_U8, 0, NULL},
                      {"game.demo", NX_K_DATA, NX_T_U8, 0, NULL},
                      {"player.guns", NX_K_DATA, NX_T_I32, 0, NULL},
                      {"player.keys", NX_K_DATA, NX_T_I32, 0, NULL}};

static const nx_addr_entry *entry[NENTRIES];
static const nx_addr_table *addresses;
static nx_fn orig_spawn, orig_free, orig_pickup, orig_zone, orig_multi, orig_secret;
static int build_id, in_map;
static unsigned unsafe_dispatch;
static nx_engine_sink sink;
static void *sink_user;

enum { BUCKETS = 1024, KIND_MAX = 64, PLAYER_HP = 200, USABLE = 0x800 };
static const double rad_to_deg = 57.29577951308232;

typedef struct live_ent {
    nx_game_ent handle;
    uint32_t ptr;
    size_t slot_hint;
    char kind[KIND_MAX + 1];
    float start[3];
    struct class_name *class;
    int32_t think;
    int held, slept;
    uint8_t life, player;
    uint16_t prop_shot, placement;
    struct live_ent *next;
} live_ent;

static live_ent *entities[BUCKETS];
static uint32_t last_gen;

typedef struct class_name {
    uint32_t vtable;
    char rtti[KIND_MAX + 1], normalized[KIND_MAX + 1], factory[KIND_MAX + 1];
    int ambiguous, beast, fires;
    uint8_t monster, fish, spider, burst;
    uint32_t fn[9];
    uint16_t parts[3];
    struct class_name *next;
} class_name;

static class_name *classes[BUCKETS];

typedef struct observation {
    uint32_t ptr;
    const char *kind;
    nx_game_ent handle;
    int adding;
    struct observation *prev;
} observation;

static observation *observing;
static nx_beast_override beast_override;
static const char *const (*kinds)[2];
static size_t nkinds;
static void (*after_bind)(void);

int nx_engine_beast_ready(int damage)
{
    return orig_spawn && orig_free && entry[SPAWNED] && entry[FREED] && entry[BY_ID] &&
           entry[LIST] && entry[ID] && entry[DEAD] && entry[TYPE] && entry[TYPE_NAME] &&
           entry[HP] && (damage ? entry[BASE_DAMAGE] : entry[HP_MAX]);
}

void *nx_engine_gd_global(uint32_t address, uint32_t size, int write)
{
    return engine_memory(address, size, write);
}

void nx_engine_after_bind(void (*fn)(void)) { after_bind = fn; }

void nx_engine_beast_overrides(nx_beast_override fn) { beast_override = fn; }

static int active_map(void *ctx)
{
    (void)ctx;
    return nx_main_thread() && in_map;
}

static void *span(uint32_t base, uint32_t offset, uint32_t len, int write)
{
    if (!base || (uint64_t)base + offset + len > UINT32_MAX)
        return NULL;
    return engine_memory(base + offset, len, write);
}

static int read_at(uint32_t base, uint32_t offset, void *out, uint32_t len)
{
    const void *p = span(base, offset, len, 0);
    if (p)
        memcpy(out, p, len);
    return p != NULL;
}

static int data(enum entry e, void *out, uint32_t len)
{
    return entry[e] && read_at(entry[e]->addr, 0, out, len);
}

static void *field(uint32_t ptr, enum entry e, uint32_t len, int write)
{
    return entry[e] ? span(ptr, entry[e]->addr, len, write) : NULL;
}

static int read_field(uint32_t ptr, enum entry e, void *out, uint32_t len)
{
    return entry[e] && read_at(ptr, entry[e]->addr, out, len);
}

static int list_view(const uint8_t **slots, size_t *count)
{
    uint32_t ends[2], size;
    if (!data(LIST, ends, sizeof ends) || ends[1] <= ends[0] || (ends[0] | ends[1]) % 4)
        return 0;
    size = ends[1] - ends[0];
    if (size / 4 > NX_LUAU_FIND_MAX)
        return 0;
    *slots = span(ends[0], 0, size, 0);
    *count = size / 4;
    return *slots != NULL;
}

static int locate(uint32_t ptr, size_t *hint)
{
    const uint8_t *slots;
    size_t n;
    uint32_t p;
    if (!ptr || !list_view(&slots, &n))
        return 0;
    if (*hint < n) {
        memcpy(&p, slots + 4 * *hint, 4);
        if (ptr == p)
            return 1;
    }
    while (n) {
        memcpy(&p, slots + 4 * --n, 4);
        if (ptr == p) {
            *hint = n;
            return 1;
        }
    }
    return 0;
}

static live_ent **record(uint32_t id)
{
    live_ent **p = &entities[id % BUCKETS];
    while (*p && (*p)->handle.index != id)
        p = &(*p)->next;
    return p;
}

#if defined(NX_HAVE_NET) && defined(_WIN32) && !defined(NX_TEST_BUILD)
#include "mod_coop_rows.h"
static void unbind_row(live_ent *e)
{
    if (e && e->placement < placements.count) {
        placements.at[e->placement].removed = 1;
        e->placement = COOP_NONE;
    }
}
#else
static void unbind_row(live_ent *e) { (void)e; }
#endif

static void forget(live_ent **slot)
{
    live_ent *old = *slot;
    if (old) {
        unbind_row(old);
        *slot = old->next;
        free(old);
    }
}

static int trackable(void)
{
    return entry[FREED] && entry[ID] && entry[DEAD] && entry[BY_ID] && entry[LIST];
}

static int tracking_ready(void) { return orig_free && trackable(); }

static int handles_ready(void) { return active_map(NULL) && tracking_ready(); }

static uint32_t by_id(uint32_t id)
{
    uint64_t ret;
    if (!id || id > INT32_MAX || nx_game_call("ent.by_id", &id, 1, &ret) != 0)
        return 0;
    return (uint32_t)ret;
}

static int identity(uint32_t ptr, uint32_t *id)
{
    uint8_t dead;
    return read_field(ptr, ID, id, 4) && *id && *id <= INT32_MAX &&
           read_field(ptr, DEAD, &dead, 1) && !dead;
}

static live_ent *remember(uint32_t id, uint32_t ptr, size_t hint)
{
    live_ent **slot = record(id);
    if (*slot && (*slot)->ptr == ptr) {
        (*slot)->slot_hint = hint;
        return *slot;
    }
    if (last_gen == UINT32_MAX) {
        forget(slot);
        return NULL;
    }
    unbind_row(*slot);
    if (!*slot && !(*slot = calloc(1, sizeof **slot)))
        return NULL;
    (*slot)->kind[0] = 0;
    (*slot)->ptr = ptr;
    (*slot)->slot_hint = hint;
    (*slot)->handle.index = id;
    (*slot)->handle.gen = ++last_gen;
    (*slot)->class = NULL;
    (*slot)->think = 0;
    (*slot)->held = (*slot)->slept = 0;
    (*slot)->life = (*slot)->player = 0;
    (*slot)->prop_shot = 0;
    (*slot)->placement = UINT16_MAX;
    if (!read_field(ptr, POS, (*slot)->start, 12))
        memset((*slot)->start, 0, sizeof (*slot)->start);
    return *slot;
}

static live_ent *from_slot(uint32_t ptr, size_t hint)
{
    uint32_t id;
    if (!identity(ptr, &id) || by_id(id) != ptr)
        return NULL;
    return remember(id, ptr, hint);
}

static live_ent *from_ptr(uint32_t ptr)
{
    size_t hint = SIZE_MAX;
    return locate(ptr, &hint) ? from_slot(ptr, hint) : NULL;
}

static live_ent *from_id(uint32_t id)
{
    uint32_t ptr = by_id(id), actual;
    live_ent *old = *record(id);
    size_t hint = old ? old->slot_hint : SIZE_MAX;
    if (!locate(ptr, &hint) || !identity(ptr, &actual) || id != actual)
        return NULL;
    return remember(id, ptr, hint);
}

typedef struct {
    nx_game_ent handle;
    char kind[KIND_MAX + 1];
    float pos[3], ori[3];
    double hp, hp_max;
    int alive, has_hp, has_pos, has_ori;
} snapshot;

typedef struct {
    snapshot victim, killer;
    int by, depth;
} death;

static const death *telling;

static const snapshot *snapshot_of(uint32_t id)
{
    if (!telling || !id || !nx_main_thread())
        return NULL;
    if (id == telling->victim.handle.index)
        return &telling->victim;
    if (id != telling->killer.handle.index)
        return NULL;
    live_ent *e = *record(id);
    return e && e->handle.gen == telling->killer.handle.gen ? NULL : &telling->killer;
}

static live_ent *resolve(uint32_t id)
{
    uint32_t ptr, actual;
    live_ent **slot;
    if (!handles_ready())
        return NULL;
    slot = record(id);
    if (!*slot)
        return NULL;
    const snapshot *s = snapshot_of(id);
    if (s && s->handle.gen != (*slot)->handle.gen)
        return NULL;
    ptr = (*slot)->ptr;
    if (!locate(ptr, &(*slot)->slot_hint) || by_id(id) != ptr || !identity(ptr, &actual) ||
        actual != id) {
        forget(slot);
        return NULL;
    }
    return *slot;
}

static uint32_t generation(void *ctx, uint32_t id)
{
    const snapshot *s = snapshot_of(id);
    live_ent *e = s ? NULL : resolve(id);
    (void)ctx;
    if (!s && !e)
        s = snapshot_of(id);
    return s ? s->handle.gen : e ? e->handle.gen : 0;
}

static int map_bounds(void *ctx, float lo[3], float hi[3])
{
    if (!active_map(ctx) || !lo || !hi || !data(BOUNDS, lo, 12) || !data(BOUNDS_MAX, hi, 12))
        return 0;
    for (int i = 0; i < 3; ++i)
        if (!isfinite(lo[i]) || !isfinite(hi[i]) || lo[i] > hi[i])
            return 0;
    return 1;
}

static int clamp_pos(const float src[3], float dest[3])
{
    float lo[3], hi[3];
    if (!src || !map_bounds(NULL, lo, hi))
        return 0;
    for (int i = 0; i < 3; ++i) {
        if (!isfinite(src[i]))
            return 0;
        dest[i] = fminf(hi[i], fmaxf(lo[i], src[i]));
    }
    return 1;
}

static int read_position(live_ent *e, float out[3])
{
    return e && out && read_field(e->ptr, POS, out, 12) &&
           isfinite(out[0]) && isfinite(out[1]) && isfinite(out[2]);
}

static int position(void *ctx, uint32_t id, float out[3])
{
    const snapshot *s = snapshot_of(id);
    (void)ctx;
    if (!s)
        return read_position(resolve(id), out);
    if (!out || !s->has_pos)
        return 0;
    memcpy(out, s->pos, 12);
    return 1;
}

static int read_orientation(live_ent *e, float out[3])
{
    uint32_t me = 0;
    float yaw, pitch = 0;
    if (!e || !out)
        return 0;
    if (entry[LOOK_YAW] && entry[LOOK_PITCH] && data(PLAYER, &me, 4) && me == e->handle.index) {
        if (!read_field(e->ptr, LOOK_YAW, &yaw, 4) || !read_field(e->ptr, LOOK_PITCH, &pitch, 4))
            return 0;
    } else if (!read_field(e->ptr, ORI, &yaw, 4))
        return 0;
    if (!isfinite(yaw) || !isfinite(pitch))
        return 0;
    out[0] = (float)remainder((double)yaw * rad_to_deg, 360.0);
    out[1] = (float)(pitch * rad_to_deg);
    out[2] = 0;
    return 1;
}

static int orientation(void *ctx, uint32_t id, float out[3])
{
    const snapshot *s = snapshot_of(id);
    (void)ctx;
    if (!s)
        return read_orientation(resolve(id), out);
    if (!out || !s->has_ori)
        return 0;
    memcpy(out, s->ori, 12);
    return 1;
}

static int starting_health(live_ent *e, double *out)
{
    float max;
    if (!e || !out || !read_field(e->ptr, HP_MAX, &max, 4) || !isfinite(max) || max <= 0)
        return 0;
    *out = max;
    return 1;
}

static int health_max(void *ctx, uint32_t id, double *out)
{
    const snapshot *s = snapshot_of(id);
    (void)ctx;
    if (!s)
        return starting_health(resolve(id), out);
    if (!out || s->hp_max <= 0)
        return 0;
    *out = s->hp_max;
    return 1;
}

static int read_health(live_ent *e, double *out)
{
    float hp;
    double max;
    if (!out || !starting_health(e, &max) || !read_field(e->ptr, HP, &hp, 4) || !isfinite(hp))
        return 0;
    *out = hp;
    return 1;
}

static int health(void *ctx, uint32_t id, double *out)
{
    const snapshot *s = snapshot_of(id);
    (void)ctx;
    if (!s)
        return read_health(resolve(id), out);
    if (!out || !s->has_hp)
        return 0;
    *out = s->hp;
    return 1;
}

static int alive(void *ctx, uint32_t id)
{
    double hp;
    const snapshot *s = snapshot_of(id);
    if (s)
        return s->alive;
    live_ent *e = resolve(id);
    (void)ctx;
    return e && e->life != 2 && !(read_health(e, &hp) && hp <= 0);
}

void nx_engine_kinds(const char *const (*names)[2], size_t n)
{
    kinds = names;
    nkinds = n;
}

static const char *class_of(const char *kind)
{
    for (size_t i = 0; i < nkinds; ++i)
        if (!strcmp(kinds[i][0], kind))
            return kinds[i][1];
    return kind;
}

static int registered(void *ctx, const char *kind)
{
    uint32_t info[2], head, node;
    uint8_t nil;
    char name[256];
    if (!kind)
        return 0;
    kind = class_of(kind);
    if (!active_map(ctx) || !*kind || strlen(kind) > KIND_MAX ||
        !data(NAMES, info, sizeof info) || !info[1])
        return 0;
    head = info[0];
    if (!read_at(head, 45, &nil, 1) || nil != 1 || !read_at(head, 4, &node, 4))
        return 0;
    for (unsigned depth = 0; node != head && depth < 64 && depth < info[1]; ++depth) {
        const void *key = span(node, 12, NX_GSTR_SIZE, 0);
        long len;
        int cmp;
        if (!key || !read_at(node, 45, &nil, 1) || nil ||
            (len = nx_gstr_read(key, name, sizeof name)) < 0 || strlen(name) != (size_t)len)
            return 0;
        cmp = strcmp(kind, name);
        if (!cmp) {
            uint32_t ctor;
            return read_at(node, 40, &ctor, 4) && engine_executable(ctor);
        }
        if (!read_at(node, cmp < 0 ? 0u : 8u, &node, 4))
            return 0;
    }
    return 0;
}

static class_name *entity_class(live_ent *e)
{
    uint32_t vtable;
    class_name **slot;
    if (!read_field(e->ptr, TYPE, &vtable, 4))
        return NULL;
    slot = &classes[(vtable >> 2) % BUCKETS];
    while (*slot && (*slot)->vtable != vtable)
        slot = &(*slot)->next;
    if (!*slot && !span(vtable, 0, 4, 0))
        return NULL;
    if (!*slot && (*slot = calloc(1, sizeof **slot)))
        (*slot)->vtable = vtable;
    return *slot;
}

static void remember_kind(live_ent *e, const char *kind)
{
    class_name *c = entity_class(e);
    strcpy(e->kind, kind);
    kind = class_of(kind);
    if (c && !c->factory[0])
        strcpy(c->factory, kind);
    else if (c && strcmp(c->factory, kind))
        c->ambiguous = 1;
}

static long read_owned_name(uint32_t obj[7], char *name, size_t cap)
{
    uint32_t len, heap;
    int storage = nx_gstr_view((const uint8_t *)obj, &len, &heap);
    long n;
    if (storage < 0 || (storage == 1 && !span(heap, 0, len + 1, 0)))
        return -1;
    n = nx_gstr_read(obj, name, cap);
    nx_gstr_free(obj);
    return n;
}

static const char *runtime_class(live_ent *e, class_name *c)
{
    uint32_t obj[7] = {0};
    char name[256];
    const char *kind;
    long len;

    if (!c)
        return NULL;
    if (c->rtti[0])
        return c->rtti;
    if (!entry[TYPE_NAME])
        return NULL;
    engine_type_name(entry[TYPE_NAME]->addr, e->ptr, obj);
    len = read_owned_name(obj, name, sizeof name);
    if (len <= 0 || strlen(name) != (size_t)len)
        return NULL;
    kind = strncmp(name, "class ", 6) == 0 ? name + 6 : name;
    if (!*kind || strlen(kind) > KIND_MAX)
        return NULL;
    strcpy(c->rtti, kind);
    return c->rtti;
}

static const char *kind_of(live_ent *e)
{
    class_name *c;
    const char *kind;
    if (e->kind[0])
        return e->kind;
    c = entity_class(e);
    if (c && c->factory[0] && !c->ambiguous)
        return c->factory;
    if (c && c->normalized[0])
        return c->normalized;
    kind = runtime_class(e, c);
    if (!kind || !active_map(NULL))
        return kind;
    strcpy(c->normalized, kind);
    if (!registered(NULL, kind)) {
        for (char *p = c->normalized; *p; ++p)
            if (*p >= 'A' && *p <= 'Z')
                *p += 'a' - 'A';
        if (!registered(NULL, c->normalized))
            strcpy(c->normalized, kind);
    }
    return c->normalized;
}

static const char *map_name_of(live_ent *e)
{
    static char item[KIND_MAX + 1];
    const char *kind = kind_of(e);
    size_t n = kind ? strlen(kind) : 0;
    if (n > 4 && !strcmp(kind + n - 4, "Item")) {
        const void *name = field(e->ptr, ITEM_TYPE, NX_GSTR_SIZE, 0);
        long len = name ? nx_gstr_read(name, item, sizeof item) : 0;
        if (len > 0 && strspn(item, "abcdefghijklmnopqrstuvwxyz0123456789_") == (size_t)len)
            return item;
    }
    for (size_t i = 0; kind && i < nkinds; ++i)
        if (!strcmp(kinds[i][1], kind))
            return kinds[i][0];
    return kind;
}

static int is_me(uint32_t id)
{
    uint32_t me;
    return data(PLAYER, &me, 4) && me == id;
}

static const char *ent_kind(void *ctx, uint32_t id)
{
    const snapshot *s = snapshot_of(id);
    if (s)
        return s->kind[0] ? s->kind : NULL;
    live_ent *e = resolve(id);
    (void)ctx;
    return !e ? NULL : is_me(id) ? "player" : map_name_of(e);
}

static int is_kind(live_ent *e, const char *kind, const char *class)
{
    const char *name = kind_of(e);
    return name && (!strcmp(class, class_of(name)) || !strcmp(kind, map_name_of(e)));
}

static int other_kind(uint32_t ptr, const char *kind, const char *class)
{
    live_ent probe = {.ptr = ptr};
    class_name *c = entity_class(&probe);
    const char *name = c && !c->ambiguous ? kind_of(&probe) : NULL;
    size_t n = name ? strlen(name) : 0;
    return n && !(n > 4 && !strcmp(name + n - 4, "Item")) && strcmp(class, class_of(name)) && strcmp(kind, name);
}

static int fallen(const live_ent *e)
{
    float hp, max;
    return e->life == 2 ||
           (read_field(e->ptr, HP_MAX, &max, 4) && max > 0 && read_field(e->ptr, HP, &hp, 4) && hp <= 0);
}

static live_ent *live_slot(uint32_t ptr, size_t slot)
{
    if (!entry[HP_MAX] || !entry[HP] || entry[HP_MAX]->addr < entry[HP]->addr ||
        entry[HP_MAX]->addr < entry[ID]->addr || entry[HP_MAX]->addr < entry[DEAD]->addr ||
        entry[HP_MAX]->addr > UINT32_MAX - 4) {
        live_ent *e = from_slot(ptr, slot);
        return e && !fallen(e) ? e : NULL;
    }
    const uint8_t *b = span(ptr, 0, entry[HP_MAX]->addr + 4, 0);
    uint32_t id;
    float hp, max;
    if (!b || b[entry[DEAD]->addr])
        return NULL;
    memcpy(&id, b + entry[ID]->addr, 4);
    memcpy(&hp, b + entry[HP]->addr, 4);
    memcpy(&max, b + entry[HP_MAX]->addr, 4);
    if ((max > 0 && hp <= 0) || by_id(id) != ptr)
        return NULL;
    live_ent *e = remember(id, ptr, slot);
    return e && e->life != 2 ? e : NULL;
}

static size_t find(void *ctx, const char *kind, nx_game_ent *out, size_t cap)
{
    const uint8_t *slots;
    const char *class;
    size_t n, found = 0;
    uint32_t me = 0;
    (void)ctx;
    if (!handles_ready() || !kind || !out || !cap || !list_view(&slots, &n))
        return 0;
    if (!strcmp(kind, "player")) {
        uint32_t id;
        live_ent *e = data(PLAYER, &id, 4) ? from_id(id) : NULL;
        if (!e || fallen(e))
            return 0;
        out[0] = e->handle;
        return 1;
    }
    const char *star = strchr(kind, '*');
    size_t prefix = star ? (size_t)(star - kind) : 0;
    if (star && star[1])
        return 0;
    if (prefix)
        data(PLAYER, &me, 4);
    class = star ? NULL : class_of(kind);
    for (size_t i = 0; i < n && found < cap; ++i) {
        uint32_t ptr;
        live_ent *e;
        memcpy(&ptr, slots + i * 4, 4);
        if (!ptr || (!star && other_kind(ptr, kind, class)) || !(e = live_slot(ptr, i)))
            continue;
        if (prefix) {
            const char *name = e->handle.index == me ? "player" : map_name_of(e);
            if (!name || strncmp(name, kind, prefix))
                continue;
        } else if (!star && !is_kind(e, kind, class))
            continue;
        out[found++] = e->handle;
    }
    return found;
}

static int secrets(void *ctx, int32_t *found, int32_t *total)
{
    return active_map(ctx) && found && total && data(COUNT, found, 4) && data(TOTAL, total, 4) &&
           *found >= 0 && *total >= 0;
}

static int actor_view(live_ent *e, nx_actor *out)
{
    uint8_t asleep = 0;
    uint32_t id;
    memset(out, 0, sizeof *out);
    out->ent = e->handle;
    memcpy(out->start, e->start, sizeof out->start);
    out->kind = runtime_class(e, entity_class(e));
    if (!out->kind || !read_field(e->ptr, BODY, out->pos, 12) ||
        !read_field(e->ptr, ORI, &out->yaw, 4) || !read_field(e->ptr, HP, &out->hp, 4) ||
        !read_field(e->ptr, HP_MAX, &out->hp_max, 4) || !read_field(e->ptr, ASLEEP, &asleep, 1) ||
        !read_field(e->ptr, TARGET, &id, 4) || !read_at(e->ptr, 0x28, &out->half_height, 4))
        return 0;
    for (int i = 0; i < 3; ++i)
        if (!isfinite(out->pos[i]) || !isfinite(out->start[i]))
            return 0;
    out->asleep = asleep != 0;
    out->target = id <= INT32_MAX ? id : 0;
    return isfinite(out->yaw) && isfinite(out->hp) && isfinite(out->hp_max);
}

int nx_engine_actor(nx_game_ent ent, nx_actor *out)
{
    live_ent *e = resolve(ent.index);
    return e && e->handle.gen == ent.gen && actor_view(e, out);
}

size_t nx_engine_actors(int (*want)(const char *kind), unsigned part, unsigned parts, nx_actor *out, size_t cap)
{
    const uint8_t *slots;
    size_t n, found = 0;
    if (!handles_ready() || !parts || part >= parts || !list_view(&slots, &n))
        return 0;
    for (size_t i = n * part / parts; i < n * (part + 1) / parts && found < cap; ++i) {
        live_ent probe = {0};
        const char *kind;
        live_ent *e;
        memcpy(&probe.ptr, slots + i * 4, 4);
        if (probe.ptr && (kind = runtime_class(&probe, entity_class(&probe))) && want(kind) &&
            (e = from_slot(probe.ptr, i)) && actor_view(e, &out[found]))
            ++found;
    }
    return found;
}

void nx_engine_spare(uint32_t flags, uint32_t bits)
{
    enum { MOST = 4096 };
    static struct {
        uint32_t ptr, flags, bits;
        size_t slot;
    } spared[MOST];
    static size_t nspared;
    const uint8_t *slots;
    size_t n;
    uint32_t ptr, *held;
    while (nspared) {
        --nspared;
        if (locate(spared[nspared].ptr, &spared[nspared].slot) &&
            (held = span(spared[nspared].ptr, spared[nspared].flags, 4, 1)))
            *held |= spared[nspared].bits;
    }
    if (!bits || !list_view(&slots, &n))
        return;
    for (size_t i = 0; i < n && nspared < MOST; ++i) {
        memcpy(&ptr, slots + i * 4, 4);
        if (!ptr || !(held = span(ptr, flags, 4, 1)) || !(*held & bits))
            continue;
        spared[nspared].ptr = ptr;
        spared[nspared].flags = flags;
        spared[nspared].slot = i;
        spared[nspared++].bits = *held & bits;
        *held &= ~bits;
    }
}

static uint32_t method_address(uint32_t ptr, enum entry e)
{
    uint32_t vtable, fn;
    if (!read_field(ptr, TYPE, &vtable, 4) || !read_field(vtable, e, &fn, 4) || !engine_executable(fn))
        return 0;
    return fn;
}

static int method(uint32_t ptr, enum entry e, const uint32_t args[3])
{
    uint32_t fn = method_address(ptr, e);
    if (!fn)
        return 0;
    engine_method(fn, ptr, args);
    return 1;
}

static int set_health(void *ctx, uint32_t id, double value)
{
    live_ent *e = resolve(id);
    float hp, max;
    void *dst;
    (void)ctx;
    if (!e || !(value > 0 && value <= DBL_MAX) || !read_field(e->ptr, HP_MAX, &max, 4) ||
        !isfinite(max) || max <= 0 || !(dst = field(e->ptr, HP, 4, 1)))
        return 0;
    hp = (float)fmin(value, is_me(id) ? PLAYER_HP * fmax(1, nx_gamedata_ratio("player.start_health")) : max);
    if (hp <= 0)
        return 0;
    memcpy(dst, &hp, 4);
    return 1;
}

static void text_of(uint32_t ptr, enum entry e, char out[KIND_MAX + 1])
{
    uint32_t length, heap;
    const void *str = entry[e] && entry[e]->type_len == 16 ? field(ptr, e, NX_GSTR_SIZE, 0) : NULL;
    if (!str || nx_gstr_view(str, &length, &heap) < 0 || !length || length > KIND_MAX ||
        (heap && !span(heap, 0, length + 1, 0)) ||
        nx_gstr_read(str, out, KIND_MAX + 1) != (long)length || strlen(out) != length)
        out[0] = 0;
}

int nx_engine_param(nx_game_ent ent, char out[KIND_MAX + 1])
{
    live_ent *e = resolve(ent.index);
    if (!e || e->handle.gen != ent.gen)
        return 0;
    text_of(e->ptr, PARAM, out);
    return 1;
}

int nx_engine_ridden(nx_game_ent rider, nx_actor *lift)
{
    live_ent *e = resolve(rider.index);
    uint32_t id;
    return e && e->handle.gen == rider.gen && read_field(e->ptr, RIDDEN, &id, 4) && id && id <= INT32_MAX &&
           (e = from_id(id)) && actor_view(e, lift);
}

int nx_engine_lift(nx_game_ent ent, nx_lift *l, int write)
{
    live_ent *e = resolve(ent.index);
    float *frame;
    int32_t *wait;
    uint8_t *still, *up;
    if (!e || e->handle.gen != ent.gen || !(frame = field(e->ptr, FRAME, 4, write)) ||
        !(wait = field(e->ptr, LIFT_WAIT, 4, write)) || !(still = field(e->ptr, LIFT_STILL, 1, write)) ||
        !(up = field(e->ptr, LIFT_UP, 1, write)))
        return 0;
    if (write) {
        *frame = l->frame;
        *wait = l->wait;
        *still = l->still != 0;
        *up = l->up != 0;
    } else
        *l = (nx_lift){*frame, *wait, *still != 0, *up != 0};
    return isfinite(l->frame);
}

int nx_engine_frames(nx_game_ent ent)
{
    live_ent *e = resolve(ent.index);
    int32_t frames;
    return build_id == 17658549 && e && e->handle.gen == ent.gen && read_at(e->ptr, 0x33c, &frames, 4) ? frames : 0;
}

int nx_engine_wire(nx_game_ent ent, nx_wire *w, int write)
{
    live_ent *e = resolve(ent.index);
    int32_t *tag, *sends;
    uint8_t *off;
    uint32_t flags = 0;
    if (!e || e->handle.gen != ent.gen || !(tag = field(e->ptr, TAG, 4, write)) ||
        !(sends = field(e->ptr, SENDS, 4, write)) || !(off = field(e->ptr, FIELD_OFF, 1, 0)))
        return 0;
    if (write) {
        *tag = w->tag;
        *sends = w->sends;
        return 1;
    }
    read_field(e->ptr, FLAGS, &flags, 4);
    *w = (nx_wire){.tag = *tag, .sends = *sends, .off = *off != 0, .ready = (flags & USABLE) != 0};
    text_of(e->ptr, ENT_NAME, w->name);
    return 1;
}

static nx_use_sink use_sink;
static const char *engine_used;
static int engine_scripted;
static struct {
    uint32_t vtable, fn;
} watched[256];
static size_t nwatched;

static uint32_t own_use(uint32_t vtable)
{
    for (size_t i = 0; i < nwatched; ++i)
        if (watched[i].vtable == vtable)
            return watched[i].fn;
    return 0;
}

uint32_t ENGINE_THISCALL nx_engine_used(uint32_t ptr, uint32_t who)
{
    live_ent self = {.ptr = ptr}, *e = use_sink && handles_ready() ? from_ptr(ptr) : NULL;
    class_name *c = entity_class(&self);
    nx_used seen = {0};
    uint32_t ret, vtable, fn;
    if (!read_field(ptr, TYPE, &vtable, 4) || !(fn = own_use(vtable)))
        return 0;
    e = c && c->rtti[0] ? e : NULL;
    if (e) {
        seen = (nx_used){.ent = e->handle, .kind = c->rtti, .who = who};
        memcpy(seen.start, e->start, sizeof seen.start);
        text_of(ptr, PARAM, seen.param);
        read_field(ptr, SENDS, &seen.sends, 4);
    }
    const char *outer = engine_used;
    engine_used = e ? seen.kind : outer;
    ret = engine_method(fn, ptr, (const uint32_t[3]){who});
    engine_used = outer;
    if (e && use_sink)
        use_sink(&seen);
    return ret;
}

void nx_engine_watch_use(int (*want)(const char *kind), nx_use_sink sink_fn)
{
    const uint8_t *slots;
    size_t n;
    use_sink = sink_fn;
    if (!sink_fn || !handles_ready() || !entry[VT_USE] || !list_view(&slots, &n))
        return;
    for (size_t i = 0; i < n && nwatched < sizeof watched / sizeof watched[0]; ++i) {
        live_ent e = {0};
        class_name *c;
        uint32_t fn;
        memcpy(&e.ptr, slots + i * 4, 4);
        if (!e.ptr || !(c = entity_class(&e)) || !runtime_class(&e, c) || !want(c->rtti) || own_use(c->vtable) ||
            !read_field(c->vtable, VT_USE, &fn, 4) || !engine_executable(fn))
            continue;
        watched[nwatched].vtable = c->vtable;
        watched[nwatched++].fn = fn;
        if (!engine_patch(c->vtable + entry[VT_USE]->addr, ENGINE_USE))
            --nwatched;
    }
}

int nx_engine_use(nx_game_ent ent, uint32_t who)
{
    live_ent *e = resolve(ent.index);
    return e && e->handle.gen == ent.gen && method(e->ptr, VT_USE, (const uint32_t[3]){who});
}

int nx_engine_actor_set(const nx_actor *a, unsigned what)
{
    static const struct {
        unsigned bit;
        enum entry e;
        uint32_t len;
        size_t from;
    } parts[] = {{NX_ACTOR_YAW, ORI, 4, offsetof(nx_actor, yaw)},
                 {NX_ACTOR_FRAME, FRAME, 4, offsetof(nx_actor, frame)},
                 {NX_ACTOR_HP, HP, 4, offsetof(nx_actor, hp)},
                 {NX_ACTOR_TARGET, TARGET, 4, offsetof(nx_actor, target)}};
    live_ent *e = resolve(a->ent.index);
    float pos[3];
    uint8_t *flag;
    if (!e || e->handle.gen != a->ent.gen || !isfinite(a->yaw) || !isfinite(a->hp) || !isfinite(a->frame) || !clamp_pos(a->pos, pos))
        return 0;
    for (size_t i = 0; i < sizeof parts / sizeof parts[0]; ++i) {
        void *dst;
        if (!(what & parts[i].bit))
            continue;
        if (!(dst = field(e->ptr, parts[i].e, parts[i].len, 1)))
            return 0;
        memcpy(dst, (const char *)a + parts[i].from, parts[i].len);
    }
    if (what & NX_ACTOR_POS) {
        uint32_t args[3];
        memcpy(args, pos, sizeof args);
        if (!method(e->ptr, VT_PLACE, args))
            return 0;
    }
    if (what & NX_ACTOR_SLEEP) {
        if (!(flag = field(e->ptr, ASLEEP, 1, 1)))
            return 0;
        *flag = a->asleep != 0;
    }
    if (what & NX_ACTOR_MONSTER) {
        if (!(flag = field(e->ptr, MONSTER, 1, 1)))
            return 0;
        *flag = 1;
    }
    if (what & NX_ACTOR_REMOVE) {
        if (!(flag = field(e->ptr, DEAD, 1, 1)))
            return 0;
        *flag = 1;
    }
    if (what & NX_ACTOR_KILL)
        return method(e->ptr, VT_KILL, (const uint32_t[3]){0});
    return 1;
}

static int player_get(void *ctx, nx_game_ent *out)
{
    uint32_t id;
    live_ent *e;
    (void)ctx;
    if (!handles_ready() || !out || !data(PLAYER, &id, 4) || !(e = from_id(id)))
        return 0;
    *out = e->handle;
    return 1;
}

static int string_call(enum entry e, uint32_t *args, unsigned str_at, unsigned n,
                       const char *s, size_t len, uint64_t *ret)
{
    if (!entry[e] || nx_gstr_make(args + str_at, s, (uint32_t)len) != 0)
        return 0;
    if (nx_game_call(schema[e].id, args, n, ret) != 0) {
        nx_gstr_free(args + str_at);
        return 0;
    }
    return 1;
}

static int name_param(uint32_t ptr, const char *param)
{
    uint32_t length, heap;
    uint8_t *str = entry[PARAM] && entry[PARAM]->type_len == 16 ? field(ptr, PARAM, NX_GSTR_SIZE, 1) : NULL;
    uint32_t made[NX_GSTR_SIZE / 4];
    if (!str || nx_gstr_view(str, &length, &heap) < 0 || length || heap ||
        nx_gstr_make(made, param, (uint32_t)strlen(param)) != 0)
        return 0;
    memcpy(str + 4, made + 1, NX_GSTR_SIZE - 4);
    return 1;
}

static int spawn_named(void *ctx, const char *kind, const char *param, const float pos[3], const float ori[3],
                       nx_game_ent *out)
{
    uint32_t args[7], ptr, id;
    uint64_t ret;
    float clamped[3], yaw;
    const char *class;
    void *dst, *initial, *angle;
    observation req = {0};
    if (!handles_ready() || unsafe_dispatch || !entry[CREATE] || !entry[ADD] || !orig_spawn ||
        !entry[SPAWNED] || entry[ADD]->addr != entry[SPAWNED]->addr || !entry[POS] || !entry[ORI] ||
        !out || !registered(ctx, kind) || !clamp_pos(pos, clamped) ||
        (ori && (!isfinite(ori[0]) || !isfinite(ori[1]) || !isfinite(ori[2]))))
        return 0;
    yaw = ori ? (float)(remainder(ori[0], 360.0) / rad_to_deg) : 0;
    class = class_of(kind);
    if (!string_call(CREATE, args, 0, 7, class, strlen(class), &ret))
        return 0;
    ptr = (uint32_t)ret;
    if (!ptr)
        return 0;
    if (!read_field(ptr, ID, &id, 4) || id != UINT32_MAX ||
        !(dst = field(ptr, POS, 12, 1)) || !(angle = field(ptr, ORI, 4, 1)) ||
        !(initial = span(ptr, 0x104, 12, 1))) {
        entry[CREATE] = NULL;
        nx_log("engine: world.spawn disabled after ent.create returned an invalid entity");
        return 0;
    }
    memcpy(dst, clamped, 12);
    memcpy(initial, clamped, 12);
    memcpy(angle, &yaw, 4);
    if (param && !name_param(ptr, param))
        return 0;
    req.ptr = ptr;
    req.kind = kind;
    req.prev = observing;
    observing = &req;
    if (nx_game_call("ent.add", &ptr, 1, NULL) != 0) {
        entry[CREATE] = NULL;
        nx_log("engine: world.spawn disabled after ent.add failed");
    }
    observing = req.prev;
    if (!req.handle.gen || generation(NULL, req.handle.index) != req.handle.gen)
        return 0;
    *out = req.handle;
    return 1;
}

static int spawn(void *ctx, const char *kind, const float pos[3], const float ori[3], nx_game_ent *out)
{
    return spawn_named(ctx, kind, NULL, pos, ori, out);
}

static int place_pickup(void *ctx, const char *kind, const float pos[3], nx_game_ent *item)
{
    static const char *const gifts[] = {
        "gun_tool", "gun_pistol", "gun_shotgun", "gun_shotgun_low", "gun_subgun", "gun_remote", "gun_launcher",
        "gun_launcher_low", "gun_flame", "gun_bloop", "ammo_pistol", "ammo_shell", "ammo_shell3", "ammo_mach",
        "ammo_remote", "ammo_grenade", "ammo_grenade3", "ammo_grenadebox", "ammo_flame", "ammo_tripmine",
        "ammo_bloop", "ammo_box", "item_healthkit", "item_hp", "item_heart", "item_chocbar", "item_redkey",
        "item_bluekey", "item_greenkey", "item_boot", "item_scuba", "item_nightvision", "food_soda", "food_burger",
        "food_sixpack", "armor_low", "armor_med", "armor_high", "powerup_bucket", "powerup_damage",
        "powerup_sphere"};
    const size_t n = sizeof gifts / sizeof *gifts;
    size_t i = 0;
    while (i < n && strcmp(kind, gifts[i]))
        ++i;
    return i < n && spawn_named(ctx, "xItem", gifts[i], pos, NULL, item);
}

static int player_give(void *ctx, const char *kind, nx_game_ent *item)
{
    nx_game_ent player;
    live_ent *e;
    float pos[3], hp;
    return player_get(ctx, &player) && (e = resolve(player.index)) &&
           read_field(e->ptr, HP, &hp, 4) && hp > 0 && read_field(e->ptr, POS, pos, 12) &&
           place_pickup(ctx, kind, pos, item);
}

static int trigger(void *ctx, const char *tag)
{
    uint32_t args[9] = {0};
    int negative;
    uint64_t value = 0;
    if (!active_map(ctx) || unsafe_dispatch || !tag || !*tag || !entry[TRIGGER])
        return 0;
    negative = *tag == '-';
    if (negative)
        ++tag;
    for (; *tag; ++tag) {
        if (*tag < '0' || *tag > '9')
            return 0;
        value = value * 10 + (unsigned)(*tag - '0');
        if (value > (uint64_t)INT32_MAX + (unsigned)negative)
            return 0;
    }
    if (!value)
        return 0;
    args[0] = negative ? 0u - (uint32_t)value : (uint32_t)value;
    data(PLAYER, &args[1], 4);
    if (args[1] > INT32_MAX)
        args[1] = 0;
    ++engine_scripted;
    int called = string_call(TRIGGER, args, 2, 9, "open", 4, NULL);
    --engine_scripted;
    return called;
}

static int skill(void *ctx, const char **name, int *id)
{
    static char lower[64];
    uint32_t obj[7] = {0};
    int32_t current;
    long len;
    (void)ctx;
    if (!nx_main_thread() || !id || !name || !entry[SKILL_NAME] || !data(SKILL, &current, 4))
        return 0;
    engine_skill_name(entry[SKILL_NAME]->addr, (uint32_t)current, obj);
    len = read_owned_name(obj, lower, sizeof lower);
    if (len <= 0 || strlen(lower) != (size_t)len)
        return 0;
    for (long i = 0; i < len; ++i)
        if (lower[i] >= 'A' && lower[i] <= 'Z')
            lower[i] += 'a' - 'A';
    *name = lower;
    *id = current;
    return 1;
}

static double map_time(void *ctx)
{
    int32_t ticks;
    return active_map(ctx) && data(MAP_TIME, &ticks, 4) && ticks > 0 ? ticks / 60.0 : 0;
}

static int game_build(void *ctx)
{
    (void)ctx;
    return nx_main_thread() ? build_id : 0;
}

#include "engine_beasts.inc"
void (*nx_light_added)(nx_game_ent,const char *);
#include "engine_events.inc"
#include "engine_ui.inc"

static int set_position(void *ctx, uint32_t id, const float pos[3])
{
    live_ent *e = resolve(id);
    float clamped[3];
    void *dst;
    uint32_t link = 0;
    (void)ctx;
    if (!e || !clamp_pos(pos, clamped) || !(dst = field(e->ptr, POS, 12, 1)))
        return 0;
    if (!fallen(e) && (is_me(id) || monster(e))) {
        float body[3], was[3];
        uint32_t args[3];
        if (!read_field(e->ptr, BODY, body, sizeof body) || !read_position(e, was) ||
            !(link = method_address(e->ptr, VT_LINK)))
            return 0;
        body[0] = clamped[0];
        body[1] += clamped[1] - was[1];
        body[2] = clamped[2];
        memcpy(args, body, sizeof args);
        if (!isfinite(body[1]) || !method(e->ptr, VT_PLACE, args))
            return 0;
    }
    memcpy(dst, clamped, sizeof clamped);
    if (link)
        engine_method(link, e->ptr, (const uint32_t[3]){0});
    return 1;
}

static int velocity(void *ctx, uint32_t id, float out[3])
{
    live_ent *e = resolve(id);
    (void)ctx;
    if (!e || e->held || !out || !read_at(e->ptr, row[SPEED], out, 12))
        return 0;
    for (int i = 0; i < 3; ++i) {
        out[i] *= 60;
        if (!isfinite(out[i]))
            return 0;
    }
    return 1;
}

static int awake(void *ctx, uint32_t id, int *out)
{
    live_ent *e = resolve(id);
    uint8_t asleep;
    int32_t state;
    (void)ctx;
    if (!e || !out || !monster(e) || !read_field(e->ptr, ASLEEP, &asleep, 1) ||
        !read_at(e->ptr, row[STATE], &state, 4))
        return 0;
    *out = !(e->held ? e->slept : asleep) && state < DORMANT;
    return 1;
}

static int player_view(void *ctx, float eye[3], float direction[3])
{
    float q[4];
    int32_t follow;
    if (!active_map(ctx) || !eye || !direction || !data(VIEW_FOLLOW, &follow, 4) ||
        (follow >= 0 && (!follow || !is_me((uint32_t)follow))) || !data(VIEW_PLACE, eye, 12) ||
        !data(VIEW_ROTATION, q, 16))
        return 0;
    float x = q[0], y = q[1], z = q[2], w = q[3];
    direction[0] = -2 * (w * y + z * x);
    direction[1] = -2 * (z * y - x * w);
    direction[2] = 2 * (x * x + y * y) - 1;
    float length2 = 0;
    for (int i = 0; i < 3; ++i) {
        if (!isfinite(eye[i]) || !isfinite(q[i]))
            return 0;
        length2 += direction[i] * direction[i];
    }
    return isfinite(w) && fabsf(length2 - 1) < 0.01f;
}

typedef struct {
    uint8_t *at, bytes[0x30];
} mover_contact;

static size_t save_movers(const uint8_t *slots, size_t n, mover_contact *saved)
{
    size_t count = 0;
    for (size_t i = 0; i < n; ++i) {
        uint32_t ptr = (uint32_t)whole(slots, (uint32_t)i * 4);
        if (!ptr)
            continue;
        uint8_t *b = engine_direct(ptr);
        uint32_t table = (uint32_t)whole(b, entry[TYPE]->addr);
        if (!table || (uint32_t)whole(engine_direct(table), entry[VT_SHAPE]->addr) != entry[MOVER_SHAPE]->addr)
            continue;
        mover_contact *m = &saved[count++];
        m->at = b + entry[CONTACT]->addr;
        memcpy(m->bytes, m->at, sizeof m->bytes);
    }
    return count;
}

static uint32_t trace_entities(engine_ray ray, float *fraction)
{
    struct {
        uint8_t *at;
        uint32_t flags;
    } inside[8];
    size_t n = 0;
    uint32_t ptr;
    for (;;) {
        float result[15] = {999, 0, 0, 1, 0, 0, 1};
        ray.result = result;
        ptr = engine_trace(entry[TRACE_ENTITY]->addr, ray);
        if (!ptr || !isfinite(result[0]) || result[0] > 1) {
            ptr = 0;
            break;
        }
        if (result[0] > 0) {
            *fraction = result[0];
            break;
        }
        if (n == sizeof inside / sizeof *inside) {
            ptr = 0;
            break;
        }
        uint8_t *flags = engine_direct(ptr) + entry[FLAGS]->addr;
        inside[n].at = flags;
        memcpy(&inside[n].flags, flags, 4);
        uint32_t cleared = inside[n++].flags & ~ray.mask;
        memcpy(flags, &cleared, 4);
    }
    while (n) {
        --n;
        memcpy(inside[n].at, &inside[n].flags, 4);
    }
    return ptr;
}

static int raycast(void *ctx, const float a[3], const float b[3], uint32_t ignore, float hit[3], nx_game_ent *ent)
{
    const uint8_t *slots;
    size_t n;
    double length2 = 0;
    engine_ray ray = {.radius = 1, .ignore = ignore, .mask = 0x11};
    (void)ctx;
    if (!handles_ready() || !a || !b || !hit || !ent)
        return 0;
    *ent = (nx_game_ent){0};
    for (int i = 0; i < 3; ++i) {
        double step = (double)b[i] - a[i];
        length2 += step * step;
        ray.a[i] = a[i];
        ray.b[i] = b[i];
    }
    if (!(length2 > 0 && length2 <= NX_LUAU_RAY_MAX * NX_LUAU_RAY_MAX) || !list_view(&slots, &n))
        return 0;
    mover_contact *saved = malloc(n * sizeof *saved);
    if (!saved)
        return 0;
    float fraction = engine_level(entry[TRACE_LEVEL]->addr, entry[LEVEL]->addr, a, b), thing = 2;
    if (!(fraction >= 0 && fraction <= 1) || !engine_direct(entry[LEVEL]->addr)[0x74])
        fraction = 2;
    size_t count = save_movers(slots, n, saved);
    uint32_t ptr = trace_entities(ray, &thing);
    for (size_t i = 0; i < count; ++i)
        memcpy(saved[i].at, saved[i].bytes, sizeof saved[i].bytes);
    free(saved);
    if (ptr && thing < fraction) {
        size_t i = 0;
        while (i < n && (uint32_t)whole(slots, (uint32_t)i * 4) != ptr)
            ++i;
        live_ent *e = i < n ? from_slot(ptr, i) : NULL;
        if (!e)
            return 0;
        *ent = e->handle;
        fraction = thing;
    }
    if (fraction > 1)
        return 0;
    for (int i = 0; i < 3; ++i)
        hit[i] = a[i] + fraction * (b[i] - a[i]);
    return 1;
}

static int hit_ready(void)
{
    return trackable() && entry[SPAWNED] && entry[TYPE] && entry[TYPE_NAME] && entry[VT_HURT] &&
           entry[VT_APPLY] && entry[ENT_KIND] && row[OWNER] && addresses && addresses->nsites &&
           nx_hook_ok("beast.hurt_bone");
}

static int monster_ready(void)
{
    return trackable() && entry[TYPE] && entry[TYPE_NAME] && entry[VT_KILL] && row[KILL_HOOK];
}

static int death_ready(void)
{
    return hit_ready() && monster_ready() && row[STATE] && entry[PLAYER] && entry[PLAYER_DEAD] &&
           entry[HP] && entry[HP_MAX] && entry[POS] && entry[ORI];
}

static void want(void *ctx, int event)
{
    (void)ctx;
    if (!nx_main_thread())
        return;
    if (event == NX_EV_DAMAGE && hit_ready())
        want_damage = 1;
    else if (event == NX_EV_DEATH && death_ready())
        want_death = 1;
    else if (event == NX_EV_SHOT || event == NX_EV_RELOAD || event == NX_EV_WEAPON_CHANGE) {
        if (!(missing_weapons() & (1u << event)))
            weapon_wanted |= 1u << event;
        return;
    } else
        return;
    arm_map();
}

#include "engine_rules.inc"

void nx_engine_map_reset(void)
{
    if (!nx_main_thread())
        return;
    in_map = map_steps = 0;
    reset_controls();
    reset_hits();
#ifdef NX_MAP_PLACEMENTS
    reset_rows();
#endif
    nheard = 0;
    for (size_t i = 0; i < BUCKETS; ++i) {
        while (entities[i])
            forget(&entities[i]);
        while (classes[i]) {
            class_name *c = classes[i];
            classes[i] = c->next;
            free(c);
        }
    }
    for (observation *o = observing; o; o = o->prev)
        o->ptr = 0;
    reset_contacts();
}

int nx_engine_init(nx_ctx *ctx)
{
    const nx_addr_table *t = NULL;
    if (!nx_main_thread() || !ctx)
        return 0;
    nx_engine_map_reset();
    for (size_t i = 0; i < nx_addr_ntables; ++i)
        if (nx_addr_tables[i].build == ctx->build)
            t = &nx_addr_tables[i];
    build_id = t && t->build <= INT_MAX ? (int)t->build : 0;
    addresses = t;
    weapon_wanted = 0;
    want_damage = want_death = 0;
    memset(entry, 0, sizeof entry);
    for (size_t i = 0; i < NENTRIES; ++i) {
        long k = nx_addr_index(t, schema[i].id);
        const nx_addr_entry *e;
        if (k < 0 || !nx_hook_ok(schema[i].id))
            continue;
        e = &t->entries[k];
        if (e->kind == schema[i].kind && e->arg_bytes == schema[i].bytes &&
            (e->type ? e->type : e->conv) == schema[i].type_or_conv &&
            (!schema[i].custom || (e->custom && !strcmp(schema[i].custom, e->custom))))
            entry[i] = e;
    }
    messages_enable(entry[MESSAGE] != NULL);
    beasts_init();
    return build_id != 0;
}

void nx_engine_frame(nx_ctx *ctx, int map)
{
    (void)ctx;
    if (!nx_main_thread() || !build_id)
        return;
    in_map = map != 0;
    ending = 0;
    if (in_map) {
        if (want_damage || want_death) {
            if (!seeded)
                arm_map();
            else
                look_all();
        }
        advance_controls();
        advance_contacts();
        ++map_steps;
    }
    if (!fading_in())
        flush_messages();
}

void nx_engine_shutdown(nx_ctx *ctx)
{
    (void)ctx;
    if (!nx_main_thread())
        return;
    messages_enable(0);
    nx_engine_map_reset();
    beast_override = NULL;
    kinds = NULL;
    nkinds = 0;
    sink = NULL;
    sink_user = NULL;
    beasts_on = 0;
    want_damage = want_death = 0;
    addresses = NULL;
    nx_engine_beast_watch(NULL);
    build_id = 0;
    memset(entry, 0, sizeof entry);
}

void nx_engine_set_sink(nx_engine_sink fn, void *user)
{
    if (nx_main_thread()) {
        sink = fn;
        sink_user = user;
    }
}

void nx_engine_fill_api(nx_game_api *api)
{
    if (!api)
        return;
    if (after_bind) {
        void (*ready)(void) = after_bind;
        after_bind = NULL;
        ready();
    }
    api->missing_events = 0;
    if (!hit_ready())
        api->missing_events |= 1u << NX_EV_DAMAGE;
    if (!death_ready())
        api->missing_events |= 1u << NX_EV_DEATH;
    if (!trackable() || !entry[PICKUP] || !entry[PLAYER])
        api->missing_events |= (1u << NX_EV_PICKUP) | (1u << NX_EV_PICKUP_TAKEN);
    if (!entry[POS] || !entry[TYPE] || !entry[TYPE_NAME])
        api->missing_events |= 1u << NX_EV_PICKUP_TAKEN;
    api->missing_events |= missing_weapons();
    api->flush_events = flush_events;
    api->want = want;
    api->in_map = active_map;
    api->map_bounds = map_bounds;
    api->ent_gen = generation;
    api->ent_kind = ent_kind;
    api->ent_alive = alive;
    api->ent_pos = position;
    api->ent_ori = orientation;
    api->ent_hp = health;
    api->ent_hp_max = health_max;
    api->ent_set_hp = set_health;
    api->ent_set_pos = set_position;
    api->ent_vel = trackable() && row[SPEED] ? velocity : NULL;
    api->ent_awake = monster_ready() && entry[ASLEEP] && row[STATE] ? awake : NULL;
    api->ent_order = monster_ready() && entry[VT_HURT] && entry[VT_PUSH] && entry[PLAYER] &&
                     entry[HP] && entry[ARMOUR_FIELD] && row[GIB_HP] ? ent_order : NULL;
    api->raycast = trackable() && entry[TYPE] && entry[FLAGS] && entry[LEVEL] && entry[TRACE_LEVEL] &&
                   entry[TRACE_ENTITY] && entry[MOVER_SHAPE] && entry[VT_SHAPE] && entry[CONTACT] ? raycast : NULL;
    api->find = find;
    api->secrets = secrets;
    api->trigger = trigger;
    api->kind_registered = registered;
    api->spawn = spawn;
    api->player_get = player_get;
    api->player_view = entry[PLAYER] && entry[VIEW_PLACE] && entry[VIEW_ROTATION] && entry[VIEW_FOLLOW] ?
                       player_view : NULL;
    api->player_give = player_give;
    api->inventory = inventory;
    api->control = control;
    api->pickup = place_pickup;
    api->skill = skill;
    api->time = map_time;
    api->build = game_build;
    api->ui_aspect = ui_aspect;
    api->ui_text = ui_text;
    api->ui_rect = ui_rect;
    api->ui_message = ui_message;
}

int nx_engine_glow(nx_game_ent ent, float *rgb, float *rotation, int write, unsigned flags)
{
    live_ent *e = resolve(ent.index);
    if (!e || e->handle.gen != ent.gen || !row[ROTATION] || !row[SHOWN])
        return 0;
    uint8_t shown;
    if (!read_at(e->ptr, row[SHOWN], &shown, 1) || !shown)
        return 0;
    static uint32_t field_light;
    if (!field_light)
        field_light = nx_addr_of("ent.light");
    uint32_t light = (flags & NX_TINT) ? row[TINT] : field_light;
    if (rgb && light) {
        void *at = span(e->ptr, light, 12, write);
        if (!at)
            return 0;
        if (write)
            memcpy(at, rgb, 12);
        else
            memcpy(rgb, at, 12);
    }
    if (rotation) {
        void *at = span(e->ptr, row[ROTATION], 16, write);
        if (!at)
            return 0;
        if (write)
            memcpy(at, rotation, 16);
        else
            memcpy(rotation, at, 16);
    }
    if (flags & 60) {
        const char *kind = runtime_class(e, entity_class(e));
        if (kind && (!strcmp(kind, "xBeachBall") || !strcmp(kind, "xBasketBall") || !strcmp(kind, "xHeavyBall") ||
                     !strcmp(kind, "xBarrel") || !strcmp(kind, "xCrate") || !strcmp(kind, "xExploBarrel") ||
                     !strcmp(kind, "xFireBarrel") || !strcmp(kind, "xSoccerBall") || !strcmp(kind, "xIceCube") ||
                     !strcmp(kind, "xOil") || !strcmp(kind, "xTrashBag") || !strcmp(kind, "xTrashCrate") ||
                     !strcmp(kind, "xExploCrate") || !strcmp(kind, "xOfficeChair"))) {
            uint32_t *bits = field(e->ptr, FLAGS, 4, 1);
            if (bits) {
                if (flags & 12)
                    *bits = (*bits & ~0x04000000u) | ((flags & 4) ? 0x04000000u : 0);
                if (flags & 48)
                    *bits = (*bits & ~0x20000u) | ((flags & 16) ? 0x20000u : 0);
            }
        }
    }
    return light != 0;
}
