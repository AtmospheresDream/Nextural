#include "mod_coop_state.h"
#include "mod_body.h"
#include <stdlib.h>

#define SETTINGS "mods/chat.txt"

static int enabled = -1, key = 'T';

int nx_chat_enabled(void)
{
    if (enabled < 0) {
        unsigned char *data;
        size_t len;
        enabled = 1;
        if (nx_file_read(SETTINGS, 32, &data, &len)) {
            char text[33] = {0};
            memcpy(text, data, len);
            free(data);
            text[strcspn(text, "\r\n")] = 0;
            enabled = strcmp(text, "off") && strncmp(text, "off ", 4);
            const char *letter = strchr(text, ' ');
            if (letter && letter[1] >= 'A' && letter[1] <= 'Z' && !letter[2])
                key = letter[1];
        }
    }
    return enabled;
}

int nx_chat_toggle(void)
{
    char text[8];
    enabled = !nx_chat_enabled();
    if (!enabled) {
        memset(coop.chat.lines, 0, sizeof coop.chat.lines);
        coop.chat.count = 0;
        coop_chat_frame(0);
    }
    int n = snprintf(text, sizeof text, "%s %c\n", enabled ? "on" : "off", key);
    return nx_file_publish(SETTINGS, text, (size_t)n);
}

static unsigned muted;

int nx_chat_muted(int id)
{
    return id > NX_NET_HOST_ID && id <= NX_NET_PEERS_MAX && (muted & (1u << id));
}

void nx_chat_mute(int id, int on)
{
    if (id <= NX_NET_HOST_ID || id > NX_NET_PEERS_MAX)
        return;
    muted &= ~(1u << id);
    if (on) {
        muted |= 1u << id;
        for (size_t i = 0; i < coop.chat.pending; ++i)
            if (coop.chat.out[i].data[0] == id)
                coop.chat.out[i].targets = 0;
    }
}

void nx_chat_reset(void)
{
    muted = 0;
    memset(&coop.chat, 0, sizeof coop.chat);
}

void coop_chat_left(int id)
{
    nx_chat_mute(id, 0);
    coop_chat *chat = &coop.chat;
    memset(&chat->rate[id], 0, sizeof chat->rate[id]);
    for (size_t i = 0; i < chat->pending; ++i) {
        coop_chat_out *p = &chat->out[i];
        p->targets &= ~(1u << id);
        if (p->data[0] == id)
            p->targets = 0;
    }
}

static void deliver(void)
{
    coop_chat *chat = &coop.chat;
    uint64_t now = nx_net_now_ms();
    unsigned blocked = 0;
    size_t keep = 0;
    for (size_t i = 0; i < chat->pending; ++i) {
        coop_chat_out *p = &chat->out[i];
        if (now - p->at >= COOP_CHAT_MS)
            continue;
        nx_net_value v = {.str = (const char *)p->data, .len = 2u + p->data[1]};
        for (int to = 1; to <= NX_NET_PEERS_MAX; ++to) {
            unsigned bit = 1u << to;
            if ((p->targets & bit) && !(blocked & bit) && nx_net_send(coop.net, coop.wire, to, CHAT, &v, 1))
                p->targets &= ~bit;
        }
        if (p->targets) {
            blocked |= p->targets;
            chat->out[keep++] = *p;
        }
    }
    chat->pending = keep;
}

static void close_line(void)
{
    coop.chat.typing = 0;
    coop.chat.offset = coop.chat.older = 0;
    memset(coop.chat.draft, 0, sizeof coop.chat.draft);
}

void nx_chat_scroll(int older)
{
    coop_chat *chat = &coop.chat;
    if (older && chat->older && chat->offset + 1 < chat->count)
        ++chat->offset;
    else if (!older && chat->offset)
        --chat->offset;
}

static int game_input(void)
{
    const int32_t *menu = nx_engine_gd_global(nx_addr_of("menu.open"), 4, 0);
    const int32_t *console = nx_engine_gd_global(nx_addr_of("console.open"), 4, 0);
    const uint8_t *demo = nx_engine_gd_global(nx_addr_of("game.demo"), 1, 0);
    const uint8_t *inactive = nx_engine_gd_global(nx_addr_of("window.inactive"), 1, 0);
    return !(menu && *menu) && !(console && *console) && !(demo && *demo) && !(inactive && *inactive);
}

int nx_players_scroll(int back)
{
    if (!coop.joined || coop.chat.typing || !nx.ctx->in_level || coop.count <= LIST_ROWS + 1 || !game_input())
        return 0;
    if (back && coop.scroll >= LIST_ROWS)
        coop.scroll -= LIST_ROWS;
    if (!back && coop.scroll + LIST_ROWS < coop.count - 1)
        coop.scroll += LIST_ROWS;
    return 1;
}

void coop_chat_frame(int same_map)
{
    if (same_map && coop.chat.pending)
        deliver();
    coop.chat.key = same_map && !nx.ctx->test_run && !coop.moves && (nx_net_is_host(coop.net) || coop.ready_at) &&
                    nx_chat_enabled() && game_input() ? key : 0;
    if (!coop.chat.key && coop.chat.typing)
        close_line();
}

int nx_chat_typing(void) { return coop.chat.typing; }

static nx_fn read_pad;

static void filter_pad(int fresh)
{
    static uint32_t held;
    if (!coop.chat.typing && !held)
        return;
    uint32_t *buttons = nx_engine_gd_global(nx_addr_of("input.pad_buttons"), sizeof *buttons, 1);
    if (buttons) {
        if (fresh)
            held &= *buttons;
        if (coop.chat.typing)
            held |= *buttons;
        *buttons &= ~held;
    }
    if (coop.chat.typing) {
        double *sticks = nx_engine_gd_global(nx_addr_of("input.pad_sticks"), 4 * sizeof *sticks, 1);
        if (sticks)
            memset(sticks, 0, 4 * sizeof *sticks);
    }
}

static void sample_pad(void)
{
    read_pad();
    filter_pad(1);
}

const nx_hook_bind nx_chat_pad = {"input.pad_sample", NX_CONV_STDCALL, NULL, sample_pad, &read_pad};

int nx_chat_begin(int letter)
{
    if (!coop.chat.key || letter != coop.chat.key || !game_input())
        return 0;
    coop.chat.typing = 1;
    coop.chat.typed_at = nx_net_now_ms();
    filter_pad(0);
    return 1;
}

static unsigned players(void)
{
    nx_net_peer list[NX_NET_PEERS_MAX];
    int n = nx_net_peers(coop.net, list, NX_NET_PEERS_MAX);
    unsigned ready = 0;
    for (int i = 0; i < n; ++i) {
        int id = list[i].id;
        if (id == NX_NET_HOST_ID || !nx_net_is_host(coop.net) || people[id].ready)
            ready |= 1u << id;
    }
    return ready;
}

static void show_line(int id, const char *text, size_t len)
{
    coop_chat *chat = &coop.chat;
    if (!nx_chat_enabled() || nx.ctx->test_run)
        return;
    if (chat->count < CHAT_HISTORY)
        ++chat->count;
    if (chat->offset && chat->offset + 1 < chat->count)
        ++chat->offset;
    memmove(chat->lines + 1, chat->lines, (size_t)(chat->count - 1) * sizeof *chat->lines);
    coop_chat_line *line = chat->lines;
    *line = (coop_chat_line){.id = id, .at = nx_net_now_ms()};
    strcpy(line->name, coop_name_of(id));
    memcpy(line->text, text, len);
    if (id != coop_me()) {
        const float *eye = nx_engine_gd_global(nx_addr_of("view.place"), 12, 0);
        if (eye)
            nx_body_sound("screen_button", eye, 0.22f);
    }
}

static void send_line(int id, const char *text, size_t len, unsigned ready)
{
    coop_chat *chat = &coop.chat;
    int host = nx_net_is_host(coop.net);
    if (chat->pending == NX_COUNT(chat->out))
        deliver();
    if (chat->pending == NX_COUNT(chat->out) || id < 1 || id > NX_NET_PEERS_MAX || !(ready & (1u << id)))
        return;
    coop_chat_out *p = &chat->out[chat->pending];
    p->at = nx_net_now_ms();
    if (!coop_tell_chat(p->data, host ? id : 0, text, len) || !coop_chat_allow(&chat->rate[id], p->at))
        return;
    p->targets = host ? ready & ~(1u << NX_NET_HOST_ID) : 1u << NX_NET_HOST_ID;
    ++chat->pending;
    deliver();
    if (host)
        show_line(id, text, len);
}

void coop_hear_chat(int from, const uint8_t *in, size_t len)
{
    int host = nx_net_is_host(coop.net);
    if (!coop.joined || !nx.ctx->in_level || (!host && !coop.ready_at))
        return;
    unsigned ready = players();
    int id = coop_told_chat(in, len, host, from, ready);
    if (!id || (host && nx_chat_muted(id)))
        return;
    if (host)
        send_line(id, (const char *)in + 2, len - 2, ready);
    else
        show_line(id, (const char *)in + 2, len - 2);
}

void nx_chat_edit(int ch)
{
    if (!coop.chat.typing)
        return;
    char *draft = coop.chat.draft;
    size_t len = strlen(draft);
    coop.chat.typed_at = nx_net_now_ms();
    if (ch == '\r' || ch == 27) {
        if (ch == '\r' && len)
            send_line(coop_me(), draft, len, players());
        close_line();
    } else if (ch == '\b' && len)
        draft[len - 1] = 0;
    else if (ch >= ' ' && ch <= '~' && len < COOP_CHAT_MAX)
        draft[len] = (char)ch;
}
