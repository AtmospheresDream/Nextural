enum { EDGE = 4, SHADOW = 2, ONE_LINE = 600, SMALLEST = 5 };

static double ui_aspect(void *ctx)
{
    int32_t px[2];
    (void)ctx;
    if (!nx_main_thread() || !data(SCREEN, px, sizeof px) || px[0] <= 0 || px[1] <= 0)
        return 0;
    return (double)px[0] / px[1];
}

static int screen_width(double *w)
{
    int32_t px[2];
    if (!nx_main_thread() || !data(SCREEN, px, sizeof px))
        return 0;
    *w = nx_screen_width(px);
    return *w > 0;
}

static void channels(uint32_t color, float rgba[4])
{
    for (unsigned i = 0; i < 4; ++i)
        rgba[i] = (float)((color >> (24 - 8 * i)) & 255) / 255.0f;
}

static int screen_int(double n)
{
    return n >= INT32_MIN && n <= INT32_MAX;
}

static double pitch(int lines, int height) { return ceil((lines - 1) * 1.3 * height); }

static int count_lines(const char *s, int height, int room)
{
    int lines = 0;
    for (; *s; ++lines)
        for (s += nx_text_fit(s, height, room); *s == ' ';)
            ++s;
    return lines;
}

static void draw_line(double x, double y, const char *s, size_t len, int height, const float rgba[4])
{
    uint32_t args[14];
    if (!screen_int(x) || !screen_int(y))
        return;
    args[0] = (uint32_t)(int32_t)lround(x);
    args[1] = (uint32_t)(int32_t)lround(y);
    args[9] = (uint32_t)height;
    memcpy(args + 10, rgba, 4 * sizeof *rgba);
    string_call(DRAW_TEXT, args, 2, 14, s, len, NULL);
}

static void ui_text(void *ctx, float x, float y, const char *s, size_t len, float size,
                    uint32_t color, int align)
{
    char text[NX_LUAU_UI_TEXT_MAX + 1];
    double w, top, side = align == NX_GAME_ALIGN_CENTER ? 0.5 : align == NX_GAME_ALIGN_RIGHT;
    int height, room, lines, inside = x >= 0 && x <= 1 && y >= 0 && y <= 1;
    float rgba[4];
    (void)ctx;
    if (!s || len >= sizeof text || !isfinite(size) || !screen_width(&w) || !entry[DRAW_TEXT])
        return;
    memcpy(text, s, len);
    text[len] = 0;
    channels(color, rgba);
    top = 480.0 * y;
    for (height = (int)lround(480 * fmin(0.2, fmax(0.01, size)));; --height) {
        room = (int)fmin(w, ONE_LINE) - 2 * EDGE - SHADOW - height / 12;
        lines = count_lines(text, height, room);
        double bottom = 480 - EDGE - SHADOW - 1.42 * height - pitch(lines, height);
        if (inside)
            top = fmax(EDGE + height / 6.0, fmin(480.0 * y, bottom));
        if (!inside || bottom >= top - 1 || height <= SMALLEST)
            break;
    }
    const char *at = text;
    for (int i = 1; i <= lines; ++i) {
        size_t n = nx_text_fit(at, height, room);
        double wide = nx_text_width(at, n, height), left = 320 - w / 2 + w * x - wide * side;
        if (inside)
            left = fmax(320 - w / 2 + EDGE + height / 12.0, fmin(left, 320 + w / 2 - EDGE - SHADOW - wide));
        draw_line(left, top + pitch(i, height), at, n, height, rgba);
        if (nx_ui_text_seen && rgba[3] > 0)
            nx_ui_text_seen(left, top + pitch(i, height), wide, 1.42 * height);
        for (at += n; *at == ' ';)
            ++at;
    }
}

static void ui_rect(void *ctx, float x, float y, float w, float h, uint32_t color)
{
    float quad[8] = {0, 0, 0, 0, 0, 0, 1, 1}, rgba[4], shift[2];
    uint32_t args[8];
    double width, dims[4];
    (void)ctx;
    if (!screen_width(&width) || !entry[DRAW_RECT])
        return;
    dims[0] = 320 - width / 2 + width * x;
    dims[1] = 480.0 * y;
    dims[2] = width * w;
    dims[3] = 480.0 * h;
    for (int i = 0; i < 4; ++i) {
        if (!screen_int(dims[i]))
            return;
        quad[i] = (float)dims[i];
    }
    for (int i = 0; i < 2; ++i) {
        quad[i] = roundf(quad[i]);
        shift[i] = (float)(dims[i] - quad[i]);
    }
    channels(color, rgba);
    if (engine_rect_begin(rgba, shift)) {
        memcpy(args, quad, sizeof args);
        nx_game_call("ui.draw_rect", args, 8, NULL);
        engine_rect_end();
    }
}

enum { MESSAGE_SLOTS = 64, MESSAGE_LETTERS = 80, FADE_IN_STEPS = 100 };
typedef struct message {
    char text[NX_LUAU_UI_MESSAGE_MAX];
    size_t len;
} message;
static message messages[MESSAGE_SLOTS];
static size_t nmessages;
static int accept_messages, map_steps;

static void messages_enable(int on)
{
    lock_messages();
    nmessages = 0;
    accept_messages = on;
    unlock_messages();
}

static void show_message(const char *s, size_t len)
{
    uint32_t args[7];
    do {
        size_t n = len;
        if (n > MESSAGE_LETTERS)
            for (n = MESSAGE_LETTERS; n && s[n] != ' '; --n)
                ;
        if (!n && len)
            n = MESSAGE_LETTERS;
        string_call(MESSAGE, args, 0, 7, s, n, NULL);
        for (s += n, len -= n; len && *s == ' '; ++s)
            --len;
    } while (len);
}

static int fading_in(void) { return in_map && map_steps < FADE_IN_STEPS; }

static void flush_messages(void)
{
    message batch[MESSAGE_SLOTS];
    size_t n;
    lock_messages();
    n = nmessages;
    memcpy(batch, messages, n * sizeof *batch);
    nmessages = 0;
    unlock_messages();
    for (size_t i = 0; i < n; ++i)
        show_message(batch[i].text, batch[i].len);
}

static void ui_message(void *ctx, const char *s, size_t len)
{
    (void)ctx;
    if (!s || len > NX_LUAU_UI_MESSAGE_MAX)
        return;
    int here = nx_main_thread();
    if (here && !fading_in()) {
        show_message(s, len);
        return;
    }
    if (!here)
        nx_read_lock();
    lock_messages();
    if (accept_messages && nmessages < MESSAGE_SLOTS) {
        message *m = &messages[nmessages++];
        memcpy(m->text, s, len);
        m->len = len;
    }
    unlock_messages();
    if (!here)
        nx_read_unlock();
}
