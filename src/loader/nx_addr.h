#ifndef NX_ADDR_H
#define NX_ADDR_H

#include <stddef.h>
#include <stdint.h>

#define NX_STEAL_MIN 5
#define NX_STEAL_MAX 32
#define NX_CHECK_MAX 4096
#define NX_ARG_BYTES_MAX 256

typedef enum nx_kind {
    NX_K_DETOUR = 1,
    NX_K_CALL,
    NX_K_FIELD,
    NX_K_DATA,
    NX_K_GD
} nx_kind;

typedef enum nx_conv {
    NX_CONV_NONE = 0,
    NX_CONV_CDECL,
    NX_CONV_STDCALL,
    NX_CONV_THISCALL,
    NX_CONV_FASTCALL,
    NX_CONV_CUSTOM,
    NX_CONV_NOTIFY,
    NX_CONV_NOOP
} nx_conv;

typedef enum nx_type {
    NX_T_NONE = 0,
    NX_T_I32,
    NX_T_U32,
    NX_T_F32,
    NX_T_F64,
    NX_T_PTR,
    NX_T_VEC3F,
    NX_T_CSTR,
    NX_T_GSTR,
    NX_T_U8
} nx_type;

typedef struct nx_addr_entry {
    const char *id;
    uint8_t kind;
    uint8_t conv;
    uint8_t type;
    uint8_t writable;
    const char *custom;
    uint32_t addr;
    uint32_t check_addr;
    uint32_t check_len;
    uint16_t arg_bytes;
    uint16_t steal;
    uint32_t type_len;
    double min;
    double max;
    uint8_t check[32];
} nx_addr_entry;

typedef struct nx_addr_table {
    const char *name;
    uint32_t build;
    uint8_t exe_sha256[32];
    const nx_addr_entry *entries;
    size_t n;
} nx_addr_table;

extern const nx_addr_table nx_addr_tables[];
extern const size_t nx_addr_ntables;

typedef int (*nx_hash_fn)(uint32_t addr, uint32_t len, uint8_t out[32]);

const nx_addr_table *nx_addr_find(const nx_addr_table *tabs, size_t n, const uint8_t hash[32]);
long nx_addr_index(const nx_addr_table *t, const char *id);
size_t nx_addr_verify(const nx_addr_table *t, nx_hash_fn hash, uint8_t *ok);
int nx_addr_core_ok(const nx_addr_table *t, const uint8_t *ok);
int nx_addr_menu_ok(const nx_addr_table *t, const uint8_t *ok);

#endif
