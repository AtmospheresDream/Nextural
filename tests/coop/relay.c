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

enum { GUESTS = 24, QUEUE = 65536, BIGGEST = 2048 };

typedef struct {
    uint64_t due;
    int to;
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
    const char *source = port ? NULL : getenv("COOP_SOURCE");
    a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    if (source && (!inet_aton(source, &a.sin_addr) || (ntohl(a.sin_addr.s_addr) >> 24) != 127))
        exit(2);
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

static uint64_t delay, jitter, first;
static uint64_t available;
static unsigned rate;
static double loss;
static unsigned short seed[3] = {3, 0x51f1, 0x330e};
static const char *breaks = "";

static void queue(int d, int g, const parcel *in, uint64_t now)
{
    bytes[d] += in->len;
    ++packets[d];
    first = first ? first : now;
    if (silent(breaks, now - first) || erand48(seed) < loss || tail[d] - head[d] == QUEUE) {
        ++dropped[d];
        return;
    }
    uint64_t depart = now;
    if (d && rate && now - first >= 8000000 && now - first < 24000000) {
        depart = (available > now ? available : now) + (in->len + 28) * 8000000 / rate;
        if (depart - now > 350000) {
            ++dropped[d];
            return;
        }
        available = depart;
    }
    parcel *q = malloc(sizeof *q);
    if (!q)
        exit(1);
    q->due = depart + delay + (uint64_t)(erand48(seed) * (double)jitter);
    if (q->due < guest[g].last[d])
        q->due = guest[g].last[d];
    guest[g].last[d] = q->due;
    q->to = in->to;
    q->where = in->where;
    q->len = in->len;
    memcpy(q->data, in->data, in->len);
    unsigned at = tail[d]++;
    for (; at != head[d] && line[d][(at - 1) % QUEUE]->due > q->due; --at)
        line[d][at % QUEUE] = line[d][(at - 1) % QUEUE];
    line[d][at % QUEUE] = q;
}

static parcel *take(int d, uint64_t now)
{
    if (head[d] == tail[d] || line[d][head[d] % QUEUE]->due > now)
        return NULL;
    return line[d][head[d]++ % QUEUE];
}

static int check(void)
{
    parcel in = {0};
    delay = 50000;
    jitter = 10000;
    breaks = "1:200";
    for (int i = 0; i < 4000; ++i) {
        in.to = i;
        queue(0, 0, &in, 1 + i * 1000);
    }
    int low = 0, high = 0;
    for (int i = 0; i < 4000; ++i) {
        if (i >= 1000 && i < 1200)
            continue;
        uint64_t earliest = 1 + i * 1000 + delay;
        if (head[0] == tail[0])
            return 1;
        uint64_t due = line[0][head[0] % QUEUE]->due;
        if (due < earliest || due > earliest + jitter || take(0, due - 1))
            return 1;
        parcel *q = take(0, due);
        if (!q || q->to != i)
            return 1;
        low |= due - earliest < jitter / 10;
        high |= due - earliest > jitter * 9 / 10;
        free(q);
    }
    if (!low || !high || dropped[0] != 200 || take(0, UINT64_MAX))
        return 1;
    loss = 0.1;
    for (int i = 0; i < 10000; ++i) {
        queue(1, 0, &in, 5000000 + i);
        free(take(1, UINT64_MAX));
    }
    printf("relay: 3800 in order, 50 to 60 ms, 200 ms gap, %lu of 10000 lost\n", (unsigned long)dropped[1]);
    return dropped[1] < 900 || dropped[1] > 1100;
}

int main(int argc, char **argv)
{
    if (argc == 2 && !strcmp(argv[1], "--check"))
        return check();
    if (argc != 7 && argc != 8) {
        fprintf(stderr, "usage: relay PORT HOST_PORT DELAY_MS JITTER_MS LOSS_PERCENT SEED [BREAKS]\n"
                        "DELAY is one way, JITTER is added to it at random, packets keep their order\n"
                        "BREAKS: SECOND:MS,SECOND:MS,... counted from the first packet, nothing passes in that time\n");
        return 2;
    }
    int front = open_at((unsigned)atoi(argv[1])), n = 0;
    struct sockaddr_in host = {.sin_family = AF_INET, .sin_port = htons((uint16_t)atoi(argv[2]))};
    uint64_t second = 0;
    delay = (uint64_t)(atof(argv[3]) * 1000);
    jitter = (uint64_t)(atof(argv[4]) * 1000);
    loss = atof(argv[5]) / 100;
    if (getenv("COOP_LINE_BPS"))
        rate = (unsigned)strtoul(getenv("COOP_LINE_BPS"), NULL, 10);
    seed[0] = (unsigned short)atoi(argv[6]);
    if (argc == 8)
        breaks = argv[7];
    host.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    signal(SIGTERM, stop);
    signal(SIGINT, stop);
    setvbuf(stdout, NULL, _IOLBF, 0);
    puts("time_us up_bytes up_packets up_lost down_bytes down_packets down_lost");
    while (!over) {
        struct pollfd p[1 + GUESTS] = {{front, POLLIN, 0}};
        uint64_t now = now_us(CLOCK_MONOTONIC), next = now + 100000, wall = now_us(CLOCK_REALTIME);
        for (int d = 0; d < 2; ++d) {
            parcel *q;
            while ((q = take(d, now))) {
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
            parcel in;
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
                in.to = d ? front : guest[g].up;
                in.where = d ? guest[g].at : host;
                in.len = (size_t)len;
                uint64_t before = dropped[d], stamp = now_us(CLOCK_MONOTONIC);
                queue(d, g, &in, stamp);
                if (in.len >= 28 && in.data[3] <= 5 && getenv("COOP_HANDSHAKE"))
                    fprintf(stderr, "%llu %s type %u %s\n", (unsigned long long)((stamp - first) / 1000),
                            d ? "host" : "guest", (unsigned)in.data[3], before == dropped[d] ? "sent" : "lost");
            }
        }
    }
    return 0;
}
