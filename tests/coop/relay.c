#define _GNU_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <poll.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

enum { GUESTS = 8, QUEUE = 65536, BIGGEST = 2048 };

typedef struct {
    uint64_t due;
    int from, to;
    struct sockaddr_in where;
    size_t len;
    unsigned char data[BIGGEST];
} parcel;

static struct {
    struct sockaddr_in at;
    int up;
    uint64_t last[2];
} guest[GUESTS];
static parcel *line[2][QUEUE];
static unsigned head[2], tail[2];
static uint64_t bytes[2], packets[2], dropped[2];
static volatile sig_atomic_t over;

static void stop(int signal_number)
{
    (void)signal_number;
    over = 1;
}

static uint64_t now_us(clockid_t clock)
{
    struct timespec t;
    clock_gettime(clock, &t);
    return (uint64_t)t.tv_sec * 1000000 + (uint64_t)t.tv_nsec / 1000;
}

static int open_at(unsigned port)
{
    struct sockaddr_in a = {.sin_family = AF_INET, .sin_port = htons((uint16_t)port)};
    int fd = socket(AF_INET, SOCK_DGRAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0), size = 4 << 20;
    a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    if (fd < 0 || bind(fd, (struct sockaddr *)&a, sizeof a)) {
        perror("relay: bind");
        exit(1);
    }
    setsockopt(fd, SOL_SOCKET, SO_RCVBUF, &size, sizeof size);
    setsockopt(fd, SOL_SOCKET, SO_SNDBUF, &size, sizeof size);
    return fd;
}

static int silent(const char *breaks, uint64_t us)
{
    char *end = (char *)breaks;
    while (*end) {
        double from = strtod(end, &end) * 1e6, ms = *end == ':' ? strtod(end + 1, &end) : 0;
        if ((double)us >= from && (double)us < from + ms * 1000)
            return 1;
        end += *end != 0;
    }
    return 0;
}

int main(int argc, char **argv)
{
    if (argc != 7 && argc != 8) {
        fprintf(stderr, "usage: relay PORT HOST_PORT DELAY_MS JITTER_MS LOSS_PERCENT SEED [BREAKS]\n"
                        "DELAY is one way, JITTER is added to it at random, packets keep their order\n"
                        "BREAKS: SECOND:MS,SECOND:MS,... counted from the first packet, nothing passes in that time\n");
        return 2;
    }
    int front = open_at((unsigned)atoi(argv[1])), n = 0;
    struct sockaddr_in host = {.sin_family = AF_INET, .sin_port = htons((uint16_t)atoi(argv[2]))};
    uint64_t delay = (uint64_t)(atof(argv[3]) * 1000), jitter = (uint64_t)(atof(argv[4]) * 1000), second = 0, first = 0;
    double loss = atof(argv[5]) / 100;
    unsigned short seed[3] = {(unsigned short)atoi(argv[6]), 0x51f1, 0x330e};
    host.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    signal(SIGTERM, stop);
    signal(SIGINT, stop);
    setvbuf(stdout, NULL, _IOLBF, 0);
    puts("time_us up_bytes up_packets up_lost down_bytes down_packets down_lost");
    while (!over) {
        struct pollfd p[1 + GUESTS] = {{front, POLLIN, 0}};
        uint64_t now = now_us(CLOCK_MONOTONIC), next = now + 100000, wall = now_us(CLOCK_REALTIME);
        for (int d = 0; d < 2; ++d) {
            while (head[d] != tail[d] && line[d][head[d] % QUEUE]->due <= now) {
                parcel *q = line[d][head[d]++ % QUEUE];
                sendto(q->to, q->data, q->len, 0, (struct sockaddr *)&q->where, sizeof q->where);
                free(q);
            }
            if (head[d] != tail[d] && line[d][head[d] % QUEUE]->due < next)
                next = line[d][head[d] % QUEUE]->due;
        }
        if (wall / 1000000 != second) {
            second = wall / 1000000;
            printf("%llu %llu %llu %llu %llu %llu %llu\n", (unsigned long long)wall, (unsigned long long)bytes[0],
                   (unsigned long long)packets[0], (unsigned long long)dropped[0], (unsigned long long)bytes[1],
                   (unsigned long long)packets[1], (unsigned long long)dropped[1]);
        }
        for (int i = 0; i < n; ++i)
            p[1 + i] = (struct pollfd){guest[i].up, POLLIN, 0};
        struct timespec wait = {0, next > now ? (long)(next - now) * 1000 : 0};
        if (ppoll(p, (nfds_t)n + 1, &wait, NULL) <= 0)
            continue;
        for (int i = 0; i <= n; ++i) {
            struct sockaddr_in from;
            socklen_t size = sizeof from;
            parcel in, *q;
            ssize_t len;
            while (p[i].revents && (len = recvfrom(p[i].fd, in.data, sizeof in.data, 0, (struct sockaddr *)&from, &size)) >= 0) {
                int d = i != 0, g = i - 1;
                for (int k = 0; !d && k < n && g < 0; ++k)
                    if (guest[k].at.sin_port == from.sin_port && guest[k].at.sin_addr.s_addr == from.sin_addr.s_addr)
                        g = k;
                if (g < 0 && n == GUESTS)
                    continue;
                if (g < 0) {
                    g = n++;
                    guest[g].at = from;
                    guest[g].up = open_at(0);
                }
                bytes[d] += (uint64_t)len;
                ++packets[d];
                now = now_us(CLOCK_MONOTONIC);
                first = first ? first : now;
                if ((argc == 8 && silent(argv[7], now - first)) || erand48(seed) < loss || tail[d] - head[d] == QUEUE) {
                    ++dropped[d];
                    continue;
                }
                if (!(q = malloc(sizeof *q)))
                    return 1;
                now = now_us(CLOCK_MONOTONIC);
                q->due = now + delay + (uint64_t)(erand48(seed) * (double)jitter);
                if (q->due < guest[g].last[d])
                    q->due = guest[g].last[d];
                guest[g].last[d] = q->due;
                q->to = d ? front : guest[g].up;
                q->where = d ? guest[g].at : host;
                q->len = (size_t)len;
                memcpy(q->data, in.data, q->len);
                unsigned at = tail[d]++;
                for (; at != head[d] && line[d][(at - 1) % QUEUE]->due > q->due; --at)
                    line[d][at % QUEUE] = line[d][(at - 1) % QUEUE];
                line[d][at % QUEUE] = q;
            }
        }
    }
    return 0;
}
