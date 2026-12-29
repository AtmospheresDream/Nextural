#include "net_int.h"

#include <errno.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <poll.h>
#include <pthread.h>
#include <stdlib.h>
#include <sys/random.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

int nxn_sock_open(nxn_sock *s, uint32_t ip, uint16_t port)
{
    struct sockaddr_in a;
    int fd = socket(AF_INET, SOCK_DGRAM, 0), fl, size = NXN_RCVBUF;
    if (fd < 0)
        return -1;
    fl = fcntl(fd, F_GETFL);
    if (fl < 0 || fcntl(fd, F_SETFL, fl | O_NONBLOCK) < 0 || fcntl(fd, F_SETFD, FD_CLOEXEC) < 0) {
        close(fd);
        return -1;
    }
    (void)setsockopt(fd, SOL_SOCKET, SO_RCVBUF, &size, sizeof size);
    memset(&a, 0, sizeof a);
    a.sin_family = AF_INET;
    a.sin_port = htons(port);
    a.sin_addr.s_addr = htonl(ip);
    if (bind(fd, (struct sockaddr *)&a, sizeof a) < 0) {
        close(fd);
        return -1;
    }
    s->h = (uintptr_t)fd;
    s->open = 1;
    return 0;
}

void nxn_sock_close(nxn_sock *s)
{
    if (s->open)
        close((int)s->h);
    s->open = 0;
    s->h = 0;
}

int nxn_sock_send(nxn_sock *s, uint32_t ip, uint16_t port, const void *buf, size_t len)
{
    struct sockaddr_in a;
    if (!s->open)
        return -1;
    memset(&a, 0, sizeof a);
    a.sin_family = AF_INET;
    a.sin_port = htons(port);
    a.sin_addr.s_addr = htonl(ip);
    return sendto((int)s->h, buf, len, 0, (struct sockaddr *)&a, sizeof a) == (ssize_t)len ? 0 : -1;
}

long nxn_sock_recv(nxn_sock *s, uint32_t *ip, uint16_t *port, void *buf, size_t cap)
{
    struct sockaddr_in a;
    socklen_t al = sizeof a;
    ssize_t r;
    if (!s->open)
        return -1;
    r = recvfrom((int)s->h, buf, cap, 0, (struct sockaddr *)&a, &al);
    if (r < 0)
        return errno == EAGAIN || errno == EWOULDBLOCK ? -1 : -2;
    if (al < (socklen_t)sizeof a || a.sin_family != AF_INET)
        return -2;
    *ip = ntohl(a.sin_addr.s_addr);
    *port = ntohs(a.sin_port);
    return (long)r;
}

int nxn_sock_port(const nxn_sock *s)
{
    struct sockaddr_in a;
    socklen_t al = sizeof a;
    if (!s->open || getsockname((int)s->h, (struct sockaddr *)&a, &al) < 0)
        return 0;
    return ntohs(a.sin_port);
}

uint32_t nx_net_own_ip(void)
{
    struct sockaddr_in a;
    socklen_t size = sizeof a;
    uint32_t ip = 0;
    int h = socket(AF_INET, SOCK_DGRAM, 0);
    memset(&a, 0, sizeof a);
    a.sin_family = AF_INET;
    a.sin_port = htons(9);
    a.sin_addr.s_addr = htonl(0xc0000201u);
    if (h >= 0 && connect(h, (struct sockaddr *)&a, sizeof a) == 0 &&
        getsockname(h, (struct sockaddr *)&a, &size) == 0)
        ip = ntohl(a.sin_addr.s_addr);
    if (h >= 0)
        close(h);
    return ip;
}

uint64_t nxn_clock_us(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint64_t)t.tv_sec * 1000000u + (uint64_t)t.tv_nsec / 1000u;
}

uint64_t nx_net_now_ms(void)
{
    return nxn_clock_us() / 1000u;
}

void nxn_nap(unsigned ms)
{
    struct timespec t = {(time_t)(ms / 1000), (long)(ms % 1000) * 1000000L};
    nanosleep(&t, NULL);
}

int nx_net_random(void *buf, size_t len)
{
    uint8_t *p = (uint8_t *)buf;
    while (len) {
        ssize_t r = getrandom(p, len, 0);
        if (r < 0) {
            if (errno == EINTR)
                continue;
            return -1;
        }
        p += r;
        len -= (size_t)r;
    }
    return 0;
}

struct nxn_lock {
    pthread_mutex_t m;
};

nxn_lock *nxn_lock_new(void)
{
    nxn_lock *l = (nxn_lock *)calloc(1, sizeof *l);
    if (l)
        pthread_mutex_init(&l->m, NULL);
    return l;
}

void nxn_lock_free(nxn_lock *l)
{
    if (l)
        pthread_mutex_destroy(&l->m);
    free(l);
}

void nxn_lock_take(nxn_lock *l)
{
    pthread_mutex_lock(&l->m);
}

void nxn_lock_drop(nxn_lock *l)
{
    pthread_mutex_unlock(&l->m);
}

struct nxn_worker {
    pthread_t thread;
    pthread_mutex_t lock;
    int fd;
    int stop[2];
    void (*run)(nxn_worker *, void *);
    void *arg;
};

static void *enter(void *p)
{
    nxn_worker *w = (nxn_worker *)p;
    w->run(w, w->arg);
    return NULL;
}

nxn_worker *nxn_worker_start(const nxn_sock *s, void (*run)(nxn_worker *, void *), void *arg)
{
    nxn_worker *w = (nxn_worker *)calloc(1, sizeof *w);
    if (!w)
        return NULL;
    w->fd = (int)s->h;
    w->run = run;
    w->arg = arg;
    if (pipe(w->stop) == 0) {
        pthread_mutex_init(&w->lock, NULL);
        if (pthread_create(&w->thread, NULL, enter, w) == 0)
            return w;
        close(w->stop[0]);
        close(w->stop[1]);
    }
    free(w);
    return NULL;
}

void nxn_worker_stop(nxn_worker *w)
{
    while (write(w->stop[1], "", 1) < 0 && errno == EINTR)
        continue;
    pthread_join(w->thread, NULL);
    close(w->stop[0]);
    close(w->stop[1]);
    pthread_mutex_destroy(&w->lock);
    free(w);
}

int nxn_worker_wait(nxn_worker *w)
{
    struct pollfd p[2] = {{w->fd, POLLIN, 0}, {w->stop[0], POLLIN, 0}};
    while (poll(p, 2, -1) < 0)
        if (errno != EINTR)
            return 0;
    return !p[1].revents;
}

void nxn_worker_lock(nxn_worker *w)
{
    pthread_mutex_lock(&w->lock);
}

void nxn_worker_unlock(nxn_worker *w)
{
    pthread_mutex_unlock(&w->lock);
}
