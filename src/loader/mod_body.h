#ifndef NX_MOD_BODY_H
#define NX_MOD_BODY_H

#include "mod_coop_wire.h"
#include "nx_engine.h"

#define BODY_HP 100000.0f

enum { NX_BODIES = NX_NET_PEERS_MAX + 1 };

enum { GUN_BEFORE_AMMO = 16 };

typedef struct nx_body {
    float feet[3], yaw, pitch, speed, rise, colour[3], lying, stroke, press;
    int air, crouched, aiming, kicking, gun, flash, distant;
} nx_body;

typedef struct nx_body_shot {
    int kind;
    float pos[3], speed[3];
} nx_body_shot;

typedef void (*nx_body_fired)(const nx_body_shot *shot);
typedef void (*nx_body_hurt)(int who, float damage, uint32_t by);
typedef void (*nx_body_push)(int who, float x, float y, float z);

int nx_body_read(nx_game_ent ent, nx_body *b);
int nx_body_wear(int who, nx_game_ent ent, const nx_body *b);
const nx_body *nx_body_worn(int who);
void nx_body_touched(nx_body_hurt hurt, nx_body_push push);
int nx_body_gun(int id);
int nx_body_watch_shots(nx_body_fired fired);
int nx_body_shoot(int who, const nx_body_shot *shot, nx_game_ent *made);
void nx_body_untouched(int on);
uint32_t nx_body_showing(void);
void nx_body_sound(const char *name, const float at[3], float volume);

#endif
