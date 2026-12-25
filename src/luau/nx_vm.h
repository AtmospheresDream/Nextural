#ifndef NX_VM_H
#define NX_VM_H

#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#ifdef __cplusplus
extern "C" {
#endif

struct lua_State;
int nx_compare(const void *l, const void *r, size_t n);
int nx_same(const void *l, const void *r, size_t n);
void *nx_copy(void *to, const void *from, size_t n);
double nx_number(const char *s, char **end);
uint32_t nx_hash(const void *data, size_t n);
extern uint32_t nx_walked;
void nx_walked_far(struct lua_State *L);

#ifdef __cplusplus
}
#endif

#ifdef NX_VM_BUILD
#define memcmp nx_compare
#define strtod nx_number
#endif

#ifdef NX_VM_STRINGS
#include "lstring.h"
unsigned int luaS_hash(const char *s, size_t n) { return nx_hash(s, n); }
#define luaS_hash(s, n) luaS_hash(s, n); unsigned int nx_plain_hash(const char *str, size_t len)
#define memcmp nx_same
#endif

#ifdef NX_VM_TABLES
inline void nx_key(void *to, const void *from, size_t n) { memcpy(to, from, n); }
inline void nx_key(unsigned int (&to)[2], const double *from, size_t)
{
    double key = *from == 0 ? 0 : *from;
    to[0] = to[1] = nx_hash(&key, sizeof key);
}
inline void nx_key(unsigned int (&to)[3], const float *from, size_t)
{
    float key[3] = {from[0] == 0 ? 0 : from[0], from[1] == 0 ? 0 : from[1], from[2] == 0 ? 0 : from[2]};
    to[0] = nx_hash(key, sizeof key);
    to[1] = to[2] = 0;
}
#include "ltable.h"
#define memcpy nx_key
#undef gkey
#define gkey(n) (&(++nx_walked, (n))->key)
#endif

#if defined NX_VM_CALLS || defined NX_VM_WALKS
#include "ldo.h"
#define luaD_call(L, func, nresults) (nx_walked_far(L), luaD_call(L, func, nresults))
#endif

#ifdef NX_VM_WALKS
#include "ltable.h"
#define NX_WALK_STEP 4096u
#define nx_walk(L) (nx_walked >= NX_WALK_STEP ? nx_walked_far(L) : (void)0)
#define luaH_get(t, key) (nx_walk(L), luaH_get(t, key))
#define luaH_getstr(t, key) (nx_walk(L), luaH_getstr(t, key))
#define luaH_set(L, t, key) (nx_walk(L), luaH_set(L, t, key))
#endif

#if defined NX_VM_BUILD || defined NX_VM_STRINGS
#define memcpy(to, from, n) (__builtin_constant_p(n) ? __builtin_memcpy(to, from, n) : nx_copy(to, from, n))
#endif

#endif
