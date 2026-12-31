enum { CUBE = 0x8513, CUBE_X = 0x8515, UNIT = 0x84C0, EDGE = 0x812F, WRAP_R = 0x8072, ROOMS = 64 };

typedef struct {
    GLfloat at[3], way[3], strength[3];
} reflection_corner;

typedef struct mirrors mirrors;
mirrors *nx_reflections(const unsigned char *data, size_t bytes, unsigned char quality, unsigned info[3]);
const unsigned char *nx_reflection_pixels(const mirrors *map, size_t index);
const reflection_corner *nx_reflection_vertices(mirrors *map, size_t index, const GLfloat eye[3],
                                                const GLfloat grid[16], int clear, size_t *n);
void nx_light_next_frame(mirrors *map);
void nx_reflection_free(mirrors *map);

static struct {
    HGLRC context;
    mirrors *map;
    unsigned generation, quality, count, side;
    unsigned char choice;
    GLuint cubes[ROOMS];
    int fault;
    int lightmap;
    const void *beam_uv;
    void(APIENTRY *filter)(GLenum, GLenum, GLint *);
    void(APIENTRY *active)(GLenum);
    void(APIENTRY *matrix)(GLenum, GLfloat *);
    void(APIENTRY *client)(GLenum);
    GLint units;
    int extra_arrays, buffers;
} shine;

static void reflections_failed(const char *why);

static int begin_light_arrays(void)
{
    GLint bound = 0;
    if (shine.buffers)
        glGetIntegerv(0x8894, &bound);
    if (glGetError() || bound)
        return 0;
    glPushClientAttrib(GL_CLIENT_VERTEX_ARRAY_BIT);
    if (glGetError())
        return 0;
    glDisableClientState(GL_NORMAL_ARRAY);
    glDisableClientState(GL_EDGE_FLAG_ARRAY);
    glDisableClientState(GL_INDEX_ARRAY);
    if (shine.extra_arrays) {
        glDisableClientState(0x845E);
        glDisableClientState(0x8457);
    }
    for (GLint unit = shine.units - 1; unit > 0; --unit) {
        shine.client(UNIT + (GLenum)unit);
        glDisableClientState(GL_TEXTURE_COORD_ARRAY);
    }
    shine.client(UNIT);
    glEnableClientState(GL_VERTEX_ARRAY);
    glEnableClientState(GL_COLOR_ARRAY);
    glEnableClientState(GL_TEXTURE_COORD_ARRAY);
    if (!glGetError())
        return 1;
    glPopClientAttrib();
    return 0;
}

#include "engine_moving.inc"
const lit_corner *nx_highlights(mirrors *, const GLfloat *, const GLfloat *, size_t *);

static void release_rooms(void)
{
    if (shine.count && shine.context && shine.context == wglGetCurrentContext())
        glDeleteTextures((GLsizei)shine.count, shine.cubes);
    moving_end();
    shine.count = 0;
    nx_reflection_free(shine.map);
    shine.map = NULL;
    shine.beam_uv = NULL;
    shine.quality = 0;
}

static void reflections_failed(const char *why)
{
    if (!shine.fault)
        nx_log("lighting: %s, using the game's own drawing", why);
    shine.fault = 1;
    release_rooms();
}

static int hook_world(void);

static int reflection_api(void)
{
    HMODULE lib = GetModuleHandleW(L"opengl32.dll");
    const char *version = (const char *)glGetString(GL_VERSION);
    if (!lib || !version || strncmp(version, "1.3", 3) < 0)
        return 0;
    PROC p = wglGetProcAddress("glActiveTextureARB");
    if ((uintptr_t)p + 1 <= 4)
        p = wglGetProcAddress("glActiveTexture");
    if ((uintptr_t)p + 1 <= 4)
        return 0;
    memcpy(&shine.active, &p, sizeof p);
    p = GetProcAddress(lib, "glGetFloatv");
    memcpy(&shine.matrix, &p, sizeof p);
    p = wglGetProcAddress("glClientActiveTextureARB");
    if ((uintptr_t)p + 1 <= 4)
        p = wglGetProcAddress("glClientActiveTexture");
    if ((uintptr_t)p + 1 <= 4)
        return 0;
    memcpy(&shine.client, &p, sizeof p);
    shine.extra_arrays = strncmp(version, "1.4", 3) >= 0;
    shine.buffers = strncmp(version, "1.5", 3) >= 0 ||
                    nx_gl_has((const char *)glGetString(GL_EXTENSIONS), "GL_ARB_vertex_buffer_object");
    glGetIntegerv(0x84E2, &shine.units);
    if (glGetError() || shine.units < 2 || shine.units > 32)
        return 0;
    p = GetProcAddress(lib, "glGetTexParameteriv");
    memcpy(&shine.filter, &p, sizeof p);
    return shine.matrix && shine.filter && hook_world();
}

static int cube_images(unsigned count)
{
    GLint row, skip, rows, pbo = 0;
    glGetIntegerv(GL_UNPACK_ROW_LENGTH, &row);
    glGetIntegerv(GL_UNPACK_SKIP_PIXELS, &skip);
    glGetIntegerv(GL_UNPACK_SKIP_ROWS, &rows);
    const char *version = (const char *)glGetString(GL_VERSION);
    if (version && (strncmp(version, "2.1", 3) >= 0 ||
                    nx_gl_has((const char *)glGetString(GL_EXTENSIONS), "GL_ARB_pixel_buffer_object")))
        glGetIntegerv(0x88EF, &pbo);
    if (row || skip || rows || pbo || glGetError() != GL_NO_ERROR)
        return 0;
    glPushAttrib(GL_TEXTURE_BIT);
    if (glGetError() != GL_NO_ERROR)
        return 0;
    shine.active(UNIT);
    glGenTextures((GLsizei)count, shine.cubes);
    GLenum error = glGetError();
    if (!error)
        shine.count = count;
    for (unsigned i = 0; !error && i < count; ++i) {
        const unsigned char *src = nx_reflection_pixels(shine.map, i);
        if (!src || !shine.cubes[i]) {
            error = GL_INVALID_VALUE;
            break;
        }
        glBindTexture(CUBE, shine.cubes[i]);
        glTexParameteri(CUBE, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(CUBE, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(CUBE, GL_TEXTURE_WRAP_S, EDGE);
        glTexParameteri(CUBE, GL_TEXTURE_WRAP_T, EDGE);
        glTexParameteri(CUBE, WRAP_R, EDGE);
        for (unsigned face = 0; face < 6; ++face)
            glTexImage2D(CUBE_X + face, 0, GL_RGBA, (GLsizei)shine.side, (GLsizei)shine.side, 0, GL_RGBA,
                         GL_UNSIGNED_BYTE, src + face * shine.side * shine.side * 4);
        error = glGetError();
    }
    glPopAttrib();
    return glGetError() == GL_NO_ERROR && !error;
}

#include "engine_rooms.inc"

static void prepare_rooms(void)
{
    if (!begin_rooms())
        return;
    char key[241];
    int n = snprintf(key, sizeof key, "custom/map_%s/map.nxr", nx.map);
    unsigned char *data;
    size_t len;
    if (n < 0 || (size_t)n >= sizeof key || !nx_asset_read(key, (size_t)n, &data, &len))
        return;
    unsigned info[3] = {0};
    unsigned char level = (unsigned char)(shine.choice - 1);
    shine.map = nx_reflections(data, len, level, info);
    free(data);
    if (!shine.map || info[1] > ROOMS || (info[2] != 16 && info[2] != 32)) {
        reflections_failed("cannot read the room pictures");
        return;
    }
    if (!shine.context || !reflection_api()) {
        reflections_failed("OpenGL functions are missing");
        return;
    }
    shine.quality = info[0];
    shine.side = info[2];
    if (info[1] && !cube_images(info[1])) {
        reflections_failed("cannot load the room pictures");
        return;
    }
    moving_start();
    if (shine.fault)
        return;
    nx_log("lighting: quality %u, room pictures %u, face width %u", shine.quality, shine.count, shine.side);
}

static void reflect_world(void)
{
    if (!shine.count || shine.generation != nx.map_generation || !nx.ctx->in_level)
        return;
    HGLRC current = wglGetCurrentContext();
    if (!current)
        return;
    if (shine.context != current) {
        reflections_failed("the OpenGL context changed");
        return;
    }
    GLfloat m[16], projection[16], grid[16], eye[3];
    shine.matrix(GL_MODELVIEW_MATRIX, m);
    shine.matrix(GL_PROJECTION_MATRIX, projection);
    if (glGetError() != GL_NO_ERROR) {
        reflections_failed("cannot read the camera");
        return;
    }
    for (unsigned i = 0; i < 3; ++i)
        eye[i] = -(m[i * 4] * m[12] + m[i * 4 + 1] * m[13] + m[i * 4 + 2] * m[14]);
    for (unsigned c = 0; c < 16; c += 4)
        for (unsigned r = 0; r < 4; ++r)
            grid[c + r] = projection[r] * m[c] + projection[4 + r] * m[c + 1] +
                          projection[8 + r] * m[c + 2] + projection[12 + r] * m[c + 3];
    glPushAttrib(GL_CURRENT_BIT | GL_ENABLE_BIT | GL_TEXTURE_BIT | GL_DEPTH_BUFFER_BIT | GL_COLOR_BUFFER_BIT |
                 GL_TRANSFORM_BIT | GL_POLYGON_BIT);
    if (glGetError() != GL_NO_ERROR) {
        reflections_failed("cannot save drawing state");
        return;
    }
    shine.active(UNIT + 1);
    glDisable(GL_TEXTURE_2D);
    shine.active(UNIT);
    glDisable(GL_TEXTURE_2D);
    glEnable(CUBE);
    glDisable(GL_TEXTURE_GEN_S);
    glDisable(GL_TEXTURE_GEN_T);
    glDisable(GL_TEXTURE_GEN_R);
    glDisable(GL_LIGHTING);
    glDisable(GL_FOG);
    glDisable(GL_ALPHA_TEST);
    glEnable(GL_POLYGON_OFFSET_FILL);
    glPolygonOffset(-0.25f, -2.0f);
    glEnable(GL_DEPTH_TEST);
    glDepthMask(GL_FALSE);
    glColorMask(GL_TRUE, GL_TRUE, GL_TRUE, GL_FALSE);
    glEnable(GL_BLEND);
    glBlendFunc(GL_ONE, GL_ONE);
    glMatrixMode(GL_TEXTURE);
    if (glGetError() != GL_NO_ERROR) {
        glPopAttrib();
        reflections_failed("cannot set the texture matrix");
        return;
    }
    glPushMatrix();
    if (glGetError() != GL_NO_ERROR) {
        glPopAttrib();
        reflections_failed("cannot set the reflection state");
        return;
    }
    if (!begin_light_arrays()) {
        glPopMatrix();
        glPopAttrib();
        reflections_failed("cannot prepare reflection arrays");
        return;
    }
    glLoadIdentity();
    GLenum error = GL_NO_ERROR;
    for (int clear = 0; !error && clear < 2; ++clear) {
        glDepthFunc(GL_LEQUAL);
        for (unsigned i = 0; !error && i < shine.count; ++i) {
            size_t count = 0;
            const reflection_corner *points = nx_reflection_vertices(shine.map, i, eye, grid, clear, &count);
            if (!count)
                continue;
            glBindTexture(CUBE, shine.cubes[i]);
            glVertexPointer(3, GL_FLOAT, sizeof *points, points->at);
            glColorPointer(3, GL_FLOAT, sizeof *points, points->strength);
            glTexCoordPointer(3, GL_FLOAT, sizeof *points, points->way);
            error = glGetError();
            if (error)
                break;
            glDrawArrays(GL_TRIANGLES, 0, (GLsizei)count);
            error = glGetError();
        }
    }
    if (!error && glow.panels) {
        size_t count = 0;
        const lit_corner *points = nx_highlights(shine.map, eye, grid, &count);
        if (count) {
            glDisable(CUBE);
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, glow.panels);
            glBlendFunc(GL_ONE_MINUS_DST_COLOR, GL_ONE);
            glVertexPointer(3, GL_FLOAT, sizeof *points, points->at);
            glColorPointer(3, GL_FLOAT, sizeof *points, points->colour);
            glTexCoordPointer(2, GL_FLOAT, sizeof *points, points->uv);
            error = glGetError();
            if (!error)
                glDrawArrays(GL_TRIANGLES, 0, (GLsizei)count);
            error = glGetError();
        }
    }
    glPopClientAttrib();
    glPopMatrix();
    glPopAttrib();
    if (glGetError() != GL_NO_ERROR || error)
        reflections_failed("OpenGL could not draw the reflections");
}

static void(APIENTRY *game_range)(GLclampd, GLclampd);
static void(APIENTRY *game_uv)(GLint, GLenum, GLsizei, const GLvoid *);
static void(APIENTRY *game_elements)(GLenum, GLsizei, GLenum, const GLvoid *);

static void APIENTRY on_range(GLclampd near_plane, GLclampd far_plane)
{
    if (near_plane == 0 && far_plane > 0.099 && far_plane < 0.101)
        reflect_world();
    if (glow.world) {
        if (glow.weapon) {
            glPopAttrib();
            glow.weapon = 0;
            if (glGetError())
                reflections_failed("cannot restore weapon light");
        }
        if (glow.world && near_plane == 0 && far_plane > 0.099 && far_plane < 0.101) {
            restore_colours();
            if (glGetError()) {
                reflections_failed("cannot prepare weapon light");
            } else {
                glPushAttrib(GL_LIGHTING_BIT);
                if (glGetError())
                    reflections_failed("cannot save weapon light");
                else
                    glow.weapon = 1;
            }
        }
    }
    game_range(near_plane, far_plane);
}

static void APIENTRY on_uv(GLint size, GLenum type, GLsizei stride, const GLvoid *offset)
{
    shine.lightmap = size == 2 && type == GL_FLOAT && stride == 32 && (uintptr_t)offset == 20;
    shine.beam_uv = size == 2 && type == GL_FLOAT && stride == 32 && (uintptr_t)offset > 65535 ? offset : NULL;
    glow.pending = shine.lightmap && glow.world != NULL;
    game_uv(size, type, stride, offset);
}

typedef struct {
    GLfloat at[3], uv[2];
    GLubyte colour[4];
} ray_corner;
const ray_corner *nx_light_rays(mirrors *, const void *, size_t, const GLfloat *, const GLfloat *, const GLfloat *, GLfloat, unsigned char, size_t *);

static void draw_rays(GLsizei count, const GLvoid *indices)
{
    size_t vertices = (size_t)count / 6 * 4;
    const void *data = (const void *)((uintptr_t)shine.beam_uv - 12);
    GLint elements = 0;
    if (shine.buffers)
        glGetIntegerv(0x8895, &elements);
    if (vertices > 160 || elements || (uintptr_t)indices < 65536 || !nx_mem_readable(indices, (uint32_t)count * 4) ||
        !nx_mem_readable(data, vertices * 32))
        return;
    const GLuint *index = indices;
    GLuint highest = 0;
    for (GLsizei i = 0; i < count; ++i)
        if (index[i] > highest)
            highest = index[i];
    if (highest != vertices - 1)
        return;
    GLfloat m[16], eye[3];
    shine.matrix(GL_MODELVIEW_MATRIX, m);
    for (unsigned i = 0; i < 3; ++i)
        eye[i] = -(m[i * 4] * m[12] + m[i * 4 + 1] * m[13] + m[i * 4 + 2] * m[14]);
    size_t n = 0;
    const GLfloat forward[] = {-m[2], -m[6], -m[10]};
    GLfloat projection[16] = {0}, screen[6];
    shine.matrix(GL_PROJECTION_MATRIX, projection);
    for (unsigned i = 0; i < 3; ++i) {
        screen[i] = projection[0] * m[4 * i];
        screen[i + 3] = projection[5] * m[4 * i + 1];
    }
    const ray_corner *p = nx_light_rays(shine.map, data, vertices, eye, forward, screen, (float)nx_film_step() / 60.f,
                                        (unsigned char)shine.quality, &n);
    if (!n || !begin_light_arrays())
        return;
    glDisable(GL_CULL_FACE);
    glDisable(0x809D);
    glVertexPointer(3, GL_FLOAT, sizeof *p, p->at);
    glColorPointer(4, GL_UNSIGNED_BYTE, sizeof *p, p->colour);
    game_uv(2, GL_FLOAT, sizeof *p, p->uv);
    glDrawArrays(GL_TRIANGLES, 0, (GLsizei)n);
    glPopClientAttrib();
}

static int draw_beam(GLenum mode, GLsizei count, GLenum type, const GLvoid *indices)
{
    if (!shine.beam_uv || mode != GL_TRIANGLES || type != GL_UNSIGNED_INT || !shine.map ||
        shine.generation != nx.map_generation || !nx.ctx->in_level || shine.context != wglGetCurrentContext())
        return 0;
    GLint buffer = 0;
    if (shine.buffers)
        glGetIntegerv(0x8894, &buffer);
    float uv[4];
    if (buffer || !nx_mem_readable(shine.beam_uv, sizeof uv))
        return 0;
    memcpy(uv, shine.beam_uv, sizeof uv);
    int rays = uv[3] == 0.78125f;
    if (uv[0] != 1.f / 128 || (uv[1] != 1.f / 128 && (rays || uv[1] != 65.f / 128)) || uv[2] != 0.3125f || (!rays && uv[3] != 0.84375f))
        return 0;
    if (!shine.quality)
        return 1;
    if (glGetError() != GL_NO_ERROR) {
        reflections_failed("cannot prepare a light beam");
        return 0;
    }
    glPushAttrib(GL_FOG_BIT | GL_ENABLE_BIT | GL_CURRENT_BIT | 0x20000000);
    if (glGetError() != GL_NO_ERROR) {
        reflections_failed("cannot save fog settings");
        return 0;
    }
    static const GLfloat black[4] = {0, 0, 0, 0};
    glEnable(GL_FOG);
    glFogi(GL_FOG_MODE, GL_LINEAR);
    glFogfv(GL_FOG_COLOR, black);
    glFogf(GL_FOG_START, 144);
    glFogf(GL_FOG_END, 8);
    if (rays)
        draw_rays(count, indices);
    else
        game_elements(mode, count, type, indices);
    glPopAttrib();
    if (glGetError())
        reflections_failed("cannot fade a light beam");
    return 1;
}

static void APIENTRY on_elements(GLenum mode, GLsizei count, GLenum type, const GLvoid *indices)
{
    if (count >= 24 && count <= 264 && count % 6 == 0 && draw_beam(mode, count, type, indices))
        return;
    if (pages.active == 2)
        indices = pages_draw(world, mode, count, type, indices);
    if (!shine.lightmap || !shine.map || shine.quality >= 2 || shine.generation != nx.map_generation ||
        !nx.ctx->in_level || mode != GL_TRIANGLES || type != GL_UNSIGNED_INT) {
        game_elements(mode, count, type, indices);
        return;
    }
    HGLRC current = wglGetCurrentContext();
    if (!current) {
        game_elements(mode, count, type, indices);
        return;
    }
    if (shine.context != current || glGetError() != GL_NO_ERROR) {
        reflections_failed("cannot change lightmap sampling");
        game_elements(mode, count, type, indices);
        return;
    }
    if (shine.quality == 0) {
        glPushAttrib(GL_CURRENT_BIT | GL_ENABLE_BIT);
        if (glGetError() != GL_NO_ERROR) {
            reflections_failed("cannot save lightmap state");
            game_elements(mode, count, type, indices);
            return;
        }
        glDisable(GL_TEXTURE_2D);
        glColor3f(1, 1, 1);
        game_elements(mode, count, type, indices);
        glPopAttrib();
    } else {
        GLint min_filter, mag_filter;
        shine.filter(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, &min_filter);
        shine.filter(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, &mag_filter);
        if (glGetError() != GL_NO_ERROR) {
            reflections_failed("cannot read lightmap filters");
            game_elements(mode, count, type, indices);
            return;
        }
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
        game_elements(mode, count, type, indices);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, min_filter);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, mag_filter);
    }
    if (glGetError() != GL_NO_ERROR)
        reflections_failed("cannot restore lightmap sampling");
}

static int hook_world(void)
{
    if (!game_range) {
        nx_fn was = nx_swap_import("glDepthRange", (nx_fn)on_range);
        memcpy(&game_range, &was, sizeof was);
        was = nx_swap_import("glTexCoordPointer", (nx_fn)on_uv);
        memcpy(&game_uv, &was, sizeof was);
        was = nx_swap_import("glDrawElements", (nx_fn)on_elements);
        memcpy(&game_elements, &was, sizeof was);
    }
    return game_range && game_uv && game_elements;
}
