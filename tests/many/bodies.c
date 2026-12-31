#include "../coop/record.h"
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv)
{
    record_frame f;
    record_player p[25];
    record_monster m[1024];
    uint64_t first = 0, begin = 0, end = 0, frames = 0, full = 0;
    unsigned most = 0, beasts = 0;
    if (argc != 4)
        return 2;
    int players = atoi(argv[1]);
    uint64_t start = strtoull(argv[2], NULL, 10) * 1000;
    FILE *file = fopen(argv[3], "rb");
    if (!file || !start || players < 2 || players > 25)
        return 2;
    size_t got;
    while ((got = fread(&f, 1, sizeof f, file)) != 0) {
        if (got != sizeof f || f.magic != RECORD_MAGIC || f.players > 25 || f.monsters > 1024 ||
            fread(m, sizeof *m, f.monsters, file) != f.monsters || fread(p, sizeof *p, f.players, file) != f.players)
            return 2;
        if (f.players > most)
            most = f.players;
        if (f.monsters > beasts)
            beasts = f.monsters;
        unsigned mask = 0;
        for (int i = 0; i < f.players; ++i) {
            if (p[i].id < 1 || p[i].id > 25 || (mask & (1u << p[i].id)))
                return 2;
            mask |= 1u << p[i].id;
        }
        if (f.players == players && !first)
            first = f.us;
        if (first) {
            if (!begin)
                begin = f.us;
            ++frames;
            full += f.players == players;
            end = f.us;
        }
    }
    if (ferror(file))
        return 2;
    fclose(file);
    double seconds = first ? (double)(first - start) / 1e6 : -1;
    printf("%s max %u players %u monsters, first full %.3f s, full %" PRIu64 "/%" PRIu64 " ticks, %.1f Hz\n", argv[3], most,
           beasts, seconds, full, frames, end > begin ? (double)(frames - 1) * 1e6 / (double)(end - begin) : 0);
    return !first || seconds > 60;
}
