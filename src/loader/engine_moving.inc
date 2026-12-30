#include "nx_moving.h"

typedef struct {
    float at[3], uv[2];
    unsigned face;
    float colour[3];
} lit_corner;

typedef struct moving_world moving_world;
moving_world *nx_moving_world(const unsigned char *, size_t);
const lit_corner *nx_moving_draw(moving_world *, const nx_light *, size_t, unsigned char, const float *, size_t *);
void nx_moving_free(moving_world *);
void nx_moving_image(moving_world *, const unsigned char *, size_t);
int nx_moving_sample(const moving_world *, const mirrors *, const float *, const nx_light *, size_t, float[2][3]);

static void(APIENTRY *game_blend)(GLenum, GLenum);
static void(APIENTRY *game_colour)(GLfloat, GLfloat, GLfloat, GLfloat);

typedef struct {
    nx_game_ent ent;
    float saved[3], lit[3], colour[3];
    int applied, refresh;
    unsigned field;
} glow_receiver;

static struct {
    moving_world *world;
    GLuint spot, panels;
    nx_light active[NX_NEAR];
    glow_receiver bodies[192];
    size_t n, count;
    float hand[2][3];
    int pending, weapon, refresh;
} glow;

static void restore_colours(void)
{
    for (size_t i = 0; i < glow.count; ++i) {
        glow_receiver *r = &glow.bodies[i];
        float rgb[3];
        if (r->applied && nx_engine_glow(r->ent, rgb, NULL, 0, r->field) && !memcmp(rgb, r->lit, sizeof rgb))
            nx_engine_glow(r->ent, r->saved, NULL, 1, r->field);
        r->applied = 0;
    }
}

const unsigned char *nx_highlight_masks(const mirrors *, unsigned *);
static void moving_end(void)
{
    restore_colours();
    if (glow.weapon && shine.context && shine.context == wglGetCurrentContext())
        glPopAttrib();
    if (glow.spot && shine.context && shine.context == wglGetCurrentContext())
        glDeleteTextures(1, &glow.spot);
    if (glow.panels && shine.context && shine.context == wglGetCurrentContext())
        glDeleteTextures(1, &glow.panels);
    nx_moving_free(glow.world);
    memset(&glow, 0, sizeof glow);
}

static int moving_asset(const char *file, unsigned char **bytes, size_t *len)
{
    char key[280];
    int n = snprintf(key, sizeof key, "custom/map_%s/%s", nx.map, file);
    return n > 0 && (size_t)n < sizeof key && nx_asset_read(key, (size_t)n, bytes, len);
}

static float distance_sq(const float *a, const float *b)
{
    float x = a[0] - b[0], y = a[1] - b[1], z = a[2] - b[2];
    return x * x + y * y + z * z;
}

static void bind_sources(void)
{
    if (!nx.api.find)
        return;
    nx_game_ent found[256];
    for (size_t i = 0; i < nx_lamps.n; ++i) {
        nx_emitter *e = &nx_lamps.sources[i];
        if (!(e->base.flags & 3) || e->linked)
            continue;
        size_t n = nx.api.find(nx.api.ctx, e->base.kind, found, NX_COUNT(found));
        if (!n && !strcmp(e->base.kind, "beachball"))
            n = nx.api.find(nx.api.ctx, "xBeachBall", found, NX_COUNT(found));
        float best = 256 * 256;
        for (size_t j = 0; j < n; ++j) {
            nx_actor a;
            if (!nx_engine_actor(found[j], &a))
                continue;
            float d = distance_sq(a.start, e->base.light.at);
            if (d >= best)
                continue;
            int used = 0;
            for (size_t k = 0; k < i; ++k)
                used |= nx_lamps.sources[k].linked && nx_lamps.sources[k].ent.index == a.ent.index;
            if (!used) {
                best = d;
                e->ent = a.ent;
                memcpy(e->last, a.pos, sizeof e->last);
                e->linked = 1;
            }
        }
        if (e->linked)
            nx_engine_glow(e->ent, NULL, NULL, 0, e->base.flags);
    }
    size_t n = nx.api.find(nx.api.ctx, "*", found, NX_COUNT(found));
    for (size_t j = 0; j < n && glow.count < NX_COUNT(glow.bodies); ++j) {
        nx_actor a;
        if (nx_engine_actor(found[j], &a) && a.half_height > 0 && a.half_height < 1024) {
            glow_receiver *r = &glow.bodies[glow.count++];
            r->ent = a.ent;
            r->refresh = !strcmp(a.kind, "xBeachBall");
            glow.refresh |= r->refresh;
            if (strstr(a.kind, "Door") || strstr(a.kind, "Mover") || strstr(a.kind, "Vator") ||
                strstr(a.kind, "Deco") || !strncmp(a.kind, "xVend", 5) || !strcmp(a.kind, "xMonitor"))
                r->field = NX_TINT;
        }
    }
}

static float light_peak(const float rgb[3])
{
    return fmaxf(rgb[0], fmaxf(rgb[1], rgb[2]));
}

static void APIENTRY on_weapon_colour(GLfloat r, GLfloat g, GLfloat b, GLfloat a)
{
    if (glow.weapon && light_peak(glow.hand[0]) > 0 && a == 1 && r >= 0 && g >= 0 && b >= 0 &&
        r < 1 && g < 1 && b < 1) {
        const float *c = glow.hand[0];
        GLfloat ambient[4] = {0.1f + 0.36f * c[0], 0.1f + 0.36f * c[1], 0.1f + 0.36f * c[2], 1};
        GLfloat diffuse[4] = {0.57f * c[0], 0.57f * c[1], 0.57f * c[2], 1};
        GLfloat aim[4] = {glow.hand[1][0], glow.hand[1][1] + 0.4f, glow.hand[1][2], 0};
        glLightModelfv(GL_LIGHT_MODEL_AMBIENT, ambient);
        glLightfv(GL_LIGHT0, GL_DIFFUSE, diffuse);
        glLightfv(GL_LIGHT0, GL_POSITION, aim);
        r = c[0];
        g = c[1];
        b = c[2];
    }
    if (glow.refresh && !glow.weapon && a == 1 && r < 1 && g < 1 && b < 1) {
        for (size_t i = 0; i < glow.count; ++i) {
            glow_receiver *body = &glow.bodies[i];
            float sample[3];
            if (body->refresh && body->applied && nx_engine_glow(body->ent, sample, NULL, 0, 0) && sample[0] == r &&
                sample[1] == g && sample[2] == b && memcmp(sample, body->lit, sizeof sample)) {
                r = body->lit[0];
                g = body->lit[1];
                b = body->lit[2];
                body->applied = 0;
                break;
            }
        }
    }
    game_colour(r, g, b, a);
}

static void moving_blend_draw(void);

static void APIENTRY on_world_blend(GLenum s, GLenum t)
{
    game_blend(s, t);
    if (glow.pending) {
        glow.pending = 0;
        if (glow.world && nx.ctx->in_level && shine.generation == nx.map_generation &&
            shine.context == wglGetCurrentContext())
            moving_blend_draw();
    }
}

static void moving_start(void)
{
    if (!shine.quality || nx_lamps.generation != nx.map_generation)
        return;
    if (!game_colour) {
        nx_fn was = nx_swap_import("glColor4f", (nx_fn)on_weapon_colour);
        memcpy(&game_colour, &was, sizeof was);
    }
    if (!nx_light_added)
        return;
    if (!game_blend) {
        nx_fn was = nx_swap_import("glBlendFunc", (nx_fn)on_world_blend);
        memcpy(&game_blend, &was, sizeof was);
    }
    unsigned char *bytes;
    size_t len;
    if (!game_colour || !game_blend || !moving_asset("map.mdx4", &bytes, &len)) {
        reflections_failed("cannot prepare moving lights");
        return;
    }
    glow.world = nx_moving_world(bytes, len);
    free(bytes);
    if (!glow.world) {
        reflections_failed("cannot read surfaces for moving lights");
        return;
    }
    if (moving_asset("lmap_big.png", &bytes, &len)) {
        nx_moving_image(glow.world, bytes, len);
        free(bytes);
    }
    bind_sources();
    unsigned char pixels[64 * 64];
    for (int y = 0; y < 64; ++y)
        for (int x = 0; x < 64; ++x) {
            float u = ((float)x - 31.5f) / 31, v = ((float)y - 31.5f) / 31;
            float f = fmaxf(0, 1 - u * u - v * v);
            pixels[y * 64 + x] = (unsigned char)(255 * f * f);
        }
    GLint row, skip, rows, pbo = 0;
    glGetIntegerv(GL_UNPACK_ROW_LENGTH, &row);
    glGetIntegerv(GL_UNPACK_SKIP_PIXELS, &skip);
    glGetIntegerv(GL_UNPACK_SKIP_ROWS, &rows);
    const char *version = (const char *)glGetString(GL_VERSION);
    if (version && (strncmp(version, "2.1", 3) >= 0 ||
                    nx_gl_has((const char *)glGetString(GL_EXTENSIONS), "GL_ARB_pixel_buffer_object")))
        glGetIntegerv(0x88EF, &pbo);
    if (glGetError() || row || skip || rows || pbo) {
        reflections_failed("cannot upload moving light");
        return;
    }
    glPushAttrib(GL_TEXTURE_BIT);
    if (glGetError()) {
        reflections_failed("cannot save moving light state");
        return;
    }
    shine.active(UNIT);
    glGenTextures(1, &glow.spot);
    glBindTexture(GL_TEXTURE_2D, glow.spot);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, EDGE);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, EDGE);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_LUMINANCE, 64, 64, 0, GL_LUMINANCE, GL_UNSIGNED_BYTE, pixels);
    glGenTextures(1, &glow.panels);
    glBindTexture(GL_TEXTURE_2D, glow.panels);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, EDGE);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, EDGE);
    unsigned height = 0;
    const unsigned char *masks = nx_highlight_masks(shine.map, &height);
    if (height)
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 128, (GLsizei)height, 0, GL_RGBA, GL_UNSIGNED_BYTE, masks);
    glPopAttrib();
    if (glGetError() || !glow.spot || !glow.panels) {
        reflections_failed("cannot load moving light texture");
        return;
    }
    size_t linked = 0;
    for (size_t i = 0; i < nx_lamps.n; ++i)
        linked += nx_lamps.sources[i].linked;
    nx_log("lighting: %u sources, %u attached, %u receivers", (unsigned)nx_lamps.n, (unsigned)linked,
           (unsigned)glow.count);
}

static int follow(nx_emitter *e, nx_light *l)
{
    if (!(e->base.flags & 3))
        return 1;
    nx_actor a;
    float q[4];
    if (!e->linked || !nx_engine_actor(e->ent, &a) || !nx_engine_glow(e->ent, NULL, q, 0, 0))
        return 0;
    memcpy(l->at, a.pos, sizeof a.pos);
    if (!strcmp(e->base.kind, "beachball") || !strcmp(e->base.kind, "basketball") ||
        !strcmp(e->base.kind, "soccerball") || !strcmp(e->base.kind, "heavyball")) {
        float dx = a.pos[0] - e->last[0], dz = a.pos[2] - e->last[2];
        float length = sqrtf(dx * dx + dz * dz);
        if (length > 0.001f && length < 128) {
            float half = length / (2 * fmaxf(a.half_height, 12));
            float x = dz * sinf(half) / length, z = -dx * sinf(half) / length, w = cosf(half);
            float next[4] = {w * q[0] + x * q[3] - z * q[1], w * q[1] + z * q[0] - x * q[2],
                             w * q[2] + z * q[3] + x * q[1], w * q[3] - x * q[0] - z * q[2]};
            float norm = sqrtf(next[0] * next[0] + next[1] * next[1] + next[2] * next[2] + next[3] * next[3]);
            if (norm > 0.9f && norm < 1.1f) {
                for (int j = 0; j < 4; j++)
                    q[j] = next[j] / norm;
                nx_engine_glow(e->ent, NULL, q, 1, 0);
            }
        }
        memcpy(e->last, a.pos, sizeof a.pos);
    }
    l->direction[0] = -2 * (q[3] * q[1] + q[2] * q[0]);
    l->direction[1] = -2 * (q[2] * q[1] - q[0] * q[3]);
    l->direction[2] = 2 * (q[0] * q[0] + q[1] * q[1]) - 1;
    return 1;
}

static void choose_sources(const float eye[3])
{
    float scores[NX_NEAR] = {0};
    unsigned capacity = shine.quality == 3 ? 8 : shine.quality == 2 ? 4 : 2;
    unsigned tick = nx.api.time ? (unsigned)(nx.api.time(nx.api.ctx) * 60) : 0;
    glow.n = 0;
    for (size_t i = 0; i < nx_lamps.n + nx_lamps.live; ++i) {
        nx_emitter *e = i < nx_lamps.n ? &nx_lamps.sources[i] : &nx_lamps.shots[i - nx_lamps.n];
        nx_light source = e->base.light;
        if (!e->level || (e->base.flags & 64))
            continue;
        if (!follow(e, &source)) {
            if (i >= nx_lamps.n)
                e->level = 0;
            continue;
        }
        unsigned noise = ((tick / 4 + (unsigned)i * 97) * 1664525u + 1013904223u);
        float power = e->level * e->base.power * (1 - e->flicker * (float)((noise >> 12) & 255) / 255);
        float importance = 0;
        for (int j = 0; j < 3; ++j) {
            source.colour[j] = e->rgb[j] * power;
            importance = fmaxf(importance, source.colour[j]);
        }
        float d = distance_sq(eye, source.at);
        float size = source.reach * source.reach / (d + 1);
        if (size < 0.0025f || !importance)
            continue;
        float fade = fminf(1, (size - 0.0025f) * 100);
        float score = size * importance;
        size_t pos = 0;
        while (pos < glow.n && scores[pos] >= score)
            ++pos;
        if (pos >= capacity)
            continue;
        if (glow.n < capacity)
            ++glow.n;
        for (size_t k = glow.n - 1; k > pos; --k) {
            glow.active[k] = glow.active[k - 1];
            scores[k] = scores[k - 1];
        }
        for (int j = 0; j < 3; ++j)
            source.colour[j] *= fade;
        scores[pos] = score;
        glow.active[pos] = source;
    }
}

static void apply_receiver(glow_receiver *r)
{
    for (int j = 0; j < 3; ++j)
        r->lit[j] = r->field ? r->saved[j] * fminf(1.6f, 0.38f + 1.22f * r->colour[j]) : r->colour[j];
    r->applied = nx_engine_glow(r->ent, r->lit, NULL, 1, r->field);
}

static void light_bodies(const float eye[3])
{
    static unsigned phase;
    ++phase;
    float shade[2][3];
    if (nx_moving_sample(glow.world, shine.map, eye, glow.active, glow.n, shade)) {
        for (int i = 0; i < 3; ++i) {
            glow.hand[0][i] += (shade[0][i] - glow.hand[0][i]) * 0.25f;
            glow.hand[1][i] = shade[1][i];
        }
    }
    for (size_t i = 0; i < glow.count; ++i) {
        glow_receiver *r = &glow.bodies[i];
        float p[3];
        if (r->colour[0] > 0 && !r->refresh && (phase + i) % 4 != 0) {
            if (nx_engine_glow(r->ent, r->saved, NULL, 0, r->field))
                apply_receiver(r);
            continue;
        }
        if (!nx.api.ent_pos || !nx.api.ent_pos(nx.api.ctx, r->ent.index, p) || distance_sq(eye, p) > 4096 * 4096 ||
            !nx_engine_glow(r->ent, r->saved, NULL, 0, r->field) ||
            !nx_moving_sample(glow.world, shine.map, p, glow.active, glow.n, shade))
            continue;
        float blend = light_peak(r->colour) > 0 ? 0.35f : 1;
        for (int j = 0; j < 3; ++j)
            r->colour[j] += (shade[0][j] - r->colour[j]) * blend;
        apply_receiver(r);
    }
}

static void moving_blend_draw(void)
{
    float eye[3], forward[3];
    if (!glow.spot || !nx.api.player_view || !nx.api.player_view(nx.api.ctx, eye, forward))
        return;
    restore_colours();
    choose_sources(eye);
    light_bodies(eye);
    if (!glow.n)
        return;
    size_t n = 0;
    const lit_corner *points = nx_moving_draw(glow.world, glow.active, glow.n, (unsigned char)shine.quality, eye, &n);
    if (!n)
        return;
    glPushAttrib(GL_POLYGON_BIT | GL_CURRENT_BIT | GL_ENABLE_BIT | GL_TEXTURE_BIT | GL_DEPTH_BUFFER_BIT |
                 GL_COLOR_BUFFER_BIT);
    if (glGetError()) {
        reflections_failed("cannot save surface settings");
        return;
    }
    if (!begin_light_arrays()) {
        glPopAttrib();
        reflections_failed("cannot save surface arrays");
        return;
    }
    shine.active(UNIT + 1);
    glDisable(GL_TEXTURE_2D);
    shine.active(UNIT);
    glEnable(GL_BLEND);
    glEnable(GL_TEXTURE_2D);
    glDisable(GL_LIGHTING);
    glDisable(GL_ALPHA_TEST);
    glDisable(GL_FOG);
    glDepthMask(GL_FALSE);
    glDepthFunc(GL_LEQUAL);
    glEnable(GL_POLYGON_OFFSET_FILL);
    glPolygonOffset(-1, -1);
    glBlendFunc(GL_ONE, GL_ONE);
    glBindTexture(GL_TEXTURE_2D, glow.spot);
    glVertexPointer(3, GL_FLOAT, sizeof *points, points->at);
    glColorPointer(3, GL_FLOAT, sizeof *points, points->colour);
    glTexCoordPointer(2, GL_FLOAT, sizeof *points, points->uv);
    GLenum error = glGetError();
    if (!error)
        glDrawArrays(GL_TRIANGLES, 0, (GLsizei)n);
    glPopClientAttrib();
    glPopAttrib();
    if (glGetError() || error)
        reflections_failed("cannot draw moving light");
}
