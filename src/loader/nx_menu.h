#ifndef NX_MENU_H
#define NX_MENU_H
#include "nx_state.h"

nx_mod_set *nx_menu_set(void);
int nx_menu_scan(void);
void nx_menu_joined(void);
void nx_menu_offer(void);
int nx_menu_visit_escape(void);
void nx_menu_changed(void);
int nx_menu_pending(void);
size_t nx_menu_order(size_t out[NX_MODS_DISCOVERY_MAX]);
int nx_menu_listed(const char *folder);
int nx_menu_switch(const char *folder, int on);
int nx_menu_enabled(size_t record);
int nx_menu_missing(size_t listed);
int nx_menu_ready(const char *folder);
int nx_menu_toggle(size_t record);
void nx_menu_forget(void);
int nx_menu_move(size_t record, int direction);
void nx_match_moved(void);
int nx_menu_level(const char *map);
int nx_menu_start(const char *map, int skill);
int nx_campaign_title(char out[64]);
typedef struct {
    int number;
    uint64_t stamp;
    char title[40], when[24], skill[24];
} nx_menu_slot;
size_t nx_menu_slots(nx_save_context context, nx_menu_slot *out, size_t cap);
void nx_menu_describe(nx_save_context context, nx_menu_slot *slot);
int nx_menu_load(nx_save_context context, int slot);

#endif
