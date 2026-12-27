#ifndef NX_MOD_COOP_H
#define NX_MOD_COOP_H

#include "../net/nx_net.h"
#include "../luau/nx_game_api.h"

int nx_coop_messages(nx_net *session, int slot);
int nx_coop_define(nx_net *session, int slot);
void nx_coop_round(void);
void nx_coop_left(int peer);
void nx_coop_log(void);
void nx_coop_say(const char *text);
int nx_coop_down(int peer);
int nx_coop_peer(void *ctx, nx_game_ent ent);
void nx_coop_set_down(void *ctx, int mod, int on);
void nx_coop_reset_down(void);
int nx_coop_follows(void);
void nx_coop_moves(int away);
int nx_coop_ordinary(const char *kind);
void nx_coop_message(int from, int msg, const nx_net_value *v, int n);
void nx_coop_frame(nx_net *session, int tick, int same_map);

#endif
