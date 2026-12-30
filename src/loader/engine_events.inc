#if defined(NX_HAVE_NET) && defined(_WIN32) && !defined(NX_TEST_BUILD)
#define NX_MAP_PLACEMENTS
#include "engine_breakables.inc"
#include "engine_remote.inc"
#include "engine_rows.inc"
#endif

typedef void (*spawn_fn)(uint32_t);
typedef void (ENGINE_THISCALL *zone_fn)(uint32_t, uint32_t);

static int emit(const nx_luau_event *ev, double *result, unsigned guard)
{
    int cancelled = 0;
    if (sink) {
        unsafe_dispatch += guard;
        cancelled = sink(sink_user, ev, result);
        unsafe_dispatch -= guard;
    }
    return cancelled;
}

typedef struct {
    uint32_t locator, table, hurt, apply;
} hit_slots;

static hit_slots armed[BUCKETS];
static unsigned type_offset;
static unsigned nqueued;
static int seeded, delivering, ending;
static const nx_game_order *doing;
static uint32_t requested;

typedef struct {
    nx_luau_event event;
    unsigned after;
} weapon_record;

typedef struct {
    death deaths[256];
    weapon_record weapons[32];
    nx_game_order orders[512];
    unsigned ndeaths, norders, nweapons;
    int overflow, weapon_overflow;
} event_batch;

static event_batch batches[2], *pending = batches;

static nx_fn orig_dispatch, orig_transfer;
static unsigned weapon_wanted;

static const char *weapon_name(int hand)
{
    static const char *const names[] = {
        "none", "gun_tool", "gun_pistol", "gun_shotgun", "gun_subgun", "gun_remote", "gun_launcher",
        "gun_flame", "ammo_tripmine", "gun_bloop", "item_healthkit", NULL, "rocket", NULL, NULL, NULL,
        "gun_railgun"};
    return hand > 0 && (size_t)hand < sizeof names / sizeof *names && names[hand] ? names[hand] : "none";
}

static unsigned missing_weapons(void)
{
    unsigned missing = 0;
    if (!entry[PLAYER] || !entry[HAND] || !entry[DEMO] || !trackable())
        return (1u << NX_EV_SHOT) | (1u << NX_EV_RELOAD) | (1u << NX_EV_WEAPON_CHANGE);
    if (!nx_hook_ok("weapon.dispatch"))
        missing |= (1u << NX_EV_SHOT) | (1u << NX_EV_WEAPON_CHANGE);
    if (!entry[SPAWNED] || !row[OWNER] || !entry[BARREL] || !entry[ALT_FIRE] || !addresses->nsites)
        missing |= 1u << NX_EV_SHOT;
    if (!nx_hook_ok("weapon.transfer") || !entry[AMMO] || !entry[SHELLS] || !entry[PISTOL_CLIP] ||
        !entry[SMG_CLIP] || !entry[LAUNCHER_CLIP] || !entry[FLAME_CLIP])
        missing |= 1u << NX_EV_RELOAD;
    return missing;
}

static int local_hand(nx_game_ent *me, int32_t *hand)
{
    uint8_t demo;
    return handles_ready() && data(DEMO, &demo, 1) && !demo && data(HAND, hand, 4) && player_get(NULL, me);
}

static nx_luau_event *weapon_event(nx_luau_event_kind kind, nx_game_ent me, int hand)
{
    if (pending->nweapons == sizeof pending->weapons / sizeof *pending->weapons) {
        if (!pending->weapon_overflow)
            nx_log("engine: weapon event queue full, dropping the rest");
        pending->weapon_overflow = 1;
        return NULL;
    }
    weapon_record *r = &pending->weapons[pending->nweapons++];
    r->after = pending->ndeaths;
    r->event = (nx_luau_event){.kind = kind, .ent = me, .str = weapon_name(hand)};
    return &r->event;
}

typedef struct {
    nx_game_ent me;
    int32_t hand;
    nx_luau_event *shot;
} firing;

static firing *dispatching;
static nx_game_ent holder;
static int32_t held;

static void observe_hand(nx_game_ent me, int32_t hand)
{
    if (!(weapon_wanted & (1u << NX_EV_WEAPON_CHANGE)))
        return;
    if (holder.index == me.index && holder.gen == me.gen && strcmp(weapon_name(held), weapon_name(hand))) {
        nx_luau_event *e = weapon_event(NX_EV_WEAPON_CHANGE, me, hand);
        if (e)
            e->str2 = weapon_name(held);
    }
    holder = me;
    held = hand;
}

static int launched_here(uint32_t ptr, uint32_t caller)
{
    uint32_t owner, displacement;
    uint8_t op;
    const nx_addr_site *site = nx_addr_site_at(addresses, caller);
    if (!site || strncmp(site->kind, "launch", 6) || caller < 5 ||
        !read_at(caller - 5, 0, &op, 1) || op != 0xe8 ||
        !read_at(caller - 4, 0, &displacement, 4) || caller + displacement != entry[SPAWNED]->addr ||
        !read_at(ptr, row[OWNER], &owner, 4) || owner != dispatching->me.index)
        return 0;
    if (!strcmp(site->kind, "launch_shell")) {
        int32_t barrel;
        return data(BARREL, &barrel, 4) ? 1 + (barrel == 4) : 0;
    }
    if (!strcmp(site->kind, "launch_trigger")) {
        uint8_t alt;
        return data(ALT_FIRE, &alt, 1) ? 1 + (alt != 0) : 0;
    }
    return 1 + !strcmp(site->kind, "launch_alt");
}

static void dispatch_weapon(void)
{
    firing call = {0};
    if (!(weapon_wanted & ((1u << NX_EV_SHOT) | (1u << NX_EV_WEAPON_CHANGE))) ||
        !local_hand(&call.me, &call.hand)) {
        orig_dispatch();
        return;
    }
    observe_hand(call.me, call.hand);
    firing *outer = dispatching;
    dispatching = weapon_wanted & (1u << NX_EV_SHOT) ? &call : NULL;
    orig_dispatch();
    dispatching = outer;
    int32_t hand;
    if ((weapon_wanted & (1u << NX_EV_WEAPON_CHANGE)) && data(HAND, &hand, 4) && hand != call.hand)
        observe_hand(call.me, hand);
}

#ifdef _WIN32
#define WEAPON_CALL __stdcall
#else
#define WEAPON_CALL
#endif
typedef void (WEAPON_CALL *transfer_fn)(uint32_t);

static void WEAPON_CALL transfer(uint32_t ptr)
{
    static const enum entry clips[] = {0, 0, PISTOL_CLIP, SHELLS, SMG_CLIP, 0, LAUNCHER_CLIP, FLAME_CLIP};
    nx_game_ent me;
    int32_t hand, before, reserve, loaded, left;
    if (!(weapon_wanted & (1u << NX_EV_RELOAD)) || !local_hand(&me, &hand) ||
        hand < 2 || hand > 7 || !clips[hand] || by_id(me.index) != ptr ||
        !data(clips[hand], &before, 4) || !read_at(entry[AMMO]->addr, 4u * (unsigned)hand, &reserve, 4)) {
        ((transfer_fn)orig_transfer)(ptr);
        return;
    }
    ((transfer_fn)orig_transfer)(ptr);
    if (data(clips[hand], &loaded, 4) && read_at(entry[AMMO]->addr, 4u * (unsigned)hand, &left, 4) &&
        loaded > before && left >= 0 && (int64_t)loaded - before == (int64_t)reserve - left) {
        nx_luau_event *e = weapon_event(NX_EV_RELOAD, me, hand);
        if (e) {
            e->num = reserve - left;
            e->loaded = loaded;
            e->reserve = left;
        }
    }
}

static hit_slots *slots_for(uint32_t table)
{
    uint32_t locator;
    if (table < 4 || !read_at(table - 4, 0, &locator, 4) || !locator)
        return NULL;
    size_t i = (locator >> 2) % BUCKETS;
    for (size_t n = 0; n < BUCKETS; ++n, i = (i + 1) % BUCKETS)
        if (!armed[i].locator || armed[i].locator == locator)
            return &armed[i];
    return NULL;
}

#ifdef NX_MAP_PLACEMENTS
static int hurt_behind(uint32_t table, uint32_t expected, uint32_t fn)
{
    hit_slots *s = slots_for(table);
    if (!s || !s->locator || (s->hurt != fn && s->hurt != expected))
        return 0;
    s->hurt = fn;
    return 1;
}
#endif

static uint32_t original_hurt(uint32_t table)
{
    uint32_t fn;
    if (!read_field(table, VT_HURT, &fn, 4))
        return 0;
    if (fn != ENGINE_HURT)
        return fn;
    hit_slots *s = slots_for(table);
    return s ? s->hurt : 0;
}

static void arm(live_ent *e)
{
    class_name *c = entity_class(e);
    uint32_t hurt, apply;
    hit_slots *s;
    if (!c || !engine_image(c->vtable) || !(s = slots_for(c->vtable)) ||
        !read_field(c->vtable, VT_HURT, &hurt, 4) || !read_field(c->vtable, VT_APPLY, &apply, 4))
        return;
    if (!s->locator) {
        uint32_t locator;
        if (hurt == ENGINE_HURT || apply == ENGINE_APPLY ||
            !engine_executable(hurt) || !engine_executable(apply) || !runtime_class(e, c) ||
            !read_at(c->vtable - 4, 0, &locator, 4))
            return;
        type_offset = entry[TYPE]->addr;
        *s = (hit_slots){locator, c->vtable, hurt, apply};
    }
    if (hurt == s->hurt)
        engine_patch(c->vtable + entry[VT_HURT]->addr, ENGINE_HURT);
    if (apply == s->apply)
        engine_patch(c->vtable + entry[VT_APPLY]->addr, ENGINE_APPLY);
}

static int adding(uint32_t ptr)
{
    for (observation *o = observing; o; o = o->prev)
        if (o->adding && o->ptr == ptr)
            return 1;
    return 0;
}

static int monster(live_ent *e)
{
    class_name *c = beast_class(e);
    return c && c->monster;
}

static void seed(live_ent *e)
{
    const uint8_t *b = engine_direct(e->ptr);
    if (!e->life && !adding(e->ptr)) {
        if (entry[PLAYER_DEAD] && is_me(e->handle.index)) {
            e->player = 1;
            e->life = b[entry[PLAYER_DEAD]->addr] ? 2 : 1;
        } else if (row[STATE] && entry[HP] && entry[ENT_KIND] && monster(e)) {
            int dead = real(b, entry[HP]->addr) <= 0 || whole(b, row[STATE]) == DYING ||
                       whole(b, entry[ENT_KIND]->addr) == 0x891c;
            e->life = dead ? 2 : 1;
        }
    }
}

static void arm_map(void)
{
    const uint8_t *slots;
    size_t n;
    if (seeded || !handles_ready() || !list_view(&slots, &n))
        return;
    for (size_t i = 0; i < n; ++i) {
        live_ent probe = {.ptr = (uint32_t)whole(slots, (uint32_t)i * 4)};
        if (!probe.ptr)
            continue;
        arm(&probe);
        live_ent *e = from_slot(probe.ptr, i);
        if (e)
            seed(e);
    }
    seeded = 1;
}

static void capture(snapshot *s, live_ent *e, int victim)
{
    const char *kind = is_me(e->handle.index) ? "player" : map_name_of(e);
    s->handle = e->handle;
    if (kind)
        strcpy(s->kind, kind);
    s->has_pos = read_position(e, s->pos);
    s->has_ori = read_orientation(e, s->ori);
    starting_health(e, &s->hp_max);
    s->has_hp = victim || read_health(e, &s->hp);
    s->alive = !victim && (!s->has_hp || s->hp > 0);
}

static void died(live_ent *e, nx_game_ent killer)
{
    if (e->life != 1)
        return;
    e->life = 2;
    if (!want_death)
        return;
    if (pending->ndeaths == sizeof pending->deaths / sizeof *pending->deaths) {
        if (!pending->overflow)
            nx_log("engine: more than 256 deaths in one step, dropping the rest");
        pending->overflow = 1;
        return;
    }
    death *d = &pending->deaths[pending->ndeaths++];
    *d = (death){.by = doing ? doing->by : 0, .depth = doing ? doing->depth : 0};
    capture(&d->victim, e, 1);
    live_ent *from = killer.gen ? *record(killer.index) : NULL;
    if (from && from->handle.gen == killer.gen)
        capture(&d->killer, from, 0);
}

static int down(const live_ent *e)
{
    const uint8_t *b = engine_direct(e->ptr);
    int32_t state = whole(b, row[STATE]);
    return state < 0 && !(e->class->spider && state == LYING && real(b, entry[HP]->addr) > 0);
}

static void look(live_ent *e, nx_game_ent killer)
{
    if (!e->life || e->ptr == muted)
        return;
    const uint8_t *b = engine_direct(e->ptr);
    if (e->player) {
        if (b[entry[PLAYER_DEAD]->addr])
            died(e, killer);
        else
            e->life = 1;
        return;
    }
    if (e->life == 2) {
        if (whole(b, row[STATE]) >= 0 && real(b, entry[HP]->addr) > 0 && !b[entry[DEAD]->addr])
            e->life = 1;
    } else if (!e->held && down(e))
        died(e, killer);
}

static void look_all(void)
{
    if (!want_damage && !want_death)
        return;
    for (size_t i = 0; i < BUCKETS; ++i)
        for (live_ent *e = entities[i]; e; e = e->next)
            if (e->life)
                look(e, (nx_game_ent){0});
}

static running_hit *hit_on(uint32_t ptr)
{
    for (running_hit *h = running; h; h = h->prev)
        if (h->ptr == ptr)
            return h;
    return NULL;
}

static void killed(live_ent *e)
{
    running_hit *hit = hit_on(e->ptr);
    if (!engine_direct(e->ptr)[entry[DEAD]->addr])
        died(e, hit ? hit->attacker : (nx_game_ent){0});
}

static nx_game_ent attacker_id(uint32_t id)
{
    live_ent *e = id && id <= INT32_MAX ? from_id(id) : NULL;
    return e ? e->handle : (nx_game_ent){0};
}

static const char *hit_kind(const nx_addr_site *site, const engine_hit *h, uint32_t source, nx_game_ent *who)
{
    const char *kind = site ? site->kind : "other";
    int shot = !strcmp(kind, "shot_or_kick");
    live_ent *e = NULL;
    *who = !strcmp(kind, "head") ? head_attacker : attacker_id(source);
    if (site && site->reg[0] && h)
        e = from_ptr(!strcmp(site->reg, "ebp") ? h->ebp : !strcmp(site->reg, "esi") ? h->esi :
                     !strcmp(site->reg, "edi") ? h->edi : h->ebx);
    if (shot) {
        const char *name = e ? runtime_class(e, entity_class(e)) : NULL;
        int32_t code;
        return name && !strcmp(name, "xKickBull") && read_field(e->ptr, ENT_KIND, &code, 4) &&
               code == 15000 ? "kick" : "shot";
    }
    if (e)
        *who = e->handle;
    return kind;
}

static int damage_event(nx_game_ent target, nx_game_ent attacker, const char *kind, float *amount)
{
    if (want_damage && kind && isfinite(*amount)) {
        double changed = *amount;
        nx_luau_event ev = {.kind = NX_EV_DAMAGE, .ent = target, .ent2 = attacker, .str = kind,
                            .num = changed, .by = doing ? doing->by : 0, .depth = doing ? doing->depth : 0};
        if (emit(&ev, &changed, 1))
            return 0;
        if (changed != *amount && changed >= 0 && changed <= 1000000)
            *amount = (float)changed;
    }
    return 1;
}

static int begin_hit(running_hit *hit, live_ent *e, nx_game_ent attacker, const char *kind, float *amount)
{
    observation call = {.ptr = e->ptr, .prev = observing};
    *hit = (running_hit){e->ptr, e->handle, attacker, running, engine_direct(e->ptr)[entry[DEAD]->addr]};
    observing = &call;
    int allow = damage_event(hit->target, attacker, kind, amount);
    observing = call.prev;
    if (!allow || !call.ptr)
        return 0;
    running = hit;
    return 1;
}

static void end_hit(running_hit *hit)
{
    if (running != hit)
        return;
    running = hit->prev;
    if (!hit->ptr || hit_on(hit->ptr))
        return;
    live_ent *e = *record(hit->target.index);
    if (!e || e->handle.gen != hit->target.gen || e->life != 1)
        return;
    look(e, hit->attacker);
    const uint8_t *b = engine_direct(e->ptr);
    if (!e->player && e->class->fish && !e->held && !hit->removed &&
        b[entry[DEAD]->addr] && real(b, entry[HP]->addr) <= 0)
        died(e, hit->attacker);
}

static const char *requested_kind(void)
{
    requested = 0;
    return doing->what == NX_GAME_HURT ? "script" : NULL;
}

int nx_engine_damage(nx_game_ent ent, uint32_t who, uint32_t caller, float *amount)
{
    if (!handles_ready() || (!want_damage && !requested))
        return 1;
    live_ent *e = resolve(ent.index);
    if (!e || e->handle.gen != ent.gen)
        return 1;
    nx_game_ent source;
    if (requested == e->ptr)
        return damage_event(ent, attacker_id(who), requested_kind(), amount) ? NX_HURT_ASKED : 0;
    const char *kind = hit_kind(nx_addr_site_at(addresses, caller), NULL, who, &source);
    return damage_event(ent, source, kind, amount);
}

static void forward_unknown(uint32_t ptr, uint32_t table, int apply, const uint32_t args[3])
{
    uint32_t fn;
    for (size_t i = 0; i < BUCKETS; ++i)
        if (armed[i].locator && armed[i].table == table) {
            engine_method(apply ? armed[i].apply : armed[i].hurt, ptr, args);
            return;
        }
    if (read_field(table, apply ? VT_APPLY : VT_HURT, &fn, 4) && fn != ENGINE_HURT &&
        fn != ENGINE_APPLY && engine_executable(fn))
        engine_method(fn, ptr, args);
}

static void handle_hit(engine_hit *h, int apply)
{
    uint32_t ptr = h->ecx, table = (uint32_t)whole(engine_direct(ptr), type_offset);
    uint32_t args[3] = {0};
    hit_slots *slots = slots_for(table);
    memcpy(args, &h->amount, apply ? 4 : 12);
    if (!slots || !slots->locator) {
        forward_unknown(ptr, table, apply, args);
        return;
    }
    uint32_t fn = apply ? slots->apply : slots->hurt;
    if (!handles_ready() || !(want_damage || want_death) || ptr == muted || adding(ptr))
        goto original;
    const nx_addr_site *site = nx_addr_site_at(addresses, h->ret);
    const char *kind = NULL;
    if (apply) {
        if (site && !strcmp(site->kind, "apply_crush"))
            kind = "crush";
        else if (site && !strcmp(site->kind, "apply_drowning"))
            kind = "drowning";
        else
            goto original;
    }
    live_ent *e = known_at(ptr);
    if (!e)
        goto original;
    nx_game_ent who = {0};
    running_hit hit;
    look(e, who);
    if (!apply) {
        if (requested == ptr) {
            kind = requested_kind();
            who = attacker_id(h->source);
        } else
            kind = hit_kind(site, h, h->source, &who);
    }
    float amount = h->amount;
    if (!begin_hit(&hit, e, who, kind, &amount))
        return;
    if (isfinite(h->amount) && amount != h->amount)
        memcpy(args, &amount, 4);
    engine_method(fn, ptr, args);
    end_hit(&hit);
    return;
original:
    engine_method(fn, ptr, args);
}

void nx_engine_hurt_entry(engine_hit *hit) { handle_hit(hit, 0); }
void nx_engine_apply_entry(engine_hit *hit) { handle_hit(hit, 1); }

static live_ent *current(nx_game_ent handle)
{
    live_ent *e = handle.gen ? resolve(handle.index) : NULL;
    return e && e->handle.gen == handle.gen ? e : NULL;
}

static int ent_order(void *ctx, const nx_game_order *o)
{
    float hp;
    live_ent *e;
    if (!active_map(ctx) || ending || !o || o->what < NX_GAME_HURT || o->what > NX_GAME_PUSH ||
        nqueued == sizeof pending->orders / sizeof *pending->orders ||
        !(e = current(o->ent)) || fallen(e) || !read_field(e->ptr, HP, &hp, 4) || !(hp > 0) || !isfinite(hp))
        return 0;
    if (o->what == NX_GAME_HURT && !(o->value[0] > 0 && o->value[0] <= 1000000))
        return 0;
    if (o->what == NX_GAME_PUSH)
        for (int i = 0; i < 3; ++i)
            if (!isfinite(o->value[i]))
                return 0;
    pending->orders[pending->norders++] = *o;
    ++nqueued;
    return 1;
}

static void order_hit(live_ent *e, float amount, uint32_t source)
{
    uint32_t args[3] = {0, source, UINT32_MAX};
    if (!isfinite(amount))
        return;
    memcpy(args, &amount, 4);
    requested = e->ptr;
    method(e->ptr, VT_HURT, args);
    requested = 0;
}

static void order_kill(live_ent *e, nx_game_ent target, float hp, nx_game_ent killer)
{
    float armour, gib;
    uint32_t source = killer.gen ? killer.index : UINT32_MAX;
    if (is_me(target.index)) {
        method(e->ptr, VT_KILL, (const uint32_t[3]){0});
        e = current(target);
        if (e)
            look(e, killer);
        return;
    }
    if (!read_field(e->ptr, ARMOUR_FIELD, &armour, 4) || !isfinite(armour) || armour < 0)
        armour = 0;
    if (!monster(e)) {
        order_hit(e, fmaxf(hp + armour, 101), source);
        return;
    }
    look(e, (nx_game_ent){0});
    if (e->life == 2 || !read_at(e->ptr, row[GIB_HP], &gib, 4))
        return;
    float burst = fmaxf(hp, hp - gib) + armour;
    order_hit(e, e->class->burst ? burst : hp + armour, source);
    for (int scale = 1; scale <= 256; scale *= 4) {
        e = current(target);
        if (!e || e->life == 2 || down(e))
            break;
        order_hit(e, burst * (float)scale, source);
    }
}

static void perform(const nx_game_order *o)
{
    live_ent *e = current(o->ent);
    nx_game_ent source = current(o->source) ? o->source : (nx_game_ent){0};
    float hp;
    if (!e || fallen(e))
        return;
    if (o->what == NX_GAME_HURT)
        order_hit(e, o->value[0], source.gen ? source.index : UINT32_MAX);
    else if (o->what == NX_GAME_KILL) {
        if (read_field(e->ptr, HP, &hp, 4) && hp > 0 && isfinite(hp))
            order_kill(e, o->ent, hp, source);
    } else {
        float speed[3];
        uint32_t args[3];
        for (int i = 0; i < 3; ++i)
            speed[i] = o->value[i] / 60;
        memcpy(args, speed, sizeof args);
        method(e->ptr, VT_PUSH, args);
    }
}

static void deliver_batch(int last, int finish)
{
    if (!active_map(NULL) || delivering)
        return;
    delivering = 1;
    ending = last;
    if (last || finish)
        look_all();
    event_batch *now = pending;
    pending = now == batches ? batches + 1 : batches;
    if (finish && now->norders) {
        memcpy(pending->orders, now->orders, now->norders * sizeof *now->orders);
        pending->norders = now->norders;
        now->norders = 0;
    }
    for (unsigned i = 0, w = 0; i <= now->ndeaths; ++i) {
        while (w < now->nweapons && now->weapons[w].after == i)
            emit(&now->weapons[w++].event, NULL, last || finish);
        if (i == now->ndeaths)
            break;
        telling = &now->deaths[i];
        nx_luau_event ev = {.kind = NX_EV_DEATH, .ent = telling->victim.handle,
                            .ent2 = telling->killer.handle, .by = telling->by, .depth = telling->depth};
        emit(&ev, NULL, last);
        telling = NULL;
    }
    if (last)
        pending->norders = nqueued = 0;
    else
        for (unsigned i = 0; i < now->norders; ++i) {
            --nqueued;
            doing = &now->orders[i];
            perform(doing);
            doing = NULL;
        }
    now->ndeaths = now->norders = now->overflow = 0;
    now->nweapons = now->weapon_overflow = 0;
    delivering = 0;
}

void nx_engine_tell(int last) { deliver_batch(last, 0); }

static void flush_events(void *ctx)
{
    (void)ctx;
    deliver_batch(0, 1);
}

static void reset_hits(void)
{
    for (int i = 0; i < 2; ++i) {
        batches[i].ndeaths = batches[i].norders = batches[i].overflow = 0;
        batches[i].nweapons = batches[i].weapon_overflow = 0;
    }
    dispatching = NULL;
    holder = (nx_game_ent){0};
    for (running_hit *h = running; h; h = h->prev)
        h->ptr = 0;
    running = NULL;
    telling = NULL;
    doing = NULL;
    requested = muted = nqueued = 0;
    head_attacker = (nx_game_ent){0};
    seeded = 0;
}

static void placement_name(uint32_t caller, uint32_t placement, char out[KIND_MAX + 1])
{
    uint32_t length, heap, offset, displacement;
    uint8_t instruction[5];
    const void *str;
    if (!entry[BEAST_PLACE] || !entry[PLACEMENT_TYPE] || entry[PLACEMENT_TYPE]->type_len != 16 ||
        !entry[SPAWNED] || caller < entry[BEAST_PLACE]->addr || !placement)
        return;
    offset = caller - entry[BEAST_PLACE]->addr;
    if (offset != 0x35c && offset != 0xf49 && offset != 0x1072)
        return;
    if (!read_at(caller - 5, 0, instruction, sizeof instruction) || instruction[0] != 0xe8)
        return;
    memcpy(&displacement, instruction + 1, 4);
    if (caller + displacement != entry[SPAWNED]->addr)
        return;
    str = field(placement, PLACEMENT_TYPE, NX_GSTR_SIZE, 0);
    if (!str || nx_gstr_view(str, &length, &heap) < 0 || !length || length > KIND_MAX ||
        (heap && !span(heap, 0, length + 1, 0)) ||
        nx_gstr_read(str, out, KIND_MAX + 1) != (long)length || strlen(out) != length)
        out[0] = 0;
}

enum { ADDED_SINKS = 4 };
static nx_added added[ADDED_SINKS];

int nx_engine_watch_added(nx_added sink_fn)
{
    for (int i = 0; i < ADDED_SINKS; ++i)
        if (!added[i] || added[i] == sink_fn) {
            added[i] = sink_fn;
            return 1;
        }
    return 0;
}

static int refused(uint32_t ptr)
{
    live_ent probe = {0};
    const char *kind = NULL;
    int no = 0;
    probe.ptr = ptr;
    if (added[0])
        kind = runtime_class(&probe, entity_class(&probe));
    for (int i = 0; kind && i < ADDED_SINKS && added[i]; ++i)
        no |= added[i](ptr, kind);
    return no;
}

void nx_gamedata_spawned(uint32_t ptr, uint32_t caller, uint32_t placement)
{
    observation call = {0};
    observation *request;
    nx_luau_event ev = {0};
    live_ent *e;
    uint32_t old_id;
    char source[KIND_MAX + 1] = "";
    if (!nx_main_thread()) {
        ((spawn_fn)orig_spawn)(ptr);
        return;
    }
    int publish = handles_ready();
    int track = want_damage || want_death;
    if (track)
        arm(&(live_ent){.ptr = ptr});
    int bind = beast_override != NULL;
#ifdef NX_MAP_PLACEMENTS
    bind |= dispatch != NULL;
#endif
    int fresh = (publish || (bind && tracking_ready())) && entry[SPAWNED] &&
                read_field(ptr, ID, &old_id, 4) && old_id == UINT32_MAX;
    if (!fresh && !track) {
        ((spawn_fn)orig_spawn)(ptr);
        return;
    }
    request = observing && observing->ptr == ptr && observing->kind ? observing : NULL;
#ifdef NX_MAP_PLACEMENTS
    coop_row *direct = fresh && dispatch && observing == dispatch->parent ? dispatch->place : NULL;
    if (direct) {
        if (direct->roots == UINT16_MAX)
            placements.failed = 1;
        else
            ++direct->roots;
        text_of(dispatch->address, PLACEMENT_TYPE, source);
        live_ent probe = {.ptr = ptr};
        const char *name = runtime_class(&probe, entity_class(&probe));
        if (name)
            strcpy(direct->name, name);
    } else
#endif
    if (fresh && beast_override)
        placement_name(caller, placement, source);
    call.ptr = ptr;
    call.adding = 1;
    call.prev = observing;
    observing = &call;
#ifdef NX_MAP_PLACEMENTS
    coop_prop_launch();
#endif
    int no = fresh && publish && (refused(ptr) | beast_adding(ptr));
#ifdef NX_MAP_PLACEMENTS
    uint16_t shot = coop_prop_launch();
    uint16_t former = shot ? coop_prop_source(shot) : 0;
#endif
    int mode = dispatching && fresh && !no && publish ? launched_here(ptr, caller) : 0;
    ((spawn_fn)orig_spawn)(ptr);
#ifdef NX_MAP_PLACEMENTS
    if (shot)
        coop_prop_source(former);
#endif
    observing = call.prev;
    uint8_t *dead = no && call.ptr ? field(ptr, DEAD, 1, 1) : NULL;
    if (dead)
        *dead = 1;
    if (!fresh) {
        if (publish && call.ptr && (e = from_ptr(ptr)))
            seed(e);
        return;
    }
    if (no || !call.ptr || !(e = from_ptr(ptr)))
        return;
#ifdef NX_MAP_PLACEMENTS
    if (shot)
        prop_track_shot(e, shot);
    if (remote_copy(e->ptr))
        coop_charge_bound(e->ptr, e->handle);
    if (direct) {
        direct->ent = e->handle;
        memcpy(direct->start, e->start, sizeof e->start);
    }
#endif
    if (mode && dispatching) {
        if (!dispatching->shot)
            dispatching->shot = weapon_event(NX_EV_SHOT, dispatching->me, dispatching->hand);
        if (dispatching->shot) {
            dispatching->shot->str2 = mode == 2 ? "alt" : "primary";
            ++dispatching->shot->num;
        }
    }
    if (request) {
        remember_kind(e, request->kind);
        request->handle = e->handle;
    }
    if (beast_override) {
        const char *name = runtime_class(e, entity_class(e));
        if (name)
            beast_override(name,
                           source[0] ? source
                           : request ? request->kind
                                     : NULL,
                           field(ptr, HP, 4, 1), field(ptr, HP_MAX, 4, 1),
                           field(ptr, BASE_DAMAGE, 4, 1));
    }
    if (!publish)
        return;
    if (nx_light_added)
        nx_light_added(e->handle,runtime_class(e,entity_class(e)));
    if (want_damage || want_death)
        seed(e);
    if (!request || !own_call)
        beast_added(e);
    ev.kind = NX_EV_SPAWN;
    ev.ent = e->handle;
    emit(&ev, NULL, request == NULL);
}

#ifdef _WIN32
__attribute__((naked)) static void spawned(uint32_t ptr __attribute__((unused)))
{
    __asm__("pushl %esi\n\t"
            "pushl 4(%esp)\n\t"
            "pushl 12(%esp)\n\t"
            "call _nx_gamedata_spawned\n\t"
            "addl $12, %esp\n\t"
            "ret");
}
#else
static void spawned(uint32_t ptr) { nx_gamedata_spawned(ptr, 0, 0); }
#endif

static void freed(nx_regs *r)
{
    uint32_t id, ptr;
    live_ent **slot;
    if (!nx_main_thread() || !entry[FREED] || !entry[ID] || r->eax <= entry[ID]->addr)
        return;
    ptr = r->eax - entry[ID]->addr;
    for (running_hit *h = running; h; h = h->prev)
        if (h->ptr == ptr)
            h->ptr = 0;
    for (observation *o = observing; o; o = o->prev)
        if (o->ptr == ptr)
            o->ptr = 0;
    if (read_field(ptr, ID, &id, 4) && id && id <= INT32_MAX) {
        slot = record(id);
        if (*slot && (*slot)->ptr == ptr)
            forget(slot);
        return;
    }
    for (size_t i = 0; i < BUCKETS; ++i)
        for (slot = &entities[i]; *slot;) {
            if ((*slot)->ptr == ptr)
                forget(slot);
            else
                slot = &(*slot)->next;
        }
}

#ifdef _WIN32
#define ENGINE_ITEM __attribute__((regparm(1)))
#else
#define ENGINE_ITEM
#endif

typedef void (ENGINE_ITEM *pickup_fn)(uint32_t);

static int accepted(uint32_t ptr, size_t hint)
{
    observation call = {.ptr = ptr, .prev = observing};
    uint8_t dead;
    observing = &call;
    ((pickup_fn)orig_pickup)(ptr);
    observing = call.prev;
    return call.ptr && locate(ptr, &hint) && read_field(ptr, DEAD, &dead, 1) && dead;
}

int nx_engine_take(nx_game_ent ent)
{
    live_ent *item = resolve(ent.index);
    return item && item->handle.gen == ent.gen && orig_pickup && accepted(item->ptr, item->slot_hint);
}

static void ENGINE_ITEM pickup(uint32_t ptr)
{
    nx_luau_event ev = {.kind = NX_EV_PICKUP};
    live_ent *item;
    double allow = 1;
    if (!handles_ready() || !entry[PICKUP] || !sink || !player_get(NULL, &ev.ent) ||
        !(item = from_ptr(ptr))) {
        ((pickup_fn)orig_pickup)(ptr);
        return;
    }
    ev.ent2 = item->handle;
    if (emit(&ev, &allow, 1) || allow <= 0 || generation(NULL, ev.ent.index) != ev.ent.gen ||
        generation(NULL, ev.ent2.index) != ev.ent2.gen)
        return;
    item = *record(ev.ent2.index);
    char kind[KIND_MAX + 1];
    const char *name = item ? map_name_of(item) : NULL;
    if (!name || !read_position(item, ev.pos)) {
        ((pickup_fn)orig_pickup)(ptr);
        return;
    }
    strcpy(kind, name);
    if (accepted(ptr, item->slot_hint) && generation(NULL, ev.ent.index) == ev.ent.gen) {
        ev.kind = NX_EV_PICKUP_TAKEN;
        ev.str = kind;
        ev.ent2 = (nx_game_ent){0};
        emit(&ev, NULL, 1);
    }
}

enum { CONTACT_LIMIT = 4096 };
typedef struct contact {
    uint32_t zone_gen, actor_gen;
    int seen;
    struct contact *next;
} contact;
static contact *contacts[BUCKETS];
static unsigned ncontacts;

static void sweep_contacts(int reset)
{
    for (size_t i = 0; i < BUCKETS; ++i) {
        contact **p = &contacts[i];
        while (*p) {
            contact *c = *p;
            if (reset || !c->seen) {
                *p = c->next;
                free(c);
                --ncontacts;
            } else {
                c->seen = 0;
                p = &c->next;
            }
        }
    }
}

static void advance_contacts(void) { if (ncontacts) sweep_contacts(0); }
static void reset_contacts(void) { if (ncontacts) sweep_contacts(1); }

static int first_contact(const nx_luau_event *ev)
{
    uint32_t z = ev->ent.gen, a = ev->ent2.gen;
    contact **bucket = &contacts[(z * 31u + a) % BUCKETS];
    contact *c;
    for (c = *bucket; c; c = c->next) {
        if (c->zone_gen == z && c->actor_gen == a) {
            c->seen = 1;
            return 0;
        }
    }
    if (ncontacts == CONTACT_LIMIT || !(c = malloc(sizeof *c)))
        return 0;
    c->zone_gen = z;
    c->actor_gen = a;
    c->seen = 1;
    c->next = *bucket;
    *bucket = c;
    ++ncontacts;
    return 1;
}

static void zone_enter(uint32_t ptr, uint32_t id, int multi)
{
    nx_luau_event ev = {0};
    live_ent *z, *a;
    if (handles_ready() && sink && (z = from_ptr(ptr))) {
        ev.kind = NX_EV_ZONE_ENTER;
        ev.ent = z->handle;
        a = from_id(id);
        if (a)
            ev.ent2 = a->handle;
        if (a && (!multi || first_contact(&ev))) {
            emit(&ev, NULL, 1);
            if (generation(NULL, ev.ent.index) != ev.ent.gen ||
                generation(NULL, id) != ev.ent2.gen)
                return;
        }
    }
    ((zone_fn)(multi ? orig_multi : orig_zone))(ptr, id);
}

static void ENGINE_THISCALL zone(uint32_t ptr, uint32_t id) { zone_enter(ptr, id, 0); }
static void ENGINE_THISCALL multi_zone(uint32_t ptr, uint32_t id) { zone_enter(ptr, id, 1); }

static void ENGINE_THISCALL secret(uint32_t ptr, uint32_t id)
{
    uint8_t dead;
    int32_t before, after;
    size_t hint = SIZE_MAX;
    nx_luau_event ev = {0};
    observation call = {0};
    if (!handles_ready() || !sink || !locate(ptr, &hint) || !read_field(ptr, DEAD, &dead, 1) ||
        dead || !data(COUNT, &before, 4)) {
        ((zone_fn)orig_secret)(ptr, id);
        return;
    }
    call.ptr = ptr;
    call.prev = observing;
    observing = &call;
    ((zone_fn)orig_secret)(ptr, id);
    observing = call.prev;
    if (call.ptr && locate(ptr, &hint) && read_field(ptr, DEAD, &dead, 1) && dead &&
        data(COUNT, &after, 4) && after > before) {
        ev.kind = NX_EV_SECRET_FOUND;
        ev.num = after;
        emit(&ev, NULL, 1);
    }
}

const nx_hook_bind nx_engine_binds[] = {
#ifdef NX_MAP_PLACEMENTS
    {"map.place", NX_CONV_CDECL, NULL, (nx_fn)prop_place, &original_place},
    {"map.drop", NX_CONV_CDECL, NULL, (nx_fn)prop_loot, &original_drop},
#endif
    {"weapon.dispatch", NX_CONV_STDCALL, NULL, dispatch_weapon, &orig_dispatch},
    {"weapon.transfer", NX_CONV_STDCALL, NULL, (nx_fn)transfer, &orig_transfer},
    {"ent.spawned", NX_CONV_CDECL, NULL, (nx_fn)spawned, &orig_spawn},
    {"ent.freed", NX_CONV_NOTIFY, NULL, (nx_fn)freed, &orig_free},
    {"item.pickup", NX_CONV_CUSTOM, "eax=item", (nx_fn)pickup, &orig_pickup},
    {"zone.enter", NX_CONV_THISCALL, NULL, (nx_fn)zone, &orig_zone},
    {"zone.enter_multi", NX_CONV_THISCALL, NULL, (nx_fn)multi_zone, &orig_multi},
    {"secret.found", NX_CONV_THISCALL, NULL, (nx_fn)secret, &orig_secret},
    {"beast.hurt", NX_CONV_THISCALL, NULL, (nx_fn)beast_hurt, &orig_hurt},
    {"beast.hurt_fish", NX_CONV_THISCALL, NULL, (nx_fn)fish_hurt, &orig_fish},
    {"beast.hurt_bone", NX_CONV_THISCALL, NULL, (nx_fn)bone_hurt, &orig_bone},
    {"beast.kill", NX_CONV_THISCALL, NULL, (nx_fn)beast_kill, &orig_beast_kill},
    {"sound.play_at", NX_CONV_CDECL, NULL, (nx_fn)sound_at, &orig_sound}
};

const size_t nx_engine_nbinds = sizeof nx_engine_binds / sizeof nx_engine_binds[0];
