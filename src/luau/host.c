#include "luau_int.h"

#include "luacode.h"

#include <math.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
#include <windows.h>
#else
#include <time.h>
#endif

#if defined(__i386__) || defined(__x86_64__)
#include <cpuid.h>
#include <x86intrin.h>
#endif

#define NX_THREAD_STEP_US 16000u
#define NX_CLOCK_CLOSE 100000u
#define NX_CLOCK_SETTLE_US 100000u

enum { NX_OK = 0, NX_ERR, NX_OVER, NX_MEM };

static const char *const event_names[NX_EV_COUNT] = {
    "map_start", "map_end", "tick", "spawn", "damage", "death", "pickup", "pickup_taken", "zone_enter",
    "secret_found", "input", "ui_draw", "save", "load", "net_session_start", "net_session_end",
    "net_join", "net_leave", "shot", "reload", "weapon_change", "run_finish"};

static const char *const disabled_builtins[] = {
    "tostring", "print", "require", "collectgarbage", "math.random", "math.randomseed",
    "string.find", "string.match", "string.gmatch", "string.gsub", "string.rep",
    "string.format", NULL};

static const uint64_t account_max[NX_ACCOUNTS] = {NX_LUAU_HELD_US, NX_LUAU_HELD_US, (uint64_t)NX_LUAU_HELD_US * NX_LUAU_THAW};
static const char *const account_text[NX_ACCOUNTS] = {
    "the game spent most of the last seconds waiting for this script, or for several of which it was the slowest",
    "the game spent most of the last seconds waiting for what this script does with messages, or for several of which it was the slowest",
    "this script made the game stand still again and again, or did the most of it"};

typedef struct nx_dcall {
    nx_mod *m;
    const nx_luau_event *ev;
    double amount;
    int change_damage;
    int cancel;
    int stranger;
} nx_dcall;

int nx_event_index(const char *name, size_t len)
{
    int i;
    for (i = 0; i < NX_EV_COUNT; i++)
        if (strlen(event_names[i]) == len && memcmp(event_names[i], name, len) == 0)
            return i;
    return -1;
}

const char *nx_event_name(int kind)
{
    return kind >= 0 && kind < NX_EV_COUNT ? event_names[kind] : "?";
}

static int steady_counter(void)
{
#if defined(__i386__) || defined(__x86_64__)
    unsigned a, b, c, d = 0;
    return __get_cpuid(0x80000007u, &a, &b, &c, &d) && (d >> 8 & 1);
#else
    return 0;
#endif
}

static uint64_t counter(void)
{
#if defined(__i386__) || defined(__x86_64__)
    return __rdtsc();
#else
    return 0;
#endif
}

static uint64_t system_us(void)
{
#ifdef _WIN32
    static LARGE_INTEGER freq;
    LARGE_INTEGER c;
    uint64_t f, v;
    if (!freq.QuadPart)
        QueryPerformanceFrequency(&freq);
    QueryPerformanceCounter(&c);
    f = (uint64_t)freq.QuadPart;
    v = (uint64_t)c.QuadPart;
    return v / f * 1000000u + v % f * 1000000u / f;
#else
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000u + (uint64_t)ts.tv_nsec / 1000u;
#endif
}

uint64_t nx_luau_clock_us(void)
{
    static int steady = -1;
    static uint64_t first, first_us;
    static double scale;
    uint64_t before, after, us;
    if (scale > 0)
        return first_us + (uint64_t)((double)(counter() - first) * scale);
    if (steady < 0)
        steady = steady_counter();
    before = counter();
    us = system_us();
    after = counter();
    if (steady && after - before < NX_CLOCK_CLOSE) {
        if (!first_us) {
            first = after;
            first_us = us;
        } else if (us - first_us >= NX_CLOCK_SETTLE_US && after > first)
            scale = (double)(us - first_us) / (double)(after - first);
    }
    return us;
}

static uint64_t own_thread_us(void *ctx)
{
#ifdef _WIN32
    FILETIME born, gone, kernel, user;
    (void)ctx;
    if (!GetThreadTimes(GetCurrentThread(), &born, &gone, &kernel, &user))
        return UINT64_MAX;
    return (((uint64_t)kernel.dwHighDateTime << 32 | kernel.dwLowDateTime) +
            ((uint64_t)user.dwHighDateTime << 32 | user.dwLowDateTime)) / 10u;
#else
    struct timespec ts;
    (void)ctx;
    if (clock_gettime(CLOCK_THREAD_CPUTIME_ID, &ts))
        return UINT64_MAX;
    return (uint64_t)ts.tv_sec * 1000000u + (uint64_t)ts.tv_nsec / 1000u;
#endif
}

uint64_t nx_now(nx_luau *h)
{
    return h->clock_us ? h->clock_us(h->clock_ctx) : nx_luau_clock_us();
}

nx_mod *nx_mod_of(lua_State *L)
{
    return (nx_mod *)lua_callbacks(L)->userdata;
}

int nx_window_hit(uint64_t *t, unsigned *n, unsigned cap, uint64_t now, uint64_t span)
{
    if (*n == cap) {
        memmove(t, t + 1, (cap - 1) * sizeof *t);
        (*n)--;
    }
    t[(*n)++] = now;
    return *n == cap && now - t[0] <= span;
}

int nx_utf8_ok(const char *s, size_t len)
{
    const unsigned char *p = (const unsigned char *)s;
    size_t i = 0;
    while (i < len) {
        unsigned c = p[i], need, cp, k;
        if (c < 0x80) {
            i++;
            continue;
        }
        if (c >= 0xC2 && c <= 0xDF) {
            need = 1;
            cp = c & 0x1Fu;
        } else if (c >= 0xE0 && c <= 0xEF) {
            need = 2;
            cp = c & 0x0Fu;
        } else if (c >= 0xF0 && c <= 0xF4) {
            need = 3;
            cp = c & 0x07u;
        } else {
            return 0;
        }
        if (len - i <= need)
            return 0;
        for (k = 1; k <= need; k++) {
            if ((p[i + k] & 0xC0u) != 0x80u)
                return 0;
            cp = (cp << 6) | (p[i + k] & 0x3Fu);
        }
        if ((need == 2 && cp < 0x800u) || (need == 3 && (cp < 0x10000u || cp > 0x10FFFFu)) ||
            (cp >= 0xD800u && cp <= 0xDFFFu))
            return 0;
        i += need + 1;
    }
    return 1;
}

static void log_raw(nx_mod *m, const char *line, size_t len)
{
    nx_luau *h = m->h;
    static const char full[] = "log limit reached, further lines dropped\n";
    if (m->log_full || !h->game.log_write)
        return;
    if (m->log_bytes + len + sizeof full > NX_LUAU_LOG_FILE_MAX) {
        h->game.log_write(h->game.ctx, m->index, full, sizeof full - 1);
        m->log_bytes += sizeof full - 1;
        m->log_full = 1;
        return;
    }
    h->game.log_write(h->game.ctx, m->index, line, len);
    m->log_bytes += len;
}

void nx_luau_log(nx_mod *m, const char *level, const char *text, size_t len)
{
    nx_luau *h = m->h;
    char line[NX_LUAU_LOG_LINE_MAX];
    double t = h->game.time ? h->game.time(h->game.ctx) : 0.0;
    size_t i = 0;
    if (m->log_full)
        return;
    m->bulk_ns += (uint64_t)len * 4u;
    if (!(t >= 0.0 && t < 1e9))
        t = 0.0;
    do {
        int pre = snprintf(line, sizeof line, "[%.2f] %s: ", t, level);
        size_t o = pre > 0 ? (size_t)pre : 0;
        while (i < len && text[i] != '\n') {
            unsigned char c = (unsigned char)text[i++];
            if (c == 0xC2 && i < len && (unsigned char)text[i] >= 0x80 && (unsigned char)text[i] < 0xA0) {
                c = '?';
                i++;
            }
            if (o < sizeof line - 1)
                line[o++] = (char)((c < 0x20 && c != '\t') || c == 0x7F ? '?' : c);
        }
        line[o++] = '\n';
        log_raw(m, line, o);
        if (i < len)
            i++;
    } while (i < len && !m->log_full);
}

void nx_logf(nx_mod *m, const char *level, const char *fmt, ...)
{
    char buf[NX_LUAU_LOG_LINE_MAX];
    va_list ap;
    int n;
    va_start(ap, fmt);
    n = vsnprintf(buf, sizeof buf, fmt, ap);
    va_end(ap);
    if (n < 0)
        return;
    nx_luau_log(m, level, buf, (size_t)n < sizeof buf ? (size_t)n : sizeof buf - 1);
}

void nx_warn_once(nx_mod *m, unsigned bit, const char *text)
{
    if (m->warned & bit)
        return;
    m->warned |= bit;
    nx_luau_log(m, "warn", text, strlen(text));
}

static uint64_t less(uint64_t a, uint64_t b)
{
    return a > b ? a - b : 0;
}

static uint64_t share(const nx_mod *m, int which)
{
    return m->shares[which].round == m->h->accounts[which].round ? m->shares[which].us : 0;
}

static void charge(nx_mod *m, int which, uint64_t us)
{
    if (m->status != NX_LUAU_RUNNING)
        return;
    m->shares[which].us = share(m, which) + us;
    m->shares[which].round = m->h->accounts[which].round;
    m->h->accounts[which].us += us;
}

static void stood_still(nx_mod *m, uint64_t us)
{
    m->h->still += us;
    if (m->h->still >= NX_LUAU_STALL_US)
        charge(m, NX_FROZEN, us * NX_LUAU_THAW);
}

void nx_settle(nx_luau *h)
{
    uint64_t now = nx_now(h), rest = less(now, h->left);
    int i;
    h->busy = less(h->busy, rest);
    h->still = less(h->still, rest * NX_LUAU_STILL_FALL);
    for (i = 0; i < NX_ACCOUNTS; i++) {
        h->accounts[i].us = less(h->accounts[i].us, rest);
        if (!h->accounts[i].us)
            h->accounts[i].round++;
    }
    h->left = now;
}

void nx_disable(nx_mod *m, const char *reason)
{
    nx_luau *h = m->h;
    int n, i;
    if (m->status == NX_LUAU_DISABLED)
        return;
    for (i = 0; i < NX_ACCOUNTS; i++)
        h->accounts[i].us = less(h->accounts[i].us, share(m, i));
    m->status = NX_LUAU_DISABLED;
    m->reason = reason;
    m->abort = 1;
    m->abort_msg = "mod stopped";
    m->pending_close = 1;
    n = snprintf(m->message, sizeof m->message, "%s: script stopped (%s).", m->title, reason);
    if (n < 0)
        m->message[0] = 0;
    nx_logf(m, "warn", "mod stopped: %s", reason);
    if (h->game.ui_message)
        h->game.ui_message(h->game.ctx, m->message, strlen(m->message));
}

static void sample(nx_luau *h, uint64_t now)
{
    if (!h->thread_us || (h->sampled && now >= h->sampled && now - h->sampled < NX_LUAU_SAMPLE_US))
        return;
    uint64_t cpu = h->thread_us(h->clock_ctx);
    if (cpu > h->sampled_ran && cpu - h->sampled_ran < NX_LUAU_SAMPLE_US)
        h->fine_thread = 1;
    h->sampled = now;
    h->sampled_ran = cpu;
}

static int nx_meter(nx_mod *m)
{
    nx_luau *h = m->h;
    int own = h->net_mod ? NX_HEARD : NX_HELD, other = NX_HELD + NX_HEARD - own;
    uint64_t now = nx_now(m->h), gap = now > m->last ? now - m->last : 0, ran = 0;
    uint64_t most = (m->in_game ? NX_LUAU_GAME_US : NX_LUAU_SLICE_US) + m->bulk_ns / 1000u, spared;
    uint64_t held = m->in_game == NX_DRAWING ? 0 : gap;
    if (m->in_game && gap >= NX_LUAU_SAMPLE_US)
        sample(h, now);
    else if (gap >= NX_LUAU_SAMPLE_US && h->thread_us) {
        uint64_t cpu = h->thread_us(h->clock_ctx);
        int measured = cpu != UINT64_MAX && cpu >= h->sampled_ran;
        uint64_t elapsed = measured ? cpu - h->sampled_ran : 0;
        uint64_t used = less(elapsed, m->last - h->sampled);
        if (elapsed && elapsed < NX_LUAU_SAMPLE_US)
            h->fine_thread = 1;
        if (used > gap)
            used = gap;
        if (!h->net_mod && measured) {
            if (!h->fine_thread && elapsed <= NX_THREAD_STEP_US && elapsed < gap)
                used = 0;
            held = used;
        }
        if (gap >= NX_LUAU_LONG_GAP_US) {
            ran = used;
            if (ran >= NX_LUAU_FREEZE_US ||
                (!h->fine_thread && gap >= NX_LUAU_FREEZE_US && gap - ran <= NX_THREAD_STEP_US))
                m->stop = 1;
            if (ran > most)
                most = ran;
        }
        h->sampled = now;
        h->sampled_ran = cpu;
    }
    m->last = now;
    m->in_game = 0;
    m->bulk_ns = m->bulk_ns / 1000u > gap ? m->bulk_ns - gap * 1000u : 0;
    m->work += gap < most ? gap : most;
    uint64_t wall = gap < NX_LUAU_STALL_US ? gap : ran > NX_LUAU_STALL_US ? ran : NX_LUAU_STALL_US;
    m->wall += wall;
    m->paused += less(wall, held);
    gap = gap < NX_LUAU_HELD_GAP_US ? gap : ran > NX_LUAU_HELD_GAP_US ? ran : NX_LUAU_HELD_GAP_US;
    h->busy = h->busy + gap < NX_LUAU_HELD_US ? h->busy + gap : NX_LUAU_HELD_US;
    if (h->net_mod)
        h->heard += gap;
    h->accounts[other].us = less(h->accounts[other].us, gap);
    if (held < gap)
        gap = held;
    spared = gap < m->spare ? gap : m->spare;
    m->spare -= spared;
    charge(m, own, gap - spared);
    if (m->payer)
        charge(m->payer, own, spared);
    return m->work >= m->budget || m->wall >= NX_LUAU_HARD_STOP_US || m->stop ||
           (h->accounts[own].us >= NX_LUAU_HELD_US && share(m, own) >= NX_LUAU_HELD_US / 2);
}

static void over_budget(nx_mod *m)
{
    m->over = 1;
    m->abort = 1;
    m->abort_msg = "CPU budget exceeded";
}

static int bulk_refused(nx_mod *m, size_t size)
{
    if (!m->in_call || size < NX_BULK_ALLOC)
        return 0;
    if (m->abort)
        return 1;
    m->bulk_ns += (uint64_t)size * 2u;
    if (!nx_meter(m) || (m->work < m->budget + NX_LUAU_STALL_US && m->wall < 2u * NX_LUAU_HARD_STOP_US))
        return 0;
    over_budget(m);
    m->stop = 1;
    return 1;
}

static nx_mod *running;
static int loading;
uint32_t nx_lookups_left = UINT32_MAX;

int nx_compare(const void *l, const void *r, size_t n)
{
    nx_mod *m = running;
    const char *a = (const char *)l, *b = (const char *)r;
    size_t step = 0;
    int d = 0;
    for (; m && n; a += step, b += step, n -= step) {
        step = n < NX_COMPARE_STEP ? n : NX_COMPARE_STEP;
        m->compared += step;
        if (m->compared >= NX_COMPARE_STEP) {
            m->compared = 0;
            if (!m->abort && nx_meter(m))
                over_budget(m);
        }
        if (m->abort)
            return 0;
        d = memcmp(a, b, step);
        if (d)
            return d;
    }
    return n ? memcmp(a, b, n) : 0;
}

static void string_work(nx_mod *m, size_t n)
{
    m->bulk_ns += n;
    m->compared += n + NX_COMPARE_CALL;
    if (m->compared < NX_COMPARE_STEP)
        return;
    m->compared = 0;
    if (!m->abort && nx_meter(m))
        over_budget(m);
}

int nx_same(const void *l, const void *r, size_t n)
{
    if (loading) {
        if (!nx_lookups_left)
            return 0;
        --nx_lookups_left;
    }
    if (running) {
        string_work(running, n);
        if (running->abort && n >= NX_BULK_ALLOC)
            return 1;
    }
    return memcmp(l, r, n);
}

void *nx_copy(void *to, const void *from, size_t n)
{
    if (running)
        string_work(running, n);
    return memcpy(to, from, n);
}

uint32_t nx_walked;

static uint32_t turn(uint32_t x, int by)
{
    return x << by | x >> (32 - by);
}

static uint32_t hash_key[2];

uint32_t nx_hash(const void *data, size_t n)
{
    const unsigned char *p = (const unsigned char *)data;
    uint32_t v[4] = {hash_key[0], hash_key[1], hash_key[0] ^ 0x6c796765u, hash_key[1] ^ 0x74656462u};
    size_t words = n / 4 + 1, i;
    for (i = 0; i < words + 3; i++) {
        uint32_t m = i == words - 1 ? (uint32_t)n << 24 : 0;
        if (i < words)
            memcpy(&m, p + i * 4, i < words - 1 ? 4 : n % 4);
        else if (i == words)
            v[2] ^= 0xff;
        v[3] ^= m;
        v[0] += v[1];
        v[1] = turn(v[1], 5) ^ v[0];
        v[0] = turn(v[0], 16);
        v[2] += v[3];
        v[3] = turn(v[3], 8) ^ v[2];
        v[0] += v[3];
        v[3] = turn(v[3], 7) ^ v[0];
        v[2] += v[1];
        v[1] = turn(v[1], 13) ^ v[2];
        v[2] = turn(v[2], 16);
        v[0] ^= m;
    }
    return v[1] ^ v[3];
}

static const char *no_memory(const nx_mod *m)
{
    return m->mem_failed == NX_MEM_SHARED ? "memory cap of all mods together, 128 MB"
                                          : "memory cap, see memory_mb in mod.txt";
}

static void close_mod(nx_mod *m)
{
    lua_close(m->L);
    m->L = NULL;
    m->T = NULL;
    m->pending_close = 0;
    free(m->scratch);
    m->scratch = NULL;
}

static int make_room(nx_mod *m, uint64_t grow)
{
    nx_mod *most = m;
    uint64_t held = m->live + grow;
    size_t i;
    for (i = 0; i < m->h->nmods; i++)
        if (m->h->mods[i].live > held) {
            most = &m->h->mods[i];
            held = most->live;
        }
    if (most == m || !most->L)
        return 0;
    most->mem_failed = NX_MEM_SHARED;
    nx_logf(most, "error", "holds %u MB of the 128 MB that all mods share, more than any other mod",
            (unsigned)(most->live >> 20));
    nx_disable(most, no_memory(most));
    close_mod(most);
    return 1;
}

double nx_number(const char *s, char **end)
{
    size_t len = strnlen(s, NX_LUAU_NUMBER_MAX);
    if (running && len < NX_LUAU_NUMBER_MAX)
        string_work(running, len * NX_DIGIT_COST);
    if (len < NX_LUAU_NUMBER_MAX && !(running && running->abort))
        return strtod(s, end);
    *end = (char *)(uintptr_t)s;
    return 0.0;
}

static void *nx_alloc(void *ud, void *ptr, size_t osize, size_t nsize)
{
    nx_mod *m = (nx_mod *)ud;
    nx_luau *h = m->h;
    uint64_t total = (uint64_t)NX_LUAU_MEM_TOTAL_MB << 20;
    void *p;
    if (!ptr)
        osize = 0;
    if (nsize == 0) {
        free(ptr);
        m->live -= osize;
        h->live -= osize;
        return NULL;
    }
    if (nsize > osize) {
        uint64_t grow = (uint64_t)nsize - osize;
        if (bulk_refused(m, nsize))
            return NULL;
        if (m->live + grow > m->cap || (h->live + grow > total && !make_room(m, grow))) {
            m->mem_failed = m->live + grow > m->cap ? 1 : NX_MEM_SHARED;
            m->abort = 1;
            m->abort_msg = "memory cap reached";
            return NULL;
        }
    }
    p = realloc(ptr, nsize);
    if (!p) {
        m->mem_failed = 1;
        m->abort = 1;
        m->abort_msg = "memory cap reached";
        return NULL;
    }
    m->live = m->live - osize + nsize;
    h->live = h->live - osize + nsize;
    return p;
}

static void nx_interrupt(lua_State *L, int gc)
{
    nx_mod *m;
    if (gc >= 0)
        return;
    m = nx_mod_of(L);
    if (!m || !m->in_call)
        return;
    if (!m->abort && nx_meter(m))
        over_budget(m);
    m->bulk_ns = 0;
    if (m->abort)
        luaL_errorL(L, "%s", m->abort_msg);
}

void nx_walked_far(lua_State *L)
{
    nx_walked = 0;
    nx_interrupt(L, -1);
}

void nx_game_done(nx_mod *m)
{
    if (m->in_game && m->in_call && !m->abort && nx_meter(m))
        over_budget(m);
}

void nx_bulk(lua_State *L, uint64_t least_us, uint64_t most_ns)
{
    nx_mod *m = nx_mod_of(L);
    if (!m->in_call)
        return;
    nx_interrupt(L, -1);
    m->bulk_ns = most_ns;
    if (m->work + least_us >= m->budget) {
        over_budget(m);
        luaL_errorL(L, "%s", m->abort_msg);
    }
}

static int nx_msgh(lua_State *L)
{
    char tmp[64];
    const char *msg;
    if (lua_type(L, 1) == LUA_TSTRING) {
        msg = lua_tostring(L, 1);
    } else {
        snprintf(tmp, sizeof tmp, "(error object is a %s value)", luaL_typename(L, 1));
        msg = tmp;
    }
    luaL_traceback(L, L, msg, 1);
    return 1;
}

int nx_luau_source_ok(const unsigned char *src, size_t len)
{
    if (len > NX_LUAU_SOURCE_MAX)
        return 0;
    if (len > 0 && src[0] < 0x20 && src[0] != '\t' && src[0] != '\n' && src[0] != '\r')
        return 0;
    if (len > 0 && memchr(src, 0, len))
        return 0;
    return 1;
}

char *nx_luau_compile(const unsigned char *src, size_t len, size_t *size)
{
    lua_CompileOptions opts;
    char *code;
    if (len >= 3 && src[0] == 0xEF && src[1] == 0xBB && src[2] == 0xBF) {
        src += 3;
        len -= 3;
    }
    memset(&opts, 0, sizeof opts);
    opts.optimizationLevel = 1;
    opts.debugLevel = 1;
    opts.disabledBuiltins = disabled_builtins;
    nx_lookups_left = NX_LUAU_LOOKUPS;
    code = luau_compile((const char *)src, len, &opts, size);
    nx_lookups_left = UINT32_MAX;
    return code;
}

static int load_code(lua_State *L, const char *name, const char *code, size_t size)
{
    int st, all;
    nx_lookups_left = NX_LUAU_LOOKUPS;
    loading = 1;
    st = luau_load(L, name, code, size, 0);
    loading = 0;
    all = nx_lookups_left != 0;
    nx_lookups_left = UINT32_MAX;
    if (all)
        return st;
    lua_pop(L, 1);
    lua_pushfstringL(L, "%s: " NX_LUAU_ALIKE, name + 1);
    return 1;
}

int nx_load_chunk(lua_State *L, nx_mod *m, const char *path, const char **err)
{
    nx_luau *h = m->h;
    unsigned char *buf = NULL;
    size_t len = 0, bclen = 0;
    char name[NX_VFS_PATH_MAX + 2];
    int st;
    free(m->scratch);
    m->scratch = NULL;
    if (m->source >= NX_LUAU_SOURCE_TOTAL_MAX) {
        *err = "2 MiB of script source loaded already";
        return 0;
    }
    if (!h->game.read_file || !h->game.read_file(h->game.ctx, m->index, path, NX_LUAU_SOURCE_MAX,
                                                 &buf, &len)) {
        *err = "cannot read file";
        return 0;
    }
    if (len > NX_LUAU_SOURCE_TOTAL_MAX - m->source) {
        free(buf);
        *err = "scripts exceed the 2 MiB limit for this mod";
        return 0;
    }
    m->source += len;
    if (!nx_luau_source_ok(buf, len)) {
        free(buf);
        *err = "not Luau source text (bytecode and binary data are rejected)";
        return 0;
    }
    m->scratch = nx_luau_compile(buf, len, &bclen);
    free(buf);
    if (!m->scratch) {
        *err = "out of memory";
        return 0;
    }
    if (bclen == 0 || m->scratch[0] == 0) {
        lua_pushfstringL(L, "%s%.*s", path, bclen > 1 ? (int)(bclen - 1) : 0, m->scratch + 1);
        free(m->scratch);
        m->scratch = NULL;
        return -1;
    }
    name[0] = '=';
    memcpy(name + 1, path, strlen(path) + 1);
    st = load_code(L, name, m->scratch, bclen);
    free(m->scratch);
    m->scratch = NULL;
    return st == 0 ? 1 : -1;
}

static void stop_worst(nx_luau *h, int which)
{
    while (h->accounts[which].us > account_max[which] / 2) {
        nx_mod *most = NULL;
        size_t i;
        for (i = 0; i < h->nmods; i++)
            if (h->mods[i].status == NX_LUAU_RUNNING && share(&h->mods[i], which) > (most ? share(most, which) : 0))
                most = &h->mods[i];
        if (!most) {
            h->accounts[which].us = 0;
            return;
        }
        nx_logf(most, "error", "%s", account_text[which]);
        nx_disable(most, "CPU budget");
    }
}

static int nx_protected(nx_mod *m, lua_State *L, int nargs, int nres, int msgh, uint64_t budget)
{
    nx_luau *h = m->h;
    int st, i;
    uint64_t spared = m->spare, took;
    nx_settle(h);
    m->budget = budget;
    m->in_game = 0;
    m->last = h->left;
    sample(h, m->last);
    m->work = 0;
    m->wall = m->paused = 0;
    m->bulk_ns = 0;
    m->over = 0;
    m->abort = m->mem_failed;
    m->in_call = 1;
    running = m;
    st = lua_pcall(L, nargs, nres, msgh);
    running = NULL;
    m->in_call = 0;
    if (nx_meter(m) && m->work >= budget + NX_LUAU_TICK_BUDGET_US)
        m->over = 1;
    h->left = m->last;
    spared -= m->spare;
    took = m->work > spared ? m->work : spared;
    if (budget == NX_LUAU_MAIN_BUDGET_US) {
        h->busy = h->heard = h->still = 0;
        for (i = 0; i < NX_ACCOUNTS; i++)
            h->accounts[i].us = 0;
    } else {
        if (h->net_mod == m)
            m->net_used += took;
        else
            m->used += took;
        stood_still(m, less(m->wall, spared + m->paused));
        if (m->payer)
            stood_still(m->payer, spared);
    }
    for (i = 0; i < NX_ACCOUNTS; i++)
        if (h->accounts[i].us >= account_max[i])
            stop_worst(h, i);
    m->over |= m->status == NX_LUAU_DISABLED;
    if (m->mem_failed)
        return NX_MEM;
    if (m->over)
        return NX_OVER;
    return st ? NX_ERR : NX_OK;
}

static const char *top_message(lua_State *L, size_t *len)
{
    if (lua_type(L, -1) == LUA_TSTRING)
        return lua_tolstring(L, -1, len);
    *len = 14;
    return "(no message)";
}

static void tell_error(nx_mod *m, const char *msg, size_t len)
{
    const nx_game_api *game = &m->h->game;
    if (game->script_error)
        game->script_error(game->ctx, m->index, msg, len);
}

static void record_failure(nx_mod *m, int r, const char *what, int stranger, lua_State *L)
{
    size_t len;
    const char *msg = top_message(L, &len);
    uint64_t now = nx_now(m->h);
    if (!m->failed[0])
        snprintf(m->failed, sizeof m->failed, "%s", what);
    if (r == NX_MEM) {
        const char *why = no_memory(m);
        nx_disable(m, why);
        tell_error(m, why, strlen(why));
        return;
    }
    if (r == NX_OVER && stranger && !m->stop && m->work < NX_LUAU_CALL_BUDGET_US && m->wall < NX_LUAU_HARD_STOP_US) {
        nx_warn_once(m, NX_WARN_BUDGET, "CPU budget used up by what other players or mods set off, a handler was cut short");
        return;
    }
    if (r == NX_OVER) {
        char over[96];
        snprintf(over, sizeof over, "%s stopped: CPU budget exceeded", what);
        nx_luau_log(m, "error", over, strlen(over));
        if (strstr(msg, "CPU budget exceeded"))
            tell_error(m, msg, len);
        else
            tell_error(m, over, strlen(over));
        if (nx_window_hit(m->strikes, &m->nstrikes, NX_LUAU_STRIKES, now, NX_LUAU_WINDOW_US) || m->stop)
            nx_disable(m, "CPU budget");
        return;
    }
    if (stranger && nx_window_hit(m->remote_errors, &m->nremote_errors, NX_LUAU_ERRORS, now, NX_LUAU_WINDOW_US)) {
        nx_warn_once(m, NX_WARN_REMOTE, "many errors in handlers of what other players or mods set off, only some are listed");
        return;
    }
    nx_logf(m, "error", "error in %s:", what);
    nx_luau_log(m, "error", msg, len);
    tell_error(m, msg, len);
    if (!stranger && nx_window_hit(m->errors, &m->nerrors, NX_LUAU_ERRORS, now, NX_LUAU_WINDOW_US))
        nx_disable(m, "error rate");
}

static void push_str(lua_State *L, const char *s)
{
    size_t n = 0;
    if (!s) {
        lua_pushliteral(L, "");
        return;
    }
    while (n < NX_LUAU_EVENT_STR_MAX && s[n])
        n++;
    lua_pushlstring(L, s, n);
}

static int push_args(lua_State *L, nx_mod *m, const nx_luau_event *ev, double amount)
{
    switch (ev->kind) {
    case NX_EV_MAP_START:
        push_str(L, ev->str);
        lua_pushboolean(L, ev->flag != 0);
        return 2;
    case NX_EV_NET_SESSION_END:
        push_str(L, ev->str);
        return 1;
    case NX_EV_MAP_END:
        push_str(L, ev->str);
        push_str(L, ev->str2);
        return 2;
    case NX_EV_RUN_FINISH: {
        static const struct { const char *name; int mask; } reasons[] = {
            {"loaded", NX_RUN_LOAD}, {"console", NX_RUN_CONSOLE}, {"practice", NX_RUN_PRACTICE},
            {"rules", NX_RUN_RULES}, {"jumped", NX_RUN_JUMP}, {"session", NX_RUN_SESSION},
            {"gap", NX_RUN_GAP}};
        lua_pushnumber(L, ev->num);
        lua_createtable(L, 0, 10);
        push_str(L, ev->str);
        lua_setfield(L, -2, "map");
        lua_pushinteger(L, ev->flag & 7);
        lua_setfield(L, -2, "flag");
        lua_pushboolean(L, !(ev->flag & ~7));
        lua_setfield(L, -2, "clean");
        for (size_t i = 0; i < sizeof reasons / sizeof *reasons; ++i) {
            lua_pushboolean(L, (ev->flag & reasons[i].mask) != 0);
            lua_setfield(L, -2, reasons[i].name);
        }
        lua_setreadonly(L, -1, 1);
        return 2;
    }
    case NX_EV_TICK:
    case NX_EV_SECRET_FOUND:
    case NX_EV_SAVE:
    case NX_EV_LOAD:
        lua_pushnumber(L, nx_finite(ev->num) ? ev->num : 0.0);
        return 1;
    case NX_EV_SPAWN:
        nx_push_ent(L, m, ev->ent);
        return 1;
    case NX_EV_SHOT:
    case NX_EV_RELOAD:
        nx_push_ent(L, m, ev->ent);
        lua_createtable(L, 0, 4);
        push_str(L, ev->str);
        lua_setfield(L, -2, "weapon");
        lua_pushnumber(L, ev->num);
        lua_setfield(L, -2, "count");
        if (ev->kind == NX_EV_SHOT) {
            push_str(L, ev->str2);
            lua_setfield(L, -2, "mode");
        } else {
            lua_pushinteger(L, ev->loaded);
            lua_setfield(L, -2, "loaded");
            lua_pushinteger(L, ev->reserve);
            lua_setfield(L, -2, "reserve");
        }
        lua_setreadonly(L, -1, 1);
        return 2;
    case NX_EV_WEAPON_CHANGE:
        nx_push_ent(L, m, ev->ent);
        push_str(L, ev->str);
        push_str(L, ev->str2);
        return 3;
    case NX_EV_DAMAGE:
        nx_push_ent(L, m, ev->ent);
        lua_createtable(L, 0, 3);
        lua_pushnumber(L, amount);
        lua_setfield(L, -2, "amount");
        nx_push_ent(L, m, ev->ent2);
        lua_setfield(L, -2, "source");
        push_str(L, ev->str ? ev->str : "other");
        lua_setfield(L, -2, "kind");
        lua_setreadonly(L, -1, 1);
        return 2;
    case NX_EV_PICKUP_TAKEN:
        nx_push_ent(L, m, ev->ent);
        push_str(L, ev->str);
        lua_pushvector(L, ev->pos[0], ev->pos[1], ev->pos[2]);
        return 3;
    case NX_EV_DEATH:
    case NX_EV_PICKUP:
    case NX_EV_ZONE_ENTER:
        nx_push_ent(L, m, ev->ent);
        nx_push_ent(L, m, ev->ent2);
        return 2;
    case NX_EV_INPUT:
        push_str(L, ev->str);
        lua_pushboolean(L, ev->flag != 0);
        return 2;
    case NX_EV_NET_SESSION_START:
        lua_pushboolean(L, ev->flag != 0);
        return 1;
    case NX_EV_NET_JOIN:
    case NX_EV_NET_LEAVE:
        lua_pushnumber(L, nx_finite(ev->num) ? ev->num : 0.0);
        push_str(L, ev->str);
        return 2;
    default:
        return 0;
    }
}

int nx_heard_enough(const nx_luau *h, uint64_t most)
{
    return h->busy >= NX_LUAU_HELD_US / 2 && h->heard >= most;
}

uint64_t nx_call_budget(nx_mod *m)
{
    uint64_t b = m->h->in_tick ? NX_LUAU_TICK_BUDGET_US : NX_LUAU_CALL_BUDGET_US;
    if (m->h->net_mod == m)
        return b;
    return m->used < b ? b - m->used : 0;
}

static int deliver_mod(lua_State *L)
{
    nx_dcall *c = (nx_dcall *)lua_touserdata(L, 1);
    nx_mod *m = c->m;
    int msgh, list, n, i;
    char what[48];
    lua_getref(L, m->ref_msgh);
    msgh = lua_gettop(L);
    lua_getref(L, m->ref_handlers);
    lua_rawgeti(L, -1, (int)c->ev->kind + 1);
    if (!lua_istable(L, -1))
        return 0;
    list = lua_gettop(L);
    n = lua_objlen(L, list);
    snprintf(what, sizeof what, "%s handler", nx_event_name((int)c->ev->kind));
    for (i = 1; i <= n && m->status == NX_LUAU_RUNNING && !c->cancel; i++) {
        uint64_t budget = nx_call_budget(m);
        int nargs, r;
        if (!budget || (m->h->net_mod == m && m->net_used >= 2 * NX_LUAU_CALL_BUDGET_US) ||
            (m->h->remote && nx_heard_enough(m->h, 2 * NX_LUAU_CALL_BUDGET_US))) {
            nx_warn_once(m, NX_WARN_BUDGET, "CPU budget used up, further handlers are not called");
            break;
        }
        lua_rawgeti(L, list, i);
        nargs = push_args(L, m, c->ev, c->amount);
        r = nx_protected(m, L, nargs, 1, msgh, budget);
        if (r != NX_OK) {
            record_failure(m, r, what, c->stranger, L);
        } else if (c->change_damage) {
            if (lua_type(L, -1) == LUA_TNUMBER) {
                double v = lua_tonumber(L, -1);
                if (nx_finite(v))
                    c->amount = v < 0.0 ? 0.0 : v > 1e6 ? 1e6 : v;
                else
                    nx_logf(m, "warn", "damage handler returned a non-finite number");
            } else if (lua_type(L, -1) == LUA_TBOOLEAN && !lua_toboolean(L, -1)) {
                c->cancel = 1;
            }
        } else if (c->ev->kind == NX_EV_PICKUP) {
            if (lua_type(L, -1) == LUA_TBOOLEAN && !lua_toboolean(L, -1))
                c->cancel = 1;
        }
        lua_settop(L, list);
    }
    return 0;
}

int nx_luau_handles(const nx_luau *h, size_t mod, nx_luau_event_kind kind)
{
    const nx_mod *m = h && mod < h->nmods ? &h->mods[mod] : NULL;
    int found;
    if (!m || m->status != NX_LUAU_RUNNING || !m->L || h->game.missing_events & 1u << kind)
        return 0;
    lua_getref(m->L, m->ref_handlers);
    lua_rawgeti(m->L, -1, (int)kind + 1);
    found = lua_istable(m->L, -1);
    lua_pop(m->L, 2);
    return found;
}

static void close_pending(nx_luau *h)
{
    size_t i;
    if (h->depth)
        return;
    for (i = 0; i < h->nmods; i++) {
        nx_mod *m = &h->mods[i];
        if (m->pending_close && m->L)
            close_mod(m);
    }
}

static void finish_call(nx_mod *m, int st)
{
    loading = 0;
    nx_lookups_left = UINT32_MAX;
    if (m->mem_failed)
        nx_disable(m, no_memory(m));
    else if (st && m->status == NX_LUAU_RUNNING)
        nx_luau_log(m, "error", "internal error while calling the mod", 36);
    if (m->T)
        lua_settop(m->T, 0);
}

static int others_play(nx_luau *h)
{
    uint64_t now = nx_now(h);
    if (h->has_net && h->net.state && h->net.state(h->net.ctx) != NX_NET_NONE)
        h->shared_until = now + NX_LUAU_WINDOW_US;
    return now < h->shared_until;
}

static int own_player(nx_luau *h, nx_game_ent ent)
{
    nx_game_ent me;
    return h->game.player_get && h->game.player_get(h->game.ctx, &me) && me.index == ent.index && me.gen == ent.gen;
}

static int deliver(nx_luau *h, const nx_luau_event *ev, double *amount, nx_mod *by)
{
    nx_dcall c;
    size_t i;
    int shared = NX_SHARED_WORLD >> ev->kind & 1, session = shared && others_play(h);
    int remote = h->remote || ev->kind == NX_EV_NET_JOIN || ev->kind == NX_EV_NET_LEAVE;
    memset(&c, 0, sizeof c);
    c.ev = ev;
    if (ev->kind == NX_EV_DAMAGE) {
        c.amount = amount ? *amount : ev->num;
        if (!nx_finite(c.amount))
            c.amount = 0;
        c.change_damage = amount && (!nx_joined(h) || own_player(h, ev->ent));
        h->order_depth = ev->depth >= NX_LUAU_DEPTH ? NX_LUAU_DEPTH + 1 : ev->depth + 1;
    }
    for (i = 0; i < h->nmods && !c.cancel; i++) {
        nx_mod *m = &h->mods[i];
        int st;
        if (m->status != NX_LUAU_RUNNING || !m->active || !m->T)
            continue;
        c.m = m;
        c.stranger = remote || session || (shared && by && by != m);
        m->spare = c.stranger ? NX_LUAU_TICK_BUDGET_US : 0;
        m->payer = c.stranger && !remote && by != m ? by : NULL;
        h->depth = 1;
        h->cur = m;
        if (remote)
            h->net_mod = m;
        st = lua_cpcall(m->T, deliver_mod, &c);
        if (remote)
            h->net_mod = NULL;
        h->depth = 0;
        h->cur = NULL;
        finish_call(m, st);
    }
    h->order_depth = 0;
    if (c.change_damage)
        *amount = c.amount;
    return c.cancel;
}

static void copy_str(char *dst, const char *src)
{
    size_t n = 0;
    while (src && n < NX_LUAU_EVENT_STR_MAX && src[n]) {
        dst[n] = src[n];
        n++;
    }
    dst[n] = 0;
}

static void enqueue(nx_luau *h, const nx_luau_event *ev, const double *amount, nx_mod *by)
{
    nx_qevent *q;
    if (h->qcount >= NX_LUAU_QUEUE_MAX || h->qlen >= NX_LUAU_QUEUE_MAX) {
        if (h->cur)
            nx_warn_once(h->cur, NX_WARN_QUEUE, "event queue full, events dropped");
        return;
    }
    q = &h->queue[h->qlen++];
    h->qcount++;
    q->ev = *ev;
    if (ev->kind == NX_EV_DAMAGE && amount)
        q->ev.num = *amount;
    q->by = by ? by : h->cur;
    copy_str(q->s1, ev->str);
    copy_str(q->s2, ev->str2);
    q->ev.str = ev->str ? q->s1 : NULL;
    q->ev.str2 = ev->str2 ? q->s2 : NULL;
}

static void drain(nx_luau *h)
{
    size_t i;
    for (i = 0; i < h->qlen; i++)
        deliver(h, &h->queue[i].ev, NULL, h->queue[i].by);
    h->qlen = 0;
}

static void new_counts(nx_luau *h)
{
    for (size_t i = 0; i < h->nmods; i++) {
        nx_mod *m = &h->mods[i];
        m->used = 0;
        m->api_calls = 0;
        m->spawns = 0;
        m->orders = 0;
        m->rays = 0;
        m->ray_length = 0;
        m->warned &= NX_WARN_COLOR | NX_WARN_REMOTE;
    }
}

int nx_luau_dispatch(nx_luau *h, const nx_luau_event *ev, double *amount)
{
    int cancel;
    size_t i;
    double raw;
    if (!h || !ev || (unsigned)ev->kind >= NX_EV_COUNT || ev->kind == NX_EV_TICK)
        return 0;
    nx_mod *by = ev->by > 0 && (size_t)ev->by <= h->nmods ? &h->mods[ev->by - 1] : NULL;
    if (h->depth) {
        enqueue(h, ev, amount, by);
        return 0;
    }
    if (ev->kind == NX_EV_DAMAGE && !amount) {
        raw = ev->num;
        amount = &raw;
    }
    if (!h->in_tick && NX_OWN_BUDGET >> ev->kind & 1)
        for (i = 0; i < h->nmods; i++)
            h->mods[i].used = 0;
    if (ev->kind == NX_EV_MAP_START)
        new_counts(h);
    if (ev->kind == NX_EV_UI_DRAW) {
        for (i = 0; i < h->nmods; i++) {
            h->mods[i].draws = 0;
            h->mods[i].api_calls = 0;
            h->mods[i].warned &= ~(unsigned)(NX_WARN_DRAW | NX_WARN_API | NX_WARN_BUDGET);
        }
        h->qcount = 0;
        h->in_ui_draw = 1;
    }
    cancel = deliver(h, ev, amount, by);
    h->in_ui_draw = 0;
    drain(h);
    close_pending(h);
    return cancel;
}

void nx_luau_tick_begin(nx_luau *h, double dt)
{
    nx_luau_event ev;
    if (!h || h->depth)
        return;
    close_pending(h);
    h->in_tick = 1;
    h->qcount = 0;
    new_counts(h);
    memset(&ev, 0, sizeof ev);
    ev.kind = NX_EV_TICK;
    ev.num = nx_finite(dt) ? dt : 0.0;
    deliver(h, &ev, NULL, NULL);
    drain(h);
    close_pending(h);
}

void nx_luau_tick_end(nx_luau *h)
{
    size_t i;
    if (!h)
        return;
    if (!h->depth)
        for (i = 0; i < h->nmods; i++)
            h->mods[i].used = 0;
    h->in_tick = 0;
    close_pending(h);
}

static int run_main_fn(lua_State *L)
{
    nx_mod *m = (nx_mod *)lua_touserdata(L, 1);
    const char *bad = m->h->game.script_error ? NX_LUAU_MISTAKE : NX_LUAU_DAMAGED, *err = NULL;
    int msgh, r;
    lua_getref(L, m->ref_msgh);
    msgh = lua_gettop(L);
    r = nx_load_chunk(L, m, m->script, &err);
    if (r == 0) {
        nx_logf(m, "error", "main chunk %s: %s", m->script, err);
        tell_error(m, err, strlen(err));
        nx_disable(m, bad);
        return 0;
    }
    if (r < 0) {
        size_t len;
        const char *msg = top_message(L, &len);
        nx_luau_log(m, "error", msg, len);
        tell_error(m, msg, len);
        nx_disable(m, bad);
        return 0;
    }
    m->chunks = 1;
    r = nx_protected(m, L, 0, 0, msgh, NX_LUAU_MAIN_BUDGET_US);
    m->used = 0;
    if (r != NX_OK) {
        size_t len;
        const char *msg = top_message(L, &len);
        nx_luau_log(m, "error", msg, len);
        tell_error(m, msg, len);
        nx_disable(m, r == NX_MEM ? no_memory(m) : r == NX_OVER ? "CPU budget" : NX_LUAU_FAILED);
    }
    return 0;
}

void nx_luau_run_main(nx_luau *h)
{
    size_t i;
    if (!h || h->depth)
        return;
    for (i = 0; i < h->nmods; i++) {
        nx_mod *m = &h->mods[i];
        int st;
        if (m->status != NX_LUAU_READY)
            continue;
        m->status = NX_LUAU_RUNNING;
        m->in_main = 1;
        h->depth = 1;
        h->cur = m;
        st = lua_cpcall(m->T, run_main_fn, m);
        h->depth = 0;
        h->cur = NULL;
        m->in_main = 0;
        if (st && m->status == NX_LUAU_RUNNING && !m->mem_failed)
            nx_disable(m, NX_LUAU_FAILED);
        finish_call(m, st);
        drain(h);
        close_pending(h);
    }
}

typedef struct {
    nx_mod *mod;
    char *code;
    size_t size;
    int ok;
} trial;

static int try_rule(lua_State *L)
{
    trial *t = lua_touserdata(L, 1);
    nx_mod *m = t->mod;
    lua_getref(L, m->ref_msgh);
    int handler = lua_gettop(L);
    lua_setsafeenv(L, LUA_GLOBALSINDEX, 0);
    if (!load_code(L, "@Try it", t->code, t->size) &&
        nx_protected(m, L, 0, 0, handler, NX_LUAU_CALL_BUDGET_US) == NX_OK) {
        t->ok = 1;
    } else {
        size_t len;
        const char *msg = top_message(L, &len);
        nx_luau_log(m, "error", msg, len);
        tell_error(m, msg, len);
    }
    return 0;
}

int nx_luau_trial(nx_luau *h, int slot, const unsigned char *source, size_t len)
{
    if (!h || h->depth || slot < 0 || (size_t)slot >= h->nmods || !source ||
        !len || len > 16384 || !nx_luau_source_ok(source, len))
        return 0;
    nx_mod *m = &h->mods[slot];
    if (m->status != NX_LUAU_RUNNING)
        return 0;
    trial t = {m, NULL, 0, 0};
    t.code = nx_luau_compile(source, len, &t.size);
    if (!t.code)
        return 0;
    int ok = nx_enter_mod(m, try_rule, &t);
    free(t.code);
    return ok && t.ok;
}

static int setup_state(lua_State *L)
{
    nx_mod *m = (nx_mod *)lua_touserdata(L, 1);
    lua_State *T;
    lua_gc(L, LUA_GCSETGOAL, 150);
    nx_env_open(L, m);
    nx_api_open(L, m);
    lua_pushcfunction(L, nx_msgh, "msgh");
    m->ref_msgh = lua_ref(L, -1);
    lua_pop(L, 1);
    luaL_sandbox(L);
    T = lua_newthread(L);
    lua_ref(L, -1);
    lua_pop(L, 1);
    luaL_sandboxthread(T);
    m->T = T;
    return 0;
}

static int script_path_ok(const char *script, char out[NX_VFS_PATH_MAX + 1])
{
    size_t n;
    if (nx_vfs_path_normalize(script, strlen(script), NX_VFS_FILE, out) != NX_VFS_OK)
        return 0;
    n = strlen(out);
    return n > 13 && memcmp(out, "scripts/", 8) == 0 && memcmp(out + n - 5, ".luau", 5) == 0;
}

static void copy_title(char *dst, size_t cap, const char *src)
{
    size_t n = 0;
    while (src && src[n] && n + 1 < cap && n < 48) {
        unsigned char c = (unsigned char)src[n];
        dst[n] = (char)(c >= 0x20 && c < 0x7F ? c : '?');
        n++;
    }
    dst[n] = 0;
}

static void not_started(nx_mod *m, const char *reason)
{
    m->status = NX_LUAU_NOT_STARTED;
    m->reason = reason;
}

static void create_mod(nx_luau *h, nx_mod *m, const nx_luau_mod_config *c)
{
    unsigned mb;
    copy_title(m->title, sizeof m->title, c->title ? c->title : c->id);
    m->active = c->active;
    m->net = c->net;
    if (!c->id || strlen(c->id) > NX_VFS_MOD_ID_MAX || !nx_vfs_valid_mod_id(c->id, strlen(c->id))) {
        not_started(m, "invalid mod id");
        return;
    }
    memcpy(m->id, c->id, strlen(c->id) + 1);
    if (!c->title)
        copy_title(m->title, sizeof m->title, m->id);
    if (!c->script) {
        m->status = NX_LUAU_NO_SCRIPT;
        return;
    }
    if (!script_path_ok(c->script, m->script)) {
        not_started(m, "invalid script path");
        return;
    }
    mb = c->memory_mb ? c->memory_mb : NX_LUAU_MEM_DEFAULT_MB;
    if (mb > NX_LUAU_MEM_MAX_MB) {
        not_started(m, "memory_mb over 64");
        return;
    }
    m->cap = (uint64_t)mb << 20;
    nx_rng_seed(m, h->seed);
    m->L = lua_newstate(nx_alloc, m);
    if (!m->L) {
        not_started(m, "out of memory");
        return;
    }
    lua_callbacks(m->L)->userdata = m;
    lua_callbacks(m->L)->interrupt = nx_interrupt;
    lua_setpointerencodekey(m->L, h->seed ^ 0x9E3779B97F4A7C15u, (uint64_t)nx_luau_clock_us(),
                            (uint64_t)(uintptr_t)m, (uint64_t)m->index + 1);
    if (lua_cpcall(m->L, setup_state, m) != 0 || m->mem_failed) {
        lua_close(m->L);
        m->L = NULL;
        m->T = NULL;
        not_started(m, m->mem_failed ? "memory cap too small" : "setup failed");
        return;
    }
    m->status = NX_LUAU_READY;
}

nx_luau *nx_luau_create(const nx_luau_config *cfg, const nx_luau_mod_config *mods, size_t n)
{
    nx_luau *h;
    static int keyed;
    size_t i;
    if (!cfg || !cfg->game || (n && !mods) || n > 4096)
        return NULL;
    if (!keyed) {
        memcpy(hash_key, &cfg->hash_key, sizeof hash_key);
        keyed = 1;
    }
    h = (nx_luau *)calloc(1, sizeof *h);
    if (!h)
        return NULL;
    h->game = *cfg->game;
    if (cfg->net) {
        h->net = *cfg->net;
        h->has_net = 1;
    }
    h->clock_us = cfg->clock_us;
    h->thread_us = cfg->clock_us ? cfg->thread_us : own_thread_us;
    h->clock_ctx = cfg->clock_ctx;
    h->seed = cfg->session_seed;
    h->queue = (nx_qevent *)calloc(NX_LUAU_QUEUE_MAX, sizeof *h->queue);
    h->mods = (nx_mod *)calloc(n ? n : 1, sizeof *h->mods);
    if (!h->queue || !h->mods) {
        free(h->queue);
        free(h->mods);
        free(h);
        return NULL;
    }
    h->nmods = n;
    for (i = 0; i < n; i++) {
        h->mods[i].h = h;
        h->mods[i].index = (int)i;
        create_mod(h, &h->mods[i], &mods[i]);
    }
    return h;
}

void nx_luau_set_active(nx_luau *h, size_t mod, int active)
{
    if (h && mod < h->nmods)
        h->mods[mod].active = active;
}

void nx_luau_set_session_seed(nx_luau *h, uint64_t seed)
{
    size_t i;
    if (!h)
        return;
    h->seed = seed;
    for (i = 0; i < h->nmods; i++)
        nx_rng_seed(&h->mods[i], seed);
}

void nx_luau_destroy(nx_luau *h)
{
    size_t i;
    if (!h)
        return;
    for (i = 0; i < h->nmods; i++) {
        nx_mod *m = &h->mods[i];
        if (m->L)
            lua_close(m->L);
        free(m->scratch);
        nx_store_free(&m->store);
    }
    free(h->mods);
    free(h->queue);
    free(h);
}

size_t nx_luau_mod_count(const nx_luau *h)
{
    return h ? h->nmods : 0;
}

nx_luau_status nx_luau_mod_status(const nx_luau *h, size_t mod)
{
    return h && mod < h->nmods ? h->mods[mod].status : NX_LUAU_NOT_STARTED;
}

const char *nx_luau_mod_reason(const nx_luau *h, size_t mod)
{
    return h && mod < h->nmods ? h->mods[mod].reason : NULL;
}

const char *nx_luau_mod_message(const nx_luau *h, size_t mod)
{
    return h && mod < h->nmods && h->mods[mod].message[0] ? h->mods[mod].message : NULL;
}

const char *nx_luau_mod_error(const nx_luau *h, size_t mod)
{
    return h && mod < h->nmods && h->mods[mod].failed[0] ? h->mods[mod].failed : NULL;
}

uint64_t nx_luau_mod_memory(const nx_luau *h, size_t mod)
{
    return h && mod < h->nmods ? h->mods[mod].live : 0;
}

int nx_call(nx_mod *m, lua_State *L, int nargs, int nres, int msgh, uint64_t budget,
            const char *what)
{
    int r = nx_protected(m, L, nargs, nres, msgh, budget);
    if (r != NX_OK) {
        record_failure(m, r, what, 1, L);
        return 0;
    }
    return 1;
}

int nx_enter_mod(nx_mod *m, lua_CFunction fn, void *ud)
{
    nx_luau *h = m->h;
    int st;
    h->depth = 1;
    h->cur = m;
    st = lua_cpcall(m->T, fn, ud);
    h->depth = 0;
    h->cur = NULL;
    finish_call(m, st);
    drain(h);
    close_pending(h);
    return st == 0;
}
