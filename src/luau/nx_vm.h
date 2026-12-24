#ifndef NX_VM_H
#define NX_VM_H

#include <stdlib.h>
#include <string.h>

#ifdef __cplusplus
extern "C" {
#endif

int nx_compare(const void *l, const void *r, size_t n);
double nx_number(const char *s, char **end);

#ifdef __cplusplus
}
#endif

#ifdef NX_VM_BUILD
#define memcmp nx_compare
#define strtod nx_number
#endif

#endif
