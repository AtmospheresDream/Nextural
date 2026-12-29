#include "wire.h"

#include <arpa/inet.h>
#include <inttypes.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

enum { PLAYERS = 64, TALKS = 256, WAITING = 16384 };

typedef struct player {
    uint64_t id;
    struct sockaddr_in at;
    int cut;
} player;

typedef struct letter {
    uint64_t due;
    uint64_t to;
    size_t len;
    pretend_mail mail;
} letter;

static player players[PLAYERS];
static struct {
    uint64_t a, b;
} talks[TALKS];
static letter *waiting;
static double loss;
static unsigned delay_ms, jitter_ms, nwaiting;
static uint64_t passed, lost, bytes;

static uint64_t now_ms(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint64_t)t.tv_sec * 1000 + (uint64_t)t.tv_nsec / 1000000;
}

static player *find(uint64_t id)
{
    for (int i = 0; i < PLAYERS; ++i)
        if (players[i].id == id)
            return &players[i];
    return NULL;
}

static unsigned open_talks(void)
{
    unsigned open = 0;
    for (int i = 0; i < TALKS; ++i)
        open += talks[i].a != 0;
    return open;
}

static void note(const pretend_mail *m)
{
    int spare = -1;
    for (int i = 0; i < TALKS; ++i) {
        if ((talks[i].a == m->from && talks[i].b == m->to) || (talks[i].a == m->to && talks[i].b == m->from)) {
            if (m->kind == PRETEND_CLOSE)
                talks[i].a = talks[i].b = 0;
            return;
        }
        if (!talks[i].a && spare < 0)
            spare = i;
    }
    if (m->kind == PRETEND_ANSWER && spare >= 0) {
        talks[spare].a = m->from;
        talks[spare].b = m->to;
    }
}

static void command(const char *line)
{
    char word[16];
    uint64_t number = 0;
    player *p;
    if (sscanf(line, "%15s %" SCNu64, word, &number) < 1)
        return;
    p = find(number);
    if (!strcmp(word, "stop"))
        exit(0);
    if (!strcmp(word, "loss"))
        loss = (double)number;
    else if (!strcmp(word, "delay"))
        delay_ms = (unsigned)number;
    else if (!strcmp(word, "jitter"))
        jitter_ms = (unsigned)number;
    else if (!strcmp(word, "cut") && p)
        p->cut = 1;
    else if (!strcmp(word, "heal") && p)
        p->cut = 0;
    else if (!strcmp(word, "count"))
        printf("talks %u passed %" PRIu64 " lost %" PRIu64 " bytes %" PRIu64 "\n", open_talks(), passed, lost, bytes);
    else
        printf("unknown %s\n", word);
}

static void take(int s, const pretend_mail *m, size_t len, const struct sockaddr_in *from)
{
    player *p = find(m->from), *to;
    uint64_t due;
    if (m->kind == PRETEND_WRONG) {
        printf("WRONG %.*s\n", (int)m->size, (const char *)m->data);
        exit(1);
    }
    if (m->kind == PRETEND_HERE) {
        if (!p && (p = find(0)))
            printf("here %" PRIu64 "\n", m->from);
        if (!p)
            return;
        p->id = m->from;
        p->at = *from;
        if (!p->cut)
            sendto(s, m, len, 0, (const struct sockaddr *)from, sizeof *from);
        return;
    }
    to = find(m->to);
    if (!p || !m->to || p->at.sin_port != from->sin_port) {
        printf("WRONG sender\n");
        exit(1);
    }
    note(m);
    if (!to || p->cut || to->cut || (m->kind != PRETEND_SURE && rand() < loss / 100 * RAND_MAX) || nwaiting == WAITING) {
        ++lost;
        return;
    }
    due = now_ms() + delay_ms + (unsigned)rand() % (jitter_ms + 1);
    for (unsigned i = 0; i < nwaiting; ++i)
        if (waiting[i].to == m->to && waiting[i].mail.from == m->from && waiting[i].due > due)
            due = waiting[i].due;
    waiting[nwaiting].due = due;
    waiting[nwaiting].to = m->to;
    waiting[nwaiting].len = len;
    memcpy(&waiting[nwaiting++].mail, m, len);
}

static void deliver(int s)
{
    uint64_t now = now_ms();
    unsigned kept = 0;
    for (unsigned i = 0; i < nwaiting; ++i) {
        player *p = find(waiting[i].to);
        if (waiting[i].due > now) {
            if (kept != i)
                memcpy(&waiting[kept], &waiting[i], sizeof *waiting);
            ++kept;
        } else if (p) {
            sendto(s, &waiting[i].mail, waiting[i].len, 0, (const struct sockaddr *)&p->at, sizeof p->at);
            ++passed;
            bytes += waiting[i].mail.size;
        }
    }
    nwaiting = kept;
}

int main(int argc, char **argv)
{
    struct sockaddr_in at = {0};
    struct pollfd in[2] = {{0, POLLIN, 0}, {-1, POLLIN, 0}};
    pretend_mail m;
    char line[128];
    int size = 4 << 20;
    if (argc < 2) {
        fprintf(stderr, "usage: router PORT [LOSS%%] [DELAY ms] [JITTER ms]\n");
        return 2;
    }
    loss = argc > 2 ? atof(argv[2]) : 0;
    delay_ms = argc > 3 ? (unsigned)atoi(argv[3]) : 0;
    jitter_ms = argc > 4 ? (unsigned)atoi(argv[4]) : delay_ms / 8;
    waiting = calloc(WAITING, sizeof *waiting);
    at.sin_family = AF_INET;
    at.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    at.sin_port = htons((uint16_t)atoi(argv[1]));
    in[1].fd = socket(AF_INET, SOCK_DGRAM, 0);
    setsockopt(in[1].fd, SOL_SOCKET, SO_RCVBUF, &size, sizeof size);
    if (!waiting || in[1].fd < 0 || bind(in[1].fd, (const struct sockaddr *)&at, sizeof at)) {
        perror("router");
        return 2;
    }
    setvbuf(stdin, NULL, _IONBF, 0);
    setvbuf(stdout, NULL, _IOLBF, 0);
    printf("ready\n");
    for (;;) {
        if (poll(in, 2, nwaiting ? 1 : 100) < 0)
            return 2;
        if (in[0].revents) {
            if (fgets(line, sizeof line, stdin))
                command(line);
            else
                in[0].fd = -1;
        }
        for (int i = 0; i < 256; ++i) {
            struct sockaddr_in from;
            socklen_t room = sizeof from;
            ssize_t len = recvfrom(in[1].fd, &m, sizeof m, MSG_DONTWAIT, (struct sockaddr *)&from, &room);
            if (len < 0)
                break;
            if (len < PRETEND_HEAD || m.magic != PRETEND_MAGIC || m.kind >= PRETEND_KINDS || m.size != (size_t)len - PRETEND_HEAD) {
                printf("WRONG packet\n");
                return 1;
            }
            take(in[1].fd, &m, (size_t)len, &from);
        }
        deliver(in[1].fd);
    }
}
