#include "pretend.h"
#include "wire.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
#include <winsock2.h>
#include <windows.h>
typedef SOCKET sock;
#define NO_SOCK INVALID_SOCKET
#else
#include <arpa/inet.h>
#include <fcntl.h>
#include <pthread.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>
typedef int sock;
#define NO_SOCK (-1)
#endif

enum {
    TALKS = 64,
    KEPT = 256,
    HELD_MOST = 512,
    CALL_MS = 200,
    ROUTE_MS = 120,
    ALIVE_MS = 1000,
    SILENT_MS = 10000,
    ASKED_MS = 10000,
    IDLE_MS = 180000,
    SENT = 1,
    NO_CONNECTION = 3,
    INVALID = 8,
    LIMIT = 25,
    IGNORED = 41,
    RELAYED = 16,
    CLOSED_BY_PEER = 4,
    PROBLEM = 5
};

typedef enum { FREE, ASKED, CALLING, ROUTE, OPEN, BROKEN } phase;

typedef struct note {
    nxs_message out;
    struct note *next;
    int len;
    uint8_t bytes[PRETEND_LONGEST];
} note;

typedef struct talk {
    uint64_t who, since, heard, called, alive, used, opens;
    uint32_t number;
    phase at;
    int why;
    note *kept;
    int nkept;
} talk;

static struct {
    int ready, ended, pumped, access, login;
    sock s;
    struct sockaddr_in router;
    uint64_t self, here_said, here_heard, first_heard, asked;
    char fault[64];
    uint32_t numbers;
    int32_t ice, bytes, messages, longest;
    uint32_t *handed;
    talk talks[TALKS];
    note *first, *last;
    int held;
} g;

#ifdef _WIN32
static CRITICAL_SECTION guard;
static void take_lock(void) { EnterCriticalSection(&guard); }
static void drop_lock(void) { LeaveCriticalSection(&guard); }
static uint64_t now_ms(void)
{
    LARGE_INTEGER c, f;
    QueryPerformanceCounter(&c);
    QueryPerformanceFrequency(&f);
    return (uint64_t)c.QuadPart * 1000 / (uint64_t)f.QuadPart;
}
#else
static pthread_mutex_t guard = PTHREAD_MUTEX_INITIALIZER;
static void take_lock(void) { pthread_mutex_lock(&guard); }
static void drop_lock(void) { pthread_mutex_unlock(&guard); }
static uint64_t now_ms(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint64_t)t.tv_sec * 1000 + (uint64_t)t.tv_nsec / 1000000;
}
#endif

static void post(int kind, uint64_t to, uint32_t number, int channel, const void *data, int size)
{
    pretend_mail m = {PRETEND_MAGIC, 0, 0, 0, 0, 0, 0, {0}};
    if (g.ended)
        return;
    m.kind = (uint32_t)kind;
    m.from = g.self;
    m.to = to;
    m.talk = number;
    m.channel = channel;
    m.size = (uint32_t)size;
    if (size)
        memcpy(m.data, data, (size_t)size);
    sendto(g.s, (const char *)&m, PRETEND_HEAD + size, 0, (const struct sockaddr *)&g.router, sizeof g.router);
}

static void wrong(const char *what)
{
    int size = (int)strlen(what);
    fprintf(stderr, "pretended Steam: %s\n", what);
    if (g.ready)
        post(PRETEND_WRONG, 0, 0, 0, what, size < PRETEND_LONGEST ? size : PRETEND_LONGEST);
}

void pretend_wrong(const char *what)
{
    take_lock();
    wrong(what);
    drop_lock();
}

int pretend_fault(const char *name)
{
    size_t n = strlen(name);
    for (const char *p = g.fault; (p = strstr(p, name)); p += n)
        if ((p == g.fault || p[-1] == ',') && (!p[n] || p[n] == ',' || p[n] == '='))
            return p[n] == '=' ? atoi(p + n + 1) : 1;
    return 0;
}

static uint32_t dice(void)
{
    static uint32_t x;
    if (!x)
        x = (uint32_t)now_ms() | 1;
    x ^= x << 13;
    x ^= x >> 17;
    return x ^= x << 5;
}

static int bent(int right, unsigned often)
{
    static const int ends[] = {0, 1, -1, 2, 3, 4, 5, 100, 1202, 1203, 4096, 60000, 0x7FFFFFFF, -0x7FFFFFFF - 1};
    if (!g.first_heard || !pretend_fault("bent") || dice() % often)
        return right;
    return dice() % 2 ? ends[dice() % (sizeof ends / sizeof *ends)] : (int)dice();
}

static talk *find(uint64_t who)
{
    for (int i = 0; i < TALKS; ++i)
        if (g.talks[i].at != FREE && g.talks[i].who == who)
            return &g.talks[i];
    return NULL;
}

static void forget_kept(talk *t)
{
    while (t->kept) {
        note *next = t->kept->next;
        free(t->kept);
        t->kept = next;
    }
    t->nkept = 0;
}

static void end_talk(talk *t, phase at, int why)
{
    forget_kept(t);
    t->at = at;
    t->why = why;
    t->since = now_ms();
}

static talk *begin(uint64_t who, uint32_t number, phase at)
{
    talk *t = find(who);
    for (int i = 0; !t && i < TALKS; ++i)
        if (g.talks[i].at == FREE)
            t = &g.talks[i];
    if (!t) {
        wrong("more than 64 sessions");
        return NULL;
    }
    forget_kept(t);
    memset(t, 0, sizeof *t);
    t->who = who;
    t->number = number;
    t->at = at;
    t->since = t->heard = t->used = now_ms();
    return t;
}

static void opened(talk *t)
{
    note **at = &t->kept;
    t->at = OPEN;
    t->heard = t->used = now_ms();
    while (*at) {
        post(PRETEND_SURE, t->who, t->number, (*at)->out.box, (*at)->bytes, (*at)->len);
        at = &(*at)->next;
    }
    forget_kept(t);
}

static void finds(talk *t)
{
    int slow = pretend_fault("slow");
    t->at = ROUTE;
    t->heard = t->used = now_ms();
    t->opens = t->heard + (uint64_t)(slow ? slow : ROUTE_MS);
}

static void NXS_CDECL release(nxs_message *m)
{
    take_lock();
    --g.held;
    drop_lock();
    free(m);
}

static void arrived(talk *t, const pretend_mail *m)
{
    note *n;
    if ((int)m->size > g.longest)
        return;
    n = calloc(1, sizeof *n);
    if (!n)
        return;
    n->len = (int)m->size;
    memcpy(n->bytes, m->data, m->size);
    n->out.data = n->bytes;
    n->out.size = n->len;
    n->out.connection = t->number;
    n->out.who.type = NXS_ID_STEAM;
    n->out.who.size = 8;
    n->out.who.u.steam = t->who;
    n->out.release = release;
    n->out.box = m->channel;
    if (g.last)
        g.last->next = n;
    else
        g.first = n;
    g.last = n;
}

static void hear(const pretend_mail *m)
{
    talk *t;
    uint64_t now = now_ms();
    if (m->kind == PRETEND_HERE) {
        g.here_heard = now;
        if (!g.first_heard)
            g.first_heard = now;
        return;
    }
    if (m->to != g.self) {
        wrong("mail for somebody else");
        return;
    }
    t = find(m->from);
    if (t && t->number == m->talk && t->at != BROKEN)
        t->heard = now;
    switch (m->kind) {
    case PRETEND_CALL:
        if (!t || t->at == BROKEN || t->at == ASKED) {
            if (!t || t->at == BROKEN || t->number != m->talk)
                begin(m->from, m->talk, ASKED);
        } else if (t->at == CALLING && m->talk > t->number) {
            t->number = m->talk;
            post(PRETEND_ANSWER, t->who, t->number, 0, NULL, 0);
            finds(t);
        } else if ((t->at == ROUTE || t->at == OPEN) && t->number == m->talk)
            post(PRETEND_ANSWER, t->who, t->number, 0, NULL, 0);
        break;
    case PRETEND_ANSWER:
        if (t && t->at == CALLING && t->number == m->talk)
            finds(t);
        break;
    case PRETEND_CLOSE:
        if (t && t->number == m->talk && t->at != BROKEN)
            end_talk(t, BROKEN, CLOSED_BY_PEER);
        break;
    case PRETEND_ALIVE:
    case PRETEND_DATA:
    case PRETEND_SURE:
        if (!t || t->number != m->talk) {
            if (!t || t->at == BROKEN)
                post(PRETEND_CLOSE, m->from, m->talk, 0, NULL, 0);
            break;
        }
        if (t->at == CALLING)
            finds(t);
        if (t->at == ROUTE && m->kind != PRETEND_ALIVE)
            opened(t);
        if (t->at == OPEN && m->kind != PRETEND_ALIVE) {
            t->used = now;
            arrived(t, m);
        }
        break;
    default:
        wrong("unknown mail");
    }
}

static void work(void)
{
    pretend_mail m;
    uint64_t now;
    if (g.ended)
        return;
    for (;;) {
        long len = recvfrom(g.s, (char *)&m, sizeof m, 0, NULL, NULL);
        if (len < 0) {
#ifdef _WIN32
            if (WSAGetLastError() == WSAECONNRESET)
                continue;
#endif
            break;
        }
        if (len >= PRETEND_HEAD && m.magic == PRETEND_MAGIC && m.size == (uint32_t)(len - PRETEND_HEAD))
            hear(&m);
    }
    now = now_ms();
    if (!pretend_fault("away") && now - g.here_said >= (g.here_heard ? 1000u : 100u)) {
        g.here_said = now;
        post(PRETEND_HERE, 0, 0, 0, NULL, 0);
    }
    for (int i = 0; i < TALKS; ++i) {
        talk *t = &g.talks[i];
        if (t->at == CALLING && now - t->called >= CALL_MS) {
            t->called = now;
            post(PRETEND_CALL, t->who, t->number, 0, NULL, 0);
        }
        if (t->at == ROUTE && now >= t->opens)
            opened(t);
        if ((t->at == ROUTE || t->at == OPEN) && now - t->alive >= ALIVE_MS) {
            t->alive = now;
            post(PRETEND_ALIVE, t->who, t->number, 0, NULL, 0);
        }
        if ((t->at == CALLING && now > t->since + SILENT_MS) || ((t->at == ROUTE || t->at == OPEN) && now > t->heard + SILENT_MS))
            end_talk(t, BROKEN, PROBLEM);
        if (t->at == OPEN && now > t->used + IDLE_MS)
            post(PRETEND_CLOSE, t->who, t->number, 0, NULL, 0), end_talk(t, FREE, 0);
        if ((t->at == ASKED && now > t->heard + ASKED_MS) || (t->at == BROKEN && now > t->since + SILENT_MS))
            end_talk(t, FREE, 0);
    }
}

#ifdef _WIN32
static DWORD WINAPI service(LPVOID arg)
{
    (void)arg;
    for (;;) {
        take_lock();
        work();
        drop_lock();
        Sleep(2);
    }
    return 0;
}

static int begin_service(unsigned short port)
{
    WSADATA data;
    u_long quick = 1;
    HANDLE thread;
    InitializeCriticalSection(&guard);
    if (WSAStartup(0x202, &data))
        return 0;
    g.s = socket(AF_INET, SOCK_DGRAM, 0);
    g.router.sin_port = htons(port);
    if (g.s == NO_SOCK || ioctlsocket(g.s, FIONBIO, &quick))
        return 0;
    g.ready = 1;
    thread = CreateThread(NULL, 0, service, NULL, 0, NULL);
    if (thread)
        CloseHandle(thread);
    return thread != NULL;
}
#else
static void *service(void *arg)
{
    const struct timespec nap = {0, 2000000};
    for (;;) {
        take_lock();
        work();
        drop_lock();
        nanosleep(&nap, NULL);
    }
    return arg;
}

static int begin_service(unsigned short port)
{
    pthread_t thread;
    g.s = socket(AF_INET, SOCK_DGRAM, 0);
    g.router.sin_port = htons(port);
    if (g.s == NO_SOCK || fcntl(g.s, F_SETFL, O_NONBLOCK))
        return 0;
    g.ready = 1;
    return !pthread_create(&thread, NULL, service, NULL) && !pthread_detach(thread);
}
#endif

int pretend_start(void)
{
    const char *who = getenv("PRETEND_STEAM"), *fault = getenv("PRETEND_FAULT"), *count = getenv("PRETEND_COUNT");
    unsigned port;
    unsigned long long id;
    int size = 1 << 20;
    if (g.ready)
        return 1;
    if (!who || sscanf(who, "%u:%llu", &port, &id) != 2 || !port || port > 65535 || id >> 32 != 0x01100001)
        return 0;
    snprintf(g.fault, sizeof g.fault, "%s", fault ? fault : "");
    g.handed = count ? (uint32_t *)(uintptr_t)strtoul(count, NULL, 0) : NULL;
    g.self = id;
    g.ice = -1;
    g.bytes = 1 << 20;
    g.messages = 1000;
    g.longest = 512 << 10;
    g.numbers = (uint32_t)now_ms() ^ (uint32_t)(id * 2654435761u);
    g.router.sin_family = AF_INET;
    g.router.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    if (!begin_service((unsigned short)port))
        return g.ready = 0;
    setsockopt(g.s, SOL_SOCKET, SO_RCVBUF, (const char *)&size, sizeof size);
    take_lock();
    if (!pretend_fault("away"))
        post(PRETEND_HERE, 0, 0, 0, NULL, 0);
    drop_lock();
    return 1;
}

uint64_t pretend_self(void) { return g.self; }

void pretend_end(void)
{
    take_lock();
    g.ended = 1;
    drop_lock();
}

static int status(int asked)
{
    uint64_t now = now_ms();
    if (!asked)
        return 1;
    if (now - g.asked < (uint64_t)pretend_fault("fails"))
        return NXS_NETWORK_FAILED;
    if (!g.pumped || !g.first_heard || now - g.first_heard < (uint64_t)pretend_fault("late"))
        return g.first_heard && !g.pumped ? 2 : 3;
    return now - g.here_heard > 5000 ? -10 : NXS_NETWORK_READY;
}

void pretend_access(void)
{
    if (!g.access)
        g.asked = now_ms();
    g.access = 1;
}

int pretend_network(nxs_network *out)
{
    int is;
    take_lock();
    is = bent(pretend_fault("cannot") ? NXS_NETWORK_CANNOT : status(g.access), 8);
    if (out) {
        memset(out, 0x55, sizeof *out);
        out->state = is;
        out->measuring = 0;
        out->config = is == NXS_NETWORK_READY ? is : 3;
        out->any = is == NXS_NETWORK_READY ? is : -10;
        snprintf(out->text, sizeof out->text, "for %llu at 203.0.113.9", (unsigned long long)g.self);
    }
    drop_lock();
    return is;
}

int pretend_login(void)
{
    g.login = 1;
    return pretend_logged(NULL);
}

int pretend_logged(nxs_login *out)
{
    int is;
    take_lock();
    is = bent(pretend_fault("offline") ? 2 : status(g.login), 8);
    if (out) {
        memset(out, 0x55, sizeof *out);
        out->state = is;
        snprintf(out->text, sizeof out->text, "for %llu at 203.0.113.9", (unsigned long long)g.self);
    }
    drop_lock();
    return is;
}

int pretend_name_known(nxs_identity *who)
{
    memset(who, 0, sizeof *who);
    if (now_ms() - g.asked < (uint64_t)pretend_fault("noname"))
        return 0;
    who->type = NXS_ID_STEAM;
    who->size = 8;
    who->u.steam = g.self;
    who->type = bent(who->type, 8);
    who->u.steam ^= (uint64_t)(uint32_t)bent(0, 8) << 32;
    return bent(1, 8);
}

void pretend_pump(void)
{
    if (pretend_fault("crash"))
        abort();
    while (pretend_fault("hang"))
        now_ms();
    g.pumped = 1;
}

static int32_t *setting(int value)
{
    return value == NXS_ICE ? &g.ice : value == NXS_RECEIVE_BYTES ? &g.bytes :
           value == NXS_RECEIVE_MESSAGES ? &g.messages : value == NXS_RECEIVE_LONGEST ? &g.longest : NULL;
}

const char *pretend_name(int value)
{
    if (value == NXS_ICE)
        return pretend_fault("name") ? "P2P_Something_Else" : "P2P_Transport_ICE_Enable";
    return value == NXS_RECEIVE_BYTES ? "RecvBufferSize" : value == NXS_RECEIVE_MESSAGES ? "RecvBufferMessages" :
           value == NXS_RECEIVE_LONGEST ? "RecvMaxMessageSize" : NULL;
}

int pretend_set(int value, int scope, int type, const void *arg)
{
    int32_t *at = setting(value);
    if (!at || scope != NXS_GLOBAL || type != NXS_INT32 || !arg) {
        pretend_wrong("a setting that does not exist, or a wrong scope or type");
        return 0;
    }
    if (value == NXS_ICE && pretend_fault("set"))
        return 0;
    if (value != NXS_ICE || !pretend_fault("read"))
        memcpy(at, arg, sizeof *at);
    return 1;
}

int pretend_get(int value, int scope, int *type, void *out, size_t *size)
{
    const int32_t *at = setting(value);
    if (!at)
        return -1;
    if (scope != NXS_GLOBAL)
        return -2;
    if (type)
        *type = NXS_INT32;
    if (!size || !out || *size < sizeof *at) {
        if (size)
            *size = sizeof *at;
        return -3;
    }
    memcpy(out, at, sizeof *at);
    *size = sizeof *at;
    return 1;
}

static int right_person(const nxs_identity *who)
{
    if (who && who->type == NXS_ID_STEAM && who->size == 8 && who->u.steam >> 32 == 0x01100001 && who->u.steam != g.self)
        return 1;
    wrong(who && who->u.steam == g.self ? "a message to himself" : "a wrong identity");
    return 0;
}

static int closed_door(void)
{
    if (!g.ready || !g.ice)
        return 0;
    wrong("ICE OPEN");
    return 1;
}

int pretend_send(const nxs_identity *to, const void *data, uint32_t size, int flags, int channel)
{
    talk *t;
    int is = SENT;
    take_lock();
    if (closed_door() || !right_person(to)) {
        is = INVALID;
    } else if (!data || !size || size > PRETEND_LONGEST || flags & ~(1 | 4 | 8 | 32) || (flags & 12) == 12) {
        wrong("a wrong size or wrong flags");
        is = INVALID;
    } else {
        t = find(to->u.steam);
        if (t && t->at == BROKEN && !(flags & 32)) {
            is = NO_CONNECTION;
        } else {
            if (!t || t->at == BROKEN)
                t = begin(to->u.steam, ++g.numbers ? g.numbers : ++g.numbers, CALLING);
            else if (t->at == ASKED) {
                post(PRETEND_ANSWER, t->who, t->number, 0, NULL, 0);
                finds(t);
            }
            if (!t)
                is = LIMIT;
            else if (t->at == OPEN) {
                t->used = now_ms();
                post(flags & 8 ? PRETEND_SURE : PRETEND_DATA, t->who, t->number, channel, data, (int)size);
            } else if (flags & 4 && !pretend_fault("keeps")) {
                is = IGNORED;
            } else if (t->nkept >= KEPT) {
                is = LIMIT;
            } else {
                note *n = calloc(1, sizeof *n), **at = &t->kept;
                if (n) {
                    n->len = (int)size;
                    n->out.box = channel;
                    memcpy(n->bytes, data, size);
                    while (*at)
                        at = &(*at)->next;
                    *at = n;
                    ++t->nkept;
                }
            }
        }
    }
    drop_lock();
    return is;
}

int pretend_take(int channel, nxs_message **out, int most)
{
    note **at;
    int n = 0;
    take_lock();
    if (!closed_door() && out && most > 0) {
        for (at = &g.first, g.last = NULL; *at;) {
            note *one = *at;
            if (one->out.box != channel || n == most) {
                g.last = one;
                at = &one->next;
                continue;
            }
            *at = one->next;
            out[n++] = &one->out;
            one->out.size = bent(one->out.size, 3);
            one->out.box = bent(one->out.box, 3);
            one->out.who.type = bent(one->out.who.type, 5);
            one->out.who.size = bent(one->out.who.size, 5);
            one->out.who.u.steam += (uint32_t)bent(0, 5);
            if (g.handed && !channel)
                ++g.handed[one->out.who.u.steam % 256];
            if (++g.held > HELD_MOST)
                wrong("messages that nobody gave back");
        }
    }
    drop_lock();
    return n;
}

int pretend_accept(const nxs_identity *who)
{
    talk *t;
    int is = 0;
    take_lock();
    if (!closed_door() && right_person(who) && (t = find(who->u.steam)) && t->at != BROKEN) {
        if (t->at == ASKED) {
            post(PRETEND_ANSWER, t->who, t->number, 0, NULL, 0);
            finds(t);
        }
        is = 1;
    }
    drop_lock();
    return is;
}

int pretend_close(const nxs_identity *who)
{
    talk *t;
    int is = 0;
    take_lock();
    if (right_person(who) && (t = find(who->u.steam))) {
        note **at = &g.first;
        if (t->at != BROKEN)
            post(PRETEND_CLOSE, t->who, t->number, 0, NULL, 0);
        g.last = NULL;
        while (*at) {
            note *one = *at;
            if (one->out.who.u.steam == t->who) {
                *at = one->next;
                free(one);
            } else {
                g.last = one;
                at = &one->next;
            }
        }
        end_talk(t, FREE, 0);
        is = 1;
    }
    drop_lock();
    return is;
}

int pretend_info(const nxs_identity *who, nxs_info *info, nxs_quick *quick)
{
    static const int states[] = {0, NXS_CONNECTING, NXS_CONNECTING, NXS_FINDING_ROUTE, NXS_CONNECTED, 0};
    const talk *t;
    int state = 0;
    take_lock();
    if (info)
        memset(info, 0, sizeof *info);
    if (quick)
        memset(quick, 0, sizeof *quick);
    if (right_person(who) && (t = find(who->u.steam))) {
        state = t->at == BROKEN ? t->why : states[t->at];
        if (info) {
            info->who = *who;
            info->state = state;
            info->flags = bent(t->at == ROUTE || t->at == OPEN ? RELAYED : 0, 4);
            if (t->at == BROKEN) {
                info->end = t->why == PROBLEM ? 5003 : 1000;
                snprintf(info->end_text, sizeof info->end_text, "%llu at 203.0.113.9 is gone", (unsigned long long)t->who);
            }
            snprintf(info->text, sizeof info->text, "P2P steamid:%llu", (unsigned long long)t->who);
            if (pretend_fault("seen") && t->at == OPEN) {
                info->address.ip[10] = info->address.ip[11] = 0xff;
                info->address.ip[12] = 192;
                info->address.ip[14] = 2;
                info->address.ip[15] = 7;
                info->address.port = 27015;
                info->flags = 0;
            }
        }
        if (quick) {
            quick->state = state;
            quick->ping = bent(t->at == OPEN ? 41 : -1, 2);
        }
    }
    state = bent(state, 4);
    drop_lock();
    return state;
}
