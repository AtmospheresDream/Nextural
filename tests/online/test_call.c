#include "nx_call.h"
#include "../../src/get/nx_http.h"
#include "../../foehn/tests/server.h"

#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <winsock2.h>
#include <windows.h>

int call_port;
static int failed;
static uint8_t body[NX_CALL_BODY_MAX], answer[NX_CALL_ANSWER_MAX];
static size_t got;

#define CHECK(x) (void)((x) || (printf("FAIL %s:%d %s (got %u)\n", __FILE__, __LINE__, #x, (unsigned)got), ++failed))

void nx_log(const char *fmt, ...) __attribute__((format(printf, 1, 2)));
void nx_log(const char *fmt, ...)
{
    va_list ap;
    va_start(ap, fmt);
    vprintf(fmt, ap);
    va_end(ap);
    putchar('\n');
}

static void ask(const char *path, char *out, int room)
{
    struct sockaddr_in at = {.sin_family = AF_INET, .sin_port = htons((unsigned short)call_port)};
    SOCKET s = socket(AF_INET, SOCK_STREAM, 0);
    char text[128];
    int n = 0, r;
    at.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    CHECK(!connect(s, (struct sockaddr *)&at, sizeof at));
    send(s, text, snprintf(text, sizeof text, "GET %s HTTP/1.1\r\n\r\n", path), 0);
    while (n < room - 1 && (r = recv(s, out + n, room - 1 - n, 0)) > 0)
        n += r;
    out[n] = 0;
    closesocket(s);
}

static void mode(int m)
{
    char path[32], out[512];
    snprintf(path, sizeof path, "/mode/%d", m);
    ask(path, out, sizeof out);
}

static int end(nx_call_lane lane, DWORD most)
{
    int r;
    DWORD start = GetTickCount();
    while (!(r = nx_call_look(lane, answer, &got)) && GetTickCount() - start < most)
        Sleep(5);
    for (size_t i = 0; r == 200 && i < got; ++i)
        if (answer[i] != pattern((uint32_t)i))
            return -99;
    return r;
}

static int call(nx_call_lane lane, nx_call_kind kind, size_t size)
{
    CHECK(nx_call_start(lane, kind, body, size) == 1 && !nx_call_start(lane, kind, body, size));
    return end(lane, 15000);
}

static void good(nx_call_kind kind, const char *path, size_t size, size_t answer_size)
{
    char all[8192], want[512], *seen;
    int n;
    CHECK(call((nx_call_lane)(kind % NX_LANES), kind, size) == (answer_size ? 200 : 204) && got == answer_size);
    ask("/last", all, sizeof all);
    seen = strstr(all, "\r\n\r\n");
    CHECK(seen);
    if (!seen)
        return;
    seen += 4;
    n = snprintf(want, sizeof want, "\r\n\r\n");
    for (size_t i = 0; i < size; ++i)
        n += snprintf(want + n, sizeof want - (size_t)n, "%02x", body[i]);
    CHECK(strstr(seen, want) && strstr(seen, "Content-Type: application/octet-stream\r\n") && !strstr(seen, "Cookie:"));
    snprintf(want, sizeof want, "POST %s HTTP/1.1\r\n", path);
    CHECK(strstr(seen, want));
}

static int too_old(void)
{
    CHECK(nx_http_is_too_old());
    CHECK(call(NX_LANE_SHORT, NX_CALL_KNOCK, 80) == NX_CALL_TOO_OLD && !got);
    CHECK(call(NX_LANE_ACCOUNT, NX_CALL_WHO, 32) == NX_CALL_TOO_OLD && !got);
    CHECK(nx_call_start(NX_LANE_SHORT, NX_CALL_STUN_NAME, NULL, 0) == 1 && end(NX_LANE_SHORT, 15000) != 0 && got == 4);
    printf("a Windows without TLS 1.2: %d failed\n", failed);
    return failed ? 1 : 0;
}

int main(int argc, char **argv)
{
    static const struct {
        int mode, want;
    } answers[] = {{MISSING_FILE, 404},     {MOVED, 302},          {MOVED_AWAY, 301},           {BROKEN_SERVER, 500},     {TOO_MANY, 429},
                   {NOTHING, 204},          {ONE_MORE, NX_CALL_BAD}, {ENDLESS, NX_CALL_BAD},    {HANGS_UP, NX_CALL_NO_WAY},
                   {GARBAGE, NX_CALL_NO_WAY}, {CHUNKS, 200},       {NO_LENGTH, 200}};
    WSADATA w;
    DWORD start;
    int r;
    if (argc < 2 || WSAStartup(MAKEWORD(2, 2), &w))
        return 2;
    call_port = atoi(argv[1]);
    for (int i = 0; i < NX_CALL_BODY_MAX; ++i)
        body[i] = (uint8_t)(i * 37 + 200);
    if (argc > 2)
        return too_old();
    CHECK(!nx_http_is_too_old());
#define GOOD(name, path, size, answer_size, seconds) good(NX_CALL_##name, path, size, answer_size);
    NX_CALLS(GOOD)
    CHECK(nx_call_start(NX_LANE_SHORT, NX_CALL_STUN_NAME, NULL, 0) == 1);
    while (!(r = nx_call_look(NX_LANE_SHORT, answer, &got)))
        Sleep(5);
    CHECK(r == 200 && got == 4 && !memcmp(answer, "\x7f\0\0\1", 4));
    for (size_t i = 0; i < sizeof answers / sizeof *answers; ++i) {
        mode(answers[i].mode);
        r = call(NX_LANE_SHORT, NX_CALL_KNOCK, 80);
        if (r != answers[i].want || got != (r == 200 ? 65u : 0u)) {
            printf("FAIL server mode %d: %d with %u bytes, not %d\n", answers[i].mode, r, (unsigned)got, answers[i].want);
            ++failed;
        }
    }
    mode(SILENT);
    CHECK(nx_call_start(NX_LANE_WAIT, NX_CALL_WAIT, body, 68) == 1);
    Sleep(300);
    mode(WHOLE);
    CHECK(call(NX_LANE_SHORT, NX_CALL_KNOCK, 80) == 200 && call(NX_LANE_ACCOUNT, NX_CALL_WHO, 32) == 200);
    CHECK(nx_call_look(NX_LANE_WAIT, answer, &got) == NX_CALL_RUNNING);
    start = GetTickCount();
    nx_call_stop(NX_LANE_WAIT);
    nx_call_stop(NX_LANE_WAIT);
    CHECK(GetTickCount() - start < 50 && call(NX_LANE_WAIT, NX_CALL_WAIT, 68) == 200 && got == 1216);
    CHECK(!nx_call_start(NX_LANE_SHORT, NX_CALL_OPEN, body, 99) && !nx_call_start(NX_LANE_SHORT, NX_CALL_NONE, body, 0) &&
          !nx_call_start(NX_LANE_SHORT, NX_CALL_KINDS, body, 0));
    mode(LATE);
    start = GetTickCount();
    CHECK(nx_call_start(NX_LANE_WAIT, NX_CALL_WAIT, body, 68) == 1 && end(NX_LANE_WAIT, 60000) == 204);
    CHECK(GetTickCount() - start >= 50000);
    call_port = 1;
    CHECK(call(NX_LANE_SHORT, NX_CALL_KNOCK, 80) == NX_CALL_NO_WAY);
    printf("the calls of online play: %d failed\n", failed);
    return failed ? 1 : 0;
}
