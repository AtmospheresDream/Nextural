#include "nx_state.h"
#include <GL/gl.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>

#define NAMES_MAX 32768u
#define SIDE_MAX 8192
#define REPLACED_MAX 512u

typedef struct {
    GLuint name;
    GLint width, height;
    uint64_t hash;
} picture;

static struct {
    void(APIENTRY *bind)(GLenum, GLuint);
    void(APIENTRY *level)(GLenum, GLint, GLenum, GLint *);
    void(APIENTRY *read)(GLenum, GLint, GLenum, GLenum, void *);
    void(APIENTRY *write)(GLenum, GLint, GLint, GLsizei, GLsizei, GLint, GLenum, GLenum,
                          const void *);
    void(APIENTRY *parameter)(GLenum, GLenum, GLint);
    GLboolean(APIENTRY *is_texture)(GLuint);
    HGLRC(WINAPI *context)(void);
} gl;

typedef char one_entry_per_name[sizeof gl == 7 * sizeof(nx_fn) ? 1 : -1];

static int gl_ready(void)
{
    static const char *const names[] = {"glBindTexture",       "glGetTexLevelParameteriv",
                                        "glGetTexImage",       "glTexImage2D",
                                        "glTexParameteri",     "glIsTexture",
                                        "wglGetCurrentContext"};
    HMODULE lib = GetModuleHandleW(L"opengl32.dll");
    nx_fn found[sizeof gl / sizeof(nx_fn)];
    if (!lib)
        return 0;
    for (size_t i = 0; i < NX_COUNT(names); ++i)
        if (!(found[i] = (nx_fn)GetProcAddress(lib, names[i])))
            return 0;
    memcpy(&gl, found, sizeof gl);
    return gl.context() != NULL;
}

static unsigned char *pixels(picture *p)
{
    unsigned char *data;
    gl.bind(GL_TEXTURE_2D, p->name);
    gl.level(GL_TEXTURE_2D, 0, GL_TEXTURE_WIDTH, &p->width);
    gl.level(GL_TEXTURE_2D, 0, GL_TEXTURE_HEIGHT, &p->height);
    if (p->width < 1 || p->height < 1 || p->width > SIDE_MAX || p->height > SIDE_MAX)
        return NULL;
    data = malloc((size_t)p->width * (size_t)p->height * 4);
    if (data)
        gl.read(GL_TEXTURE_2D, 0, GL_RGBA, GL_UNSIGNED_BYTE, data);
    return data;
}

static uint64_t hash(picture *p)
{
    unsigned char *data = pixels(p);
    uint64_t h = 0xcbf29ce484222325u;
    if (!data)
        return 0;
    for (size_t i = 0; i < (size_t)p->width * (size_t)p->height; ++i) {
        uint32_t v;
        memcpy(&v, data + i * 4, 4);
        h = (h ^ v) * 0x100000001b3u;
    }
    free(data);
    return h ? h : 1;
}

static uint32_t side(const unsigned char *p)
{
    return (uint32_t)p[0] << 24 | (uint32_t)p[1] << 16 | (uint32_t)p[2] << 8 | p[3];
}

static GLuint upload(const unsigned char *data, size_t len)
{
    uint32_t args[4] = {(uint32_t)len, (uint32_t)(uintptr_t)data, 0, 1}, name = 0;
    GLint width = 0, height = 0;
    if (len < 24 || side(data + 16) > SIDE_MAX || side(data + 20) > SIDE_MAX ||
        !nx_call_special("ui.texture_from_png", "ecx=len,pop=0", args, 4, &name) ||
        !gl.is_texture(name))
        return 0;
    gl.bind(GL_TEXTURE_2D, name);
    gl.level(GL_TEXTURE_2D, 0, GL_TEXTURE_WIDTH, &width);
    gl.level(GL_TEXTURE_2D, 0, GL_TEXTURE_HEIGHT, &height);
    return (uint32_t)width == side(data + 16) && (uint32_t)height == side(data + 20) ? name : 0;
}

static void store(GLuint name, GLint width, GLint height, const void *data)
{
    GLint mips = 0;
    gl.bind(GL_TEXTURE_2D, name);
    gl.level(GL_TEXTURE_2D, 1, GL_TEXTURE_WIDTH, &mips);
    if (mips > 0) {
        const char *version = (const char *)glGetString(GL_VERSION);
        if (version && strncmp(version, "1.4", 3) >= 0)
            gl.parameter(GL_TEXTURE_2D, 0x8191, GL_TRUE);
        else
            gl.parameter(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    }
    gl.write(GL_TEXTURE_2D, 0, GL_RGBA, width, height, 0, GL_RGBA, GL_UNSIGNED_BYTE, data);
}

static unsigned replace(picture *loaded, size_t count, const char *path)
{
    static const unsigned char blank[4];
    unsigned char *stock = NULL, *data = NULL;
    size_t stock_len, len;
    picture from = {0}, to = {0};
    unsigned hits = 0;
    if (!nx_archive_read(path, &stock, &stock_len))
        goto done;
    from.name = upload(stock, stock_len);
    if (!from.name)
        goto done;
    from.hash = hash(&from);
    for (size_t i = 0; from.hash && i < count; ++i) {
        picture *p = &loaded[i];
        if (p->width != from.width || p->height != from.height)
            continue;
        if (!p->hash)
            p->hash = hash(p);
        if (p->hash != from.hash)
            continue;
        if (!to.name) {
            unsigned char *file;
            if (!nx_asset_read(path, strlen(path), &file, &len))
                break;
            to.name = upload(file, len);
            free(file);
            data = to.name ? pixels(&to) : NULL;
            if (!data)
                break;
        }
        uint64_t old = (uint64_t)from.width * (uint64_t)from.height * 4;
        uint64_t now = (uint64_t)to.width * (uint64_t)to.height * 4;
        if (now > old && !nx_room_take(path, now - old, 1))
            break;
        store(p->name, to.width, to.height, data);
        p->width = 0;
        ++hits;
    }
    store(from.name, 1, 1, blank);
    if (to.name)
        store(to.name, 1, 1, blank);
done:
    free(stock);
    free(data);
    return hits;
}

void nx_textures_refresh(void)
{
    picture *loaded;
    size_t count = 0;
    unsigned tried = 0;
    const char *last = "";
    uint32_t reset = UINT32_MAX;
    if (!nx_main_thread() || !nx_vfs_index_count(nx.index) || !nx_hook_ok("fs.open_read") ||
        !nx_hook_ok("ui.texture_from_png") || !nx_hook_ok("ui.bind_texture") || !gl_ready())
        return;
    loaded = calloc(NAMES_MAX, sizeof *loaded);
    if (!loaded)
        return;
    for (GLuint i = 1; i < NAMES_MAX; ++i) {
        picture *p = &loaded[count];
        if (!gl.is_texture(i))
            continue;
        p->name = i;
        gl.bind(GL_TEXTURE_2D, i);
        gl.level(GL_TEXTURE_2D, 0, GL_TEXTURE_WIDTH, &p->width);
        gl.level(GL_TEXTURE_2D, 0, GL_TEXTURE_HEIGHT, &p->height);
        count += p->width > 0;
    }
    for (size_t i = 0; i < nx_vfs_index_count(nx.index); ++i) {
        const nx_vfs_entry *e = nx_vfs_index_at(nx.index, i);
        size_t n = strlen(e->vpath);
        if (e->loader_only || !nx.admitted || !nx.admitted[i] || n < 4 ||
            strcmp(e->vpath + n - 4, ".png") || !strcmp(e->vpath, last))
            continue;
        last = e->vpath;
        if (++tried > REPLACED_MAX) {
            nx_log("textures: only the first %u replaced images reach art loaded "
                   "before mods",
                   REPLACED_MAX);
            break;
        }
        unsigned hits = replace(loaded, count, e->vpath);
        if (hits)
            nx_log("%s: %u loaded texture%s replaced", e->vpath, hits, hits == 1 ? "" : "s");
    }
    nx_call_special("ui.bind_texture", "eax=slot", &reset, 1, NULL);
    free(loaded);
}
