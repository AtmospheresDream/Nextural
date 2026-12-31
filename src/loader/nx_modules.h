#ifndef NX_MODULES_H
#define NX_MODULES_H

#include <stddef.h>
#include <stdint.h>
#include <wchar.h>

#include "nx_addr.h"

#ifdef __cplusplus
extern "C" {
#endif

typedef enum nx_mode {
    NX_MODE_VANILLA = 0,
    NX_MODE_MENU_ONLY,
    NX_MODE_MODDED
} nx_mode;

typedef struct nx_regs {
    uint32_t eflags, edi, esi, ebp, esp, ebx, edx, ecx, eax;
} nx_regs;

static inline uint32_t *nx_stack(const nx_regs *r)
{
    return (uint32_t *)(uintptr_t)r->esp;
}

#define NX_CUSTOM_STR28 "ecx=size_out,stack=str28,pop=28"
#define NX_GSTR_SIZE 28
#define NX_GSTR_INLINE 15

typedef void (*nx_fn)(void);
typedef void (*nx_notify_fn)(nx_regs *r);
typedef uint32_t (*nx_str28_fn)(uint32_t *size_out, void *str);

typedef struct nx_hook_bind {
    const char *id;
    nx_conv conv;
    const char *custom;
    nx_fn handler;
    nx_fn *orig;
} nx_hook_bind;

enum { NX_RUN_TOOL = 1, NX_RUN_AUTHOR };

typedef struct nx_ctx {
    nx_mode mode;
    int tainted;
    int safe_mode;
    int unsupported;
    int ach_hooks_missing;
    const char *notice;
    unsigned enabled_mods;
    uint32_t build;
    const nx_addr_table *table;
    const wchar_t *game_dir;
    const wchar_t *mods_dir;
    int in_level;
    int test_run;
    int visiting;
} nx_ctx;

typedef struct nx_module {
    const char *name;
    const nx_hook_bind *binds;
    size_t nbinds;
    int (*init)(nx_ctx *ctx);
    void (*frame)(nx_ctx *ctx, int in_map);
    void (*shutdown)(nx_ctx *ctx);
} nx_module;

extern const nx_module nx_mod_mods;
extern const nx_module nx_mod_vfs;
extern const nx_module nx_mod_filter;
extern const nx_module nx_mod_campaign;
extern const nx_module nx_mod_gamedata;
extern const nx_module nx_mod_menu;
extern const nx_module nx_mod_luau;
extern const nx_module nx_mod_net;
extern const nx_module nx_mod_online;

void nx_log(const char *fmt, ...)
#ifdef __GNUC__
    __attribute__((format(printf, 1, 2)))
#endif
    ;
int nx_hook_ok(const char *id);
uint32_t nx_addr_of(const char *id);
int nx_game_call(const char *id, const uint32_t *args, unsigned n, uint64_t *ret);
int nx_call_special(const char *id, const char *convention, const uint32_t *args, unsigned n,
                    uint32_t *ret);
int nx_main_thread(void);
void nx_menu_presented(void);
void nx_write_lock(void);
void nx_write_unlock(void);
void nx_read_lock(void);
void nx_read_unlock(void);
void *nx_game_buffer(const void *data, uint32_t len);
long nx_gstr_read(const void *str, char *out, size_t cap);
int nx_gstr_make(void *str, const char *s, uint32_t len);
void nx_gstr_free(void *str);
uint32_t nx_str28_call(nx_fn orig, uint32_t *size_out, const void *str);

#ifdef __cplusplus
}
#endif

#endif
