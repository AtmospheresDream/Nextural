#ifndef NX_STEAM_H
#define NX_STEAM_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

enum { NX_STEAM_OFF, NX_STEAM_WARMING, NX_STEAM_READY };
enum { NX_STEAM_NOBODY, NX_STEAM_CONNECTING, NX_STEAM_HIDDEN, NX_STEAM_SEEN };
enum { NX_STEAM_PLAY, NX_STEAM_OPEN, NX_STEAM_BOXES };
enum { NX_STEAM_APP = 2443360, NX_STEAM_LONGEST = 1202, NX_STEAM_FAILS_MS = 5000 };
enum { NX_STEAM_RELAYS, NX_STEAM_LOGIN, NX_STEAM_SESSION, NX_STEAM_SENT, NX_STEAM_TOPICS };

#define NX_STEAM_CLOSED "Steam is not running."

typedef struct nx_steam {
    int (*look)(uint64_t *self);
    int (*send)(uint64_t to, int box, const void *data, size_t len);
    long (*take)(int box, uint64_t *from, void *data, size_t room);
    void (*drop)(uint64_t who);
    int (*about)(uint64_t who, int *ping);
} nx_steam;

const nx_steam *nx_steam_get(void);
void nx_steam_tick(void);
const char *nx_steam_why(void);
int nx_steam_news(char *out, size_t room);

#ifdef __cplusplus
}
#endif

#endif
