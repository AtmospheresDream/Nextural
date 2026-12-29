#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/uio.h>
#include <unistd.h>

enum { FORMS = 4, FORM = 40, CHUNK = 1 << 20 };

typedef struct look {
    uint8_t bytes[FORMS][FORM];
    size_t len[FORMS];
    const char *text;
} look;

static const char *const forms[FORMS] = {"bytes", "bytes turned round", "text", "wide text"};
static uint8_t chunk[CHUNK + FORM];
static int found;

static int look_for(look *l, const char *address)
{
    struct in_addr a;
    if (inet_pton(AF_INET, address, &a) != 1)
        return 0;
    memcpy(l->bytes[0], &a, 4);
    for (int i = 0; i < 4; ++i)
        l->bytes[1][i] = l->bytes[0][3 - i];
    l->len[0] = l->len[1] = 4;
    l->len[2] = strlen(address);
    l->len[3] = 2 * l->len[2];
    memcpy(l->bytes[2], address, l->len[2]);
    for (size_t i = 0; i < l->len[2]; ++i)
        l->bytes[3][2 * i] = (uint8_t)address[i];
    l->text = address;
    return 1;
}

static void search(const look *all, int count, const char *where, uint64_t base, size_t have, size_t starts)
{
    for (int i = 0; i < count * FORMS; ++i) {
        const look *l = &all[i / FORMS];
        const uint8_t *at = chunk, *end = chunk + have;
        size_t len = l->len[i % FORMS];
        while (at < end && (at = memmem(at, (size_t)(end - at), l->bytes[i % FORMS], len)) && (size_t)(at - chunk) < starts) {
            printf("%s at %llx: %s as %s:", where, (unsigned long long)(base + (uint64_t)(at - chunk)), l->text, forms[i % FORMS]);
            for (const uint8_t *b = at - chunk > 12 ? at - 12 : chunk; b < end && b < at + len + 12; ++b)
                printf("%s%02x", b == at || b == at + len ? " | " : " ", *b);
            putchar('\n');
            ++found;
            ++at;
        }
    }
}

static ssize_t fetch(int file, int pid, uint64_t at, size_t size)
{
    struct iovec here = {chunk, size}, there = {(void *)(uintptr_t)at, size};
    return pid ? process_vm_readv(pid, &here, 1, &there, 1, 0) : pread(file, chunk, size, (off_t)at);
}

static uint64_t scan(const look *all, int count, const char *where, int file, int pid, uint64_t from, uint64_t to)
{
    uint64_t at = from;
    ssize_t got;
    while (at < to && (got = fetch(file, pid, at, to - at < sizeof chunk ? (size_t)(to - at) : sizeof chunk)) > 0) {
        int last = (size_t)got < sizeof chunk;
        search(all, count, where, at, (size_t)got, last ? (size_t)got : CHUNK);
        at += last ? (uint64_t)got : CHUNK;
    }
    return at - from;
}

static uint64_t scan_process(const look *all, int count, const char *pid)
{
    char name[64], line[512], where[600];
    uint64_t bytes = 0;
    snprintf(name, sizeof name, "/proc/%s/maps", pid);
    FILE *maps = fopen(name, "r");
    while (maps && fgets(line, sizeof line, maps)) {
        unsigned long long from, to;
        char rights[5];
        if (sscanf(line, "%llx-%llx %4s", &from, &to, rights) != 3 || rights[0] != 'r' || rights[1] != 'w')
            continue;
        line[strcspn(line, "\n")] = 0;
        snprintf(where, sizeof where, "process %s %s", pid, strrchr(line, ' ') + 1);
        bytes += scan(all, count, where, -1, atoi(pid), from, to);
    }
    if (maps)
        fclose(maps);
    return bytes;
}

int main(int argc, char **argv)
{
    look all[16] = {0};
    int count = 0, i = 1;
    for (; i < argc && count < 16 && look_for(&all[count], argv[i]); ++i)
        ++count;
    if (!count || i == argc) {
        fprintf(stderr, "usage: seek ADDRESS... FILE_OR_PROCESS_NUMBER...\n");
        return 2;
    }
    for (; i < argc; ++i) {
        int file = -1, is_process = argv[i][strspn(argv[i], "0123456789")] == 0;
        uint64_t bytes = is_process ? scan_process(all, count, argv[i])
                                    : (file = open(argv[i], O_RDONLY | O_CLOEXEC)) < 0 ? 0 : scan(all, count, argv[i], file, 0, 0, UINT64_MAX >> 1);
        if (file >= 0)
            close(file);
        else if (is_process && !bytes && kill(atoi(argv[i]), 0) && errno == ESRCH) {
            fprintf(stderr, "seek: process %s has ended\n", argv[i]);
            continue;
        } else if (!is_process || !bytes) {
            fprintf(stderr, "seek: cannot read %s\n", argv[i]);
            return 2;
        }
        if (is_process)
            fprintf(stderr, "seek: %llu MB of process %s\n", (unsigned long long)(bytes >> 20), argv[i]);
    }
    return found > 0;
}
