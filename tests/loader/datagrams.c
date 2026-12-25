#include <assert.h>
#include <netinet/in.h>
#include <pthread.h>
#include <string.h>
#include <sys/eventfd.h>
#include <unistd.h>

typedef struct {
    struct sockaddr_in from;
    size_t length;
    unsigned char bytes[1200];
} packet;

typedef struct {
    int fd;
    struct sockaddr_in address;
    packet pending[64];
    size_t head, count;
} endpoint;

enum { ENDS = 3 };
static endpoint ends[ENDS];
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;

static endpoint *by_fd(int fd)
{
    for (size_t i = 0; i < ENDS; ++i)
        if (ends[i].fd == fd)
            return &ends[i];
    return NULL;
}

int __wrap_socket(int family, int type, int protocol)
{
    assert(family == AF_INET && type == SOCK_DGRAM && !protocol);
    for (size_t i = 0; i < ENDS; ++i)
        if (!ends[i].fd) {
            ends[i].fd = eventfd(0, EFD_NONBLOCK | EFD_SEMAPHORE);
            assert(ends[i].fd > 0);
            return ends[i].fd;
        }
    return -1;
}

int __real_close(int fd);

int __wrap_close(int fd)
{
    endpoint *ep = fd > 0 ? by_fd(fd) : NULL;
    if (ep) {
        pthread_mutex_lock(&lock);
        memset(ep, 0, sizeof *ep);
        pthread_mutex_unlock(&lock);
    }
    return __real_close(fd);
}

int __wrap_bind(int fd, const struct sockaddr *addr, socklen_t n)
{
    endpoint *ep = by_fd(fd);
    assert(ep && n == sizeof ep->address);
    memcpy(&ep->address, addr, n);
    if (!ep->address.sin_port)
        ep->address.sin_port = htons((uint16_t)(40000 + (ep - ends)));
    if (!ep->address.sin_addr.s_addr)
        ep->address.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    return 0;
}

int __wrap_connect(int fd, const struct sockaddr *addr, socklen_t n)
{
    endpoint *ep = by_fd(fd);
    (void)addr;
    assert(ep && n == sizeof ep->address);
    ep->address.sin_addr.s_addr = htonl(0xC0A80114);
    return 0;
}

int __wrap_getsockname(int fd, struct sockaddr *addr, socklen_t *n)
{
    endpoint *ep = by_fd(fd);
    assert(ep && *n >= sizeof ep->address);
    *n = sizeof ep->address;
    memcpy(addr, &ep->address, *n);
    return 0;
}

ssize_t __wrap_sendto(int fd, const void *buf, size_t len, int flags, const struct sockaddr *to,
                      socklen_t n)
{
    struct sockaddr_in address;
    uint64_t one = 1;
    endpoint *sender = by_fd(fd);
    assert(sender && !flags && len <= 1200 && n == sizeof address);
    memcpy(&address, to, n);
    pthread_mutex_lock(&lock);
    for (size_t i = 0; i < ENDS; ++i) {
        endpoint *ep = &ends[i];
        if (ep->fd && address.sin_port == ep->address.sin_port && ep->count < 64) {
            packet *p = &ep->pending[(ep->head + ep->count++) % 64];
            p->from = sender->address;
            memcpy(p->bytes, buf, len);
            p->length = len;
            assert(write(ep->fd, &one, sizeof one) == sizeof one);
        }
    }
    pthread_mutex_unlock(&lock);
    return (ssize_t)len;
}

ssize_t __wrap_recvfrom(int fd, void *buf, size_t cap, int flags, struct sockaddr *from,
                        socklen_t *n)
{
    endpoint *ep = by_fd(fd);
    assert(ep && !flags && *n >= sizeof ep->address);
    uint64_t one;
    ssize_t length;
    if (read(fd, &one, sizeof one) != sizeof one)
        return -1;
    pthread_mutex_lock(&lock);
    packet *p = &ep->pending[ep->head];
    assert(ep->count && p->length <= cap);
    *n = sizeof p->from;
    memcpy(from, &p->from, *n);
    memcpy(buf, p->bytes, p->length);
    ep->head = (ep->head + 1) % 64;
    --ep->count;
    length = (ssize_t)p->length;
    pthread_mutex_unlock(&lock);
    return length;
}
