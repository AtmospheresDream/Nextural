enum {
    PAGE_VERTICES = 32768,
    PAGE_INDICES = 65536,
    PAGE_SLOTS = 4096,
    PAGE_ARRAY = 0x8892,
    PAGE_ELEMENTS = 0x8893,
    PAGE_ARRAY_ID = 0x8894,
    PAGE_ELEMENTS_ID = 0x8895,
    PAGE_STATIC = 0x88e4
};

typedef struct {
    const unsigned char *vertices;
    const unsigned *indices;
    unsigned nv, ni, reserved[9], ebo, vbo;
} world_mesh;

typedef struct {
    unsigned first, count, at, frame;
} world_range;

static struct {
    unsigned active, nv, ni, frame, rolled, discard;
    unsigned scratch[PAGE_INDICES];
    world_range slots[PAGE_SLOTS];
} pages;

static void pages_clear(void)
{
    pages.nv = pages.ni = pages.discard = 0;
    memset(pages.slots, 0, sizeof pages.slots);
}

static void pages_tick(void)
{
    if (pages.active && ++pages.frame % 120 == 0) {
        unsigned old = 0;
        for (unsigned i = 0; i < PAGE_SLOTS; ++i)
            if (pages.frame - pages.slots[i].frame >= 120)
                old += pages.slots[i].count;
        if (old > 0)
            pages.discard = 1;
    }
}

static void pages_full(const world_mesh *mesh)
{
    pages.active = 0;
    page_data(PAGE_ELEMENTS, mesh->ni * 4, mesh->indices, PAGE_STATIC);
    page_data(PAGE_ARRAY, mesh->nv * 32, mesh->vertices, PAGE_STATIC);
}

static int pages_begin(const world_mesh *mesh, GLenum target, unsigned bytes, const void *data)
{
    if (target == PAGE_ELEMENTS && data && data == mesh->indices) {
        pages.active = 0;
        if (!mesh->vertices || mesh->ni <= PAGE_INDICES || mesh->ni > 3 * 393216 || mesh->nv <= PAGE_VERTICES ||
            mesh->nv > 786432 || bytes != mesh->ni * 4 || !mesh->ebo)
            return 0;
        pages_clear();
        pages.frame = 1;
        pages.rolled = 0;
        page_data(PAGE_ELEMENTS, PAGE_INDICES * 4, NULL, PAGE_STATIC);
        if (page_error())
            return 0;
        pages.active = 1;
        return 1;
    }
    if (pages.active == 1 && target == PAGE_ARRAY && data == mesh->vertices) {
        page_data(PAGE_ARRAY, PAGE_VERTICES * 32, NULL, PAGE_STATIC);
        if (page_error() || bytes != mesh->nv * 32 || !mesh->vbo)
            pages_full(mesh);
        else
            pages.active = 2;
        return 1;
    }
    return 0;
}

static const void *pages_draw(const world_mesh *mesh, GLenum mode, GLsizei n, GLenum type, const void *p)
{
    if (pages.active != 2 || !mesh->ebo || !mesh->vbo || n <= 0)
        return p;
    GLint id = 0;
    page_get(PAGE_ELEMENTS_ID, &id);
    if ((unsigned)id != mesh->ebo)
        return p;
    page_get(PAGE_ARRAY_ID, &id);
    if ((unsigned)id != mesh->vbo)
        return p;
    unsigned count = (unsigned)n, off = (unsigned)(uintptr_t)p;
    unsigned first = off / 4;
    if (mode != GL_TRIANGLES || type != GL_UNSIGNED_INT || off % 12 || first > mesh->ni || count > mesh->ni - first ||
        count > PAGE_INDICES) {
        pages_full(mesh);
        return p;
    }
    unsigned key = ((first / 3) * 2654435761u) >> 20;
    world_range *slot = &pages.slots[key];
    for (unsigned probe = 0; probe < 16 && slot->count && (slot->first != first || slot->count != count); ++probe) {
        key = (key + 1) % PAGE_SLOTS;
        slot = &pages.slots[key];
    }
    if (!pages.discard && slot->first == first && slot->count == count) {
        slot->frame = pages.frame;
        return (const void *)(uintptr_t)(slot->at * 4);
    }
    const unsigned *ids = mesh->indices + first;
    unsigned lo = mesh->nv, hi = 0;
    for (unsigned i = 0; i < count; ++i) {
        if (ids[i] < lo)
            lo = ids[i];
        if (ids[i] > hi)
            hi = ids[i];
    }
    if (hi >= mesh->nv || hi - lo >= PAGE_VERTICES) {
        pages_full(mesh);
        return p;
    }
    unsigned nv = hi - lo + 1;
    if (pages.discard || pages.ni + count > PAGE_INDICES || pages.nv + nv > PAGE_VERTICES) {
        if (pages.rolled && pages.frame - pages.rolled < 16) {
            pages_full(mesh);
            return p;
        }
        pages.rolled = pages.frame;
        pages_clear();
        page_data(PAGE_ELEMENTS, PAGE_INDICES * 4, NULL, PAGE_STATIC);
        page_data(PAGE_ARRAY, PAGE_VERTICES * 32, NULL, PAGE_STATIC);
    }
    for (unsigned i = 0; i < count; ++i)
        pages.scratch[i] = ids[i] - lo + pages.nv;
    page_sub(PAGE_ELEMENTS, pages.ni * 4, count * 4, pages.scratch);
    page_sub(PAGE_ARRAY, pages.nv * 32, nv * 32, mesh->vertices + lo * 32);
    if (page_error()) {
        pages_full(mesh);
        return p;
    }
    slot->first = first;
    slot->count = count;
    slot->at = pages.ni;
    slot->frame = pages.frame;
    pages.ni += count;
    pages.nv += nv;
    return (const void *)(uintptr_t)(slot->at * 4);
}
