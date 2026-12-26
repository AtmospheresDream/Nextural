#include "../../src/get/nx_get.h"
#include "nx_sha256.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>

#define NAME "nextural/nextural.dll"

typedef struct get_io {
    void *calls[5];
    int (*create)(void *root, const char *path, const uint8_t *data, size_t len);
    int (*folder)(void *root, const char *path);
    int (*rename)(void *root, const char *from, const char *to, int replace);
    int (*remove)(void *root, const char *path, int folder);
    void *more[2];
} get_io;

static get_io real;
static int step, stop_at, half;

static void one(const char *what, const char *path)
{
    printf("%d %s %s\n", ++step, what, path);
    fflush(stdout);
    if (step == stop_at && !half)
        TerminateProcess(GetCurrentProcess(), 7);
}

static int create(void *root, const char *path, const uint8_t *data, size_t len)
{
    one("create", path);
    if (step == stop_at) {
        real.create(root, path, data, len / 2);
        TerminateProcess(GetCurrentProcess(), 7);
    }
    return real.create(root, path, data, len);
}

static int folder(void *root, const char *path)
{
    one("folder", path);
    return real.folder(root, path);
}

static int move(void *root, const char *from, const char *to, int replace)
{
    one("rename", to);
    return real.rename(root, from, to, replace);
}

static int erase(void *root, const char *path, int is_folder)
{
    one("remove", path);
    return real.remove(root, path, is_folder);
}

void __real_nx_get_register_io(const get_io *io);
void __wrap_nx_get_register_io(const get_io *io);

void __wrap_nx_get_register_io(const get_io *io)
{
    static get_io mine;
    real = mine = *io;
    mine.create = create;
    mine.folder = folder;
    mine.rename = move;
    mine.remove = erase;
    __real_nx_get_register_io(&mine);
}

static uint8_t *half_word(uint8_t *at, unsigned value)
{
    at[0] = (uint8_t)value;
    at[1] = (uint8_t)(value >> 8);
    return at + 2;
}

static uint8_t *word(uint8_t *at, uint32_t value)
{
    return half_word(half_word(at, value & 0xffff), value >> 16);
}

static uint8_t *head(uint8_t *at, uint32_t crc, uint32_t size)
{
    at = word(half_word(half_word(half_word(at, 20), 0), 0), 0);
    at = word(word(word(at, crc), size), size);
    return half_word(half_word(at, sizeof NAME - 1), 0);
}

static size_t pack(uint8_t *out, const uint8_t *data, uint32_t size)
{
    uint32_t crc = ~0u, i, bit, start;
    uint8_t *at;
    for (i = 0; i < size; ++i)
        for (crc ^= data[i], bit = 0; bit < 8; ++bit)
            crc = crc >> 1 ^ (crc & 1 ? 0xedb88320u : 0);
    at = head(word(out, 0x04034b50), ~crc, size);
    memcpy(at, NAME, sizeof NAME - 1);
    at += sizeof NAME - 1;
    memcpy(at, data, size);
    at += size;
    start = (uint32_t)(at - out);
    at = head(half_word(word(at, 0x02014b50), 20), ~crc, size);
    memset(at, 0, 14);
    at += 14;
    memcpy(at, NAME, sizeof NAME - 1);
    at += sizeof NAME - 1;
    i = (uint32_t)(at - out) - start;
    at = half_word(half_word(word(word(at, 0x06054b50), 0), 1), 1);
    at = half_word(word(word(at, i), start), 0);
    return (size_t)(at - out);
}

int main(int argc, char **argv)
{
    static uint8_t loader[8 << 20], data[9 << 20];
    nx_get_nextural own;
    unsigned v[3];
    size_t n;
    FILE *f;
    if (argc != 7 || sscanf(argv[3], "%u.%u.%u", v, v + 1, v + 2) != 3 ||
        !(f = fopen(argv[4], "rb")))
        return 2;
    n = pack(data, loader, (uint32_t)fread(loader, 1, sizeof loader, f));
    fclose(f);
    stop_at = atoi(argv[5]);
    half = atoi(argv[6]);
    memset(&own, 0, sizeof own);
    own.version.version.major = (uint16_t)v[0];
    own.version.version.minor = (uint16_t)v[1];
    own.version.version.patch = (uint16_t)v[2];
    own.loader.size = (uint32_t)n;
    nx_sha256(data, n, own.loader.sha256);
    printf("put %d\n", nx_update_put(argv[1], argv[2], &own, data, n));
    return 0;
}
