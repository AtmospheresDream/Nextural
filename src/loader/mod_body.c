#include "nx_state.h"
#include "mod_body.h"
#include "mod_coop_rows.h"
#include "engine_gamedata.h"

#include <math.h>
#include <string.h>

enum { BLOCK = 0x400, TABLE = 0x400, STANDS = 128, DUCKS = 64, HAND = 27, GUIDED = 0x59 };
enum { MODEL_BOX = 0x18, MODEL_TEXTURE = 0x68, MODEL_BONES = 0x26c, MODEL_BONE_COUNT = 0x264, BONE = 0x178, BONE_PLACE = 0x1c, BONE_TURN = 0x28 };
enum { MODEL_POSE_BONES = 0x2b0, MODEL_FRAMES = 0x2b4, MODEL_POSES = 0x2b8, POSE = 40, POSE_SCALE = 28, CROUCH_FRAME = 54, PICTURES = 512 };
enum { PLAYER_RACE = 700, PLAYER_TEAM = 1, HIT_BY_SHOTS = 0x1001 };
#define LEAST_LIGHT 0.4f
#define PRESS_REACH 26.0f
#define PRESS_BOW 0.2f

enum {
    KIND, RACE, TEAM, FLAGS, SHOWN, THINK, ASLEEP, TURN, POS, PLACE, SMOOTH, RISE, LIGHT, SPEED, ROTATION, ID, YAW, PITCH, WALKED,
    BUSY, GROUNDED, SLIDE, HP, HEIGHT, HEIGHT_NOW, SLOT_DRAW, SLOT_HURT, SLOT_PLACE, SLOT_LINK, SLOT_PUSH, SLOT_UPDATE, PASS, KICK, SHINE,
    FOLLOW, CLOCK, DRAW, AMMO, MONSTER, TARGET, ADDRESSES
};
static const char *const names[ADDRESSES] = {
    "ent.kind", "ent.race", "ent.team", "ent.flags", "ent.shown", "ent.think", "ent.asleep", "ent.turn", "ent.pos",
    "ent.body", "ent.smooth", "ent.box_rise", "ent.light", "ent.speed", "ent.rotation", "ent.id", "player.yaw", "player.pitch",
    "player.walked", "player.busy_until", "player.grounded", "player.slide", "ent.hp", "player.height", "player.height_now",
    "vt.draw", "vt.hurt", "vt.place", "vt.link", "vt.push", "vt.update", "view.pass", "player.kick_until", "player.shine", "view.follow", "game.map_time", "player.draw", "player.ammo", "ent.monster", "ent.target"};
static uint32_t at[ADDRESSES];

static const struct {
    int id;
    const char *model;
} guns[] = {{1, "gun_tool"},     {2, "gun_pistol"}, {3, "gun_shotgun"}, {4, "gun_subgun"},
            {5, "gun_remote"},   {6, "gun_launcher"}, {7, "gun_flame"}, {8, "ammo_tripmine"}, {9, "gun_bloop"}};

static const struct {
    const char *kind;
    float life, gravity;
} shots[NX_SHOTS] = {{"xPlasmBull", 500, 0}, {"xShotBull", 300, 0},        {"xGrenade", 100, -0.04125f}, {"xGrenadeRocket", 1000, 0},
                     {"xFlameBull", 500, 0}, {"xFlameBomb", 500, 0},       {"xFlowBull", 50, 0},         {"xAccBull", 50, 0},
                     {"xPickAxe", 60, 0},    {"xPipeBull", 50, 0},         {"xRemote", 1e6f, -0.3f},    {"xFlameArea", 400, 0}};
enum { SHOT_BYTES = 0x154, SHOT_GRAVITY = 0x70, SHOT_FROM_GUN = 0x78, BOLT_ARCS = 0x128, ARCS = 10, BOLT_AHEAD = 32 };
#define BOLT_PICTURE "xAccFx"
#define BURNING "xFlameFx"

static float shot_life(int kind)
{
    static const char *const life[NX_SHOTS] = {
        [NX_SHOT_PLASMA] = "gun_pistol.life", [NX_SHOT_SHELL] = "gun_subgun.life",
        [NX_SHOT_GRENADE] = "gun_launcher.fuse", [NX_SHOT_ROCKET] = "gun_launcher.rocket_life",
        [NX_SHOT_FLOW] = "gun_bloop.life",
    };
    const float fixed = kind == NX_SHOT_GRENADE ? 12 : 0;
    return fixed + (shots[kind].life - fixed) * (life[kind] ? (float)nx_gamedata_ratio(life[kind]) : 1);
}

static struct {
    uint8_t *ent;
    uint32_t id, gen;
    float walked, light[3], muzzle[3];
    nx_body b;
} worn[NX_BODIES];
static nx_body_hurt told_hurt;
static nx_body_push told_push;
static uint32_t table[1 + TABLE / 4];

static int ready(void)
{
    static int known;
    if (!known) {
        known = 1;
        for (int i = 0; i < ADDRESSES; ++i)
            if (!(at[i] = nx_addr_of(names[i])))
                known = -1;
    }
    return known > 0;
}

static void put(uint8_t *to, int field, const void *from, size_t n) { memcpy(to + at[field], from, n); }
static void put_int(uint8_t *to, int field, int32_t v) { put(to, field, &v, 4); }
static void put_float(uint8_t *to, int field, float v) { put(to, field, &v, 4); }

int nx_body_gun(int id)
{
    for (size_t i = 0; i < NX_COUNT(guns); ++i)
        if (guns[i].id == id)
            return 1;
    return 0;
}

const nx_body *nx_body_worn(int who)
{
    return who >= 0 && who < NX_BODIES && worn[who].ent ? &worn[who].b : NULL;
}

void nx_body_touched(nx_body_hurt hurt, nx_body_push push)
{
    told_hurt = hurt;
    told_push = push;
}

static uint8_t *entity(nx_game_ent ent)
{
    uint64_t ptr = 0;
    if (!ent.gen || !ready() || nx_game_call("ent.by_id", &ent.index, 1, &ptr))
        return NULL;
    return ptr ? nx_engine_gd_global((uint32_t)ptr, BLOCK, 1) : NULL;
}

#ifdef _WIN32
#include <windows.h>
#include <GL/gl.h>

#pragma GCC diagnostic ignored "-Wattributes"

static int32_t *global(int which) { return (int32_t *)(uintptr_t)at[which]; }

static struct {
    void(APIENTRY *push)(void);
    void(APIENTRY *pop)(void);
    void(APIENTRY *move)(GLfloat, GLfloat, GLfloat);
    void(APIENTRY *turn)(GLfloat, GLfloat, GLfloat, GLfloat);
    void(APIENTRY *colour)(GLfloat, GLfloat, GLfloat, GLfloat);
    void(APIENTRY *off)(GLenum);
    void(APIENTRY *on)(GLenum);
    void(APIENTRY *keep)(GLbitfield);
    void(APIENTRY *back)(void);
    void(APIENTRY *blend)(GLenum, GLenum);
    void(APIENTRY *depth)(GLboolean);
    void(APIENTRY *begin)(GLenum);
    void(APIENTRY *point)(const GLfloat *);
    void(APIENTRY *end)(void);
} gl;

static int gl_ready(void)
{
    static const char *const wanted[] = {"glPushMatrix", "glPopMatrix",  "glTranslatef", "glRotatef",   "glColor4f",  "glDisable",
                                         "glEnable",     "glPushAttrib", "glPopAttrib",  "glBlendFunc", "glDepthMask",
                                         "glBegin",      "glVertex3fv",  "glEnd"};
    nx_fn found[NX_COUNT(wanted)];
    HMODULE lib = GetModuleHandleW(L"opengl32.dll");
    if (gl.depth)
        return 1;
    for (size_t i = 0; i < NX_COUNT(wanted); ++i)
        if (!lib || !(found[i] = (nx_fn)GetProcAddress(lib, wanted[i])))
            return 0;
    memcpy(&gl, found, sizeof gl);
    return 1;
}

static int worn_by(const uint8_t *ent)
{
    for (int i = 0; i < NX_BODIES; ++i)
        if (worn[i].ent == ent)
            return i;
    return -1;
}

static uint8_t *model(const char *name)
{
    uint32_t args[NX_GSTR_SIZE / 4];
    uint64_t made = 0;
    if (nx_gstr_make(args, name, (uint32_t)strlen(name)) || nx_game_call("body.model", args, NX_COUNT(args), &made))
        return NULL;
    uint8_t *m = (uint8_t *)(uintptr_t)(uint32_t)made;
    return m && nx_mem_readable(m, MODEL_BONES + 4) ? m : NULL;
}

static void draw_model(uint8_t *shape, const uint32_t args[9])
{
    uint32_t call = nx_addr_of("body.draw_model");
    int left = 9;
    if (!call)
        return;
    __asm__ volatile("1: pushl -4(%%esi,%%ecx,4)\n\t"
                     "loop 1b\n\t"
                     "call *%%ebx\n\t"
                     "addl $36, %%esp"
                     : "+c"(left), "+D"(shape)
                     : "S"(args), "b"(call)
                     : "eax", "edx", "memory", "cc");
}

static void draw_at(uint8_t *shape, const float at_[3], const float q[4], float scale)
{
    uint32_t slot, args[9] = {0};
    memcpy(&slot, shape + MODEL_TEXTURE, 4);
    nx_call_special("ui.bind_texture", "eax=slot", &slot, 1, NULL);
    memcpy(args, at_, 12);
    args[3] = (uint32_t)(uintptr_t)q;
    for (int i = 4; i < 7; ++i)
        memcpy(&args[i], &scale, 4);
    draw_model(shape, args);
}

static void shine_through(void)
{
    gl.keep(GL_ENABLE_BIT | GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT | GL_CURRENT_BIT);
    gl.on(GL_BLEND);
    gl.blend(GL_ONE, GL_ONE);
    gl.depth(GL_FALSE);
    gl.off(GL_ALPHA_TEST);
    gl.off(GL_CULL_FACE);
    gl.off(GL_LIGHTING);
}

static void draw_flash(int id, const float muzzle[3], const float q[4], int left)
{
    static const struct {
        float size, tint[3];
    } fires[] = {[2] = {0.22f, {0.5f, 0.9f, 1}}, [3] = {0.5f, {1, 1, 1}}, [4] = {0.32f, {1, 1, 1}},
                 [6] = {0.42f, {1, 0.9f, 0.7f}}, [7] = {0.2f, {1, 0.8f, 0.6f}}, [9] = {0.5f, {0.4f, 0.55f, 1.6f}}};
    uint8_t *fire = id < (int)NX_COUNT(fires) && fires[id].size > 0 ? model("muzzle") : NULL;
    if (!fire)
        return;
    const float *t = fires[id].tint;
    shine_through();
    gl.colour(t[0], t[1], t[2], 1);
    draw_at(fire, muzzle, q, fires[id].size * (0.7f + 0.1f * (float)left));
    gl.back();
}

static void draw_gun(int id, const float colour[3], int flash, float stroke, float muzzle[3])
{
    const float s = -0.70710678f * sinf(0.6f * stroke), c = 0.70710678f * cosf(0.6f * stroke), grip[4] = {s, -c, s, c};
    const char *name = NULL;
    uint32_t bones, count;
    float hand[7], q[4], reach;
    uint8_t *body = model("zortch3"), *shape;
    for (size_t i = 0; i < NX_COUNT(guns); ++i)
        if (guns[i].id == id)
            name = guns[i].model;
    if (!name || !body || !(shape = model(name)))
        return;
    memcpy(&bones, body + MODEL_BONES, 4);
    memcpy(&count, body + MODEL_BONE_COUNT, 4);
    const uint8_t *bone = (const uint8_t *)(uintptr_t)bones + HAND * BONE;
    if (count <= HAND || !nx_mem_readable(bone, BONE))
        return;
    memcpy(hand, bone + BONE_PLACE, 12);
    memcpy(hand + 3, bone + BONE_TURN, 16);
    const float *a = hand + 3, *b = grip;
    q[0] = a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1];
    q[1] = a[3] * b[1] + a[1] * b[3] + a[2] * b[0] - a[0] * b[2];
    q[2] = a[3] * b[2] + a[2] * b[3] + a[0] * b[1] - a[1] * b[0];
    q[3] = a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2];
    nx_game_call("body.light", NULL, 0, NULL);
    gl.colour(colour[0], colour[1], colour[2], 1);
    draw_at(shape, hand, q, 0.8f);
    gl.off(GL_LIGHTING);
    memcpy(&reach, shape + MODEL_BOX + 8, 4);
    reach *= 0.8f;
    muzzle[0] = hand[0] + 2 * (q[0] * q[2] + q[3] * q[1]) * reach;
    muzzle[1] = hand[1] + 2 * (q[1] * q[2] - q[3] * q[0]) * reach;
    muzzle[2] = hand[2] + (1 - 2 * (q[0] * q[0] + q[1] * q[1])) * reach;
    if (flash > 0)
        draw_flash(id, muzzle, q, flash);
}

static int gun_of_the_model(int away)
{
    static float size[PICTURES][3];
    uint8_t *body = model("zortch3");
    uint32_t bones, frames, poses;
    if (!body || !nx_mem_readable(body, MODEL_POSES + 4))
        return 0;
    memcpy(&bones, body + MODEL_POSE_BONES, 4);
    memcpy(&frames, body + MODEL_FRAMES, 4);
    memcpy(&poses, body + MODEL_POSES, 4);
    if (bones <= HAND || bones > 256 || frames <= CROUCH_FRAME || frames > PICTURES)
        return 0;
    uint8_t *first = (uint8_t *)(uintptr_t)(poses + HAND * POSE + POSE_SCALE);
    uint32_t step = bones * POSE;
    if (!nx_mem_readable(first, (frames - 1) * step + 12))
        return 0;
    if (away) {
        memcpy(size[0], first + CROUCH_FRAME * step, 12);
        if (!(fabsf(size[0][0] - 1) < 0.01f))
            return 0;
    }
    for (uint32_t i = 0; i < frames; ++i)
        if (away) {
            memcpy(size[i], first + i * step, 12);
            memset(first + i * step, 0, 12);
        } else
            memcpy(first + i * step, size[i], 12);
    return 1;
}

static void draw_charge(const float pos[3], unsigned flash)
{
    static const float upright[4] = {0, 0, 0, 1};
    uint8_t *shape = model(flash ? "muzzle" : "gun_remote");
    if (!shape)
        return;
    shine_through();
    if (flash) {
        float f = (float)flash / 12;
        gl.colour(f, f * f, 0.3f * f, 1);
        draw_at(shape, pos, upright, 5 - 3 * f);
        draw_at(shape, pos, (const float[4]){0, 0.7071f, 0, 0.7071f}, 5 - 3 * f);
    } else {
        gl.off(GL_BLEND);
        gl.depth(GL_TRUE);
        gl.colour(1, 1, 1, 1);
        draw_at(shape, pos, upright, 0.8f);
    }
    gl.back();
}

static void __thiscall draw(uint8_t *ent)
{
    static uint8_t block[BLOCK];
    int who = worn_by(ent), now = *global(CLOCK), hide;
    float place[3], shade[4] = {0, 0, 0, 1}, plain[3];
    int32_t kept[4], kind;
    if (who < 0 || !gl_ready())
        return;
    const nx_body *b = &worn[who].b;
    int stands = !b->crouched, presses = stands && b->press > 0 && b->lying <= 0, armed = nx_body_gun(b->gun) && !presses, away = !(stands && armed) && gun_of_the_model(1);
    memset(block, 0, sizeof block);
    memcpy(place, b->feet, sizeof place);
    place[1] += STANDS + (b->crouched ? 4 * fabsf(sinf(worn[who].walked * 0.0251327f)) : 0);
    if (presses) {
        place[0] -= sinf(b->yaw) * PRESS_REACH * b->press;
        place[2] -= cosf(b->yaw) * PRESS_REACH * b->press;
    }
    put(block, PLACE, place, sizeof place);
    put(block, SMOOTH, place, sizeof place);
    for (int i = 0; i < 3; ++i) {
        plain[i] = LEAST_LIGHT + (1 - LEAST_LIGHT) * worn[who].light[i];
        shade[i] = plain[i] * (0.25f + b->colour[i]);
    }
    put(block, LIGHT, shade, sizeof shade);
    put(block, ID, ent + at[ID], 4);
    put_float(block, YAW, b->yaw);
    put_float(block, PITCH, b->pitch - (presses ? PRESS_BOW * b->press : 0));
    put_float(block, SPEED, b->crouched ? 0 : b->speed);
    memcpy(block + at[SPEED] + 4, &b->rise, 4);
    put_float(block, WALKED, worn[who].walked);
    put_float(block, HEIGHT, STANDS);
    put_float(block, HEIGHT_NOW, b->crouched ? DUCKS : STANDS);
    put_int(block, SLIDE, b->crouched);
    put_int(block, BUSY, presses || (b->aiming && stands && armed) ? now + 1 : 0);
    block[at[GROUNDED]] = !b->air || b->crouched;
    static const int globals[] = {PASS, KICK, SHINE, FOLLOW};
    for (int i = 0; i < 4; ++i)
        kept[i] = *global(globals[i]);
    memcpy(&kind, ent + at[KIND], 4);
    hide = b->lying > 0 || (stands && !away);
    *global(PASS) = 1;
    *global(KICK) = b->kicking && stands ? now + 1 : 0;
    *global(SHINE) = 0;
    if (hide) {
        put_int(ent, KIND, GUIDED);
        memcpy(global(FOLLOW), ent + at[ID], 4);
    }
    if (b->lying > 0) {
        gl.push();
        gl.move(b->feet[0], b->feet[1] + 14 * b->lying, b->feet[2]);
        gl.turn(88 * b->lying, cosf(b->yaw), 0, -sinf(b->yaw));
        gl.move(-b->feet[0], -b->feet[1], -b->feet[2]);
    }
    uint32_t self = (uint32_t)(uintptr_t)block;
    nx_call_raw((nx_fn)(uintptr_t)at[DRAW], 1, &self, 1);
    if (away)
        gun_of_the_model(0);
    if (!b->distant && b->lying <= 0 && !presses)
        draw_gun(b->gun, plain, b->flash, b->stroke, worn[who].muzzle);
    if (b->lying > 0)
        gl.pop();
    if (!b->distant)
        coop_charge_draw(who, draw_charge);
    put_int(ent, KIND, kind);
    for (int i = 0; i < 4; ++i)
        *global(globals[i]) = kept[i];
}

static void __thiscall hurt(uint8_t *ent, float damage, uint32_t by, int part)
{
    int who = worn_by(ent);
    (void)part;
    if (who >= 0 && told_hurt) {
        nx_game_ent target = {worn[who].id, worn[who].gen};
        uint32_t caller = (uint32_t)(uintptr_t)__builtin_return_address(0);
        int allow = nx_engine_damage(target, by, caller, &damage);
        told_hurt(who, allow ? damage : 0, allow == NX_HURT_ASKED ? 0 : by);
    }
}

static void __thiscall pushed(uint8_t *ent, float x, float y, float z)
{
    int who = worn_by(ent);
    if (who >= 0 && told_push)
        told_push(who, x, y, z);
}

static void method(uint8_t *ent, int slot, const float *v, unsigned n)
{
    uint32_t fn, args[4] = {(uint32_t)(uintptr_t)ent};
    memcpy(args + 1, v, n * 4);
    memcpy(&fn, (const uint8_t *)(table + 1) + at[slot], 4);
    nx_call_raw((nx_fn)(uintptr_t)fn, 1, args, 1 + n);
}

static void stand(uint8_t *ent, const float feet[3])
{
    float half, smooth, rise, to[3] = {feet[0], feet[1], feet[2]};
    memcpy(&half, ent + at[HEIGHT], 4);
    to[1] += half;
    method(ent, SLOT_PLACE, to, 3);
    memcpy(&smooth, ent + at[SMOOTH] + 4, 4);
    memcpy(&rise, ent + at[RISE], 4);
    smooth += rise;
    memcpy(ent + at[POS] + 4, &smooth, 4);
    method(ent, SLOT_LINK, to, 0);
}

static int copied(uint8_t *ent, uint32_t copy[1 + TABLE / 4])
{
    uint32_t now, mine = (uint32_t)(uintptr_t)(copy + 1);
    memcpy(&now, ent, 4);
    if (now != mine && !copy[1]) {
        if (!nx_mem_readable((const void *)(uintptr_t)(now - 4), sizeof table))
            return 0;
        memcpy(copy, (const void *)(uintptr_t)(now - 4), sizeof table);
    }
    memcpy(ent, &mine, 4);
    return 1;
}

enum { TEST_FLAGS = 0x150 / 4, PLAYER_OVERLAP = 0x200080 };
static uint32_t (__thiscall *test_flags)(uint8_t *, uint32_t);

static uint32_t __thiscall body_flags(uint8_t *ent, uint32_t mask)
{
    return mask == PLAYER_OVERLAP ? 0 : test_flags(ent, mask);
}

static int own_table(uint8_t *ent)
{
    if (!copied(ent, table))
        return 0;
    if (!test_flags && nx.ctx->table->build == 17658549) {
        memcpy(&test_flags, &table[1 + TEST_FLAGS], 4);
        if (test_flags)
            table[1 + TEST_FLAGS] = (uint32_t)(uintptr_t)body_flags;
    }
    table[1 + at[SLOT_DRAW] / 4] = (uint32_t)(uintptr_t)draw;
    table[1 + at[SLOT_HURT] / 4] = (uint32_t)(uintptr_t)hurt;
    table[1 + at[SLOT_PUSH] / 4] = (uint32_t)(uintptr_t)pushed;
    return 1;
}

static void shield(uint8_t *own, int on)
{
    static uint32_t safe[1 + TABLE / 4], was;
    if (!on) {
        memcpy(own, &was, 4);
        return;
    }
    memcpy(&was, own, 4);
    if (copied(own, safe)) {
        safe[1 + at[SLOT_HURT] / 4] = (uint32_t)(uintptr_t)hurt;
        safe[1 + at[SLOT_PUSH] / 4] = (uint32_t)(uintptr_t)pushed;
    }
}

static void call_with(uint32_t address, const uint32_t *args, unsigned n) { nx_call_raw((nx_fn)(uintptr_t)address, 0, args, n); }

enum { SHOT_CLASSES = 24 };
static struct {
    uint32_t was, update, draw, copy[1 + TABLE / 4];
} shot_class[SHOT_CLASSES];
static int shown_by = -1;

static int shooter(const uint8_t *shot)
{
    uint32_t by;
    memcpy(&by, shot + nx_addr_of("ent.owner"), 4);
    for (int i = 0; i < NX_BODIES; ++i)
        if (worn[i].ent && worn[i].id == by)
            return i;
    return -1;
}


static void ribbon(const float a[3], const float b[3], float width, const float tint[3])
{
    const float *eye = nx_engine_gd_global(nx_addr_of("view.place"), 12, 0);
    float side[3], edge[3], long_ = 0;
    if (!eye)
        return;
    for (int i = 0; i < 3; ++i) {
        int j = (i + 1) % 3, k = (i + 2) % 3;
        side[i] = (b[j] - a[j]) * (eye[k] - a[k]) - (b[k] - a[k]) * (eye[j] - a[j]);
        long_ += side[i] * side[i];
    }
    if (!(long_ > 0))
        return;
    long_ = width / sqrtf(long_);
    for (int half = -1; half < 2; half += 2) {
        gl.begin(GL_QUADS);
        for (int corner = 0; corner < 4; ++corner) {
            const float *end = corner == 0 || corner == 3 ? a : b, lit = corner < 2;
            for (int i = 0; i < 3; ++i)
                edge[i] = end[i] + (lit > 0 ? 0 : (float)half * side[i] * long_);
            gl.colour(lit * tint[0], lit * tint[1], lit * tint[2], 1);
            gl.point(edge);
        }
        gl.end();
    }
}

static uint32_t noise(uint32_t v)
{
    v = (v ^ (v >> 15)) * 0x2c1b3c6du;
    v = (v ^ (v >> 12)) * 0x297a2d39u;
    return v ^ (v >> 15);
}

static void __thiscall draw_flow(uint8_t *ent)
{
    enum { KINKS = 3 };
    static const float glow[3] = {0.12f, 0.1f, 0.5f}, core[3] = {0.45f, 0.85f, 1};
    float place[3], from[3], gun[3], speed[3], a[3], b[3], life;
    int who = shooter(ent);
    if (who < 0 || !gl_ready())
        return;
    memcpy(place, ent + at[PLACE], 12);
    memcpy(gun, ent + SHOT_FROM_GUN, 12);
    memcpy(speed, ent + at[SPEED], 12);
    memcpy(&life, ent + at[HP], 4);
    float first = shot_life(NX_SHOT_FLOW) - 3;
    for (int i = 0; i < 3; ++i) {
        from[i] = life > first ? worn[who].muzzle[i] : place[i] - 1.3f * speed[i] + gun[i] / 0.8f;
        place[i] += gun[i];
    }
    shine_through();
    gl.off(GL_TEXTURE_2D);
    gl.off(GL_FOG);
    memcpy(a, from, sizeof a);
    for (int k = 1; k <= KINKS; ++k) {
        for (int i = 0; i < 3; ++i) {
            uint32_t n = noise((uint32_t)*global(CLOCK) * 64 + (uint32_t)(uintptr_t)ent + (uint32_t)(k * 4 + i));
            b[i] = from[i] + (place[i] - from[i]) * (float)k / KINKS + (k < KINKS ? (float)(n % 128) / 8 - 8 : 0);
        }
        ribbon(a, b, 16, glow);
        ribbon(a, b, 4, core);
        memcpy(a, b, sizeof a);
    }
    gl.back();
}

static void __thiscall draw_bolt(uint8_t *ent)
{
    uint32_t self = (uint32_t)(uintptr_t)ent, mine;
    nx_game_ent local;
    float gun[3], from[3];
    int who = shooter(ent);
    const uint8_t *me = nx.api.player_get(nx.api.ctx, &local) ? entity(local) : NULL;
    if (who < 0 || !me)
        return;
    memcpy(&mine, ent, 4);
    memcpy(gun, ent + SHOT_FROM_GUN, 12);
    memcpy(from, me + at[PLACE], 12);
    for (int i = 0; i < 3; ++i)
        from[i] = worn[who].muzzle[i] - from[i];
    from[0] += BOLT_AHEAD * sinf(worn[who].b.yaw);
    from[2] += BOLT_AHEAD * cosf(worn[who].b.yaw);
    memcpy(ent + SHOT_FROM_GUN, from, 12);
    for (int i = 0; i < SHOT_CLASSES; ++i)
        if (mine == (uint32_t)(uintptr_t)(shot_class[i].copy + 1))
            nx_call_raw((nx_fn)(uintptr_t)shot_class[i].draw, 1, &self, 1);
    memcpy(ent + SHOT_FROM_GUN, gun, 12);
}

static void __thiscall shot_update(uint8_t *ent)
{
    uint32_t mine, self = (uint32_t)(uintptr_t)ent;
    memcpy(&mine, ent, 4);
    for (int i = 0; i < SHOT_CLASSES; ++i)
        if (mine == (uint32_t)(uintptr_t)(shot_class[i].copy + 1)) {
            int was = shown_by;
            shown_by = shooter(ent);
            nx_body_untouched(1);
            nx_call_raw((nx_fn)(uintptr_t)shot_class[i].update, 1, &self, 1);
            nx_body_untouched(0);
            nx_engine_spare(0, 0);
            shown_by = was;
            return;
        }
}

static void pass_self(uint8_t *shot, const char *kind)
{
    uint32_t now, *picture;
    memcpy(&now, shot, 4);
    for (int i = 0; i < SHOT_CLASSES; ++i) {
        uint32_t *slot = &shot_class[i].copy[1 + at[SLOT_UPDATE] / 4];
        if (now == (uint32_t)(uintptr_t)(shot_class[i].copy + 1))
            return;
        if (shot_class[i].was && shot_class[i].was != now)
            continue;
        if (!shot_class[i].was) {
            if (!copied(shot, shot_class[i].copy))
                return;
            shot_class[i].was = now;
            shot_class[i].update = *slot;
            *slot = (uint32_t)(uintptr_t)shot_update;
            picture = &shot_class[i].copy[1 + at[SLOT_DRAW] / 4];
            shot_class[i].draw = *picture;
            if (!strcmp(kind, shots[NX_SHOT_FLOW].kind))
                *picture = (uint32_t)(uintptr_t)draw_flow;
            if (!strcmp(kind, BOLT_PICTURE))
                *picture = (uint32_t)(uintptr_t)draw_bolt;
        }
        copied(shot, shot_class[i].copy);
        return;
    }
}
#else
static int own_table(uint8_t *ent) { return ent && !told_hurt && !told_push && table[0]; }
static void shield(uint8_t *own, int on) { (void)own, (void)on; }
static void stand(uint8_t *ent, const float feet[3]) { put(ent, PLACE, feet, 12); }
static int shown_by = -1;
static void pass_self(uint8_t *shot, const char *kind) { (void)shot, (void)kind; }
static void call_with(uint32_t address, const uint32_t *args, unsigned n) { (void)address, (void)args, (void)n; }
#endif

void nx_body_untouched(int on)
{
    static uint32_t held;
    static int deep;
    uint32_t flags;
    nx_game_ent self;
    uint8_t *e = nx.api.player_get && nx.api.player_get(nx.api.ctx, &self) ? entity(self) : NULL;
    deep += on ? 1 : -1;
    if (!e || deep != on)
        return;
    memcpy(&flags, e + at[FLAGS], 4);
    if (on)
        held = flags & HIT_BY_SHOTS;
    flags = on ? flags & ~(uint32_t)HIT_BY_SHOTS : flags | held;
    memcpy(e + at[FLAGS], &flags, 4);
    shield(e, on);
}

uint32_t nx_body_showing(void) { return shown_by < 0 ? 0 : worn[shown_by].id; }

static float get(const uint8_t *from, int field)
{
    float v;
    memcpy(&v, from + at[field], 4);
    return isfinite(v) ? v : 0;
}

static float fallen(const float place[3], float least)
{
    float most = STANDS;
    uint32_t line[6];
    memcpy(line, place, 12);
    memcpy(line + 3, place, 12);
    for (int i = 0; i < 7; ++i) {
        float reach = (least + most) / 2, end = place[1] - reach;
        uint64_t seen = 0;
        memcpy(line + 4, &end, 4);
        if (!nx_game_call("world.sight", line, 6, &seen) && (uint32_t)seen)
            least = reach;
        else
            most = reach;
    }
    return least;
}

int nx_body_read(nx_game_ent ent, nx_body *b)
{
    const uint8_t *e = entity(ent);
    const int32_t *now = e ? nx_engine_gd_global(at[CLOCK], 4, 0) : NULL, *kick = nx_engine_gd_global(at[KICK], 4, 0);
    const int32_t *gun = nx_engine_gd_global(at[AMMO] - GUN_BEFORE_AMMO, 4, 0);
    int32_t busy, slide;
    float speed[3];
    if (!now || !kick || !gun)
        return 0;
    memcpy(&busy, e + at[BUSY], 4);
    memcpy(&slide, e + at[SLIDE], 4);
    memcpy(speed, e + at[SPEED], sizeof speed);
    memcpy(b->feet, e + at[PLACE], sizeof b->feet);
    b->feet[1] -= get(e, HP) > 0 ? get(e, HEIGHT_NOW) : fallen(b->feet, get(e, HEIGHT_NOW));
    b->yaw = get(e, YAW);
    b->pitch = get(e, PITCH);
    b->speed = sqrtf(speed[0] * speed[0] + speed[2] * speed[2]);
    b->rise = speed[1];
    b->air = !e[at[GROUNDED]];
    b->crouched = slide > 0 || get(e, HEIGHT_NOW) < get(e, HEIGHT) - 8;
    b->aiming = busy > *now;
    b->kicking = *kick > *now;
    b->gun = *gun;
    return isfinite(b->feet[0]) && isfinite(b->feet[1]) && isfinite(b->feet[2]);
}

int nx_body_wear(int who, nx_game_ent ent, const nx_body *b)
{
    uint32_t flags;
    uint8_t *e = who < 0 || who >= NX_BODIES ? NULL : entity(ent);
    if (!e || at[MONSTER] >= BLOCK || at[TARGET] > BLOCK - 4 || at[HP] > BLOCK - 4 || !own_table(e))
        return 0;
    for (int i = 0; i < NX_BODIES; ++i)
        if (worn[i].ent == e && i != who)
            worn[i].ent = NULL;
    for (int i = 0; i < 3; ++i) {
        float now;
        memcpy(&now, e + at[LIGHT] + 4 * i, 4);
        now = now >= 0 && now <= 1 ? now : now > 1;
        worn[who].light[i] += (now - worn[who].light[i]) * (worn[who].ent == e ? 0.15f : 1);
    }
    if (worn[who].ent != e)
        worn[who].walked = 0;
    worn[who].ent = e;
    memcpy(&worn[who].id, e + at[ID], 4);
    worn[who].gen = ent.gen;
    worn[who].b = *b;
    worn[who].walked = fmodf(worn[who].walked + fminf(b->speed, b->speed > 20 ? 22 : 11), 500);
    memcpy(&flags, e + at[FLAGS], 4);
    put_int(e, FLAGS, (int32_t)(flags & ~(uint32_t)HIT_BY_SHOTS));
    put_float(e, HP, BODY_HP);
    put_int(e, TARGET, -1);
    e[at[MONSTER]] = 1;
    put_int(e, TEAM, PLAYER_TEAM);
    put_int(e, RACE, PLAYER_RACE);
    put_int(e, THINK, 0);
    put_float(e, TURN, -1.5707963f - b->yaw);
    e[at[SHOWN]] = 1;
    e[at[ASLEEP]] = 1;
    stand(e, b->feet);
    return 1;
}

static const nx_body_shot *making;
static int making_by;
static nx_body_fired told_fired;

static void dress(uint8_t *e, const nx_body_shot *s, int who, uint32_t owner, uint32_t damage, uint32_t life)
{
    const float none = 0, yaw = worn[who].b.yaw, *v = s->speed, speed = sqrtf(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    const float back = s->kind == NX_SHOT_FLOW ? 15 + 0.51f * speed : s->kind == NX_SHOT_BOLT ? BOLT_AHEAD : 0;
    const float gun[3] = {back * sinf(yaw) + 14 * cosf(yaw), -34, back * cosf(yaw) - 14 * sinf(yaw)};
    const float turn = atan2f(-v[0], -v[2]) / 2, tilt = speed > 0 ? asinf(v[1] / speed) / 2 : 0;
    const float rotation[4] = {sinf(tilt) * cosf(turn), cosf(tilt) * sinf(turn), -sinf(tilt) * sinf(turn), cosf(tilt) * cosf(turn)};
    size_t n = strlen(shots[s->kind].kind);
    if (s->kind != NX_SHOT_FIRE) {
        put(e, SPEED, s->speed, 12);
        put(e, ROTATION, rotation, sizeof rotation);
    }
    put_int(e, TEAM, PLAYER_TEAM);
    memcpy(e + owner, &worn[who].id, 4);
    memcpy(e + damage, &none, 4);
    const float lasts = s->kind == NX_SHOT_FIRE ? fminf(speed, shots[s->kind].life) : shot_life(s->kind);
    memcpy(e + life, &lasts, 4);
    if (shots[s->kind].gravity < 0) {
        const char *key = "gun_launcher.gravity";
        float gravity = shots[s->kind].gravity * (float)nx_gamedata_ratio(key);
        memcpy(e + SHOT_GRAVITY, &gravity, 4);
    }
    if (s->kind == NX_SHOT_BOLT)
        memcpy(e + BOLT_ARCS, &(int32_t){ARCS}, 4);
    if (!strcmp(shots[s->kind].kind + n - 4, "Bull"))
        memcpy(e + SHOT_FROM_GUN, gun, sizeof gun);
    pass_self(e, shots[s->kind].kind);
}

static int added(uint32_t ptr, const char *kind)
{
    uint8_t *e = ready() ? nx_engine_gd_global(ptr, SHOT_BYTES, 1) : NULL;
    uint32_t owner = nx_addr_of("ent.owner"), damage = nx_addr_of("ent.base_damage"), life = nx_addr_of("ent.hp"), by;
    const float none = 0;
    nx_game_ent self;
    nx_body_shot s = {0};
    if (!e || !owner || !damage || !life)
        return 0;
    while (s.kind < NX_SHOTS && strcmp(kind, shots[s.kind].kind))
        ++s.kind;
    if (making && s.kind == making->kind) {
        dress(e, making, making_by, owner, damage, life);
        making = NULL;
        return 0;
    }
    if (shown_by >= 0 && !strcmp(kind, BOLT_PICTURE)) {
        memcpy(e + owner, &worn[shown_by].id, 4);
        nx_engine_spare(at[FLAGS], HIT_BY_SHOTS);
    }
    memcpy(&by, e + owner, 4);
    int own = nx.api.player_get && nx.api.player_get(nx.api.ctx, &self) && self.index == by;
    if (own && shown_by >= 0 && !strcmp(kind, BURNING))
        return 1;
    for (int i = 0; i < NX_BODIES; ++i)
        if (worn[i].ent && worn[i].id == by) {
            if (s.kind == NX_SHOT_FIRE)
                return 1;
            memcpy(e + damage, &none, 4);
            pass_self(e, kind);
        }
    if (s.kind == NX_SHOTS || !told_fired || !own)
        return 0;
    memcpy(s.pos, e + at[POS], 12);
    memcpy(s.speed, e + at[SPEED], 12);
    if (s.kind == NX_SHOT_FIRE)
        memcpy(&s.speed[1], e + life, 4);
    if (s.kind == NX_SHOT_CHARGE)
        coop_charge_start(ptr, s.pos, s.speed);
    else
        told_fired(&s);
    return 0;
}

int nx_body_watch_shots(nx_body_fired fired)
{
    told_fired = fired;
    return nx_engine_watch_added(added);
}

int nx_body_shoot(int who, const nx_body_shot *shot, nx_game_ent *made)
{
    if (who < 0 || who >= NX_BODIES || !worn[who].ent || shot->kind < 0 || shot->kind >= NX_SHOTS || shot->kind == NX_SHOT_CHARGE || !nx.api.spawn)
        return 0;
    making = shot;
    making_by = who;
    int ok = nx.api.spawn(nx.api.ctx, shots[shot->kind].kind, shot->pos, NULL, made);
    making = NULL;
    return ok;
}

void nx_body_sound(const char *name, const float where[3], float volume)
{
    uint32_t args[NX_GSTR_SIZE / 4 + 4], play = nx_hook_ok("sound.play_at") ? nx_addr_of("sound.play_at") : 0;
    if (!play || nx_gstr_make(args, name, (uint32_t)strlen(name)))
        return;
    memcpy(args + NX_GSTR_SIZE / 4, where, 12);
    memcpy(args + NX_GSTR_SIZE / 4 + 3, &volume, 4);
    call_with(play, args, NX_COUNT(args));
}
