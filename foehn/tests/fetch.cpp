#include "../src/foehn.h"
#include "../../src/get/nx_fetch.h"
#include "../../src/online/nx_call.h"
#include "get.h"
#include "server.h"
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

extern const Export fetch_exports[];
static const auto fetch_start = (int(API *)(uint32_t, const uint8_t *, uint32_t))fetch_exports[0].fn;
static const auto fetch_read = (int(API *)(int, void *, uint32_t, uint32_t))fetch_exports[1].fn;
static const auto fetch_stop = (void(API *)(int))fetch_exports[2].fn;

static const auto call_start = (int(API *)(uint32_t, uint32_t, const uint8_t *, uint32_t))fetch_exports[3].fn;
static const auto call_look = (int(API *)(uint32_t, uint8_t *, uint32_t *))fetch_exports[4].fn;
static const auto call_stop = (void(API *)(uint32_t))fetch_exports[5].fn;

static const char *part = "start", *fake;
static int server_port;

#define CHECK(x) do { if (!(x)) fprintf(stderr, "FAIL: %s: %s:%d: %s (errno %d)\n", part, __FILE__, __LINE__, #x, errno), _exit(1); } while (0)

DWORD now_ms()
{
	struct timespec t;
	clock_gettime(CLOCK_MONOTONIC, &t);
	return t.tv_sec * 1000 + t.tv_nsec / 1000000;
}

bool tracing(const char *) { return getenv("FOEHN_TRACE"); }

void die(const char *fmt, ...)
{
	va_list args;
	va_start(args, fmt);
	vfprintf(stderr, fmt, args);
	va_end(args);
	_exit(1);
}

void note(const char *, const char *fmt, ...)
{
	va_list ap;
	if (!tracing("")) return;
	va_start(ap, fmt);
	vfprintf(stderr, fmt, ap);
	va_end(ap);
	fputc('\n', stderr);
}

static void nap(int ms) { usleep(ms * 1000); }

static void start_quietly();

static size_t talk(const char *path, char *out, size_t room)
{
	struct sockaddr_in at = {};
	at.sin_family = AF_INET;
	at.sin_port = htons(server_port);
	at.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
	int s = socket(AF_INET, SOCK_STREAM, 0);
	size_t n = 0;
	CHECK(!connect(s, (struct sockaddr *)&at, sizeof at));
	dprintf(s, "GET %s HTTP/1.1\r\n\r\n", path);
	for (ssize_t r; n < room - 1 && (r = recv(s, out + n, room - 1 - n, 0)) > 0;) n += r;
	out[n] = 0;
	close(s);
	return n;
}

static void set_list(Mode m)
{
	char path[32], text[512];
	snprintf(path, sizeof path, "/mode/%d", m);
	CHECK(talk(path, text, sizeof text));
}

static int only_child(int parent)
{
	char path[64], text[64] = "";
	snprintf(path, sizeof path, "/proc/%d/task/%d/children", parent, parent);
	int fd = open(path, O_RDONLY);
	if (fd < 0) return 0;
	ssize_t n = read(fd, text, sizeof text - 1);
	close(fd);
	return n > 0 ? atoi(text) : 0;
}

static bool running(int pid)
{
	char path[64], text[256] = "";
	snprintf(path, sizeof path, "/proc/%d/stat", pid);
	int fd = open(path, O_RDONLY);
	if (fd < 0) return false;
	ssize_t n = read(fd, text, sizeof text - 1);
	close(fd);
	const char *end = n > 0 ? strrchr(text, ')') : nullptr;
	return end && end[2] != 'Z' && end[2] != 'X';
}

static bool gone(int pid, int ms)
{
	for (; ms > 0 && running(pid); ms -= 5) nap(5);
	return !running(pid);
}

static int wait_for_curl(int helper)
{
	int curl = 0;
	for (int i = 0; i < 400 && !(curl = only_child(helper)); i++) nap(5);
	CHECK(curl > 1);
	return curl;
}

struct File {
	uint8_t sha256[32];
	File(Mode m, uint32_t size) : sha256{(uint8_t)m, (uint8_t)size, (uint8_t)(size >> 8), (uint8_t)(size >> 16), (uint8_t)(size >> 24), 0xAB, 0xCD} {}
};

static uint32_t got;

static int finish(int ticket, uint32_t room = 4096, uint32_t wait = 200)
{
	static uint8_t buf[70000];
	got = 0;
	for (;;) {
		int n = fetch_read(ticket, buf, room, wait);
		if (n == NX_FETCH_WAIT) continue;
		if (n <= 0) {
			CHECK(fetch_read(ticket, buf, room, 0) == n);
			return n;
		}
		CHECK((uint32_t)n <= room);
		for (int i = 0; i < n; i++, got++) CHECK(buf[i] == pattern(got));
	}
}

static int fetch(uint32_t kind, const uint8_t *sha256, uint32_t limit, uint32_t room = 4096)
{
	int ticket = fetch_start(kind, sha256, limit);
	CHECK(ticket > 0 && fetch_start(kind, sha256, limit) == NX_FETCH_BUSY);
	int end = finish(ticket, room);
	CHECK(fetch_start(kind, sha256, limit) == NX_FETCH_BUSY);
	fetch_stop(ticket);
	CHECK(fetch_read(ticket, &ticket, 4, 0) == NX_FETCH_BROKEN);
	return end;
}

static int fetch(Mode m, uint32_t size, uint32_t limit, uint32_t room = 4096) { return fetch(NX_FETCH_ARCHIVE, File(m, size).sha256, limit, room); }
static int fetch_list(Mode m) { return set_list(m), fetch(NX_FETCH_LIST, nullptr, 65536); }

static void good_answers()
{
	char seen[8192];
	const uint32_t large = 9567986;
	CHECK(fetch_list(WHOLE) == NX_FETCH_END && got == LIST_SIZE);
	talk("/last", seen, sizeof seen);
	char want[256];
	snprintf(want, sizeof want, "GET /api/v1/index HTTP/1.1\r\nHost: 127.0.0.1:%d\r\nUser-Agent: Nextural\r\nAccept: */*\r\n\r\n", server_port);
	CHECK(strstr(seen, want));
	CHECK(fetch(NX_FETCH_OPEN, nullptr, OPEN_SIZE) == NX_FETCH_END && got == OPEN_SIZE);
	talk("/last", seen, sizeof seen);
	CHECK(strstr(seen, "GET /api/v1/open HTTP/1.1\r\n"));
	CHECK(fetch(NX_FETCH_OPEN, nullptr, OPEN_SIZE - 1) == NX_FETCH_TOO_BIG && got <= OPEN_SIZE - 1);
	CHECK(fetch(WHOLE, large, large) == NX_FETCH_END && got == large);
	CHECK(fetch(WHOLE, large, large, 70000) == NX_FETCH_END && got == large);
	CHECK(fetch(WHOLE, 100, 100, 1) == NX_FETCH_END && got == 100);
	CHECK(fetch(NO_LENGTH, 40000, 40000) == NX_FETCH_END && got == 40000);
	CHECK(fetch(CHUNKS, 16384, 16384) == NX_FETCH_END && got == 16384);
	CHECK(fetch(ENCODED, 16385, 16385) == NX_FETCH_END && got == 16385);
	CHECK(fetch(WHOLE, 0, 1) == NX_FETCH_END && !got);
	talk("/last", seen, sizeof seen);
	snprintf(want, sizeof want, "GET /files/0000000000abcd%050d.zip HTTP/1.1\r\n", 0);
	CHECK(!strstr(seen, "\nCookie:") && strstr(seen, want));
}

static void bad_answers()
{
	static const Mode status[] = {MISSING_FILE, MOVED, MOVED_AWAY, BROKEN_SERVER, TOO_MANY, PART, NOTHING, GARBAGE};
	for (Mode m : status) {
		CHECK(fetch(m, 3000, 5000) == NX_FETCH_STATUS && fetch_list(m) == NX_FETCH_STATUS);
	}
	CHECK(fetch(TOO_MANY, 100, 100) == NX_FETCH_STATUS);
	CHECK(fetch(ONE_MORE, 50000, 50000) == NX_FETCH_TOO_BIG && fetch(NO_LENGTH, 50001, 50000) == NX_FETCH_TOO_BIG && got <= 50000);
	CHECK(fetch(CHUNKS, 50001, 50000) == NX_FETCH_TOO_BIG && got <= 50000);
	CHECK(fetch(ENDLESS, 0, 3000000) == NX_FETCH_TOO_BIG && got <= 3000000 && fetch_list(ENDLESS) == NX_FETCH_TOO_BIG && got <= 65536);
	CHECK(fetch(CUT_OFF, 90000, 90000) == NX_FETCH_OFFLINE && fetch_list(HANGS_UP) == NX_FETCH_OFFLINE);
	CHECK(fetch_list(WHOLE) == NX_FETCH_END && got == LIST_SIZE);
}

static void ended_after(Mode m, uint32_t size, bool list, uint32_t least, uint32_t most, int want)
{
	uint32_t start = now_ms();
	int end = list ? fetch(NX_FETCH_LIST, nullptr, 65536) : fetch(m, size, size);
	uint32_t took = now_ms() - start;
	if (end != want || took < least || took > most) fprintf(stderr, "server mode %d: %d after %u ms\n", m, end, took);
	CHECK(end == want && took >= least && took <= most);
}

static void drips() { ended_after(DRIPS, 1000000, false, 15000, 24000, NX_FETCH_SLOW); }
static void silent() { ended_after(SILENT, 1000000, false, 15000, 24000, NX_FETCH_SLOW); }
static void slow_list() { ended_after(DRIPS, 0, true, 15000, 24000, NX_FETCH_SLOW); }

static void endless_head()
{
	uint32_t start = now_ms();
	int end = fetch(ENDLESS_HEAD, 5000, 5000);
	CHECK(end < NX_FETCH_WAIT && end != NX_FETCH_BUSY && !got && now_ms() - start < 24000);
	CHECK(fetch(WHOLE, 5000, 5000) == NX_FETCH_END);
}

static void unread()
{
	uint8_t byte;
	int ticket = fetch_start(NX_FETCH_ARCHIVE, File(ENDLESS, 0).sha256, 67108864), helper = only_child(getpid()), curl = wait_for_curl(helper);
	nap(1000);
	CHECK(running(curl) && fetch_read(ticket, &byte, 1, 0) == 1);
	uint32_t start = now_ms();
	fetch_stop(ticket);
	CHECK(gone(curl, 1000) && now_ms() - start < 500 && running(helper));
	CHECK(fetch(WHOLE, 70000, 70000) == NX_FETCH_END && got == 70000);
}

static void stops()
{
	uint8_t bytes[1000];
	int helper = only_child(getpid());
	for (int i = 0; i < 60; i++) {
		int ticket = fetch_start(NX_FETCH_ARCHIVE, File(i % 3 ? ENDLESS : SILENT, 0).sha256, 67108864);
		CHECK(ticket > 0);
		if (i % 2) fetch_read(ticket, bytes, sizeof bytes, i);
		fetch_stop(ticket);
		fetch_stop(ticket);
	}
	CHECK(fetch(WHOLE, 70000, 70000) == NX_FETCH_END && got == 70000);
	nap(50);
	CHECK(running(helper) && !only_child(helper));
}

static void wrong_calls()
{
	uint8_t byte;
	const File f(WHOLE, 10);
	CHECK(fetch_start(0, f.sha256, 10) == NX_FETCH_BROKEN && fetch_start(3, f.sha256, 10) == NX_FETCH_BROKEN && fetch_start(NX_FETCH_ARCHIVE, nullptr, 10) == NX_FETCH_BROKEN);
	CHECK(fetch_start(NX_FETCH_LIST, nullptr, 0) == NX_FETCH_BROKEN && fetch_start(NX_FETCH_LIST, nullptr, 65537) == NX_FETCH_BROKEN);
	CHECK(fetch_start(NX_FETCH_OPEN, nullptr, 0) == NX_FETCH_BROKEN && fetch_start(NX_FETCH_OPEN, nullptr, 524289) == NX_FETCH_BROKEN);
	CHECK(fetch_start(NX_FETCH_ARCHIVE, f.sha256, 67108865) == NX_FETCH_BROKEN && fetch_start(NX_FETCH_ARCHIVE, f.sha256, ~0u) == NX_FETCH_BROKEN);
	CHECK(fetch_read(0, &byte, 1, 0) == NX_FETCH_BROKEN && fetch_read(1, &byte, 1, 0) == NX_FETCH_BROKEN && fetch_read(-1, &byte, 1, 0) == NX_FETCH_BROKEN);
	fetch_stop(0), fetch_stop(-5), fetch_stop(99);
	CHECK(fetch(WHOLE, 10, 10) == NX_FETCH_END && got == 10);
}

struct Request {
	uint32_t kind, ticket, limit, zero;
	uint8_t sha256[32];
	uint8_t more[1000];
};

static int line()
{
	for (int fd = 0; fd < 64; fd++) {
		int type = 0;
		socklen_t n = sizeof type;
		if (!getsockopt(fd, SOL_SOCKET, SO_TYPE, &type, &n) && type == SOCK_SEQPACKET) return fd;
	}
	return -1;
}

static void send_all(const Request *r, const size_t *sizes, int count)
{
	for (int i = 0; i < count; i++) CHECK(send(line(), &r[i], sizes[i], MSG_NOSIGNAL) == (ssize_t)sizes[i]);
}

static const Request LIST = {1, 1, 65536, 0, {}, {}}, STOP_ONE = {3, 1, 0, 0, {}, {}};
static Request bad;
static size_t bad_size;

static void bad_packet()
{
	int helper = only_child(getpid());
	CHECK(running(helper));
	send_all(&bad, &bad_size, 1);
	CHECK(gone(helper, 2000));
	CHECK(fetch_start(NX_FETCH_LIST, nullptr, 65536) == NX_FETCH_BROKEN && fetch_start(NX_FETCH_LIST, nullptr, 65536) == NX_FETCH_BROKEN);
	CHECK(waitpid(-1, nullptr, WNOHANG) < 0 && errno == ECHILD);
}

static void bad_packet_later()
{
	const size_t whole = 48;
	int helper = only_child(getpid());
	send_all(&LIST, &whole, 1);
	int curl = wait_for_curl(helper);
	send_all(&bad, &bad_size, 1);
	CHECK(gone(helper, 2000) && gone(curl, 2000));
}

static void harmless_packets()
{
	const Request many[] = {LIST, STOP_ONE, STOP_ONE, STOP_ONE, {1, 2, 1, 0, {}, {}}, STOP_ONE, {3, 2, 0, 0, {}, {}}, {2, 3, 1, 0, {}, {}}, {3, 3, 0, 0, {}, {}}};
	const size_t sizes[] = {48, 48, 48, 48, 48, 48, 48, 48, 48};
	int helper = only_child(getpid());
	send_all(many, sizes, 9);
	nap(200);
	CHECK(running(helper) && !only_child(helper));
}

static void given_file()
{
	int ends[2];
	char room[CMSG_SPACE(sizeof(int))] = {}, byte;
	Request r = {3, 0, 0, 1, {}, {}};
	r = LIST;
	struct iovec v = {&r, 48};
	struct msghdr m = {};
	m.msg_iov = &v, m.msg_iovlen = 1, m.msg_control = room, m.msg_controllen = sizeof room;
	struct cmsghdr *c = CMSG_FIRSTHDR(&m);
	c->cmsg_level = SOL_SOCKET, c->cmsg_type = SCM_RIGHTS, c->cmsg_len = CMSG_LEN(sizeof(int));
	CHECK(!pipe(ends));
	memcpy(CMSG_DATA(c), &ends[1], sizeof(int));
	int helper = only_child(getpid());
	CHECK(sendmsg(line(), &m, 0) == 48);
	close(ends[1]);
	wait_for_curl(helper);
	struct pollfd p = {ends[0], POLLIN, 0};
	CHECK(poll(&p, 1, 1000) == 1 && !read(ends[0], &byte, 1) && running(helper));
}

static void helper_dies()
{
	uint8_t bytes[4096];
	int ticket = fetch_start(NX_FETCH_ARCHIVE, File(SILENT, 0).sha256, 67108864), helper = only_child(getpid()), curl = wait_for_curl(helper), n;
	CHECK(helper > 1 && helper != getpid());
	kill(helper, SIGKILL);
	CHECK(gone(curl, 1000));
	while ((n = fetch_read(ticket, bytes, sizeof bytes, 1000)) > 0) {}
	CHECK(n == NX_FETCH_BROKEN && fetch_read(ticket, bytes, 1, 0) == NX_FETCH_BROKEN);
	fetch_stop(ticket);
	CHECK(fetch_start(NX_FETCH_LIST, nullptr, 65536) == NX_FETCH_BROKEN);
	CHECK(waitpid(-1, nullptr, WNOHANG) < 0 && errno == ECHILD);
}

static void game_ends(int how)
{
	int ends[2], pids[2];
	CHECK(!pipe(ends));
	pid_t game = fork();
	if (!game) {
		start_quietly();
		pids[0] = only_child(getpid());
		CHECK(fetch_start(NX_FETCH_ARCHIVE, File(how == SIGKILL ? SILENT : ENDLESS, 0).sha256, 67108864) == 1);
		pids[1] = wait_for_curl(pids[0]);
		CHECK(write(ends[1], pids, sizeof pids) == sizeof pids);
		if (!how) _exit(0);
		for (;;) pause();
	}
	CHECK(game > 1 && read(ends[0], pids, sizeof pids) == sizeof pids && pids[0] > 1 && pids[1] > 1);
	if (how) kill(game, how);
	waitpid(game, nullptr, 0);
	uint32_t start = now_ms();
	CHECK(gone(pids[0], 1000) && gone(pids[1], 1000) && now_ms() - start < 500);
}

static void game_ends_and_its_line_stays()
{
	int told[2], held[2], pids[2];
	CHECK(!pipe(told) && !pipe(held));
	pid_t game = fork();
	if (!game) {
		start_quietly();
		pids[0] = only_child(getpid());
		if (!fork()) {
			close(held[1]);
			_exit(read(held[0], pids, 1));
		}
		CHECK(fetch_start(NX_FETCH_ARCHIVE, File(SILENT, 0).sha256, 67108864) == 1);
		pids[1] = wait_for_curl(pids[0]);
		raise_fence();
		_exit(write(told[1], pids, sizeof pids) != sizeof pids);
	}
	CHECK(game > 1 && read(told[0], pids, sizeof pids) == sizeof pids && pids[0] > 1 && pids[1] > 1);
	waitpid(game, nullptr, 0);
	CHECK(gone(pids[0], 1000) && gone(pids[1], 1000));
}

static void game_exits() { game_ends(0); }
static void game_killed() { game_ends(SIGKILL); }
static void game_crashes() { game_ends(SIGSEGV); }

static bool status_has(int pid, const char *text)
{
	char path[64], status[4096];
	snprintf(path, sizeof path, "/proc/%d/status", pid);
	int fd = open(path, O_RDONLY);
	ssize_t n = fd < 0 ? 0 : read(fd, status, sizeof status - 1);
	if (fd >= 0) close(fd);
	status[n > 0 ? n : 0] = 0;
	return strstr(status, text);
}

static void helper_fence()
{
	char path[64], text[64];
	int helper = only_child(getpid());
	nap(200);
	CHECK(status_has(helper, "Name:\tfoehn-fetch\n") && status_has(helper, "\nNoNewPrivs:\t1\n") && status_has(helper, "\nSeccomp:\t2\n") && status_has(helper, "\nThreads:\t1\n") && !only_child(helper));
	snprintf(path, sizeof path, "/proc/%d/mem", helper);
	CHECK(open(path, O_RDWR) < 0 && open(path, O_RDONLY) < 0);
	snprintf(path, sizeof path, "/proc/%d/cwd", helper);
	CHECK(readlink(path, text, sizeof text) < 0);
	int ticket = fetch_start(NX_FETCH_ARCHIVE, File(SILENT, 0).sha256, 5000), curl = wait_for_curl(helper);
	nap(200);
	CHECK(status_has(curl, "\nNoNewPrivs:\t1\n") && status_has(curl, "\nSeccomp:\t2\n") && ticket == 1);
}

static void curl_fence()
{
	char text[4096];
	int ticket = fetch_start(NX_FETCH_LIST, nullptr, 65536), n, all = 0;
	while ((n = fetch_read(ticket, text + all, sizeof text - 1 - all, 5000)) > 0) all += n;
	text[all] = 0;
	if (n || strcmp(text, "fenced\n")) fprintf(stderr, "%d\n%s", n, text);
	CHECK(!n && !strcmp(text, "fenced\n"));
}

static void curl_hangs()
{
	int helper = only_child(getpid()), ticket = fetch_start(NX_FETCH_ARCHIVE, File((Mode)1, 0).sha256, 5000), curl = wait_for_curl(helper);
	uint8_t byte;
	CHECK(fetch_read(ticket, &byte, 1, 500) == NX_FETCH_WAIT && running(curl));
	fetch_stop(ticket);
	CHECK(gone(curl, 500));
	CHECK(fetch((Mode)2, 0, 5000) == NX_FETCH_UNSAFE && fetch((Mode)3, 0, 5000) == NX_FETCH_BROKEN);
}

static void no_curl()
{
	int helper = only_child(getpid());
	CHECK(fetch(NX_FETCH_LIST, nullptr, 65536) == NX_FETCH_NO_CURL && fetch(WHOLE, 10, 10) == NX_FETCH_NO_CURL && running(helper));
}

static void nobody_there() { CHECK(fetch(NX_FETCH_LIST, nullptr, 65536) == NX_FETCH_OFFLINE && fetch(WHOLE, 10, 10) == NX_FETCH_OFFLINE); }
static void not_safe() { CHECK(fetch(NX_FETCH_LIST, nullptr, 65536) == NX_FETCH_UNSAFE && fetch(WHOLE, 10, 10) == NX_FETCH_UNSAFE); }

static const struct {
	const char *path;
	uint32_t body, answer;
} calls[NX_CALL_KINDS] = {
	{},
#define ROW(name, path, body, answer, seconds) {path, body, answer},
	NX_CALLS(ROW)
#undef ROW
	{nullptr, 0, 16},
	{nullptr, 0, 16},
};
static const uint32_t OPENING = calls[NX_CALL_OPEN].body;
static const uint8_t *call_body()
{
	static uint8_t body[NX_CALL_BODY_MAX];
	for (int i = 0; i < NX_CALL_BODY_MAX; i++) body[i] = i * 37 + 200;
	return body;
}

static int call_end(uint32_t lane, int ms = 10000)
{
	static uint8_t bytes[NX_CALL_ANSWER_MAX];
	int end;
	for (uint32_t start = now_ms(); !(end = call_look(lane, bytes, &got)) && (int)(now_ms() - start) < ms;) nap(2);
	for (uint32_t i = 0; i < got && end == 200; i++) CHECK(bytes[i] == pattern(i));
	return end;
}

static int call(uint32_t lane, uint32_t kind)
{
	CHECK(call_start(lane, kind, call_body(), calls[kind].body) == 1 && !call_start(lane, kind, call_body(), calls[kind].body));
	const int end = call_end(lane);
	return end;
}

static void good_calls()
{
	char seen[8192], want[512];
	uint8_t bytes[NX_CALL_ANSWER_MAX];
	for (uint32_t kind = NX_CALL_OPEN; kind < NX_CALL_STUN_NAME; kind++) {
		const auto &c = calls[kind];
		CHECK(call(kind % NX_LANES, kind) == (c.answer ? 200 : 204) && got == c.answer);
		talk("/last", seen, sizeof seen);
		int n = snprintf(want, sizeof want, "POST %s HTTP/1.1\r\nHost: 127.0.0.1:%d\r\nUser-Agent: Nextural\r\nAccept: */*\r\nContent-Type: application/octet-stream\r\nContent-Length: %u\r\n\r\n", c.path, server_port, c.body);
		for (uint32_t i = 0; i < c.body; i++) n += snprintf(want + n, sizeof want - n, "%02x", call_body()[i]);
		CHECK(strstr(seen, want));
	}
	for (uint32_t kind = NX_CALL_STUN_NAME; kind < NX_CALL_KINDS; kind++) {
		int end;
		CHECK(call_start(NX_LANE_SHORT, kind, nullptr, 0) == 1);
		while (!(end = call_look(NX_LANE_SHORT, bytes, &got))) nap(2);
		CHECK(end == 200 && got == 4 && !memcmp(bytes, "\x7f\0\0\1", 4));
	}
}

static void bad_calls()
{
	static const struct {
		Mode m;
		int want;
	} answers[] = {
		{MISSING_FILE, 404}, {MOVED, 302}, {MOVED_AWAY, 301}, {BROKEN_SERVER, 500}, {TOO_MANY, 429}, {NOTHING, 204}, {ONE_MORE, NX_CALL_BAD}, {ENDLESS, NX_CALL_BAD},
		{CUT_OFF, NX_CALL_NO_WAY}, {HANGS_UP, NX_CALL_NO_WAY}, {GARBAGE, NX_CALL_BAD}, {CHUNKS, 200}, {NO_LENGTH, 200},
	};
	for (auto &a : answers) {
		set_list(a.m);
		const int end = call(NX_LANE_SHORT, NX_CALL_KNOCK);
		if (end != a.want) fprintf(stderr, "server mode %d: %d, not %d\n", a.m, end, a.want);
		CHECK(end == a.want && got == (end == 200 ? calls[NX_CALL_KNOCK].answer : 0));
	}
	set_list(ONE_MORE);
	CHECK(call(NX_LANE_SHORT, NX_CALL_OPEN) == NX_CALL_BAD);
	set_list(WHOLE);
	CHECK(call(NX_LANE_SHORT, NX_CALL_KNOCK) == 200);
}

static void three_lanes()
{
	set_list(SILENT);
	CHECK(call_start(NX_LANE_WAIT, NX_CALL_WAIT, call_body(), calls[NX_CALL_WAIT].body) == 1);
	nap(300);
	set_list(WHOLE);
	CHECK(call(NX_LANE_SHORT, NX_CALL_KNOCK) == 200 && call(NX_LANE_ACCOUNT, NX_CALL_WHO) == 200);
	CHECK(fetch_list(WHOLE) == NX_FETCH_END && call_look(NX_LANE_WAIT, nullptr, &got) == NX_CALL_RUNNING);
	const uint32_t start = now_ms();
	call_stop(NX_LANE_WAIT);
	call_stop(NX_LANE_WAIT);
	CHECK(now_ms() - start < 50 && call(NX_LANE_WAIT, NX_CALL_WAIT) == 200 && got == calls[NX_CALL_WAIT].answer);
}

static void wrong_starts()
{
	CHECK(!call_start(NX_LANES, NX_CALL_OPEN, call_body(), OPENING) && !call_start(0, 0, call_body(), 0) && !call_start(0, NX_CALL_KINDS, call_body(), 0));
	CHECK(!call_start(0, NX_CALL_OPEN, call_body(), OPENING - 1) && !call_start(0, NX_CALL_OPEN, call_body(), OPENING + 1) && call_look(0, nullptr, &got) == NX_CALL_BAD);
	call_stop(0), call_stop(NX_LANES), call_stop(~0u);
	CHECK(call(0, NX_CALL_KNOCK) == 200 && call_look(0, nullptr, &got) == NX_CALL_BAD);
}

static void no_calls() { CHECK(!call_start(0, NX_CALL_OPEN, call_body(), OPENING) && call_look(0, nullptr, &got) == NX_CALL_BAD); }
static void calls_offline() { CHECK(call(0, NX_CALL_KNOCK) == NX_CALL_NO_WAY); }
static void calls_without_curl() { CHECK(call(0, NX_CALL_KNOCK) == NX_CALL_NO_TOOL && call(0, NX_CALL_KNOCK) == NX_CALL_NO_TOOL); }

static void curl_fence_of_calls()
{
	uint8_t text[NX_CALL_ANSWER_MAX + 1] = {};
	int end;
	CHECK(call_start(NX_LANE_SHORT, NX_CALL_KNOCK, call_body(), calls[NX_CALL_KNOCK].body) == 1);
	while (!(end = call_look(NX_LANE_SHORT, text, &got))) nap(2);
	if (end != 200 || got != 7) fprintf(stderr, "%d\n%s", end, text);
	CHECK(end == 200 && got == 7 && !strcmp((char *)text, "fenced\n"));
}

struct Call {
	uint32_t kind, ticket, size;
	uint8_t body[1000];
};
static Call bad_call;

static void bad_call_packet()
{
	const int helper = only_child(getpid());
	for (int i = 0; i < 400 && !status_has(helper, "Name:\tfoehn-call\n"); i++) nap(2);
	CHECK(running(helper) && status_has(helper, "Name:\tfoehn-call\n"));
	CHECK(send(line(), &bad_call, bad_size, MSG_NOSIGNAL) == (ssize_t)bad_size && gone(helper, 2000));
	CHECK(!call_start(0, NX_CALL_OPEN, call_body(), OPENING) && !call_start(0, NX_CALL_OPEN, call_body(), OPENING));
}

static void start_quietly()
{
	int kept = dup(2), null = open("/dev/null", O_RDWR);
	if (!tracing("")) dup2(null, 2);
	start_helper();
	dup2(kept, 2);
	close(kept), close(null);
}

static pid_t begin(const char *name, void (*run)(), bool with_helper = true)
{
	fflush(stderr);
	pid_t pid = fork();
	if (pid) return pid;
	part = name;
	prctl(PR_SET_PDEATHSIG, SIGKILL, 0, 0, 0);
	if (with_helper) start_quietly();
	run();
	_exit(0);
}

static bool ended(pid_t pid)
{
	int status;
	return waitpid(pid, &status, 0) == pid && WIFEXITED(status) && !WEXITSTATUS(status);
}

static int failed;
static void run(const char *name, void (*f)(), bool with_helper = true) { failed += !ended(begin(name, f, with_helper)); }

static void run_bad_packets()
{
	static const struct {
		Request r;
		size_t size;
	} first[] = {
		{LIST, 0}, {LIST, 1}, {LIST, 12}, {LIST, 47}, {LIST, 49}, {LIST, 1048},
		{{0, 1, 5, 0, {}, {}}, 48}, {{5, 1, 5, 0, {}, {}}, 48}, {{4, 1, 524289, 0, {}, {}}, 48}, {{4, 1, 5, 0, {0, 1}, {}}, 48}, {{~0u, 1, 5, 0, {}, {}}, 48}, {{1, 1, 5, 1, {}, {}}, 48}, {{1, 1, 5, 0, {0, 1}, {}}, 48},
		{{1, 0, 5, 0, {}, {}}, 48}, {{1, 2, 5, 0, {}, {}}, 48}, {{2, ~0u, 5, 0, {}, {}}, 48}, {{1, 1, 0, 0, {}, {}}, 48}, {{1, 1, 65537, 0, {}, {}}, 48}, {{1, 1, ~0u, 0, {}, {}}, 48},
		{{2, 1, 0, 0, {1}, {}}, 48}, {{2, 1, 67108865, 0, {1}, {}}, 48}, {STOP_ONE, 48}, {{3, 0, 0, 0, {}, {}}, 48},
	}, later[] = {
		{LIST, 48}, {{1, 2, 5, 0, {}, {}}, 48}, {{2, 2, 5, 0, {1}, {}}, 48}, {{3, 2, 0, 0, {}, {}}, 48}, {{3, 1, 1, 0, {}, {}}, 48}, {{3, 1, 0, 0, {1}, {}}, 48}, {{3, 1, 0, 7, {}, {}}, 48}, {LIST, 0},
	};
	for (auto &b : first) bad = b.r, bad_size = b.size, run("bad packet", bad_packet);
	set_list(SILENT);
	for (auto &b : later) bad = b.r, bad_size = b.size, run("bad packet during a transfer", bad_packet_later);
	set_list(WHOLE);
	uint32_t seed = 1;
	for (int i = 0; i < 40; i++) {
		for (uint8_t *p = (uint8_t *)&bad; p < bad.more; p++) *p = (seed = seed * 1103515245 + 12345) >> 16;
		bad_size = 48;
		if (i % 2) bad.kind = 1 + i % 4, bad.zero = 0;
		run("random packet", bad_packet);
	}
}

int main(int argc, char **argv)
{
	if (argc > 1 && !strcmp(argv[1], "ask")) {
		start_helper();
		uint32_t start = now_ms();
		int end = fetch(NX_FETCH_LIST, nullptr, 65536);
		return printf("%d after %u ms\n", end, now_ms() - start), 0;
	}
	if (argc != 4) return 2;
	server_port = get_port = atoi(argv[1]);
	fake = argv[2];
	run("good answers", good_answers);
	run("bad answers", bad_answers);
	run("wrong calls", wrong_calls);
	run_bad_packets();
	run("harmless packets", harmless_packets);
	set_list(SILENT);
	run("a file inside a packet", given_file);
	set_list(WHOLE);
	run("stops", stops);
	run("answers that nobody reads", unread);
	run("the helper dies", helper_dies);
	run("the game exits", game_exits, false);
	run("the game is killed", game_killed, false);
	run("the game crashes", game_crashes, false);
	run("the game ends and its line stays open", game_ends_and_its_line_stays, false);
	run("the fence of the helper", helper_fence);
	const char *curl = get_curl;
	get_curl = fake;
	run("the fence of curl", curl_fence);
	run("curl hangs", curl_hangs);
	const char *const none[] = {"/nowhere/curl", "/etc/hosts", "/etc", argv[0]};
	for (const char *path : none) get_curl = path, run("no curl", no_curl);
	get_curl = curl;
	get_port = 1;
	run("nobody there", nobody_there);
	get_port = server_port;
	get_secure = 1;
	run("a server without TLS", not_safe);
	if ((get_port = atoi(argv[3]))) run("a self-made certificate", not_safe);
	get_port = server_port;
	get_secure = 0;
	set_list(DRIPS);
	const pid_t slow[] = {begin("a dripping archive", drips), begin("a silent server", silent), begin("a dripping list", slow_list), begin("an endless head", endless_head)};
	for (pid_t pid : slow) failed += !ended(pid);
	set_list(WHOLE);
	run("no address for calls", no_calls);
	online_host = "127.0.0.1";
	run("good calls", good_calls);
	run("bad calls", bad_calls);
	set_list(WHOLE);
	run("three lanes and a list", three_lanes);
	get_keys = 0;
	run("wrong starts", wrong_starts);
	static const size_t PACKET = 12 + NX_CALL_BODY_MAX;
	static const struct {
		Call c;
		size_t size;
	} calls_refused[] = {
		{{1, 1, OPENING, {}}, 0}, {{1, 1, OPENING, {}}, 12}, {{1, 1, OPENING, {}}, PACKET - 1}, {{1, 1, OPENING, {}}, PACKET + 1}, {{1, 1, OPENING, {}}, 1012}, {{1, 1, OPENING - 1, {}}, PACKET}, {{1, 1, OPENING + 1, {}}, PACKET},
		{{1, 0, OPENING, {}}, PACKET}, {{1, 2, OPENING, {}}, PACKET}, {{0, 1, 0, {}}, PACKET}, {{0, 0, 0, {}}, PACKET}, {{NX_CALL_KINDS, 1, 0, {}}, PACKET}, {{~0u, 1, 0, {}}, PACKET}, {{0, 0, 1, {}}, PACKET},
	};
	for (auto &b : calls_refused) bad_call = b.c, bad_size = b.size, run("bad packet of a call", bad_call_packet);
	get_curl = fake, run("the fence of curl in a call", curl_fence_of_calls);
	get_curl = "/nowhere/curl", run("no curl for calls", calls_without_curl), get_curl = curl;
	get_port = 1, run("nobody answers calls", calls_offline), get_port = server_port;
	if (failed) return fprintf(stderr, "FAIL: %d parts of the helper's checks\n", failed), 1;
	return 0;
}
