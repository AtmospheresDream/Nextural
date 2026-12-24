#ifndef NX_REPLICA_H
#define NX_REPLICA_H
#include "../net/nx_net.h"
void nx_replica_spawn(void *ctx, int mod, int id, const char *kind, unsigned fields,
                      const nx_net_entity *value);
void nx_replica_update(void *ctx, int id, unsigned fields, const nx_net_entity *value);
void nx_replica_remove(void *ctx, int id);
void nx_replica_reset(void);
void nx_replica_step(int spawn);
#endif
