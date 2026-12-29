#ifndef PRETEND_H
#define PRETEND_H

#include "../../src/net/steam_types.h"

#ifdef __cplusplus
extern "C" {
#endif

int pretend_start(void);
uint64_t pretend_self(void);
void pretend_end(void);
int pretend_fault(const char *name);
void pretend_wrong(const char *what);
void pretend_access(void);
int pretend_network(nxs_network *out);
int pretend_login(void);
int pretend_logged(nxs_login *out);
int pretend_name_known(nxs_identity *who);
void pretend_pump(void);
int pretend_set(int value, int scope, int type, const void *arg);
int pretend_get(int value, int scope, int *type, void *out, size_t *size);
const char *pretend_name(int value);
int pretend_send(const nxs_identity *to, const void *data, uint32_t size, int flags, int channel);
int pretend_take(int channel, nxs_message **out, int most);
int pretend_accept(const nxs_identity *who);
int pretend_close(const nxs_identity *who);
int pretend_info(const nxs_identity *who, nxs_info *info, nxs_quick *quick);

#ifdef __cplusplus
}
#endif

#endif
