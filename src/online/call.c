#include "nx_call.h"
#include "../get/nx_http.h"
#include "nx_online_keys.h"

#include <stdlib.h>
#include <string.h>
#include <ws2tcpip.h>

enum { SENDING, ANSWER, READING, SPARE_MS = 3000 };

void nx_log(const char *fmt, ...) __attribute__((format(printf, 1, 2)));

static const struct {
    const wchar_t *path;
    uint32_t body, answer, seconds;
} table[NX_CALL_KINDS] = {
    {NULL, 0, 0, 0},
#define ROW(name, path, body, answer, seconds) {NX_WIDE(path), body, answer, seconds},
    NX_CALLS(ROW)
#undef ROW
    {NULL, 0, 4 * NX_CALL_NAMES, 10},
    {NULL, 0, 4 * NX_CALL_NAMES, 10},
};

static struct {
    int(__stdcall *start)(uint32_t lane, uint32_t kind, const uint8_t *body, uint32_t len);
    int(__stdcall *look)(uint32_t lane, uint8_t *answer, uint32_t *len);
    void(__stdcall *stop)(uint32_t lane);
} foehn;

typedef struct call {
    nx_transfer http;
    nx_call_kind kind;
    DWORD status;
    uint32_t have;
    uint64_t end;
    int stage;
    uint8_t body[NX_CALL_BODY_MAX], bytes[NX_CALL_ANSWER_MAX + 1];
} call;

typedef struct names {
    const char *name;
    LONG left, done;
    uint32_t len;
    uint8_t ip[4 * NX_CALL_NAMES];
} names;

static struct {
    call *call;
    names *names;
    uint64_t end;
} lanes[NX_LANES];

static int load(void)
{
    static int state;
    HMODULE m;
    if (state)
        return state;
    m = GetModuleHandleW(L"kernel32.dll");
    foehn.start = (__typeof__(foehn.start))(void (*)(void))GetProcAddress(m, "FoehnCallStart");
    foehn.look = (__typeof__(foehn.look))(void (*)(void))GetProcAddress(m, "FoehnCallLook");
    foehn.stop = (__typeof__(foehn.stop))(void (*)(void))GetProcAddress(m, "FoehnCallStop");
    if (foehn.start && foehn.look && foehn.stop)
        return state = 1;
    foehn.start = NULL;
    return state = nx_http_load();
}

static void drop_names(names *n)
{
    if (InterlockedExchange(&n->left, 1))
        free(n);
}

static __attribute__((force_align_arg_pointer)) DWORD WINAPI find_names(LPVOID arg)
{
    names *n = arg;
    WSADATA w;
    HMODULE m = GetModuleHandleW(L"ws2_32.dll");
    __typeof__(&getaddrinfo) get = (__typeof__(&getaddrinfo))(void (*)(void))GetProcAddress(m, "getaddrinfo");
    __typeof__(&freeaddrinfo) give = (__typeof__(&freeaddrinfo))(void (*)(void))GetProcAddress(m, "freeaddrinfo");
    struct addrinfo want = {.ai_family = AF_INET, .ai_socktype = SOCK_DGRAM}, *all = NULL, *a;
    if (get && give && !WSAStartup(MAKEWORD(2, 2), &w)) {
        if (!get(n->name, NULL, &want, &all))
            for (a = all; a && n->len < sizeof n->ip; a = a->ai_next, n->len += 4)
                memcpy(n->ip + n->len, &((struct sockaddr_in *)(void *)a->ai_addr)->sin_addr, 4);
        if (all)
            give(all);
        WSACleanup();
    }
    InterlockedExchange(&n->done, 1);
    drop_names(n);
    return 0;
}

static int start_names(nx_call_lane lane, const char *name)
{
    names *n = calloc(1, sizeof *n);
    HANDLE thread = NULL;
    if (n) {
        n->name = name;
        thread = CreateThread(NULL, 0, find_names, n, 0, NULL);
    }
    if (!thread) {
        free(n);
        return 0;
    }
    CloseHandle(thread);
    lanes[lane].names = n;
    return 1;
}

int nx_call_start(nx_call_lane lane, nx_call_kind kind, const void *body, size_t len)
{
    call *c;
    if (kind <= NX_CALL_NONE || kind >= NX_CALL_KINDS || len != table[kind].body || !load())
        return 0;
    if (foehn.start)
        return foehn.start(lane, kind, body, (uint32_t)len) ? 1 : NX_CALL_NO_FIT;
    if (lanes[lane].call || lanes[lane].names)
        return 0;
    lanes[lane].end = GetTickCount64() + table[kind].seconds * 1000 + SPARE_MS;
    if (kind == NX_CALL_STUN_NAME || kind == NX_CALL_TURN_NAME)
        return start_names(lane, kind == NX_CALL_TURN_NAME ? NX_ONLINE_TURN : NX_ONLINE_STUN);
    c = calloc(1, sizeof *c);
    if (!c)
        return 0;
    c->http.size = sizeof *c;
    c->kind = kind;
    memcpy(c->body, body, len);
    if (!nx_http_begin(&c->http, NX_WIDE(NX_ONLINE_HOST), NX_ONLINE_PORT, NX_ONLINE_SECURE, L"POST", table[kind].path,
                       (int)table[kind].seconds * 1000) &&
        c->http.error != NX_HTTP_TOO_OLD) {
        nx_http_discard(&c->http);
        return 0;
    }
    lanes[lane].call = c;
    if (!c->http.error &&
        !nx_http.WinHttpSendRequest(c->http.request, L"Content-Type: application/octet-stream", (DWORD)-1, c->body,
                                    (DWORD)len, (DWORD)len, (DWORD_PTR)c))
        c->http.error = GetLastError();
    return 1;
}

static int advance(call *c)
{
    const uint32_t most = table[c->kind].answer;
    DWORD length;
    int going = 1;
    if (c->http.error) {
        nx_log("online: WinHTTP says %lu%s", (unsigned long)c->http.error, c->http.unsafe ? ", the certificate is wrong" : "");
        return c->http.error == NX_HTTP_TOO_OLD ? NX_CALL_TOO_OLD : NX_CALL_NO_WAY;
    }
    if (c->stage == SENDING) {
        going = nx_http.WinHttpReceiveResponse(c->http.request, NULL);
    } else {
        if (c->stage == ANSWER) {
            if (!nx_http_number(&c->http, WINHTTP_QUERY_STATUS_CODE, &c->status))
                return NX_CALL_BAD;
            if (c->status != 200)
                return (int)c->status;
            if (nx_http_number(&c->http, WINHTTP_QUERY_CONTENT_LENGTH, &length) && length > most)
                return NX_CALL_BAD;
        } else if (!c->http.came) {
            return (int)c->status;
        } else if ((c->have += c->http.came) > most) {
            return NX_CALL_BAD;
        }
        going = nx_http.WinHttpReadData(c->http.request, c->bytes + c->have, most + 1 - c->have, NULL);
    }
    if (c->stage != READING)
        c->stage++;
    if (!going)
        c->http.error = GetLastError();
    return going ? NX_CALL_RUNNING : advance(c);
}

int nx_call_look(nx_call_lane lane, uint8_t answer[NX_CALL_ANSWER_MAX], size_t *len)
{
    call *c = lanes[lane].call;
    names *n = lanes[lane].names;
    int result = NX_CALL_RUNNING;
    uint32_t size = 0;
    *len = 0;
    if (foehn.start) {
        result = foehn.look(lane, answer, &size);
        *len = size;
        return result;
    }
    if (!c && !n)
        return NX_CALL_BAD;
    if (n && InterlockedCompareExchange(&n->done, 0, 0)) {
        *len = n->len;
        memcpy(answer, n->ip, n->len);
        result = n->len ? 200 : NX_CALL_NO_WAY;
    }
    if (c && c->http.error)
        result = advance(c);
    while (c && !result && WaitForSingleObject(c->http.ready, 0) == WAIT_OBJECT_0)
        result = advance(c);
    if (c && result == 200) {
        *len = c->have;
        memcpy(answer, c->bytes, c->have);
    }
    if (!result && GetTickCount64() >= lanes[lane].end)
        result = NX_CALL_NO_WAY;
    if (result)
        nx_call_stop(lane);
    return result;
}

void nx_call_stop(nx_call_lane lane)
{
    if (foehn.start) {
        foehn.stop(lane);
        return;
    }
    if (lanes[lane].call)
        nx_http_discard(&lanes[lane].call->http);
    if (lanes[lane].names)
        drop_names(lanes[lane].names);
    lanes[lane].call = NULL;
    lanes[lane].names = NULL;
}
