#ifndef NX_COOP_RECORD_H
#define NX_COOP_RECORD_H

#include <stdint.h>

#define RECORD_MAGIC 0x31434552u

typedef struct {
    uint32_t magic, step, load;
    uint16_t monsters, players;
    uint64_t us;
    int32_t self, mark;
} record_frame;

typedef struct {
    int32_t number, ent, gen, state;
    float pos[3], look, yaw, hp, frame, first, last;
    uint8_t asleep, dead, hidden, spare;
    char kind[16];
} record_monster;

enum { MOVE_NONE, MOVE_STAND, MOVE_RUN, MOVE_AIR, MOVE_CROUCH, MOVE_FIRE, MOVE_PAIN, MOVE_DEAD };

typedef struct {
    int32_t id, own, alive, move;
    float pos[3], yaw, pitch, hp, frame;
} record_player;

#endif
