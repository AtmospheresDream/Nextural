#ifndef NX_CONTENT_H
#define NX_CONTENT_H

#include <stddef.h>
#include <stdint.h>
#include <string.h>

#define NX_CONTENT_PICTURES_MAX (UINT64_C(1) << 30)
#define NX_CONTENT_SOUNDS_MAX (UINT64_C(512) << 20)
#define NX_CONTENT_REFLECTIONS_MAX UINT64_C(9519632)

static inline int nx_reflections_too_large(const char *path, uint64_t size)
{
    if (!path || size <= NX_CONTENT_REFLECTIONS_MAX)
        return 0;
    const char *leaf = strrchr(path, '/');
    return !strcmp(leaf ? leaf + 1 : path, "map.nxr");
}

#ifdef __cplusplus
extern "C" {
#endif

typedef enum nx_content_err {
    NX_CONTENT_OK = 0,
    NX_CONTENT_E_ARG,
    NX_CONTENT_E_PATH,
    NX_CONTENT_E_SIZE,
    NX_CONTENT_E_MAGIC,
    NX_CONTENT_E_FRAME,
    NX_CONTENT_E_HEADER,
    NX_CONTENT_E_DIMENSION,
    NX_CONTENT_E_AUDIO,
    NX_CONTENT_E_COUNT,
    NX_CONTENT_E_UNCONFIRMED,
    NX_CONTENT_E_NUL,
    NX_CONTENT_E_UTF8,
    NX_CONTENT_E_XML,
    NX_CONTENT_E_XML_DECL,
    NX_CONTENT_E_DEPTH,
    NX_CONTENT_E_BYTE,
    NX_CONTENT_E_LINES,
    NX_CONTENT_E_LINE,
    NX_CONTENT_E_QUOTE,
    NX_CONTENT_E_FUNC,
    NX_CONTENT_E_NOMEM,
    NX_CONTENT_E_COMMAND,
    NX_CONTENT_E_ARGUMENTS,
    NX_CONTENT_E_MAP,
    NX_CONTENT_E_MESH,
    NX_CONTENT_E_WIDE,
    NX_CONTENT_E_SURFACE,
    NX_CONTENT_E_ZONE,
    NX_CONTENT_E_OUTSIDE,
    NX_CONTENT_E_BONES,
    NX_CONTENT_E_DEBRIS,
    NX_CONTENT_E_LATE
} nx_content_err;

typedef struct nx_content_script {
    unsigned char *data;
    size_t len;
} nx_content_script;

typedef void (*nx_content_log_fn)(void *ctx, uint64_t line, nx_content_err reason);

const char *nx_content_strerror(nx_content_err err);
void nx_content_time_left(uint64_t us);
nx_content_err nx_content_check(const char *path, size_t path_len,
                                const void *data, size_t len, const char *mod_id,
                                nx_content_script *script,
                                nx_content_log_fn log, void *ctx);
nx_content_err nx_content_filter(const void *data, size_t len, const char *mod_id,
                                 nx_content_script *out, nx_content_log_fn log, void *ctx);
nx_content_err nx_content_mover(const void *data, size_t len, const void *meshes,
                                size_t meshes_len, const char *mod_id,
                                nx_content_script *out, nx_content_log_fn log, void *ctx);
int nx_content_needs_two(int zone, const void *data, size_t len);
nx_content_err nx_content_zone(void *data, size_t len, const void *meshes, size_t meshes_len,
                               nx_content_log_fn log, void *ctx);
nx_content_err nx_content_bones(const void *skeleton, size_t skeleton_len, const void *animation,
                                size_t animation_len);
uint64_t nx_content_sound(const void *sound, size_t len);
void nx_content_script_free(nx_content_script *script);

static inline uint64_t nx_content_picture(const unsigned char *png, size_t len)
{
    uint64_t side[2] = {0, 0};
    if (len < 24 || memcmp(png, "\x89PNG\r\n\x1a\n", 8))
        return 0;
    for (int i = 0; i < 8; ++i)
        side[i / 4] = side[i / 4] << 8 | png[16 + i];
    uint64_t bytes = side[0] > 8192 || side[1] > 8192 ? UINT64_MAX : side[0] * side[1] * 4;
    return bytes > len ? bytes : len;
}

#ifdef __cplusplus
}
#endif
#endif
