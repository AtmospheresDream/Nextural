#ifndef NX_MOD_COOP_ROWS_H
#define NX_MOD_COOP_ROWS_H

#include "mod_coop_breakables.h"

enum { CHARGE_NEW = 1, CHARGE_SETTLE, CHARGE_RETURN, CHARGE_CLEAR, CHARGE_BLAST, CHARGE_ACTIVE, CHARGE_MOVE, COOP_CHARGES = 32 };
enum { COOP_NONE = UINT16_MAX, COOP_BIRTH = 4096, COOP_HEADER = 21 };

typedef struct {
    nx_game_ent ent;
    char original[65], resolved[65], name[65];
    float start[3];
    uint32_t skill;
    int32_t tag;
    uint16_t roots;
    uint8_t kind, seen, removed, granted, own;
} coop_row;

typedef struct {
    uint8_t lights[128][6];
    size_t (*light_page)(uint8_t *, unsigned);
    void (*read_lights)(const uint8_t *, uint32_t);
    coop_row at[COOP_ROWS];
    uint16_t count;
    uint8_t valid, failed, restored, digest[32], gone[COOP_BITS];
    uint16_t (*find)(nx_game_ent);
    uint32_t charges[COOP_CHARGES];
    uint32_t (*arm)(uint32_t, nx_game_ent *, float *);
    int (*finish)(void);
    int (*restore)(void);
} coop_layout;

extern coop_layout placements;
extern void (*coop_row_log)(const char *, unsigned, unsigned, unsigned, int);
void coop_charge_start(uint32_t ptr, const float pos[3], const float speed[3]);
void coop_charge_bound(uint32_t ptr, nx_game_ent ent);
uint16_t coop_charge_result(uint32_t ptr, int how, const float pos[3]);
void coop_charge_draw(int who, void (*draw)(const float *, unsigned));
void nx_coop_rules(int playing);
void nx_rows_begin(void);
void nx_rows_asset(const char *path, const void *bytes, size_t len);
void nx_rows_loaded(int slot);
void nx_rows_written(int slot);
uint16_t coop_row_of(nx_game_ent ent);
int coop_actor_at(unsigned index, nx_actor *a);
int coop_exact(int id);
int coop_prove(int id);
void coop_rows_frame(void);
void coop_rows_left(int id);
void coop_rows_reset(void);
int coop_rows_hear(int from, const coop_page *page, const uint8_t *payload);
int coop_page_start(uint8_t *data, int to, int op);

#endif
