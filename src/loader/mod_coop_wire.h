#ifndef NX_MOD_COOP_WIRE_H
#define NX_MOD_COOP_WIRE_H

#include <stddef.h>
#include <stdint.h>

enum { PEOPLE, BEASTS, MEET, READY, GONE, HIT, ENDED, USE, RIDE, ACTS_NOW, TOUCH, HEARD, IMPACT, WORLD_PAGE, PHASE, GEAR, CHAT };

enum { COOP_CHAT_MAX = 120, COOP_CHAT_BYTES = COOP_CHAT_MAX + 2, COOP_CHAT_BURST = 5, COOP_CHAT_MS = 10000 };

typedef struct {
    uint64_t sent[COOP_CHAT_BURST];
    unsigned next, count;
} coop_chat_rate;

size_t coop_tell_chat(uint8_t *out, int id, const char *text, size_t len);
int coop_told_chat(const uint8_t *in, size_t len, int host, int from, unsigned ready);
int coop_chat_allow(coop_chat_rate *rate, uint64_t now);

enum {
    PRESENT = 1, ALIVE = 2, PAUSED = 4, FINISHED = 8, CROUCHED = 16, IN_AIR = 32, AIMING = 64, KICKING = 128,
    AWAY = 256, SILENT = 512, RIDING = 1024, PRESSING = 2048, QUEUED = 4096
};
enum { COOP_AWAY_BYTES = 8, COOP_PERSON_BYTES = 26, COOP_RIDING_BYTES = 8, COOP_AGE_MS = 4 };

typedef struct {
    int id;
    unsigned flags, load, hp, gun, hits, age, lift;
    float pos[3], yaw, pitch, on[3];
} coop_told;

enum {
    NX_SHOT_PLASMA, NX_SHOT_SHELL, NX_SHOT_GRENADE, NX_SHOT_ROCKET, NX_SHOT_FLAME, NX_SHOT_FIREBOMB, NX_SHOT_FLOW,
    NX_SHOT_BOLT, NX_SHOT_TOOL, NX_SHOT_SWING, NX_SHOT_CHARGE, NX_SHOT_FIRE, NX_SHOTS, NX_SHOT_BLAST = NX_SHOTS
};
enum { COOP_PELLETS = 26, COOP_FIRED_BYTES = 21 };
typedef struct {
    int id, kind, n;
    unsigned seq, age;
    float pos[3], speed, way[COOP_PELLETS][2];
} coop_fired;

size_t coop_tell_fired(uint8_t *out, const coop_fired *f);
size_t coop_told_fired(const uint8_t *in, size_t len, coop_fired *f);
size_t coop_tell_person(uint8_t *out, const coop_told *t);
size_t coop_told_person(const uint8_t *in, size_t len, coop_told *t);

#endif
