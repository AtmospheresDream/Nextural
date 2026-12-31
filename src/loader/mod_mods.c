#define NX_LUAU_NET_NAMESPACED
#include "nx_menu.h"
#include "mod_visit.h"
#include "../get/nx_job.h"
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <windows.h>
#endif

nx_runtime nx;
static nx_mod_set preview;
static unsigned seen;
static int scanned, changed;
static char game[sizeof nx.directory];
const char *nx_game_folder(void) { return game; }
nx_mod_error nx_mod_preview_ready(nx_mod_set *, const char *, const char *, int32_t, const uint8_t *);

nx_mod_set *nx_menu_set(void) { return scanned ? &preview : &nx.set; }
void nx_menu_changed(void) { changed = 1; }
int nx_menu_pending(void) { return changed || seen != nx_job_changes(); }

int nx_menu_scan(void)
{
    nx_mod_set next = {0};
    int32_t build = (int32_t)nx.ctx->build;
    const nx_get_mod *staged;
    if (nx_job_look().busy)
        return 0;
    seen = nx_job_changes();
    changed = 0;
    int waiting = nx_job_staged(&staged);
    if (waiting < 0 || nx_mod_discover(&next, nx.directory, build, NULL, NULL))
        goto failed;
    for (int i = 0; i < waiting; ++i)
        if (nx_mod_preview_ready(&next, game, staged[i].id, build, staged[i].manifest))
            goto failed;
    if (waiting && nx_mod_resolve(&next, NULL, NULL))
        goto failed;
    for (size_t i = 0; i < next.count; ++i) {
        nx_mod_record *m = &next.mods[i];
        int at = 0, fresh = 1;
        while (at < waiting && strcmp(staged[at].id, m->folder))
            ++at;
        for (size_t j = 0; at == waiting && j < nx.set.count; ++j) {
            const nx_mod_record *live = &nx.set.mods[j];
            if (strcmp(m->folder, live->folder) || memcmp(m->manifest_hash, live->manifest_hash, sizeof m->manifest_hash))
                continue;
            m->slot = live->slot;
            m->asset_conflicts = live->asset_conflicts;
            m->replaces_base_map = live->replaces_base_map;
            if (live->issue.code == NX_MOD_RUNTIME && m->requested)
                m->issue = live->issue;
            fresh = 0;
            break;
        }
        if (fresh && !m->issue.code && nx_menu_listed(m->folder))
            nx.restart = 1;
    }
    nx_mod_set_free(&preview);
    preview = next;
    scanned = 1;
    return 1;
failed:
    nx_mod_set_free(&next);
    nx_notice("Could not check the mods for the next start. Check the folders and try again.");
    return 0;
}

static char unread[64][200];
static size_t unread_count;

static void discovery_log(void *ctx, const char *line)
{
    static const char list[] = "active.txt:";
    size_t n = strlen(line);
    const char *reason = strncmp(line, list, sizeof list - 1) ? NULL : strstr(line, ": ");
    char text[200] = "mods/active.txt: ";
    (void)ctx;
    nx_log("%s", line);
    if (reason && (reason = strstr(reason + 2, ": "))) {
        unsigned long at = strtoul(line + sizeof list - 1, NULL, 10);
        nx.list_damaged = 1;
        if (at)
            snprintf(text, sizeof text, "mods/active.txt line %lu: ", at);
        snprintf(text + strlen(text), sizeof text - strlen(text), "%s", reason + 2);
    } else if (n > 9 && !strcmp(line + n - 9, "; skipped"))
        snprintf(text, sizeof text, "%.*s", (int)(n - 9), line);
    else {
        if (strstr(line, "/mod.txt:") && strstr(line, ": warning: ") && !strstr(line, "game_build") &&
            unread_count < NX_COUNT(unread))
            snprintf(unread[unread_count++], sizeof unread[0], "%s", line);
        return;
    }
    if (nx.skipped_count++ < NX_COUNT(nx.skipped))
        strcpy(nx.skipped[nx.skipped_count - 1], text);
}

int nx_active_save(const nx_mod_active *active)
{
    static const char path[] = "mods/active.txt", old[] = "mods/active.old.txt";
    if (nx.ctx->visiting)
        return 1;
    if (nx.list_damaged && !nx_file_io.replace_file(NULL, path, old))
        return 0;
    if (nx_mod_active_write_trace(nx.directory, active, nx.trace_vfs)) {
        if (nx.list_damaged)
            nx_file_io.replace_file(NULL, old, path);
        return 0;
    }
    if (nx.list_damaged)
        nx_notice("The old list of mods, with the lines that cannot be read, is kept in "
                  "mods/active.old.txt.");
    nx.list_damaged = 0;
    return 1;
}

void nx_notice(const char *s)
{
    snprintf(nx.notice, sizeof nx.notice, "%s", s);
    nx_log("%s", s);
}

void nx_warn(int slot, const char *fmt, ...)
{
    char text[240], *list = nx.warnings[slot];
    size_t len = strlen(list), n;
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(text, sizeof text, fmt, ap);
    va_end(ap);
    n = strlen(text);
    for (const char *at = list; *at; at += strcspn(at, "\n"), at += *at == '\n')
        if (!strncmp(at, text, n) && (!at[n] || at[n] == '\n'))
            return;
    ++nx.warned[slot];
    if (len + n + 2 <= sizeof nx.warnings[0])
        snprintf(list + len, sizeof nx.warnings[0] - len, "%s%s", len ? "\n" : "", text);
}

void nx_warn_again(void)
{
    memset(nx.warnings, 0, sizeof nx.warnings);
    memset(nx.warned, 0, sizeof nx.warned);
    for (size_t j = 0; j < nx.set.enabled_count; ++j) {
        const char *id = nx_slot((int)j)->folder;
        size_t n = strlen(id);
        if (nx_slot((int)j)->build_warning)
            nx_warn((int)j, "Made for a different version of the game");
        for (size_t i = 0; i < unread_count; ++i)
            if (!strncmp(unread[i], id, n) && !strncmp(unread[i] + n, "/mod.txt:", 9))
                nx_warn((int)j, "mod.txt line %lu: %s", strtoul(unread[i] + n + 9, NULL, 10),
                        strstr(unread[i], ": warning: ") + 11);
    }
}

nx_mod_record *nx_slot(int slot)
{
    return slot >= 0 && (size_t)slot < nx.set.enabled_count ? &nx.set.mods[nx.set.order[slot]]
                                                            : NULL;
}

void nx_stop_mod(nx_mod_record *m, const char *reason)
{
    char line[256];
    if (!m || !m->enabled)
        return;
    nx_write_lock();
    m->enabled = 0;
    nx.set_changed = 1;
    m->issue.code = NX_MOD_RUNTIME;
    snprintf(m->issue.text, sizeof m->issue.text, "%s", reason);
    nx_write_unlock();
    if (nx.host && m->slot >= 0)
        nx_luau_set_active(nx.host, (size_t)m->slot, 0);
    snprintf(line, sizeof line, "%.32s disabled: %.200s", m->folder, reason);
    nx_notice(line);
}

static int discover(nx_ctx *ctx)
{
    changed = scanned = 0;
    seen = nx_job_changes();
    size_t n;
    nx.ctx = ctx;
    nx.active_slot = -1;
#ifdef _WIN32
    if (!WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, ctx->mods_dir, -1, nx.directory,
                             sizeof nx.directory, NULL, NULL))
        return -1;
    nx_test_run_open();
#else
    if (wcstombs(nx.directory, ctx->mods_dir, sizeof nx.directory) >= sizeof nx.directory)
        return -1;
#endif
    n = strlen(nx.directory);
    while (n && (nx.directory[n - 1] == '/' || nx.directory[n - 1] == '\\'))
        nx.directory[--n] = 0;
    while (n && nx.directory[n - 1] != '/' && nx.directory[n - 1] != '\\')
        --n;
    snprintf(game, sizeof game, "%.*s", (int)n, nx.directory);
    if (!n)
        strcpy(game, "./");
    char folder[sizeof nx.directory];
    int allowed = !ctx->safe_mode && !ctx->unsupported;
    ctx->visiting = nx_visit_begin(game, folder, sizeof folder, allowed && nx_job_ready() && !nx_author());
    nx_job_begin(game, ctx->visiting ? 2 : allowed);
    if (nx_mod_discover_trace(&nx.set, ctx->visiting ? folder : nx.directory, (int32_t)ctx->build, discovery_log, NULL,
                              &nx.trace_vfs))
        return -1;
    for (size_t i = 0; i < nx.set.active.enabled_count; ++i) {
        char say[120];
        int told = 0;
        size_t name = (size_t)snprintf(say, sizeof say, "mods/%s: ", nx.set.active.enabled[i]);
        for (size_t j = 0; j < nx.skipped_count && j < NX_COUNT(nx.skipped); ++j)
            told |= !strncmp(nx.skipped[j], say, name);
        if (told || !nx_menu_missing(i))
            continue;
        strcpy(say + name, "switched on, but this folder is missing; skipped");
        discovery_log(NULL, say);
    }
    ctx->enabled_mods = (unsigned)nx.set.enabled_count;
    return 0;
}

static void shutdown(nx_ctx *ctx)
{
    (void)ctx;
    nx_probe_end();
    nx_job_end();
    nx_mod_set_free(&preview);
    scanned = 0;
    nx_write_lock();
    nx_mod_set_free(&nx.set);
    nx_write_unlock();
}

const nx_module nx_mod_mods = {"mods", NULL, 0, discover, NULL, shutdown};
