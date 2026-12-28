#include "nx_engine.h"
#include "engine_gamedata.h"
#include "engine_platform.h"
#include "nx_loader.h"
#include "nx_sha256.h"

#include <assert.h>
#include <math.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { BASE = 0x1000, ARRAY = 0x3000, HEAD = 0x3100, ROOT = 0x3200, CHILD = 0x3300, GIFT = 0x3380,
       PLAYER = 0x4000, ITEM = 0x4200, ZONE = 0x4400, SECRET = 0x4600, CREATED = 0x4800,
       VTABLE = 0x5000, HEAP = 0x9000 };
static uint8_t image[0x40000], verified[160];
static uint32_t ids[2048], next_id, heap_at = HEAP, inaccessible, readonly;
static unsigned nslots, ncreated, nzone, nmulti, nsecret, nmessages, ntext, nrect, ngl;
static unsigned ev_count[NX_EV_COUNT], ntriggers, forbidden_reads, locks, by_id_calls;
static uint32_t trigger_args[2];
static char message_text[256];
static uint32_t drawn[14];
static float rgba[4], moved[2];
static int cancel, free_on_spawn, replace_on_secret, malformed_create;
static nx_luau_event last;
static nx_game_api api;
static pthread_t main_thread;
static nx_ctx context;
static unsigned heap_strings, override_calls;
static const char *expected_source;
static double start_health = 1;
static int override_event, nested_add;
enum { WALK_ITEM = 0x7200, BEAST = 0x7000, PLACEMENT = 0x7400, SECOND_BEAST = 0x7600, BIG_TYPE = 0x5100,
       SHOT_TYPE = 0x5200, SHOT = 0x7a00, SHOT_NODE = 0x7c00, BIG = 0x8000, STEP = 0x1f00 };

void (*nx_ui_text_seen)(double left, double top, double wide, double tall);
static int overflow_logs;
void nx_log(const char *fmt, ...)
{
    assert(fmt && *fmt);
    overflow_logs += strstr(fmt, "256 deaths") != NULL;
}

static const nx_addr_entry *entry_for(const char *name)
{
    long i = nx_addr_index(nx_addr_tables, name);
    assert(i >= 0);
    return &nx_addr_tables[0].entries[i];
}

uint32_t nx_addr_of(const char *name)
{
    return nx_hook_ok(name) ? entry_for(name)->addr : 0;
}

int nx_hook_ok(const char *name)
{
    long i = nx_addr_index(nx_addr_tables, name);
    return i >= 0 && verified[i];
}

int nx_main_thread(void) { return pthread_equal(main_thread, pthread_self()); }
void nx_read_lock(void) { ++locks; }
void nx_read_unlock(void) { assert(locks); --locks; }

static unsigned name_lookups;

enum {
    BRUTE = 0xa000, FISH = 0xa400, SPIDER = 0xa800, BLOOP = 0xac00, RANDOM = 0xb000,
    CORPSE = 0xb400, KICK = 0xb800, BULLET = 0xbc00, OTHER = 0xc000, GUEST = 0xc400,
    MINE = 0xc800, COPY = 0xd000, HURT = 0x1800, APPLY, PUSH, PLAYER_KILL, PLACE, LINK
};
static const char *const names_by_slot[] = {
    "xBrute", "xFish", "xSpiderBomb", "xMiniBloop", "xRandEn", "xHollow", "xKickBull",
    "xPipeBull", "xHunter", "xFemBrute", "xDeepMine"
};
static unsigned npatches, originals, traces, pushes;
static float scale_hit = 1, level_fraction, entity_fraction;
static int head_hit, remove_in_handler, free_in_hurt, nested, placing, kill_inside, check_spawn;
static uint32_t ray_target, starts[9], nested_target;
static nx_luau_event deaths[300], hits[300];
static unsigned ndied, nhits;
static nx_game_order next_order;
static int enqueue_at, edit;
static double edited;
static uint32_t check_snapshot;
static int heal_killer;
static int trigger_on_death;
static int ending;

uint8_t *engine_direct(uint32_t ptr)
{
    assert(ptr >= BASE && ptr - BASE < sizeof image && (!inaccessible || ptr != inaccessible));
    return image + (ptr - BASE);
}

int engine_image(uint32_t ptr) { return ptr >= VTABLE && ptr < 0x6000; }

void *engine_memory(uint32_t addr, uint32_t len, int write)
{
    name_lookups += addr == nx_addr_of("type.names");
    if (inaccessible && addr >= inaccessible && addr < inaccessible + 0x200) {
        ++forbidden_reads;
        return NULL;
    }
    if (write && readonly && addr >= readonly && addr < readonly + 0x200)
        return NULL;
    if (addr < BASE || !len || (uint64_t)addr + len > BASE + sizeof image)
        return NULL;
    return image + (addr - BASE);
}

int engine_executable(uint32_t addr) { return addr >= BASE && addr < 0x2000; }

static int hash_image(uint32_t addr, uint32_t len, uint8_t out[32])
{
    const void *p = engine_memory(addr, len, 0);
    if (!p)
        return -1;
    nx_sha256(p, len, out);
    return 0;
}

static void put(uint32_t ptr, const void *value, uint32_t n)
{
    void *p = engine_memory(ptr, n, 1);
    assert(p);
    memcpy(p, value, n);
}

static void word(uint32_t ptr, uint32_t n) { put(ptr, &n, 4); }
static void number(uint32_t ptr, float n) { put(ptr, &n, 4); }

static uint32_t get(uint32_t ptr)
{
    uint32_t v;
    const void *p = engine_memory(ptr, 4, 0);
    assert(p);
    memcpy(&v, p, 4);
    return v;
}

static float as_float(uint32_t bits)
{
    float f;
    memcpy(&f, &bits, 4);
    return f;
}

static uint32_t at(uint32_t ptr, const char *field)
{
    return ptr + entry_for(field)->addr;
}

int nx_gstr_make(void *str, const char *s, uint32_t len)
{
    uint8_t *o = str;
    uint32_t cap = len > NX_GSTR_INLINE ? len : NX_GSTR_INLINE;
    memset(o, 0, NX_GSTR_SIZE);
    if (len > NX_GSTR_INLINE) {
        put(heap_at, s, len);
        memcpy(o + 4, &heap_at, 4);
        heap_at += len + 1;
        ++heap_strings;
    } else
        memcpy(o + 4, s, len);
    memcpy(o + 20, &len, 4);
    memcpy(o + 24, &cap, 4);
    return 0;
}

long nx_gstr_read(const void *str, char *out, size_t cap)
{
    uint32_t len, heap;
    int k = nx_gstr_view(str, &len, &heap);
    const void *p = k == 1 ? engine_memory(heap, len, 0) : (const uint8_t *)str + 4;
    if (k < 0 || len >= cap || !p)
        return -1;
    memcpy(out, p, len);
    out[len] = 0;
    return (long)len;
}

void nx_gstr_free(void *str)
{
    uint32_t len, heap;
    if (nx_gstr_view(str, &len, &heap) == 1) {
        assert(heap_strings);
        --heap_strings;
    }
    memset(str, 0, NX_GSTR_SIZE);
}

void engine_skill_name(uint32_t addr, uint32_t id, void *out)
{
    assert(addr == nx_addr_of("game.skill_name") && id == 2);
    nx_gstr_make(out, "Mixed CASE", 10);
}

void engine_type_name(uint32_t addr, uint32_t ent, void *out)
{
    const char *name = ent == BEAST || ent == SECOND_BEAST ? "class xBrute"
                       : ent == BIG                        ? "class xBrute"
                       : ent == SHOT                       ? "class xBruteBull"
                       : ent == WALK_ITEM                  ? "class xWalkItem"
                       : ent == PLAYER                     ? "class xFpsMove"
                                                           : "class HealthPickup";
    assert(addr == nx_addr_of("ent.type_name") && get(at(ent, "ent.type")) >= VTABLE);
    if (ent >= BRUTE && ent <= MINE)
        name = names_by_slot[(ent - BRUTE) / 0x400];
    nx_gstr_make(out, name, (uint32_t)strlen(name));
}

static uint32_t method_fn, method_ent, method_args[3];
static float walking[3], linked[3];
static uint32_t placed;
static unsigned updates;
static void simulate(uint32_t fn, uint32_t ptr, float amount, uint32_t source, uint32_t part);

uint32_t engine_method(uint32_t fn, uint32_t ent, const uint32_t args[3])
{
    method_fn = fn;
    method_ent = ent;
    memcpy(method_args, args, sizeof method_args);
    updates += ent == SHOT && fn == STEP;
    if (fn == PLACE) {
        assert(!placed);
        placed = ent;
        memcpy(walking, args, sizeof walking);
        put(at(ent, "ent.body"), walking, sizeof walking);
        put(at(ent, "ent.pos"), walking, sizeof walking);
    } else if (fn == LINK) {
        assert(placed == ent);
        placed = 0;
        memcpy(linked, engine_direct(at(ent, "ent.pos")), sizeof linked);
    } else if (fn == ENGINE_HURT || fn == ENGINE_APPLY) {
        engine_hit h = {.ecx = ent, .amount = as_float(args[0]), .source = args[1], .part = args[2]};
        if (fn == ENGINE_HURT)
            nx_engine_hurt_entry(&h);
        else
            nx_engine_apply_entry(&h);
    } else if (fn >= HURT && fn <= PLAYER_KILL)
        simulate(fn, ent, as_float(args[0]), args[1], args[2]);
    return 77;
}

uint32_t nx_engine_used(uint32_t ptr, uint32_t who);
static uint32_t patched;

int engine_patch(uint32_t slot, uint32_t fn)
{
    patched = slot;
    if (fn != ENGINE_USE) {
        assert(engine_image(slot));
        word(slot, fn);
        ++npatches;
    }
    return 1;
}

float engine_level(uint32_t fn, uint32_t level, const float *a, const float *b)
{
    assert(fn == nx_addr_of("world.trace_level") && level == nx_addr_of("world.level"));
    assert(a[0] == 10 && b[0] == 110);
    word(level + 0x74, level_fraction != 999);
    return level_fraction;
}

uint32_t engine_trace(uint32_t fn, engine_ray ray)
{
    assert(fn == nx_addr_of("world.trace_entity") && ray.a[0] == 10 && ray.b[0] == 110);
    assert(ray.radius == 1 && !ray.owner && !ray.team && ray.mask == 0x11);
    for (int i = 0; i < 15; ++i)
        assert(ray.result[i] == (i == 0 ? 999 : i == 3 || i == 6 ? 1 : 0));
    ++traces;
    memset(engine_direct(at(BRUTE, "mover.contact")), 11, 0x30);
    for (int i = 0; i < 9 && starts[i]; ++i)
        if (get(at(starts[i], "ent.flags")) & ray.mask) {
            ray.result[0] = i ? -1 : 0;
            return starts[i];
        }
    ray.result[0] = entity_fraction;
    return ray_target && get(at(ray_target, "ent.id")) != ray.ignore ? ray_target : 0;
}

static nx_used used;
static unsigned uses;

static void note_use(const nx_used *u)
{
    used = *u;
    ++uses;
}

static int pickup_kind(const char *kind) { return !strcmp(kind, "HealthPickup"); }

int engine_rect_begin(const float color[4], const float shift[2])
{
    assert(nx_main_thread() && !ngl);
    ++ngl;
    memcpy(rgba, color, sizeof rgba);
    memcpy(moved, shift, sizeof moved);
    return 1;
}

void engine_rect_end(void) { assert(ngl == 1); --ngl; }

static const nx_hook_bind *binding(const char *id)
{
    for (size_t i = 0; i < nx_engine_nbinds; ++i)
        if (!strcmp(id, nx_engine_binds[i].id))
            return &nx_engine_binds[i];
    abort();
}

static void notify(const char *id, nx_regs *r)
{
    ((nx_notify_fn)binding(id)->handler)(r);
}

static void retire(uint32_t ptr)
{
    nx_regs r = {0};
    uint32_t id = get(at(ptr, "ent.id"));
    r.eax = at(ptr, "ent.id");
    notify("ent.freed", &r);
    ids[id] = 0;
    for (unsigned i = 0; i < nslots; ++i)
        if (get(ARRAY + 4 * i) == ptr)
            word(ARRAY + 4 * i, 0);
}

static void blank(uint32_t ptr)
{
    memset(engine_memory(ptr, 0x200, 1), 0, 0x200);
    word(at(ptr, "ent.id"), UINT32_MAX);
    word(at(ptr, "ent.type"), ptr == PLAYER ? VTABLE : VTABLE + 4);
    number(at(ptr, "ent.hp"), 80);
    number(at(ptr, "ent.hp_max"), 100);
}

static void add_orig(uint32_t ptr)
{
    if (get(at(ptr, "ent.id")) != UINT32_MAX)
        return;
    assert(nslots < 64 && next_id < 2048);
    word(at(ptr, "ent.id"), next_id);
    ids[next_id++] = ptr;
    word(ARRAY + 4 * nslots++, ptr);
    word(nx_addr_of("ent.list") + 4, ARRAY + 4 * nslots);
    if (check_spawn)
        assert(get(at(get(ptr), "vt.hurt")) == ENGINE_HURT);
    if (placing)
        nx_engine_hurt_entry(&(engine_hit){.ecx = ptr, .amount = 100, .source = 4});
    if (ptr == BEAST && nested_add) {
        nested_add = 0;
        const char *outer = expected_source;
        expected_source = NULL;
        nx_gamedata_spawned(SECOND_BEAST, 0, 0);
        expected_source = outer;
    }
    if (free_on_spawn) {
        retire(ptr);
        inaccessible = ptr;
    }
}

typedef void (*add_fn)(uint32_t);
typedef void (*zone_fn)(uint32_t, uint32_t);

static void add(uint32_t ptr) { ((add_fn)binding("ent.spawned")->handler)(ptr); }
static void orig_z(uint32_t ptr, uint32_t id) { assert(ptr && id); ++nzone; }
static void orig_m(uint32_t ptr, uint32_t id) { assert(ptr && id); ++nmulti; }
static int taken, offers;
static void orig_pickup(uint32_t ptr)
{
    assert(ptr == ITEM);
    ++offers;
    if (taken) {
        word(at(ptr, "ent.dead"), 1);
        number(at(ptr, "ent.pos"), 99);
    }
    if (taken == 2) {
        retire(ptr);
        inaccessible = ptr;
    }
}

static void orig_s(uint32_t ptr, uint32_t id)
{
    uint32_t count = nx_addr_of("secret.count");
    assert(id);
    ++nsecret;
    if (!get(at(ptr, "ent.dead"))) {
        word(at(ptr, "ent.dead"), 1);
        word(count, get(count) + 1);
    }
    if (replace_on_secret) {
        retire(ptr);
        inaccessible = ptr;
    }
}

static void dummy(void) {}

static float struck_by;
static int32_t struck_who, struck_part;
static unsigned nbones, nkilled, nplayed;

static uint32_t orig_struck(uint32_t ptr, float damage, int32_t who, int32_t part)
{
    float hp = as_float(get(at(ptr, "ent.hp"))) - damage;
    struck_by = damage;
    struck_who = who;
    struck_part = part;
    number(at(ptr, "ent.hp"), hp);
    if (hp <= 0)
        word(at(ptr, "ent.state"), UINT32_MAX);
    return 0;
}
static uint32_t orig_head(uint32_t ptr, int32_t bone, float damage)
{
    assert(ptr && bone >= 0 && damage > 0);
    ++nbones;
    if (head_hit)
        nx_engine_hurt_entry(&(engine_hit){.ecx = ptr, .amount = damage, .ret = 0x9130, .source = UINT32_MAX});
    return 0;
}
static uint32_t orig_killed(uint32_t ptr)
{
    ++nkilled;
    word(at(ptr, "ent.dead"), 1);
    return 0;
}
typedef struct {
    uint32_t w[7];
} name28;
typedef uint32_t(*hurt_fn_t)(uint32_t, float, int32_t, int32_t);
typedef uint32_t(*kill_fn_t)(uint32_t);
typedef uint32_t (*sound_fn_t)(name28, float, float, float, float);
static uint32_t orig_played(name28 name, float x, float y, float z, float volume)
{
    assert(isfinite(x + y + z + volume));
    nx_gstr_free(name.w);
    ++nplayed;
    return 0;
}

static int pellets, move_rounds, to_hand;
static uint32_t source_id, fire_site;

static void test_dispatch(void)
{
    for (int i = 0; i < pellets; ++i) {
        blank(SHOT);
        word(at(SHOT, "ent.owner"), source_id);
        nx_gamedata_spawned(SHOT, fire_site, 0);
        if (!free_on_spawn)
            retire(SHOT);
        inaccessible = 0;
    }
    if (to_hand)
        word(nx_addr_of("player.hand"), (unsigned)to_hand);
}

static void test_transfer(uint32_t ptr)
{
    assert(ptr == PLAYER || ptr == ITEM);
    if (move_rounds) {
        word(nx_addr_of("player.loaded"), 11);
        if (move_rounds == 2)
            word(nx_addr_of("player.ammo") + 12, 3);
    }
}

static void weapon_events(void)
{
    put(0x170b, "\xe8", 1);
    word(0x170c, nx_addr_of("ent.spawned") - 0x1710);
    nx_fn fire = binding("weapon.dispatch")->handler;
    add_fn transfer = (add_fn)binding("weapon.transfer")->handler;
    api.want(NULL, NX_EV_SHOT);
    api.want(NULL, NX_EV_RELOAD);
    api.want(NULL, NX_EV_WEAPON_CHANGE);
    word(nx_addr_of("player.hand"), 3);
    word(nx_addr_of("player.barrel"), 4);
    word(nx_addr_of("player.loaded"), 9);
    word(nx_addr_of("player.ammo") + 12, 5);
    transfer(PLAYER);
    move_rounds = 1;
    transfer(PLAYER);
    word(nx_addr_of("player.loaded"), 9);
    move_rounds = 2;
    transfer(ITEM);
    word(nx_addr_of("player.loaded"), 9);
    word(nx_addr_of("player.ammo") + 12, 5);
    transfer(PLAYER);
    assert(!ev_count[NX_EV_RELOAD]);
    nx_engine_tell(0);
    assert(ev_count[NX_EV_RELOAD] == 1 && last.num == 2 && last.loaded == 11 && last.reserve == 3);
    fire();
    source_id = 5;
    pellets = 1;
    fire_site = 0x1710;
    fire();
    source_id = 4;
    fire_site = 0;
    fire();
    fire_site = 0x1710;
    free_on_spawn = 1;
    fire();
    free_on_spawn = 0;
    source_id = 5;
    pellets = 3;
    test_dispatch();
    source_id = 4;
    test_dispatch();
    nx_engine_tell(0);
    assert(!ev_count[NX_EV_SHOT]);
    pellets = 26;
    fire();
    assert(!ev_count[NX_EV_SHOT]);
    nx_engine_tell(0);
    assert(ev_count[NX_EV_SHOT] == 1 && last.num == 26 && last.ent.index == 4);
    assert(!strcmp(last.str, "gun_shotgun") && !strcmp(last.str2, "alt"));
    word(nx_addr_of("player.barrel"), 2);
    pellets = 7;
    fire();
    api.flush_events(NULL);
    assert(ev_count[NX_EV_SHOT] == 2 && last.num == 7 && !strcmp(last.str2, "primary"));
    nx_engine_tell(0);
    assert(ev_count[NX_EV_SHOT] == 2);
    pellets = 0;
    to_hand = 2;
    fire();
    fire();
    nx_engine_tell(0);
    assert(ev_count[NX_EV_WEAPON_CHANGE] == 1 && !strcmp(last.str, "gun_pistol"));
    assert(!strcmp(last.str2, "gun_shotgun") && ev_count[NX_EV_SHOT] == 2);
    to_hand = 0;
    word(nx_addr_of("player.hand"), 0);
    fire();
    nx_engine_tell(0);
    assert(ev_count[NX_EV_WEAPON_CHANGE] == 2 && !strcmp(last.str, "none"));
    word(nx_addr_of("player.hand"), 11);
    fire();
    nx_engine_tell(0);
    assert(ev_count[NX_EV_WEAPON_CHANGE] == 2);
    word(nx_addr_of("player.hand"), 1);
    fire();
    fire();
    nx_engine_tell(0);
    assert(ev_count[NX_EV_WEAPON_CHANGE] == 3 && !strcmp(last.str2, "none") && !strcmp(last.str, "gun_tool"));
    word(nx_addr_of("player.hand"), 2);
    fire();
    nx_engine_tell(0);
    assert(ev_count[NX_EV_WEAPON_CHANGE] == 4 && !strcmp(last.str2, "gun_tool") && !strcmp(last.str, "gun_pistol"));
    nx_engine_map_reset();
    nx_engine_frame(NULL, 1);
    word(nx_addr_of("player.hand"), 1);
    fire();
    nx_engine_tell(0);
    assert(ev_count[NX_EV_WEAPON_CHANGE] == 4);
    nslots = 1;
    next_id = 5;
    word(nx_addr_of("ent.list") + 4, ARRAY + 4);
    ev_count[NX_EV_SPAWN] = 0;
}

static void install(void)
{
    const nx_fn orig[] = {(nx_fn)add_orig, dummy, (nx_fn)orig_pickup, (nx_fn)orig_z, (nx_fn)orig_m, (nx_fn)orig_s,
                          (nx_fn)orig_struck, (nx_fn)orig_struck, (nx_fn)orig_head, (nx_fn)orig_killed,
                          (nx_fn)orig_played, test_dispatch, (nx_fn)test_transfer};
    const char *names[] = {"ent.spawned", "ent.freed", "item.pickup", "zone.enter",
                           "zone.enter_multi", "secret.found", "beast.hurt", "beast.hurt_fish", "beast.hurt_bone",
                           "beast.kill", "sound.play_at", "weapon.dispatch", "weapon.transfer"};
    assert(nx_engine_nbinds == sizeof names / sizeof *names);
    for (size_t i = 0; i < nx_engine_nbinds; ++i) {
        const nx_hook_bind *b = binding(names[i]);
        assert(nx_bind_check(entry_for(b->id), b->conv, b->custom, NULL));
        if (orig[i]) {
            assert(b->orig);
            *b->orig = orig[i];
        }
    }
}

static void consume(const uint32_t *s, char *out)
{
    uint32_t copy[7];
    memcpy(copy, s, sizeof copy);
    assert(nx_gstr_read(copy, out, 256) >= 0);
    nx_gstr_free(copy);
}

int nx_game_call(const char *name, const uint32_t *args, unsigned n, uint64_t *ret)
{
    char s[256];
    assert(nx_main_thread());
    if (!nx_hook_ok(name))
        return -1;
    assert(nx_call_check(entry_for(name), n, NULL));
    if (!strcmp(name, "ent.by_id")) {
        uint32_t ptr = args[0] < 2048 ? ids[args[0]] : 0;
        ++by_id_calls;
        *ret = ptr && !get(at(ptr, "ent.dead")) ? ptr : 0;
    } else if (!strcmp(name, "ent.create")) {
        consume(args, s);
        ++ncreated;
        if (!strcmp(s, "xBruteBull")) {
            blank(SHOT);
            word(at(SHOT, "ent.type"), SHOT_TYPE);
            *ret = SHOT;
            return 0;
        }
        assert(!strcmp(s, "item_healthkit") || !strcmp(s, "xItem"));
        blank(CREATED);
        nx_gstr_make(engine_memory(at(CREATED, "ent.param"), NX_GSTR_SIZE, 1), "", 0);
        if (malformed_create)
            word(at(CREATED, "ent.id"), 8);
        *ret = CREATED;
    } else if (!strcmp(name, "ent.add")) {
        add(args[0]);
    } else if (!strcmp(name, "sound.slot")) {
        consume(args, s);
        *ret = !strcmp(s, "brute_fire");
    } else if (!strcmp(name, "world.trigger")) {
        consume(args + 2, s);
        assert(!strcmp(s, "open"));
        memcpy(trigger_args, args, sizeof trigger_args);
        ++ntriggers;
    } else if (!strcmp(name, "ui.message")) {
        consume(args, message_text);
        ++nmessages;
    } else if (!strcmp(name, "ui.draw_text")) {
        memcpy(drawn, args, n * 4);
        consume(args + 2, s);
        assert(!strcmp(s, "draw"));
        ++ntext;
    } else if (!strcmp(name, "ui.draw_rect")) {
        memcpy(drawn, args, n * 4);
        assert(ngl == 1);
        ++nrect;
    } else
        abort();
    return 0;
}

static int on_event(void *user, const nx_luau_event *ev, double *allow)
{
    assert(user == &context && nx_main_thread());
    ++ev_count[ev->kind];
    last = *ev;
    if (override_event && ev->kind == NX_EV_SPAWN) {
        double hp;
        assert(api.ent_hp(NULL, ev->ent.index, &hp) && hp == 255);
    }
    if (ev->kind == NX_EV_PICKUP_TAKEN) {
        assert(!allow && ev->ent.index == 4 && !strcmp(ev->str, "item_healthkit"));
        assert(ev->pos[0] == 17 && get(at(ITEM, "ent.dead")) && !api.trigger(NULL, "8"));
    }
    if (ev->kind == NX_EV_PICKUP) {
        assert(allow && *allow == 1);
        if (cancel)
            *allow = 0;
    }
    if (ev->ent.gen)
        assert(api.ent_gen(NULL, ev->ent.index) == ev->ent.gen);
    if (ev->ent2.gen)
        assert(api.ent_gen(NULL, ev->ent2.index) == ev->ent2.gen);
    if (ev->kind == NX_EV_DAMAGE) {
        assert(allow && *allow == ev->num && !api.trigger(NULL, "8"));
        if (nhits < 300)
            hits[nhits++] = *ev;
        if (edit)
            *allow = edited;
        if (remove_in_handler) {
            uint32_t ptr = ids[ev->ent.index];
            retire(ptr);
            inaccessible = ptr;
        }
    }
    if (ev->kind == NX_EV_DEATH) {
        double hp;
        float v[3];
        assert(!allow && !api.ent_alive(NULL, ev->ent.index));
        assert(api.ent_hp(NULL, ev->ent.index, &hp) && hp == 0);
        assert(api.ent_kind(NULL, ev->ent.index) && api.ent_pos(NULL, ev->ent.index, v));
        if (ending)
            assert(!api.trigger(NULL, "8"));
        if (trigger_on_death)
            assert(api.trigger(NULL, "8"));
        if (ev->ent.index == check_snapshot) {
            assert(api.ent_hp_max(NULL, ev->ent.index, &hp) && hp == 100);
            assert(v[1] == 77 && !strcmp(api.ent_kind(NULL, ev->ent.index), "xFish"));
            assert(api.ent_ori(NULL, ev->ent.index, v) && fabsf(v[0] - 90) < 0.01f);
            assert(api.ent_hp(NULL, ev->ent2.index, &hp) && hp == 63);
            assert(api.ent_alive(NULL, ev->ent2.index) && api.ent_pos(NULL, ev->ent2.index, v) && v[2] == 42);
            assert(!api.ent_set_hp(NULL, ev->ent.index, 7));
        }
        if (heal_killer)
            assert(api.ent_hp(NULL, ev->ent2.index, &hp) && api.ent_set_hp(NULL, ev->ent2.index, hp + 1));
        assert(ndied < 300);
        deaths[ndied++] = *ev;
        if (nested_target) {
            uint32_t ptr = nested_target;
            nested_target = 0;
            nx_engine_hurt_entry(&(engine_hit){.ecx = ptr, .amount = 100, .source = 4});
        }
    }
    if (enqueue_at && (int)ev->kind == enqueue_at) {
        enqueue_at = 0;
        assert(api.ent_order(NULL, &next_order));
    }
    return cancel;
}

static void node(uint32_t addr, const char *kind, uint32_t left, uint32_t right, uint32_t ctor)
{
    void *o;
    word(addr, left);
    word(addr + 8, right);
    word(addr + 40, ctor);
    o = engine_memory(addr + 12, NX_GSTR_SIZE, 1);
    nx_gstr_make(o, kind, (uint32_t)strlen(kind));
}

static void setup(void)
{
    const float lo[3] = {-20, -10, 0}, hi[3] = {20, 10, 5};
    context.build = nx_addr_tables[0].build;
    assert(nx_addr_tables[0].n <= sizeof verified);
    assert(nx_addr_verify(nx_addr_tables, hash_image, verified) == 0);
    assert(nx_engine_init(&context));
    api.ctx = &api;
    nx_engine_fill_api(&api);
    assert(api.ctx == &api && !api.map_info && !api.ui_image && !api.read_file && !api.log_write);
    nx_engine_set_sink(on_event, &context);
    install();
    put(nx_addr_of("map.bounds"), lo, sizeof lo);
    put(nx_addr_of("map.bounds_max"), hi, sizeof hi);
    word(nx_addr_of("ent.list"), ARRAY);
    word(nx_addr_of("type.names"), HEAD);
    word(nx_addr_of("type.names") + 4, 2);
    word(HEAD + 4, ROOT);
    put(HEAD + 45, "\1", 1);
    node(ROOT, "player", CHILD, HEAD, BASE);
    node(CHILD, "item_healthkit", HEAD, HEAD, BASE);
    next_id = 4;
    blank(PLAYER);
    add(PLAYER);
    word(nx_addr_of("player.entity"), 4);
    assert(!ev_count[NX_EV_SPAWN] && !api.in_map(NULL));
    nx_engine_frame(NULL, 1);
}

double nx_gamedata_ratio(const char *name)
{
    return !strcmp(name, "player.start_health") ? start_health : 1;
}

static void walking_position(uint32_t ptr, float offset)
{
    uint32_t id = get(at(ptr, "ent.id")), table = get(at(ptr, "ent.type"));
    uint32_t place = at(table, "vt.place"), link = at(table, "vt.link");
    uint32_t old_place = get(place), old_link = get(link);
    float v[3], to[3] = {-90, 4, 100}, expected[3] = {-20, 4, 5};
    word(place, PLACE);
    word(link, LINK);
    memset(linked, 0, sizeof linked);
    memset(walking, 0, sizeof walking);
    walking[1] = offset;
    number(at(ptr, "ent.body") + 4, offset);
    assert(api.ent_set_pos(NULL, id, to) && api.ent_pos(NULL, id, v));
    assert(!memcmp(v, expected, sizeof v));
    float next[3] = {walking[0], walking[1] - offset, walking[2]};
    put(at(ptr, "ent.pos"), next, sizeof next);
    assert(api.ent_pos(NULL, id, v) && !memcmp(v, expected, sizeof v));
    assert(!memcmp(linked, expected, sizeof linked));
    assert(api.ent_set_pos(NULL, id, v) && walking[1] == expected[1] + offset);
    word(link, 0);
    assert(!api.ent_set_pos(NULL, id, (float[3]){0}) && !placed);
    assert(api.ent_pos(NULL, id, v) && !memcmp(v, expected, sizeof v));
    word(place, old_place);
    word(link, old_link);
    method_fn = 0;
}

static void handles(void)
{
    nx_game_ent old, now, found[8];
    float v[3], p[3] = {-90, 4, 100};
    double hp;
    unsigned calls;
    assert(api.player_get(NULL, &old) && old.index == 4 && old.gen);
    assert(api.ent_alive(NULL, old.index) && !strcmp(api.ent_kind(NULL, 4), "player"));
    assert(api.ent_hp(NULL, 4, &hp) && hp == 80);
    assert(api.ent_hp_max(NULL, 4, &hp) && hp == 100);
    assert(api.ent_set_hp(NULL, 4, 101) && api.ent_hp(NULL, 4, &hp) && hp == 101);
    assert(api.ent_set_hp(NULL, 4, 900) && api.ent_hp(NULL, 4, &hp) && hp == 200);
    start_health = 2.5;
    assert(api.ent_set_hp(NULL, 4, 900) && api.ent_hp(NULL, 4, &hp) && hp == 500);
    start_health = 0.5;
    assert(api.ent_set_hp(NULL, 4, 900) && api.ent_hp(NULL, 4, &hp) && hp == 200);
    start_health = 1;
    assert(!api.ent_set_hp(NULL, 4, 0) && !api.ent_set_hp(NULL, 4, NAN));
    number(at(PLAYER, "ent.hp_max"), 0);
    assert(!api.ent_hp(NULL, 4, &hp) && !api.ent_set_hp(NULL, 4, 10));
    assert(!api.ent_hp_max(NULL, 4, &hp));
    number(at(PLAYER, "ent.hp_max"), NAN);
    assert(!api.ent_hp_max(NULL, 4, &hp));
    number(at(PLAYER, "ent.hp"), 0);
    assert(api.ent_alive(NULL, 4));
    number(at(PLAYER, "ent.hp_max"), 100);
    assert(!api.ent_alive(NULL, 4) && api.ent_gen(NULL, 4));
    number(at(PLAYER, "ent.hp"), 100);
    assert(api.ent_alive(NULL, 4));
    walking_position(PLAYER, 64);
    readonly = PLAYER;
    assert(!api.ent_set_pos(NULL, 4, p) && !api.ent_set_hp(NULL, 4, 1));
    readonly = 0;
    assert(api.find(NULL, "*", found, 8) == 1 && found[0].gen == old.gen);
    assert(api.find(NULL, "player", found, 8) == 1);
    assert(api.find(NULL, "pla*", found, 8) == 1);
    assert(api.find(NULL, "unknown", found, 8) == 0);
    retire(PLAYER);
    inaccessible = PLAYER;
    calls = by_id_calls;
    assert(!api.ent_gen(NULL, 4) && !api.ent_alive(NULL, 4) && !api.ent_pos(NULL, 4, v));
    assert(!api.ent_set_pos(NULL, 4, p) && !api.ent_set_hp(NULL, 4, 1));
    assert(by_id_calls == calls && !forbidden_reads);
    inaccessible = 0;
    next_id = 4;
    blank(PLAYER);
    add(PLAYER);
    assert(last.kind == NX_EV_SPAWN && last.ent.index == old.index && last.ent.gen != old.gen);
    now = last.ent;
    add(PLAYER);
    assert(ev_count[NX_EV_SPAWN] == 1);
    nx_engine_map_reset();
    assert(!api.ent_gen(NULL, now.index) && !api.player_get(NULL, &old));
    nx_engine_frame(NULL, 1);
    assert(api.player_get(NULL, &old) && old.index == now.index && old.gen != now.gen);
    word(ARRAY + 4 * (nslots - 1), 0);
    inaccessible = PLAYER;
    calls = by_id_calls;
    assert(!api.ent_gen(NULL, old.index) && !api.ent_set_hp(NULL, old.index, 10));
    assert(by_id_calls == calls && !forbidden_reads);
    inaccessible = 0;
    word(ARRAY + 4 * (nslots - 1), PLAYER);
    assert(api.player_get(NULL, &now) && now.gen != old.gen);
}

static void spawning(void)
{
    nx_game_ent e, found[3];
    float p[3] = {1, 2, 3}, ori[3] = {90, 0, 0}, v[3];
    double hp;
    unsigned events = ev_count[NX_EV_SPAWN];
    assert(api.kind_registered(NULL, "item_healthkit") && !api.kind_registered(NULL, "invalid"));
    assert(!api.spawn(NULL, "invalid", p, ori, &e) && !ncreated);
    word(CHILD + 40, 0);
    assert(!api.spawn(NULL, "item_healthkit", p, ori, &e) && !ncreated);
    word(CHILD + 40, VTABLE);
    assert(!api.spawn(NULL, "item_healthkit", p, ori, &e) && !ncreated);
    word(CHILD + 40, BASE);
    assert(api.spawn(NULL, "item_healthkit", p, ori, &e));
    assert(ncreated == 1 && last.kind == NX_EV_SPAWN && e.gen == last.ent.gen);
    assert(ev_count[NX_EV_SPAWN] == events + 1);
    assert(api.ent_pos(NULL, e.index, v) && !memcmp(v, p, sizeof v));
    assert(!memcmp(engine_memory(CREATED + 0x104, 12, 0), p, 12));
    assert(api.ent_ori(NULL, e.index, v) && fabs(v[0] - 90) < 0.001 && v[1] == 0 && v[2] == 0);
    assert(api.find(NULL, "item_healthkit", found, 3) == 1 && found[0].gen == e.gen);
    assert(api.find(NULL, "*", found, 1) == 1);
    retire(CREATED);
    static const char *const names[][2] = {{"kit", "item_healthkit"}, {"beast_brute", "xBrute"}};
    nx_engine_kinds(names, 2);
    assert(api.kind_registered(NULL, "kit") && !api.kind_registered(NULL, "beast_brute"));
    assert(api.spawn(NULL, "kit", p, ori, &e) && !strcmp(api.ent_kind(NULL, e.index), "kit"));
    assert(api.find(NULL, "kit", found, 3) == 1 && api.find(NULL, "item_healthkit", found, 3) == 1);
    retire(CREATED);
    blank(BEAST);
    word(at(BEAST, "ent.type"), VTABLE + 8);
    add(BEAST);
    assert(!strcmp(api.ent_kind(NULL, last.ent.index), "beast_brute"));
    assert(api.find(NULL, "beast_brute", found, 3) == 1 && api.find(NULL, "xBrute", found, 3) == 1);
    assert(api.find(NULL, "beast_*", found, 3) == 1 && found[0].index == last.ent.index);
    assert(!api.find(NULL, "xBr*", found, 3) && !api.find(NULL, "b*e", found, 3));
    name_lookups = 0;
    assert(api.find(NULL, "beast_brute", found, 3) == 1 && !name_lookups);
    assert(api.ent_set_hp(NULL, last.ent.index, 900) && api.ent_hp(NULL, last.ent.index, &hp) && hp == 100);
    unsigned calls = by_id_calls;
    assert(!api.find(NULL, "item_healthkit", found, 3) && !api.find(NULL, "xWasp", found, 3) && by_id_calls == calls);
    number(at(BEAST, "ent.hp"), 0);
    assert(!api.find(NULL, "beast_brute", found, 3));
    assert(!api.find(NULL, "beast_*", found, 3));
    number(at(BEAST, "ent.hp"), 1);
    assert(api.find(NULL, "beast_brute", found, 3) == 1);
    retire(BEAST);
    blank(WALK_ITEM);
    word(at(WALK_ITEM, "ent.type"), VTABLE + 12);
    add(WALK_ITEM);
    assert(!strcmp(api.ent_kind(NULL, last.ent.index), "xWalkItem"));
    nx_gstr_make(engine_memory(at(WALK_ITEM, "item.type"), 28, 1), "food_soda", 9);
    assert(!strcmp(api.ent_kind(NULL, last.ent.index), "food_soda"));
    assert(api.find(NULL, "food_*", found, 3) == 1);
    assert(api.find(NULL, "food_soda", found, 3) == 1 && api.find(NULL, "xWalkItem", found, 3) == 1);
    retire(WALK_ITEM);
    nx_engine_kinds(NULL, 0);
    events = ev_count[NX_EV_SPAWN] - 1;
    free_on_spawn = 1;
    assert(!api.spawn(NULL, "item_healthkit", p, ori, &e) && !forbidden_reads);
    assert(ev_count[NX_EV_SPAWN] == events + 1);
    free_on_spawn = 0;
    inaccessible = 0;
}

static void events(void)
{
    add_fn offer = (add_fn)binding("item.pickup")->handler;
    uint32_t zid, iid;
    blank(ITEM);
    add(ITEM);
    iid = last.ent.index;
    assert(!strcmp(api.ent_kind(NULL, iid), "item_healthkit"));
    blank(ZONE);
    add(ZONE);
    zid = last.ent.index;
    offer(ITEM);
    assert(last.kind == NX_EV_PICKUP && last.ent.index == 4 && last.ent2.index == iid && offers == 1);
    assert(!ev_count[NX_EV_PICKUP_TAKEN]);
    cancel = 1;
    taken = 1;
    offer(ITEM);
    assert(offers == 1 && ev_count[NX_EV_PICKUP] == 2 && !ev_count[NX_EV_PICKUP_TAKEN]);
    cancel = 0;
    ((zone_fn)binding("zone.enter")->handler)(ZONE, 4);
    assert(last.kind == NX_EV_ZONE_ENTER && last.ent.index == zid && last.ent2.index == 4 && nzone == 1);
    ((zone_fn)binding("zone.enter_multi")->handler)(ZONE, iid);
    ((zone_fn)binding("zone.enter_multi")->handler)(ZONE, iid);
    assert(last.ent2.index == iid && ev_count[NX_EV_ZONE_ENTER] == 2 && nmulti == 2);
    nx_engine_frame(NULL, 1);
    ((zone_fn)binding("zone.enter_multi")->handler)(ZONE, iid);
    assert(ev_count[NX_EV_ZONE_ENTER] == 2);
    nx_engine_frame(NULL, 1);
    nx_engine_frame(NULL, 1);
    ((zone_fn)binding("zone.enter_multi")->handler)(ZONE, iid);
    assert(ev_count[NX_EV_ZONE_ENTER] == 3 && nmulti == 4);
    retire(ZONE);
    number(at(ITEM, "ent.pos"), 17);
    offer(ITEM);
    offer(ITEM);
    assert(ev_count[NX_EV_PICKUP_TAKEN] == 1 && ev_count[NX_EV_PICKUP] == 3);
    word(at(ITEM, "ent.dead"), 0);
    taken = 2;
    offer(ITEM);
    assert(ev_count[NX_EV_PICKUP_TAKEN] == 1 && !forbidden_reads);
    taken = 0;
    inaccessible = 0;
    blank(ITEM);
    add(ITEM);
    nx_game_ent item = last.ent;
    unsigned seen = ev_count[NX_EV_PICKUP] + ev_count[NX_EV_PICKUP_TAKEN];
    int offered = offers;
    assert(!nx_engine_take((nx_game_ent){item.index, item.gen + 1}) && offers == offered);
    assert(!nx_engine_take(item) && offers == offered + 1);
    taken = 1;
    assert(nx_engine_take(item) && ev_count[NX_EV_PICKUP] + ev_count[NX_EV_PICKUP_TAKEN] == seen);
    taken = 0;
    word(at(ITEM, "ent.dead"), 0);
    int32_t found, total;
    word(nx_addr_of("secret.total"), 3);
    assert(api.secrets(NULL, &found, &total) && found == 0 && total == 3);
    blank(SECRET);
    add(SECRET);
    ((zone_fn)binding("secret.found")->handler)(SECRET, 4);
    assert(last.kind == NX_EV_SECRET_FOUND && last.num == 1);
    assert(api.secrets(NULL, &found, &total) && found == 1 && total == 3);
    ((zone_fn)binding("secret.found")->handler)(SECRET, 4);
    assert(ev_count[NX_EV_SECRET_FOUND] == 1 && nsecret == 2);
    word(at(SECRET, "ent.dead"), 0);
    replace_on_secret = 1;
    ((zone_fn)binding("secret.found")->handler)(SECRET, 4);
    assert(ev_count[NX_EV_SECRET_FOUND] == 1 && !forbidden_reads);
    inaccessible = 0;
}

static int any_kind(const char *kind) { return kind && *kind; }

static void actors(void)
{
    nx_game_ent item, player;
    nx_actor all[8], a;
    float look[3];
    size_t n = nx_engine_actors(any_kind, 0, 1, all, 8), parts = 0;
    assert(n >= 2 && nx_engine_actors(any_kind, 0, 1, all, 1) == 1);
    for (unsigned i = 0; i < 5; ++i)
        parts += nx_engine_actors(any_kind, i, 5, all, 8);
    assert(parts == n && !nx_engine_actors(any_kind, 5, 5, all, 8));
    assert(api.find(NULL, "item_healthkit", &item, 1) == 1 && nx_engine_actor(item, &a));
    assert(a.hp == 80 && a.hp_max == 100 && !a.asleep && !a.target);
    a.pos[0] = 7;
    a.pos[1] = 9;
    a.frame = 12;
    a.hp = 33;
    a.target = 4;
    a.asleep = 1;
    assert(nx_engine_actor_set(&a, NX_ACTOR_HP | NX_ACTOR_TARGET | NX_ACTOR_SLEEP | NX_ACTOR_MONSTER | NX_ACTOR_FRAME));
    assert(as_float(get(at(ITEM, "ent.frame"))) == 12);
    assert(nx_engine_actor(item, &a) && a.hp == 33 && a.target == 4 && a.asleep && a.pos[0] != 7);
    assert(*(uint8_t *)engine_memory(at(ITEM, "ent.monster"), 1, 0) == 1);
    assert(api.ent_set_pos(NULL, item.index, (float[3]){2, 3, 4}) && api.ent_pos(NULL, item.index, look));
    assert(look[0] == 2 && look[1] == 3 && look[2] == 4 && !method_fn);
    assert(!nx_engine_actor_set(&a, NX_ACTOR_KILL) && !method_fn);
    word(VTABLE + 8, 0x1500);
    word(VTABLE + 12, 0x1600);
    assert(nx_engine_actor_set(&a, NX_ACTOR_POS) && method_fn == 0x1600 && method_ent == ITEM);
    a.pos[0] = 7;
    a.pos[1] = 9;
    assert(nx_engine_actor_set(&a, NX_ACTOR_POS) && as_float(method_args[0]) == 7 && as_float(method_args[1]) == 9);
    assert(nx_engine_actor_set(&a, NX_ACTOR_KILL) && method_fn == 0x1500 && !method_args[0]);
    word(VTABLE + 16, 0x1700);
    word(at(ITEM, "ent.sends"), 9);
    nx_engine_watch_use(pickup_kind, note_use);
    assert(patched == VTABLE + 16 && nx_engine_used(ITEM, 4) == 77 && method_fn == 0x1700 && method_args[0] == 4);
    assert(uses == 1 && used.who == 4 && used.sends == 9 && used.ent.gen == item.gen && !strcmp(used.kind, "HealthPickup"));
    assert(nx_engine_use(item, 5) && method_args[0] == 5 && uses == 1);
    assert(!used.param[0] && api.player_get(NULL, &player));
    char param[65];
    nx_gstr_make(engine_memory(at(ITEM, "ent.param"), NX_GSTR_SIZE, 1), "red key", 7);
    assert(nx_engine_param(item, param) && !strcmp(param, "red key"));
    nx_gstr_free(engine_memory(at(ITEM, "ent.param"), NX_GSTR_SIZE, 1));
    nx_gstr_make(engine_memory(at(ITEM, "ent.param"), NX_GSTR_SIZE, 1), "", 0);
    word(at(PLAYER, "ent.ridden"), (uint32_t)-13);
    assert(!nx_engine_ridden(player, &a));
    word(at(PLAYER, "ent.ridden"), item.index);
    assert(nx_engine_ridden(player, &a) && a.ent.gen == item.gen);
    nx_lift lift = {20, 60, 0, 1};
    assert(nx_engine_lift(item, &lift, 1));
    lift = (nx_lift){0};
    assert(nx_engine_lift(item, &lift, 0) && lift.frame == 20 && lift.wait == 60 && !lift.still && lift.up);
    word(at(ITEM, "ent.tag"), 31);
    word(at(ITEM, "ent.sends"), 5);
    *(uint8_t *)engine_memory(at(ITEM, "field.off"), 1, 1) = 1;
    nx_gstr_make(engine_memory(at(ITEM, "ent.name"), NX_GSTR_SIZE, 1), "own", 3);
    nx_wire wire;
    assert(nx_engine_wire(item, &wire, 0) && wire.tag == 31 && wire.sends == 5 && wire.off == 1 &&
           !strcmp(wire.name, "own"));
    assert(nx_engine_wire(item, &(nx_wire){.tag = 7, .sends = 6}, 1) && get(at(ITEM, "ent.tag")) == 7 && get(at(ITEM, "ent.sends")) == 6);
    assert(!nx_engine_wire((nx_game_ent){item.index, item.gen + 1}, &wire, 0));
    patched = 0;
    nx_engine_watch_use(pickup_kind, NULL);
    assert(nx_engine_used(ITEM, 4) == 77 && uses == 1 && !patched);
    a.hp = NAN;
    assert(!nx_engine_actor_set(&a, NX_ACTOR_HP));
    a.hp = 80;
    a.ent.gen += 1;
    assert(!nx_engine_actor_set(&a, NX_ACTOR_HP) && !nx_engine_actor(a.ent, &a));
    readonly = ITEM;
    assert(nx_engine_actor(item, &a) && !nx_engine_actor_set(&a, NX_ACTOR_REMOVE));
    readonly = 0;
    a.asleep = 0;
    a.target = 0;
    assert(nx_engine_actor_set(&a, NX_ACTOR_TARGET | NX_ACTOR_SLEEP));
    number(at(PLAYER, "player.yaw"), 1.5707964f);
    number(at(PLAYER, "player.pitch"), -0.7853982f);
    assert(api.ent_ori(NULL, player.index, look));
    assert(fabs(look[0] - 90) < 0.001 && fabs(look[1] + 45) < 0.001 && look[2] == 0);
}

static void *worker(void *p)
{
    char line[] = "copied worker message";
    int before = offers;
    (void)p;
    api.ui_message(NULL, line, strlen(line));
    memset(line, 'x', sizeof line);
    assert(!api.in_map(NULL) && !api.ent_alive(NULL, 4));
    ((add_fn)binding("item.pickup")->handler)(ITEM);
    assert(offers == before + 1);
    return NULL;
}

static void world_ui(void)
{
    pthread_t t;
    int id;
    unsigned n;
    char given[64];
    const char *name;
    nx_game_ent gift = {0, 0};
    assert(api.raycast && !api.set_next_map);
    assert(!api.player_give(NULL, "gun_railgun", &gift));
    assert(!api.player_give(NULL, "item_nightvision", &gift));
    word(nx_addr_of("type.names") + 4, 3);
    word(ROOT + 8, GIFT);
    node(GIFT, "xItem", HEAD, HEAD, BASE);
    n = ncreated;
    assert(api.player_give(NULL, "item_nightvision", &gift) && ncreated == n + 1 && gift.gen);
    assert(nx_gstr_read(engine_memory(at(CREATED, "ent.param"), NX_GSTR_SIZE, 0), given, sizeof given) == 16 &&
           !strcmp(given, "item_nightvision"));
    nx_gstr_free(engine_memory(at(CREATED, "ent.param"), NX_GSTR_SIZE, 1));
    retire(CREATED);
    number(at(PLAYER, "ent.hp"), 0);
    assert(!api.player_give(NULL, "gun_pistol", &gift) && ncreated == n + 1);
    number(at(PLAYER, "ent.hp"), 80);
    assert(!(api.missing_events & (1u << NX_EV_DAMAGE | 1u << NX_EV_DEATH)));
    assert(!api.trigger(NULL, "door") && !api.trigger(NULL, "2147483648") && !api.trigger(NULL, "0"));
    assert(api.trigger(NULL, "-7") && ntriggers == 1 && (int32_t)trigger_args[0] == -7 && trigger_args[1] == 4);
    word(nx_addr_of("game.skill"), 2);
    word(nx_addr_of("game.map_time"), 90);
    assert(api.skill(NULL, &name, &id) && id == 2 && !strcmp(name, "mixed case"));
    assert(api.time(NULL) == 1.5 && api.build(NULL) == (int)context.build);
    word(nx_addr_of("ui.screen"), 1600);
    word(nx_addr_of("ui.screen") + 4, 900);
    api.ui_text(NULL, 0.5f, 0.5f, "draw", 4, 0.05f, 0x11ff0022, NX_GAME_ALIGN_CENTER);
    assert(ntext == 1 && drawn[0] == 280 && drawn[1] == 240 && drawn[9] == 24);
    assert(as_float(drawn[11]) == 1 && as_float(drawn[12]) == 0);
    api.ui_rect(NULL, 0, 0.5f, 1, 0.2f, 0xff0080ff);
    assert(nrect == 1 && ngl == 0 && as_float(drawn[0]) == -81 && fabs(moved[0] - 0.4) < 0.001);
    assert(as_float(drawn[1]) == 240 && moved[1] == 0 && rgba[0] == 1 && rgba[1] == 0);
    assert(api.ui_aspect(NULL) == 1600.0 / 900);
    word(nx_addr_of("ui.screen") + 4, 1200);
    assert(api.ui_aspect(NULL) == 4.0 / 3);
    word(nx_addr_of("ui.screen") + 4, 0);
    assert(api.ui_aspect(NULL) == 0);
    api.ui_rect(NULL, 0, 0, 1, 1, 0);
    assert(nrect == 1);
    int steps = 0;
    api.ui_message(NULL, "at the start", 12);
    assert(!nmessages);
    while (!nmessages && ++steps <= 100)
        nx_engine_frame(NULL, 1);
    assert(steps > 90 && steps <= 100 && !strcmp(message_text, "at the start"));
    api.ui_message(NULL, "main", 4);
    assert(nmessages == 2);
    assert(!pthread_create(&t, NULL, worker, NULL) && !pthread_join(t, NULL));
    assert(nmessages == 2 && !locks);
    nx_engine_frame(NULL, 1);
    assert(nmessages == 3 && !strcmp(message_text, "copied worker message"));
}

static void find_limit_and_reuse(void)
{
    enum { SLOTS = 0x18000, OBJECTS = 0x1a000, TOTAL = 2000 };
    nx_game_ent result[TOTAL + 1], old, collision;
    uint32_t list = nx_addr_of("ent.list"), saved_end = get(list + 4);
    uint32_t replacement = OBJECTS + 64 * TOTAL;
    for (unsigned i = 0; i < TOTAL; ++i) {
        uint32_t id = i + 4;
        uint32_t ptr = OBJECTS + 64 * i;
        word(SLOTS + 4 * i, ptr);
        word(at(ptr, "ent.id"), id);
        ids[id] = ptr;
    }
    word(list, SLOTS);
    word(list + 4, SLOTS + 4 * TOTAL);
    result[TOTAL].gen = 99;
    assert(api.find(NULL, "*", result, TOTAL + 1) == TOTAL);
    assert(result[TOTAL].gen == 99 && result[TOTAL - 1].index == TOTAL + 3);
    old = result[0];
    collision = result[1024];
    word(at(replacement, "ent.id"), 4);
    word(SLOTS, replacement);
    ids[4] = replacement;
    assert(api.player_get(NULL, &result[0]) && result[0].index == 4 && result[0].gen != old.gen);
    assert(api.ent_gen(NULL, collision.index) == collision.gen);
    word(list, ARRAY);
    word(list + 4, saved_end);
    ids[4] = PLAYER;
}

static void apply_beast(const char *name, const char *source, float *hp, float *max, float *damage)
{
    assert(!strcmp(name, "xBrute"));
    assert(expected_source ? source && !strcmp(source, expected_source) : !source);
    assert(hp && max && damage && *hp == 170 && *max == 170 && *damage == 31);
    *hp = *max = 255;
    *damage = 62;
    ++override_calls;
}

static void fresh_beast(uint32_t ptr)
{
    blank(ptr);
    word(at(ptr, "ent.type"), VTABLE + 8);
    number(at(ptr, "ent.hp"), 170);
    number(at(ptr, "ent.hp_max"), 170);
    number(at(ptr, "ent.base_damage"), 31);
}

static void gameplay_spawns(void)
{
    uint32_t place = nx_addr_of("beast.place");
    uint32_t caller = place + 0x1072;
    uint32_t str[7], displacement = nx_addr_of("ent.spawned") - caller;
    uint8_t call = 0xe8;
    put(caller - 5, &call, 1);
    word(caller - 4, displacement);
    nx_gstr_make(str, "beast_brute", 11);
    put(at(PLACEMENT, "placement.type"), str, sizeof str);
    assert(nx_engine_beast_ready(0) && nx_engine_beast_ready(1));
    nx_engine_beast_overrides(apply_beast);
    expected_source = "beast_brute";
    nx_engine_map_reset();
    fresh_beast(BEAST);
    fresh_beast(SECOND_BEAST);
    nested_add = 1;
    nx_gamedata_spawned(BEAST, caller, PLACEMENT);
    assert(override_calls == 2 && as_float(get(at(BEAST, "ent.hp_max"))) == 255);
    assert(as_float(get(at(SECOND_BEAST, "ent.base_damage"))) == 62);
    nx_engine_frame(&context, 1);
    add(BEAST);
    assert(override_calls == 2);
    retire(BEAST);
    expected_source = NULL;
    fresh_beast(BEAST);
    override_event = 1;
    nx_gamedata_spawned(BEAST, place + 12, UINT32_MAX);
    assert(override_calls == 3);
    retire(BEAST);
    fresh_beast(BEAST);
    verified[nx_addr_index(nx_addr_tables, "beast.place")] = 0;
    assert(nx_engine_init(&context));
    nx_engine_frame(&context, 1);
    nx_gamedata_spawned(BEAST, caller, PLACEMENT);
    assert(override_calls == 4);
    override_event = 0;
    retire(BEAST);
    nx_engine_beast_overrides(NULL);
    fresh_beast(BEAST);
    add_orig(BEAST);
    number(at(BEAST, "ent.hp"), 12);
    nx_engine_beast_overrides(apply_beast);
    add(BEAST);
    assert(override_calls == 4 && as_float(get(at(BEAST, "ent.hp"))) == 12);
    assert(as_float(get(at(BEAST, "ent.hp_max"))) == 170);
    verified[nx_addr_index(nx_addr_tables, "ent.hp_max")] = 0;
    assert(nx_engine_init(&context) && !nx_engine_beast_ready(0) && nx_engine_beast_ready(1));
    verified[nx_addr_index(nx_addr_tables, "ent.hp_max")] = 1;
    verified[nx_addr_index(nx_addr_tables, "ent.base_damage")] = 0;
    assert(nx_engine_init(&context) && nx_engine_beast_ready(0) && !nx_engine_beast_ready(1));
    verified[nx_addr_index(nx_addr_tables, "ent.base_damage")] = 1;
    assert(nx_engine_init(&context));
    nx_engine_frame(&context, 1);
    nx_engine_beast_overrides(NULL);
}

static nx_game_ent born;
static float hurt_seen;
static int refuse, kills_seen, shots_seen, sounds_seen;
static nx_shot shot_seen;

static void on_beast(nx_game_ent e) { born = e; }
static int on_hurt(nx_game_ent e, float damage, uint32_t who, int part)
{
    assert(e.gen == born.gen && who == 4 && part == 3);
    hurt_seen = damage;
    return refuse;
}
static int on_kill(nx_game_ent e, int blown)
{
    assert(e.gen == born.gen && !blown);
    ++kills_seen;
    return refuse;
}
static int on_shot(const nx_shot *s)
{
    shot_seen = *s;
    ++shots_seen;
    return refuse;
}
static void on_sound(nx_game_ent e, const char *name, const float pos[3], float volume)
{
    assert(!e.gen && !strcmp(name, "brute_fire") && isfinite(pos[0]) && volume == 1);
    ++sounds_seen;
}

static void beasts(void)
{
    static const nx_beast_watch eyes = {
        .born = on_beast, .hurt = on_hurt, .kill = on_kill, .shot = on_shot, .sound = on_sound};
    nx_game_ent made;
    static const nx_shot shot = {.kind = "xBruteBull", .pos = {1, 2, 3}, .speed = {4, 5, 6}, .rotation = {0, 0, 0, 1},
                                 .damage = 0, .life = 300, .target = 4, .owner = 4};
    hurt_fn_t hurt = (hurt_fn_t)binding("beast.hurt")->handler;
    kill_fn_t kill = (kill_fn_t)binding("beast.kill")->handler;
    sound_fn_t play = (sound_fn_t)binding("sound.play_at")->handler;
    uint32_t right = get(ROOT + 8), count = get(nx_addr_of("type.names") + 4);
    unsigned before;
    name28 name;
    nx_game_ent all[4], player;
    nx_pose p, q;
    nx_look look;
    memset(engine_memory(BIG, 0x400, 1), 0, 0x400);
    blank(BIG);
    word(at(BIG, "ent.type"), BIG_TYPE);
    word(at(BIG_TYPE, "vt.kill"), nx_addr_of("beast.kill"));
    word(at(BIG_TYPE, "vt.hurt"), nx_addr_of("beast.hurt"));
    word(at(BIG_TYPE, "vt.place"), STEP);
    word(at(BIG_TYPE, "vt.link"), STEP);
    word(at(BIG_TYPE, "vt.update"), STEP);
    word(at(SHOT_TYPE, "vt.update"), STEP);
    word(at(BIG, "ent.think"), 12);
    word(at(BIG, "ent.head_bone"), 3);
    word(at(BIG, "ent.head_gone"), (uint32_t)-1);
    number(at(BIG, "ent.gib_hp"), -20);
    number(at(BIG, "ent.scale"), 1);
    node(SHOT_NODE, "xBruteBull", HEAD, HEAD, BASE);
    word(ROOT + 8, SHOT_NODE);
    word(nx_addr_of("type.names") + 4, 3);
    nx_engine_beast_watch(&eyes);
    add(BIG);
    assert(born.gen && nx_engine_is_beast("xBrute") == 1 && nx_engine_is_beast("xHunter") == 2);
    assert(!nx_engine_is_beast("xWalkItem") && !nx_engine_is_beast("xConveyor"));
    assert(nx_engine_beasts(all, 4) == 1 && all[0].gen == born.gen);
    assert(nx_engine_look(born, &look, 0) && look.hp_max == 100 && look.scale == 1);
    walking_position(BIG, 48);

    assert(nx_engine_pose(born, &p) && p.hp == 80 && !p.asleep && !p.head_gone);
    before = ncreated;
    assert(!nx_engine_beast_make("item_healthkit", &p, all + 1) && ncreated == before);
    p.head_gone = 1;
    assert(nx_engine_pose_set(born, &p) && nx_engine_pose(born, &q) && q.head_gone && get(at(BIG, "ent.head_gone")) == 1);
    p.head_gone = 0;
    assert(nx_engine_pose_set(born, &p) && nx_engine_pose(born, &q) && !q.head_gone);
    assert(get(at(BIG, "ent.head_gone")) == (uint32_t)-1);
    p.pos[0] = 7;
    p.pos[1] = 2;
    p.rise = 1;
    p.turn = 0.5f;
    p.frame = 33;
    p.row[0] = 30;
    p.row[1] = 50;
    p.hp = 66;
    p.state = 7;
    p.target = 4;
    p.shown = 1;
    assert(nx_engine_pose_set(born, &p) && nx_engine_pose(born, &q));
    assert(q.turn == 0.5f && q.frame == 33 && q.hp == 66 && q.state == 7 && q.target == 4 && q.shown);
    assert(q.asleep && !get(at(BIG, "ent.think")));
    nx_engine_beasts_rest(1);
    assert(get(at(BIG, "ent.think")) == 12 && nx_engine_pose(born, &q) && !q.asleep);
    nx_engine_beasts_rest(0);
    assert(!get(at(BIG, "ent.think")) && nx_engine_pose(born, &q) && q.asleep);
    p.pos[1] = 90000;
    assert(nx_engine_pose_set(born, &p) && as_float(get(at(BIG, "ent.pos") + 4)) == 90001);
    p.pos[1] = 2;
    assert(nx_engine_pose_set(born, &p));
    p.pos[0] = NAN;
    assert(!nx_engine_pose_set(born, &p));
    p.pos[0] = 7;
    assert(!nx_engine_pose_set((nx_game_ent){born.index, born.gen + 1}, &p));
    assert(nx_engine_let_go(born, -1) && get(at(BIG, "ent.think")) == 12 && !nx_engine_let_go(born, -1));

    refuse = 1;
    hurt(BIG, 9, 4, 3);
    assert(hurt_seen == 9 && as_float(get(at(BIG, "ent.hp"))) == 66);
    kill(BIG);
    assert(kills_seen == 1 && !nkilled);
    refuse = 0;
    hurt(BIG, 6, 4, 3);
    assert(as_float(get(at(BIG, "ent.hp"))) == 60 && struck_who == 4 && !nbones);
    assert(nx_engine_beast_hurt(born, 5, 0, 3) && nbones == 1 && struck_who == -1 && struck_part == 3);
    assert(nx_engine_beast_bleed(born, 500, 4, 1) && struck_by == 500);
    assert(nx_engine_pose(born, &q) && q.hp == 55 && q.state == 7 && q.target == 4);

    blank(SHOT);
    word(at(SHOT, "ent.type"), SHOT_TYPE);
    word(at(SHOT, "ent.owner"), born.index);
    number(at(SHOT, "ent.base_damage"), 31);
    refuse = 1;
    add(SHOT);
    assert(shots_seen == 1 && !strcmp(shot_seen.kind, "xBruteBull") && shot_seen.damage == 31 &&
           shot_seen.owner == born.index);
    assert(get(at(SHOT, "ent.dead")) & 255 && as_float(get(at(SHOT, "ent.base_damage"))) == 0);
    retire(SHOT);
    refuse = 0;
    assert(api.player_get(NULL, &player));
    before = updates;
    assert(nx_engine_shot(player, &shot, &made) && shots_seen == 1 && updates == before + 4 && api.ent_gen(NULL, made.index) == made.gen);
    assert(get(at(SHOT, "ent.owner")) == player.index && as_float(get(at(SHOT, "ent.speed") + 4)) == 5 &&
           as_float(get(at(SHOT, "ent.pos") + 8)) == 3 && !(get(at(SHOT, "ent.dead")) & 255));
    retire(SHOT);
    assert(nx_engine_fire(born, &shot, &made) && get(at(SHOT, "ent.owner")) == born.index && api.ent_gen(NULL, made.index) == made.gen);
    word(SHOT + 0x40, 0x1003);
    word(PLAYER + 0x40, 0x3);
    uint32_t type = get(at(SHOT, "ent.type"));
    nx_engine_spare(0x40, 0x1001);
    assert(get(SHOT + 0x40) == 2 && get(PLAYER + 0x40) == 2);
    nx_engine_spare(0, 0);
    nx_engine_spare(0, 0);
    assert(get(SHOT + 0x40) == 0x1003 && get(PLAYER + 0x40) == 3 && get(at(SHOT, "ent.type")) == type);
    nx_engine_spare(0x40, 0x1001);
    retire(SHOT);
    nx_engine_spare(0, 0);
    assert(get(PLAYER + 0x40) == 3);
    p.pos[0] = 0;
    assert(!nx_engine_shot(player, &(nx_shot){.kind = "item_healthkit"}, &made));

    for (int i = 0; i < 200; ++i) {
        char invented[24];
        snprintf(invented, sizeof invented, "invented_%d", i);
        assert(!nx_engine_play(born, invented, 1) && !nplayed);
    }
    nx_engine_map_reset();
    nx_engine_frame(NULL, 1);
    assert(nx_engine_beasts(all, 4) == 1);
    born = all[0];
    nx_gstr_make(name.w, "brute_fire", 10);
    play(name, 1, 2, 3, 1);
    assert(sounds_seen == 1 && nplayed == 1);
    assert(nx_engine_play(born, "brute_fire", 1) && nplayed == 2 && sounds_seen == 1);
    assert(!nx_engine_play(born, "nothing_here", 1) && nplayed == 2);

    nx_engine_beast_watch(NULL);
    assert(nx_engine_beast_end(born, NX_BEAST_FALL, 0) && nx_engine_pose(born, &q) && q.state < 0 && !nkilled);
    assert(as_float(get(at(BIG, "ent.gib_hp"))) == -20);
    assert(nx_engine_beast_end(born, NX_BEAST_BURST, 0) && nkilled == 1 && !nx_engine_pose(born, &q));
    retire(BIG);
    word(ROOT + 8, right);
    word(nx_addr_of("type.names") + 4, count);
}

static void corrupt_and_missing(void)
{
    nx_game_ent e;
    float p[3] = {0};
    uint32_t list = nx_addr_of("ent.list"), end = get(list + 4);
    unsigned previous = ncreated;
    malformed_create = 1;
    assert(!api.spawn(NULL, "item_healthkit", p, NULL, &e));
    assert(!api.spawn(NULL, "item_healthkit", p, NULL, &e) && ncreated == previous + 1);
    malformed_create = 0;
    word(list + 4, UINT32_MAX - 3);
    assert(!api.find(NULL, "*", &e, 1));
    word(list + 4, end);
    word(ROOT, ROOT);
    assert(!api.kind_registered(NULL, "aaa"));
    word(ROOT, UINT32_MAX - 3);
    assert(!api.kind_registered(NULL, "aaa"));
    word(ROOT, CHILD);
    word(ARRAY, UINT32_MAX - 8);
    assert(api.find(NULL, "player", &e, 1) == 1);
    word(ARRAY, 0);
    verified[nx_addr_index(nx_addr_tables, "map.bounds_max")] = 0;
    verified[nx_addr_index(nx_addr_tables, "ent.create")] = 0;
    verified[nx_addr_index(nx_addr_tables, "ui.message")] = 0;
    assert(nx_engine_init(&context));
    nx_engine_frame(NULL, 1);
    assert(api.player_get(NULL, &e) && !api.ent_set_pos(NULL, 4, p));
    assert(!api.spawn(NULL, "item_healthkit", p, p, &e));
    api.ui_message(NULL, "disabled", 8);
    for (int i = 0; i < 100; ++i)
        nx_engine_frame(NULL, 1);
    assert(nmessages == 3);
    verified[nx_addr_index(nx_addr_tables, "ent.freed")] = 0;
    assert(nx_engine_init(&context));
    nx_engine_frame(NULL, 1);
    assert(!api.find(NULL, "*", &e, 1) && !api.player_get(NULL, &e));
}

static void shoot(uint32_t ptr, float amount, uint32_t source)
{
    assert(get(at(get(ptr), "vt.hurt")) == ENGINE_HURT);
    engine_hit h = {.ecx = ptr, .ret = 0x9100, .amount = amount, .source = source, .part = 3};
    nx_engine_hurt_entry(&h);
}

static void simulate(uint32_t fn, uint32_t ptr, float amount, uint32_t source, uint32_t part)
{
    if (fn == PUSH) {
        ++pushes;
        return;
    }
    if (fn == PLAYER_KILL) {
        assert(ptr == PLAYER);
        word(at(ptr, "player.dead"), 1);
        return;
    }
    ++originals;
    struck_by = amount;
    struck_who = (int32_t)source;
    struck_part = (int32_t)part;
    if (free_in_hurt) {
        retire(ptr);
        inaccessible = ptr;
        return;
    }
    if (nested) {
        nested = 0;
        nx_engine_hurt_entry(&(engine_hit){.ecx = OTHER, .amount = 90, .ret = 0x9120,
                                           .source = get(at(GUEST, "ent.id"))});
    }
    if (kill_inside && ptr == OTHER) {
        ((kill_fn_t)binding("beast.kill")->handler)(ptr);
        return;
    }
    if (!isfinite(amount) || amount <= 0)
        return;
    float hp = as_float(get(at(ptr, "ent.hp"))) - amount * scale_hit;
    number(at(ptr, "ent.hp"), hp);
    if (hp <= 0) {
        if (ptr == FISH)
            word(at(ptr, "ent.dead"), 1);
        else if (ptr == PLAYER)
            word(at(ptr, "player.dead"), 1);
        else
            word(at(ptr, "ent.state"), UINT32_MAX);
    }
}

static void new_table(uint32_t ptr)
{
    uint32_t table = ptr == PLAYER ? 0x5300 : 0x5400 + (ptr - BRUTE) / 16;
    blank(ptr);
    word(ptr, table);
    word(table - 4, table + 0x1000);
    word(at(table, "vt.hurt"), HURT);
    word(at(table, "vt.apply"), APPLY);
    word(at(table, "vt.kill"), ptr == PLAYER ? PLAYER_KILL : ptr == KICK || ptr == BULLET ? 0 : nx_addr_of("beast.kill"));
    word(at(table, "vt.push"), PUSH);
    word(at(table, "vt.shape"), ptr == BRUTE ? nx_addr_of("mover.shape") : 0);
    word(at(table, "vt.update"), STEP);
    number(at(ptr, "ent.gib_hp"), -20);
}

static nx_game_ent token(uint32_t ptr)
{
    uint32_t id = get(at(ptr, "ent.id"));
    nx_game_ent e = {id, api.ent_gen(NULL, id)};
    assert(e.gen);
    return e;
}

static nx_game_ent join(uint32_t ptr)
{
    new_table(ptr);
    add(ptr);
    return token(ptr);
}

static void rise(uint32_t ptr)
{
    number(at(ptr, "ent.hp"), 80);
    word(at(ptr, "ent.state"), 0);
    word(at(ptr, "player.dead"), 0);
    nx_engine_frame(NULL, 1);
}

static void hit_setup(void)
{
    memset(verified, 1, sizeof verified);
    memset(ids, 0, sizeof ids);
    nslots = 0;
    next_id = 4;
    assert(nx_engine_init(&context));
    nx_engine_fill_api(&api);
    assert(api.want && api.ent_vel && api.ent_awake && api.ent_order && api.player_view && api.raycast);
    new_table(PLAYER);
    new_table(BRUTE);
    add(PLAYER);
    add(BRUTE);
    assert(!npatches);
    api.want(NULL, NX_EV_DEATH);
    assert(!npatches);
    nx_engine_frame(NULL, 1);
    assert(npatches == 4 && get(at(get(PLAYER), "vt.apply")) == ENGINE_APPLY);
    shoot(BRUTE, 1, 4);
    assert(!nhits && originals == 1);
    nx_engine_shutdown(NULL);
    shoot(BRUTE, 1, 4);
    assert(!nhits && originals == 2);
    assert(nx_engine_init(&context));
    nx_engine_fill_api(&api);
    nx_engine_set_sink(on_event, &context);
    nx_engine_frame(NULL, 1);
    join(KICK);
    assert(npatches == 4 && get(at(get(KICK), "vt.hurt")) == HURT);
    api.want(NULL, NX_EV_DAMAGE);
    api.want(NULL, NX_EV_DEATH);
    assert(npatches == 6);
    check_spawn = 1;
    join(BULLET);
    assert(npatches == 8);
    join(GUEST);
    join(OTHER);
    check_spawn = 0;
    rise(BRUTE);
    uint32_t table = get(BRUTE);
    memcpy(engine_direct(COPY - 4), engine_direct(table - 4), 0x38);
    word(BRUTE, COPY);
    add(BRUTE);
    shoot(BRUTE, -1, 4);
    assert(originals == 3 && nhits == 1 && struck_by == -1);
    word(at(COPY, "vt.hurt"), HURT);
    add(BRUTE);
    assert(get(at(COPY, "vt.hurt")) == HURT);
    word(BRUTE, table);
}

static void *worker_hit(void *arg)
{
    nx_engine_hurt_entry(arg);
    return NULL;
}

static void hit_events(void)
{
    pthread_t t;
    engine_hit other_thread = {.ecx = BRUTE, .amount = -17, .source = 4, .part = 7};
    unsigned sent = nhits;
    unsigned before = originals;
    assert(!pthread_create(&t, NULL, worker_hit, &other_thread) && !pthread_join(t, NULL));
    assert(originals == ++before && nhits == sent && struck_by == -17 && struck_part == 7);
    uint32_t locator = get(get(BRUTE) - 4);
    word(get(BRUTE) - 4, 0);
    shoot(BRUTE, -1, 4);
    assert(originals == ++before && nhits == sent);
    word(get(BRUTE) - 4, locator);
    shoot(BRUTE, -2.125f, 4);
    assert(originals == ++before && struck_by == -2.125f && struck_who == 4 && struck_part == 3);
    assert(!strcmp(last.str, "shot") && last.num == -2.125 && last.ent2.index == 4);
    edit = 1;
    edited = 6.25;
    shoot(BRUTE, 3, 4);
    assert(originals == ++before && struck_by == 6.25f);
    edited = 0;
    shoot(BRUTE, 3, 4);
    assert(originals == ++before && struck_by == 0);
    edited = NAN;
    shoot(BRUTE, 3, 4);
    assert(originals == ++before && struck_by == 3);
    edit = 0;
    cancel = 1;
    shoot(BRUTE, 7, 4);
    assert(originals == before);
    cancel = 0;
    unsigned count = nhits;
    shoot(BRUTE, NAN, 4);
    assert(nhits == count && originals == ++before && isnan(struck_by));
    engine_hit h = {.ecx = BRUTE, .edi = KICK, .ret = 0x9110, .source = 4};
    word(at(KICK, "ent.kind"), 15000);
    word(at(BULLET, "ent.kind"), 15000);
    nx_engine_hurt_entry(&h);
    assert(!strcmp(last.str, "kick") && last.ent2.index == 4);
    h.edi = BULLET;
    nx_engine_hurt_entry(&h);
    assert(!strcmp(last.str, "shot") && last.ent2.index == 4);
    extern uint32_t bone_shot;
    bone_shot = BULLET;
    word(at(BULLET, "ent.owner"), 4);
    head_hit = 1;
    ((uint32_t (*)(uint32_t, int32_t, float))binding("beast.hurt_bone")->handler)(BRUTE, 3, 1);
    assert(!strcmp(last.str, "head") && last.ent2.index == 4);
    bone_shot = head_hit = 0;
    h.ebp = h.edi = h.esi = h.ebx = GUEST;
    for (h.ret = 0x9140; h.ret <= 0x9143; ++h.ret) {
        nx_engine_hurt_entry(&h);
        assert(!strcmp(last.str, "melee") && last.ent2.gen == token(GUEST).gen);
    }
    h.ret = 0x9140;
    h.ebp = h.source = UINT32_MAX;
    nx_engine_hurt_entry(&h);
    assert(!last.ent2.gen);
    h.source = 4;
    h.ret = 0x9999;
    nx_engine_hurt_entry(&h);
    assert(!strcmp(last.str, "other") && last.ent2.index == 4);
    count = nhits;
    before = originals;
    nx_engine_apply_entry(&h);
    assert(nhits == count && originals == before + 1);
    h.ret = 0x9150;
    nx_engine_apply_entry(&h);
    assert(!strcmp(last.str, "crush") && !last.ent2.gen);
    h.ret = 0x9160;
    nx_engine_apply_entry(&h);
    assert(!strcmp(last.str, "drowning") && !last.ent2.gen);
    float amount = 9;
    edit = 1;
    edited = 0;
    assert(nx_engine_damage(token(GUEST), 4, 0x9120, &amount) && amount == 0 && !strcmp(last.str, "blast"));
    edit = 0;
    cancel = 1;
    assert(!nx_engine_damage(token(GUEST), 4, 0, &amount));
    cancel = 0;
    remove_in_handler = 1;
    before = originals;
    shoot(KICK, 1, 4);
    assert(originals == before && !forbidden_reads);
    inaccessible = remove_in_handler = 0;
    free_in_hurt = 1;
    shoot(BULLET, 1, 4);
    assert(originals == before + 1 && !forbidden_reads);
    inaccessible = free_in_hurt = 0;
}

static void lives(void)
{
    nx_game_ent from = token(GUEST), brute = token(BRUTE), other = token(OTHER);
    kill_inside = nested = 1;
    shoot(BRUTE, 90, 4);
    kill_inside = 0;
    assert(!ndied);
    nx_engine_tell(0);
    assert(ndied == 2 && deaths[0].ent.gen == other.gen && deaths[0].ent2.gen == from.gen);
    assert(deaths[1].ent.gen == brute.gen && deaths[1].ent2.index == 4);
    retire(OTHER);
    shoot(BRUTE, 90, 4);
    nx_engine_frame(NULL, 1);
    nx_engine_tell(0);
    assert(ndied == 2);
    rise(BRUTE);
    shoot(BRUTE, 90, 4);
    nx_engine_tell(0);
    assert(ndied == 3);
    nx_game_ent fish = join(FISH);
    number(at(FISH, "ent.pos") + 4, 77);
    number(at(FISH, "ent.ori"), 1.5707963f);
    number(at(GUEST, "ent.pos") + 8, 42);
    number(at(GUEST, "ent.hp"), 63);
    shoot(FISH, 100, from.index);
    retire(FISH);
    retire(GUEST);
    next_id = fish.index;
    nx_game_ent replacement = join(BULLET);
    check_snapshot = fish.index;
    nx_engine_tell(0);
    check_snapshot = 0;
    assert(ndied == 4 && last.ent.gen == fish.gen && last.ent2.gen == from.gen);
    assert(replacement.gen != fish.gen && api.ent_gen(NULL, fish.index) == replacement.gen);
    assert(as_float(get(at(BULLET, "ent.hp"))) == 80 && !api.ent_gen(NULL, from.index));
    retire(BULLET);
    nx_game_ent spider = join(SPIDER);
    word(at(SPIDER, "ent.state"), (uint32_t)-3);
    shoot(SPIDER, 1, 4);
    nx_engine_frame(NULL, 1);
    nx_engine_tell(0);
    assert(ndied == 4);
    ((kill_fn_t)binding("beast.kill")->handler)(SPIDER);
    nx_engine_tell(0);
    assert(ndied == 5 && last.ent.gen == spider.gen && !last.ent2.gen);
    nx_game_ent bloop = join(BLOOP);
    join(RANDOM);
    word(at(RANDOM, "ent.state"), UINT32_MAX);
    word(at(BLOOP, "ent.state"), UINT32_MAX);
    nx_engine_frame(NULL, 1);
    nx_engine_tell(0);
    assert(ndied == 6 && last.ent.gen == bloop.gen && !last.ent2.gen);
    rise(BLOOP);
    word(at(BLOOP, "ent.state"), UINT32_MAX);
    shoot(BLOOP, 4, 4);
    nx_engine_tell(0);
    assert(ndied == 7 && !last.ent2.gen);
    assert(as_float(get(at(BLOOP, "ent.hp"))) > 0 && !api.ent_alive(NULL, bloop.index));
    assert(!api.ent_order(NULL, &(nx_game_order){.what = NX_GAME_PUSH, .ent = bloop, .value = {60}}));
    unsigned count = nhits;
    placing = 1;
    join(CORPSE);
    placing = 0;
    nx_engine_frame(NULL, 1);
    nx_engine_tell(0);
    assert(ndied == 7 && nhits == count);
    shoot(PLAYER, 90, brute.index);
    nx_engine_tell(0);
    assert(ndied == 8 && last.ent.index == 4 && last.ent2.gen == brute.gen);
    rise(PLAYER);
    word(at(PLAYER, "player.dead"), 1);
    nx_engine_frame(NULL, 1);
    nx_engine_tell(0);
    assert(ndied == 9 && last.ent.index == 4 && !last.ent2.gen);
    rise(PLAYER);
    rise(BRUTE);
    nx_game_ent gone = join(OTHER);
    shoot(BRUTE, 90, gone.index);
    ids[gone.index] = 0;
    nx_engine_tell(0);
    assert(ndied == 10 && last.ent2.gen == gone.gen);
    retire(OTHER);
    rise(BRUTE);
}

static void guest_events(void)
{
    nx_game_ent guest = join(GUEST), brute = token(BRUTE);
    word(at(BRUTE, "ent.head_bone"), 3);
    head_hit = 1;
    cancel = 1;
    unsigned bones = nbones, count = nhits, before = ndied, struck = originals;
    assert(nx_engine_beast_hurt(brute, 50, guest.index, 3));
    assert(nbones == bones + 1 && nhits == count + 2 && last.ent2.gen == guest.gen && originals == struck);
    cancel = 0;
    edit = 1;
    edited = 42;
    assert(nx_engine_beast_hurt(brute, 5, guest.index, 3));
    edit = head_hit = 0;
    assert(nhits == count + 4 && nbones == bones + 2 && struck_by == 42);
    assert(!strcmp(hits[count + 2].str, "head") && hits[count + 2].ent2.gen == guest.gen);
    assert(!strcmp(last.str, "other") && last.ent2.gen == guest.gen && last.num == 5);
    nx_engine_tell(0);
    assert(ndied == before + 1 && last.ent2.gen == guest.gen);
    rise(BRUTE);
    count = nhits;
    assert(nx_engine_hold(brute, 0));
    assert(nx_engine_beast_bleed(brute, 200, 4, 0));
    nx_engine_frame(NULL, 1);
    assert(nx_engine_beast_end(brute, NX_BEAST_FALL, guest.index));
    assert(nx_engine_beast_end(brute, NX_BEAST_FALL, guest.index));
    nx_engine_tell(0);
    assert(ndied == before + 2 && last.ent2.gen == guest.gen && nhits == count);
    rise(BRUTE);
    assert(nx_engine_beast_lay(brute));
    nx_engine_frame(NULL, 1);
    nx_engine_tell(0);
    assert(ndied == before + 2 && nhits == count);
    rise(BRUTE);
    nx_game_ent mine = join(MINE);
    assert(nx_engine_beast_end(mine, NX_BEAST_LOST, guest.index));
    nx_engine_tell(0);
    assert(ndied == before + 2 && nhits == count);
    retire(MINE);
}

static void orders(void)
{
    nx_game_ent brute = token(BRUTE), player = token(PLAYER), guest = token(GUEST);
    nx_game_order o = {.what = NX_GAME_HURT, .by = 13, .depth = 2, .ent = brute, .source = player};
    unsigned before = originals, count = nhits, dead = ndied;
    assert(!api.ent_order(NULL, &o));
    o.value[0] = NAN;
    assert(!api.ent_order(NULL, &o));
    o.value[0] = 1000001;
    assert(!api.ent_order(NULL, &o));
    o.value[0] = 2;
    assert(api.ent_order(NULL, &o));
    next_order = (nx_game_order){.what = NX_GAME_PUSH, .ent = brute, .value = {120, -60, 30}};
    enqueue_at = NX_EV_DAMAGE;
    o.value[0] = 70;
    nx_engine_tell(0);
    assert(originals == before + 1 && struck_who == 4 && struck_part == -1 && struck_by == 2 && !pushes);
    assert(nhits == count + 1 && last.by == 13 && last.depth == 2 && !strcmp(last.str, "script"));
    nx_engine_tell(0);
    assert(pushes == 1 && method_fn == PUSH && as_float(method_args[0]) == 2 &&
           as_float(method_args[1]) == -1 && as_float(method_args[2]) == 0.5f);
    o.source = join(OTHER);
    assert(api.ent_order(NULL, &o));
    retire(OTHER);
    nx_engine_tell(0);
    assert(struck_who == -1 && !last.ent2.gen);
    rise(BRUTE);
    o.source = player;
    o.what = NX_GAME_KILL;
    assert(api.ent_order(NULL, &o));
    before = originals;
    count = nhits;
    scale_hit = 0.2f;
    nx_engine_tell(0);
    scale_hit = 1;
    assert(originals == before + 3 && nhits == count && ndied == dead);
    next_order.ent = player;
    enqueue_at = NX_EV_DEATH;
    nested_target = GUEST;
    nx_engine_tell(0);
    assert(ndied == dead + 1 && deaths[dead].by == 13 && deaths[dead].depth == 2 && pushes == 1);
    assert(deaths[dead].ent.gen == brute.gen && deaths[dead].ent2.gen == player.gen);
    nx_engine_tell(0);
    assert(ndied == dead + 2 && last.ent.gen == guest.gen && last.ent2.gen == player.gen && pushes == 2);
    rise(BRUTE);
    rise(GUEST);
    o.ent = join(OTHER);
    o.what = NX_GAME_HURT;
    o.value[0] = 100;
    assert(api.ent_order(NULL, &o));
    retire(OTHER);
    next_id = o.ent.index;
    nx_game_ent other = join(OTHER);
    assert(other.gen != o.ent.gen && !api.ent_order(NULL, &o));
    before = originals;
    nx_engine_tell(0);
    assert(originals == before);
    o.ent = brute;
    assert(api.ent_order(NULL, &o));
    nested = 1;
    count = nhits;
    nx_engine_tell(0);
    assert(nhits == count + 2 && !strcmp(hits[count].str, "script") && !strcmp(last.str, "blast"));
    assert(last.by == 13 && last.depth == 2 && last.ent2.gen == guest.gen);
    nx_engine_tell(0);
    assert(ndied == dead + 4 && deaths[dead + 2].ent2.gen == guest.gen && last.ent2.gen == player.gen);
    rise(BRUTE);
    o.ent = join(MINE);
    o.what = NX_GAME_KILL;
    assert(api.ent_order(NULL, &o));
    nx_engine_tell(0);
    assert(struck_by == 100);
    nx_engine_tell(0);
    assert(last.ent.gen == o.ent.gen);
    o.ent = player;
    o.source = brute;
    assert(api.ent_order(NULL, &o));
    nx_engine_tell(0);
    nx_engine_tell(0);
    assert(last.ent.gen == player.gen && last.ent2.gen == brute.gen && last.by == 13 && last.depth == 2);
    rise(PLAYER);
    for (int i = 0; i < 512; ++i)
        assert(api.ent_order(NULL, &next_order));
    assert(!api.ent_order(NULL, &next_order));
    word(at(BRUTE, "ent.state"), UINT32_MAX);
    before = pushes;
    ending = 1;
    nx_engine_tell(1);
    ending = 0;
    assert(!api.ent_order(NULL, &next_order));
    nx_engine_frame(NULL, 1);
    assert(api.ent_order(NULL, &next_order));
    nx_engine_tell(0);
    assert(last.ent.gen == brute.gen && last.kind == NX_EV_DEATH && before + 1 == pushes);
    rise(BRUTE);
    rise(OTHER);
    number(at(PLAYER, "ent.hp"), 20);
    shoot(BRUTE, 90, player.index);
    shoot(OTHER, 90, player.index);
    heal_killer = 1;
    nx_engine_tell(0);
    heal_killer = 0;
    assert(ndied >= 2 && as_float(get(at(PLAYER, "ent.hp"))) == 22);
    rise(PLAYER);
    rise(BRUTE);
}

static void finish_events(void)
{
    unsigned before = pushes, shots = ev_count[NX_EV_SHOT], dead = ndied;
    nx_game_order push = {.what = NX_GAME_PUSH, .ent = token(PLAYER), .value = {120, -60, 30}};
    api.want(NULL, NX_EV_SHOT);
    assert(api.ent_order(NULL, &push));
    shoot(BRUTE, 100, 4);
    word(nx_addr_of("player.hand"), 3);
    pellets = 1;
    binding("weapon.dispatch")->handler();
    trigger_on_death = 1;
    api.flush_events(NULL);
    trigger_on_death = 0;
    assert(ndied == dead + 1 && deaths[dead].ent.index == token(BRUTE).index);
    assert(last.kind == NX_EV_SHOT && ev_count[NX_EV_SHOT] == shots + 1 && pushes == before);
    nx_engine_tell(0);
    assert(ndied == dead + 1 && ev_count[NX_EV_SHOT] == shots + 1 && pushes == before + 1);
    rise(BRUTE);
    api.flush_events(NULL);
    assert(ndied == dead + 1);
    number(at(PLAYER, "ent.hp"), -1);
    word(at(PLAYER, "player.dead"), 1);
    api.flush_events(NULL);
    assert(ndied == dead + 2 && last.ent.index == token(PLAYER).index && !last.ent2.gen);
    nx_engine_frame(NULL, 1);
    nx_engine_tell(0);
    assert(ndied == dead + 2);
    rise(PLAYER);
}

static void reads_and_rays(void)
{
    nx_game_ent brute = token(BRUTE), player = token(PLAYER), ent;
    float v[3], eye[3], a[] = {10, 0, -20}, b[] = {110, 4, 20};
    int up;
    number(at(BRUTE, "ent.speed") + 8, -0.25f);
    assert(api.ent_vel(NULL, brute.index, v) && v[2] == -15);
    number(at(BRUTE, "ent.speed"), INFINITY);
    assert(!api.ent_vel(NULL, brute.index, v));
    assert(!api.ent_awake(NULL, player.index, &up));
    assert(api.ent_awake(NULL, brute.index, &up) && up);
    number(at(BRUTE, "ent.speed"), 1);
    assert(api.ent_vel(NULL, brute.index, v) && v[0] == 60);
    assert(nx_engine_hold(brute, 0));
    assert(!api.ent_vel(NULL, brute.index, v));
    assert(api.ent_awake(NULL, brute.index, &up) && up);
    word(at(BRUTE, "ent.state"), 3500);
    assert(api.ent_awake(NULL, brute.index, &up) && !up);
    assert(nx_engine_let_go(brute, 1));
    word(at(BRUTE, "ent.state"), 0);
    assert(api.ent_awake(NULL, brute.index, &up) && !up);
    put(nx_addr_of("view.place"), a, 12);
    number(nx_addr_of("view.rotation") + 12, 1);
    word(nx_addr_of("view.follow"), UINT32_MAX);
    assert(api.player_view(NULL, eye, v) && !memcmp(eye, a, 12) && v[2] == -1);
    word(nx_addr_of("view.follow"), brute.index);
    assert(!api.player_view(NULL, eye, v));
    word(nx_addr_of("view.follow"), player.index);
    number(nx_addr_of("view.rotation") + 4, 0.70710678f);
    assert(!api.player_view(NULL, eye, v));
    number(nx_addr_of("view.rotation") + 12, 0.70710678f);
    assert(api.player_view(NULL, eye, v) && fabsf(v[0] + 1) < 0.001f);
    uint8_t saved[0x30];
    memset(saved, 0xaa, sizeof saved);
    put(at(BRUTE, "mover.contact"), saved, sizeof saved);
    ray_target = BRUTE;
    entity_fraction = 0.5f;
    level_fraction = 0.25f;
    assert(api.raycast(NULL, a, b, 0, v, &ent) && !ent.gen && v[0] == 35 && v[1] == 1 && v[2] == -10);
    level_fraction = 0.5f;
    assert(api.raycast(NULL, a, b, 0, v, &ent) && !ent.gen && v[0] == 60);
    level_fraction = 0.75f;
    assert(api.raycast(NULL, a, b, 0, v, &ent) && ent.gen == brute.gen && v[0] == 60);
    assert(api.raycast(NULL, a, b, brute.index, v, &ent) && !ent.gen && v[0] == 85);
    level_fraction = 999;
    starts[0] = PLAYER;
    starts[1] = GUEST;
    word(at(PLAYER, "ent.flags"), 0x1001);
    word(at(GUEST, "ent.flags"), 0x211);
    traces = 0;
    assert(api.raycast(NULL, a, b, 0, v, &ent) && ent.gen == brute.gen && traces == 3);
    assert(!api.raycast(NULL, a, b, brute.index, v, &ent) && traces == 6);
    assert(get(at(PLAYER, "ent.flags")) == 0x1001 && get(at(GUEST, "ent.flags")) == 0x211);
    assert(!memcmp(engine_direct(at(BRUTE, "mover.contact")), saved, sizeof saved));
    assert(!api.raycast(NULL, a, a, 0, v, &ent));
    b[2] = 40000;
    assert(!api.raycast(NULL, a, b, 0, v, &ent));
    b[2] = NAN;
    assert(!api.raycast(NULL, a, b, 0, v, &ent) && traces == 6);
    b[2] = 20;
    memcpy(starts, (uint32_t[9]){PLAYER, BRUTE, BLOOP, SPIDER, OTHER, MINE, CORPSE, GUEST, RANDOM}, sizeof starts);
    for (int i = 0; i < 9; ++i)
        word(at(starts[i], "ent.flags"), 0x111);
    assert(!api.raycast(NULL, a, b, 0, v, &ent) && traces == 15);
    for (int i = 0; i < 9; ++i)
        assert(get(at(starts[i], "ent.flags")) == 0x111);
    assert(!memcmp(engine_direct(at(BRUTE, "mover.contact")), saved, sizeof saved));
}

static void event_limits(void)
{
    unsigned before = ndied, applied = pushes;
    for (int i = 0; i < 259; ++i) {
        word(at(PLAYER, "player.dead"), 1);
        nx_engine_frame(NULL, 1);
        rise(PLAYER);
    }
    nx_engine_tell(0);
    assert(ndied == before + 256 && overflow_logs == 1);
    assert(api.ent_order(NULL, &next_order));
    shoot(BRUTE, 100, 4);
    nx_engine_map_reset();
    nx_engine_frame(NULL, 1);
    nx_engine_tell(0);
    assert(ndied == before + 256 && pushes == applied);
    nx_engine_shutdown(NULL);
    assert(nx_engine_init(&context));
    nx_engine_fill_api(&api);
    nx_engine_frame(NULL, 1);
    nx_game_ent e;
    assert(api.find(NULL, "xHunter", &e, 1) == 0);
    rise(BRUTE);
    assert(api.find(NULL, "xBrute", &e, 1) == 1);
    unsigned count = originals;
    scale_hit = 0.2f;
    assert(api.ent_order(NULL, &(nx_game_order){.ent = e, .what = NX_GAME_KILL}));
    nx_engine_tell(0);
    scale_hit = 1;
    assert(originals == count + 3 && as_float(get(at(BRUTE, "ent.hp"))) <= 0);
}

static void missing_events(void)
{
    verified[nx_addr_index(nx_addr_tables, "item.pickup")] = 0;
    verified[nx_addr_index(nx_addr_tables, "secret.total")] = 0;
    verified[nx_addr_index(nx_addr_tables, "world.trace_level")] = 0;
    verified[nx_addr_index(nx_addr_tables, "player.dead")] = 0;
    verified[nx_addr_index(nx_addr_tables, "ent.speed")] = 0;
    verified[nx_addr_index(nx_addr_tables, "ent.asleep")] = 0;
    verified[nx_addr_index(nx_addr_tables, "view.rotation")] = 0;
    verified[nx_addr_index(nx_addr_tables, "vt.push")] = 0;
    assert(nx_engine_init(&context));
    nx_engine_fill_api(&api);
    nx_engine_frame(NULL, 1);
    int32_t found, total;
    assert(!api.secrets(NULL, &found, &total));
    assert(api.missing_events & (1u << NX_EV_PICKUP_TAKEN));
    assert(!api.raycast && !api.ent_vel && !api.ent_awake && !api.ent_order && !api.player_view);
    assert((api.missing_events & (1u << NX_EV_DEATH)) && !(api.missing_events & (1u << NX_EV_DAMAGE)));
    verified[nx_addr_index(nx_addr_tables, "vt.apply")] = 0;
    assert(nx_engine_init(&context));
    nx_engine_fill_api(&api);
    assert(api.missing_events & (1u << NX_EV_DAMAGE));
}

int main(void)
{
    main_thread = pthread_self();
    setup();
    weapon_events();
    handles();
    spawning();
    events();
    actors();
    world_ui();
    find_limit_and_reuse();
    gameplay_spawns();
    beasts();
    corrupt_and_missing();
    hit_setup();
    hit_events();
    lives();
    guest_events();
    orders();
    finish_events();
    reads_and_rays();
    event_limits();
    missing_events();
    nx_engine_shutdown(NULL);
    assert(!api.build(NULL) && !heap_strings && !forbidden_reads);
    puts("test-engine: handles, hits, lives, orders, rays, world, UI, monsters and missing entries passed");
    return 0;
}
