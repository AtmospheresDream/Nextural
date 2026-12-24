#ifndef NX_CONTENT_H
#define NX_CONTENT_H

#include <stddef.h>
#include <stdint.h>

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
    NX_CONTENT_E_ZONE
} nx_content_err;

typedef struct nx_content_script {
    unsigned char *data;
    size_t len;
} nx_content_script;

typedef void (*nx_content_log_fn)(void *ctx, uint64_t line, nx_content_err reason);

const char *nx_content_strerror(nx_content_err err);
nx_content_err nx_content_check(const char *path, size_t path_len,
                                const void *data, size_t len, const char *mod_id,
                                nx_content_script *script,
                                nx_content_log_fn log, void *ctx);
nx_content_err nx_content_filter(const void *data, size_t len, const char *mod_id,
                                 nx_content_script *out, nx_content_log_fn log, void *ctx);
nx_content_err nx_content_mover(const void *data, size_t len, const void *meshes,
                                size_t meshes_len, const char *mod_id,
                                nx_content_script *out, nx_content_log_fn log, void *ctx);
nx_content_err nx_content_zone(void *data, size_t len, const void *meshes, size_t meshes_len,
                               nx_content_log_fn log, void *ctx);
void nx_content_script_free(nx_content_script *script);

#ifdef __cplusplus
}
#endif
#endif
