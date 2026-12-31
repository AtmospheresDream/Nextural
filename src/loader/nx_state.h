#ifndef NX_STATE_H
#define NX_STATE_H

#include "nx_loader.h"
#include "nx_engine.h"
#define nx_mod_campaign nx_manifest_campaign
#define nx_mod_net nx_manifest_net
#include "../mods/nx_mods.h"
#undef nx_mod_campaign
#undef nx_mod_net
#include "../campaign/nx_campaign.h"
#include "../content/nx_content.h"
#include "../gamedata/nx_gamedata.h"
#include <stdio.h>

#define NX_COUNT(a) (sizeof(a) / sizeof((a)[0]))
#define NX_EPISODE_FILE "nxep.script"
#define NX_FILE_UNUSED 2
#define NX_FILE_FULL 3
typedef struct nx_runtime {
    nx_ctx *ctx;
    char directory[4096];
    nx_mod_set set;
    nx_vfs_index *index;
    nx_registry *registry;
    char hash[65], notice[256], map[241];
    char *episodes;
    size_t episode_bytes;
    int active_slot, restart, host_prompt;
    char warnings[NX_MODS_DISCOVERY_MAX][1024];
    unsigned warned[NX_MODS_DISCOVERY_MAX];
    size_t gameplay_conflicts[NX_MODS_DISCOVERY_MAX];
    char skipped[16][200];
    size_t skipped_count;
    int list_damaged;
    unsigned char *admitted;
    int set_changed, trace_vfs;
    unsigned map_generation;
    int practice;
    int replay;
    nx_luau *host;
    nx_game_api api;
} nx_runtime;

extern nx_runtime nx;
void nx_runs_init(void);
void nx_run_session(int host);
void nx_run_menu(nx_regs *r);
void nx_run_step(nx_regs *r);
void nx_run_finish(nx_regs *r);
void nx_run_prepare(void);
void nx_run_bytes(const char *path, const void *data, size_t len);
void nx_run_start(int restored);
void nx_run_started(void);
void nx_run_poll(void);
void nx_run_leave(const char *reason);
nx_mod_error nx_mod_discover_trace(nx_mod_set *, const char *, int32_t, nx_mod_log_fn, void *, int *);
nx_mod_error nx_mod_active_write_trace(const char *, const nx_mod_active *, int);
nx_mod_record *nx_slot(int slot);
void nx_notice(const char *s);
void nx_warn(int slot, const char *fmt, ...)
#ifdef __GNUC__
    __attribute__((format(printf, 2, 3)))
#endif
    ;
void nx_warn_again(void);
int nx_active_save(const nx_mod_active *active);
void nx_stop_mod(nx_mod_record *m, const char *reason);
int nx_checked_read(const nx_vfs_entry *e, size_t max, unsigned char **buf, size_t *len);
int nx_mod_read(void *ctx, int slot, const char *path, size_t max, unsigned char **buf,
                size_t *len);
int nx_asset_read(const char *path, size_t size, unsigned char **buf, size_t *len);
int nx_map_present(const char *map);
int nx_floor_enter(char *name, size_t cap);
int nx_floor_read(const char *path, unsigned char **buf, size_t *len);
void nx_floor_say(void);
void nx_floor_draw(void);
const char *nx_floor_hash(void);
void nx_floor_changed(void);
void nx_floor_choose(void);
void nx_show_now(const char *s);
void nx_show_text(const char *s);
void nx_floors_free(void);
int nx_vfs_trace_first(const char *path, size_t len, uint8_t hook);
void nx_trace_loose_open(const char *path, const char *mode, int present);
int nx_campaign_branch(int mod, const char *name);
void nx_campaign_map(const char *name);
void nx_campaign_script(void);
void nx_campaign_script_opened(void);
void nx_campaign_menu_ready(void);
int nx_level_runs(void);
int nx_title_scene(const char *map);
nx_save_context nx_save_current(void);
const char *nx_refused_file(const char *path, int writing);
void nx_gamedata_map(void);
int nx_gamedata_beast(const char *name);
int nx_refresh_hash(void);
void nx_conflicts(void);
void nx_conflicts_archives_ready(void);
void nx_check_maps(void);
unsigned nx_base_file(void *ctx, const char *path);
int nx_early_kept(const char *path);
void nx_scripts_scope(void);
void nx_event(nx_luau_event_kind kind, const char *str, double num, int flag);
void nx_scripts_status(void);
int nx_script_stopped(int slot);
void nx_images_release(void);
void nx_title_fit(const char *title, const int32_t screen[2], char out[49]);
void nx_scripts_report(void);
void nx_scripts_keep(void);
int nx_author_index(void);
const char *nx_scripts_again(void);
static inline int nx_author(void) { return nx.ctx && nx.ctx->test_run == NX_RUN_AUTHOR; }
static inline unsigned char nx_lighting(void)
{
    return nx.set.active.lighting ? nx.set.active.lighting : (nx_author() ? 4 : 3);
}
void nx_author_begin(const char *map);
const char *nx_author_floor(const float at[3], float feet[3]);
void nx_author_error(void *ctx, int mod, const char *text, size_t len);
unsigned nx_author_errors(int again);
void nx_store_live(int load);
void nx_slot_written(int slot);
int nx_slot_allowed(int slot);
int nx_slot_floor(int slot);
void nx_slot_stores(int slot);
void nx_store_new_run(int slot);
const nx_luau_net_api *nx_session_api(void);
const char *nx_session_host(const char *bind_ip, const char *public_ip, unsigned port);
char *nx_session_name(void);
int nx_session_limit(int change);
int nx_players_scroll(int back);
const char *nx_session_note(void);
int nx_session_behind(void);
size_t nx_session_players(nx_luau_net_peer *out, size_t cap);
void nx_session_kick(uint32_t id);
uint32_t nx_session_generation(int id);
int nx_session_join(const char *code, int direct);
void nx_session_leave(void);
void nx_session_quit(void);
int nx_session_code(char out[65]);
void nx_session_map(int fresh);
void nx_session_scripts(int open);
void nx_session_next(const char *map);
void nx_campaign_next(const char *map);
int nx_session_waits(void);
int nx_session_over(void);
int nx_session_followed(void);
int nx_session_lobby(void);
void nx_session_idle(void);
void nx_steps_background(void);
void nx_pages_begin(const char *name);
void nx_screen_new(int in_play);
void nx_screen_ours(void);
int nx_gl_has(const char *list, const char *name);
int nx_screen_read(unsigned char **pixels, size_t *capacity, int x, int y, int w, int h);
void nx_screen_report(void);
void nx_screen_text(double left, double top, double wide, double tall);
void nx_coop_draw(void);
void nx_coop_text_seen(double left, double top, double wide, double tall);
int nx_coop_person(uint32_t ent, double *hp);
int nx_coop_making_body(void);
void nx_coop_people_out(void);
void nx_coop_clean_map(void);
int nx_coop_goes_on(void);
int nx_coop_exit_line(char *out, size_t cap);
enum { NX_WAIT_FOR_ALL = 255 };
int nx_coop_patience(int turn);
extern const nx_hook_bind nx_chat_pad;
int nx_chat_enabled(void);
int nx_chat_muted(int id);
void nx_chat_mute(int id, int on);
int nx_chat_toggle(void);
int nx_chat_begin(int key);
int nx_chat_typing(void);
void nx_chat_edit(int ch);
void nx_chat_scroll(int older);
void nx_chat_reset(void);
int nx_session_state(void);
int nx_session_bans(char names[][96], int indices[], int start, int cap);
int nx_session_unban(int index);
int nx_map_allowed(const char *name);
#define NX_FIRST_MAP "e1m1"
int nx_file_read(const char *path, size_t cap, unsigned char **data, size_t *len);
size_t nx_file_head(const char *path, void *out, size_t cap);
int nx_file_write(const char *path, const void *data, size_t len, int append);
void *nx_file_create(const char *path);
int nx_file_private(const char *path, const void *data, size_t len);
extern const nx_save_io nx_file_io;

static inline int nx_file_publish(const char *path, const void *data, size_t len)
{
    const nx_save_io *io = &nx_file_io;
    char temp[NX_VFS_PATH_MAX + sizeof ".tmp"];
    int n = snprintf(temp, sizeof temp, "%s.tmp", path);
    if (n < 0 || (size_t)n >= sizeof temp || !io->remove_file(io->ctx, temp))
        return 0;
    if (io->write_temp(io->ctx, temp, data, len) && io->replace_file(io->ctx, temp, path))
        return 1;
    io->remove_file(io->ctx, temp);
    return 0;
}

size_t nx_settings_text(char *out, size_t cap);
int nx_file_unlinked(const char *path);
uint64_t nx_file_stamp(const char *path);
int nx_file_missing(const char *path);
void *nx_file_lock(const char *path);
void nx_file_unlock(void *lock);
int nx_loose_writable(const char *path);
int nx_save_reachable(const char *path);
int nx_slot_path(int slot, char out[241]);
void nx_room_reset(void);
extern uint64_t nx_start_check_us, nx_map_check_us;
uint64_t nx_room_needed(const char *path, const unsigned char *data, size_t len);
int nx_room_for(const char *path, uint64_t bytes);
int nx_room_take(const char *path, uint64_t bytes, int lasts);
int nx_archive_read(const char *path, unsigned char **buf, size_t *len);
#ifdef _WIN32
void nx_test_run_open(void);
void nx_test_run_menu(void);
void nx_test_run_frame(void);
void nx_test_run_idle(void);
void nx_textures_refresh(void);
void nx_early_refresh(void);
void *nx_save_open(nx_fn orig, const char *path, const char *mode, int share);
#endif
#endif
