#define NX_LUAU_NET_NAMESPACED
#include "nx_engine.h"
#include "nx_menu.h"
#include "../get/nx_job.h"
#include "../get/nx_update.h"
#include "../net/nx_net.h"
#include "../online/nx_online.h"
#include "mod_match.h"
#include "mod_online.h"
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#ifdef _WIN32
#include <windows.h>
#include <GL/gl.h>
#endif

enum screen {
    MAIN,
    LIST,
    SKIPPED,
    DETAIL,
    CONFLICTS,
    CAMPAIGNS,
    CAMPAIGN,
    SLOTS,
    LEAVE,
    NETWORK,
    HOST,
    PORTS,
    JOIN,
    TOLD,
    BANS,
    ACCOUNT,
    PLAYED,
    SUPPORT,
    GET,
    GET_MOD,
    ASK,
    UPDATES
};
enum field { NO_FIELD, IP, ADVERTISE, PORT, CODE, KEY, NAME, LINK, JOIN_IP, JOIN_PORT };
static enum screen page;
static enum field focus;
static nx_fn orig_frame, orig_text;
static size_t selected, offset, offsets[UPDATES + 1], campaign, episode, slot_count;
static int skill = 1, reveal, wanted;
static enum screen came_from;
static nx_menu_slot slots[256];
static char ip[16] = "0.0.0.0", public_ip[16], port[6] = "27960", code[65], key[27];
static char remote_ip[16], remote_port[6] = "27960";
static int join_parts, suggested = 1 << IP, asking, aside, coming;
static const char COME_BACK[] = "mods/join.txt";
static unsigned char *conflicts;
static size_t conflicts_len;
enum { TAKE_ORDER = 980, OWN_ORDER, TO_MODS, TO_GET, SEE_WHY, RESTART, MATCH_ROWS = 4 };
enum { NEW_GAME = -1, NOT_BY_CHOICE = NX_MOD_DEPENDENCY };

static uint32_t bits(float f)
{
    uint32_t u;
    memcpy(&u, &f, 4);
    return u;
}

static size_t button_letters(int width) { return (size_t)((width - 12) / (16 * 0.77)); }

static int button(unsigned id, int x, int y, int w, const char *s)
{
    uint32_t a[13] = {0};
    uint64_t ret = 0;
    char clean[NX_MODS_TEXT_MAX + 1];
    nx_mod_text_ascii(clean, s);
    if (strlen(clean) > button_letters(w))
        strcpy(clean + button_letters(w) - 3, "...");
    a[0] = 0x6e7800u + id;
    a[1] = bits((float)x);
    a[2] = bits((float)y);
    a[3] = bits((float)w);
    a[4] = bits(28);
    for (char *c = clean; *c; ++c)
        *c = *c == '{' ? '}' : *c == '}' ? '{' : *c;
    if (nx_gstr_make(a + 5, clean, (uint32_t)strlen(clean)))
        return 0;
    if (nx_game_call("menu.button", a, 13, &ret))
        nx_gstr_free(a + 5);
    return (uint8_t)ret != 0;
}

static void text(int x, int y, int size, const char *s, size_t n)
{
    uint32_t a[14] = {0};
    a[0] = (uint32_t)x;
    a[1] = (uint32_t)y;
    a[9] = (uint32_t)size;
    for (int i = 10; i < 14; ++i)
        a[i] = bits(1);
    if (nx_gstr_make(a + 2, s, (uint32_t)n))
        return;
    if (nx_game_call("ui.draw_text", a, 14, NULL))
        nx_gstr_free(a + 2);
}

static void line(int x, int y, const char *s, size_t n) { text(x, y, 14, s, n); }

void nx_show_now(const char *s)
{
#ifdef _WIN32
    HDC device = wglGetCurrentDC();
    if (!device)
        return;
    glClear(GL_COLOR_BUFFER_BIT);
    line(20, 440, s, strlen(s));
    SwapBuffers(device);
#else
    (void)s;
#endif
}

static int block(int x, int y, int width, int lines, const char *text)
{
    char safe[517], *at = safe;
    int left = lines;
    nx_mod_text_ascii(safe, text);
    for (; left > 0 && *at; --left, y += 16) {
        size_t end = nx_text_fit(at, 14, width);
        if (left == 1 && at[end]) {
            nx_text_cut(at, 14, width);
            end = strlen(at);
        }
        line(x, y, at, end);
        for (at += end; *at == ' '; ++at)
            ;
    }
    return lines - left;
}

static void paragraph(int y, int lines, const char *text) { block(20, y, 600, lines, text); }

void nx_show_text(const char *s) { paragraph(240, 3, s); }

static void label(int y, const char *fmt, ...)
{
    char text[513];
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(text, sizeof text, fmt, ap);
    va_end(ap);
    paragraph(y, 2, text);
}

static void warnings(int y, int lines, int slot)
{
    char s[240];
    const char *at = nx.warnings[slot];
    for (unsigned left = nx.warned[slot]; left; --left) {
        size_t n = strcspn(at, "\n");
        int room = lines - (left > 1);
        if (!n || room < 1) {
            label(y, "and %u more, see mods/loader.log", left);
            return;
        }
        snprintf(s, sizeof s, "%.*s", (int)n, at);
        int used = block(20, y, 600, room, s);
        lines -= used;
        y += 16 * used;
        at += n + (at[n] == '\n');
    }
}

static void words(char *out, size_t cap, const char *word)
{
    size_t n = strlen(out);
    snprintf(out + n, cap - n, "%s%s", n ? ", " : "", word);
}

static int copy_text(const char *s)
{
    int done = 0;
#ifdef _WIN32
    size_t n = strlen(s) + 1;
    HGLOBAL memory = GlobalAlloc(GMEM_MOVEABLE, n);
    void *p = memory ? GlobalLock(memory) : NULL;
    if (p) {
        memcpy(p, s, n);
        GlobalUnlock(memory);
        if (OpenClipboard(GetActiveWindow())) {
            done = EmptyClipboard() && SetClipboardData(CF_TEXT, memory);
            CloseClipboard();
        }
    }
    if (memory && !done)
        GlobalFree(memory);
#else
    (void)s;
#endif
    return done;
}

static int paste_text(char *out, size_t cap)
{
    out[0] = 0;
#ifdef _WIN32
    if (OpenClipboard(GetActiveWindow())) {
        HANDLE memory = GetClipboardData(CF_TEXT);
        const char *p = memory ? GlobalLock(memory) : NULL;
        if (p) {
            snprintf(out, cap, "%.*s", (int)GlobalSize(memory), p);
            GlobalUnlock(memory);
        }
        CloseClipboard();
    }
#else
    (void)cap;
#endif
    return out[0] != 0;
}

static void set_page(enum screen next)
{
    if (next != page && page != MAIN)
        nx.notice[0] = 0;
    if (next == NETWORK && page != NETWORK)
        nx_match_refresh();
    if (page == LIST)
        aside = 0;
    offsets[page] = offset;
    offset = next < page ? offsets[next] : 0;
    page = next;
    focus = NO_FIELD;
    reveal = asking = 0;
}

static void pager(size_t total, size_t rows)
{
    if (offset && button(90, 362, 424, 130, "Previous"))
        offset -= rows;
    if (offset + rows < total && button(91, 500, 424, 100, "Next"))
        offset += rows;
}

#include "../get/page.inc"
#include "../get/update.inc"

static const char *mod_name(const nx_mod_record *m)
{
    return m->manifest.title[0] ? m->manifest.title : m->folder;
}

static const char new_mods[] = "Start the game again to see the new mods.";

static void mod_list(void)
{
    size_t order[NX_MODS_DISCOVERY_MAX], n = nx_menu_order(order);
    char s[192];
    int crowded = nx.skipped_count && nx_job_ready(), updated = nx_update_there();
    snprintf(s, sizeof s, crowded && updated ? "Mods (%u)" : "Mods (%u)    Nextural %s", (unsigned)n, NX_VERSION);
    block(20, crowded && !updated ? 8 : 12, crowded ? 150 : 600, 2, s);
    for (size_t i = offset; i < n && i < offset + 8; ++i) {
        nx_mod_record *m = &nx.set.mods[order[i]];
        nx_mod_version v = m->manifest.version;
        const char *state = nx_menu_enabled(order[i]) ? "[on]" : "[off]", *name = mod_name(m);
        int warning = m->build_warning || (m->slot >= 0 && nx.warnings[m->slot][0]);
        const char *mark = m->issue.code ? "  error" : warning ? "  warning" : "";
        char version[20] = "";
        if (m->manifest.title[0])
            snprintf(version, sizeof version, "  %u.%u.%u", v.major, v.minor, v.patch);
        size_t room = button_letters(600) - strlen(state) - 2 - strlen(version) - strlen(mark);
        int cut = strlen(name) > room;
        snprintf(s, sizeof s, "%s  %.*s%s%s%s", state, (int)room - (cut ? 3 : 0), name,
                 cut ? "..." : "", version, mark);
        if (button(100 + (unsigned)order[i], 20, 44 + 32 * (int)(i - offset), 600, s)) {
            selected = order[i];
            set_page(DETAIL);
            return;
        }
    }
    if (nx_job_added())
        label(n ? 306 : 60, new_mods);
    else if (!n) {
        if (nx_job_ready())
            label(150, "Or choose Get mods and take one from the list.");
        paragraph(60, 4,
                  "No mods here yet. Unpack each mod into a folder of its own inside the mods folder of "
                  "the game, so that there is a file like mods/hello_world/mod.txt. Then start the game "
                  "again.");
    } else if (n > 1)
        label(306, "If two mods change the same thing, the lower one wins.");
    if (nx.skipped_count) {
        snprintf(s, sizeof s, "Not loaded (%u)", (unsigned)nx.skipped_count);
        if (button(53, !crowded ? 408 : updated ? 276 : 240, 8, crowded && updated ? 208 : 212, s))
            set_page(SKIPPED);
    }
    if (nx_job_ready() && button(55, crowded && updated ? 490 : 470, 8, crowded && updated ? 130 : 150, "Get mods")) {
        nx_job_open();
        set_page(GET);
    }
    if (updated && button(56, crowded ? 156 : 350, 8, 114, "Updates"))
        open_updates(0);
    if (nx_online_there()) {
        const nx_player *me = nx_link_player();
        if (button(89, 20, 362, 180, me ? me->name : "Sign in")) {
            came_from = LIST;
            set_page(ACCOUNT);
            if (me)
                nx_link_refresh();
            else
                nx_link_sign_in();
        }
    }
    if (button(2, 20, 330, 180, "Campaigns"))
        set_page(CAMPAIGNS);
    if (nx.ctx->mode == NX_MODE_MODDED && button(3, 214, 330, 180, "Multiplayer"))
        set_page(NETWORK);
    if (button(52, 408, 330, 212, "Build support"))
        set_page(SUPPORT);
    const char *notice = nx.ctx->notice ? nx.ctx->notice
                         : nx.ctx->tainted && nx.ctx->ach_hooks_missing ? "The game may show achievement pop-ups while mods are active."
                                                                        : "";
    block(214, 362, 406, *notice ? 2 : 3, nx.notice);
    label(394, "%s", notice);
    pager(n, 8);
}

static void skipped(void)
{
    label(12, "Not loaded");
    size_t shown = nx.skipped_count < NX_COUNT(nx.skipped) ? nx.skipped_count : NX_COUNT(nx.skipped);
    for (size_t i = offset; i < shown && i < offset + 8; ++i)
        label(44 + 40 * (int)(i - offset), "%s", nx.skipped[i]);
    size_t gone = 0;
    while (gone < nx.set.active.enabled_count && !nx_menu_missing(gone))
        ++gone;
    if (gone < nx.set.active.enabled_count && button(54, 20, 358, 270, "Switch off missing"))
        nx_menu_forget();
    label(388, "%s", nx.notice);
    pager(shown, 8);
}

static void support(void)
{
    static const struct {
        const char *hook, *feature;
    } items[] = {{"fs.exists", "Asset existence checks"},
                 {"script.run_text", "Campaign registration"},
                 {"map.load_end", "Map start events"},
                 {"map.choose_next", "Campaign branching"},
                 {"save.before_load", "Save compatibility checks"},
                 {"save.loaded", "Store restore"},
                 {"frame.hud_drawn", "Script HUD"},
                 {"input.text", "Join code entry"},
                 {"beast.hurt_bone", "Damage events"},
                 {"beast.kill", "Death events"},
                 {"input.forward", "Action events"},
                 {"world.trace_entity", "Raycasts"}};
    size_t n = 0;
    label(14, "Unavailable on this game build");
    for (size_t i = 0; i < NX_COUNT(items); ++i)
        if (!nx_hook_ok(items[i].hook)) {
            if (n >= offset && n < offset + 8)
                label(54 + 32 * (int)(n - offset), "%s (%s)", items[i].feature, items[i].hook);
            ++n;
        }
    int has_data = 0;
    for (size_t i = 0; i < nx.ctx->table->n; ++i)
        if (nx.ctx->table->entries[i].kind == NX_K_GD && nx_hook_ok(nx.ctx->table->entries[i].id))
            has_data = 1;
    if (!has_data) {
        if (n >= offset && n < offset + 8)
            label(54 + 32 * (int)(n - offset), "Gameplay override keys");
        ++n;
    }
    if (!n)
        label(54, "All listed features available");
    pager(n, 8);
}

static size_t conflict_count(const nx_mod_record *m)
{
    return m->asset_conflicts + (m->slot >= 0 ? nx.gameplay_conflicts[m->slot] : 0);
}

static void detail(void)
{
    nx_mod_record *m = &nx.set.mods[selected];
    nx_mod_manifest *v = &m->manifest;
    size_t order[NX_MODS_DISCOVERY_MAX], n = nx_menu_order(order), place = 0, count = conflict_count(m);
    int on = nx_menu_enabled(selected);
    char s[48];
    if (v->title[0]) {
        label(24, "%s  %u.%u.%u", v->title, v->version.major, v->version.minor, v->version.patch);
        label(86, "%s / %s", v->scope == NX_MOD_GLOBAL ? "Global" : "Campaign scope",
              v->net ? "Uses multiplayer" : "Offline");
    } else
        label(24, "%s", m->folder);
    if (v->author[0])
        label(54, "Author  %s", v->author);
    if (m->replaces_base_map)
        label(118, "Replaces a map of the game");
    if (count) {
        snprintf(s, sizeof s, "Conflicts (%u)", (unsigned)count);
        if (button(13, 390, 112, 230, s)) {
            free(conflicts);
            if (nx_file_read("mods/conflicts.log", 1u << 20, &conflicts, &conflicts_len) && conflicts_len)
                set_page(CONFLICTS);
            else
                nx_notice("Could not read mods/conflicts.log. Check the file and try again.");
            return;
        }
    }
    if (m->issue.code) {
        const char *reason = strstr(m->issue.text, ": error: ");
        reason = reason ? reason + 9 : m->issue.text;
        if (m->issue.line)
            snprintf(s, sizeof s, "mod.txt line %u:", m->issue.line);
        else
            snprintf(s, sizeof s, "Not running:");
        line(20, 150, s, strlen(s));
        paragraph(166, 4, reason);
    } else if (m->slot >= 0 && nx.warnings[m->slot][0])
        warnings(150, 5, m->slot);
    else if (m->build_warning)
        label(150, "Made for a different version of the game");
    if ((on || !m->issue.code || (int)m->issue.code >= NOT_BY_CHOICE) &&
        button(10, 20, 245, 170, on ? "Disable" : "Enable"))
        nx_menu_toggle(selected);
    while (place < n && order[place] != selected)
        ++place;
    if (place && button(11, 205, 245, 170, "Move up"))
        nx_menu_move(selected, -1);
    if (place + 1 < n && button(12, 390, 245, 170, "Move down"))
        nx_menu_move(selected, 1);
    if (n > 1)
        label(280, "Place %u of %u in the list. A lower mod wins.",
              (unsigned)place + 1, (unsigned)n);
    paragraph(304, 5, v->description);
    label(388, "%s", nx.notice);
}

static void conflict_page(void)
{
    const char *self = nx.set.mods[selected].folder, *at = (const char *)conflicts;
    const nx_mod_record *playing = nx_slot(nx.active_slot);
    size_t n = 0;
    label(12, "Conflicts of %s", mod_name(&nx.set.mods[selected]));
    for (const char *end = at ? at + conflicts_len : NULL, *next; at < end; at = next) {
        const char *stop = memchr(at, '\n', (size_t)(end - at));
        char row[1024], text[400], others[200] = "", *what, *winner;
        next = stop ? stop + 1 : end;
        snprintf(row, sizeof row, "%.*s", (int)((stop ? stop : end) - at), at);
        strtok(row, "\t");
        what = strtok(NULL, "\t");
        winner = strtok(NULL, "\t");
        int here = winner && !strcmp(winner, self);
        for (char *other; winner && (other = strtok(NULL, "\t"));) {
            here |= !strcmp(other, self);
            if (playing && !strcmp(other, playing->folder) && strcmp(winner, "_game")) {
                char *second = winner;
                winner = other;
                other = second;
            }
            words(others, sizeof others, !strcmp(other, "_game") ? "the game" : other);
        }
        if (!here || n++ < offset || n > offset + 8)
            continue;
        snprintf(text, sizeof text, "%.180s: %s wins over %.160s", what,
                 !strcmp(winner, "_game") ? "the game" : winner, others);
        label(44 + 36 * (int)(n - 1 - offset), "%s", text);
    }
    paragraph(340, 3, "A mod lower in the list wins. Move a mod on its page to change that. While you play a "
                      "campaign, its mod wins over all others.");
    pager(n, 8);
}

static nx_mod_episode *selected_episode(nx_mod_manifest *m)
{
    nx_manifest_campaign *c = &m->campaigns[campaign];
    if (episode < c->episode_count)
        for (size_t i = 0; i < m->episode_count; ++i)
            if (!strcmp(m->episodes[i].id, c->episodes[episode]))
                return &m->episodes[i];
    return NULL;
}

int nx_menu_level(const char *map)
{
    uint32_t s[7];
    uint64_t ret = 0;
    if (!nx_hook_ok("episode.find_level") || nx_gstr_make(s, map, (uint32_t)strlen(map))) {
        nx_log("episode.find_level map=%s result=unavailable", map);
        return 0;
    }
    if (nx_game_call("episode.find_level", s, 7, &ret)) {
        nx_gstr_free(s);
        nx_log("episode.find_level map=%s result=call_failed", map);
        return 0;
    }
    nx_log("episode.find_level map=%s result=%d", map, (int32_t)ret);
    return (int32_t)ret;
}

int nx_menu_start(const char *map, int difficulty)
{
    const char *listed = nx_registry_listed(nx.registry, map);
    int level = map[0] ? nx_menu_level(listed) : 0;
    int *p = (int *)(uintptr_t)nx_addr_of("menu.skill");
    uint32_t arg = (uint32_t)level;
    if (level <= 0 && map[0] && strcmp(map, NX_FIRST_MAP))
        return 0;
    if (!p || !nx_hook_ok("episode.start")) {
        nx_log("episode.start map=%s missing menu.skill or episode.start", map);
        return 0;
    }
    *p = difficulty;
    if (nx_call_special("episode.start", "eax=level", &arg, 1, NULL)) {
        void *name = (void *)(uintptr_t)nx_addr_of("map.name");
        uint32_t s[7];
        if (listed != map && strcmp(listed, map) && name && !nx_gstr_make(s, map, (uint32_t)strlen(map))) {
            nx_gstr_free(name);
            memcpy(name, s, sizeof s);
        }
        return 1;
    }
    nx_log("episode.start map=%s call failed", map);
    return 0;
}

static void campaigns(void)
{
    size_t n = 0;
    int waiting = 0;
    char off[200] = "";
    label(12, "Campaigns");
    for (size_t i = 0; nx.ctx->mode == NX_MODE_MODDED && i < nx.set.enabled_count; ++i) {
        nx_mod_record *m = nx_slot((int)i);
        if (!m->enabled)
            continue;
        for (size_t j = 0; j < m->manifest.campaign_count; ++j, ++n) {
            if (n >= offset && n < offset + 8 &&
                button(400 + (unsigned)n, 20, 44 + 32 * (int)(n - offset), 600,
                       m->manifest.campaigns[j].title)) {
                selected = nx.set.order[i];
                campaign = j;
                episode = 0;
                set_page(CAMPAIGN);
                return;
            }
        }
    }
    for (size_t i = 0; i < nx.set.count; ++i)
        if ((nx.set.mods[i].manifest.campaign_count || nx.set.mods[i].trimmed == NX_MOD_TRIMMED_CAMPAIGN) &&
            (nx.ctx->mode != NX_MODE_MODDED || !nx.set.mods[i].enabled)) {
            words(off, sizeof off, mod_name(&nx.set.mods[i]));
            waiting |= !nx.set.mods[i].issue.code && nx_menu_enabled(i);
        }
    if (off[0])
        label(n ? 340 : 60, n ? "Not running: %s" : "These mods have campaigns, but are not running: %s", off);
    if (!n)
        paragraph(off[0] ? 100 : 60, 3,
                  nx.ctx->safe_mode ? "This start runs without mods. Switch off the mod that crashes, then "
                                      "start the game again."
                  : waiting ? "Start the game again to play what you have switched on."
                  : off[0] ? "Go back and choose the mod in the list. Its page has Enable, or says why the mod "
                             "does not run. Then start the game again."
                  : nx_job_added() ? new_mods
                                   : "No mod with a campaign is installed.");
    pager(n, 8);
}

static void begin_game(int slot, int agreed)
{
    nx_mod_record *m = &nx.set.mods[selected];
    nx_mod_episode *ep = selected_episode(&m->manifest);
    char map[59];
    wanted = slot;
    if (!agreed && nx.ctx->in_level) {
        came_from = page;
        set_page(LEAVE);
        return;
    }
    if (slot != NEW_GAME) {
        nx_save_context context = {m->folder, m->manifest.campaigns[campaign].id};
        if (nx_menu_load(context, slot))
            set_page(MAIN);
    } else if (!ep || !nx_namespace(m->folder, ep->maps[0], map))
        nx_notice("Episode is unavailable");
    else if (!nx_map_present(map)) {
        char s[160];
        snprintf(s, sizeof s, "Map %s is not in the mod %s: it has no file map.mdx4. Look at how to install "
                              "this mod.", ep->maps[0], m->folder);
        nx_notice(s);
    } else if (nx_menu_start(map, skill)) {
        nx_store_new_run(m->slot);
        set_page(MAIN);
    } else
        nx_notice("Episode is unavailable");
}

static void leave_game(void)
{
    block(320, 80, 300, 1, "End current game?");
    int yes = button(60, 320, 108, 140, "Yes");
    if (yes || button(61, 480, 108, 140, "No")) {
        set_page(came_from);
        if (yes)
            begin_game(wanted, 1);
    }
}

static const char *slot_name(int slot, char out[24])
{
    snprintf(out, 24, slot ? "Slot %d" : "Quick save", slot);
    return out;
}

static size_t find_slots(nx_save_context context)
{
    slot_count = nx_menu_slots(context, slots, NX_COUNT(slots));
    for (size_t i = 0; i < slot_count; ++i)
        nx_menu_describe(context, &slots[i]);
    return slot_count;
}

static void campaign_screen(void)
{
    static const struct {
        int id;
        const char *name;
    } skills[] = {{0, "Visitor"},    {1, "Pushover"},         {2, "Warrior"}, {3, "Dominator"},
                  {4, "Subjugator"}, {7, "Not that MAXED"}, {5, "MAXED"}};
    nx_mod_record *m = &nx.set.mods[selected];
    nx_manifest_campaign *c = &m->manifest.campaigns[campaign];
    nx_mod_episode *ep = selected_episode(&m->manifest);
    nx_save_context context = {m->folder, c->id};
    char s[100], number[24];
    size_t at = 0;
    label(12, "%s", c->title);
    if (c->endless)
        nx_floor_choose();
    if (page == SLOTS) {
        for (size_t i = offset; i < slot_count && i < offset + 8; ++i) {
            int y = 44 + 32 * (int)(i - offset);
            slot_name(slots[i].number, number);
            int go = button(500 + (unsigned)i, 20, y, 270, slots[i].title[0] ? slots[i].title : number);
            snprintf(s, sizeof s, "%s  %s", number, slots[i].skill);
            block(300, y, 330, 1, s);
            block(300, y + 15, 330, 1, slots[i].when);
            if (go) {
                begin_game(slots[i].number, 0);
                return;
            }
        }
        if (!slot_count)
            label(60, "No saves in this campaign yet. Save from the game's own menu while you play it.");
        paragraph(310, 6, nx.notice);
        pager(slot_count, 8);
        return;
    }
    if (!ep || !m->enabled)
        return;
    snprintf(s, sizeof s, "Episode: %s", ep->title);
    if (button(16, 20, 56, 420, s))
        episode = (episode + 1) % c->episode_count;
    while (at + 1 < NX_COUNT(skills) && skills[at].id != skill)
        ++at;
    snprintf(s, sizeof s, "Skill: %s", skills[at].name);
    if (button(17, 20, 96, 420, s))
        skill = skills[(at + 1) % NX_COUNT(skills)].id;
    if (button(18, 20, 150, 180, "New")) {
        begin_game(NEW_GAME, 0);
        return;
    }
    if (button(19, 218, 150, 180, "Continue")) {
        if (find_slots(context))
            begin_game(slots[0].number, 0);
        else
            nx_notice("No saves in this campaign");
        return;
    }
    if (button(20, 420, 150, 180, "Slots")) {
        find_slots(context);
        set_page(SLOTS);
        return;
    }
    paragraph(196, 4, c->description);
    warnings(270, 3, m->slot);
    paragraph(328, 5, nx.notice);
}

static void field(enum field which, unsigned id, int x, int y, int w, char *s, const char *empty)
{
    char shown[80];
    size_t n = strlen(s), room = button_letters(w) - 1;
    if (focus != which) {
        if (button(id, x, y, w, n ? s : empty)) {
            focus = which;
            if (which == PORT || which == JOIN_PORT)
                suggested |= 1 << which;
        }
        return;
    }
    snprintf(shown, sizeof shown, "%s%c", s + (n > room ? n - room : 0), nx_net_now_ms() / 500 % 2 ? '_' : ' ');
    button(id, x, y, w, shown);
}

static char link_code[NX_LINK_CODE_LEN + 2];

static void paste(void)
{
    char text[256], plain[NX_CODE_LEN + 1], *from, *s = focus == LINK ? link_code : focus == KEY || (!focus && join_parts) ? key : code;
    size_t n = 0, cap = s == link_code ? sizeof link_code : s == key ? sizeof key : sizeof code;
    if (!paste_text(text, sizeof text)) {
        nx_notice("There is no text to paste.");
        return;
    }
    if (s == code && nx_code_read(text, plain)) {
        nx_code_show(plain, code);
        nx.notice[0] = 0;
        suggested &= ~(1 << CODE);
        return;
    }
    from = strstr(text, "ZT-");
    if (!from || s == key)
        for (from = text; *from == ' ' || (unsigned char)*from < 32;)
            if (!*from++)
                return;
    if (strlen(from) > 26 && s == key && strrchr(from, '-'))
        from = strrchr(from, '-') + 1;
    while (n + 1 < cap && from[n] > 32 && from[n] < 127) {
        s[n] = from[n];
        ++n;
    }
    s[n] = 0;
    nx.notice[0] = 0;
    suggested &= ~(1 << (s == link_code ? LINK : s == key ? KEY : CODE));
}

#include "../online/pages.inc"

static void suggest_address(void)
{
    uint32_t own = nx_net_own_ip();
    if (public_ip[0] || !own)
        return;
    snprintf(public_ip, sizeof public_ip, "%u.%u.%u.%u", own >> 24, own >> 16 & 255, own >> 8 & 255,
             own & 255);
    suggested |= 1 << ADVERTISE;
}

static const char *last_code(void)
{
    static char parts[65];
    snprintf(parts, sizeof parts, "ZT-%s:%s-%s", remote_ip, remote_port, key);
    return join_parts ? parts : code;
}

static void join_now(void)
{
    if (nx_session_join(last_code())) {
        aside = coming = 0;
        suggested |= 1 << CODE | 1 << KEY;
        set_page(NETWORK);
    } else
        nx_notice(nx_author()  ? NX_MSG_ALONE
                  : join_parts ? "Check the address, the port and the key: the key has 26 letters and digits."
                               : "This is not a whole join code. A short one has twelve letters and digits, a long "
                                 "one starts with ZT-.");
}

static struct {
    const char *says;
    uint64_t until;
} copied;

static void copied_say(const char *says)
{
    copied.says = says;
    copied.until = nx_net_now_ms() + 5000;
    nx_notice(says);
}

#include "../online/play.inc"

static int note(int y, int lines)
{
    int more = block(20, y, 600, lines, nx_session_note()) - 3;
    return more > 0 ? 16 * more : 0;
}

static void friend_update(int x, int y, int width)
{
    int behind = nx_session_behind();
    if (behind && nx_update_there() && button(FRIENDS, x, y, width, "Update"))
        open_updates(behind);
}

static void keep_code(void)
{
    const char *last = last_code();
    if (nx_file_io.remove_file(NULL, COME_BACK) && (join_parts ? key : code)[0])
        nx_file_write(COME_BACK, last, strlen(last), 0);
}

static void come_back(int modded)
{
    unsigned char *kept;
    size_t len, n = 0;
    if (!nx_file_read(COME_BACK, sizeof code - 1, &kept, &len))
        return;
    while (n < len && kept[n] > 32 && kept[n] < 127) {
        code[n] = (char)kept[n];
        ++n;
    }
    code[n] = 0;
    free(kept);
    nx_file_io.remove_file(NULL, COME_BACK);
    suggested |= 1 << CODE;
    coming = n && modded;
    if (coming)
        nx_session_say("Your mods have changed. Now join once more: MODS, Multiplayer, Join the last session again.");
}

static void take_order(void)
{
    if (!nx_match_take())
        return;
    keep_code();
    nx_match_clear();
    nx_session_say("Your game has the host's order now. Start the game again, then join once more.");
    if (may_restart())
        restart_now();
}

static void own_order(int y)
{
    paragraph(y, 1, "Your mods run in a host's order. Your own order is kept.");
    if (button(OWN_ORDER, 20, y + 22, 210, "My order back") && nx_match_back())
        nx_session_say("Your own order is back. Start the game again to use it.");
}

static const char *apart(void)
{
    return nx_match_takes() ? "You cannot join yet, because of the order of your mods." : "You cannot join yet. The mods are not the same.";
}

static void mods_apart(void)
{
    char s[160];
    size_t n = (size_t)nx_match_lines();
    unsigned todo = nx_match_todo();
    int y = 44;
    if (offset >= n)
        offset = 0;
    snprintf(s, sizeof s, n > MATCH_ROWS ? "%s There are %u differences. Here are %u to %u." : "%s", apart(), (unsigned)n, (unsigned)offset + 1,
             (unsigned)(n < offset + MATCH_ROWS ? n : offset + MATCH_ROWS));
    y += 16 * block(20, y, 600, 2, s) + 12;
    for (size_t i = offset; i < n && i < offset + MATCH_ROWS; ++i)
        y += 16 * block(20, y, 600, 3, nx_match_line((int)i)) + 8;
    if (nx_match_takes()) {
        y += 16 * block(20, y, 600, 4, may_restart() ? "The button takes over the host's order and starts the game again. Then join once more. Your own "
                                                       "order is kept, and this page has a button that brings it back."
                                                     : "The button takes over the host's order. Then start the game again and join once more. Your own "
                                                       "order is kept, and this page has a button that brings it back.") + 12;
        if (button(TAKE_ORDER, 20, y, 300, "Use the host's order"))
            take_order();
    } else {
        block(20, 312, 600, 2, todo & NX_MATCH_CHANGE    ? "Change this in your game, start it again, then join once more."
                               : todo & NX_MATCH_RESTART ? "Start the game again, then join once more."
                                                         : "Only the host can change this. Tell your friend, and join once more when it is done.");
        if (button(TO_MODS, 20, 346, 130, "MODS"))
            set_page(LIST);
        if (todo & NX_MATCH_GET && nx_job_ready() && button(TO_GET, 170, 346, 130, "Get mods")) {
            nx_job_open();
            set_page(GET);
        }
        if (todo & NX_MATCH_UPDATE)
            friend_update(320, 346, 130);
        pager(n, MATCH_ROWS);
    }
}

static void fitted(int x, int y, int width, char *name)
{
    int size = 14;
    while (size > 10 && nx_text_width(name, strlen(name), size) > width)
        --size;
    nx_text_cut(name, size, width);
    text(x, y, size, name, strlen(name));
}

static void hosting(int down, const nx_online_view *v)
{
    char s[200];
    nx_luau_net_peer peers[NX_NET_PEERS_MAX];
    size_t n = nx_session_players(peers, NX_COUNT(peers));
    friend_update(530, 120 + down, 90);
    if (v->step) {
        online_code(v, 120 + down);
    } else {
        if (button(31, 20, 120 + down, 240, reveal ? "Hide join code" : "Reveal join code"))
            reveal = !reveal;
        if (button(49, 280, 120 + down, 240, "Copy join code"))
            copied_say(nx_session_code(s) && copy_text(s) ? "Join code copied." : "Could not copy the join code.");
        if (reveal && nx_session_code(s))
            label(158 + down, "%s", s);
    }
    if (nx_session_bans(NULL, NULL, 0, 0) >= 0 && button(48, 20, 188 + down, 240, "Banned players"))
        set_page(BANS);
    int trouble = v->why || v->missed, y = 266 + down;
    if (!trouble) {
        exit_button(260 + down, 240);
        y += 30;
    }
    for (size_t i = 0; i < n; ++i) {
        int row = 188 + down + 32 * (int)i, signed_in = 1;
        if (v->step || nx_link_linked())
            nx_name_of((int)peers[i].id, &signed_in);
        fitted(280, row, 232, peers[i].name);
        snprintf(s, sizeof s, "%.0f ms%s", peers[i].ping, signed_in ? "" : ", not signed in");
        block(280, row + 15, 232, 1, s);
        if (button(800 + peers[i].id, 520, row, 100, "Kick"))
            nx_session_kick(peers[i].id);
    }
    if (!n)
        block(280, 196 + down, 340, 2, v->step ? "No other player is here. Send your friends the code."
                                               : "No other player is here. Send your friend the join code.");
    if (v->why)
        for (size_t i = 0, end = (size_t)snprintf(s, sizeof s, "%s%s", v->why == NX_WHY_OLD_CODE ? "" : TRIES_AGAIN " ", nx_online_way_out()); i < end; ++i)
            s[i] = s[i] == '\n' ? ' ' : s[i];
    else if (v->missed)
        snprintf(s, sizeof s, "Perhaps your routers do not let the games meet. The old way then helps: "
                              "forward UDP port 27960 and send the old join code.");
    else if (n && !nx.ctx->in_level)
        snprintf(s, sizeof s, "Start a map. The others come along.");
    else if (v->step || n)
        snprintf(s, sizeof s, "%s", n ? "" : "They choose Join and type the code.");
    else
        snprintf(s, sizeof s, "Over the internet, your router must forward UDP port %s to this computer.", port);
    y += 16 * block(20, y, 240, 6, s);
    if (n && !trouble && y <= 348)
        block(20, y, 240, 2, "Kicked players are under Banned players.");
}

static void network(void)
{
    char s[100];
    int status = nx_session_state();
    nx_online_view v = online_view();
    aside = aside && !status && nx_match_lines();
    label(20, "Multiplayer");
    if (page == BANS && status == 1) {
        char names[8][96];
        int indices[8];
        int n = nx_session_bans(names, indices, (int)offset, 8);
        label(44, "Banned players. If the game does not know the account of a player, the ban ends after 24 hours.");
        for (int j = 0; j < 8 && (int)offset + j < n; ++j) {
            snprintf(s, sizeof s, "Unban %.84s", names[j]);
            if (button(700 + (unsigned)indices[j], 20, 86 + 32 * j, 600, s)) {
                if (nx_session_unban(indices[j]))
                    offset = 0;
                return;
            }
        }
        if (n <= 0)
            label(86, "Nobody is banned. A player you kick on the page before this one is listed here.");
        else
            pager((size_t)n, 8);
        return;
    }
    if (v.step == NX_ONLINE_FAILED) {
        online_failed(&v);
    } else if (v.step && status != 3 && (!v.host || !*v.code)) {
        online_joining(&v);
    } else if (status) {
        label(44, "%s", v.host       ? hosting_line(&v)
                        : status == 1 ? "Hosting"
                        : status == 2 ? "Joining"
                                      : "Connected");
        int down = note(64, 4);
        if (status == 1)
            hosting(down, &v);
        else if (status == 3 && (!nx.ctx->in_level || nx_session_lobby()))
            label(130 + down, "Your game starts together with the host's next map.");
        if (button(30, 20, (status == 1 ? 224 : 280) + down, 240, "Leave session")) {
            nx_session_leave();
            set_page(NETWORK);
        }
    } else if (page == NETWORK && nx_match_lines() && !aside) {
        mods_apart();
    } else if (page == TOLD) {
        told_page();
    } else if (page == HOST && nx_online_there()) {
        host_page();
    } else if (page == HOST || page == PORTS) {
        label(66, "Listen on (0.0.0.0 is every network) and UDP port");
        field(IP, 32, 20, 96, 260, ip, "Enter IPv4 address");
        field(PORT, 33, 302, 96, 132, port, "Port");
        label(140, "Address your friend uses. At home this is the one shown; over the internet it is "
                   "your public IPv4 address.");
        field(ADVERTISE, 42, 20, 176, 260, public_ip, "Enter IPv4 address");
        if (button(34, 20, 232, 220, "Start hosting")) {
            const char *problem =
                nx_session_host(ip, public_ip, (unsigned)strtoul(port, NULL, 10));
            if (!problem)
                set_page(NETWORK);
            if (problem)
                nx_notice(problem);
        }
    } else if (page == JOIN) {
        if (button(43, 20, 60, 320, join_parts ? "Use join code" : "Enter address and key")) {
            join_parts = !join_parts;
            focus = join_parts ? JOIN_IP : CODE;
            nx.notice[0] = 0;
        }
        if (join_parts) {
            label(92, "The host's address, the UDP port and the key");
            field(JOIN_IP, 44, 20, 110, 252, remote_ip, "Host IPv4 address");
            field(JOIN_PORT, 45, 286, 110, 110, remote_port, "Port");
            field(KEY, 46, 20, 154, 480, key, "Session key");
        } else {
            field(CODE, 35, 20, 110, 600, code, "Enter join code");
            say(146, nx_online_there() ? "Type the short code from your friend, or copy\nit and choose Paste. A long old join code\n"
                                         "goes here too."
                                       : "Copy the join code your friend sent you, then\nchoose Paste here.");
        }
        if (button(36, 20, 212, 200, "Join session"))
            join_now();
        if (page == JOIN && button(50, 240, 212, 120, "Paste"))
            paste();
        if (page == JOIN && button(51, 380, 212, 120, "Clear")) {
            char *s2 = join_parts ? key : code;
            s2[0] = 0;
            focus = join_parts ? KEY : CODE;
            nx.notice[0] = 0;
        }
        if (nx.ctx->in_level)
            label(260, "Joining ends the game you are playing now.");
    } else {
        int down = 0, why = nx_match_lines();
        if (why)
            paragraph(40, 2, apart());
        else
            down = note(40, 6);
        if (button(37, 20, 96 + down, 210, "Host")) {
            open_play(HOST);
            suggest_address();
        }
        if (button(38, 252, 96 + down, 210, "Join"))
            open_play(JOIN);
        friend_update(482, 96 + down, 138);
        if ((join_parts ? key : code)[0] && !nx_session_over() && button(39, 20, 140 + down, 442, "Join the last session again"))
            join_now();
        if (why && button(SEE_WHY, 482, 140 + down, 138, "See why"))
            aside = 0;
        label(196 + down, "The name other players see");
        const nx_player *me = nx_link_player();
        if (me) {
            nx_net_shown_name(s, me->id, me->name);
            label(222 + down, "%s, the name of your account.", s);
        } else
            field(NAME, 47, 20, 216 + down, 442, nx_session_name(), "Enter your name");
        if (nx_match_kept())
            own_order(262 + down);
        else
            paragraph(262 + down, 4, "Both players need the same mods switched on. One of you chooses Host and sends the code to the "
                                     "other, who chooses Join.");
        if (nx_online_there() && button(77, 20, 330 + down, 210, "Account")) {
            came_from = NETWORK;
            set_page(ACCOUNT);
            nx_link_refresh();
        }
        if (nx_online_there() && button(78, 252, 330 + down, 210, "Played with"))
            set_page(PLAYED);
    }
    if (copied.says && (status != 1 || nx_net_now_ms() > copied.until)) {
        if (!strcmp(nx.notice, copied.says))
            nx.notice[0] = 0;
        copied.says = NULL;
    }
    block(20, 380, status == 1 ? 240 : 600, 2, nx.notice);
}

static int on_main_page(void)
{
    const int *open = (const int *)(uintptr_t)nx_addr_of("menu.open"),
              *p = (const int *)(uintptr_t)nx_addr_of("menu.page");
    const int *game = (const int *)(uintptr_t)nx_addr_of("game.state");
    return open && *open == 1 && p && *p == 0 && (!game || *game != -25);
}

static void text_input(int ch)
{
    if (!nx_main_thread() || !on_main_page() || !focus) {
        ((void (*)(int))orig_text)(ch);
        return;
    }
    char *s = focus == IP          ? ip
              : focus == ADVERTISE ? public_ip
              : focus == PORT      ? port
              : focus == JOIN_IP   ? remote_ip
              : focus == JOIN_PORT ? remote_port
              : focus == KEY       ? key
              : focus == NAME      ? nx_session_name()
              : focus == LINK      ? link_code
                                   : code;
    int address = focus == IP || focus == ADVERTISE || focus == JOIN_IP;
    int port_number = focus == PORT || focus == JOIN_PORT;
    size_t cap = address                           ? sizeof ip
                 : port_number                     ? sizeof port
                 : focus == KEY                    ? sizeof key
                 : focus == NAME                   ? NX_NET_PEER_NAME_MAX + 1
                 : focus == LINK                   ? sizeof link_code
                                                   : sizeof code;
    if (ch == 22 && (focus == CODE || focus == KEY || focus == LINK)) {
        paste();
        return;
    }
    if (ch >= 32 && ch <= 126 &&
        (focus == CODE || focus == KEY || focus == NAME || focus == LINK || (ch >= '0' && ch <= '9') ||
         (address && ch == '.'))) {
        if (suggested >> focus & 1)
            s[0] = 0;
        size_t n = strlen(s);
        if (n + 1 < cap) {
            s[n] = (char)ch;
            s[n + 1] = 0;
        }
        nx.notice[0] = 0;
    } else if (ch == 8 && s[0]) {
        s[strlen(s) - 1] = 0;
        nx.notice[0] = 0;
    } else if (ch == 13 && (focus == CODE || focus == KEY))
        join_now();
    else if (ch == 13 && focus == LINK)
        link_now();
    else if (ch == 13 || ch == 27)
        focus = NO_FIELD;
    if (focus)
        suggested &= ~(1 << focus);
}

static const char *load_hint(void)
{
    if (!nx.ctx->tainted)
        return "";
    if (nx_save_current().mod)
        return "The saves of this campaign. Normal saves come back when all mods are off.";
    for (size_t i = 0; i < nx.set.enabled_count; ++i)
        if (nx_slot((int)i)->enabled && nx_slot((int)i)->manifest.campaign_count)
            return "Only modded saves. Campaign saves: MODS, Campaigns, Slots. Normal saves come back when all "
                   "mods are off.";
    return "Only modded saves. Normal saves come back when all mods are off.";
}

static void draw(void)
{
    if (nx_main_thread() && nx.ctx->mode == NX_MODE_MENU_ONLY)
        nx_link_poll();
    if (!nx_main_thread() || !on_main_page()) {
        const int *shown = (const int *)(uintptr_t)nx_addr_of("menu.page");
        static int last;
        set_page(MAIN);
        orig_frame();
        if (nx_main_thread() && shown) {
            if (*shown != last)
                nx.notice[0] = 0;
            last = *shown;
            if (last == 3 || last == 4)
                paragraph(394, 3, last == 4 && !nx.notice[0] ? load_hint() : nx.notice);
        }
        return;
    }
    nx_campaign_menu_ready();
#ifdef _WIN32
    nx_test_run_menu();
#endif
    if (page == MAIN && !nx.host_prompt && !online_view().step && wants_update_page())
        set_page(ASK);
    if (page == MAIN && !nx.host_prompt) {
        orig_frame();
        nx_menu_presented();
        if (on_main_page()) {
            char stopped[160] = "", failed[160] = "";
            for (int i = 0; nx_slot(i); ++i)
                if (nx_script_stopped(i))
                    words(stopped, sizeof stopped, mod_name(nx_slot(i)));
            for (size_t i = 0; i < nx.set.count; ++i)
                if (nx.set.mods[i].requested && nx.set.mods[i].issue.code)
                    words(failed, sizeof failed, mod_name(&nx.set.mods[i]));
            for (size_t i = 0; i < nx.set.active.enabled_count; ++i)
                if (nx_menu_missing(i))
                    words(failed, sizeof failed, nx.set.active.enabled[i]);
            char say[256] = "";
            if (nx.ctx->notice)
                snprintf(say, sizeof say, "%s", nx.ctx->notice);
            else if (nx.list_damaged)
                strcpy(say, "Part of the list of mods in mods/active.txt cannot be read, see MODS.");
            else if (failed[0])
                snprintf(say, sizeof say, "Not running, see MODS: %s", failed);
            else if (stopped[0])
                snprintf(say, sizeof say, "Script stopped: %s", stopped);
            else if (nx.skipped_count && !nx.set.count)
                strcpy(say, "The mods folder has nothing that can be loaded, see MODS.");
            else if (!nx_session_state() || !nx.ctx->in_level)
                snprintf(say, sizeof say, "%s", *nx_session_note() ? nx_session_note() : *nx_online_line() ? nx_online_line() : update_line());
            block(12, 200, 200, 14, say);
            if (button(0, 512, 440, 120, "MODS"))
                set_page(LIST);
            nx_coop_exit_line(say, sizeof say);
            label(6, "%s", say);
        }
        return;
    }
    nx_menu_presented();
    if (nx.api.ui_rect)
        nx.api.ui_rect(nx.api.ctx, 0, 0, 1, 1, 0x000000B0);
    if (nx.host_prompt) {
        nx_mod_record *m = nx_slot(nx.host_prompt - 1);
        if (!m || !m->enabled) {
            nx.host_prompt = 0;
            return;
        }
        label(96, "%s requests a multiplayer host session", m->folder);
        if (button(40, 20, 180, 200, "Configure host")) {
            nx.host_prompt = 0;
            set_page(HOST);
        }
        if (button(41, 260, 180, 200, "Decline")) {
            nx.host_prompt = 0;
            set_page(MAIN);
        }
        return;
    }
    enum screen previous = page;
    switch (page) {
    case LIST:
        mod_list();
        break;
    case SKIPPED:
        skipped();
        break;
    case SUPPORT:
        support();
        break;
    case DETAIL:
        detail();
        break;
    case CONFLICTS:
        conflict_page();
        break;
    case GET:
        get_list();
        break;
    case GET_MOD:
        get_mod();
        break;
    case ASK:
        ask_updates();
        break;
    case UPDATES:
        updates();
        break;
    case LEAVE:
        leave_game();
        break;
    case CAMPAIGNS:
        campaigns();
        break;
    case CAMPAIGN:
    case SLOTS:
        campaign_screen();
        break;
    case ACCOUNT:
        account();
        break;
    case PLAYED:
        played_with();
        break;
    default:
        network();
        break;
    }
    if (nx.restart || nx_match_todo() & NX_MATCH_RESTART) {
        if (page == UPDATES || page == ASK || !may_restart())
            block(170, 432, 190, 1, "Restart to apply");
        else if (button(RESTART, 170, 424, 170, "Start again")) {
            if (nx_match_lines() || coming)
                keep_code();
            restart_now();
        }
    }
    if (page == previous && page != ASK && button(1, 20, 424, 130, "Back")) {
        switch (page) {
        case LIST:
            set_page(MAIN);
            break;
        case SLOTS:
            set_page(CAMPAIGN);
            break;
        case CAMPAIGN:
            set_page(CAMPAIGNS);
            break;
        case CONFLICTS:
            set_page(DETAIL);
            break;
        case GET:
            if (nx_job_look().state == NX_JOB_LISTING && !nx_job_look().updating)
                nx_job_stop();
            nx_job_seen();
            set_page(LIST);
            break;
        case GET_MOD:
            nx_job_seen();
            set_page(GET);
            break;
        case UPDATES:
            set_page(for_friend ? NETWORK : LIST);
            break;
        case LEAVE:
        case ACCOUNT:
            set_page(came_from);
            break;
        case PORTS:
            set_page(nx_online_there() ? HOST : NETWORK);
            break;
        case NETWORK:
            if (online_view().step == NX_ONLINE_FAILED)
                nx_online_leave();
            else if (nx_match_lines() && !aside && !nx_session_state()) {
                aside = 1;
                offset = 0;
            }
            else
                set_page(LIST);
            break;
        case JOIN:
        case HOST:
        case TOLD:
        case BANS:
        case PLAYED:
            set_page(NETWORK);
            break;
        default:
            set_page(LIST);
        }
    }
}

static void observe(nx_ctx *ctx, int tick)
{
    (void)ctx;
    if (tick)
        return;
    if (nx.host_prompt && !on_main_page()) {
        int *open = (int *)(uintptr_t)nx_addr_of("menu.open");
        int *game_page = (int *)(uintptr_t)nx_addr_of("menu.page");
        const int *state = (const int *)(uintptr_t)nx_addr_of("game.state");
        if (open && game_page && (!state || (*state != -25 && *state != -50))) {
            *open = 1;
            *game_page = 0;
        }
    }
    if (page != MAIN && !on_main_page())
        set_page(MAIN);
}

static int init(nx_ctx *ctx)
{
    come_back(ctx->mode == NX_MODE_MODDED);
    return orig_frame ? 0 : -1;
}
static const nx_hook_bind binds[] = {
    {"menu.frame", NX_CONV_STDCALL, NULL, draw, &orig_frame},
    {"input.text", NX_CONV_CDECL, NULL, (nx_fn)text_input, &orig_text}};
const nx_module nx_mod_menu = {"menu", binds, NX_COUNT(binds), init, observe, NULL};
