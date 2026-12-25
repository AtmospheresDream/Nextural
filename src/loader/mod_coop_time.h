#ifndef NX_MOD_COOP_TIME_H
#define NX_MOD_COOP_TIME_H

#include <stdint.h>

enum { COOP_PAST = 100, COOP_AHEAD = 120, COOP_KNOWN = 16, COOP_PARTS = 6, COOP_TURN = 3, COOP_PITCH = 4 };

typedef struct {
    double at, real, pace;
    int on;
} coop_beat;

typedef struct {
    double sent, heard, since, low[2], shift, looked;
    int on;
} coop_clock;

typedef struct {
    double at;
    float v[COOP_PARTS];
    int jump;
} coop_known;

typedef struct {
    coop_known known[COOP_KNOWN];
    float slip[COOP_PARTS];
    double looked;
    int n;
} coop_track;

double coop_steady(coop_beat *b, double now);
uint16_t coop_stamp(double now);
double coop_clock_hear(coop_clock *c, uint16_t sent, double now);
double coop_clock_show(coop_clock *c, double now);
double coop_clock_mine(const coop_clock *c, double sent);
void coop_track_clear(coop_track *t);
void coop_track_add(coop_track *t, double at, const float v[COOP_PARTS], int jump);
int coop_track_look(coop_track *t, double at, float v[COOP_PARTS]);
double coop_track_last(const coop_track *t);
float coop_turned(float angle);

#endif
