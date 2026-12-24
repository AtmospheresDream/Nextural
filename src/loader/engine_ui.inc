static int screen_width(double *w)
{
    int32_t px[2];
    if (!nx_main_thread() || !data(SCREEN, px, sizeof px) || px[0] <= 0 || px[1] <= 0)
        return 0;
    *w = fmax(640, 480.0 * px[0] / px[1]);
    return 1;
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

static void ui_text(void *ctx, float x, float y, const char *s, size_t len, float size,
                    uint32_t color, int align)
{
    uint32_t args[14];
    double w, vx, vy;
    int height;
    float rgba[4];
    (void)ctx;
    if (!s || len > NX_LUAU_UI_TEXT_MAX || !isfinite(size) || !screen_width(&w) || !entry[DRAW_TEXT])
        return;
    height = (int)lround(480 * fmin(0.2, fmax(0.01, size)));
    vx = (640 - w) / 2 + w * x;
    vy = 480.0 * y;
    if (align == NX_GAME_ALIGN_CENTER || align == NX_GAME_ALIGN_RIGHT) {
        unsigned advance = 0;
        for (size_t i = 0; i < len; ++i)
            advance += nx_glyph_advance(s[i]);
        vx -= advance * height / 86.0 * (align == NX_GAME_ALIGN_CENTER ? 0.5 : 1.0);
    }
    if (!screen_int(vx) || !screen_int(vy))
        return;
    args[0] = (uint32_t)(int32_t)lround(vx);
    args[1] = (uint32_t)(int32_t)lround(vy);
    args[9] = (uint32_t)height;
    channels(color, rgba);
    memcpy(args + 10, rgba, sizeof rgba);
    string_call(DRAW_TEXT, args, 2, 14, s, len, NULL);
}

static void ui_rect(void *ctx, float x, float y, float w, float h, uint32_t color)
{
    float quad[8] = {0, 0, 0, 0, 0, 0, 1, 1}, rgba[4];
    uint32_t args[8];
    double width, dims[4];
    (void)ctx;
    if (!screen_width(&width) || !entry[DRAW_RECT])
        return;
    dims[0] = (640 - width) / 2 + width * x;
    dims[1] = 480.0 * y;
    dims[2] = width * w;
    dims[3] = 480.0 * h;
    for (int i = 0; i < 4; ++i) {
        if (!screen_int(dims[i]))
            return;
        quad[i] = (float)dims[i];
    }
    channels(color, rgba);
    if (engine_rect_begin(rgba)) {
        memcpy(args, quad, sizeof args);
        nx_game_call("ui.draw_rect", args, 8, NULL);
        engine_rect_end();
    }
}

enum { MESSAGE_SLOTS = 64, FADE_IN_STEPS = 100 };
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
    string_call(MESSAGE, args, 0, 7, s, len, NULL);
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
