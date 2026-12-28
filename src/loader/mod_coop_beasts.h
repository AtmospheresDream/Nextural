#ifndef NX_MOD_COOP_BEASTS_H
#define NX_MOD_COOP_BEASTS_H

#include "mod_coop_state.h"

enum { HERD = 512, NOBODY = 512, KEEP = 3 };
enum { BEAT_ROW, BEAT_AIM, BEAT_ROTATION, BEAT_PARTS, BEAT_VITAL, BEAT_PLACE };
enum { FLAG_SHOWN = 1, FLAG_GUN_GONE = 2, FLAG_HEAD_GONE = 4, FLAG_AIMS = 8, FLAG_ASLEEP = 16 };
enum { ACT_SHOT, ACT_SOUND, ACT_BLOOD };
enum { STATE_DYING = -1, STATE_LYING = -3, STATE_RISING = -100, STATE_DORMANT = 3500 };

typedef struct {
    uint32_t round, load;
    uint16_t number, stamp;
} coop_head;

typedef struct {
    uint16_t id;
    uint16_t turnover;
    uint8_t has;
    float pos[3], turn, frame, row[3];
    int32_t state;
    float pitch, rotation[4], roll, pulse, parts[3], hp, rise;
    uint8_t done, flags, target, shot, hit, over;
} coop_beat_state;

typedef struct {
    uint16_t id;
    uint16_t turnover;
    uint8_t over;
    uint32_t reference;
    char kind[33];
    float pos[3], turn, hp_max, scale, tint[3];
} coop_meeting;

typedef struct {
    uint16_t id;
    uint16_t turnover;
    uint8_t how, by;
    uint16_t stamp;
} coop_end;
enum { END_HOW = 31, END_CALLS = 32 };

typedef struct {
    uint16_t id;
    uint16_t turnover;
    int16_t part;
    float damage;
} coop_hit;

typedef struct {
    uint16_t id;
    float damage, push[3];
} coop_touch;

typedef struct {
    uint8_t what;
    uint16_t turnover;
    uint16_t id, number, stamp;
    char name[33];
    uint8_t target, pellet;
    float pos[3], speed[3], rotation[4], damage, life, special;
} coop_act;

size_t nxc_sizes(size_t which);
size_t nxc_put_head(uint8_t *room, size_t cap, const coop_head *head);
#define COOP_ENTRY(type, one, many)                                                       \
    size_t nxc_put_##one(uint8_t *room, size_t cap, size_t used, const type *entry);      \
    int nxc_take_##many(const uint8_t *data, size_t len, coop_head *head, type *out, size_t cap)
COOP_ENTRY(coop_beat_state, beat, beats);
COOP_ENTRY(coop_meeting, meet, meets);
COOP_ENTRY(coop_end, end, ends);
COOP_ENTRY(coop_hit, hit, hits);
COOP_ENTRY(coop_touch, touch, touches);
COOP_ENTRY(coop_act, act, acts);
#undef COOP_ENTRY

typedef struct {
    double since;
    unsigned known, made, unmade, strays, deaths, late, split, beats, lost, unknown, hits, refused, shots, fired, shed;
    int host, others, ping[2];
    uint64_t bytes;
    float worst;
} coop_tally;
extern coop_tally tally;

int coop_mail(int to, int msg, const uint8_t *data, size_t len);
void coop_watch_line(void);

void puppets_reset(void);
void puppets_release(void);
int puppet_number(nx_game_ent ent);

#endif
