#ifndef _WIN32
#define _GNU_SOURCE
#endif
#include "nx_callback.h"

#include <stdlib.h>
#ifdef _WIN32
#define NOW() GetTickCount()
#define NAP() Sleep(5)
#else
#include <time.h>
#define NOW() now_ms()
#define NAP() usleep(5000)

static uint32_t now_ms(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint32_t)(t.tv_sec * 1000 + t.tv_nsec / 1000000);
}
#endif

static const uint8_t chance[16] = {0, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff};
static const char code[] = "K7QM2XRA", state[] = "00112233445566778899aabbccddeeff";
static nx_callback c;
static int failed;

#define CHECK(x) (void)((x) || (printf("FAIL %s:%d %s\n", __FILE__, __LINE__, #x), ++failed))

static nx_socket visitor(uint32_t ip)
{
    struct sockaddr_in at;
    nx_socket s = socket(AF_INET, SOCK_STREAM, 0);
    memset(&at, 0, sizeof at);
    at.sin_family = AF_INET;
    at.sin_port = htons((uint16_t)c.port);
    at.sin_addr.s_addr = htonl(ip);
    if (connect(s, (struct sockaddr *)&at, sizeof at))
        nx_callback_shut(&s);
    return s;
}

static int wait_for(uint32_t most, int until_idle)
{
    const uint32_t start = NOW();
    int came = 0;
    while (!came && NOW() - start < most) {
        came = nx_callback_step(&c, NOW());
        if (until_idle && NOW() - start > 100 && c.guest == NX_NO_SOCKET)
            break;
        NAP();
    }
    return came;
}

static int visit(const char *text, size_t len, char *answer, size_t cap)
{
    nx_socket s = visitor(INADDR_LOOPBACK);
    size_t n = 0;
    long got;
    int came = 0;
    CHECK(s != NX_NO_SOCKET);
    CHECK(send(s, text, len, MSG_NOSIGNAL) == (int)len);
    for (int i = 0; i < 40 && !came; ++i) {
        came = nx_callback_step(&c, NOW());
        NAP();
    }
    while (n + 1 < cap && (got = (long)recv(s, answer + n, cap - 1 - n, 0)) > 0)
        n += (size_t)got;
    answer[n] = 0;
    nx_callback_shut(&s);
    wait_for(3000, 1);
    return came;
}

static void ask(const char *line, const char *host, const char *more, int right)
{
    char text[4096], answer[512], want[256], page[NX_SIGN_TEXT];
    const int n = snprintf(text, sizeof text, "%s\r\n%s%s\r\n", line, host, more);
    const int came = visit(text, (size_t)n, answer, sizeof answer);
    nx_callback_page(page, sizeof page, "/account/link/done");
    snprintf(want, sizeof want, "HTTP/1.1 303 See Other\r\nLocation: %s\r\n", page);
    if (came != right || strncmp(answer, right ? want : "HTTP/1.1 404 Not Found\r\n", right ? strlen(want) : 24)) {
        printf("FAIL %.90s, %.40s: %d, %.60s\n", line, host, came, answer);
        ++failed;
    }
    CHECK(!right || !strcmp(c.code, code));
}

int main(void)
{
    char good[128], host[64], line[256], address[NX_SIGN_TEXT], want[NX_SIGN_TEXT], big[2400], answer[512];
#ifdef _WIN32
    WSADATA w;
    CHECK(!WSAStartup(MAKEWORD(2, 2), &w));
#endif
    CHECK(nx_callback_open(&c, chance, NOW()) && c.port >= 1024 && !strcmp(c.state, state));
    nx_callback_address(&c, address);
    snprintf(want, sizeof want, "http://127.0.0.1:1/account/link?port=%u&state=%s", c.port, state);
    CHECK(!strcmp(address, want));
    snprintf(good, sizeof good, "GET /link?code=%s&state=%s HTTP/1.1", code, state);
    snprintf(host, sizeof host, "Host: 127.0.0.1:%u\r\n", c.port);

    static const char *const lines[] = {
        "GET / HTTP/1.1",
        "GET /favicon.ico HTTP/1.1",
        "POST /link?code=K7QM2XRA&state=00112233445566778899aabbccddeeff HTTP/1.1",
        "GET /link?code=K7QM2XRA&state=00112233445566778899aabbccddeefe HTTP/1.1",
        "GET /link?code=K7QM2XRA&state=10112233445566778899aabbccddeeff HTTP/1.1",
        "GET /link?code=K7QM2XRA&state=00112233445566778899AABBCCDDEEFF HTTP/1.1",
        "GET /link?code=K7QM2XRA&state= HTTP/1.1",
        "GET /link?code=K7QM2XRA HTTP/1.1",
        "GET /link?code=K7QM2XRU&state=00112233445566778899aabbccddeeff HTTP/1.1",
        "GET /link?code=K7QM2XR&state=00112233445566778899aabbccddeeff HTTP/1.1",
        "GET /link?code=K7QM2XRAA&state=00112233445566778899aabbccddeeff HTTP/1.1",
        "GET /link?state=00112233445566778899aabbccddeeff&code=K7QM2XRA HTTP/1.1",
        "GET /link?code=K7QM2XRA&state=00112233445566778899aabbccddeeff&x=1 HTTP/1.1",
        "GET /link/?code=K7QM2XRA&state=00112233445566778899aabbccddeeff HTTP/1.1",
        "GET http://127.0.0.1/link?code=K7QM2XRA&state=00112233445566778899aabbccddeeff HTTP/1.1",
        "GET /link?code=K7QM2XRA&state=00112233445566778899aabbccddeeff HTTP/2.0",
        "GET /link?code=K7QM2XRA&state=00112233445566778899aabbccddeeff",
        "",
    };
    for (size_t i = 0; i < sizeof lines / sizeof *lines; ++i)
        ask(lines[i], host, "", 0);
    static const char *const hosts[] = {"", "Host: 127.0.0.1\r\n", "Host: localhost:%u\r\n", "Host: evil.example\r\n", "Host: 127.0.0.1:%u.evil.example\r\n",
                                        "Host: 127.0.0.1:%u\r\nhost: evil.example\r\n", "Host: 127.0.0.1:%u\r\nHost: 127.0.0.1:%u\r\n", "X-Host: 127.0.0.1:%u\r\n"};
    for (size_t i = 0; i < sizeof hosts / sizeof *hosts; ++i) {
        char *at = line, number[8];
        snprintf(number, sizeof number, "%u", c.port);
        for (const char *h = hosts[i]; *h; ++h)
            if (*h == '%') {
                at += snprintf(at, 8, "%s", number);
                ++h;
            } else {
                *at++ = *h;
            }
        *at = 0;
        ask(good, line, "", 0);
    }

    memset(big, 'a', sizeof big);
    memcpy(big, "GET /", 5);
    CHECK(!visit(big, sizeof big, answer, sizeof answer));
    snprintf(big, sizeof big, "%s\r\n%sCookie: ", good, host);
    big[strlen(big)] = 'a';
    memcpy(big + sizeof big - 4, "\r\n\r\n", 4);
    CHECK(!visit(big, sizeof big, answer, sizeof answer));
    memcpy(big, "GET \0", 5);
    CHECK(!visit(big, 100, answer, sizeof answer) && !strncmp(answer, "HTTP/1.1 404", 12));

    CHECK(visitor(0x7f000002) == NX_NO_SOCKET);

    nx_socket silent = visitor(INADDR_LOOPBACK), next = visitor(INADDR_LOOPBACK);
    snprintf(line, sizeof line, "%s\r\n%s\r\n", good, host);
    CHECK(send(next, line, strlen(line), MSG_NOSIGNAL) == (int)strlen(line));
    const uint32_t start = NOW();
    CHECK(wait_for(5000, 0) && NOW() - start >= 1900 && NOW() - start < 3500 && !strcmp(c.code, code));
    nx_callback_shut(&silent);
    nx_callback_shut(&next);

    ask(good, host, "Accept: */*\r\nAccept-Language: en\r\n", 1);
    snprintf(line, sizeof line, "GET /link?code=%s&state=%s HTTP/1.0", code, state);
    ask(line, "Connection: close\r\n", host, 1);
    CHECK(c.guest == NX_NO_SOCKET);
    nx_callback_close(&c);
    CHECK(visitor(INADDR_LOOPBACK) == NX_NO_SOCKET);
    printf("%s\n", failed ? "FAILED" : "the listener for the sign-in takes the one right request");
    return failed != 0;
}
