#include "mod_coop_rows.h"

typedef struct {
    observation *parent;
    coop_row *place;
    uint32_t address;
} placing;

static placing *dispatch;
static nx_fn original_place;

static uint16_t row_number(nx_game_ent ent)
{
    if (!ent.index || !ent.gen)
        return COOP_NONE;
    live_ent *e = *record(ent.index);
    if (e && e->handle.gen == ent.gen && e->placement < placements.count)
        return e->placement;
    return COOP_NONE;
}

static int bind_row(unsigned index, live_ent *e)
{
    coop_row *p = &placements.at[index];
    const char *name = runtime_class(e, entity_class(e));
    if (!name || e->placement != COOP_NONE || (p->name[0] && strcmp(name, p->name)))
        return 0;
    if (!p->name[0])
        strcpy(p->name, name);
    p->ent = e->handle;
    e->placement = (uint16_t)index;
    p->kind = (uint8_t)prop_type(e->ptr);
    return 1;
}

static int restore_rows(void)
{
    unsigned i = 0;
    for (; i < placements.count; ++i) {
        coop_row *p = &placements.at[i];
        if (!p->ent.index)
            continue;
        live_ent *e = from_id(p->ent.index);
        if (!e || !bind_row(i, e))
            break;
    }
    if (i == placements.count)
        return 1;
    while (i) {
        coop_row *p = &placements.at[--i];
        if (!p->ent.gen)
            continue;
        live_ent *e = *record(p->ent.index);
        if (e && e->handle.gen == p->ent.gen)
            e->placement = COOP_NONE;
    }
    return 0;
}

static int finish_rows(void)
{
    int32_t n;
    uint32_t base = nx_addr_of("placement.base");
    if (!base || !placements.count || !read_at(nx_addr_of("placement.count"), 0, &n, 4) || n != placements.count)
        return 0;
    for (unsigned i = 0; i < placements.count; ++i) {
        coop_row *r = &placements.at[i];
        if (!r->seen) {
            uint32_t ptr = base + i * 356;
            if (!span(ptr, 0, 356, 0) || !read_at(ptr, 0x12c, &r->skill, 4))
                return 0;
            text_of(ptr, PLACEMENT_TYPE, r->original);
            r->seen = 2;
        } else if (r->ent.gen) {
            nx_actor a;
            if (!coop_actor_at(i, &a))
                r->removed = 1;
        }
    }
    return 1;
}

static void reset_rows(void)
{
    memset(&placements, 0, sizeof placements);
    dispatch = NULL;
    placements.find = row_number;
    placements.arm = remote_arm;
    placements.finish = finish_rows;
    placements.restore = restore_rows;
    coop_props = (coop_scenery){prop_bind, prop_read, prop_apply, prop_drop, prop_bounds, prop_say, prop_pass};
}

static uint32_t prop_place(uint32_t ptr)
{
    typedef uint32_t (*place_fn)(uint32_t);
    int32_t index, count;
    if (!nx_main_thread() || build_id != 17658549 || !tracking_ready() || !entry[MAP_TIME])
        return ((place_fn)original_place)(ptr);
    uint32_t base = nx_addr_of("placement.base"), call = nx_addr_of("placement.call");
    if (!base || !call || !entry[PLACEMENT_TYPE] || (uintptr_t)__builtin_return_address(0) != call + 5 ||
        !read_at(nx_addr_of("placement.count"), 0, &count, 4) || count < 1 || count > COOP_ROWS ||
        (placements.count && placements.count != count) || !read_at(ptr, 0x128, &index, 4) ||
        index < 0 || index >= count || ptr != base + (uint32_t)index * 356 ||
        !span(ptr, 0, 356, 0) || placements.at[index].seen) {
        placements.failed = 1;
        return ((place_fn)original_place)(ptr);
    }
    placements.count = (uint16_t)count;
    coop_row *p = &placements.at[index];
    p->seen = 1;
    text_of(ptr, PLACEMENT_TYPE, p->original);
    if (!read_at(ptr, 0x12c, &p->skill, 4))
        placements.failed = 1;
    placing here = {observing, p, ptr}, *parent = dispatch;
    dispatch = &here;
    uint32_t result = ((place_fn)original_place)(ptr);
    dispatch = parent;
    text_of(ptr, PLACEMENT_TYPE, p->resolved);
    if (p->roots == 1 && p->ent.gen) {
        live_ent *e = *record(p->ent.index);
        if (!e || e->handle.gen != p->ent.gen)
            p->removed = 1;
        else if (!bind_row((unsigned)index, e))
            placements.failed = 1;
    } else {
        p->removed = p->roots == 1;
        p->ent = (nx_game_ent){0};
    }
    return result;
}
