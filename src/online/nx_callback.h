#ifndef NX_CALLBACK_H
#define NX_CALLBACK_H

#include "nx_online_keys.h"
#include "nx_proof.h"
#include "nx_signin.h"

#include <stdio.h>
#include <string.h>
#include <strings.h>
#ifdef _WIN32
#include <winsock2.h>
#include <windows.h>
#include <ws2tcpip.h>
typedef SOCKET nx_socket;
#define NX_NO_SOCKET INVALID_SOCKET
#define MSG_NOSIGNAL 0
#define SHUT_WR SD_SEND
#else
#include <arpa/inet.h>
#include <errno.h>
#include <sys/socket.h>
#include <unistd.h>
typedef int nx_socket;
#define NX_NO_SOCKET (-1)
#endif

enum { NX_CALLBACK_REQUEST = 2048, NX_CALLBACK_LINE = 71, NX_CALLBACK_STATE = 32, NX_CALLBACK_TALK_MS = 2000, NX_CALLBACK_MS = 600000 };

typedef struct nx_callback {
    nx_socket door, guest;
    unsigned port;
    uint32_t opened, since;
    size_t len;
    int answered;
    char state[NX_CALLBACK_STATE + 1], code[NX_LINK_CODE_LEN + 1], request[NX_CALLBACK_REQUEST + 1];
} nx_callback;

static void nx_callback_page(char *out, size_t cap, const char *path)
{
    char port[8] = "";
    if (NX_ONLINE_PORT != (NX_ONLINE_SECURE ? 443 : 80))
        snprintf(port, sizeof port, ":%u", (unsigned)NX_ONLINE_PORT & 0xffff);
    snprintf(out, cap, "%s://%s%s%s", NX_ONLINE_SECURE ? "https" : "http", NX_ONLINE_HOST, port, path);
}

static void nx_callback_address(const nx_callback *c, char out[NX_SIGN_TEXT])
{
    char path[80];
    snprintf(path, sizeof path, "/account/link?port=%u&state=%s", c->port, c->state);
    nx_callback_page(out, NX_SIGN_TEXT, path);
}

static void nx_callback_shut(nx_socket *s)
{
    if (*s != NX_NO_SOCKET)
#ifdef _WIN32
        closesocket(*s);
#else
        close(*s);
#endif
    *s = NX_NO_SOCKET;
}

static void nx_callback_close(nx_callback *c)
{
    nx_callback_shut(&c->guest);
    nx_callback_shut(&c->door);
}

static int nx_callback_open(nx_callback *c, const uint8_t chance[NX_CALLBACK_STATE / 2], uint32_t now)
{
    struct sockaddr_in at;
    socklen_t size = sizeof at;
    memset(c, 0, sizeof *c);
    memset(&at, 0, sizeof at);
    c->guest = NX_NO_SOCKET;
    c->opened = now;
    for (int i = 0; i < NX_CALLBACK_STATE / 2; ++i)
        snprintf(c->state + 2 * i, 3, "%02x", chance[i]);
    at.sin_family = AF_INET;
    at.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
#ifdef _WIN32
    u_long on = 1;
    c->door = socket(AF_INET, SOCK_STREAM, 0);
    int ready = c->door != NX_NO_SOCKET && !ioctlsocket(c->door, FIONBIO, &on) && SetHandleInformation((HANDLE)c->door, HANDLE_FLAG_INHERIT, 0);
#else
    c->door = socket(AF_INET, SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
    int ready = c->door != NX_NO_SOCKET;
#endif
    ready = ready && !bind(c->door, (struct sockaddr *)&at, sizeof at) && !listen(c->door, 8) &&
            !getsockname(c->door, (struct sockaddr *)&at, &size);
    c->port = ntohs(at.sin_port);
    if (ready && c->port >= 1024)
        return 1;
    nx_callback_close(c);
    return 0;
}

static int nx_callback_read(const nx_callback *c, char code[NX_LINK_CODE_LEN + 1])
{
    static const char alphabet[] = "0123456789ABCDEFGHJKMNPQRSTVWXYZ", start[] = "GET /link?code=", then[] = "&state=", last[] = " HTTP/1.";
    enum { CODE = sizeof start - 1, THEN = CODE + NX_LINK_CODE_LEN, STATE = THEN + sizeof then - 1, LAST = STATE + NX_CALLBACK_STATE };
    const char *r = c->request, *end = strstr(r, "\r\n\r\n"), *line;
    char host[40];
    unsigned differ = 0;
    int hosts = 0;
    if (strlen(r) != c->len)
        return -1;
    if (!end)
        return c->len < NX_CALLBACK_REQUEST ? 0 : -1;
    const size_t size = (size_t)snprintf(host, sizeof host, "\r\nHost: 127.0.0.1:%u\r\n", c->port);
    for (line = strstr(r, "\r\n"); line < end; line = strstr(line + 2, "\r\n"))
        hosts += !strncmp(line, host, size) ? 1 : !strncasecmp(line, "\r\nHost:", 7) ? 2 : 0;
    if (hosts != 1 || strcspn(r, "\r") != NX_CALLBACK_LINE || strncmp(r, start, CODE) || strspn(r + CODE, alphabet) != NX_LINK_CODE_LEN ||
        strncmp(r + THEN, then, sizeof then - 1) || strncmp(r + LAST, last, sizeof last - 1) || !strchr("01", r[NX_CALLBACK_LINE - 1]))
        return -1;
    for (int i = 0; i < NX_CALLBACK_STATE; ++i)
        differ |= (unsigned)(r[STATE + i] ^ c->state[i]);
    if (differ)
        return -1;
    memcpy(code, r + CODE, NX_LINK_CODE_LEN);
    code[NX_LINK_CODE_LEN] = 0;
    return 1;
}

static void nx_callback_answer(nx_callback *c, int right)
{
    char page[NX_SIGN_TEXT], text[320];
    nx_callback_page(page, sizeof page, "/account/link/done");
    const int size = snprintf(text, sizeof text, "HTTP/1.1 %s%s\r\nCache-Control: no-store\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                              right ? "303 See Other\r\nLocation: " : "404 Not Found", right ? page : "");
    (void)!send(c->guest, text, (size_t)size, MSG_NOSIGNAL);
    shutdown(c->guest, SHUT_WR);
    c->answered = 1;
}

static int nx_callback_step(nx_callback *c, uint32_t now)
{
    int right = 0, wait, late;
    if (c->guest == NX_NO_SOCKET) {
#ifdef _WIN32
        u_long on = 1;
        c->guest = accept(c->door, NULL, NULL);
        if (c->guest != NX_NO_SOCKET && ioctlsocket(c->guest, FIONBIO, &on))
            nx_callback_shut(&c->guest);
#else
        c->guest = accept4(c->door, NULL, NULL, SOCK_NONBLOCK | SOCK_CLOEXEC);
#endif
        if (c->guest == NX_NO_SOCKET)
            return 0;
        c->since = now;
        c->len = 0;
        c->answered = 0;
    }
    if (c->answered)
        c->len = 0;
    const int got = (int)recv(c->guest, c->request + c->len, NX_CALLBACK_REQUEST - c->len, 0);
#ifdef _WIN32
    wait = got < 0 && WSAGetLastError() == WSAEWOULDBLOCK;
#else
    wait = got < 0 && (errno == EAGAIN || errno == EINTR);
#endif
    if (got > 0 && !c->answered) {
        c->len += (size_t)got;
        c->request[c->len] = 0;
        right = nx_callback_read(c, c->code);
    }
    late = now - c->since >= NX_CALLBACK_TALK_MS;
    if (!c->answered && (right || (late && (got > 0 || wait))))
        nx_callback_answer(c, right > 0);
    if (right > 0 || late || (got <= 0 && !wait))
        nx_callback_shut(&c->guest);
    return right > 0;
}

#endif
