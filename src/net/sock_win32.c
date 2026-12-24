#include <winsock2.h>
#include <windows.h>
#include <bcrypt.h>
#include <stdlib.h>

#include "net_int.h"

#ifndef SIO_UDP_CONNRESET
#define SIO_UDP_CONNRESET _WSAIOW(IOC_VENDOR, 12)
#endif

int nxn_sock_open(nxn_sock *s, uint32_t ip, uint16_t port)
{
    WSADATA wsa;
    SOCKET h;
    struct sockaddr_in a;
    u_long nb = 1;
    BOOL excl = TRUE, off = FALSE;
    DWORD got = 0;
    int size = NXN_RCVBUF;
    if (WSAStartup(MAKEWORD(2, 2), &wsa) != 0)
        return -1;
    h = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP);
    if (h == INVALID_SOCKET) {
        WSACleanup();
        return -1;
    }
    memset(&a, 0, sizeof a);
    a.sin_family = AF_INET;
    a.sin_port = htons(port);
    a.sin_addr.s_addr = htonl(ip);
    if (setsockopt(h, SOL_SOCKET, SO_EXCLUSIVEADDRUSE, (const char *)&excl, sizeof excl) != 0 ||
        ioctlsocket(h, FIONBIO, &nb) != 0 || bind(h, (struct sockaddr *)&a, sizeof a) != 0) {
        closesocket(h);
        WSACleanup();
        return -1;
    }
    (void)setsockopt(h, SOL_SOCKET, SO_RCVBUF, (const char *)&size, sizeof size);
    (void)WSAIoctl(h, SIO_UDP_CONNRESET, &off, sizeof off, NULL, 0, &got, NULL, NULL);
    (void)SetHandleInformation((HANDLE)h, HANDLE_FLAG_INHERIT, 0);
    s->h = (uintptr_t)h;
    s->open = 1;
    return 0;
}

void nxn_sock_close(nxn_sock *s)
{
    if (s->open) {
        closesocket((SOCKET)s->h);
        WSACleanup();
    }
    s->open = 0;
    s->h = 0;
}

int nxn_sock_send(nxn_sock *s, uint32_t ip, uint16_t port, const void *buf, size_t len)
{
    struct sockaddr_in a;
    if (!s->open || len > NX_NET_DGRAM_MAX)
        return -1;
    memset(&a, 0, sizeof a);
    a.sin_family = AF_INET;
    a.sin_port = htons(port);
    a.sin_addr.s_addr = htonl(ip);
    return sendto((SOCKET)s->h, (const char *)buf, (int)len, 0, (struct sockaddr *)&a, sizeof a) == (int)len ? 0 : -1;
}

long nxn_sock_recv(nxn_sock *s, uint32_t *ip, uint16_t *port, void *buf, size_t cap)
{
    struct sockaddr_in a;
    int al = sizeof a, r;
    if (!s->open || cap > 65536)
        return -1;
    r = recvfrom((SOCKET)s->h, (char *)buf, (int)cap, 0, (struct sockaddr *)&a, &al);
    if (r == SOCKET_ERROR)
        return WSAGetLastError() == WSAEWOULDBLOCK ? -1 : -2;
    if (al < (int)sizeof a || a.sin_family != AF_INET)
        return -2;
    *ip = ntohl(a.sin_addr.s_addr);
    *port = ntohs(a.sin_port);
    return (long)r;
}

int nxn_sock_port(const nxn_sock *s)
{
    struct sockaddr_in a;
    int al = sizeof a;
    if (!s->open || getsockname((SOCKET)s->h, (struct sockaddr *)&a, &al) != 0)
        return 0;
    return ntohs(a.sin_port);
}

uint32_t nx_net_own_ip(void)
{
    WSADATA wsa;
    struct sockaddr_in a;
    int size = sizeof a;
    uint32_t ip = 0;
    if (WSAStartup(MAKEWORD(2, 2), &wsa) != 0)
        return 0;
    SOCKET h = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP);
    memset(&a, 0, sizeof a);
    a.sin_family = AF_INET;
    a.sin_port = htons(9);
    a.sin_addr.s_addr = htonl(0xc0000201u);
    if (h != INVALID_SOCKET && connect(h, (struct sockaddr *)&a, sizeof a) == 0 &&
        getsockname(h, (struct sockaddr *)&a, &size) == 0)
        ip = ntohl(a.sin_addr.s_addr);
    if (h != INVALID_SOCKET)
        closesocket(h);
    WSACleanup();
    return ip;
}

uint64_t nxn_clock_us(void)
{
    LARGE_INTEGER f, c;
    QueryPerformanceFrequency(&f);
    QueryPerformanceCounter(&c);
    return (uint64_t)(c.QuadPart / f.QuadPart * 1000000 + c.QuadPart % f.QuadPart * 1000000 / f.QuadPart);
}

uint64_t nx_net_now_ms(void)
{
    return (uint64_t)GetTickCount64();
}

int nx_net_random(void *buf, size_t len)
{
    uint8_t *p = (uint8_t *)buf;
    while (len) {
        ULONG chunk = len > 0x10000u ? 0x10000u : (ULONG)len;
        if (BCryptGenRandom(NULL, p, chunk, BCRYPT_USE_SYSTEM_PREFERRED_RNG) < 0)
            return -1;
        p += chunk;
        len -= chunk;
    }
    return 0;
}

struct nxn_worker {
    HANDLE thread;
    HANDLE wake[2];
    SRWLOCK lock;
    void (*run)(nxn_worker *, void *);
    void *arg;
};

static __attribute__((force_align_arg_pointer)) DWORD WINAPI enter(LPVOID p)
{
    nxn_worker *w = (nxn_worker *)p;
    w->run(w, w->arg);
    return 0;
}

static void discard(nxn_worker *w)
{
    if (w->wake[0])
        CloseHandle(w->wake[0]);
    if (w->wake[1])
        CloseHandle(w->wake[1]);
    free(w);
}

nxn_worker *nxn_worker_start(const nxn_sock *s, void (*run)(nxn_worker *, void *), void *arg)
{
    nxn_worker *w = (nxn_worker *)calloc(1, sizeof *w);
    if (!w)
        return NULL;
    InitializeSRWLock(&w->lock);
    w->run = run;
    w->arg = arg;
    w->wake[0] = CreateEventW(NULL, TRUE, FALSE, NULL);
    w->wake[1] = CreateEventW(NULL, FALSE, FALSE, NULL);
    if (w->wake[0] && w->wake[1] && WSAEventSelect((SOCKET)s->h, w->wake[1], FD_READ) == 0)
        w->thread = CreateThread(NULL, 0, enter, w, 0, NULL);
    if (!w->thread) {
        discard(w);
        return NULL;
    }
    return w;
}

void nxn_worker_stop(nxn_worker *w)
{
    SetEvent(w->wake[0]);
    WaitForSingleObject(w->thread, INFINITE);
    CloseHandle(w->thread);
    discard(w);
}

int nxn_worker_wait(nxn_worker *w)
{
    return WaitForMultipleObjects(2, w->wake, FALSE, INFINITE) == WAIT_OBJECT_0 + 1;
}

void nxn_worker_lock(nxn_worker *w)
{
    AcquireSRWLockExclusive(&w->lock);
}

void nxn_worker_unlock(nxn_worker *w)
{
    ReleaseSRWLockExclusive(&w->lock);
}
