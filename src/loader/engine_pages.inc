typedef void(APIENTRY *page_allocate)(GLenum, int, const void *, GLenum);
typedef void(APIENTRY *page_write)(GLenum, int, int, const void *);
typedef void(APIENTRY *page_bind_buffer)(GLenum, GLuint);

static page_allocate page_data;
static page_write page_sub;
static page_bind_buffer page_bind;
#define page_get glGetIntegerv
#define page_error glGetError
#include "world_pages.inc"
#undef page_get
#undef page_error

static const world_mesh *const world = (const world_mesh *)0x6621a8;
static int page_wanted;

static void APIENTRY allocate_world(GLenum target, int bytes, const void *data, GLenum usage)
{
    if (target == PAGE_ELEMENTS && data == world->indices)
        pages.active = 0;
    if (!page_wanted || bytes <= 0 || !pages_begin(world, target, (unsigned)bytes, data))
        page_data(target, bytes, data, usage);
}

static void APIENTRY write_world(GLenum target, int start, int bytes, const void *data)
{
    if (pages.active == 2 && (target == PAGE_ARRAY || target == PAGE_ELEMENTS)) {
        GLint id = 0;
        int points = target == PAGE_ARRAY;
        glGetIntegerv(points ? PAGE_ARRAY_ID : PAGE_ELEMENTS_ID, &id);
        if ((unsigned)id == (points ? world->vbo : world->ebo)) {
            GLint before = 0;
            GLenum other = points ? PAGE_ELEMENTS : PAGE_ARRAY;
            glGetIntegerv(points ? PAGE_ELEMENTS_ID : PAGE_ARRAY_ID, &before);
            page_bind(other, points ? world->ebo : world->vbo);
            pages_full(world);
            page_bind(other, (unsigned)before);
        }
    }
    page_sub(target, start, bytes, data);
}

void nx_pages_begin(const char *name)
{
    static const char marker[] = "<vecsurf stream=\"1\"";
    page_wanted = 0;
    if (nx_cmdline_fullworld((const uint16_t *)GetCommandLineW()))
        return;
    if (!nx.ctx->table || nx.ctx->table->build != 17658549 || !strstr(name, "__") || !wglGetCurrentContext())
        return;
    char path[241];
    int n = snprintf(path, sizeof path, "custom/map_%s/map.surf", name);
    unsigned char *data = NULL;
    size_t size = 0;
    if (n < 0 || (size_t)n >= sizeof path || !nx_asset_read(path, (size_t)n, &data, &size))
        return;
    int wanted = data && size >= sizeof marker - 1 && !memcmp(data, marker, sizeof marker - 1);
    free(data);
    if (!wanted)
        return;
    page_allocate *allocate = (page_allocate *)0x85d9e8;
    page_write *write = (page_write *)0x85d9f0;
    page_bind_buffer *bind = (page_bind_buffer *)0x85d9e4;
    if (*allocate != allocate_world) {
        PROC proc = wglGetProcAddress("glBufferDataARB");
        if (!proc || memcmp(&proc, allocate, sizeof proc))
            return;
        proc = wglGetProcAddress("glBufferSubDataARB");
        if (!proc || memcmp(&proc, write, sizeof proc))
            return;
        proc = wglGetProcAddress("glBindBufferARB");
        if (!proc || memcmp(&proc, bind, sizeof proc) || !hook_world())
            return;
        page_data = *allocate;
        page_sub = *write;
        page_bind = *bind;
        *allocate = allocate_world;
        *write = write_world;
    }
    page_wanted = *write == write_world && page_bind == *bind;
}
