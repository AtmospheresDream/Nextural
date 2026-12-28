#ifndef NX_COOP_ROBOT_H
#define NX_COOP_ROBOT_H

#include <stdint.h>

uint64_t coop_clock_us(void);
void coop_record_start(void);
void coop_record_flush(void);
void coop_record_movers(void);
void coop_record_share(void);
void coop_record_puzzle(void);
void coop_record_rows(int ready, int late);
void coop_record_mark(int number);
double coop_record_silence(void);
void coop_record_kill(void);
void coop_record_send(int tag, int skip, int slay);
void coop_record_flood(int kind, float pace, const float from[3], float yaw);
int coop_together(int count);
int coop_friend(float out[3], float *yaw);

#endif
