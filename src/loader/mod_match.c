#define NX_LUAU_NET_NAMESPACED
#include "mod_match.h"
#include "nx_menu.h"
#include "../get/nx_job.h"
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>

enum { LINES = 2 * NX_MODS_DISCOVERY_MAX + 1, LINE = 224, TRIES = 64 * 63 / 2, ORDER_BYTES = 65536, MANIFEST_BYTES = 65536 };
static const char ORDER[] = "mods/loadorder.txt", KEPT[] = "mods/loadorder.mine.txt", NEXT[] = "mods/loadorder.new.txt";
static const char TAKEN[] = "# The order of a host you wanted to join. Your own order is in loadorder.mine.txt. ";
enum { MARK = 8, HEAD = sizeof TAKEN - 1 + MARK + 1 };

static char (*lines)[LINE];
static int line_count, theirs[NX_MODS_DISCOVERY_MAX], their_count, kept = -1;
static const nx_net_about *host_mods;
static int host_listed, host_total;
static unsigned todo;

typedef struct {
    int rank[NX_MODS_DISCOVERY_MAX];
    nx_sha256_ctx hash;
} outcome;

typedef struct {
    int rank[NX_MODS_DISCOVERY_MAX], first, second;
} rivals;

static void add(nx_sha256_ctx *hash, const char *s) { nx_sha256_update(hash, s, strlen(s) + 1); }

static int is_global(int slot) { return nx_slot(slot)->manifest.scope == NX_MOD_GLOBAL; }

static int private_matter(const char *path)
{
    const char *dot = strrchr(path, '.');
    return dot && (!strcmp(dot, ".png") || !strcmp(dot, ".ogg") || !strcmp(dot, ".wav"));
}

static void ranks(int *rank, const int *slots, int n)
{
    for (int i = 0; i < NX_MODS_DISCOVERY_MAX; ++i)
        rank[i] = -1;
    for (int i = 0; i < n; ++i)
        rank[slots[i]] = i;
}

static void file_outcome(void *ctx, const char *path, const int *slots, size_t n)
{
    outcome *o = ctx;
    int top = -1, have = 0;
    if (private_matter(path))
        return;
    for (size_t i = 0; i < n; ++i) {
        if (o->rank[slots[i]] < 0)
            continue;
        ++have;
        if (top < 0 || o->rank[slots[i]] > o->rank[top])
            top = slots[i];
    }
    if (have < 2)
        return;
    add(&o->hash, path);
    add(&o->hash, nx_slot(top)->folder);
}

static void file_rivals(void *ctx, const char *path, const int *slots, size_t n)
{
    rivals *r = ctx;
    int mine = -1, other = -1;
    if (r->first >= 0 || private_matter(path))
        return;
    for (size_t i = 0; i < n; ++i) {
        if (r->rank[slots[i]] < 0)
            continue;
        if (slots[i] > mine)
            mine = slots[i];
        if (other < 0 || r->rank[slots[i]] > r->rank[other])
            other = slots[i];
    }
    if (mine != other) {
        r->first = other;
        r->second = mine;
    }
}

static int both_handle(int a, int b, nx_luau_event_kind kind)
{
    return (is_global(a) || is_global(b)) && nx_luau_handles(nx.host, (size_t)a, kind) && nx_luau_handles(nx.host, (size_t)b, kind);
}

static void handler_outcome(const int *rank, nx_luau_event_kind kind, nx_sha256_ctx *hash)
{
    for (size_t i = 0; i < nx.set.count; ++i)
        for (size_t j = i + 1; j < nx.set.count; ++j) {
            int a = nx.set.mods[i].slot, b = nx.set.mods[j].slot;
            if (a < 0 || b < 0 || rank[a] < 0 || rank[b] < 0 || !both_handle(a, b, kind))
                continue;
            add(hash, nx_slot(rank[a] < rank[b] ? a : b)->folder);
            add(hash, nx_slot(rank[a] < rank[b] ? b : a)->folder);
        }
}

void nx_match_tag(const int *slots, int n, uint8_t clash[NX_NET_TAG_LEN])
{
    static outcome o;
    uint8_t sum[NX_NET_HASH_LEN];
    ranks(o.rank, slots, n);
    nx_sha256_init(&o.hash);
    nx_vfs_each_vpath(nx.index, -1, file_outcome, &o);
    nx_gamedata_outcome(slots, (size_t)n, &o.hash);
    add(&o.hash, "pickup");
    handler_outcome(o.rank, NX_EV_PICKUP, &o.hash);
    add(&o.hash, "damage");
    handler_outcome(o.rank, NX_EV_DAMAGE, &o.hash);
    nx_sha256_final(&o.hash, sum);
    memcpy(clash, sum, NX_NET_TAG_LEN);
}

static int values_differ(int a, int b)
{
    uint8_t sums[2][NX_NET_HASH_LEN];
    for (int k = 0; k < 2; ++k) {
        nx_sha256_ctx hash;
        nx_sha256_init(&hash);
        nx_gamedata_outcome(k ? (const int[]){b, a} : (const int[]){a, b}, 2, &hash);
        nx_sha256_final(&hash, sums[k]);
    }
    return memcmp(sums[0], sums[1], sizeof sums[0]) != 0;
}

static int clash(int a, int b, int values, int *tries)
{
    if (!values)
        return both_handle(a, b, NX_EV_PICKUP) || both_handle(a, b, NX_EV_DAMAGE);
    return nx_gamedata_has(a) && nx_gamedata_has(b) && ++*tries <= TRIES && values_differ(a, b);
}

static int find_rivals(const int *slots, int n, rivals *r)
{
    int tries = 0;
    ranks(r->rank, slots, n);
    r->first = r->second = -1;
    nx_vfs_each_vpath(nx.index, -1, file_rivals, r);
    for (int values = 0; r->first < 0 && values < 2; ++values)
        for (int b = 0; r->first < 0 && b < NX_MODS_DISCOVERY_MAX; ++b)
            for (int a = 0; r->first < 0 && a < b; ++a)
                if (r->rank[b] >= 0 && r->rank[a] > r->rank[b] && clash(a, b, values, &tries)) {
                    r->first = a;
                    r->second = b;
                }
    return r->first >= 0;
}

void nx_match_name(char out[NX_NET_TITLE_MAX + 1], const char *title)
{
    size_t n = 0;
    for (; *title && n < NX_NET_TITLE_MAX; ++title) {
        int letter = (*title >= 'a' && *title <= 'z') || (*title >= 'A' && *title <= 'Z') || (*title >= '0' && *title <= '9');
        if (letter || (n && out[n - 1] != ' ' && strchr(" '&+-", *title)))
            out[n++] = *title;
    }
    while (n && out[n - 1] == ' ')
        --n;
    out[n] = 0;
}

static const char *called(const nx_mod_record *m) { return m->manifest.title[0] ? m->manifest.title : m->folder; }

static void say(const char *fmt, ...)
{
    va_list ap;
    if (!lines)
        lines = calloc(LINES, sizeof *lines);
    if (!lines || line_count == LINES)
        return;
    va_start(ap, fmt);
    vsnprintf(lines[line_count++], sizeof *lines, fmt, ap);
    va_end(ap);
}

void nx_match_clear(void)
{
    line_count = their_count = 0;
    todo = 0;
    host_mods = NULL;
}
int nx_match_lines(void) { return line_count; }
const char *nx_match_line(int i) { return lines[i]; }
int nx_match_takes(void) { return their_count > 0; }
unsigned nx_match_todo(void) { return todo; }

static int replaced(const nx_mod_record *m)
{
    char path[NX_NET_NAME_MAX + 16];
    unsigned char *text;
    uint8_t sum[NX_NET_HASH_LEN];
    size_t len;
    snprintf(path, sizeof path, "mods/%s/mod.txt", m->folder);
    if (nx_menu_ready(m->folder))
        return 1;
    if (!nx_file_read(path, MANIFEST_BYTES, &text, &len))
        return 0;
    nx_sha256(text, len, sum);
    free(text);
    return memcmp(sum, m->manifest_hash, sizeof sum) != 0;
}

static void compare(const nx_net_about *host, const nx_mod_record *m)
{
    const char *title = called(m);
    nx_mod_version v = m->manifest.version;
    const uint16_t *w = host->version;
    int stopped = m->slot >= 0 && nx_script_stopped(m->slot), on = nx_menu_listed(m->folder);
    int newer = v.major != w[0] ? v.major - w[0] : v.minor != w[1] ? v.minor - w[1] : v.patch - w[2];
    int other = newer || (m->enabled && memcmp(host->mark, m->mark, sizeof m->mark));
    if (other && replaced(m)) {
        say("\"%s\" has changed now. Start the game again.", title);
        todo |= NX_MATCH_RESTART;
    } else if (newer < 0) {
        say("\"%s\": the host has version %u.%u.%u, you have %u.%u.%u. Update yours.", title, w[0], w[1], w[2], v.major, v.minor, v.patch);
        todo |= NX_MATCH_UPDATE | NX_MATCH_CHANGE;
    } else if (newer)
        say("\"%s\": you have version %u.%u.%u, the host has %u.%u.%u. The host has to update it.", title, v.major, v.minor, v.patch, w[0], w[1], w[2]);
    else if (other) {
        say("\"%s\" %u.%u.%u: a file is not the same as the host's. Get this mod again.", title, v.major, v.minor, v.patch);
        todo |= NX_MATCH_CHANGE;
    }
    if (!on) {
        say("\"%s\" is switched off in your game. Switch it on.", title);
        todo |= NX_MATCH_CHANGE;
    } else if (!m->enabled && m->requested) {
        say("\"%s\" is switched on, but it does not run in your game. Its page under MODS says why.", title);
        todo |= NX_MATCH_CHANGE;
    } else if (!m->enabled) {
        say("\"%s\" is switched on now. Start the game again.", title);
        todo |= NX_MATCH_RESTART;
    } else if (stopped && !host->stopped) {
        say("The script of \"%s\" stopped in your game. Start your game again.", title);
        todo |= NX_MATCH_RESTART;
    } else if (!stopped && host->stopped)
        say("The script of \"%s\" stopped at the host. The host has to start the game again.", title);
}

static void lacking(const nx_net_about *host)
{
    char title[NX_NET_TITLE_MAX + 1], path[NX_NET_NAME_MAX + 16];
    nx_match_name(title, host->title);
    if (!title[0])
        strcpy(title, host->id);
    snprintf(path, sizeof path, "mods/%s/mod.txt", host->id);
    if (nx_menu_ready(host->id) || !nx_file_missing(path)) {
        say(nx_menu_listed(host->id) ? "\"%s\" is in your game now. Start the game again."
                                     : "\"%s\" is in your game now, but not switched on. Start the game again, then switch it on under MODS.", title);
        todo |= NX_MATCH_RESTART;
        return;
    }
    say("You do not have \"%s\" %u.%u.%u. %s the host for the folder \"%s\" from the game's folder \"mods\", and put it into your folder \"mods\".",
        title, host->version[0], host->version[1], host->version[2], nx_job_ready() ? "Look under Get mods. Or ask" : "Ask", host->id);
    todo |= NX_MATCH_GET | NX_MATCH_CHANGE;
}

void nx_match_refresh(void)
{
    if (!host_mods)
        return;
    line_count = 0;
    todo = 0;
    for (int i = 0; i < host_listed; ++i) {
        const nx_mod_record *mine = NULL;
        for (size_t j = 0; j < nx.set.count && !mine; ++j)
            if (!strcmp(nx.set.mods[j].folder, host_mods[i].id))
                mine = &nx.set.mods[j];
        if (mine)
            compare(&host_mods[i], mine);
        else
            lacking(&host_mods[i]);
    }
    for (size_t j = 0; host_listed >= 0 && j < nx.set.count; ++j) {
        const nx_mod_record *m = &nx.set.mods[j];
        nx_mod_version v = m->manifest.version;
        int on = nx_menu_listed(m->folder), counts = m->enabled || (on && !m->requested);
        int has = !counts || (host_listed < host_total && (!host_listed || strcmp(m->folder, host_mods[host_listed - 1].id) > 0));
        for (int i = 0; i < host_listed && !has; ++i)
            has = !strcmp(m->folder, host_mods[i].id);
        if (has)
            continue;
        if (on)
            say("The host does not have \"%s\" %u.%u.%u switched on. Switch it off in your game.", called(m), v.major, v.minor, v.patch);
        else
            say("\"%s\" is switched off now. Start the game again.", called(m));
        todo |= on ? NX_MATCH_CHANGE : NX_MATCH_RESTART;
    }
    if (host_listed < 0)
        say("The host's game does not say what is different. Compare your mods with the host's.");
    else if (host_listed < host_total)
        say("The host has %d more mods. They did not fit into this list.", host_total - host_listed);
    else if (!line_count)
        say("The names and versions are the same, but a file is not. Copy the mod folders of the host.");
    else
        return;
    todo |= NX_MATCH_CHANGE;
}

void nx_match_mods(const nx_net_about *host, int listed, int total)
{
    nx_match_clear();
    host_mods = host;
    host_listed = listed;
    host_total = total;
    nx_match_refresh();
}

void nx_match_order(const int *slots, int n)
{
    static rivals r;
    nx_match_clear();
    memcpy(theirs, slots, (size_t)n * sizeof *slots);
    their_count = n;
    if (find_rivals(slots, n, &r))
        say("\"%s\" and \"%s\" change the same thing, and the host has them the other way round.", called(nx_slot(r.first)), called(nx_slot(r.second)));
    else
        say("The host has the same mods in another order, and with these mods the order makes a difference.");
}

static int put(const char *data, size_t len)
{
    return nx_file_io.remove_file(NULL, NEXT) && nx_file_io.write_temp(NULL, NEXT, data, len) &&
           nx_file_io.replace_file(NULL, NEXT, ORDER);
}

static void mark_of(char out[MARK + 1], const void *text, size_t len)
{
    uint8_t sum[NX_NET_HASH_LEN];
    nx_sha256(text, len, sum);
    for (int i = 0; i < MARK / 2; ++i)
        sprintf(out + 2 * i, "%02x", sum[i]);
}

static int is_taken(void)
{
    char mark[MARK + 1];
    unsigned char *text;
    size_t len;
    int taken = 0;
    if (!nx_file_stamp(KEPT) || !nx_file_read(ORDER, ORDER_BYTES, &text, &len))
        return 0;
    if (len >= HEAD && !memcmp(text, TAKEN, sizeof TAKEN - 1)) {
        mark_of(mark, text + HEAD, len - HEAD);
        taken = !memcmp(text + sizeof TAKEN - 1, mark, MARK);
    }
    free(text);
    return taken;
}

static void now_listed(const char *text, size_t len)
{
    nx_mod_order priority;
    nx_mod_issue issue;
    if (!nx_mod_order_parse(&priority, text, len, &issue, NULL, NULL)) {
        nx_mod_order_free(&nx.set.priority);
        nx.set.priority = priority;
    }
    nx.restart = 1;
    kept = -1;
}

static int keep_mine(void)
{
    unsigned char *own;
    size_t len;
    int done;
    if (is_taken())
        return 1;
    if (nx_file_missing(ORDER))
        return nx_file_io.remove_file(NULL, KEPT) && nx_file_write(KEPT, "", 0, 0);
    if (!nx_file_read(ORDER, ORDER_BYTES, &own, &len))
        return 0;
    done = nx_file_io.remove_file(NULL, KEPT) && nx_file_write(KEPT, own, len, 0);
    free(own);
    return done;
}

int nx_match_take(void)
{
    size_t order[NX_MODS_DISCOVERY_MAX], n = nx_menu_order(order), len = HEAD;
    unsigned char in[NX_MODS_DISCOVERY_MAX] = {0};
    char *text = malloc(HEAD + 1 + n * (NX_NET_NAME_MAX + 2));
    int next = 0, done = 0;
    if (!text || !their_count)
        goto out;
    for (int i = 0; i < their_count; ++i)
        in[nx_slot(theirs[i]) - nx.set.mods] = 1;
    for (size_t i = 0; i < n; ++i)
        len += (size_t)sprintf(text + len, "%s\n", in[order[i]] ? nx_slot(theirs[next++])->folder : nx.set.mods[order[i]].folder);
    memcpy(text, TAKEN, sizeof TAKEN - 1);
    mark_of(text + sizeof TAKEN - 1, text + HEAD, len - HEAD);
    text[HEAD - 1] = '\n';
    done = keep_mine() && put(text, len);
    if (done) {
        now_listed(text, len);
        nx_log("The order of the mods is the host's now. The old mods/loadorder.txt is kept as mods/loadorder.mine.txt.");
    } else
        nx_notice("Could not write mods/loadorder.txt. Check that the file and the mods folder are not read-only.");
out:
    free(text);
    return done;
}

int nx_match_kept(void)
{
    if (kept < 0)
        kept = is_taken();
    return kept;
}

void nx_match_moved(void) { kept = -1; }

int nx_match_back(void)
{
    unsigned char *own;
    size_t len;
    int done = nx_file_read(KEPT, ORDER_BYTES, &own, &len);
    if (done) {
        done = len ? put((const char *)own, len) : nx_file_io.remove_file(NULL, ORDER);
        if (done) {
            now_listed((const char *)own, len);
            nx_file_io.remove_file(NULL, KEPT);
        }
        free(own);
    }
    if (done)
        nx_log("The order of the mods is your own again.");
    else
        nx_notice("Could not bring back your order. It is in mods/loadorder.mine.txt.");
    return done;
}
