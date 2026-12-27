#ifndef NX_ENGINE_GAMEDATA_H
#define NX_ENGINE_GAMEDATA_H

#include <stdint.h>

typedef void (*nx_beast_override)(const char *class_name, const char *source, float *hp,
                                  float *starting_hp, float *base_damage);
int nx_engine_beast_ready(int damage);
void *nx_engine_gd_global(uint32_t address, uint32_t size, int write);
void nx_engine_after_bind(void (*fn)(void));
void nx_engine_beast_overrides(nx_beast_override fn);
void nx_gamedata_spawned(uint32_t ptr, uint32_t caller, uint32_t placement);
double nx_gamedata_ratio(const char *name);

#endif
