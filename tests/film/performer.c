#define nx_steps_open steps_open
#define nx_steps_frame steps_frame
#define nx_steps_begun steps_begun
#include "../../src/loader/mod_steps.c"
#undef nx_steps_open
#undef nx_steps_frame
#undef nx_steps_begun
#include <GL/gl.h>
#pragma GCC diagnostic ignored "-Wattributes"

#define CURTAIN "mods/test_curtain.txt"
#define CLOTH "mods/test_curtain.rgb"
#define HANDS "mods/test_walk.txt"
#define STATE "mods/test_state.log"
#define HANDS_MOST 40000
#define TOLD_WITHIN 5000
#define GUN_BEFORE_AMMO 16

typedef struct {
    uint32_t down;
    int reload, across, along;
} hand_step;

static struct {
    hand_step *all;
    int first, count, reload, died, told;
} hands;

void nx_steps_open(int route);
int nx_steps_frame(void);
int nx_steps_begun(void);

static uint32_t hands_keys(const char *text)
{
    static const struct {
        char letter;
        int control;
    } names[] = {{'w', FORWARD}, {'s', BACK}, {'a', LEFT}, {'d', RIGHT}, {'j', JUMP}, {'u', USE}, {'k', KICK}, {'h', HEAL}, {'r', RUN}, {'c', DUCK}, {'f', FIRE}, {'g', ALT},
                 {'4', GUNS}, {'3', GUNS + 1}, {'2', GUNS + 2}, {'7', GUNS + 3}, {'6', GUNS + 4}};
    uint32_t down = 0;
    for (; *text; ++text)
        for (size_t i = 0; i < NX_COUNT(names); ++i)
            if (*text == names[i].letter)
                down |= 1u << names[i].control;
    return down;
}

static void hands_open(void)
{
    unsigned char *data;
    size_t len;
    memset(&hands, 0, sizeof hands);
    hands.all = calloc(HANDS_MOST, sizeof *hands.all);
    if (!hands.all || !nx_file_read(HANDS, 1 << 21, &data, &len))
        return;
    char *text = calloc(1, len + 1);
    if (text)
        memcpy(text, data, len);
    free(data);
    if (!text)
        return;
    for (char *line = strtok(text, "\r\n"); line && hands.count < HANDS_MOST; line = strtok(NULL, "\r\n")) {
        hand_step h = {0};
        char *keys, *end;
        if (!strcmp(line, "fast")) {
            hurry(1);
            continue;
        }
        const int step = (int)strtod(line, &keys);
        keys += strspn(keys, " ");
        end = keys + strcspn(keys, " ");
        if (keys == line || !*end)
            continue;
        *end++ = 0;
        h.across = (int)strtod(end, &end);
        h.along = (int)strtod(end, &end);
        if (!hands.count)
            hands.first = step;
        if (step != hands.first + hands.count) {
            nx_log("hands: step %d is out of order", step);
            break;
        }
        h.down = hands_keys(keys);
        h.reload = strchr(keys, 'l') != NULL;
        hands.all[hands.count++] = h;
    }
    free(text);
    nx_log("hands: %d steps from step %d", hands.count, hands.first);
}

enum { TABLE_WORDS = 257, COVERED_MOST = 16, SHEETS_MOST = 4 };
static struct {
    struct {
        uint8_t *ent;
        uint32_t table[TABLE_WORDS];
        int sheet;
    } covered[COVERED_MOST];
    struct {
        float corner[4][3];
        int wide, tall, from;
        GLuint picture;
    } sheet[SHEETS_MOST];
    int count, sheets;
    unsigned char *cloth;
    size_t len;
} curtain;

#define GL_CALL(result, name, ...) \
    static result(APIENTRY *name)(__VA_ARGS__); \
    if (!name && !(name = (result(APIENTRY *)(__VA_ARGS__))(uintptr_t)GetProcAddress(GetModuleHandleW(L"opengl32.dll"), "gl" #name))) \
    return

static void __thiscall curtain_draw(uint8_t *ent)
{
    GL_CALL(void, PushAttrib, GLbitfield);
    GL_CALL(void, PopAttrib, void);
    GL_CALL(void, Enable, GLenum);
    GL_CALL(void, Disable, GLenum);
    GL_CALL(void, GenTextures, GLsizei, GLuint *);
    GL_CALL(void, BindTexture, GLenum, GLuint);
    GL_CALL(void, TexParameteri, GLenum, GLenum, GLint);
    GL_CALL(void, TexImage2D, GLenum, GLint, GLint, GLsizei, GLsizei, GLint, GLenum, GLenum, const void *);
    GL_CALL(void, Color4f, GLfloat, GLfloat, GLfloat, GLfloat);
    GL_CALL(void, Begin, GLenum);
    GL_CALL(void, TexCoord2f, GLfloat, GLfloat);
    GL_CALL(void, Vertex3fv, const GLfloat *);
    GL_CALL(void, End, void);
    int which = -1;
    for (int i = 0; i < curtain.count; ++i)
        if (curtain.covered[i].ent == ent)
            which = curtain.covered[i].sheet;
    if (which < 0 || which >= curtain.sheets)
        return;
    PushAttrib(GL_ENABLE_BIT | GL_TEXTURE_BIT | GL_CURRENT_BIT);
    if (!curtain.sheet[which].picture) {
        GenTextures(1, &curtain.sheet[which].picture);
        BindTexture(GL_TEXTURE_2D, curtain.sheet[which].picture);
        TexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        TexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        TexImage2D(GL_TEXTURE_2D, 0, GL_RGB, curtain.sheet[which].wide, curtain.sheet[which].tall, 0, GL_RGB, GL_UNSIGNED_BYTE, curtain.cloth + curtain.sheet[which].from);
    }
    BindTexture(GL_TEXTURE_2D, curtain.sheet[which].picture);
    Enable(GL_TEXTURE_2D);
    Disable(GL_LIGHTING);
    Disable(GL_FOG);
    Disable(GL_BLEND);
    Disable(GL_ALPHA_TEST);
    Disable(GL_CULL_FACE);
    Color4f(1, 1, 1, 1);
    Begin(GL_QUADS);
    for (int i = 0; i < 4; ++i) {
        TexCoord2f(i == 1 || i == 2, i > 1);
        Vertex3fv(curtain.sheet[which].corner[i]);
    }
    End();
    PopAttrib();
}

static void curtain_cover(vec place, float reach, int sheet)
{
    const uint32_t slot = 1 + nx_addr_of("vt.draw") / 4;
    const size_t n = nx.api.find(nx.api.ctx, "*", all, NX_COUNT(all));
    for (size_t i = 0; i < n && curtain.count < COVERED_MOST; ++i) {
        float p[3];
        uint64_t ptr = 0;
        uint32_t was, mine = (uint32_t)(uintptr_t)(curtain.covered[curtain.count].table + 1);
        const char *kind = nx.api.ent_kind(nx.api.ctx, all[i].index);
        if (!kind || !strncmp(kind, "xWater", 6) || !nx.api.ent_pos(nx.api.ctx, all[i].index, p) || hypotf(flat(sub((vec){p[0], p[1], p[2]}, place)), p[1] - place.y) > reach || nx_game_call("ent.by_id", &all[i].index, 1, &ptr) || !ptr)
            continue;
        uint8_t *ent = (uint8_t *)(uintptr_t)(uint32_t)ptr;
        memcpy(&was, ent, 4);
        if (slot >= TABLE_WORDS || !nx_mem_readable((const void *)(uintptr_t)(was - 4), TABLE_WORDS * 4))
            continue;
        nx_log("hands: %s %u is not drawn", kind, (unsigned)all[i].index);
        curtain.covered[curtain.count].ent = ent;
        curtain.covered[curtain.count].sheet = sheet;
        memcpy(curtain.covered[curtain.count].table, (const void *)(uintptr_t)(was - 4), TABLE_WORDS * 4);
        curtain.covered[curtain.count++].table[slot] = (uint32_t)(uintptr_t)curtain_draw;
        memcpy(ent, &mine, 4);
    }
}

static void curtain_hang(void)
{
    unsigned char *data;
    size_t len;
    int from = 0;
    if (!nx_file_read(CURTAIN, 1 << 14, &data, &len))
        return;
    char *text = calloc(1, len + 1), *at = text;
    if (text)
        memcpy(text, data, len);
    free(data);
    if (!text || !nx_file_read(CLOTH, 1 << 22, &curtain.cloth, &curtain.len))
        curtain.len = 0;
    while (at && (at = strstr(at, "cover"))) {
        float v[18];
        at += 5;
        for (size_t i = 0; i < NX_COUNT(v); ++i)
            v[i] = strtof(at, &at);
        const int wide = (int)v[16], tall = (int)v[17], fits = curtain.sheets < SHEETS_MOST && wide > 0 && wide % 4 == 0 && tall > 0 && (size_t)(from + wide * tall * 3) <= curtain.len;
        curtain_cover((vec){v[0], v[1], v[2]}, v[3], fits ? curtain.sheets : -1);
        if (!fits)
            continue;
        memcpy(curtain.sheet[curtain.sheets].corner, v + 4, 48);
        curtain.sheet[curtain.sheets].wide = wide;
        curtain.sheet[curtain.sheets].tall = tall;
        curtain.sheet[curtain.sheets++].from = from;
        from += wide * tall * 3;
    }
    free(text);
}

static void hands_reload(int down)
{
    if (down == hands.reload)
        return;
    hands.reload = down;
    tell(down ? WM_KEYDOWN : WM_KEYUP, 'R', (LPARAM)(1 | MapVirtualKeyA('R', 0) << 16 | (down ? 0u : 0xC0000000u)));
}

static int hands_step(int step)
{
    const int at = step - hands.first;
    if (at < 0)
        return 1;
    if (at >= hands.count) {
        hands_reload(0);
        release();
        return 0;
    }
    const hand_step *h = &hands.all[at];
    for (int i = 0; i < CONTROLS; ++i)
        press(i, h->down >> i & 1);
    hands_reload(h->reload);
    cursor.x += h->across;
    cursor.y += h->along;
    return 1;
}

static void tell_state(int step, int ends)
{
    static char text[1 << 16];
    static int used;
    const int gun = *(const int *)(uintptr_t)(nx_addr_of("player.ammo") - GUN_BEFORE_AMMO);
    used += snprintf(text + used, sizeof text - (size_t)used, "%d %.2f %.2f %.2f %.5f %.5f %.0f %.0f %d %d %d %d %d", step, (double)run.at.x, (double)run.at.y, (double)run.at.z,
                     (double)decimal("player.yaw"), (double)decimal("player.pitch"), (double)run.health, (double)decimal("player.armour"), gun, number("player.loaded", 0), number("player.ammo", 3),
                     number("player.loaded", 4), number("player.ammo", 4));
    const size_t n = nx.api.find(nx.api.ctx, "*", all, NX_COUNT(all));
    for (size_t i = 0; i < n && used < (int)sizeof text - 200; ++i) {
        double hp = 0;
        vec at;
        if (!living(all[i].index, &at, &hp) || flat(sub(at, run.at)) > TOLD_WITHIN)
            continue;
        used += snprintf(text + used, sizeof text - (size_t)used, " | %u %s %.0f %.0f %.0f %.0f %d", (unsigned)all[i].index, nx.api.ent_kind(nx.api.ctx, all[i].index), (double)at.x, (double)at.y,
                         (double)at.z, hp, visible(at));
    }
    text[used++] = '\n';
    if (ends || used > (int)sizeof text / 2) {
        nx_file_write(STATE, text, (size_t)used, hands.told++ > 0);
        used = 0;
    }
}

void nx_steps_open(int route)
{
    steps_open(route);
    hands_open();
}

int nx_steps_begun(void) { return run.last > 0; }

int nx_steps_frame(void)
{
    const int before = run.last;
    every_step();
    watch();
    if (run.last == before || !run.last)
        return !hands.died;
    if (!before)
        curtain_hang();
    const int goes = hands_step(run.last) && run.health > 0;
    tell_state(run.last, !goes || number("level.end", 0));
    if (run.health <= 0 && !hands.died++)
        nx_log("hands: he dies at step %d", run.last);
    return goes;
}
