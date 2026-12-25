typedef void (*spawn_fn)(uint32_t);
typedef void (ENGINE_THISCALL *zone_fn)(uint32_t, uint32_t);

static void emit(const nx_luau_event *ev, double *result, unsigned guard)
{
    if (sink) {
        unsafe_dispatch += guard;
        sink(sink_user, ev, result);
        unsafe_dispatch -= guard;
    }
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
    if ((!publish && !(beast_override && tracking_ready())) || !entry[SPAWNED] ||
        !read_field(ptr, ID, &old_id, 4) || old_id != UINT32_MAX) {
        ((spawn_fn)orig_spawn)(ptr);
        return;
    }
    request = observing && observing->ptr == ptr && observing->kind ? observing : NULL;
    if (beast_override)
        placement_name(caller, placement, source);
    call.ptr = ptr;
    call.prev = observing;
    observing = &call;
    int no = publish && (refused(ptr) | beast_adding(ptr));
    ((spawn_fn)orig_spawn)(ptr);
    observing = call.prev;
    uint8_t *dead = no && call.ptr ? field(ptr, DEAD, 1, 1) : NULL;
    if (dead)
        *dead = 1;
    if (no || !call.ptr || !(e = from_ptr(ptr)))
        return;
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

static void pickup(nx_regs *r)
{
    nx_luau_event ev = {0};
    live_ent *item;
    double allow = 1;
    if (!handles_ready() || !entry[PICKUP] || !sink || !player_get(NULL, &ev.ent) ||
        !(item = from_ptr(r->eax)))
        return;
    ev.kind = NX_EV_PICKUP;
    ev.ent2 = item->handle;
    emit(&ev, &allow, 1);
    if (allow <= 0 || generation(NULL, ev.ent.index) != ev.ent.gen ||
        generation(NULL, ev.ent2.index) != ev.ent2.gen)
        r->eax = 0;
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
    {"ent.spawned", NX_CONV_CDECL, NULL, (nx_fn)spawned, &orig_spawn},
    {"ent.freed", NX_CONV_NOTIFY, NULL, (nx_fn)freed, &orig_free},
    {"item.pickup", NX_CONV_NOTIFY, NULL, (nx_fn)pickup, NULL},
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
