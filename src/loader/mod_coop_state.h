#ifndef NX_MOD_COOP_STATE_H
#define NX_MOD_COOP_STATE_H

#define NX_LUAU_NET_NAMESPACED
#include "nx_state.h"
#include "engine_gamedata.h"
#include "mod_coop_wire.h"
#include "mod_coop_rows.h"
#include "mod_coop_time.h"
#include "mod_coop.h"
#include <math.h>
#include <string.h>

enum { SLICES = 15, FRESH_MS = 1500, STROKE = 15 };
enum { WAIT_FOR_PLACE = 1, PLACE_SEQUENCE = 2 };
enum { STILL = 1, UP = 2, STUCK = 4, HELD = 59 };
#define LIFT "xVator"
#define ELBOW 56.0f

typedef struct {
    float pos[3], shown[3], track_at[3], glide[3], yaw, pitch, speed, rise, lying, tall, press;
    unsigned flags, load, hp, gun, hits, hurt, known, flash, stroke, lift, shown_lift;
    uint64_t heard, spoke;
    uint32_t mood;
    nx_game_ent body, carrier;
    int ready, fell, ntold, air, proof;
    unsigned confirm;
    coop_clock clock;
    coop_track track;
    coop_told told[COOP_KNOWN];
    double told_at[COOP_KNOWN], then;
} person;

enum { CHAT_HISTORY = 10, CHAT_RECENT = 6, LIST_ROWS = 6 };

typedef struct {
    int id;
    uint64_t at;
    char name[NX_NET_PEER_NAME_MAX + 1], text[COOP_CHAT_MAX + 1];
} coop_chat_line;

typedef struct {
    uint64_t at;
    unsigned targets;
    uint8_t data[COOP_CHAT_BYTES];
} coop_chat_out;

typedef struct {
    int key, typing, count, hinted, offset, older;
    uint64_t hint_at, typed_at;
    char draft[COOP_CHAT_MAX + 1];
    coop_chat_line lines[CHAT_HISTORY];
    coop_chat_rate rate[NX_NET_PEERS_MAX + 1];
    coop_chat_out out[COOP_CHAT_BURST * NX_NET_PEERS_MAX];
    size_t pending;
} coop_chat;

typedef struct {
    nx_net *net;
    int wire, joined, level_end, idle, moves, down, count, scroll;
    unsigned ticks, loads, round, ready_at;
    unsigned placing, asked_at;
    uint64_t pressed_at;
    double now, then;
    int32_t *finish;
    coop_clock host;
    coop_chat chat;
} coop_session;

extern coop_session coop;
extern person people[NX_NET_PEERS_MAX + 1];

void coop_chat_frame(int same_map);
void coop_chat_left(int id);
void coop_hear_chat(int from, const uint8_t *in, size_t len);

int coop_listed(const char *kind, const char *const *list, size_t n);
int coop_me(void);
int coop_here(int id);
int coop_same_ent(nx_game_ent a, nx_game_ent b);
float coop_apart(const float a[3], const float b[3]);
int coop_local_player(nx_actor *out);

uint32_t coop_mood(int id);
uint32_t coop_colour(int id);
int coop_is_body(nx_game_ent ent);
uint32_t coop_person_ent(int id);
int coop_person_of(uint32_t ent);
void coop_drop_body(person *p);
void coop_hear_people(int from, const uint8_t *in, size_t len);
void coop_touched(int id, float damage, uint32_t by);
void coop_pushed(int id, float x, float y, float z);
void coop_share_people(int same_map);
void coop_share_loading(void);
void coop_text_left(int id);
const char *coop_name_of(int id);
void coop_news_round(void);
void coop_say_ended(const char *name);
void coop_pressed(int id);
void coop_exit(int id, int how);
void coop_exit_frame(int tick);
int coop_exit_introduce(int id);
void coop_exit_ready(void);
void coop_exit_left(int id);
void coop_exit_reset(void);
void coop_exit_alone(void);
int coop_at_exit(void);
int coop_holds_exit(void);
void coop_hear_end(int from, const nx_net_value *v);
void coop_show_people(int same_map);
double coop_show_time(int id);

struct nx_body_shot;
void coop_break_shot(const coop_fired *f);
void coop_fired_shot(const struct nx_body_shot *b);
enum { COOP_MESSAGE = 1000 };
void coop_send_people(uint8_t *out, size_t len, const nx_net_peer *peers, int n);
int coop_queued(void);
int coop_sight(const float a[3], const float b[3]);
void coop_hear_shots(int from, const uint8_t *in, size_t len, double sent);
void coop_show_shots(void);
void coop_shots_reset(void);
void coop_shots_left(int id);
void coop_charges_left(int id);
void coop_charges_changed(int id, unsigned load, int down);
void coop_charges_reset(void);
void coop_charges_frame(void);
void coop_charge_hear(const coop_page *p, const uint8_t *b);
int coop_shot_paid(int who, int weight);
void coop_shot_lives(int who, int weight, nx_game_ent ent);

int coop_monster(const char *kind);
void coop_beasts_reset(void);
void coop_beasts_release(void);
void coop_beasts_unmet(int id);
void coop_beasts_left(int id);
void coop_enter_round(unsigned round);
void coop_share_beasts(void);
int coop_introduce_beasts(int id);
void coop_strike(int from, const uint8_t *data, size_t len);
void coop_heard(int from, const nx_net_value *v);
void coop_meet(const uint8_t *data, size_t len);
void coop_hear_beasts(const uint8_t *data, size_t len);
void coop_hear_ends(const uint8_t *data, size_t len);
void coop_hear_acts(const uint8_t *data, size_t len);
void coop_hear_touches(const uint8_t *data, size_t len);
void coop_follow_beasts(void);
int coop_beast_number(nx_game_ent ent);

int coop_usable(const char *kind);
int coop_mover(const char *kind);
int coop_door(const char *kind);
void coop_doors_reset(void);
void coop_doors_release(void);
void coop_doors_left(int id);
void coop_uses_restart(int id);
void coop_uses_recall(void);
void coop_uses_introduce(int id);
void coop_doors_frame(void);
void coop_pad_seen(const nx_actor *actor);
void coop_tell_ride(const nx_actor *a);
void coop_hear_use(int from, const nx_net_value *v);
void coop_hear_ride(int from, const nx_net_value *v);

int coop_carrier(const char *kind);
uint32_t coop_mark(const char *kind, const float start[3]);
void coop_lift_seen(const nx_actor *a);
void coop_lifts_left(int id);
int coop_hear_lift(int from, const float start[3], float frame, int state);
void coop_lifts_frame(void);
int coop_lift_hangs(void);
void coop_lifts_reset(void);

#ifdef NX_COOP_RECORD
void coop_record(void);
#endif

#endif
