#include "nx_fetch.h"
#include "nx_get_keys.h"
#include "nx_http.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

enum { SENDING, ANSWER, READING, OVER };
enum { CHUNK = 65536, LIST_MS = 20000, ARCHIVE_MS = 900000, PACE_MS = 20000, PACE_BYTES = 20480 };

void nx_log(const char *fmt, ...) __attribute__((format(printf, 1, 2)));

static struct {
    nx_foehn_start_fn start;
    nx_foehn_read_fn read;
    nx_foehn_stop_fn stop;
} foehn;

typedef struct transfer {
    nx_transfer http;
    DWORD have, length;
    uint32_t limit, total, given, paced;
    uint64_t end, pace;
    int stage, result;
    uint8_t bytes[CHUNK];
} transfer;

static transfer *live;
static int ticket;

static int load(void)
{
    static int state;
    HMODULE m;
    if (state)
        return state;
    m = GetModuleHandleW(L"kernel32.dll");
    foehn.start = (nx_foehn_start_fn)(void (*)(void))GetProcAddress(m, "FoehnFetchStart");
    foehn.read = (nx_foehn_read_fn)(void (*)(void))GetProcAddress(m, "FoehnFetchRead");
    foehn.stop = (nx_foehn_stop_fn)(void (*)(void))GetProcAddress(m, "FoehnFetchStop");
    if (foehn.start && foehn.read && foehn.stop)
        return state = 1;
    foehn.start = NULL;
    return state = nx_http_load();
}

static int over(transfer *t, int result)
{
    t->stage = OVER;
    return t->result = result;
}

static int failed(transfer *t, DWORD error)
{
    nx_log("get mods: WinHTTP says %lu%s", (unsigned long)error, t->http.unsafe ? ", the certificate is wrong" : "");
    if (error == NX_HTTP_TOO_OLD)
        return over(t, NX_FETCH_TOO_OLD);
    if (nx_http_is_unsafe(&t->http, error))
        return over(t, NX_FETCH_UNSAFE);
    return over(t, (error == ERROR_WINHTTP_TIMEOUT || error == WSAETIMEDOUT) && t->stage != SENDING
                       ? NX_FETCH_SLOW
                       : NX_FETCH_OFFLINE);
}

int nx_fetch_start(uint32_t kind, const uint8_t sha256[32], uint32_t limit)
{
    wchar_t path[80] = L"/api/v1/index";
    transfer *t;
    if (!load())
        return NX_FETCH_BROKEN;
    if (foehn.start)
        return foehn.start(kind, sha256, limit);
    if (live)
        return NX_FETCH_BUSY;
    if (kind == NX_FETCH_OPEN)
        wcscpy(path, L"/api/v1/open");
    if (kind == NX_FETCH_ARCHIVE) {
        wcscpy(path, L"/files/");
        for (int i = 0; i < 64; ++i)
            path[7 + i] = L"0123456789abcdef"[sha256[i / 2] >> (i % 2 ? 0 : 4) & 15];
        wcscpy(path + 71, L".zip");
    }
    t = calloc(1, sizeof *t);
    if (!t)
        return NX_FETCH_BROKEN;
    t->limit = limit;
    t->pace = GetTickCount64() + PACE_MS;
    t->end = GetTickCount64() + (kind == NX_FETCH_ARCHIVE ? ARCHIVE_MS : LIST_MS);
    if (!nx_http_begin(&t->http, NX_WIDE(NX_GET_HOST), NX_GET_PORT, NX_GET_SECURE, L"GET", path, LIST_MS)) {
        int old = t->http.error == NX_HTTP_TOO_OLD;
        nx_http_discard(&t->http);
        return old ? NX_FETCH_TOO_OLD : NX_FETCH_BROKEN;
    }
    live = t;
    if (!nx_http.WinHttpSendRequest(t->http.request, WINHTTP_NO_ADDITIONAL_HEADERS, 0, NULL, 0, 0, (DWORD_PTR)t))
        failed(t, GetLastError());
    return ++ticket;
}

static int advance(transfer *t)
{
    DWORD status = 0;
    if (t->http.error)
        return failed(t, t->http.error);
    if (t->stage == SENDING) {
        t->stage = ANSWER;
        return nx_http.WinHttpReceiveResponse(t->http.request, NULL) ? NX_FETCH_WAIT : failed(t, GetLastError());
    }
    if (t->stage == ANSWER) {
        if (!nx_http_number(&t->http, WINHTTP_QUERY_STATUS_CODE, &status) || status != 200)
            return over(t, NX_FETCH_STATUS);
        if (!nx_http_number(&t->http, WINHTTP_QUERY_CONTENT_LENGTH, &t->length))
            t->length = 0;
        if (t->length > t->limit)
            return over(t, NX_FETCH_TOO_BIG);
        t->stage = READING;
    } else {
        if (!t->http.came)
            return over(t, t->total < t->length ? NX_FETCH_OFFLINE : NX_FETCH_END);
        if (t->http.came > t->limit - t->total)
            return over(t, NX_FETCH_TOO_BIG);
        t->total += t->http.came;
        t->have = t->http.came;
        t->given = 0;
        return NX_FETCH_WAIT;
    }
    return nx_http.WinHttpReadData(t->http.request, t->bytes, CHUNK, NULL) ? NX_FETCH_WAIT : failed(t, GetLastError());
}

int nx_fetch_read(int which, void *buf, uint32_t cap, uint32_t wait_ms)
{
    transfer *t = live;
    uint64_t now;
    if (foehn.start)
        return foehn.read(which, buf, cap, wait_ms);
    if (!t || which != ticket || !cap)
        return NX_FETCH_BROKEN;
    if (t->stage == OVER)
        return t->result;
    if (!t->have) {
        if (WaitForSingleObject(t->http.ready, wait_ms) == WAIT_OBJECT_0) {
            int r = advance(t);
            if (r != NX_FETCH_WAIT)
                return r;
        }
        now = GetTickCount64();
        if (now >= t->pace) {
            if (t->total - t->paced < PACE_BYTES)
                return over(t, NX_FETCH_SLOW);
            t->paced = t->total;
            t->pace = now + PACE_MS;
        }
        if (now >= t->end)
            return over(t, NX_FETCH_SLOW);
        if (!t->have)
            return NX_FETCH_WAIT;
    }
    if (cap > t->have - t->given)
        cap = t->have - t->given;
    memcpy(buf, t->bytes + t->given, cap);
    t->given += cap;
    if (t->given == t->have) {
        t->have = 0;
        if (!nx_http.WinHttpReadData(t->http.request, t->bytes, CHUNK, NULL))
            failed(t, GetLastError());
    }
    return (int)cap;
}

void nx_fetch_stop(int which)
{
    if (foehn.start) {
        foehn.stop(which);
        return;
    }
    if (live && which == ticket) {
        nx_http_discard(&live->http);
        live = NULL;
    }
}

int nx_fetch_foehn(uint16_t out[4])
{
    nx_foehn_build_fn build = (nx_foehn_build_fn)(void (*)(void))GetProcAddress(
        GetModuleHandleW(L"kernel32.dll"), "FoehnBuild");
    return build && build(out);
}
