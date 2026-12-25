#include "mod_coop_time.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define CHECK(x) do { if (!(x)) { fprintf(stderr, "coop_time.c:%d: %s\n", __LINE__, #x); exit(1); } } while (0)

static unsigned seed = 1;
static double chance(void) { return (double)((seed = seed * 1103515245 + 12345) >> 16 & 32767) / 32768; }

static void walk(double at, float v[COOP_PARTS])
{
    double round = at * 0.0016;
    v[0] = (float)(400 * cos(round));
    v[1] = (float)(20 * fabs(sin(round)));
    v[2] = (float)(400 * sin(round));
    v[3] = coop_turned((float)(round + 1.5));
    v[4] = (float)(0.4 * sin(round));
    v[5] = 0;
}

static void line_test(double one_way, double jitter, double loss, double most, double most_step)
{
    enum { SENT = 4000 };
    static struct {
        double comes;
        uint16_t stamp;
        float v[COOP_PARTS];
    } post[SENT];
    coop_clock c = {0};
    coop_track t = {0};
    double ahead = 37123456.0, worst = 0, step = 0, was = 0;
    float shown[COOP_PARTS], old[COOP_PARTS] = {0};
    int n = 0, seen = 0;
    for (int i = 0; i < SENT; ++i) {
        double at = 1000 + i * 100.0 / 3;
        if (chance() < loss)
            continue;
        post[n].comes = at + one_way + chance() * jitter;
        post[n].stamp = coop_stamp(at + ahead);
        walk(at, post[n++].v);
    }
    for (double now = 1000; now < 100000; now += 1000.0 / 60) {
        float truth[COOP_PARTS];
        for (int i = 0; i < n; ++i)
            if (post[i].comes <= now && post[i].comes > 0) {
                coop_track_add(&t, coop_clock_hear(&c, post[i].stamp, now), post[i].v, 0);
                post[i].comes = 0;
            }
        if (!t.n)
            continue;
        double at = coop_clock_show(&c, now);
        CHECK(!was || at > was);
        CHECK(coop_track_look(&t, at, shown));
        double best = 1e9, lag = 0;
        for (double back = one_way + 40; back < one_way + 260; back += 2) {
            walk(now - back, truth);
            double off = hypot(hypot(shown[0] - truth[0], shown[2] - truth[2]), shown[1] - truth[1]);
            if (off < best) {
                best = off;
                lag = back;
            }
        }
        if (now > 3000) {
            worst = fmax(worst, best);
            CHECK(lag < one_way + jitter + 160);
            step = fmax(step, fabs(hypot(shown[0] - old[0], shown[2] - old[2]) - 400 * 0.0016 * 1000 / 60));
            CHECK(fabsf(coop_turned(shown[3] - old[3])) < 0.12f);
            ++seen;
        }
        memcpy(old, shown, sizeof old);
        was = at;
    }
    printf("line %3.0f ms, jitter %2.0f, loss %2.0f %%: %5.2f units off at most, a step at most %5.2f uneven\n", one_way, jitter,
           loss * 100, worst, step);
    CHECK(seen > 5000 && worst <= most && step <= most_step);
}

static void track_test(void)
{
    coop_track t = {0};
    float v[COOP_PARTS];
    CHECK(!coop_track_look(&t, 10, v));
    coop_track_add(&t, 100, (float[]){0, 0, 0, 3.1f, 0, 0}, 0);
    coop_track_add(&t, 200, (float[]){100, 0, 0, -3.1f, 1, 10}, 0);
    CHECK(coop_track_look(&t, 50, v) && v[0] == 0);
    CHECK(coop_track_look(&t, 150, v) && fabsf(v[0] - 50) < 0.01f && fabsf(fabsf(v[3]) - 3.14159f) < 0.01f &&
          fabsf(v[4] - 0.5f) < 0.01f && fabsf(v[5] - 5) < 0.01f);
    CHECK(coop_track_look(&t, 260, v) && fabsf(v[0] - 160) < 0.01f);
    CHECK(coop_track_look(&t, 5000, v) && fabsf(v[0] - 100 - COOP_AHEAD) < 0.01f);
    coop_track_clear(&t);
    coop_track_add(&t, 200, (float[]){100, 0, 0, 0, 0, 0}, 0);
    coop_track_add(&t, 100, (float[]){0, 0, 0, 0, 0, 0}, 0);
    coop_track_add(&t, 100, (float[]){7, 7, 7, 0, 0, 0}, 0);
    CHECK(t.n == 2 && t.known[0].v[0] == 0 && t.known[1].v[0] == 100);
    coop_track_add(&t, 300, (float[]){5000, 0, 0, 0, 0, 0}, 1);
    CHECK(coop_track_look(&t, 299, v) && v[0] == 100);
    CHECK(coop_track_look(&t, 301, v) && v[0] == 5000);
    CHECK(coop_track_look(&t, 900, v) && v[0] == 5000);
    coop_track_clear(&t);
    for (int i = 0; i < 100; ++i)
        coop_track_add(&t, i * 10, (float[]){(float)i, 0, 0, 0, 0, 0}, 0);
    CHECK(t.n == COOP_KNOWN && t.known[0].at == (100 - COOP_KNOWN) * 10);
    coop_track_add(&t, 5, (float[]){0, 0, 0, 0, 0, 0}, 0);
    CHECK(t.n == COOP_KNOWN && t.known[0].at == (100 - COOP_KNOWN) * 10);
    CHECK(coop_track_look(&t, 990, v) && v[0] == 99);
}

static void clock_test(void)
{
    coop_clock c = {0};
    double at = 0, now = 500;
    for (int i = 0; i < 6000; ++i, now += 50)
        at = coop_clock_hear(&c, coop_stamp(now + 70000), now);
    CHECK(fabs(at - (double)coop_stamp(500 + 70000) - 5999 * 50.0) < 1e-6);
    CHECK(fabs(coop_clock_mine(&c, at) - (now - 50)) < 1e-6);
    double shown = coop_clock_show(&c, now);
    CHECK(fabs(shown - (at + 50 - COOP_PAST)) < 1e-6);
    CHECK(coop_clock_hear(&c, coop_stamp(now + 70000 - 200), now) == at - 150);
    for (int i = 0; i < 200; ++i, now += 50) {
        double was = shown;
        coop_clock_hear(&c, coop_stamp(now + 70000 - 90), now);
        shown = coop_clock_show(&c, now);
        CHECK(shown >= was);
    }
    CHECK(fabs(shown - (at + 199 * 50 + 50 - 90 - COOP_PAST + 0)) < 60);
    coop_clock_hear(&c, 7, now + 60000);
    CHECK(c.sent == 7);
}

static void beat_test(void)
{
    coop_beat b = {0};
    double now = 1000, was = coop_steady(&b, now);
    for (int i = 0; i < 2000; ++i) {
        double pace = i < 1000 ? 1000.0 / 60 : 1000.0 / 37;
        now += pace;
        double at = coop_steady(&b, now + chance() * 6);
        CHECK(at > was);
        if (i % 1000 > 200)
            CHECK(fabs(at - now) < 9 && fabs(at - was - pace) < 2.5);
        was = at;
    }
    CHECK(coop_steady(&b, now + 5000) == now + 5000);
}

int main(void)
{
    track_test();
    clock_test();
    beat_test();
    line_test(1, 0, 0, 1.5, 1);
    line_test(30, 6, 0, 1.5, 1);
    line_test(125, 25, 0.05, 4, 1);
    line_test(125, 25, 0.2, 20, 3);
    puts("coop_time: all checks passed");
    return 0;
}
