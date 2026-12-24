#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/inotify.h>
#include <sys/stat.h>
#include <unistd.h>

static int capture(int fd)
{
    struct stat st;
    char buf[16384];
    if (fstat(fd, &st) || !S_ISREG(st.st_mode) || st.st_size <= 0 || st.st_size > 64 * 1024 * 1024)
        return 1;
    ssize_t n;
    while ((n = read(fd, buf, sizeof buf)) > 0)
        if (fwrite(buf, 1, (size_t)n, stdout) != (size_t)n)
            return 1;
    return n < 0 || fflush(stdout);
}

int main(int argc, char **argv)
{
    if (argc != 2 || chdir(argv[1])) {
        perror("campaign save directory");
        return 1;
    }
    struct pollfd watch = {.fd = inotify_init1(IN_CLOEXEC), .events = POLLIN};
    if (watch.fd < 0 || inotify_add_watch(watch.fd, ".", IN_CREATE | IN_DELETE | IN_MOVED_FROM) < 0) {
        perror("watch campaign save");
        return 1;
    }
    int slot = -1;
    fputs("ready\n", stderr);
    for (;;) {
        union {
            struct inotify_event align;
            char bytes[8192];
        } events;
        if (poll(&watch, 1, 15000) <= 0) {
            fputs("no completed tempsave.sav within 15 seconds\n", stderr);
            return 1;
        }
        ssize_t length = read(watch.fd, events.bytes, sizeof events.bytes);
        if (length <= 0) {
            perror("read save events");
            return 1;
        }
        for (size_t i = 0; i < (size_t)length;) {
            const struct inotify_event *event = (const void *)(events.bytes + i);
            i += sizeof *event + event->len;
            if (!event->len || strcmp(event->name, "tempsave.sav"))
                continue;
            if ((event->mask & IN_CREATE) && slot < 0) {
                slot = open("tempsave.sav", O_RDONLY | O_NOFOLLOW | O_CLOEXEC);
                if (slot < 0) {
                    perror("pin temporary XML");
                    return 1;
                }
            } else if ((event->mask & (IN_DELETE | IN_MOVED_FROM)) && slot >= 0) {
                return capture(slot);
            }
        }
    }
}
