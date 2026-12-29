#include "server.h"
#include <arpa/inet.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/prctl.h>
#include <sys/socket.h>
#include <unistd.h>

static struct Shared {
	int list_mode, requests;
	char last[8192];
} *shared;

static int put(int s, const void *p, size_t n)
{
	for (const char *c = p; n;) {
		ssize_t r = send(s, c, n, MSG_NOSIGNAL);
		if (r <= 0) exit(0);
		c += r, n -= r;
	}
	return 1;
}

static void say(int s, const char *text) { put(s, text, strlen(text)); }

static void body(int s, uint32_t from, uint32_t to)
{
	uint8_t part[65536];
	while (from < to) {
		uint32_t n = to - from < sizeof part ? to - from : sizeof part;
		for (uint32_t i = 0; i < n; i++) part[i] = pattern(from + i);
		put(s, part, n);
		from += n;
	}
}

static void head(int s, const char *status, uint32_t size, const char *more)
{
	char text[512];
	snprintf(text, sizeof text, "HTTP/1.1 %s\r\nContent-Length: %u\r\nSet-Cookie: a=b\r\n%s\r\n", status, size, more);
	say(s, text);
}

static void serve(int s, int mode, uint32_t size)
{
	static const char open_end[] = "HTTP/1.1 200 OK\r\nSet-Cookie: a=b\r\nConnection: close\r\n\r\n";
	char text[64];
	switch (mode) {
	case WHOLE: head(s, "200 OK", size, ""); body(s, 0, size); break;
	case NO_LENGTH: say(s, open_end); body(s, 0, size); break;
	case ENCODED: head(s, "200 OK", size, "Content-Encoding: gzip\r\n"); body(s, 0, size); break;
	case CHUNKS:
		say(s, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n");
		for (uint32_t at = 0; at < size; at += 1000) {
			uint32_t n = size - at < 1000 ? size - at : 1000;
			snprintf(text, sizeof text, "%x\r\n", n);
			say(s, text), body(s, at, at + n), say(s, "\r\n");
		}
		say(s, "0\r\n\r\n");
		break;
	case MISSING_FILE: head(s, "404 Not Found", size, ""); body(s, 0, size); break;
	case MOVED: head(s, "302 Found", size, "Location: /api/v1/index\r\n"); body(s, 0, size); break;
	case MOVED_AWAY: head(s, "301 Moved", 0, "Location: http://127.0.0.2/other\r\n"); break;
	case BROKEN_SERVER: head(s, "500 No", 0, ""); break;
	case TOO_MANY: head(s, "429 Too Many Requests", 4400, "Content-Type: text/html\r\n"); body(s, 0, 4400); break;
	case PART: head(s, "206 Partial Content", size, "Content-Range: bytes 0-1/2\r\n"); body(s, 0, size); break;
	case NOTHING: say(s, "HTTP/1.1 204 No Content\r\n\r\n"); break;
	case LATE: sleep(50); say(s, "HTTP/1.1 204 No Content\r\n\r\n"); break;
	case ONE_MORE: head(s, "200 OK", size + 1, ""); body(s, 0, size + 1); break;
	case ENDLESS: say(s, open_end); for (;;) body(s, 0, 1 << 24);
	case CUT_OFF: head(s, "200 OK", size, ""); body(s, 0, size / 2); break;
	case DRIPS: head(s, "200 OK", size, ""); for (uint32_t i = 0; i < size; i++) body(s, i, i + 1), usleep(200000);
	case SILENT: pause();
	case ENDLESS_HEAD: say(s, "HTTP/1.1 200 OK\r\n"); for (int i = 0;; i++) snprintf(text, sizeof text, "X-%d: 0123456789012345678901234567890\r\n", i), say(s, text);
	case GARBAGE: body(s, 0, size); break;
	default: break;
	}
}

static uint32_t answer_size(const char *ask)
{
	static const struct {
		const char *path;
		uint32_t size;
	} sizes[] = {{"/api/play/v1/link ", 42}, {"/api/play/v1/who ", 42}, {"/api/play/v1/sign ", 110},
	           {"/api/meet/v2/wait ", 1216}, {"/api/meet/v2/knock ", 65}, {"/api/meet/v2/relay ", 512}};
	for (size_t i = 0; i < sizeof sizes / sizeof *sizes; i++)
		if (!strncmp(ask + 5, sizes[i].path, strlen(sizes[i].path))) return sizes[i].size;
	return 0;
}

static void post(int s, const char *ask, size_t head_size, size_t n)
{
	const char *length = strstr(ask, "Content-Length: ");
	size_t at = sprintf(shared->last, "%.*s", (int)head_size, ask), end = head_size + (length ? atoi(length + 16) : 0);
	uint32_t size = answer_size(ask);
	uint8_t more;
	for (size_t i = head_size; i < end && at < sizeof shared->last - 3; i++) {
		if (i < n) more = ask[i];
		else if (recv(s, &more, 1, 0) != 1) return;
		at += sprintf(shared->last + at, "%02x", more);
	}
	__atomic_add_fetch(&shared->requests, 1, __ATOMIC_SEQ_CST);
	serve(s, shared->list_mode == WHOLE && !size ? NOTHING : shared->list_mode, size);
}

static void answer(int s)
{
	char ask[8192];
	size_t n = 0;
	char *end = 0;
	unsigned mode, b[4];
	while (n < sizeof ask - 1 && !(end = memmem(ask, n, "\r\n\r\n", 4))) {
		ssize_t r = recv(s, ask + n, sizeof ask - 1 - n, 0);
		if (r <= 0) return;
		n += r;
		if (ask[0] < 'A') return head(s, "400 Bad Request", 0, "");
	}
	ask[n] = 0;
	if (end && !strncmp(ask, "POST ", 5)) return post(s, ask, end + 4 - ask, n);
	if (sscanf(ask, "GET /mode/%u ", &mode) == 1) {
		shared->list_mode = mode;
		return head(s, "200 OK", 0, "");
	}
	if (!strncmp(ask, "GET /last ", 10)) {
		head(s, "200 OK", strlen(shared->last), "");
		return say(s, shared->last);
	}
	strcpy(shared->last, ask);
	__atomic_add_fetch(&shared->requests, 1, __ATOMIC_SEQ_CST);
	if (!strncmp(ask, "GET /api/v1/index ", 18)) return serve(s, shared->list_mode, LIST_SIZE);
	if (!strncmp(ask, "GET /api/v1/open ", 17)) return serve(s, shared->list_mode, OPEN_SIZE);
	if (sscanf(ask, "GET /files/%2x%2x%2x%2x%2x", &mode, &b[0], &b[1], &b[2], &b[3]) == 5) return serve(s, mode, b[0] | b[1] << 8 | b[2] << 16 | b[3] << 24);
	head(s, "404 Not Found", 0, "");
}

int main(void)
{
	struct sockaddr_in at = {.sin_family = AF_INET, .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
	socklen_t size = sizeof at;
	const int on = 1;
	int door = socket(AF_INET, SOCK_STREAM, 0);
	prctl(PR_SET_PDEATHSIG, SIGKILL);
	signal(SIGCHLD, SIG_IGN);
	shared = mmap(0, sizeof *shared, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
	setsockopt(door, SOL_SOCKET, SO_REUSEADDR, &on, sizeof on);
	if (bind(door, (void *)&at, sizeof at) || listen(door, 64) || getsockname(door, (void *)&at, &size)) return perror("server"), 1;
	printf("%d\n", ntohs(at.sin_port));
	fclose(stdout);
	for (;;) {
		int s = accept(door, 0, 0);
		if (s < 0) continue;
		if (!fork()) {
			prctl(PR_SET_PDEATHSIG, SIGKILL);
			close(door);
			answer(s);
			shutdown(s, SHUT_WR);
			char rest[4096];
			while (recv(s, rest, sizeof rest, 0) > 0) {}
			_exit(0);
		}
		close(s);
	}
}
