#ifndef MOD_MATCH_H
#define MOD_MATCH_H

#include "../common/nx_sha256.h"
#include "../net/nx_net.h"

void nx_match_tag(const int *slots, int n, uint8_t clash[NX_NET_TAG_LEN]);
void nx_match_name(char out[NX_NET_TITLE_MAX + 1], const char *title);
void nx_match_clear(void);
enum { NX_MATCH_UPDATE = 1, NX_MATCH_GET = 2, NX_MATCH_CHANGE = 4, NX_MATCH_RESTART = 8 };
void nx_match_refresh(void);
unsigned nx_match_todo(void);
void nx_match_mods(const nx_net_about *host, int listed, int total);
void nx_match_sequence(const uint8_t *order, int count);
int nx_match_blocked(void);
void nx_match_order(const int *slots, int n);
int nx_match_lines(void);
const char *nx_match_line(int i);
int nx_match_takes(void);
int nx_match_partial(void);
char *nx_match_prepare(void);
size_t nx_match_snapshot(unsigned char *out, const char *order);
int nx_match_restore(const unsigned char *saved, size_t len);
int nx_match_take(const char *text);
int nx_match_kept(void);
int nx_match_back(void);

int nx_gamedata_has(int slot);
void nx_gamedata_outcome(const int *slots, size_t n, nx_sha256_ctx *hash);

#endif
