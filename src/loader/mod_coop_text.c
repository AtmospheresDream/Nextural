#include "mod_coop_state.h"
#include "mod_coop_name.h"
#include "mod_coop_view.h"

enum { SAY_MS = 12000, LIST = 11, NAME = 140, NEWS = COOP_NEWS_SIZE, NEWS_WIDTH = 376, WORD = COOP_WORD_WIDTH };
static const float LIST_TOP = 0.26f, LIST_STEP = 0.034f, NEWS_END = 0.86f, NEWS_OVER = 0.79f, NEWS_STEP = 0.0345f;
enum { LOW = 50, FULL = 200, CHECKS = 3, EPISODE_OVER = -50 };
static const uint32_t NEWS_COLOUR = 0xffd070ff, PLATE = 0x0000008c, TROUGH = 0x000000a0;
static const float SMALL = 9.5f, LARGE = 15.5f, CROWDED = 12.5f, NAME_TALL = 21, OVER_HEAD = 8, POINTER = 12, METRE = 100;
static const float HIGHEST = 118, LOWEST = 372, FAINT = 0.38f;

static struct {
    float seen, lift, along;
    int free, doubt, side, looked, turn;
} marks[NX_NET_PEERS_MAX + 1];
static int order[NX_NET_PEERS_MAX];
static coop_box of_mods[32], taken[4 * NX_NET_PEERS_MAX + 10 + CHAT_HISTORY + NX_COUNT(of_mods)];
static int nof_mods, ntaken, listed;
void (*nx_ui_text_seen)(double left, double top, double wide, double tall);
static float width, pixels[2];

static uint64_t said_at;
static char said[320];
static int said_end;

void coop_news_round(void)
{
    if (said_end)
        said[0] = 0;
}

void nx_coop_say(const char *text)
{
    size_t n = 0;
    for (said[0] = 0; *(text += strspn(text, " ")) && n + 1 < sizeof said; n = strlen(said)) {
        char word[sizeof said];
        size_t len = strcspn(text, " ");
        snprintf(word, sizeof word, "%.*s", (int)len, text);
        nx_text_cut(word, NEWS, WORD);
        snprintf(said + n, sizeof said - n, "%s%.*s", n ? " " : "", (int)(sizeof said - n - 2), word);
        text += len;
    }
    said_at = nx_net_now_ms();
    said_end = 0;
}

static nx_net_peer names[NX_NET_PEERS_MAX + 1];

static void read_names(void)
{
    nx_net_peer list[NX_NET_PEERS_MAX];
    int n = nx_net_peers(coop.net, list, NX_NET_PEERS_MAX);
    memset(names, 0, sizeof names);
    for (int i = 0; i < n; ++i) {
        nx_text_cut(list[i].name, LIST, NAME);
        names[list[i].id] = list[i];
    }
}

static const char *name_and_proof(int id, int *proven)
{
    *proven = names[id].known;
    return names[id].id ? names[id].name : "Player";
}

const char *coop_name_of(int id)
{
    static nx_net_peer list[NX_NET_PEERS_MAX];
    int n = nx_net_peers(coop.net, list, NX_NET_PEERS_MAX);
    for (int i = 0; i < n; ++i)
        if (list[i].id == id)
            return list[i].name;
    return "Player";
}

void coop_text_left(int id) { memset(&marks[id], 0, sizeof marks[id]); }

void coop_say_ended(const char *name)
{
    char line[NX_NET_PEER_NAME_MAX + 32];
    coop_line_name who;
    snprintf(line, sizeof line, "%s ended the level.", coop_sentence_name(who, name, 0));
    nx_coop_say(line);
    said_end = 1;
}

void coop_say(float x, float y, float size, uint32_t color, int align, const char *text)
{
    nx.api.ui_text(nx.api.ctx, x, y, text, strlen(text), size, color, align);
}

uint32_t coop_colour(int id)
{
    static const uint32_t colours[NX_NET_PEERS_MAX] = {
        0xffb81c, 0x3fc4ff, 0x7be33c, 0xff72b6, 0xb08cff, 0xff6a3a, 0x2ee6c0, 0xf4f4f4,
        0xf05664, 0x9beaff, 0xffe64a, 0x7196ff, 0xf99854, 0x6af699, 0xe392ff, 0xb7e957,
        0xff92a1, 0x0042e1f4, 0xf2c990, 0x9ba4ff, 0x004bc877, 0xff58ed, 0xfff3b8, 0x0048a6cb, 0xff896f};
    return id < 1 || id > NX_NET_PEERS_MAX ? 0xffffff : colours[id - 1];
}

static uint32_t tone(uint32_t rgb, float seen) { return rgb << 8 | (uint32_t)lroundf(255 * fminf(1, seen)); }

static uint32_t weaker(uint32_t rgba, float seen)
{
    return (rgba & 0xffffff00) | (uint32_t)lroundf((float)(rgba & 255) * fminf(1, seen));
}

static void block(float x, float y, float w, float h, uint32_t rgba)
{
    float across = pixels[0] / width, down = pixels[1] / 480;
    float left = roundf(x * across), right = roundf((x + w) * across), top = roundf(y * down), end = roundf((y + h) * down);
    if (right > left && end > top)
        nx.api.ui_rect(nx.api.ctx, left / pixels[0], top / pixels[1], (right - left) / pixels[0], (end - top) / pixels[1], rgba);
}

static void write_at(float x, float y, float size, uint32_t rgba, const char *text)
{
    coop_say(x / width, y / 480, size / 480, rgba, NX_GAME_ALIGN_LEFT, text);
}

static void take(coop_box b)
{
    if (ntaken < (int)NX_COUNT(taken))
        taken[ntaken++] = b;
}

void nx_coop_text_seen(double left, double top, double wide, double tall)
{
    if (nof_mods < (int)NX_COUNT(of_mods))
        of_mods[nof_mods++] = (coop_box){(float)left - 320, (float)top, (float)wide, (float)tall};
}

static void take_text_of_mods(void)
{
    for (int i = 0; i < nof_mods; ++i) {
        of_mods[i].x += width / 2;
        take(of_mods[i]);
    }
    nof_mods = 0;
}

enum { CHAT_BOTTOM = 337, CHAT_TOP = 106, CHAT_SIZE = 11, CHAT_FADE = 2000, CHAT_LEFT = 8, CHAT_PAD = 5 };

typedef struct {
    char who[NX_NET_PEER_NAME_MAX + 2], row[3][COOP_CHAT_MAX + 1];
    int size, count, step, prefix;
    coop_box box;
} chat_rows;

static float chat_fade(uint64_t age)
{
    return age >= COOP_CHAT_MS ? 0 : fminf(1, (COOP_CHAT_MS - (float)age) / CHAT_FADE);
}

static int chat_place(coop_box *box, float bottom)
{
    box->x = CHAT_LEFT;
    box->y = bottom - box->h;
    for (int i = 0; i < ntaken; ++i)
        if (!coop_view_free(box, &taken[i], 1)) {
            box->y = taken[i].y - box->h - 2;
            i = -1;
        }
    float top = CHAT_TOP;
    if (box->w > width - 265)
        for (int id = 1; id <= NX_NET_PEERS_MAX && top < CHAT_TOP + LIST_ROWS * POINTER; ++id)
            if (people[id].spoke && id != coop_me())
                top += POINTER;
    return box->y >= top;
}

static float chat_prompt(coop_chat *chat, uint64_t now)
{
    char hint[24];
    snprintf(hint, sizeof hint, "Press %c to chat.", chat->key);
    if (!chat->hinted) {
        chat->hinted = 1;
        chat->hint_at = now;
    }
    float seen = chat->typing ? 1 : chat_fade(now - chat->hint_at);
    if (!seen)
        return CHAT_BOTTOM;
    const char *label = chat->typing ? "Say: " : hint;
    float prefix = (float)nx_text_width(label, strlen(label), CHAT_SIZE) + 4;
    coop_box box = {0, 0, chat->typing ? floorf(width * 0.4f) : prefix + 2 * CHAT_PAD, 21};
    if (!chat_place(&box, CHAT_BOTTOM))
        return CHAT_BOTTOM;
    take(box);
    block(box.x, box.y, box.w, box.h, weaker(chat->typing ? TROUGH : PLATE, seen));
    float x = box.x + CHAT_PAD, y = box.y + 2;
    write_at(x, y, CHAT_SIZE, weaker(NEWS_COLOUR, seen), label);
    if (chat->typing) {
        const char *pages = chat->older ? (chat->offset ? "PgUp PgDn" : "PgUp") : chat->offset ? "PgDn" : "";
        float end = box.x + box.w - CHAT_PAD;
        if (*pages) {
            end -= (float)nx_text_width(pages, strlen(pages), 9);
            write_at(end, y + 2, 9, NEWS_COLOUR, pages);
            end -= 6;
        }
        const char *s = chat->draft;
        float wide = (float)nx_text_width(s, strlen(s), CHAT_SIZE);
        while (*s && x + prefix + wide + 4 > end)
            wide -= (float)nx_text_width(s++, 1, CHAT_SIZE);
        if (*s)
            write_at(x + prefix, y, CHAT_SIZE, 0xffffffff, s);
        if ((now - chat->typed_at) % 1000 < 550)
            block(x + prefix + wide + 1, y, 1.5f, 14, 0xffffffff);
    }
    return box.y - 3;
}

static void chat_wrap(chat_rows *r, const coop_chat_line *line, int size)
{
    int room = (int)fminf(width - 230, 466);
    for (;; --size) {
        const char *s = line->text;
        strcpy(r->who, line->name);
        nx_text_cut(r->who, size, size == 6 ? 120 : NAME);
        strcat(r->who, ":");
        r->prefix = (int)ceil(nx_text_width(r->who, strlen(r->who), size)) + 5;
        int wide = 0;
        r->count = 0;
        while (*s && r->count < 3) {
            int before = r->count ? 0 : r->prefix;
            size_t n = nx_text_fit(s, size, room - before);
            if (size == 6)
                while (s[n] && nx_text_width(s, n + 1, size) <= room - before)
                    ++n;
            int used = before + (int)ceil(nx_text_width(s, n, size));
            if (used > wide)
                wide = used;
            snprintf(r->row[r->count++], sizeof r->row[0], "%.*s", (int)n, s);
            for (s += n; *s == ' ';)
                ++s;
        }
        if (!*s || size == 6) {
            r->size = size;
            r->step = (int)ceil(1.5 * size) + 1;
            r->box.w = (float)(wide + 2 * CHAT_PAD);
            r->box.h = (float)(r->step * r->count + 2);
            return;
        }
    }
}

static void say_chat(void)
{
    coop_chat *chat = &coop.chat;
    if (!chat->key)
        return;
    uint64_t now = nx_net_now_ms();
    float bottom = chat_prompt(chat, now);
    chat_rows rows[CHAT_HISTORY];
    int count = chat->count - chat->offset, fit;
    if (!chat->typing) {
        count = count < CHAT_RECENT ? count : CHAT_RECENT;
        while (count && !chat_fade(now - chat->lines[count - 1].at))
            --count;
    }
    for (int size = CHAT_SIZE; size >= 7; --size) {
        float y = bottom;
        for (fit = 0; fit < count; ++fit) {
            chat_rows *r = &rows[fit];
            chat_wrap(r, &chat->lines[fit + chat->offset], size);
            if (!chat_place(&r->box, y))
                break;
            y = r->box.y - 1;
        }
        if (fit == count)
            break;
    }
    chat->older = chat->typing && fit < count;
    for (int i = 0; i < fit; ++i) {
        const coop_chat_line *line = &chat->lines[i + chat->offset];
        float seen = chat->typing ? 1 : chat_fade(now - line->at);
        const chat_rows *r = &rows[i];
        coop_box b = r->box;
        take(b);
        block(b.x, b.y, b.w, b.h, weaker(PLATE, seen));
        float x = b.x + CHAT_PAD, y = b.y + 2;
        write_at(x, y, (float)r->size, tone(coop_colour(line->id), seen), r->who);
        for (int j = 0; j < r->count; ++j)
            write_at(x + (j ? 0 : (float)r->prefix), y + (float)(j * r->step), (float)r->size, tone(0xffffff, seen), r->row[j]);
    }
}

static void say_news(void)
{
    const int32_t *over = nx_engine_gd_global(nx_addr_of("level.end"), sizeof *over, 0);
    float end = over && *over ? NEWS_OVER : NEWS_END;
    char line[24][128];
    float wide = 0;
    int n = 0;
    if (nx_net_now_ms() - said_at > SAY_MS)
        said[0] = 0;
    for (const char *at = said; *at && n < 24; ++n) {
        size_t len = nx_text_fit(at, NEWS, NEWS_WIDTH);
        snprintf(line[n], sizeof line[n], "%.*s", (int)len, at);
        wide = fmaxf(wide, (float)nx_text_width(at, len, NEWS));
        for (at += len; *at == ' ';)
            ++at;
    }
    float tall = 480 * NEWS_STEP * (float)n;
    if (n && width > 0)
        block((width - wide) / 2 - 8, 480 * end - tall - 2, wide + 16, tall + 4, PLATE);
    for (int i = 0; i < n; ++i)
        coop_say(0.5f, end - NEWS_STEP * (float)(n - i), 0.023f, NEWS_COLOUR, NX_GAME_ALIGN_CENTER, line[i]);
    if (n)
        take((coop_box){(width - NEWS_WIDTH) / 2 - 8, 480 * end - tall - 2, NEWS_WIDTH + 16, tall + 4});
}

static void say_exit(void)
{
    char line[2 * NX_NET_PEER_NAME_MAX + 80];
    float size = 0.03f * 480, y = 0.255f * 480;
    if (nx_coop_exit_line(line, sizeof line))
        coop_say(0.5f, 0.955f, 0.025f, NEWS_COLOUR, NX_GAME_ALIGN_CENTER, line);
    else if (*line || coop_lift_hangs()) {
        if (!*line)
            strcpy(line, "Step aside, then the lift comes down.");
        float w = (float)nx_text_width(line, strlen(line), (int)lroundf(size));
        coop_box b = {(width - w) / 2 - 8, y - 4, w + 16, 1.42f * size + 8};
        block(b.x, b.y, b.w, b.h, PLATE);
        write_at(b.x + 8, y, size, NEWS_COLOUR, line);
        take(b);
    }
}

static void say_ending(int joined)
{
    const int32_t *game = nx_engine_gd_global(nx_addr_of("game.state"), sizeof *game, 0);
    char line[NX_NET_PEER_NAME_MAX + 64];
    if (!game || *game != EPISODE_OVER || !nx_registry_active_mod(nx.registry))
        return;
    coop_say(0.5f, 0.86f, 0.033f, 0xffffffff, NX_GAME_ALIGN_CENTER, "Press Escape for the main menu");
    if (!joined)
        return;
    coop_line_name who;
    coop_sentence_name(who, coop_name_of(NX_NET_HOST_ID), 12);
    snprintf(line, sizeof line, "When %s starts another map, you come along.", who);
    coop_say(0.5f, 0.92f, 0.025f, NEWS_COLOUR, NX_GAME_ALIGN_CENTER, line);
}

static void say_host_away(int joined)
{
    static int was_here;
    char line[NX_NET_PEER_NAME_MAX + 80];
    coop_line_name who;
    if (!joined || coop_here(NX_NET_HOST_ID))
        was_here = joined;
    else if (was_here && nx.ctx->in_level && (coop_mood(NX_NET_HOST_ID) & AWAY)) {
        was_here = 0;
        snprintf(line, sizeof line, "%s is in the main menu. The next map starts for you too.",
                 coop_sentence_name(who, coop_name_of(NX_NET_HOST_ID), 0));
        nx_coop_say(line);
    }
}

static void arrow(float x, float y, float size, int side, uint32_t rgba)
{
    enum { SLICES_OF_ARROW = 12 };
    float step = size / SLICES_OF_ARROW;
    for (int i = 0; i < SLICES_OF_ARROW; ++i) {
        float along = step * (float)i, wide = step * (float)(i + 1);
        if (side == COOP_LEFT)
            block(x + along, y + (size - wide) / 2, step, wide, rgba);
        else if (side == COOP_RIGHT)
            block(x + size - along - step, y + (size - wide) / 2, step, wide, rgba);
        else if (side == COOP_ABOVE)
            block(x + (size - wide) / 2, y + along, wide, step, rgba);
        else
            block(x + (size - wide) / 2, y + size - along - step, wide, step, rgba);
    }
}

static float tick_width(int proven, float size) { return proven ? 0.95f * size : 0; }

static void tick(float x, float y, float size, uint32_t rgba)
{
    enum { COLUMNS = 14, TURN = 5 };
    float side = 0.72f * size, step = side / COLUMNS;
    for (int i = 0; i < COLUMNS; ++i)
        block(x + step * (float)i, y + 0.32f * size + step * (float)(i <= TURN ? 3 + i : 3 + 2 * TURN - i), step, 0.26f * side, rgba);
}

static const char *state_of(int id)
{
    const person *p = &people[id];
    uint32_t away = coop_mood(id);
    return !coop_here(id) ? away & SILENT ? "no answer" : away & AWAY ? "in the menu" : "loading"
           : p->flags & QUEUED   ? "waiting"
           : p->flags & FINISHED ? "at the exit"
           : p->flags & PAUSED   ? "paused"
           : p->flags & ALIVE    ? NULL
                                 : "down";
}

static int ranked[NX_NET_PEERS_MAX], ranked_count;

static void list_everybody(const nx_actor *me)
{
    char line[96];
    int total = 0;
    float score[NX_NET_PEERS_MAX + 1];
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id) {
        const person *p = &people[id];
        if (id == coop_me() || !p->spoke)
            continue;
        int at = total++;
        if (coop.count > 6) {
            int priority = !p->body.gen || !coop_here(id) ? 3 : !(p->flags & ALIVE) ? 0 : p->hp <= LOW ? 1 : 2;
            score[id] = (float)priority * 100000 + fminf(99999, sqrtf(coop_apart(p->shown, me->pos)));
            while (at && score[ranked[at - 1]] > score[id]) {
                ranked[at] = ranked[at - 1];
                --at;
            }
        }
        ranked[at] = id;
    }
    ranked_count = total;
    if (coop.scroll >= total)
        coop.scroll = total ? (total - 1) / LIST_ROWS * LIST_ROWS : 0;
    listed = 0;
    float y = LIST_TOP * 480, step = LIST_STEP * 480, size = 0.022f * 480;
    for (int i = coop.scroll; i < total && listed < LIST_ROWS; ++i) {
        int id = ranked[i];
        const char *state = state_of(id);
        if (state)
            snprintf(line, sizeof line, " %s", state);
        else
            snprintf(line, sizeof line, " %u", people[id].hp);
        int proven;
        const char *name = name_and_proof(id, &proven);
        float tail = (float)nx_text_width(line, strlen(line), (int)lroundf(size)), mark = tick_width(proven, size);
        float all = mark + tail + (float)nx_text_width(name, strlen(name), (int)lroundf(size)), x = width - 14 - all;
        coop_box row = {x - 5, y - 1, all + 10, step};
        coop_view_place(&row, taken, ntaken, width, row.y, 340, 1);
        x = row.x + 5;
        y = row.y + 1;
        block(x - 5, y - 1, all + 10, step - 1, PLATE);
        if (proven)
            tick(x, y, size, 0xffffffff);
        write_at(x + mark, y, size, tone(coop_colour(id), 1), name);
        write_at(x + all - tail, y, size, !state && people[id].hp <= (unsigned)LOW ? 0xff4a3dff : 0xffffffff, line);
        take(row);
        ++listed;
        y += step;
    }
    if (total > LIST_ROWS) {
        if (coop.scroll)
            snprintf(line, sizeof line, "%d-%d of %d   PgUp PgDn", coop.scroll + 1, coop.scroll + listed, total);
        else
            snprintf(line, sizeof line, "+%d more   PgDn", total - listed);
        float w = (float)nx_text_width(line, strlen(line), LIST);
        coop_box b = {width - w - 19, y - 1, w + 10, step};
        coop_view_place(&b, taken, ntaken, width, b.y, 340, 1);
        block(b.x, b.y, b.w, step - 1, PLATE);
        write_at(b.x + 5, b.y + 1, LIST, NEWS_COLOUR, line);
        take(b);
    }
}

static void read_screen(void)
{
    const int32_t *screen = nx_engine_gd_global(nx_addr_of("ui.screen"), 8, 0);
    width = screen && nx.api.ui_rect ? (float)nx_screen_width(screen) : 0;
    for (int i = 0; width > 0 && i < 2; ++i)
        pixels[i] = (float)screen[i];
}

int coop_read_view(coop_view *v)
{
    const float *view = nx_engine_gd_global(nx_addr_of("view.matrix"), sizeof v->view, 0);
    const float *lens = nx_engine_gd_global(nx_addr_of("view.projection"), sizeof v->lens, 0);
    if (!view || !lens)
        return 0;
    memcpy(v->view, view, sizeof v->view);
    memcpy(v->lens, lens, sizeof v->lens);
    return 1;
}

static int free_line(const float eye[3], const float to[3])
{
    uint32_t line[6];
    uint64_t seen = 1;
    memcpy(line, eye, 12);
    memcpy(line + 3, to, 12);
    return nx_game_call("world.sight", line, 6, &seen) || (uint32_t)seen;
}

static float glide(float from, float to, float time, float span)
{
    return from + (to - from) * fminf(1, time / span);
}

static void look_for(int id, const float head[3], const float chest[3], float time)
{
    const float *eye = nx_engine_gd_global(nx_addr_of("view.place"), 12, 0);
    if (eye && marks[id].turn++ % 3 == 0) {
        int now = free_line(eye, head) || free_line(eye, chest);
        marks[id].doubt = !marks[id].looked || now == marks[id].free ? 0 : marks[id].doubt + 1;
        if (!marks[id].looked || marks[id].doubt >= CHECKS) {
            marks[id].free = now;
            marks[id].doubt = 0;
            marks[id].looked = 1;
        }
    }
    marks[id].seen = glide(marks[id].seen, marks[id].free ? 1 : FAINT, time, 90);
}

static void name_tag(int id, const coop_view *v, const float place[2], float depth, float time)
{
    const person *p = &people[id];
    const char *state = state_of(id);
    char name[64];
    float seen = marks[id].seen;
    int size = (int)lroundf(fmaxf(SMALL, fminf(listed > 3 ? CROWDED : LARGE, coop_view_size(v, NAME_TALL, depth))));
    int proven;
    snprintf(name, sizeof name, "%s", name_and_proof(id, &proven));
    float mark = tick_width(proven, (float)size), w = mark + (float)nx_text_width(name, strlen(name), size), more = 0;
    if (state)
        more = (float)nx_text_width(state, strlen(state), size) + 0.5f * (float)size;
    float pad = 0.35f * (float)size, bar = state ? 0 : fmaxf(2.4f, 0.26f * (float)size);
    coop_box want = {place[0] * width - (w + more) / 2 - pad, 0, w + more + 2 * pad, 1.42f * (float)size + bar + (state ? 0 : pad)};
    want.y = place[1] * 480 - want.h;
    float wish = fmaxf(4, fminf(want.y, 476 - want.h));
    coop_view_place(&want, taken, ntaken, width, 4, 476, 0);
    coop_box moving = want;
    moving.y = fmaxf(4, fminf(wish + glide(marks[id].lift, want.y - wish, time, 80), 476 - want.h));
    if (coop_view_free(&moving, taken, ntaken))
        want = moving;
    marks[id].lift = want.y - wish;
    take((coop_box){want.x - 1, want.y - 1, want.w + 2, want.h + 2});
    block(want.x, want.y, want.w, want.h, weaker(PLATE, seen));
    if (proven)
        tick(want.x + pad, want.y + 0.1f * (float)size, (float)size, tone(0xffffff, seen));
    write_at(want.x + pad + mark, want.y + 0.1f * (float)size, (float)size, tone(coop_colour(id), seen), name);
    if (state)
        write_at(want.x + pad + w + 0.5f * (float)size, want.y + 0.1f * (float)size, (float)size,
                 tone(p->flags & ALIVE ? 0xffffff : 0xff4a3d, seen), state);
    else {
        float left = want.x + pad, y = want.y + want.h - pad - bar, long_ = want.w - 2 * pad;
        block(left, y, long_, bar, weaker(TROUGH, seen));
        block(left, y, long_ * fminf(1, (float)p->hp / FULL), bar, tone(p->hp <= (unsigned)LOW ? 0xff3b30 : 0xffffff, seen));
    }
}

static void pointer(int id, int side, float along, float distance, float time)
{
    char line[96];
    int proven;
    snprintf(line, sizeof line, "%s %.0f m", name_and_proof(id, &proven), distance / METRE);
    float mark = tick_width(proven, POINTER), w = mark + (float)nx_text_width(line, strlen(line), (int)POINTER), h = 1.42f * POINTER, tip = 0.75f * POINTER, pad = 4;
    int upright = side == COOP_ABOVE || side == COOP_BELOW;
    if (marks[id].side != side)
        marks[id].along = along;
    marks[id].side = side;
    along = marks[id].along = glide(marks[id].along, along, time, 120);
    coop_box b = {side == COOP_LEFT ? 6 : width - 6 - w - tip - 3 * pad, HIGHEST + along * (LOWEST - HIGHEST - h), w + tip + 3 * pad, h};
    if (upright) {
        b.x = along * width - b.w / 2;
        b.y = side == COOP_ABOVE ? HIGHEST : 392;
    }
    coop_view_place(&b, taken, ntaken, width, HIGHEST, 410, side != COOP_BELOW);
    take((coop_box){b.x, b.y - 1, b.w, b.h + 2});
    block(b.x, b.y, b.w, b.h, PLATE);
    int first = side != COOP_RIGHT;
    arrow(first ? b.x + pad : b.x + b.w - pad - tip, b.y + (h - tip) / 2, tip, side, tone(coop_colour(id), 1));
    float at = first ? b.x + 2 * pad + tip : b.x + pad;
    if (proven)
        tick(at, b.y + 1, POINTER, 0xffffffff);
    write_at(at + mark, b.y + 1, POINTER, tone(coop_colour(id), 1), line);
}

static int on_screen(const float at[2]) { return at[0] > 0 && at[0] < 1 && at[1] > 0 && at[1] < 1; }

static void mark_everybody(const nx_actor *me)
{
    static double drawn_at;
    coop_view v;
    float depth[NX_NET_PEERS_MAX + 1] = {0}, time = (float)fmin(200, fmax(0, coop.now - drawn_at));
    float head[NX_NET_PEERS_MAX + 1][3], chest[NX_NET_PEERS_MAX + 1][3], spot[NX_NET_PEERS_MAX + 1][2] = {{0}};
    int in_view[NX_NET_PEERS_MAX + 1] = {0}, aimed = 0, shown = 0;
    float best = 0.045f * 0.045f;
    drawn_at = coop.now;
    read_names();
    list_everybody(me);
    if (!coop_read_view(&v))
        return;
    take((coop_box){0, 340, 135, 140});
    take((coop_box){width - 104, 404, 104, 76});
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id) {
        const person *p = &people[id];
        float feet[3], low[2], middle[2];
        if (!p->body.gen || id == coop_me() || !coop_here(id)) {
            memset(&marks[id], 0, sizeof marks[id]);
            continue;
        }
        memcpy(feet, p->shown, sizeof feet);
        feet[1] -= 128;
        memcpy(chest[id], feet, sizeof feet);
        chest[id][1] += 0.6f * p->tall;
        memcpy(head[id], feet, sizeof feet);
        head[id][1] += p->tall + OVER_HEAD;
        depth[id] = coop_view_point(&v, head[id], spot[id]);
        in_view[id] = (depth[id] > 0 && on_screen(spot[id])) || (coop_view_point(&v, chest[id], middle) > 0 && on_screen(middle)) ||
                      (coop_view_point(&v, feet, low) > 0 && on_screen(low));
        if (coop.count > 6 && in_view[id] && coop_view_point(&v, chest[id], middle) > 0) {
            float dx = middle[0] - 0.5f, dy = middle[1] - 0.5f;
            float off = dx * dx + dy * dy;
            if (off < best) {
                aimed = id;
                best = off;
            }
        }
        if (in_view[id] && depth[id] <= 0) {
            depth[id] = 5;
            spot[id][0] = middle[0];
            spot[id][1] = 0;
        }
    }
    for (int i = 0; i < NX_NET_PEERS_MAX; ++i)
        if (!order[i])
            order[i] = i + 1;
    for (int pass = 0; pass < NX_NET_PEERS_MAX; ++pass) {
        int moved = 0;
        for (int i = 1; i < NX_NET_PEERS_MAX - pass; ++i)
            if (depth[order[i - 1]] > depth[order[i]] + 48) {
                int far = order[i - 1];
                order[i - 1] = order[i];
                order[i] = far;
                moved = 1;
            }
        if (!moved)
            break;
    }
    for (int i = aimed ? -1 : 0; i < NX_NET_PEERS_MAX; ++i) {
        int id = i < 0 ? aimed : order[i];
        if (i >= 0 && id == aimed)
            continue;
        if (in_view[id]) {
            if (coop.count > 6 && id != aimed && (shown >= 3 || coop_apart(people[id].shown, me->pos) > 1200 * 1200))
                continue;
            look_for(id, head[id], chest[id], time);
            ++shown;
            marks[id].side = COOP_HERE;
            name_tag(id, &v, spot[id], depth[id], time);
        }
    }
    int arrows = 0;
    for (int i = 0; i < NX_NET_PEERS_MAX; ++i) {
        int id = coop.count > 6 ? ranked[i] : i + 1;
        if (coop.count > 6 && (i >= ranked_count || arrows == 3))
            break;
        if (id && people[id].body.gen && id != coop_me() && coop_here(id) && !in_view[id]) {
            float along, distance = sqrtf(coop_apart(people[id].shown, me->pos));
            ++arrows;
            int side = coop_view_side(&v, people[id].shown, marks[id].side, &along);
            marks[id].lift = 0;
            pointer(id, side, along, distance, time);
        }
    }
}

void nx_coop_draw(void)
{
    nx_actor a;
    int state = nx_net_state_get(coop.net);
#ifdef NX_COOP_RECORD
    coop_record();
#endif
    ntaken = 0;
    read_screen();
    take_text_of_mods();
    say_host_away(state == NX_NET_JOINED && coop.wire >= 0);
    if (nx.api.ui_text && nx.ctx->in_level)
        say_news();
    if (nx.api.ui_text)
        say_ending(state == NX_NET_JOINED);
    if (coop.wire >= 0 && nx.api.ui_text && (state == NX_NET_HOSTING || state == NX_NET_JOINED))
        say_exit();
    if (coop.wire < 0 || !nx.api.ui_text || !nx.ctx->in_level || (state != NX_NET_HOSTING && state != NX_NET_JOINED) ||
        width <= 0)
        return;
    say_chat();
    if (coop_local_player(&a))
        mark_everybody(&a);
}
