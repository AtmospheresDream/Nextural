#include "nx_state.h"
#include <ctype.h>
#include <string.h>

#define RADIUS 32.0f
#define KNEE 48.0f
#define STAND 160.0f
#define TELLS 64

static struct {
    unsigned count, told[TELLS];
} errors;

static int clear(const float a[3], const float b[3])
{
    uint32_t line[6];
    uint64_t seen = 0;
    memcpy(line, a, 12);
    memcpy(line + 3, b, 12);
    return !nx_game_call("world.sight", line, 6, &seen) && (seen & 1);
}

static float reach(const float from[3], int axis, float most)
{
    float to[3], open = 0, shut = most;
    memcpy(to, from, sizeof to);
    to[axis] += most;
    if (clear(from, to))
        return most;
    for (int i = 0; i < 20; ++i) {
        float middle = (open + shut) / 2;
        to[axis] = from[axis] + middle;
        if (clear(from, to))
            open = middle;
        else
            shut = middle;
    }
    return open;
}

static int stands(const float from[3], float lowest, float feet[3])
{
    memcpy(feet, from, 12);
    feet[1] += reach(from, 1, lowest - from[1]) + 1;
    int room = feet[1] > lowest + 1 && reach(feet, 1, STAND) >= STAND;
    feet[1] -= 1;
    return room;
}

const char *nx_author_floor(const float at[3], float feet[3])
{
    float low[3], high[3], body[3];
    if (!nx_hook_ok("world.sight") || !nx.api.map_bounds || !nx.api.map_bounds(nx.api.ctx, low, high))
        return "the walls of the map cannot be read";
    for (int i = 0; i < 3; ++i)
        if (!(at[i] >= low[i] && at[i] <= high[i]))
            return "the place is outside of the map";
    for (int i = 0; i < 6; ++i) {
        float end[3];
        memcpy(end, at, sizeof end);
        end[i / 2] = i % 2 ? high[i / 2] + 1 : low[i / 2] - 1;
        if (clear(at, end))
            return "the place is outside of all rooms";
    }
    if (!stands(at, low[1] - 1, feet))
        return "there is no room for the player";
    memcpy(body, feet, sizeof body);
    body[1] += KNEE;
    for (int axis = 0; axis < 3; axis += 2) {
        float back = -reach(body, axis, -2 * RADIUS), front = reach(body, axis, 2 * RADIUS);
        if (back + front < 2 * RADIUS)
            return "there is no room for the player";
        body[axis] += back < RADIUS ? RADIUS - back : front < RADIUS ? front - RADIUS : 0;
    }
    return stands(body, low[1] - 1, feet) ? NULL : "there is no room for the player";
}

void nx_author_begin(const char *map)
{
    const nx_mod_record *m;
    for (int i = 0; (m = nx_slot(i)); ++i) {
        size_t n = strlen(m->folder);
        if (!strncmp(map, m->folder, n) && !strncmp(map + n, "__", 2))
            nx_store_new_run(i);
    }
}

unsigned nx_author_errors(int again)
{
    unsigned count = errors.count;
    if (again)
        memset(&errors, 0, sizeof errors);
    return count;
}

static size_t location(const char *line, size_t len, unsigned *number)
{
    static const char kind[] = ".luau:";
    for (size_t i = 1; i + sizeof kind <= len; ++i) {
        size_t at = i + sizeof kind - 1;
        if (memcmp(line + i, kind, sizeof kind - 1) || !isdigit((unsigned char)line[at]))
            continue;
        for (*number = 0; at < len && isdigit((unsigned char)line[at]) && *number < 1000000; ++at)
            *number = *number * 10 + (unsigned)(line[at] - '0');
        return i + 5;
    }
    return 0;
}

void nx_author_error(void *ctx, int mod, const char *text, size_t len)
{
    const nx_mod_record *m = nx_slot(mod);
    const char *end = text + len, *file = NULL, *says = text;
    char message[301], name[NX_VFS_PATH_MAX + 1];
    size_t file_len = 0, n = 0;
    unsigned line = 0, sum = 2166136261u;
    (void)ctx;
    if (!m)
        return;
    for (const char *at = text, *stop; at < end && !file_len; at = stop + 1) {
        stop = memchr(at, '\n', (size_t)(end - at));
        if (!stop)
            stop = end;
        file_len = location(at, (size_t)(stop - at), &line);
        file = at;
    }
    if (file_len > NX_VFS_PATH_MAX)
        file_len = 0;
    if (file_len && file == text) {
        says = text + file_len + 1;
        while (says < end && isdigit((unsigned char)*says))
            ++says;
        while (says < end && (*says == ':' || *says == ' '))
            ++says;
    }
    for (; says < end && *says != '\n' && n < sizeof message - 1; ++says)
        message[n++] = (unsigned char)*says < ' ' || *says == 127 ? ' ' : *says;
    message[n] = 0;
    snprintf(name, sizeof name, "%.*s", file_len ? (int)file_len : NX_VFS_PATH_MAX,
             file_len ? file : m->manifest.script);
    ++errors.count;
    for (const char *s = name; *s; ++s)
        sum = (sum ^ (unsigned char)*s) * 16777619u;
    sum = (((sum ^ line) * 16777619u) ^ (unsigned)mod) | 1u << 31;
    for (size_t i = 0; i < TELLS; ++i) {
        if (errors.told[i] == sum)
            return;
        if (!errors.told[i]) {
            errors.told[i] = sum;
            nx_log("script error: %s %s:%u: %s", m->folder, name, line, message);
            return;
        }
    }
}
