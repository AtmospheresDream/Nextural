#include "nx_loader.h"

#include <string.h>

int nx_decide_early(int nomods, int build_known, int menu_ok, int lock_present, int core_ok,
                    nx_reason *why)
{
    nx_reason r = NX_R_CONTINUE;
    int mode = -1;
    if (nomods) {
        r = NX_R_NOMODS;
        mode = NX_MODE_VANILLA;
    } else if (!build_known) {
        r = NX_R_UNKNOWN_BUILD;
        mode = NX_MODE_VANILLA;
    } else if (!menu_ok) {
        r = NX_R_MENU_HOOKS;
        mode = NX_MODE_VANILLA;
    } else if (lock_present) {
        r = NX_R_SAFE_MODE;
        mode = NX_MODE_MENU_ONLY;
    } else if (!core_ok) {
        r = NX_R_CORE_HOOKS;
        mode = NX_MODE_MENU_ONLY;
    }
    if (why)
        *why = r;
    return mode;
}

nx_mode nx_decide_late(unsigned enabled, int lock_written, nx_reason *why)
{
    nx_reason r = NX_R_MODS_ACTIVE;
    nx_mode m = NX_MODE_MODDED;
    if (enabled == 0) {
        r = NX_R_NO_MODS;
        m = NX_MODE_MENU_ONLY;
    } else if (!lock_written) {
        r = NX_R_LOCK_FAILED;
        m = NX_MODE_MENU_ONLY;
    }
    if (why)
        *why = r;
    return m;
}

const char *nx_reason_text(nx_reason r)
{
    switch (r) {
    case NX_R_CONTINUE: return "continue";
    case NX_R_NOMODS: return "-nomods on the command line";
    case NX_R_UNKNOWN_BUILD: return "unknown game build";
    case NX_R_MENU_HOOKS: return "menu hooks failed verification";
    case NX_R_SAFE_MODE: return "safe mode: previous start crashed while loading mods";
    case NX_R_CORE_HOOKS: return "core hooks failed verification";
    case NX_R_NO_MODS: return "no enabled mod";
    case NX_R_LOCK_FAILED: return "could not write mods/startup.lock";
    case NX_R_MODS_ACTIVE: return "mods active";
    case NX_R_ERROR: return "loader error";
    }
    return "?";
}

const char *nx_mode_name(nx_mode m)
{
    switch (m) {
    case NX_MODE_VANILLA: return "vanilla";
    case NX_MODE_MENU_ONLY: return "menu-only";
    case NX_MODE_MODDED: return "modded";
    }
    return "?";
}

int nx_proxy_forwards(nx_export e, int tainted)
{
    if (e == NX_EXP_START || e == NX_EXP_STOP)
        return 1;
    if (e == NX_EXP_ACH || e == NX_EXP_DELACH || e == NX_EXP_RESET)
        return !tainted;
    return 0;
}

void nx_sanitize_name(const char *in, char out[NX_ACH_NAME_MAX + 1])
{
    size_t i;
    if (!in) {
        memcpy(out, "(null)", 7);
        return;
    }
    for (i = 0; i < NX_ACH_NAME_MAX && in[i]; i++) {
        unsigned char c = (unsigned char)in[i];
        out[i] = (char)(c >= 0x20 && c < 0x7F ? c : '?');
    }
    out[i] = 0;
}

static int lower16(uint16_t c)
{
    return c >= 'A' && c <= 'Z' ? c + 32 : c;
}

static int cmdline_flag(const uint16_t *cl, const char *flag)
{
    size_t len = strlen(flag);
    int argi = 0;
    if (!cl)
        return 0;
    for (;;) {
        size_t n = 0;
        int quoted = 0, match = 1;
        while (*cl == ' ' || *cl == '\t')
            cl++;
        if (!*cl)
            return 0;
        while (*cl && (quoted || (*cl != ' ' && *cl != '\t'))) {
            if (*cl == '"') {
                quoted = !quoted;
            } else {
                if (n >= len || lower16(*cl) != flag[n])
                    match = 0;
                n++;
            }
            cl++;
        }
        if (argi > 0 && match && n == len)
            return 1;
        argi++;
    }
}

int nx_cmdline_has_nomods(const uint16_t *cl)
{
    return cmdline_flag(cl, "-nomods");
}

int nx_cmdline_fullworld(const uint16_t *cl)
{
    return cmdline_flag(cl, "-fullworld");
}

int nx_bind_check(const nx_addr_entry *e, nx_conv conv, const char *custom, const char **why)
{
    const char *w = NULL;
    if (e->kind != NX_K_DETOUR)
        w = "entry is not a detour";
    else if (e->steal < NX_STEAL_MIN || e->steal > NX_STEAL_MAX || e->check_len < e->steal ||
             e->check_addr != e->addr)
        w = "steal length not covered by the check";
    else if (conv == NX_CONV_NOTIFY)
        w = NULL;
    else if (conv == NX_CONV_NOOP)
        w = nx_noop_pop(e) < 0 ? "no generated no-op for this convention" : NULL;
    else if (conv != (nx_conv)e->conv)
        w = "handler convention differs from the table";
    else if (conv == NX_CONV_CUSTOM && (!custom || !e->custom || strcmp(custom, e->custom) != 0))
        w = "custom convention differs from the table";
    else if (conv == NX_CONV_CUSTOM && !nx_custom_known(custom))
        w = "custom convention without a hand-written thunk";
    else if (conv != NX_CONV_CDECL && conv != NX_CONV_STDCALL && conv != NX_CONV_THISCALL &&
             conv != NX_CONV_FASTCALL && conv != NX_CONV_CUSTOM)
        w = "unknown convention";
    if (why)
        *why = w;
    return w == NULL;
}

int nx_bind_allowed(nx_mode mode, const char *id)
{
    if (mode == NX_MODE_MODDED)
        return 1;
    if (mode == NX_MODE_MENU_ONLY)
        return !strncmp(id, "menu.", 5) || !strcmp(id, "input.text") ||
               !strcmp(id, "save.path") || !strcmp(id, "save.written");
    return 0;
}

int nx_noop_pop(const nx_addr_entry *e)
{
    unsigned a = e->arg_bytes;
    if (a % 4 != 0 || a > NX_ARG_BYTES_MAX)
        return -1;
    switch (e->conv) {
    case NX_CONV_CDECL: return 0;
    case NX_CONV_STDCALL: return (int)a;
    case NX_CONV_THISCALL: return a >= 4 ? (int)(a - 4) : -1;
    case NX_CONV_FASTCALL: return a >= 8 ? (int)(a - 8) : 0;
    default: return -1;
    }
}

unsigned nx_call_regs(nx_conv conv, unsigned n)
{
    if (conv == NX_CONV_THISCALL)
        return n < 1 ? n : 1;
    if (conv == NX_CONV_FASTCALL)
        return n < 2 ? n : 2;
    return 0;
}

int nx_call_check(const nx_addr_entry *e, unsigned n, const char **why)
{
    const char *w = NULL;
    if (e->kind != NX_K_CALL)
        w = "entry is not a call";
    else if (e->conv == NX_CONV_CUSTOM)
        w = "custom convention without a hand-written call thunk";
    else if (e->conv != NX_CONV_CDECL && e->conv != NX_CONV_STDCALL &&
             e->conv != NX_CONV_THISCALL && e->conv != NX_CONV_FASTCALL)
        w = "unknown convention";
    else if (n > NX_ARG_BYTES_MAX / 4 || n * 4u != e->arg_bytes)
        w = "argument count differs from the table";
    else if (e->conv == NX_CONV_THISCALL && n < 1)
        w = "thiscall without this";
    if (why)
        *why = w;
    return w == NULL;
}

int nx_custom_known(const char *custom)
{
    return custom && (!strcmp(custom, NX_CUSTOM_STR28) || !strcmp(custom, "eax=item"));
}

int nx_gstr_view(const uint8_t obj[NX_GSTR_SIZE], uint32_t *len, uint32_t *heap)
{
    uint32_t n = (uint32_t)obj[20] | (uint32_t)obj[21] << 8 | (uint32_t)obj[22] << 16 |
                 (uint32_t)obj[23] << 24;
    uint32_t cap = (uint32_t)obj[24] | (uint32_t)obj[25] << 8 | (uint32_t)obj[26] << 16 |
                   (uint32_t)obj[27] << 24;
    uint32_t p = (uint32_t)obj[4] | (uint32_t)obj[5] << 8 | (uint32_t)obj[6] << 16 |
                 (uint32_t)obj[7] << 24;
    *len = 0;
    *heap = 0;
    if (cap < NX_GSTR_INLINE || n > cap)
        return -1;
    if (cap == NX_GSTR_INLINE) {
        *len = n;
        return 0;
    }
    if (p == 0 || (uint64_t)p + n + 1 > UINT64_C(0x100000000))
        return -1;
    *len = n;
    *heap = p;
    return 1;
}
