#include "mod_coop_rows.h"
#include "mod_coop.h"

static LONGLONG poll_time, flush_time, coop_time;

static LONGLONG counter(void)
{
    LARGE_INTEGER t;
    QueryPerformanceCounter(&t);
    return t.QuadPart;
}

void many_poll(nx_net *session, uint64_t now)
{
    LONGLONG before = counter();
    nx_net_poll(session, now);
    poll_time += counter() - before;
}

void many_flush(nx_net *session)
{
    LONGLONG before = counter();
    nx_net_flush(session);
    flush_time += counter() - before;
}

void many_coop(nx_net *session, int tick, int same_map)
{
    LONGLONG before = counter();
    nx_coop_frame(session, tick, same_map);
    coop_time += counter() - before;
}

static void measure(int mi, int tick)
{
    static LARGE_INTEGER freq;
    static LONGLONG total, net;
    static unsigned count, exported;
    static char line[930];
    static size_t used;
    LARGE_INTEGER a, b;
    if (!freq.QuadPart)
        QueryPerformanceFrequency(&freq);
    QueryPerformanceCounter(&a);
    g_mods[mi]->frame(&g_ctx, tick);
    QueryPerformanceCounter(&b);
    total += b.QuadPart - a.QuadPart;
    if (mi != M_NET)
        return;
    net += b.QuadPart - a.QuadPart;
    if (!tick)
        return;
    if (!exported && placements.valid) {
        char hex[65];
        for (int i = 0; i < 32; ++i)
            snprintf(hex + 2 * i, 3, "%02x", placements.digest[i]);
        nx_log("many layout %u %s", (unsigned)placements.count, hex);
        exported = 1;
    }
    used += (size_t)snprintf(line + used, sizeof line - used, " %lu/%lu/%lu/%lu/%lu", (unsigned long)(total * 1000000 / freq.QuadPart),
                             (unsigned long)(net * 1000000 / freq.QuadPart), (unsigned long)(poll_time * 1000000 / freq.QuadPart),
                             (unsigned long)(flush_time * 1000000 / freq.QuadPart), (unsigned long)(coop_time * 1000000 / freq.QuadPart));
    net = total = poll_time = flush_time = coop_time = 0;
    if (++count == 30 || used > sizeof line - 64) {
        FILETIME t;
        GetSystemTimeAsFileTime(&t);
        uint64_t ms = (((uint64_t)t.dwHighDateTime << 32 | t.dwLowDateTime) - 116444736000000000ull) / 10000;
        nx_log("many time %llu%s", (unsigned long long)ms, line);
        count = 0;
        used = 0;
    }
}
