#ifndef NX_GAME_API_H
#define NX_GAME_API_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct nx_game_ent {
    uint32_t index;
    uint32_t gen;
} nx_game_ent;

typedef struct nx_game_map_info {
    const char *name;
    const char *mod;
    const char *local_name;
    const char *campaign;
    const char *episode;
} nx_game_map_info;

enum { NX_GAME_HURT = 1, NX_GAME_KILL, NX_GAME_PUSH };

typedef struct nx_game_order {
    int what, by, depth;
    nx_game_ent ent, source;
    float value[3];
} nx_game_order;

enum { NX_GAME_ALIGN_LEFT = 0, NX_GAME_ALIGN_CENTER = 1, NX_GAME_ALIGN_RIGHT = 2 };

enum {
    NX_RUN_LOAD = 8, NX_RUN_CONSOLE = 16, NX_RUN_PRACTICE = 32, NX_RUN_RULES = 64,
    NX_RUN_JUMP = 128, NX_RUN_SESSION = 256, NX_RUN_GAP = 512, NX_RUN_MOVED = 1024
};
enum { NX_GHOST_STEPS = 108000 };

enum { NX_STOCK_READ, NX_STOCK_SET, NX_STOCK_TAKE };

typedef struct nx_game_api {
    void *ctx;

    int (*in_map)(void *ctx);
    int (*map_info)(void *ctx, nx_game_map_info *out);
    int (*map_bounds)(void *ctx, float mins[3], float maxs[3]);

    uint32_t (*ent_gen)(void *ctx, uint32_t index);
    const char *(*ent_kind)(void *ctx, uint32_t index);
    int (*ent_alive)(void *ctx, uint32_t index);
    int (*ent_peer)(void *ctx, nx_game_ent ent);
    int (*ent_pos)(void *ctx, uint32_t index, float out[3]);
    int (*ent_ori)(void *ctx, uint32_t index, float out[3]);
    int (*ent_hp)(void *ctx, uint32_t index, double *out);
    int (*ent_hp_max)(void *ctx, uint32_t index, double *out);
    int (*ent_set_hp)(void *ctx, uint32_t index, double hp);
    int (*ent_set_pos)(void *ctx, uint32_t index, const float pos[3]);
    int (*ent_vel)(void *ctx, uint32_t index, float out[3]);
    int (*ent_awake)(void *ctx, uint32_t index, int *out);
    int (*ent_order)(void *ctx, const nx_game_order *order);

    size_t (*find)(void *ctx, const char *kind, nx_game_ent *out, size_t cap);
    int (*secrets)(void *ctx, int32_t *found, int32_t *total);
    int (*raycast)(void *ctx, const float a[3], const float b[3], uint32_t ignore, float hit[3],
                   nx_game_ent *ent);
    int (*trigger)(void *ctx, const char *tag);
    int (*kind_registered)(void *ctx, const char *kind);
    int (*spawn)(void *ctx, const char *kind, const float pos[3], const float ori[3],
                 nx_game_ent *out);
    int (*set_next_map)(void *ctx, const char *name);

    int (*player_get)(void *ctx, nx_game_ent *out);
    void (*player_set_down)(void *ctx, int mod, int on);
    int (*player_give)(void *ctx, const char *kind, nx_game_ent *out);
    int (*player_view)(void *ctx, float eye[3], float direction[3]);

    int (*skill)(void *ctx, const char **name, int *id);
    double (*time)(void *ctx);
    int (*build)(void *ctx);

    double (*ui_aspect)(void *ctx);
    void (*ui_text)(void *ctx, float x, float y, const char *s, size_t len, float size,
                    uint32_t color, int align);
    void (*ui_rect)(void *ctx, float x, float y, float w, float h, uint32_t color);
    int (*ui_image)(void *ctx, int mod, const char *path, float x, float y, float w, float h);
    void (*ui_message)(void *ctx, const char *s, size_t len);
    int (*ui_project)(void *ctx, const float at[3], float out[2]);

    int (*read_file)(void *ctx, int mod, const char *path, size_t max, unsigned char **buf,
                     size_t *len);
    void (*log_write)(void *ctx, int mod, const char *line, size_t len);
    void (*script_error)(void *ctx, int mod, const char *text, size_t len);
    void (*want)(void *ctx, int event);
    uint32_t missing_events;
    void (*flush_events)(void *ctx);
    int (*steps)(void *ctx);
    void (*mark_run)(void *ctx, int reason);
    int (*race)(void *ctx, int mod, int limit, int best);
    int (*ghost_pose)(void *ctx, int mod, int step, float pos[3], float ori[3]);
    const char *(*ghost_status)(void *ctx, int mod);
    int (*inventory)(void *ctx, const char *kind, int operation, int amount, int *result);
    int (*pickup)(void *ctx, const char *kind, const float pos[3], nx_game_ent *out);
    int (*control)(void *ctx, nx_game_ent ent, const char *action);
    int (*light_set)(void *ctx, const char *name, int power, const int *rgb, int flicker);
} nx_game_api;

#ifdef __cplusplus
}
#endif

#endif
