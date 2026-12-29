#include "relay.inc"

#include <arpa/inet.h>
#include <poll.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

enum { DOORS = 4, FLIGHT = 4096, HOME = 0x7f000001, RELAYED = 0x7f000002, OTHER = 0x7f000003 };

static struct {
    relay r;
    int door[DOORS], slot[RELAY_SLOTS], delay, jitter, shut, flying;
    double loss;
    unsigned short port;
    struct {
        uint64_t due;
        int inward, door;
        nx_place who;
        size_t len;
        uint8_t data[RELAY_PACKET + 64];
    } flight[FLIGHT];
} t;

static uint64_t now_ms(void)
{
    struct timespec at;
    clock_gettime(CLOCK_REALTIME, &at);
    return (uint64_t)at.tv_sec * 1000 + (uint64_t)at.tv_nsec / 1000000;
}

static int listen_at(uint32_t ip, unsigned short *port)
{
    int s = socket(AF_INET, SOCK_DGRAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0), size = 1 << 20;
    struct sockaddr_in a = {.sin_family = AF_INET, .sin_port = htons(*port), .sin_addr.s_addr = htonl(ip)};
    socklen_t len = sizeof a;
    setsockopt(s, SOL_SOCKET, SO_RCVBUF, &size, sizeof size);
    if (s < 0 || bind(s, (struct sockaddr *)&a, sizeof a) || getsockname(s, (struct sockaddr *)&a, &len)) {
        if (s >= 0)
            close(s);
        return -1;
    }
    *port = ntohs(a.sin_port);
    return s;
}

static void send_at(int s, nx_place to, const uint8_t *data, size_t len)
{
    struct sockaddr_in a = {.sin_family = AF_INET, .sin_port = htons(to.port), .sin_addr.s_addr = htonl(to.ip)};
    sendto(s, data, len, 0, (struct sockaddr *)&a, sizeof a);
}

static void fly(int inward, int door, nx_place who, const uint8_t *data, size_t len)
{
    uint64_t due = now_ms() + (uint64_t)(t.delay + rand() % (t.jitter + 1));
    int at = t.flying;
    if (rand() < t.loss / 100 * RAND_MAX || t.flying == FLIGHT || len > sizeof t.flight[0].data || t.shut > door % 2)
        return;
    if (!t.delay && !t.jitter) {
        if (inward)
            relay_client(&t.r, door, who, data, len, now_ms());
        else
            send_at(t.door[door], who, data, len);
        return;
    }
    for (int i = 0; i < t.flying; ++i)
        if (t.flight[i].inward == inward && t.flight[i].who.ip == who.ip && t.flight[i].who.port == who.port && t.flight[i].due > due)
            due = t.flight[i].due;
    while (at > 0 && t.flight[at - 1].due > due)
        --at;
    memmove(t.flight + at + 1, t.flight + at, (size_t)(t.flying++ - at) * sizeof *t.flight);
    t.flight[at].due = due;
    t.flight[at].inward = inward;
    t.flight[at].door = door;
    t.flight[at].who = who;
    t.flight[at].len = len;
    memcpy(t.flight[at].data, data, len);
}

static void land(void)
{
    uint64_t now = now_ms();
    int count = 0;
    while (count < t.flying && t.flight[count].due <= now)
        ++count;
    for (int i = 0; i < count; ++i)
        if (t.flight[i].inward)
            relay_client(&t.r, t.flight[i].door, t.flight[i].who, t.flight[i].data, t.flight[i].len, now);
        else
            send_at(t.door[t.flight[i].door], t.flight[i].who, t.flight[i].data, t.flight[i].len);
    if (count)
        memmove(t.flight, t.flight + count, (size_t)(t.flying - count) * sizeof *t.flight);
    t.flying -= count;
}

static int open_slot(void *user, int slot, nx_place *relayed)
{
    unsigned short port = 0;
    (void)user;
    t.slot[slot] = listen_at(RELAYED, &port);
    relayed->ip = RELAYED;
    relayed->port = port;
    return t.slot[slot] >= 0;
}

static void shut_slot(void *user, int slot)
{
    (void)user;
    close(t.slot[slot]);
    t.slot[slot] = -1;
}

static void to_client(void *user, int door, nx_place to, const uint8_t *data, size_t len)
{
    (void)user;
    fly(0, door, to, data, len);
}

static void to_peer(void *user, int slot, nx_place to, const uint8_t *data, size_t len)
{
    (void)user;
    send_at(t.slot[slot], to, data, len);
}

static int refuses(void *user, nx_place peer)
{
    (void)user;
    return peer.ip != HOME && peer.ip != RELAYED && peer.ip >> 8 != (93u << 16 | 184 << 8 | 216);
}

static void bad(void *user, const char *what)
{
    (void)user;
    printf("BAD %s\n", what);
    if (!strncmp(what, "LEAK", 4))
        exit(3);
}

static void obey(char *line)
{
    char *value = strchr(line, ' ');
    int number = value ? atoi(value) : 0, used = 0;
    line[strcspn(line, "\r\n")] = 0;
    if (!strncmp(line, "loss ", 5))
        t.loss = value ? atof(value) : 0;
    else if (!strncmp(line, "delay ", 6))
        t.delay = number;
    else if (!strncmp(line, "jitter ", 7))
        t.jitter = number;
    else if (!strncmp(line, "shut ", 5))
        t.shut = number;
    else if (!strcmp(line, "revoke all"))
        for (int i = 0; i < RELAY_SLOTS; ++i) {
            if (t.r.slot[i].used)
                relay_revoke(&t.r, t.r.slot[i].name);
        }
    else if (!strncmp(line, "revoke ", 7))
        relay_revoke(&t.r, value + 1);
    else if (!strcmp(line, "forget"))
        relay_forget(&t.r);
    else if (strcmp(line, "count"))
        printf("BAD command %s\n", line);
    relay_tick(&t.r, now_ms());
    for (int i = 0; i < RELAY_SLOTS; ++i)
        used += t.r.slot[i].used;
    printf("allocations %d down %llu %llu up %llu %llu unbound %llu\n", used, (unsigned long long)t.r.down, (unsigned long long)t.r.down_bytes,
           (unsigned long long)t.r.up, (unsigned long long)t.r.up_bytes, (unsigned long long)t.r.unbound);
}

static void hear(int s, int door, int slot)
{
    struct sockaddr_in a;
    socklen_t size = sizeof a;
    uint8_t data[RELAY_PACKET + 64];
    ssize_t len;
    for (int i = 0; i < 256 && (len = recvfrom(s, data, sizeof data, 0, (struct sockaddr *)&a, &size)) >= 0; ++i) {
        nx_place from = {ntohl(a.sin_addr.s_addr), ntohs(a.sin_port)};
        if (slot < 0)
            fly(1, door, from, data, (size_t)len);
        else
            relay_from_peer(&t.r, slot, from, data, (size_t)len, now_ms());
        if (slot >= 0 && t.slot[slot] < 0)
            return;
    }
}

int main(int argc, char **argv)
{
    static const uint32_t ips[2] = {HOME, OTHER};
    int commands = 1;
    if (argc < 2) {
        fprintf(stderr, "usage: turnd PORT [LOSS%%] [DELAY ms] [JITTER ms]\n");
        return 2;
    }
    setvbuf(stdout, NULL, _IOLBF, 0);
    srand(1);
    t.port = (unsigned short)atoi(argv[1]);
    t.loss = argc > 2 ? atof(argv[2]) : 0;
    t.delay = argc > 3 ? atoi(argv[3]) : 0;
    t.jitter = argc > 4 ? atoi(argv[4]) : 0;
    t.r.open = open_slot;
    t.r.shut = shut_slot;
    t.r.to_client = to_client;
    t.r.to_peer = to_peer;
    t.r.refuses = refuses;
    t.r.bad = bad;
    memset(t.slot, -1, sizeof t.slot);
    for (int again = t.port ? 0 : 20, i = 0; i < DOORS; ++i) {
        unsigned short port = (unsigned short)(t.port + i % 2);
        t.door[i] = listen_at(ips[i / 2], &port);
        if (!i && t.door[i] >= 0)
            t.port = port;
        if (t.door[i] >= 0)
            continue;
        if (!again--) {
            fprintf(stderr, "turnd: the ports %u and %u are not free\n", t.port, t.port + 1u);
            return 1;
        }
        while (i > 0)
            close(t.door[--i]);
        t.port = 0;
        i = -1;
    }
    printf("ready %u\n", t.port);
    for (;;) {
        struct pollfd wait[1 + DOORS + RELAY_SLOTS] = {{.fd = commands ? 0 : -1, .events = POLLIN}};
        for (int i = 0; i < DOORS + RELAY_SLOTS; ++i)
            wait[1 + i] = (struct pollfd){.fd = i < DOORS ? t.door[i] : t.slot[i - DOORS], .events = POLLIN};
        poll(wait, 1 + DOORS + RELAY_SLOTS, t.flying ? 1 : 1000);
        if (wait[0].revents) {
            char text[4096];
            ssize_t len = read(0, text, sizeof text - 1);
            commands = len > 0;
            text[commands ? len : 0] = 0;
            for (char *line = strtok(text, "\n"); line; line = strtok(NULL, "\n"))
                obey(line);
        }
        land();
        for (int i = 0; i < DOORS + RELAY_SLOTS; ++i)
            if (wait[1 + i].revents && wait[1 + i].fd >= 0 && (i < DOORS || t.slot[i - DOORS] == wait[1 + i].fd))
                hear(wait[1 + i].fd, i, i - DOORS < 0 ? -1 : i - DOORS);
        relay_tick(&t.r, now_ms());
    }
}
