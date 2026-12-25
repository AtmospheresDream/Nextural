#include "../src/foehn.h"
#include "../../src/online/nx_signin.h"
#include <arpa/inet.h>
#include <errno.h>
#include <signal.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

extern const Export signin_exports[];
static const auto sign_start = (int(API *)())signin_exports[0].fn;
static const auto sign_look = (int(API *)(char *))signin_exports[1].fn;
static const auto sign_stop = (void(API *)())signin_exports[2].fn;

static const char *part = "start";
static uint32_t pace = 1;
static char text[NX_SIGN_TEXT];

#define CHECK(x) do { if (!(x)) fprintf(stderr, "FAIL: %s: %s:%d: %s (errno %d)\n", part, __FILE__, __LINE__, #x, errno), _exit(1); } while (0)

DWORD now_ms()
{
	struct timespec t;
	clock_gettime(CLOCK_MONOTONIC, &t);
	return (t.tv_sec * 1000 + t.tv_nsec / 1000000) * pace;
}

bool tracing(const char *) { return false; }
void note(const char *, const char *, ...) {}

void die(const char *fmt, ...)
{
	va_list args;
	va_start(args, fmt);
	vfprintf(stderr, fmt, args);
	va_end(args);
	_exit(1);
}

static int look_until(int state, int ms)
{
	int now;
	while ((now = sign_look(text)) == state && ms > 0) usleep(5000), ms -= 5;
	return now;
}

static unsigned begin(char *state)
{
	unsigned port = 0;
	int end = 0;
	CHECK(sign_start());
	for (int i = 0; i < 400 && !*text; i++) {
		usleep(5000);
		CHECK(sign_look(text) == NX_SIGN_WAITING);
	}
	CHECK(sscanf(text, "http://127.0.0.1:1/account/link?port=%u&state=%32[0-9a-f]%n", &port, state, &end) == 2 && !text[end] && port >= 1024 && strlen(state) == 32);
	return port;
}

static int visit(unsigned port, const char *state, char *answer, size_t room)
{
	struct sockaddr_in at = {};
	at.sin_family = AF_INET;
	at.sin_port = htons(port);
	at.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
	int s = socket(AF_INET, SOCK_STREAM, 0);
	size_t n = 0;
	if (connect(s, (struct sockaddr *)&at, sizeof at)) return close(s), 0;
	dprintf(s, "GET /link?code=K7QM2XRA&state=%s HTTP/1.1\r\nHost: 127.0.0.1:%u\r\n\r\n", state, port);
	for (ssize_t r; n < room - 1 && (r = recv(s, answer + n, room - 1 - n, 0)) > 0;) n += r;
	answer[n] = 0;
	close(s);
	return n > 9 ? atoi(answer + 9) : 0;
}

static int openings(const char *told, int ms)
{
	char line[512];
	int n = 0;
	for (;; ms -= 50) {
		FILE *f = fopen(told, "r");
		for (n = 0; f && fgets(line, sizeof line, f);) n += !strncmp(line, "address ", 8);
		if (f) fclose(f);
		if (n || ms <= 0) return n;
		usleep(50000);
	}
}

static pid_t helper_of(pid_t game)
{
	char path[64], names[64] = "";
	snprintf(path, sizeof path, "/proc/%d/task/%d/children", game, game);
	FILE *f = fopen(path, "r");
	if (f && !fgets(names, sizeof names, f)) *names = 0;
	if (f) fclose(f);
	return atoi(names);
}

static bool alive(pid_t p)
{
	char path[64], line[256] = "";
	snprintf(path, sizeof path, "/proc/%d/stat", p);
	FILE *f = fopen(path, "r");
	if (f && !fgets(line, sizeof line, f)) *line = 0;
	if (f) fclose(f);
	const char *end = strrchr(line, ')');
	return end && end[2] != 'Z';
}

static void run(const char *name, void (*test)(const char *), const char *told, bool fence, uint32_t speed = 1)
{
	int status = -1;
	part = name;
	pace = speed;
	unlink(told);
	const pid_t p = fork();
	if (!p) {
		start_signin_helper();
		if (fence) raise_fence();
		test(told);
		_exit(0);
	}
	waitpid(p, &status, 0);
	if (status) fprintf(stderr, "FAIL: %s ended with %x\n", name, status), exit(1);
}

static void whole(const char *)
{
	char state[33], wrong[33], answer[512];
	const unsigned port = begin(state);
	strcpy(wrong, state);
	wrong[31] ^= 1;
	CHECK(visit(port, wrong, answer, sizeof answer) == 404 && sign_look(text) == NX_SIGN_WAITING);
	CHECK(visit(port, state, answer, sizeof answer) == 303 && strstr(answer, "\r\nLocation: http://127.0.0.1:1/account/link/done\r\n"));
	CHECK(look_until(NX_SIGN_WAITING, 2000) == NX_SIGN_CODE && !strcmp(text, "K7QM2XRA"));
	CHECK(!visit(port, state, answer, sizeof answer));
	int s = socket(AF_INET, SOCK_STREAM, 0);
	CHECK(s >= 0 && listen(s, 1) < 0 && errno == EPERM);
	CHECK(fork() < 0 && execl("/bin/true", "true", nullptr) < 0 && errno == EPERM);
}

static void cancels(const char *)
{
	char state[33], first[33], answer[512];
	const unsigned port = begin(first);
	sign_stop();
	usleep(200000);
	CHECK(!visit(port, first, answer, sizeof answer));
	*text = 0;
	begin(state);
	CHECK(strcmp(first, state));
	sign_stop();
	sign_stop();
}

static void waits_and_counts(const char *told)
{
	char state[33];
	for (int i = 0; i < 4; i++) {
		*text = 0;
		begin(state);
		CHECK(openings(told, 3000) == 1);
	}
	usleep(4000000);
	CHECK(openings(told, 0) == 1);
	usleep(1700000);
	CHECK(openings(told, 0) == 2);
}

static void ten(const char *told)
{
	char state[33];
	for (int i = 0; i < 10; i++) {
		*text = 0;
		begin(state);
		usleep(400000);
		CHECK(openings(told, 0) == i + 1);
	}
	CHECK(sign_start() && look_until(NX_SIGN_WAITING, 2000) == NX_SIGN_FAILED && openings(told, 0) == 10);
}

static void bad_order(const char *)
{
	const pid_t helper = helper_of(getpid());
	CHECK(helper > 1 && alive(helper));
	for (int fd = 0; fd < 64; fd++) {
		int type = 0;
		socklen_t n = sizeof type;
		if (!getsockopt(fd, SOL_SOCKET, SO_TYPE, &type, &n) && type == SOCK_SEQPACKET) CHECK(send(fd, "http://evil.example", 19, 0) == 19);
	}
	for (int i = 0; i < 200 && alive(helper); i++) usleep(5000);
	CHECK(!alive(helper) && !sign_start());
}

static void game_dies(const char *told)
{
	char line[256];
	int ends[2], browser = 0;
	pid_t pids[2];
	CHECK(!pipe(ends));
	const pid_t game = fork();
	if (!game) {
		char state[33];
		start_signin_helper();
		pids[0] = helper_of(getpid());
		pids[1] = begin(state);
		CHECK(write(ends[1], pids, sizeof pids) == sizeof pids);
		for (;;) pause();
	}
	CHECK(game > 1 && read(ends[0], pids, sizeof pids) == sizeof pids && pids[0] > 1 && openings(told, 3000) == 1);
	kill(game, SIGKILL);
	waitpid(game, nullptr, 0);
	for (int i = 0; i < 200 && alive(pids[0]); i++) usleep(5000);
	char answer[512];
	CHECK(!alive(pids[0]) && !visit(pids[1], "00112233445566778899aabbccddeeff", answer, sizeof answer));
	usleep(300000);
	FILE *f = fopen(told, "r");
	while (f && fgets(line, sizeof line, f)) sscanf(line, "pid %d", &browser);
	CHECK(browser > 1 && browser != game && alive(browser));
	for (int i = 0; i < 1000 && alive(browser); i++) usleep(5000);
	CHECK(!alive(browser));
}

static void late(const char *)
{
	char state[33];
	begin(state);
	CHECK(look_until(NX_SIGN_WAITING, 5000) == NX_SIGN_WAITING && look_until(NX_SIGN_WAITING, 4000) == NX_SIGN_LATE);
}

int main(int, char **argv)
{
	const char *told = argv[1];
	setenv("LD_PRELOAD", "", 1);
	setenv("SDL_VIDEODRIVER", "x11", 1);
	setenv("__GLX_VENDOR_LIBRARY_NAME", "mesa", 1);
	run("whole", whole, told, true);
	char line[512];
	CHECK(openings(told, 3000) == 1);
	usleep(300000);
	FILE *f = fopen(told, "r");
	int right = 0;
	while (f && fgets(line, sizeof line, f)) {
		right += !strcmp(line, "words 1\n") || !strcmp(line, "files 0 1 2\n") || !strcmp(line, "null 3\n") || !strcmp(line, "NoNewPrivs:\t0\n") || !strcmp(line, "Seccomp:\t0\n") || !strcmp(line, "own session\n");
		CHECK(strncmp(line, "LD_", 3) && strncmp(line, "SDL_", 4) && strncmp(line, "__", 2));
		if (!strncmp(line, "HOME=", 5)) right += 10;
	}
	if (right != 16) fprintf(stderr, "FAIL: the browser starts wrong (%d), see %s\n", right, told), exit(1);
	fclose(f);
	run("cancel", cancels, told, true);
	run("wrong order", bad_order, told, false);
	run("the game dies", game_dies, told, false);
	run("five seconds", waits_and_counts, told, false);
	run("ten times", ten, told, false, 20);
	run("ten minutes", late, told, false, 100);
	puts("sign-in helper: pass");
}
