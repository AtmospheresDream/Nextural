#ifndef NX_GAMEDATA_H
#define NX_GAMEDATA_H
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>

#define NX_GD_FILE_MAX (256u * 1024u)
#define NX_GD_FILES_MAX 16u
#define NX_GD_LINES_MAX 10000u
#define NX_GD_DROPS_MAX 8u
#define NX_GD_SCHEMA_MAX 4096u
#define NX_GD_MODS_MAX 1024u

typedef enum { NX_GD_I32, NX_GD_F32, NX_GD_BOOL, NX_GD_DROPS } nx_gd_type;
typedef struct { char item[49]; double chance; } nx_gd_drop;
typedef struct {
    double number;
    size_t drop_count;
    nx_gd_drop drops[NX_GD_DROPS_MAX];
} nx_gd_value;
typedef struct {
    const char *section, *key;
    nx_gd_type type;
    double min, max;
    nx_gd_value vanilla;
    uint32_t hook_id;
} nx_gd_row;
typedef struct { const unsigned char *bytes; size_t len; } nx_gd_file;
typedef struct {
    const char *id;
    int campaign_scope;
    const nx_gd_file *files;
    size_t file_count;
} nx_gd_mod;
typedef struct { uint32_t hook_id; nx_gd_type type; nx_gd_value value; int changed; } nx_gd_entry;
typedef void (*nx_gd_warn)(void *, const char *, size_t, size_t, const char *);
typedef int (*nx_gd_item)(void *, const char *);
typedef struct {
    void *ctx;
    int (*read)(void *, uint32_t, nx_gd_type, nx_gd_value *);
    int (*write)(void *, uint32_t, nx_gd_type, const nx_gd_value *);
} nx_gd_hooks;

int nx_gd_schema_write(FILE *, const nx_gd_row *, size_t);
int nx_gd_capture(nx_gd_row *, size_t, const nx_gd_hooks *);
int nx_gd_resolve(const nx_gd_row *, size_t, const nx_gd_mod *, size_t,
                  const char *, nx_gd_item, nx_gd_warn, void *, FILE *, nx_gd_entry *);
int nx_gd_apply(const nx_gd_row *, size_t, const nx_gd_entry *, unsigned char *,
                int, const nx_gd_hooks *);
typedef struct {
    const char *storage, *class_name;
    int preset;
    size_t field;
    size_t places;
} nx_gd_binding;

enum { NX_GD_APPLIED = 1, NX_GD_CLAMPED = 2, NX_GD_OVERFLOW = 4 };
typedef struct nx_gd_program nx_gd_program;
int nx_gd_v1_key(uint32_t, nx_gd_row *, nx_gd_binding *);
static inline size_t nx_gd_v1_count(void)
{
    nx_gd_row row;
    nx_gd_binding binding;
    uint32_t n = 0;
    while (nx_gd_v1_key(n, &row, &binding))
        ++n;
    return n;
}
nx_gd_program *nx_gd_compile(const nx_gd_row *, size_t, const nx_gd_mod *, size_t,
                             const char *, nx_gd_warn, void *);
void nx_gd_program_free(nx_gd_program *);
int nx_gd_configured(const nx_gd_program *, size_t);
int nx_gd_configured_by_mod(const nx_gd_row *, size_t, const nx_gd_mod *, size_t, int *);
size_t nx_gd_origin(const nx_gd_program *, size_t, size_t *file, size_t *line);
int nx_gd_evaluate(const nx_gd_program *, size_t, double, double *);
#endif
