#include "nx_engine.h"
#include "engine_gamedata.h"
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
static uint8_t image[0x18000], verified[128];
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
static int override_event, nested_add;
enum { WALK_ITEM = 0x7200, BEAST = 0x7000, PLACEMENT = 0x7400, SECOND_BEAST = 0x7600, BIG_TYPE = 0x5100,
       SHOT_TYPE = 0x5200, SHOT = 0x7a00, SHOT_NODE = 0x7c00, BIG = 0x8000, STEP = 0x1f00 };

void (*nx_ui_text_seen)(double left, double top, double wide, double tall);
void nx_log(const char *fmt, ...) { assert(fmt && *fmt); }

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
    nx_gstr_make(out, name, (uint32_t)strlen(name));
}

static uint32_t method_fn, method_ent, method_args[3];
static unsigned updates;

uint32_t engine_method(uint32_t fn, uint32_t ent, const uint32_t args[3])
{
    method_fn = fn;
    method_ent = ent;
    memcpy(method_args, args, sizeof method_args);
    updates += ent == SHOT && fn == STEP;
    return 77;
}

uint32_t nx_engine_used(uint32_t ptr, uint32_t who);
static uint32_t patched;

int engine_patch_use(uint32_t slot)
{
    patched = slot;
    return 1;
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

static void install(void)
{
    const nx_fn orig[] = {(nx_fn)add_orig, dummy, NULL, (nx_fn)orig_z, (nx_fn)orig_m, (nx_fn)orig_s,
                          (nx_fn)orig_struck, (nx_fn)orig_struck, (nx_fn)orig_head, (nx_fn)orig_killed,
                          (nx_fn)orig_played};
    const char *names[] = {"ent.spawned", "ent.freed", "item.pickup", "zone.enter",
                           "zone.enter_multi", "secret.found", "beast.hurt", "beast.hurt_fish", "beast.hurt_bone",
                           "beast.kill", "sound.play_at"};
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

static void on_event(void *user, const nx_luau_event *ev, double *allow)
{
    assert(user == &context && nx_main_thread());
    ++ev_count[ev->kind];
    last = *ev;
    if (override_event && ev->kind == NX_EV_SPAWN) {
        double hp;
        assert(api.ent_hp(NULL, ev->ent.index, &hp) && hp == 255);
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

static void handles(void)
{
    nx_game_ent old, now, found[8];
    float v[3], p[3] = {-90, 4, 100};
    double hp;
    unsigned calls;
    assert(api.player_get(NULL, &old) && old.index == 4 && old.gen);
    assert(api.ent_alive(NULL, old.index) && !strcmp(api.ent_kind(NULL, 4), "player"));
    assert(api.ent_hp(NULL, 4, &hp) && hp == 80);
    assert(api.ent_set_hp(NULL, 4, 101) && api.ent_hp(NULL, 4, &hp) && hp == 101);
    assert(api.ent_set_hp(NULL, 4, 900) && api.ent_hp(NULL, 4, &hp) && hp == 200);
    assert(!api.ent_set_hp(NULL, 4, 0) && !api.ent_set_hp(NULL, 4, NAN));
    number(at(PLAYER, "ent.hp_max"), 0);
    assert(!api.ent_hp(NULL, 4, &hp) && !api.ent_set_hp(NULL, 4, 10));
    number(at(PLAYER, "ent.hp"), 0);
    assert(api.ent_alive(NULL, 4));
    number(at(PLAYER, "ent.hp_max"), 100);
    assert(!api.ent_alive(NULL, 4) && api.ent_gen(NULL, 4));
    number(at(PLAYER, "ent.hp"), 100);
    assert(api.ent_alive(NULL, 4));
    assert(!api.ent_set_pos(NULL, 4, p));
    word(at(VTABLE, "vt.place"), 0x1600);
    assert(api.ent_set_pos(NULL, 4, p) && method_fn == 0x1600 && method_ent == PLAYER);
    assert(as_float(method_args[0]) == -20 && as_float(method_args[1]) == 4 && as_float(method_args[2]) == 5);
    word(at(VTABLE, "vt.place"), 0);
    readonly = PLAYER;
    assert(!api.ent_set_pos(NULL, 4, p) && !api.ent_set_hp(NULL, 4, 1));
    readonly = 0;
    assert(api.find(NULL, "*", found, 8) == 1 && found[0].gen == old.gen);
    assert(api.find(NULL, "player", found, 8) == 1);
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
    name_lookups = 0;
    assert(api.find(NULL, "beast_brute", found, 3) == 1 && !name_lookups);
    word(at(VTABLE + 8, "vt.place"), 0x1600);
    assert(api.ent_set_pos(NULL, last.ent.index, p) && method_fn == 0x1600 && method_ent == BEAST);
    assert(api.ent_set_hp(NULL, last.ent.index, 900) && api.ent_hp(NULL, last.ent.index, &hp) && hp == 100);
    word(at(VTABLE + 8, "vt.place"), 0);
    method_fn = 0;
    unsigned calls = by_id_calls;
    assert(!api.find(NULL, "item_healthkit", found, 3) && !api.find(NULL, "xWasp", found, 3) && by_id_calls == calls);
    number(at(BEAST, "ent.hp"), 0);
    assert(!api.find(NULL, "beast_brute", found, 3));
    number(at(BEAST, "ent.hp"), 1);
    assert(api.find(NULL, "beast_brute", found, 3) == 1);
    retire(BEAST);
    blank(WALK_ITEM);
    word(at(WALK_ITEM, "ent.type"), VTABLE + 12);
    add(WALK_ITEM);
    assert(!strcmp(api.ent_kind(NULL, last.ent.index), "xWalkItem"));
    nx_gstr_make(engine_memory(at(WALK_ITEM, "item.type"), 28, 1), "food_soda", 9);
    assert(!strcmp(api.ent_kind(NULL, last.ent.index), "food_soda"));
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
    nx_regs r = {0};
    uint32_t zid, iid;
    blank(ITEM);
    add(ITEM);
    iid = last.ent.index;
    assert(!strcmp(api.ent_kind(NULL, iid), "item_healthkit"));
    blank(ZONE);
    add(ZONE);
    zid = last.ent.index;
    r.eax = ITEM;
    notify("item.pickup", &r);
    assert(last.kind == NX_EV_PICKUP && last.ent.index == 4 && last.ent2.index == iid && r.eax == ITEM);
    cancel = 1;
    notify("item.pickup", &r);
    assert(r.eax == 0 && ev_count[NX_EV_PICKUP] == 2);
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
    blank(SECRET);
    add(SECRET);
    ((zone_fn)binding("secret.found")->handler)(SECRET, 4);
    assert(last.kind == NX_EV_SECRET_FOUND && last.num == 1);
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
    nx_regs r = {0};
    (void)p;
    api.ui_message(NULL, line, strlen(line));
    memset(line, 'x', sizeof line);
    assert(!api.in_map(NULL) && !api.ent_alive(NULL, 4));
    r.eax = ITEM;
    notify("item.pickup", &r);
    assert(r.eax == ITEM);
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
    assert(!api.raycast && !api.set_next_map);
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
    assert(api.missing_events == (1u << NX_EV_DAMAGE | 1u << NX_EV_DEATH | 1u << NX_EV_INPUT));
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
    word(nx_addr_of("ui.screen") + 4, 0);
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
    enum { SLOTS = 0xb000, OBJECTS = 0xc000, TOTAL = NX_LUAU_FIND_MAX + 8 };
    nx_game_ent result[NX_LUAU_FIND_MAX + 1], old, collision;
    uint32_t list = nx_addr_of("ent.list"), saved_end = get(list + 4);
    uint32_t replacement = OBJECTS + 64 * TOTAL;
    for (unsigned i = 0; i < TOTAL; ++i) {
        uint32_t id = i == 0 ? 4 : i == 1 ? 1028 : 200 + i;
        uint32_t ptr = OBJECTS + 64 * i;
        word(SLOTS + 4 * i, ptr);
        word(at(ptr, "ent.id"), id);
        ids[id] = ptr;
    }
    word(list, SLOTS);
    word(list + 4, SLOTS + 4 * TOTAL);
    result[NX_LUAU_FIND_MAX].gen = 99;
    assert(api.find(NULL, "*", result, NX_LUAU_FIND_MAX + 1) == NX_LUAU_FIND_MAX);
    assert(result[NX_LUAU_FIND_MAX].gen == 99);
    old = result[0];
    collision = result[1];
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

int main(void)
{
    main_thread = pthread_self();
    setup();
    handles();
    spawning();
    events();
    actors();
    world_ui();
    find_limit_and_reuse();
    gameplay_spawns();
    beasts();
    corrupt_and_missing();
    nx_engine_shutdown(NULL);
    assert(!api.build(NULL) && !heap_strings && !forbidden_reads);
    puts("test-engine: handles, lifetime, registry, events, world, UI, monsters and missing entries passed");
    return 0;
}
