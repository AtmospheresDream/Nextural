#include "nx_loader.h"
#include "nx_sha256.h"

#include <string.h>
#include <windows.h>

#define POOL_SIZE 0x10000u
#define POOL_MAX 16
#define SLOT 64

#define READABLE (PAGE_READONLY | PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READ | \
                  PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY)
#define EXECUTABLE (PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY)

static uint8_t *g_pool[POOL_MAX];
static size_t g_npool, g_used;
static struct {
    uint8_t *t;
    unsigned len;
} g_live[NX_MAX_DETOURS];
static size_t g_nlive;

static int range_ok(uint32_t addr, uint32_t len, DWORD need)
{
    uint64_t a = addr, end = (uint64_t)addr + len;
    if (len == 0 || addr == 0 || end > UINT64_C(0xFFFFFFFF))
        return 0;
    while (a < end) {
        MEMORY_BASIC_INFORMATION mi;
        uint64_t next;
        if (!VirtualQuery((const void *)(uintptr_t)a, &mi, sizeof mi) || mi.State != MEM_COMMIT ||
            (mi.Protect & (PAGE_GUARD | PAGE_NOACCESS)) || !(mi.Protect & need))
            return 0;
        next = (uint64_t)(uintptr_t)mi.BaseAddress + mi.RegionSize;
        if (next <= a)
            return 0;
        a = next;
    }
    return 1;
}

int nx_mem_readable(const void *p, uint32_t len)
{
    return range_ok((uint32_t)(uintptr_t)p, len, READABLE);
}

int nx_mem_hash(uint32_t addr, uint32_t len, uint8_t out[32])
{
    if (!range_ok(addr, len, READABLE))
        return -1;
    nx_sha256((const void *)(uintptr_t)addr, len, out);
    return 0;
}

int nx_write_code(uint8_t *dst, const uint8_t *src, size_t n)
{
    DWORD old, tmp;
    if (!VirtualProtect(dst, n, PAGE_EXECUTE_READWRITE, &old))
        return -1;
    if (n > 1)
        memcpy(dst + 1, src + 1, n - 1);
    dst[0] = src[0];
    VirtualProtect(dst, n, old, &tmp);
    FlushInstructionCache(GetCurrentProcess(), dst, n);
    return 0;
}

static uint8_t *pool_next(void)
{
    if (g_npool == 0 || g_used + SLOT > POOL_SIZE) {
        void *p;
        if (g_npool == POOL_MAX)
            return NULL;
        p = VirtualAlloc(NULL, POOL_SIZE, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READ);
        if (!p)
            return NULL;
        g_pool[g_npool++] = p;
        g_used = 0;
    }
    return g_pool[g_npool - 1] + g_used;
}

static uint8_t *pool_put(const uint8_t code[SLOT])
{
    uint8_t *s = pool_next();
    if (!s || nx_write_code(s, code, SLOT) != 0)
        return NULL;
    g_used += SLOT;
    return s;
}

static void put_rel(uint8_t *at, const uint8_t *code_at, uint32_t dest)
{
    uint32_t rel = dest - (uint32_t)(uintptr_t)(code_at + 5);
    memcpy(at, &rel, 4);
}

nx_fn nx_thunk_noop(unsigned pop)
{
    uint8_t code[SLOT];
    uint8_t *s;
    if (pop > 0xFFFF)
        return NULL;
    memset(code, 0xCC, sizeof code);
    code[0] = 0x31;
    code[1] = 0xC0;
    if (pop == 0) {
        code[2] = 0xC3;
    } else {
        code[2] = 0xC2;
        code[3] = (uint8_t)(pop & 0xFF);
        code[4] = (uint8_t)(pop >> 8);
    }
    s = pool_put(code);
    return s ? (nx_fn)(uintptr_t)s : NULL;
}

static uint8_t *notify_thunk(nx_notify_fn fn, const uint8_t *next)
{
    uint8_t code[SLOT];
    uint8_t *s;
    uint32_t f = (uint32_t)(uintptr_t)fn;
    size_t k;
    memset(code, 0xCC, sizeof code);
    code[0] = 0x60;
    code[1] = 0x9C;
    code[2] = 0x54;
    code[3] = 0xB8;
    memcpy(code + 4, &f, 4);
    code[8] = 0xFF;
    code[9] = 0xD0;
    code[10] = 0x83;
    code[11] = 0xC4;
    code[12] = 0x04;
    code[13] = 0x9D;
    code[14] = 0x61;
    k = 15;
    s = pool_next();
    if (!s)
        return NULL;
    code[k] = 0xE9;
    put_rel(code + k + 1, s + k, (uint32_t)(uintptr_t)next);
    return pool_put(code);
}

int nx_detour_install(nx_detour *d, void *target, unsigned steal, nx_fn handler,
                      nx_notify_fn notify, nx_fn *tramp)
{
    uint8_t code[SLOT], *t = target, *tr, *dest;
    uint32_t ta = (uint32_t)(uintptr_t)target;
    size_t i;
    memset(d, 0, sizeof *d);
    if (!t || steal < NX_STEAL_MIN || steal > NX_STEAL_MAX || (!handler && !notify) ||
        g_nlive == NX_MAX_DETOURS || !range_ok(ta, steal, EXECUTABLE))
        return -1;
    for (i = 0; i < g_nlive; i++)
        if (t < g_live[i].t + g_live[i].len && g_live[i].t < t + steal)
            return -1;
    tr = pool_next();
    if (!tr)
        return -1;
    memset(code, 0xCC, sizeof code);
    memcpy(code, t, steal);
    code[steal] = 0xE9;
    put_rel(code + steal + 1, tr + steal, ta + steal);
    if (pool_put(code) != tr)
        return -1;
    dest = (uint8_t *)(uintptr_t)handler;
    if (notify) {
        dest = notify_thunk(notify, tr);
        if (!dest)
            return -1;
    }
    d->target = t;
    d->len = (uint8_t)steal;
    memcpy(d->saved, t, steal);
    memset(d->patch, 0xCC, sizeof d->patch);
    d->patch[0] = 0xE9;
    put_rel(d->patch + 1, t, (uint32_t)(uintptr_t)dest);
    if (tramp)
        *tramp = (nx_fn)(uintptr_t)tr;
    if (nx_write_code(t, d->patch, steal) != 0) {
        memset(d, 0, sizeof *d);
        if (tramp)
            *tramp = NULL;
        return -1;
    }
    d->tramp = tr;
    g_live[g_nlive].t = t;
    g_live[g_nlive].len = steal;
    g_nlive++;
    return 0;
}

int nx_detour_remove(nx_detour *d)
{
    size_t i;
    if (!d->target || memcmp(d->target, d->patch, d->len) != 0)
        return -1;
    if (nx_write_code(d->target, d->saved, d->len) != 0)
        return -1;
    for (i = 0; i < g_nlive; i++)
        if (g_live[i].t == d->target) {
            g_live[i] = g_live[--g_nlive];
            break;
        }
    d->target = NULL;
    return 0;
}

nx_fn nx_thunk_custom(const char *custom, nx_fn handler)
{
    static const uint8_t head[] = {0x8D, 0x44, 0x24, 0x04, 0x50, 0x51, 0xFC, 0xB8};
    static const uint8_t tail[] = {0xFF, 0xD0, 0x83, 0xC4, 0x08, 0xC2, 0x1C, 0x00};
    uint8_t code[SLOT];
    uint8_t *s;
    uint32_t f = (uint32_t)(uintptr_t)handler;
    if (!handler || !nx_custom_known(custom))
        return NULL;
    if (!strcmp(custom, "eax=item"))
        return handler;
    memset(code, 0xCC, sizeof code);
    memcpy(code, head, sizeof head);
    memcpy(code + sizeof head, &f, 4);
    memcpy(code + sizeof head + 4, tail, sizeof tail);
    s = pool_put(code);
    return s ? (nx_fn)(uintptr_t)s : NULL;
}
