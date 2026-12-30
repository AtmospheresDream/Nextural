#ifndef NX_LOADER_H
#define NX_LOADER_H

#include <stddef.h>
#include <stdint.h>

#include "nx_addr.h"
#include "nx_modules.h"

#define NX_LOG_MAX (1024u * 1024u)
#define NX_LOGS_OLD 9
#define NX_LOG_LINE 1024
#define NX_ACH_NAME_MAX 64
#define NX_MAX_DETOURS 512

typedef enum nx_reason {
    NX_R_CONTINUE = 0,
    NX_R_NOMODS,
    NX_R_UNKNOWN_BUILD,
    NX_R_MENU_HOOKS,
    NX_R_SAFE_MODE,
    NX_R_CORE_HOOKS,
    NX_R_NO_MODS,
    NX_R_LOCK_FAILED,
    NX_R_MODS_ACTIVE,
    NX_R_ERROR
} nx_reason;

typedef enum nx_export {
    NX_EXP_START = 0,
    NX_EXP_STOP,
    NX_EXP_ACH,
    NX_EXP_DELACH,
    NX_EXP_RESET,
    NX_EXP_COUNT
} nx_export;

#define NX_MSG_SAFE_MODE \
    "The game crashed while loading mods, so they are off now. Mods marked [on] load again next time."
#define NX_MSG_READ_ONLY \
    "Mods are off: the mods folder cannot be written. Allow writing, or close the other running game."
#define NX_MSG_LINKED \
    "Mods are off: the mods folder is a link to another place. Put a real folder there, then start again."
#define NX_MSG_NO_LOG \
    "Mods are off: all four log names are taken. Free mods/loader.log or one of loader-2.log to loader-4.log."
#define NX_MSG_LOCK_STAYS \
    "Mods are off: mods/startup.lock is in the way or cannot be written. Delete it, then start again."
#define NX_MSG_UNSUPPORTED "This game build is not fully supported"
#define NX_MSG_ALONE "Multiplayer is off while you test your map."

int nx_decide_early(int nomods, int build_known, int menu_ok, int lock_present, int core_ok,
                    nx_reason *why);
nx_mode nx_decide_late(unsigned enabled, int lock_written, nx_reason *why);
const char *nx_reason_text(nx_reason r);
const char *nx_mode_name(nx_mode m);

int nx_proxy_forwards(nx_export e, int tainted);
void nx_sanitize_name(const char *in, char out[NX_ACH_NAME_MAX + 1]);
int nx_cmdline_has_nomods(const uint16_t *cl);
int nx_cmdline_fullworld(const uint16_t *cl);

int nx_bind_check(const nx_addr_entry *e, nx_conv conv, const char *custom, const char **why);
int nx_bind_allowed(nx_mode mode, const char *id);
int nx_noop_pop(const nx_addr_entry *e);
int nx_call_check(const nx_addr_entry *e, unsigned n, const char **why);
unsigned nx_call_regs(nx_conv conv, unsigned n);
int nx_custom_known(const char *custom);
int nx_gstr_view(const uint8_t obj[NX_GSTR_SIZE], uint32_t *len, uint32_t *heap);
int nx_write_code(uint8_t *dst, const uint8_t *src, size_t n);

#ifdef _WIN32
typedef struct nx_detour {
    uint8_t *target;
    uint8_t len;
    uint8_t saved[NX_STEAL_MAX];
    uint8_t patch[NX_STEAL_MAX];
    void *tramp;
} nx_detour;

int nx_detour_install(nx_detour *d, void *target, unsigned steal, nx_fn handler,
                      nx_notify_fn notify, nx_fn *tramp);
int nx_detour_remove(nx_detour *d);
nx_fn nx_thunk_noop(unsigned pop);
nx_fn nx_thunk_custom(const char *custom, nx_fn handler);
int nx_mem_readable(const void *p, uint32_t len);
uint64_t nx_call_str28_raw(nx_fn fn, uint32_t *size_out, const void *str);
int nx_mem_hash(uint32_t addr, uint32_t len, uint8_t out[32]);
uint64_t nx_call_raw(nx_fn fn, unsigned nreg, const uint32_t *args, unsigned n);

void nx_startup(void);
void nx_shutdown(void);
int nx_tainted(void);
int nx_test_running(void);
#endif

#endif
