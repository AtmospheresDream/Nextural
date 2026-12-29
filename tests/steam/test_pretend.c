#include "pretend.h"

#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#define FIRST 76561198000000001ull
#define CHECK(what) ((what) ? (void)0 : (fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #what), _exit(1)))

static nxs_identity person(uint64_t id)
{
    nxs_identity who = {NXS_ID_STEAM, 8, {0}};
    who.u.steam = id;
    return who;
}

static void nap(int ms)
{
    struct timespec t = {ms / 1000, ms % 1000 * 1000000L};
    nanosleep(&t, NULL);
}

static void enter(int port, uint64_t id, int closed)
{
    const int32_t no = 0;
    char who[64];
    snprintf(who, sizeof who, "%d:%llu", port, (unsigned long long)id);
    setenv("PRETEND_STEAM", who, 1);
    CHECK(pretend_start() && pretend_self() == id);
    CHECK(pretend_network(NULL) == 1 && pretend_logged(NULL) == 1);
    if (closed)
        CHECK(pretend_set(NXS_ICE, NXS_GLOBAL, NXS_INT32, &no));
    pretend_access();
    pretend_login();
    for (int i = 0; i < 500 && (pretend_network(NULL) != 100 || pretend_logged(NULL) != 100); ++i)
        pretend_pump(), nap(10);
    CHECK(pretend_network(NULL) == 100 && pretend_logged(NULL) == 100);
}

static int count(int channel, uint64_t from, int ms)
{
    int n = 0;
    for (; ms > 0; ms -= 10, nap(10)) {
        nxs_message *m[8];
        int got = pretend_take(channel, m, 8);
        for (int i = 0; i < got; ++i) {
            CHECK(m[i]->who.type == NXS_ID_STEAM && m[i]->who.u.steam == from && m[i]->size == 5 && m[i]->box == channel);
            CHECK(!memcmp(m[i]->data, "hello", 5));
            m[i]->release(m[i]);
            ++n;
        }
    }
    return n;
}

static void left(int port)
{
    nxs_identity other = person(FIRST + 1);
    nxs_network network;
    nxs_info info;
    enter(port, FIRST, 1);
    CHECK(pretend_network(&network) == 100 && network.state == 100 && network.config == 100 && network.any == 100);
    CHECK(pretend_info(&other, &info, NULL) == 0);
    for (int i = 0; i < 5; ++i)
        CHECK(pretend_send(&other, "hello", 5, NXS_SEND_FLAGS, 1) == 41);
    CHECK(pretend_info(&other, &info, NULL) == NXS_CONNECTING && !info.flags);
    CHECK(count(0, other.u.steam, 1500) == 1);
    CHECK(pretend_info(&other, &info, NULL) == NXS_CONNECTED && !info.address.port && info.flags == 16);
    for (int i = 0; i < 300; ++i)
        CHECK(pretend_send(&other, "hello", 5, NXS_SEND_FLAGS, 1) == 1);
    nap(1500);
    CHECK(pretend_close(&other) && !pretend_close(&other));
    CHECK(pretend_send(&other, "hello", 5, NXS_SEND_FLAGS, 1) == 41);
    CHECK(pretend_send(&other, "hello", 5, 8, 1) == 1);
    nap(4000);
}

static void right(int port)
{
    nxs_identity other = person(FIRST);
    nxs_info info;
    int is;
    enter(port, FIRST + 1, 1);
    CHECK(count(1, other.u.steam, 1000) == 0);
    CHECK(pretend_info(&other, &info, NULL) == NXS_CONNECTING);
    CHECK(pretend_send(&other, "hello", 5, 8, 0) == 1);
    CHECK(pretend_info(&other, &info, NULL) == NXS_FINDING_ROUTE);
    nap(2000);
    is = count(1, other.u.steam, 600);
    CHECK(is > 240 && is <= 300);
    nap(1500);
    CHECK(pretend_info(&other, &info, NULL) == NXS_CONNECTING);
    CHECK(pretend_accept(&other));
    CHECK(count(1, other.u.steam, 1000) == 1);
}

static void careless(int port)
{
    nxs_identity other = person(FIRST);
    enter(port, FIRST + 2, 0);
    pretend_send(&other, "hello", 5, NXS_SEND_FLAGS, 0);
    nap(200);
}

static int run(void (*what)(int), int port)
{
    pid_t child = fork();
    if (!child) {
        what(port);
        _exit(0);
    }
    return child;
}

static int well(pid_t child)
{
    int is = 1;
    return waitpid(child, &is, 0) == child && WIFEXITED(is) && !WEXITSTATUS(is);
}

int main(int argc, char **argv)
{
    int port = 30000 + (int)getpid() % 20000, is = 0;
    char number[8];
    pid_t router, a, b;
    if (argc != 2)
        return 2;
    snprintf(number, sizeof number, "%d", port);
    router = fork();
    if (!router) {
        execl(argv[1], argv[1], number, "10", "40", (char *)NULL);
        _exit(2);
    }
    nap(200);
    b = run(right, port);
    a = run(left, port);
    if (!well(a) || !well(b)) {
        if (router > 1)
            kill(router, SIGTERM);
        return 1;
    }
    if (!well(run(careless, port)) || waitpid(router, &is, 0) != router || !WIFEXITED(is) || WEXITSTATUS(is) != 1) {
        fprintf(stderr, "the router did not notice that direct connections were on\n");
        return 1;
    }
    puts("pretended Steam: all right");
    return 0;
}
