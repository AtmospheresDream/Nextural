#define _POSIX_C_SOURCE 200809L
#include <arpa/inet.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/socket.h>
#include <unistd.h>

int main(int argc, char **argv)
{
    uint16_t port = (uint16_t)(argc == 2 ? atoi(argv[1]) : 27960);
    struct sockaddr_in host = {.sin_family = AF_INET, .sin_port = htons(port),
                               .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    uint8_t frame[512] = {0x5a, 0x54, 1, 1};
    const size_t lengths[] = {1, 19, 20, 27, 28, 29, 511, 512};
    int fd = socket(AF_INET, SOCK_DGRAM, 0);
    if (fd < 0) {
        perror("loopback socket");
        return 1;
    }
    for (size_t i = 0; i < sizeof lengths / sizeof lengths[0]; ++i) {
        size_t field = i % 4;
        frame[field] ^= 0x80;
        ssize_t sent = sendto(fd, frame, lengths[i], 0, (struct sockaddr *)&host, sizeof host);
        if (sent != (ssize_t)lengths[i]) {
            perror("sendto 127.0.0.1");
            close(fd);
            return 1;
        }
        printf("loopback bytes=%zd altered-header-byte=%zu\n", sent, field);
        frame[field] ^= 0x80;
    }
    return close(fd) != 0;
}
