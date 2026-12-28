#include "mod_coop_rows.h"

static nx_fn original_drop;
static const struct {
    uint32_t table, hurt;
} prop_class[PROP_COUNT] = {
    [PROP_GLASS] = {0x63256c, 0x515f80}, [PROP_CRATE] = {0x6153c4, 0x43f760},
    [PROP_OIL] = {0x6150c4, 0x43f760}, [PROP_BAG] = {0x6156c4, 0x43f760},
    [PROP_BARREL] = {0x616744, 0x456460}, [PROP_TNT] = {0x615544, 0x43f760},
    [PROP_EXTINGUISHER] = {0x62b7dc, 0x5719c0}, [PROP_WALL] = {0x62b984, 0x500ca0},
    [PROP_SWITCH] = {0x631e8c, 0x515460}, [PROP_ONCE] = {0x632044, 0x515660},
    [PROP_DOOR] = {0x6315c4, 0x514d20}, [PROP_EXIT] = {0x610fbc, 0},
    [PROP_FIELD] = {0x62e794, 0}, [PROP_TIMER] = {0x60eac4, 0}, [PROP_COUNTER] = {0x60ff94, 0},
    [PROP_GATE] = {0x62eaec, 0}, [PROP_HARD] = {0x6328bc, 0}, [PROP_TRIG] = {0x6362a4, 0},
    [PROP_FIRE] = {0x615244, 0x43f760}, [PROP_TRASH] = {0x616a44, 0x43f760},
    [PROP_ICE] = {0x615844, 0x43f760}, [PROP_CHAIR] = {0x615b44, 0x43f760},
    [PROP_PANE] = {0x615cc4, 0x43f760}, [PROP_BASKET] = {0x615fc4, 0x43f760},
    [PROP_FOOTBALL] = {0x616144, 0x43f760}, [PROP_BEACH] = {0x616444, 0x43f760},
    [PROP_PALM] = {0x612494, 0x43f760}, [PROP_TALL] = {0x61260c, 0x43f760},
    [PROP_STATUE] = {0x612a74, 0x441230}, [PROP_BRAIN] = {0x62c9dc, 0x43f760},
    [PROP_PLANT] = {0x62cfbc, 0x509e70}, [PROP_CORPSE] = {0x62c864, 0x43f760},
    [PROP_ROAD] = {0x629a9c, 0x5719c0}, [PROP_BOX] = {0x629dcc, 0x5719c0},
    [PROP_LAMP] = {0x62a5e4, 0x5719c0}, [PROP_TORCH] = {0x62b13c, 0x5719c0},
    [PROP_COMPUTER] = {0x62b2e4, 0x4fedc0}, [PROP_BIN] = {0x62b48c, 0x5719c0},
    [PROP_WINDOW] = {0x62b634, 0x5719c0}, [PROP_DECO] = {0x632714, 0x5719c0},
    [PROP_MASK] = {0x6332ac, 0x5719c0}, [PROP_ADD] = {0x634b8c, 0x5719c0},
    [PROP_POWER] = {0x62bafc, 0x502630}
};

static const uint32_t prop_ear[PROP_COUNT] = {
    [PROP_EXIT] = 0x4385b0, [PROP_FIELD] = 0x50cb00, [PROP_TIMER] = 0x432200, [PROP_COUNTER] = 0x436cb0,
    [PROP_GATE] = 0x50db80, [PROP_HARD] = 0x5166d0, [PROP_TRIG] = 0x51fe90
};

typedef struct {
    uint32_t part[7];
} game_text;
typedef uint32_t (ENGINE_THISCALL *ear_fn)(uint32_t, game_text);

static nx_game_ent *rolling;

static const struct {
    uint32_t table, step;
} flights[] = {
    {0x6246f4, 0x4d7e00}, {0x6251dc, 0x4dc3d0}, {0x623154, 0x4ce540}, {0x6232d4, 0x4cfa10},
    {0x62805c, 0x4f1730}, {0x6281d4, 0x4f2be0}, {0x624d14, 0x4daab0}, {0x625684, 0x4de620},
    {0x6259b4, 0x4e0aa0}, {0x62377c, 0x4d1030}, {0, 0}, {0x627ee4, 0x4f10f0}
};
enum { FLIGHTS = sizeof flights / sizeof flights[0] };
static uint32_t flight_table[FLIGHTS][1 + 0x400 / 4];

static uint32_t ENGINE_THISCALL prop_flight(uint32_t ptr)
{
    uint32_t id, table;
    if (!read_field(ptr, TYPE, &table, 4))
        return 0;
    for (unsigned i = 0; i < FLIGHTS; ++i) {
        if (table != (uint32_t)(uintptr_t)(flight_table[i] + 1))
            continue;
        kill_fn step = (kill_fn)(uintptr_t)flights[i].step;
        live_ent *e = nx_main_thread() && identity(ptr, &id) ? *record(id) : NULL;
        if (!e || e->ptr != ptr || !e->prop_shot)
            return step(ptr);
        uint16_t old = coop_prop_source(e->prop_shot);
        uint32_t result = step(ptr);
        coop_prop_source(old);
        return result;
    }
    return 0;
}

static void prop_track_shot(live_ent *e, uint16_t shot)
{
    unsigned i = (shot >> 8) - 1;
    if (build_id != 17658549 || i >= FLIGHTS || !flights[i].table)
        return;
    uint32_t *slot = field(e->ptr, TYPE, 4, 1);
    if (!slot || *slot != flights[i].table)
        return;
    uint32_t *copy = flight_table[i];
    if (!copy[1]) {
        uint32_t step = flights[i].step;
        if (!engine_executable(step) || !read_at(*slot - 4, 0, copy, sizeof flight_table[i]) || copy[4] != step) {
            copy[1] = 0;
            return;
        }
        copy[4] = (uint32_t)(uintptr_t)prop_flight;
    }
    e->prop_shot = shot;
    *slot = (uint32_t)(uintptr_t)(copy + 1);
}

static int prop_type(uint32_t ptr)
{
    uint32_t table;
    if (read_field(ptr, TYPE, &table, 4))
        for (int k = 1; k < PROP_COUNT; ++k)
            if (table == prop_class[k].table)
                return k;
    return 0;
}

static int prop_of(uint32_t ptr)
{
    uint32_t id;
    if (!nx_main_thread() || !handles_ready() || !identity(ptr, &id))
        return -1;
    live_ent *e = *record(id);
    if (!e || e->ptr != ptr)
        return -1;
    unsigned i = e->placement;
    return i < placements.count && placements.at[i].kind == prop_type(ptr) ? (int)i : -1;
}

static int prop_spent(const uint8_t *b, int k)
{
    return (k == PROP_WALL || k == PROP_POWER) && whole(b, 0x5c) > 0;
}

static uint8_t *prop_data(nx_game_ent ent, int kind, int write)
{
    live_ent *e = resolve(ent.index);
    if (!e || e->handle.gen != ent.gen || prop_type(e->ptr) != kind)
        return NULL;
    unsigned len = (kind >= PROP_SWITCH && kind <= PROP_DOOR) || kind == PROP_GATE ? 0x340 :
                   kind == PROP_EXIT || kind == PROP_FIELD ? 0x310 : 0x1d8;
    return span(e->ptr, 0, len, write);
}

static int prop_bounds(nx_game_ent ent, float centre[3], float half[3])
{
    const uint8_t *b = prop_data(ent, PROP_GLASS, 0);
    if (!b)
        return 0;
    memcpy(centre, b + 0xc, 12);
    memcpy(half, b + 0x24, 12);
    return 1;
}

static int prop_read(nx_game_ent ent, coop_change *c)
{
    int32_t now;
    int k = c->kind;
    const uint8_t *b = prop_data(ent, k, 0);
    if (!b || !data(MAP_TIME, &now, 4))
        return 0;
    c->flags = 0;
    c->value = 0;
    if (k >= PROP_SWITCH && k <= PROP_DOOR) {
        int64_t left = (int64_t)whole(b, 0x68) - now;
        c->delay = (uint8_t)(k == PROP_SWITCH && left > 0 && left <= 15 ? left : 0);
        c->value = real(b, 0xe4);
        c->flags = (uint8_t)((whole(b, 0x1ac) ? PROP_UP : 0) | (b[0xf4] ? PROP_STOP : 0));
        c->wait = k == PROP_SWITCH ? whole(b, 0x12c) : 0;
    } else if (k == PROP_EXIT) {
        c->flags = whole(b, 0x19c) ? 0 : PROP_UP;
        c->wait = c->flags ? whole(b, 0x2e0) : 0;
        if (c->wait < 0)
            c->wait = 0;
    } else if (k == PROP_FIELD)
        c->flags = whole(b, 0x1d0) ? PROP_UP : 0;
    else if (k == PROP_COUNTER) {
        c->flags = b[0x50] ? PROP_GONE : 0;
        c->wait = c->flags ? 0 : whole(b, 0x1cc);
    } else if (k == PROP_TIMER) {
        c->wait = whole(b, 0x1cc);
        c->extra = whole(b, 0x1d0);
        c->flags = b[0x52] ? PROP_STOP : 0;
    } else if (k == PROP_GATE) {
        c->value = real(b, 0xe4);
        c->flags = b[0x52] ? PROP_STOP : 0;
    } else if (k == PROP_HARD || k == PROP_TRIG) {
        c->flags = b[0x50] ? PROP_GONE : k == PROP_TRIG && !whole(b, 0x19c) ? PROP_UP : 0;
    } else if (prop_spent(b, k))
        c->flags = PROP_GONE;
    else {
        c->value = real(b, 0x30);
        if (k == PROP_BARREL) {
            c->wait = whole(b, 0x12c);
            if (c->value < 0.5f)
                c->value = 0.5f;
        }
    }
    return c->value >= 0 && c->value <= 100000 && c->wait >= 0 && c->wait <= 1000000;
}

static uint32_t prop_loot(float x, float y, float z)
{
    typedef uint32_t (*roll_fn)(float, float, float);
    uint32_t ptr = ((roll_fn)original_drop)(x, y, z);
    live_ent *e;
    uint32_t table;
    if (nx_main_thread() && rolling && (e = from_ptr(ptr)) && read_field(ptr, TYPE, &table, 4) && table == 0x613ac4)
        *rolling = e->handle;
    return ptr;
}

static int prop_drop(const float pos[3], const char *name)
{
    nx_game_ent made;
    float start[3] = {pos[0], pos[1] - 49, pos[2]};
    if (!spawn_named(NULL, "xWalkItem", name, start, NULL, &made))
        return 0;
    live_ent *e = resolve(made.index);
    float *up = e ? span(e->ptr, 0x1c, 4, 1) : NULL;
    if (up)
        *up = 3;
    return 1;
}

static uint32_t break_prop(uint32_t ptr, unsigned index, int remote)
{
    nx_game_ent item = {0}, *parent = rolling;
    int k = placements.at[index].kind, drop = 0, former = coop_prop_blast(-1);
    int32_t sends = 0;
    read_field(ptr, SENDS, &sends, 4);
    if (!remote)
        coop_relay_prop(sends, 0, 1);
    if (k >= PROP_BARREL && k <= PROP_EXTINGUISHER)
        coop_prop_blast((int)index + 1);
    rolling = k >= PROP_CRATE && k <= PROP_BAG ? &item : NULL;
    uint32_t result = ((kill_fn)(uintptr_t)0x554480)(ptr);
    rolling = parent;
    coop_prop_blast(former);
    if (!remote)
        coop_relay_prop(sends, 0, 0);
    char name[KIND_MAX + 1];
    if (item.gen) {
        if (nx_engine_param(item, name))
            drop = coop_drop_number(name);
        nx_actor picked;
        if (!remote && drop) {
            if (nx_engine_actor(item, &picked))
                coop_prop_roll(index, picked.pos);
            else
                drop = 0;
        }
        if (remote || (drop && coop_prop_shared())) {
            nx_actor a = {.ent = item};
            nx_engine_actor_set(&a, NX_ACTOR_REMOVE);
        }
    }
    uint8_t dead;
    if (!remote && read_field(ptr, DEAD, &dead, 1) && dead)
        coop_prop_hit(index, 0, 1, drop);
    return result;
}

static uint32_t ENGINE_THISCALL prop_killed(uint32_t ptr)
{
    int index = prop_of(ptr);
    if (index < 0)
        return ((kill_fn)(uintptr_t)0x554480)(ptr);
    if (coop_replaying())
        return 0;
    if (placements.at[index].kind == PROP_BARREL) {
        uint8_t *b = prop_data(placements.at[index].ent, PROP_BARREL, 1);
        if (b && whole(b, 0x12c) == 45 && coop_hold_fuse((unsigned)index)) {
            set_whole(b, 0x12c, 44);
            return 0;
        }
    }
    return break_prop(ptr, (unsigned)index, 0);
}

static int prop_stays(int k)
{
    return (k >= PROP_WALL && k <= PROP_DOOR) || k == PROP_POWER;
}

static int32_t prop_signal(const uint8_t *b, int k)
{
    if (k == PROP_WALL || k == PROP_POWER)
        return whole(b, 0x5c);
    if (k == PROP_DOOR && b[0xf4] && real(b, 0xe4) < (float)whole(b, 0x33c) - 1)
        return 0;
    return whole(b, 0x1ac);
}

static uint32_t ENGINE_THISCALL prop_hurt(uint32_t ptr, float amount, int32_t by, int32_t part)
{
    int k = prop_type(ptr), index = prop_of(ptr);
    hurt_fn fn = (hurt_fn)(uintptr_t)prop_class[k].hurt;
    if (!fn)
        return 0;
    if (index < 0)
        return fn(ptr, amount, by, part);
    if (coop_ignore_prop((uint32_t)by))
        return 0;
    uint8_t *b = prop_data(placements.at[index].ent, k, 0);
    if (!b)
        return fn(ptr, amount, by, part);
    float hp = real(b, 0x30);
    int action = prop_stays(k);
    int32_t before = prop_signal(b, k), sends = whole(b, 0x1a0);
    if (action)
        coop_relay_prop(sends, 0, 1);
    uint32_t result = fn(ptr, amount, by, part);
    if (action)
        coop_relay_prop(sends, 0, 0);
    if ((b = prop_data(placements.at[index].ent, k, 0)))
        coop_prop_hit((unsigned)index, hp - real(b, 0x30), action && before != prop_signal(b, k), 0);
    return result;
}

static int hurt_behind(uint32_t table, uint32_t expected, uint32_t fn);

static int prop_patch(uint32_t table, uint32_t offset, uint32_t expected, nx_fn handler)
{
    uint32_t addr = table + offset, was, fn = (uint32_t)(uintptr_t)handler;
    DWORD old, ignored;
    if (!read_at(addr, 0, &was, 4))
        return 0;
    if (was == fn)
        return 1;
    if (was == ENGINE_HURT)
        return hurt_behind(table, expected, fn);
    if (was != expected || !engine_executable(was) || !VirtualProtect((void *)(uintptr_t)addr, 4, PAGE_READWRITE, &old))
        return 0;
    memcpy((void *)(uintptr_t)addr, &fn, 4);
    VirtualProtect((void *)(uintptr_t)addr, 4, old, &ignored);
    return 1;
}

static uint32_t ENGINE_THISCALL prop_told(uint32_t ptr, game_text text)
{
    int k = prop_type(ptr), index = prop_of(ptr);
    if (!prop_ear[k])
        return 0;
    if (index >= 0 && !coop_prop_listens((unsigned)index, engine_used, engine_scripted)) {
        nx_gstr_free(&text);
        return 0;
    }
    return ((ear_fn)(uintptr_t)prop_ear[k])(ptr, text);
}

static int prop_say(nx_game_ent ent, int k, const char *word)
{
    game_text text = {{0}};
    uint8_t *b = prop_ear[k] ? prop_data(ent, k, 1) : NULL;
    if (!b || b[0x50] || nx_gstr_make(&text, word, (uint32_t)strlen(word)))
        return 0;
    ((ear_fn)(uintptr_t)prop_ear[k])((uint32_t)(uintptr_t)b, text);
    return 1;
}

static int prop_pass(nx_game_ent ent, int wake)
{
    game_text text = {{0}};
    uint32_t table, ear;
    live_ent *e = nx_main_thread() && handles_ready() ? resolve(ent.index) : NULL;
    uint8_t *b = e && e->handle.gen == ent.gen ? span(e->ptr, 0, 0x1a4, 1) : NULL;
    if (!b || b[0x50] || (wake && !(whole(b, 0x40) & 0x40)))
        return 0;
    if (!wake) {
        set_whole(b, 0x1a0, 0);
        set_whole(b, 0x40, whole(b, 0x40) & ~0x10);
        b[0x50] = 1;
        return 1;
    }
    if (!read_field(e->ptr, TYPE, &table, 4) || !read_at(table + 0xb4, 0, &ear, 4) || !engine_executable(ear) ||
        nx_gstr_make(&text, "open", 4))
        return 0;
    ((ear_fn)(uintptr_t)ear)(e->ptr, text);
    return 1;
}

static void prop_bind(void)
{
    int32_t own[32];
    unsigned nown = 0;
    for (unsigned i = 0; i < placements.count; ++i) {
        coop_row *ref = &placements.at[i];
        int k = ref->kind;
        uint8_t *b = k ? prop_data(ref->ent, k, 0) : NULL;
        if (!b)
            continue;
        coop_placement p = {.ent = ref->ent, .kind = (uint8_t)k, .hp = real(b, 0x30),
                            .tag = whole(b, 0x19c), .sends = whole(b, 0x1a0)};
        memcpy(p.start, b + 0xc, 12);
        if (p.tag <= 0)
            p.tag = ref->tag;
        if ((k == PROP_EXIT && whole(b, 0x44) != 95) || ((k == PROP_EXIT || (k >= PROP_GATE && k <= PROP_TRIG)) && p.tag <= 0))
            continue;
        ref->tag = p.tag;
        if (k == PROP_TIMER) {
            char name[KIND_MAX + 1];
            text_of(resolve(ref->ent.index)->ptr, ENT_NAME, name);
            if (!strcmp(name, "own")) {
                if (nown < sizeof own / sizeof *own)
                    own[nown++] = p.sends;
                continue;
            }
        }
        if (prop_class[k].hurt) {
            uint32_t table = prop_class[k].table;
            p.loot = (uint8_t)((k == PROP_CRATE && whole(b, 0x1cc) > 0) || k == PROP_OIL || k == PROP_BAG);
            if ((p.loot && !original_drop) || !(p.hp > 0 || prop_spent(b, k)) ||
                ((k == PROP_GLASS || k >= PROP_ROAD) && (p.hp > 1000 || real(b, 0x34) > 1000)) ||
                (!prop_stays(k) &&
                 !prop_patch(table, 0x24, 0x554480, (nx_fn)prop_killed)) ||
                !prop_patch(table, 0x18, prop_class[k].hurt, (nx_fn)prop_hurt)) {
                ref->kind = 0;
                continue;
            }
        }
        if (prop_ear[k] && !prop_patch(prop_class[k].table, 0xb4, prop_ear[k], (nx_fn)prop_told))
            continue;
        coop_bind_prop(i, &p);
    }
    while (nown)
        coop_break_private(own[--nown]);
}

static int prop_apply(nx_game_ent ent, const coop_change *c, int live)
{
    int32_t now;
    int k = c->kind;
    uint8_t *b = prop_data(ent, k, 1);
    if (!b || !data(MAP_TIME, &now, 4))
        return 0;
    uint32_t ptr = (uint32_t)(uintptr_t)b;
    int32_t flags = whole(b, 0x40);
    if (live) {
        if (prop_stays(k)) {
            uint32_t id;
            if (!data(PLAYER, &id, 4) || !id || !from_id(id))
                return 0;
            int32_t before = prop_signal(b, k);
            ((hurt_fn)(uintptr_t)prop_class[k].hurt)(ptr, k == PROP_WALL || k == PROP_POWER ? real(b, 0x30) : 0, (int32_t)id, -1);
            int done = before != prop_signal(b, k);
            if (done && !coop_replaying())
                coop_prop_hit(c->row, 0, 1, 0);
            return done;
        }
        break_prop(ptr, c->row, coop_replaying());
        return 1;
    }
    if (k >= PROP_SWITCH && k <= PROP_DOOR) {
        int32_t count = whole(b, 0x33c);
        if (count <= 0 || c->value >= (float)count || c->wait > 60 || now > INT32_MAX - 15)
            return 0;
        set_whole(b, 0x1ac, c->flags & PROP_UP);
        b[0xf4] = (c->flags & PROP_STOP) != 0;
        set_real(b, 0xe4, c->value);
        if (k == PROP_SWITCH) {
            set_whole(b, 0x12c, c->wait);
            set_whole(b, 0x68, now + c->delay);
        }
    } else if (k == PROP_EXIT) {
        int locked = !(c->flags & PROP_UP);
        int32_t tag = placements.at[c->row].tag;
        if (tag <= 0 || c->wait > 20 || b[0x50])
            return 0;
        set_whole(b, 0x19c, locked ? tag : 0);
        set_whole(b, 0x2e0, locked ? 0 : c->wait);
        set_whole(b, 0x40, (flags & ~0x840) | (locked ? 0x40 : c->wait ? 0 : 0x800));
        b[0x52] = 0;
    } else if (k == PROP_FIELD) {
        if (whole(b, 0x19c) == INT32_MAX)
            return 1;
        int off = c->flags & PROP_UP;
        set_whole(b, 0x1d0, off);
        set_whole(b, 0x40, (flags & ~0x211) | (off ? 0x200 : 0x11));
        b[0x30f] = !off;
        set_real(b, 0x84, 0);
        set_real(b, 0x14c, off ? 0 : 0.33f);
    } else if (k == PROP_COUNTER && !(c->flags & PROP_GONE)) {
        if (b[0x50])
            return 0;
        set_whole(b, 0x1cc, c->wait);
    } else if (k == PROP_TIMER && !(c->flags & PROP_GONE)) {
        if (c->wait > whole(b, 0x5c) || c->extra > whole(b, 0x1d0))
            return 0;
        set_whole(b, 0x1cc, c->wait);
        set_whole(b, 0x1d0, c->extra);
        b[0x52] = (c->flags & PROP_STOP) != 0;
    } else if (k == PROP_GATE) {
        if (whole(b, 0x33c) <= 0 || c->value > (float)whole(b, 0x33c))
            return 0;
        if (c->value <= 0 && (c->flags & PROP_STOP))
            return 1;
        if (b[0x52] && (real(b, 0xe4) > 0 || !prop_say(ent, k, "open") || !(b = prop_data(ent, k, 1))))
            return b != NULL;
        if (c->value > 1)
            set_real(b, 0xe4, c->value - 1);
    } else if (k == PROP_TRIG && !(c->flags & PROP_GONE)) {
        if (c->flags & PROP_UP)
            set_whole(b, 0x19c, 0);
    } else if (c->flags & PROP_GONE) {
        if (k == PROP_WALL || k == PROP_POWER) {
            if (!whole(b, 0x5c)) {
                int32_t sends = whole(b, 0x1a0);
                set_whole(b, 0x1a0, 0);
                ++quiet;
                int done = prop_apply(ent, c, 1);
                --quiet;
                if (k == PROP_POWER)
                    set_whole(b, 0x5c, 149);
                else
                    set_whole(b, 0x1a0, sends);
                return done;
            }
        } else {
            set_whole(b, 0x40, flags & ~0x10);
            b[0x50] = 1;
        }
    } else {
        set_real(b, 0x30, c->value);
        if (k == PROP_BARREL) {
            if (c->wait >= 0 && c->wait <= 44)
                set_whole(b, 0x12c, c->wait);
            b[0x52] = 0;
        }
    }
    return 1;
}
