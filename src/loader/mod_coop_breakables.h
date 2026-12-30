#ifndef NX_MOD_COOP_BREAKABLES_H
#define NX_MOD_COOP_BREAKABLES_H

#include "nx_engine.h"
#include "mod_coop_wire.h"

enum { COOP_ROWS = 4095, COOP_BITS = 512 };
enum {
    PROP_GLASS = 1, PROP_CRATE, PROP_OIL, PROP_BAG, PROP_BARREL, PROP_TNT, PROP_EXTINGUISHER,
    PROP_WALL, PROP_SWITCH, PROP_ONCE, PROP_DOOR, PROP_EXIT, PROP_FIELD, PROP_TIMER,
    PROP_FIRE, PROP_TRASH, PROP_ICE, PROP_CHAIR, PROP_PANE, PROP_BASKET, PROP_FOOTBALL, PROP_BEACH,
    PROP_PALM, PROP_TALL, PROP_STATUE, PROP_BRAIN, PROP_PLANT, PROP_CORPSE, PROP_ROAD, PROP_BOX,
    PROP_LAMP, PROP_TORCH, PROP_COMPUTER, PROP_BIN, PROP_WINDOW, PROP_DECO, PROP_MASK, PROP_ADD,
    PROP_COUNTER, PROP_GATE, PROP_HARD, PROP_TRIG, PROP_POWER, PROP_COUNT
};

enum { MAP_BITS = 1, MAP_SAVE, MAP_EVENT, MAP_FIX, MAP_DAMAGE, MAP_HEALTH, MAP_ECHO, MAP_PROOF, MAP_GONE, MAP_GEAR, MAP_FLIGHT, MAP_LIGHT };
enum { PROP_UP = 1, PROP_STOP = 2, PROP_GONE = 4 };
typedef struct {
    float value, credit;
    int32_t wait, extra;
    uint16_t row, turn;
    uint8_t kind, who, drop, flags, delay, shot, weapon;
    uint16_t ticket;
    float pos[3];
} coop_change;

typedef struct {
    uint32_t round, load, step, sequence;
    uint16_t stamp;
    uint8_t op, from, to, channel;
} coop_page;

int nxc_map(const uint8_t *data, size_t len, coop_page *page, coop_change *out, size_t cap);

typedef struct {
    nx_game_ent ent;
    float start[3], hp;
    int32_t tag, sends;
    uint8_t kind, loot;
} coop_placement;

typedef struct {
    void (*bind)(void);
    int (*read)(nx_game_ent ent, coop_change *change);
    int (*apply)(nx_game_ent ent, const coop_change *change, int live);
    int (*drop)(const float pos[3], const char *name);
    int (*bounds)(nx_game_ent ent, float centre[3], float half[3]);
    int (*say)(nx_game_ent ent, int kind, const char *word);
    int (*pass)(nx_game_ent ent, int wake);
} coop_scenery;

extern coop_scenery coop_props;
extern void (*coop_switch_log)(const coop_change *, int);
extern void (*coop_launch_log)(const coop_fired *);
extern void (*coop_impact_log)(const coop_change *, float, int);
uint16_t coop_prop_launch(void);
uint16_t coop_prop_source(uint16_t shot);
void coop_prop_roll(unsigned row, const float pos[3]);
int coop_prop_shared(void);
int coop_break_reload(void);
void coop_request_reload(void);
void coop_bind_prop(unsigned index, const coop_placement *p);
int coop_ignore_prop(uint32_t by);
int coop_hold_fuse(unsigned index);
void coop_prop_hit(unsigned index, float damage, int action, int drop);
int coop_drop_number(const char *name);
int coop_prop_guest(void);
int coop_prop_blast(int source);
int coop_blast_ok(int from, unsigned source);
int coop_replaying(void);
void coop_relay_prop(int sends, int remote, int begin);
void coop_break_reset(void);
void coop_break_left(int id);
void coop_break_frame(void);
int coop_break_intro(int id);
void coop_break_ready(unsigned round);
void coop_break_history(int sends, int past);
void coop_break_receivers(int sends);
int coop_prop_listens(unsigned index, const char *used, int scripted);
int coop_prop_covered(unsigned index);
void coop_break_private(int tag);
void coop_break_trap(int sends);
int coop_relaying(void);
void coop_call(int sends);
void coop_hear_map(int from, int msg, const uint8_t *data, size_t len);

#endif
