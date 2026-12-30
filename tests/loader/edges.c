#include "mod_coop_state.h"
#include "mod_coop_view.h"

#include <assert.h>
#include <stdio.h>
#include <stdlib.h>

enum { SCREEN, DRAW_TEXT, DRAW_RECT, MESSAGE, NENTRIES };
enum { ME = NX_NET_HOST_ID, GUESTS = 8, BOXES = 512 };
typedef struct {
    double left, top, right, bottom;
    char text[NX_LUAU_UI_TEXT_MAX + 1];
    int of_the_game;
} box;

static const int entry[NENTRIES] = {1, 1, 1, 1};
static int32_t window[2];
static int in_map = 1, state = NX_NET_HOSTING, nboxes;
static box boxes[BOXES];
static uint64_t now = 1000000;
static const char *name;
static float turn_to[16], lens[16], eye[3];
static uint64_t in_sight = 1;

nx_runtime nx;
static nx_ctx run;
coop_session coop;
person people[NX_NET_PEERS_MAX + 1];

static int nx_test_data(int e, void *out, size_t len)
{
    assert(e == SCREEN && len == sizeof window);
    memcpy(out, window, len);
    return 1;
}
#define data nx_test_data

int nx_main_thread(void) { return 1; }
void nx_read_lock(void) {}
void nx_read_unlock(void) {}
static void lock_messages(void) {}
static void unlock_messages(void) {}
static float plate_alpha, moved[2];
static int engine_rect_begin(const float rgba[4], const float shift[2])
{
    memcpy(moved, shift, sizeof moved);
    if (rgba[0] == 0)
        plate_alpha = rgba[3];
    return rgba[3] >= 0;
}
static void engine_rect_end(void) {}

int nx_game_call(const char *id, const uint32_t *a, unsigned n, uint64_t *ret)
{
    float quad[4];
    if (!strcmp(id, "world.sight")) {
        assert(n == 6);
        *ret = in_sight;
        return 0;
    }
    assert(!strcmp(id, "ui.draw_rect") && n == 8 && nboxes < BOXES);
    memcpy(quad, a, sizeof quad);
    assert(quad[0] == roundf(quad[0]) && quad[1] == roundf(quad[1]));
    quad[0] += moved[0];
    quad[1] += moved[1];
    boxes[nboxes++] = (box){quad[0], quad[1], quad[0] + quad[2], quad[1] + quad[3], "", 0};
    return 0;
}

static int string_call(int e, uint32_t *args, unsigned at, unsigned n, const char *s, size_t len, uint64_t *ret)
{
    box *b = &boxes[nboxes];
    (void)ret;
    assert(nboxes < BOXES && len < sizeof b->text);
    memcpy(b->text, s, len);
    b->text[len] = 0;
    b->of_the_game = 0;
    ++nboxes;
    if (e == MESSAGE) {
        assert(!at && n == 7);
        return 1;
    }
    assert(e == DRAW_TEXT && at == 2 && n == 14);
    double x = (int32_t)args[0], y = (int32_t)args[1], size = (int32_t)args[9];
    b->left = x - 0.075 * size + nx_text_width(s, strspn(b->text, " "), (int)size);
    int tall = strpbrk(b->text, "{}[]()|$@") != NULL;
    b->top = tall ? y - size / 6 : y;
    b->right = x + nx_text_width(s, len, (int)size) + 2;
    b->bottom = y + (tall ? 1.405 : 1.36) * size + 2;
    return 1;
}

static int32_t game_state, level_end;
#include "engine_ui.inc"

uint32_t nx_addr_of(const char *id)
{
    const void *at = !strcmp(id, "ui.screen")         ? (const void *)window
                     : !strcmp(id, "view.matrix")     ? (const void *)turn_to
                     : !strcmp(id, "view.projection") ? (const void *)lens
                     : !strcmp(id, "view.place")      ? (const void *)eye
                     : !strcmp(id, "game.state")      ? (const void *)&game_state
                     : !strcmp(id, "level.end")       ? (const void *)&level_end
                                                      : NULL;
    return (uint32_t)(uintptr_t)at;
}
void *nx_engine_gd_global(uint32_t p, uint32_t n, int write)
{
    assert(n && !write);
    return (void *)(uintptr_t)p;
}

nx_net_state nx_net_state_get(const nx_net *n) { return n ? (nx_net_state)state : NX_NET_NONE; }
uint64_t nx_net_now_ms(void) { return now; }
int nx_net_peers(const nx_net *n, nx_net_peer *out, int max)
{
    assert(n && max == NX_NET_PEERS_MAX);
    for (int i = 0; i < coop.count; ++i) {
        out[i] = (nx_net_peer){.id = i + 1};
        strcpy(out[i].name, name);
        out[i].known = i % 2;
    }
    return coop.count;
}
static const char *campaign = "ember_station";
const char *nx_registry_active_mod(const nx_registry *r)
{
    (void)r;
    return campaign;
}
static int exit_says;
int coop_lift_hangs(void) { return 0; }
int nx_coop_exit_line(char *out, size_t cap)
{
    char who[64];
    snprintf(who, sizeof who, "%s", name);
    nx_text_cut(who, 14, 200);
    snprintf(out, cap, exit_says ? "You are at the exit. Waiting for %s: 60 s." : "", who);
    return exit_says == 2;
}
int coop_me(void) { return ME; }
int coop_here(int id) { return !people[id].mood && people[id].flags & PRESENT; }
uint32_t coop_mood(int id) { return people[id].mood; }
float coop_apart(const float a[3], const float b[3])
{
    float x = a[0] - b[0], y = a[1] - b[1], z = a[2] - b[2];
    return x * x + y * y + z * z;
}
int coop_local_player(nx_actor *out)
{
    *out = (nx_actor){0};
    return 1;
}
static int look(void *user, uint32_t i, float out[3])
{
    (void)user, (void)i;
    out[0] = out[1] = out[2] = 0;
    return 1;
}

static void inside(void)
{
    double w = nx_screen_width(window), left = 320 - w / 2 + 1, right = 320 + w / 2 - 1;
    assert(nboxes);
    for (int i = 0; i < nboxes; ++i)
        if (boxes[i].left < left || boxes[i].right > right || boxes[i].top < 1 || boxes[i].bottom > 479) {
            fprintf(stderr, "%dx%d: \"%s\" leaves the screen: %.1f %.1f %.1f %.1f in %.1f..%.1f\n", window[0], window[1],
                    boxes[i].text, boxes[i].left, boxes[i].top, boxes[i].right, boxes[i].bottom, left, right);
            abort();
        }
}

static void apart(double slack)
{
    for (int i = 0; i < nboxes; ++i)
        for (int j = 0; j < i; ++j)
            if (*boxes[i].text && *boxes[j].text && !(boxes[i].of_the_game && boxes[j].of_the_game) &&
                boxes[i].left < boxes[j].right && boxes[j].left < boxes[i].right &&
                boxes[i].top + slack < boxes[j].bottom && boxes[j].top + slack < boxes[i].bottom) {
                fprintf(stderr, "%dx%d: \"%s\" (%.0f %.0f %.0f %.0f) lies over \"%s\" (%.0f %.0f %.0f %.0f)\n", window[0], window[1],
                        boxes[i].text, boxes[i].left, boxes[i].top, boxes[i].right, boxes[i].bottom, boxes[j].text, boxes[j].left,
                        boxes[j].top, boxes[j].right, boxes[j].bottom);
                abort();
            }
}

static void displays_of_the_game(void)
{
    assert(nboxes + 8 <= BOXES);
    double w = nx_screen_width(window), left = 320 - w / 2, right = 320 + w / 2;
    static const box middle[] = {{320, 25, 320, 42, "boss", 1}, {78, 43, 540, 84, "weapons", 1}, {240, 416, 400, 435, "use", 1}};
    boxes[nboxes++] = (box){left, 3, left + 230, 103, "messages of the game", 1};
    boxes[nboxes++] = (box){left + 5, 380, left + 131, 475, "armour and health", 1};
    boxes[nboxes++] = (box){left + 14, 343, left + 65, 371, "keys", 1};
    boxes[nboxes++] = (box){right - 95, 24, right - 14, 116, "scuba mask", 1};
    boxes[nboxes++] = (box){right - 100, 411, right - 3, 479, "ammunition", 1};
    memcpy(boxes + nboxes, middle, sizeof middle);
    nboxes += NX_COUNT(middle);
}

static int mod_draws;

static void draw(void)
{
    nboxes = 0;
    if (mod_draws) {
        nx_ui_text_seen = nx_coop_text_seen;
        ui_text(NULL, 0.5f, 0.42f, "You reached wave 7 of 12", 24, 0.05f, 0xffffffff, NX_GAME_ALIGN_CENTER);
        ui_text(NULL, 0.5f, 0.49f, "Press fire to come back", 23, 0.03f, 0xffffffff, NX_GAME_ALIGN_CENTER);
        nx_ui_text_seen = NULL;
    }
    nx_coop_draw();
}

static void every_place(void)
{
    static const float at[] = {0, 0.02f, 0.5f, 0.98f, 1};
    static const float sizes[] = {0.01f, 0.018f, 0.03f, 0.1f, 0.2f};
    char wide[NX_LUAU_UI_TEXT_MAX + 1], words[NX_LUAU_UI_TEXT_MAX + 1] = "";
    memset(wide, 'W', NX_LUAU_UI_TEXT_MAX);
    wide[NX_LUAU_UI_TEXT_MAX] = 0;
    while (strlen(words) + 5 < sizeof words)
        strcat(words, "jWy{ ");
    const char *const texts[] = {"j", "The last letter, please", "WWWWWWWWWWWWWWWWWWWWWWWW: 1023 health", wide, words};
    for (size_t t = 0; t < NX_COUNT(texts); ++t)
        for (size_t s = 0; s < NX_COUNT(sizes); ++s)
            for (size_t x = 0; x < NX_COUNT(at); ++x)
                for (size_t y = 0; y < NX_COUNT(at); ++y)
                    for (int align = 0; align < 3; ++align) {
                        size_t letters = 0, drawn = 0;
                        nboxes = 0;
                        ui_text(NULL, at[x], at[y], texts[t], strlen(texts[t]), sizes[s], 0xffffffff, align);
                        inside();
                        apart(3 + 0.3 * 480 * sizes[s]);
                        for (const char *p = texts[t]; *p; ++p)
                            letters += *p != ' ';
                        for (int i = 0; i < nboxes; ++i)
                            for (const char *p = boxes[i].text; *p; ++p)
                                drawn += *p != ' ';
                        assert(drawn == letters);
                    }
    nboxes = 0;
    ui_text(NULL, -0.5f, 0.5f, "on its way in", 13, 0.03f, 0xffffffff, NX_GAME_ALIGN_LEFT);
    assert(nboxes == 1 && boxes[0].right < 320 - nx_screen_width(window) / 2 + 10);
    nboxes = 0;
    ui_rect(NULL, 0, 0, 1, 1, 0xff);
    assert(fabs(boxes[0].left - 320 + nx_screen_width(window) / 2) < 0.01 && boxes[0].bottom == 480 &&
           fabs(boxes[0].right - 320 - nx_screen_width(window) / 2) < 0.01);
}

static int called(const char *who)
{
    char first[64];
    int n = 0;
    snprintf(first, sizeof first, "%s", who);
    nx_text_cut(first, 11, 140);
    for (int i = 0; i < nboxes; ++i)
        n += !strncmp(boxes[i].text, first, strlen(first));
    return n;
}

static void crowd(void)
{
    coop.count = NX_NET_PEERS_MAX;
    for (int id = 1; id <= coop.count; ++id) {
        people[id] = (person){.hp = 200, .spoke = now, .body = {.gen = 1}, .flags = PRESENT | ALIVE};
        people[id].shown[2] = 9000;
        for (int j = 1; j < id; ++j)
            assert(coop_colour(id) != coop_colour(j));
    }
    for (int i = 0; i < coop.count - 1; i += LIST_ROWS) {
        coop.scroll = i;
        draw();
        assert(called(name) == (i + LIST_ROWS < coop.count ? LIST_ROWS : coop.count - 1 - i) + 3);
        inside();
        apart(2.1);
    }
    coop.scroll = 0;
    people[25].shown[2] = -9000;
    draw();
    assert(called(name) == LIST_ROWS + 4);
    for (int i = 1; i <= coop.count; ++i)
        people[i].shown[2] = -600;
    draw();
    assert(called(name) == LIST_ROWS + 3);
    inside();
    apart(2.1);
    memset(people, 0, sizeof people);
    coop.count = GUESTS;
}

static void eight_players(void)
{
    static const unsigned flags[] = {PRESENT | ALIVE, PRESENT | ALIVE | PAUSED, PRESENT, PRESENT | ALIVE | FINISHED};
    static const float around[][3] = {{-9000, 0, 10}, {9000, 0, 10}, {0, 0, 31000}};
    for (int side = 0; side < 3; ++side)
        for (int mood = 0; mood < 6; ++mood) {
            for (int id = 1; id <= GUESTS; ++id) {
                person *p = &people[id];
                *p = (person){.hp = 1023, .spoke = now, .body = {.gen = 1}};
                p->flags = mood < 4 ? flags[mood] : 0;
                p->mood = mood == 4 ? SILENT : mood == 5 ? AWAY : 0;
                memcpy(p->shown, around[side], sizeof p->shown);
            }
            draw();
            assert(called(name) == LIST_ROWS + (mood < 4 ? 3 : 0));
            inside();
            displays_of_the_game();
            apart(2.1);
        }
}

static void everywhere(void)
{
    static const float reach[] = {30, 150, 600, 2500};
    for (int spread = 0; spread < 2; ++spread)
        for (size_t d = 0; d < NX_COUNT(reach); ++d)
            for (int round = 0; round < 24; ++round)
                for (int up = -4; up <= 4; ++up) {
                    for (int id = 1; id <= GUESTS; ++id) {
                        float a = 0.2618f * (float)round + (float)(spread * id) * 0.07f, b = 0.35f * (float)up;
                        people[id] = (person){.hp = (unsigned)(30 * id), .spoke = now, .body = {.gen = 1}, .flags = PRESENT | ALIVE};
                        people[id].shown[0] = reach[d] * cosf(b) * sinf(a);
                        people[id].shown[1] = reach[d] * sinf(b);
                        people[id].shown[2] = -reach[d] * cosf(b) * cosf(a);
                    }
                    coop.now += 16;
                    draw();
                    inside();
                    apart(2.1);
                    assert(called(name) >= LIST_ROWS && called(name) <= LIST_ROWS + 6);
                }
}

static void look_at(float yaw, float pitch, float tall)
{
    float cy = cosf(yaw), sy = sinf(yaw), cp = cosf(pitch), sp = sinf(pitch), f = 1 / tanf(tall / 2);
    float rows[3][3] = {{cy, 0, -sy}, {sy * sp, cp, cy * sp}, {sy * cp, -sp, cy * cp}};
    memset(turn_to, 0, sizeof turn_to);
    memset(lens, 0, sizeof lens);
    for (int row = 0; row < 3; ++row) {
        for (int k = 0; k < 3; ++k)
            turn_to[4 * k + row] = rows[row][k];
        turn_to[12 + row] = -(rows[row][0] * eye[0] + rows[row][1] * eye[1] + rows[row][2] * eye[2]);
    }
    turn_to[15] = 1;
    lens[0] = f * (float)window[1] / (float)window[0];
    lens[5] = f;
    lens[10] = -1.0002f;
    lens[11] = -1;
    lens[14] = -8;
}

static void points(void)
{
    static const float yaws[] = {0, 0.7f, 2.9f, -1.6f}, pitches[] = {0, 0.6f, -1.1f}, talls[] = {0.5f, 1.2f, 1.7f};
    for (int c = 0; c < 36; ++c) {
        float yaw = yaws[c % 4], pitch = pitches[c / 4 % 3], tall = talls[c / 12], out[2];
        coop_view v;
        eye[0] = 100, eye[1] = -50, eye[2] = 700;
        look_at(yaw, pitch, tall);
        memcpy(v.view, turn_to, sizeof turn_to);
        memcpy(v.lens, lens, sizeof lens);
        float ahead[3] = {-sinf(yaw) * cosf(pitch), sinf(pitch), -cosf(yaw) * cosf(pitch)}, right[3] = {cosf(yaw), 0, -sinf(yaw)};
        float over[3] = {right[1] * ahead[2] - right[2] * ahead[1], right[2] * ahead[0] - right[0] * ahead[2],
                         right[0] * ahead[1] - right[1] * ahead[0]};
        for (int i = 0; i < 9; ++i) {
            float px = (float)(i % 3 - 1) * 0.8f, py = (float)(i / 3 - 1) * 0.8f, far = 40 + 300 * (float)i, at[3], along;
            float half = tanf(tall / 2), wide = half * (float)window[0] / (float)window[1];
            for (int k = 0; k < 3; ++k)
                at[k] = eye[k] + far * (ahead[k] + px * wide * right[k] + py * half * over[k]);
            assert(fabsf(coop_view_point(&v, at, out) - far) < 0.01f * far);
            assert(fabsf(out[0] - (0.5f + px / 2)) * (float)window[0] < 1 && fabsf(out[1] - (0.5f - py / 2)) * (float)window[1] < 1);
            assert(fabsf(coop_view_size(&v, 100, far) - 100 / (far * half) * 240) < 0.1f);
            for (int k = 0; k < 3; ++k)
                at[k] = eye[k] - far * ahead[k] + far * 2 * right[k] * (i % 2 ? 1 : -1);
            assert(coop_view_point(&v, at, out) <= 0);
            if (fabsf(pitch) < 0.1f)
                assert(coop_view_side(&v, at, COOP_HERE, &along) == (i % 2 ? COOP_RIGHT : COOP_LEFT) && along >= 0 && along <= 1);
        }
        for (int i = -1; i <= 1; i += 2) {
            float at[3], along;
            int side = COOP_HERE, changes = 0;
            for (int step = 0; step < 200; ++step) {
                float a = yaw + 3.14159265f + 0.0005f * (float)(step * (step % 2 ? 1 : -1));
                at[0] = eye[0] - sinf(a) * 500;
                at[1] = eye[1];
                at[2] = eye[2] - cosf(a) * 500;
                int next = coop_view_side(&v, at, side, &along);
                changes += side != COOP_HERE && next != side;
                side = next;
            }
            assert(changes == 0 || fabsf(pitch) > 0.1f);
        }
    }
    eye[0] = eye[1] = eye[2] = 0;
    look_at(0, 0, 1.2f);
}

static void behind_a_wall(void)
{
    for (int id = 1; id <= GUESTS; ++id) {
        people[id] = (person){.hp = 200, .spoke = now, .body = {.gen = 1}, .flags = PRESENT | ALIVE};
        people[id].shown[0] = (float)(120 * id - 540);
        people[id].shown[2] = -900;
    }
    static const int blinks[] = {1, 0, 1, 1, 0, 1, 0, 1};
    float strong = 0, last_seen = 0;
    for (int i = 0; i < 300; ++i) {
        in_sight = i < 100 ? 1 : i < 200 ? (uint64_t)blinks[i / 3 % 8] : 0;
        coop.now += 16;
        draw();
        float now_seen = plate_alpha;
        assert(!i || fabsf(now_seen - last_seen) < 0.2f || i < 12);
        last_seen = now_seen;
        if (i == 99)
            strong = now_seen;
        if (i >= 100 && i < 200)
            assert(now_seen > 0.9f * strong);
    }
    assert(last_seen < 0.5f * strong && last_seen > 0.2f * strong);
    in_sight = 1;
}

static void on_a_plate(void)
{
    const box *plate = boxes, *b = boxes + 1;
    assert(!*plate->text && *b->text);
    for (; b < boxes + nboxes && *b->text; ++b)
        assert(b->left >= plate->left && b->right <= plate->right && b->top >= plate->top && b->bottom <= plate->bottom);
}

static void news(void)
{
    char longest[320];
    memset(longest, 'W', sizeof longest - 1);
    longest[sizeof longest - 1] = 0;
    static const char *const said[] = {
        "WWWWWWWWWWWWWWWWWWWWWWWW joined.",
        "\"WWWWWWWWWWWWWWWWWWWWWWWW\" could not join: you have the same mods in another order. The other game has a button for it.",
        "\"WWWWWWWWWWWWWWWWWWWWWWWW\" could not join: you do not both have the same mods. The other game says who has to change what.",
        "\"WWWWWWWWWWWWWWWWWWWWWWWW\" could not join: you have Nextural 1.10.10-beta.10, the other one has 1.10.10-beta.10.",
        "\"WWWWWWWWWWWWWWWWWWWWWWWW\" could not join: you banned this player or somebody in that home. Look under Banned players.",
        "WWWWWWWWWWWWWWWWWWWWWWWW cannot follow you: you have different versions of Nextural, and each builds its own "
        "floors here. You both need the same version. Yours is 10.10.10.",
        "The host kicked you. To let you in again, the host opens Banned players on the Multiplayer page. You play alone "
        "now.",
        "You are in your friend's game, so you go back to its map. To play alone, open MODS, Multiplayer and Leave session.",
        "Session ended: you and the host have different versions of Nextural, and each builds its own floors here. You both "
        "need the same version. Yours is 10.10.10. You play alone now. To join again, open MODS, Multiplayer."};
    for (size_t i = 0; i < NX_COUNT(said); ++i) {
        size_t shown = 0, letters = 0;
        state = strstr(said[i], "You play alone") ? NX_NET_NONE : NX_NET_HOSTING;
        nx_coop_say(said[i]);
        draw();
        inside();
        char first[128];
        size_t len = strcspn(said[i], " ");
        snprintf(first, sizeof first, "%.*s", (int)len, said[i]);
        nx_text_cut(first, 11, 260);
        letters = strlen(first);
        for (const char *p = said[i] + len; *p; ++p)
            letters += *p != ' ';
        for (int j = 0; j < nboxes; ++j)
            for (const char *p = boxes[j].text; boxes[j].top > 230 && boxes[j].left > 60 && *p; ++p)
                shown += *p != ' ';
        assert(shown >= letters);
        on_a_plate();
        displays_of_the_game();
        apart(2.1);
    }
    state = NX_NET_NONE;
    nx_coop_say(longest);
    draw();
    inside();
    displays_of_the_game();
    apart(2.1);
    for (size_t i = 1; i < 5; ++i) {
        nx_coop_say(said[i]);
        level_end = 5;
        exit_says = 2;
        draw();
        inside();
        apart(2.1);
        for (int j = 0; j < nboxes; ++j)
            assert(boxes[j].top > 0.68 * 480 && (boxes[j].bottom < 0.83 * 480 || boxes[j].top > 0.92 * 480));
        exit_says = level_end = 0;
    }
    state = NX_NET_JOINED;
    nx_coop_say("");
    for (exit_says = 1; exit_says < 3; ++exit_says) {
        draw();
        assert(strstr(boxes[0].text, "You are at the exit.") || strstr(boxes[1].text, "You are at the exit."));
        inside();
        if (exit_says == 1)
            displays_of_the_game();
        apart(2.1);
    }
    exit_says = 0;
    run.in_level = 0;
    game_state = -50;
    draw();
    assert(nboxes == 2 && strstr(boxes[0].text, "Press Escape") && strstr(boxes[1].text, "you come along."));
    inside();
    apart(2.1);
    state = NX_NET_NONE;
    draw();
    assert(nboxes == 1 && strstr(boxes[0].text, "Press Escape"));
    campaign = NULL;
    draw();
    assert(!nboxes);
    campaign = "ember_station";
    game_state = 0;
    run.in_level = 1;
    state = NX_NET_HOSTING;
}

static int chat_lines(void)
{
    draw();
    inside();
    displays_of_the_game();
    apart(2.1);
    return called("line ");
}

static void chat(void)
{
    coop.chat = (coop_chat){.key = 'T', .count = CHAT_HISTORY, .typing = 1};
    memset(coop.chat.draft, 'W', COOP_CHAT_MAX);
    for (int i = 0; i < CHAT_HISTORY; ++i) {
        coop_chat_line *line = &coop.chat.lines[i];
        line->at = now;
        line->id = ME;
        strcpy(line->name, name);
        snprintf(line->text, sizeof line->text, "line %d", i);
    }
    assert(chat_lines() == CHAT_HISTORY);
    coop.chat.typing = 0;
    assert(chat_lines() == CHAT_RECENT);
    now += COOP_CHAT_MS - 1000;
    assert(chat_lines() == CHAT_RECENT);
    now += 1000;
    assert(!chat_lines());
    coop.chat.typing = 1;
    assert(chat_lines() == CHAT_HISTORY);
    coop.chat.count = 1;
    coop.chat.draft[0] = 0;
    memset(coop.chat.lines[0].text, 'W', COOP_CHAT_MAX);
    nx_coop_say("One player is waiting at the exit.");
    assert(!chat_lines());
    size_t letters = 0;
    int rows = 0;
    for (int i = 0; i < nboxes; ++i) {
        size_t n = strspn(boxes[i].text, "W");
        if (n > 1 && !boxes[i].text[n]) {
            ++rows;
            letters += n;
        }
    }
    assert(letters == COOP_CHAT_MAX && rows <= 3);
    coop.chat.count = CHAT_HISTORY;
    for (int i = 1; i < CHAT_HISTORY; ++i)
        coop.chat.lines[i] = coop.chat.lines[0];
    assert(!chat_lines() && coop.chat.older);
    mod_draws = 1;
    assert(!chat_lines() && coop.chat.older);
    mod_draws = 0;
    nx_coop_say("");
    coop.chat = (coop_chat){0};
}

static void game_messages(void)
{
    const char *line = "Not saved: the game cannot write to its save folder, and this line goes on for as long as a line may be.";
    char wide[NX_LUAU_UI_MESSAGE_MAX];
    memset(wide, 'W', sizeof wide);
    messages_enable(1);
    nboxes = map_steps = 0;
    ui_message(NULL, line, strlen(line));
    assert(!nboxes);
    map_steps = FADE_IN_STEPS;
    flush_messages();
    assert(nboxes == 2 && strlen(boxes[0].text) + 1 + strlen(boxes[1].text) == strlen(line));
    nboxes = 0;
    ui_message(NULL, wide, sizeof wide);
    assert(nboxes == 2 && strlen(boxes[0].text) == MESSAGE_LETTERS &&
           strlen(boxes[0].text) + strlen(boxes[1].text) == sizeof wide);
    nboxes = 0;
    ui_message(NULL, "", 0);
    assert(nboxes == 1);
}

int main(void)
{
    static const int32_t screens[][2] = {{640, 480}, {1024, 768}, {1280, 720}, {1920, 1080}, {2560, 1600}, {3440, 1440}, {1280, 1024}};
    static const double edges[][2] = {{-0.8, 640.8}, {-0.8, 640.8}, {-80.6, 720.6}, {-80.6, 720.6}, {-54, 694}, {-141.84, 781.84}, {0, 640}};
    nx.ctx = &run;
    run.in_level = 1;
    nx.api = (nx_game_api){.ui_text = ui_text, .ui_rect = ui_rect, .ent_ori = look};
    coop.net = (nx_net *)&coop;
    for (size_t i = 0; i < NX_COUNT(screens); ++i) {
        memcpy(window, screens[i], sizeof window);
        assert(ui_aspect(NULL) == (double)window[0] / window[1]);
        double w = nx_screen_width(window);
        assert(fabs(320 - w / 2 - edges[i][0]) < 0.01 && fabs(320 + w / 2 - edges[i][1]) < 0.01);
        every_place();
        static const char *const names[] = {"WWWWWWWWWWWWWWWWWWWWWWWW", "jjjjjjjjjjjjjjjjjjjjjjjj", "W", "Longest Name Of A Friend"};
        for (size_t n = 0; n < NX_COUNT(names); ++n) {
            name = names[n];
            points();
            for (mod_draws = n % 3 == 0; mod_draws >= 0; --mod_draws) {
                crowd();
                eight_players();
                everywhere();
            }
            mod_draws = 0;
            behind_a_wall();
            for (int id = 1; id <= GUESTS; ++id)
                people[id].shown[2] = 31000;
            news();
            chat();
        }
    }
    game_messages();
    puts("edges: every text stays on the screen at every size");
    return 0;
}
