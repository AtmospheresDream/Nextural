#ifndef MOD_ONLINE_H
#define MOD_ONLINE_H

#include "../net/nx_net.h"
#include "../online/nx_proof.h"

enum { NX_MET_MAX = 30 };

typedef struct nx_met {
    int64_t when;
    nx_player who;
    uint64_t person;
    int known;
} nx_met;

const nx_met *nx_players_met(size_t *count);
void nx_players_forget(void);
size_t nx_session_people(nx_net_peer *out, size_t cap);
const char *nx_name_of(int id, int *signed_in);
void nx_session_say(const char *text);

#endif
