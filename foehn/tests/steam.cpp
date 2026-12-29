#include "../src/steam.cpp"
#include <arpa/inet.h>
#include <pwd.h>
#include <stdarg.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <sys/uio.h>
#include <time.h>

static const char *part_name = "start", *router_file, *library_file;
static char home[PATH_MAX], pid_file[PATH_MAX + 32];
static uint32_t pace = 1;
static int port, router_in, router_out;
static pid_t router, stand_in;
static const uint64_t ADA = 0x0110000100000011, BO = 0x0110000100000022, CY = 0x0110000100000033, DAN = 0x0110000100000044, EVE = 0x0110000100000055;

#define CHECK(x) do { if (!(x)) fprintf(stderr, "FAIL: %s: %s:%d: %s (errno %d)\n", part_name, __FILE__, __LINE__, #x, errno), _exit(1); } while (0)

DWORD now_ms()
{
	struct timespec t;
	clock_gettime(CLOCK_MONOTONIC, &t);
	return (t.tv_sec * 1000 + t.tv_nsec / 1000000) * pace;
}

bool tracing(const char *) { return getenv("FOEHN_TRACE"); }
void note(const char *, const char *, ...) {}

void die(const char *fmt, ...)
{
	va_list args;
	va_start(args, fmt);
	vfprintf(stderr, fmt, args);
	va_end(args);
	_exit(1);
}

static void nap(int ms) { usleep(ms * 1000); }

static void write_text(const char *path, const char *text)
{
	const int fd = open(path, O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0600);
	CHECK(fd >= 0 && write(fd, text, strlen(text)) == (ssize_t)strlen(text));
	close(fd);
}

static void steam_starts()
{
	char number[16];
	stand_in = fork();
	if (!stand_in) {
		prctl(PR_SET_PDEATHSIG, SIGKILL, 0, 0, 0);
		for (;;) pause();
	}
	snprintf(number, sizeof number, "%d\n", stand_in);
	write_text(pid_file, number);
}

static void steam_ends()
{
	if (stand_in > 1) kill(stand_in, SIGKILL), waitpid(stand_in, nullptr, 0);
	stand_in = 0;
}

static void put_library(const char *from)
{
	char to[PATH_MAX + 64], buf[65536];
	snprintf(to, sizeof to, "%s/Steam/linux32/steamclient.so", home);
	unlink(to);
	const int in = open(from, O_RDONLY | O_CLOEXEC), out = open(to, O_WRONLY | O_CREAT | O_CLOEXEC, 0600);
	CHECK(in >= 0 && out >= 0);
	for (ssize_t n; (n = read(in, buf, sizeof buf)) > 0;) CHECK(write(out, buf, n) == n);
	close(in);
	close(out);
}

static void start_router(const char *loss, const char *delay)
{
	struct sockaddr_in at = {};
	socklen_t n = sizeof at;
	char number[16], line[32] = "";
	int in[2], out[2], s = socket(AF_INET, SOCK_DGRAM, 0);
	at.sin_family = AF_INET;
	at.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
	CHECK(!bind(s, (struct sockaddr *)&at, sizeof at) && !getsockname(s, (struct sockaddr *)&at, &n));
	port = ntohs(at.sin_port);
	close(s);
	snprintf(number, sizeof number, "%d", port);
	CHECK(!pipe2(in, O_CLOEXEC) && !pipe2(out, O_CLOEXEC));
	router = fork();
	if (!router) {
		prctl(PR_SET_PDEATHSIG, SIGKILL, 0, 0, 0);
		dup2(in[0], 0);
		dup2(out[1], 1);
		execl(router_file, "router", number, loss, delay, nullptr);
		_exit(127);
	}
	close(in[0]);
	close(out[1]);
	router_in = in[1];
	router_out = out[0];
	CHECK(read(router_out, line, 6) == 6 && !strcmp(line, "ready\n"));
}

static void ask_router(const char *text)
{
	if (write(router_in, text, strlen(text)) < 0) fprintf(stderr, "the router is gone\n");
}

static void end_router(bool good)
{
	char told[4096] = "";
	size_t n = 0;
	int status = 0;
	ask_router("count\nstop\n");
	for (ssize_t r; n < sizeof told - 1 && (r = read(router_out, told + n, sizeof told - 1 - n)) > 0;) n += r;
	waitpid(router, &status, 0);
	close(router_in);
	close(router_out);
	if (!good || status || strstr(told, "WRONG") || !strstr(told, "talks 0 ")) fprintf(stderr, "FAIL: %s: the router ends with %x and says:\n%s", part_name, status, told), exit(1);
}

static pid_t play(uint64_t who, void (*test)(), bool fence = true)
{
	char me[64];
	snprintf(me, sizeof me, "%d:%llu", port, (unsigned long long)who);
	setenv("PRETEND_STEAM", me, 1);
	const pid_t p = fork();
	if (!p) {
		prctl(PR_SET_PDEATHSIG, SIGKILL, 0, 0, 0);
		close(router_in);
		close(router_out);
		start_steam_helper();
		if (fence) raise_fence();
		test();
		_exit(0);
	}
	return p;
}


struct Wishes {
	const char *fault = "", *loss = "0", *delay = "5";
	uint32_t speed = 1;
	bool fence = true;
	bool others_well = false;
	void (*dan)() = nullptr, (*eve)() = nullptr;
};

static void run(const char *name, void (*ada)(), void (*bo)() = nullptr, void (*cy)() = nullptr, Wishes w = {})
{
	part_name = name;
	pace = w.speed;
	setenv("PRETEND_FAULT", w.fault, 1);
	start_router(w.loss, w.delay);
	pid_t players[] = {play(ADA, ada, w.fence), 0, 0, 0, 0};
	if (w.others_well) setenv("PRETEND_FAULT", "", 1);
	if (bo) players[1] = play(BO, bo, w.fence);
	if (cy) players[2] = play(CY, cy, w.fence);
	if (w.dan) players[3] = play(DAN, w.dan, w.fence);
	if (w.eve) players[4] = play(EVE, w.eve, w.fence);
	bool good = true;
	for (pid_t p : players) {
		int status = 0;
		if (p > 0) waitpid(p, &status, 0);
		good &= !status;
	}
	nap(700);
	end_router(good);
	printf("steam helper: %s\n", name);
	fflush(stdout);
}

static uint64_t self;

static int look() { return FoehnSteamLook(&self); }

static int look_while(int state, int ms)
{
	int is;
	while ((is = look()) == state && ms > 0) nap(5), ms -= 5;
	return is;
}

static bool look_until(int state, int ms)
{
	for (; ms > 0 && look() != state; ms -= 5) nap(5);
	return look() == state;
}

static pid_t child_of(pid_t p)
{
	char path[64], names[64] = "";
	snprintf(path, sizeof path, "/proc/%d/task/%d/children", p, p);
	const int fd = open(path, O_RDONLY | O_CLOEXEC);
	if (fd < 0) return 0;
	if (read(fd, names, sizeof names - 1) < 0) *names = 0;
	close(fd);
	return atoi(names);
}

static bool alive(pid_t p)
{
	char path[64], line[256] = "";
	snprintf(path, sizeof path, "/proc/%d/stat", p);
	const int fd = open(path, O_RDONLY | O_CLOEXEC);
	if (fd < 0) return false;
	if (read(fd, line, sizeof line - 1) < 0) *line = 0;
	close(fd);
	const char *end = strrchr(line, ')');
	return end && end[2] != 'Z';
}

static bool gone(pid_t p, int ms)
{
	for (; ms > 0 && alive(p); ms -= 5) nap(5);
	return !alive(p);
}

static const char *expected;

static void stays_off()
{
	const uint32_t begin = now_ms();
	CHECK(look() == NX_STEAM_WARMING && !self);
	CHECK(look_while(NX_STEAM_WARMING, 14000) == NX_STEAM_OFF && !self);
	if (strcmp(FoehnSteamWhy(), expected)) fprintf(stderr, "FAIL: %s: it says '%s'\n", part_name, FoehnSteamWhy()), _exit(1);
	const uint32_t took = now_ms() - begin;
	CHECK(strstr(expected, "stood still") ? took > 4000 && took < 13500 : strstr(expected, "relays") ? took > 4000 && took < 9000 : took < 3000);
	uint8_t byte = 1;
	uint64_t from;
	CHECK(!FoehnSteamSend(&BO, NX_STEAM_PLAY, &byte, 1) && FoehnSteamTake(NX_STEAM_PLAY, &from, &byte, 1) == -1);
	FoehnSteamDrop(&BO);
}

static void without(const char *name, const char *why, const char *fault = "")
{
	Wishes w;
	w.fault = fault;
	expected = why;
	run(name, stays_off, nullptr, nullptr, w);
}

static void never_ready()
{
	CHECK(look() == NX_STEAM_WARMING);
	CHECK(look_while(NX_STEAM_WARMING, 1500) == NX_STEAM_WARMING && !self);
}

static void comes_late()
{
	const uint32_t begin = now_ms();
	CHECK(look() == NX_STEAM_WARMING && look_while(NX_STEAM_WARMING, 6000) == NX_STEAM_READY && self == ADA);
	CHECK(now_ms() - begin > 1500);
}

static bool told(int topic, int a, int b, int c)
{
	int32_t line[4];
	bool found = false;
	while (FoehnSteamNews(line)) found |= line[0] == topic && line[1] == a && line[2] == b && line[3] == c;
	return found;
}

static uint8_t pattern(int size, int i) { return size * 7 + i; }

static void send_one(uint64_t to, int box, int size)
{
	uint8_t data[NX_STEAM_LONGEST];
	for (int i = 0; i < size; i++) data[i] = pattern(size, i);
	CHECK(FoehnSteamSend(&to, box, data, size));
}

static int take_one(int box, uint64_t *from, int ms)
{
	uint8_t data[NX_STEAM_LONGEST];
	int n;
	while ((n = FoehnSteamTake(box, from, data, sizeof data)) < 0 && ms > 0) nap(2), ms -= 2;
	for (int i = 0; i < n; i++) CHECK(data[i] == pattern(n, i));
	return n;
}

static int about(uint64_t who)
{
	uint32_t ping;
	const int state = FoehnSteamAbout(&who, &ping);
	CHECK(ping == (state == NX_STEAM_HIDDEN || state == NX_STEAM_SEEN ? 41 : 0));
	return state;
}

static const int sizes[] = {1, 2, 45, 100, 1100, 1200, 1201, 1202};

static void take_all_sizes(uint64_t who)
{
	uint64_t from;
	unsigned seen = 0;
	for (int k = 0; k < 8; k++) {
		const int n = take_one(NX_STEAM_PLAY, &from, 2000);
		for (int i = 0; i < 8; i++)
			if (n == sizes[i]) seen |= 1 << i;
	}
	CHECK(seen == 255 && from == who);
}

static void hosts()
{
	uint64_t from;
	uint8_t data[NX_STEAM_LONGEST + 1] = {};
	CHECK(look_until(NX_STEAM_READY, 4000) && self == ADA && !*FoehnSteamWhy());
	CHECK(told(NX_STEAM_RELAYS, 100, 100, 100));
	CHECK(take_one(NX_STEAM_OPEN, &from, 700) == -1 && about(BO) == NX_STEAM_NOBODY);
	const uint32_t begin = now_ms();
	for (int i = 0; about(BO) != NX_STEAM_HIDDEN; i++, nap(5)) {
		if (i % 10 == 0) send_one(BO, NX_STEAM_OPEN, 45);
		CHECK(now_ms() - begin < 8000);
	}
	send_one(BO, NX_STEAM_OPEN, 45);
	CHECK(told(NX_STEAM_SESSION, NXS_CONNECTED, 0, 16));
	CHECK(take_one(NX_STEAM_OPEN, &from, 2000) == 45 && from == BO);
	for (int size : sizes) send_one(BO, NX_STEAM_PLAY, size);
	take_all_sizes(BO);
	CHECK(!FoehnSteamSend(&BO, NX_STEAM_PLAY, data, 0) && !FoehnSteamSend(&BO, NX_STEAM_PLAY, data, NX_STEAM_LONGEST + 1) && !FoehnSteamSend(&BO, NX_STEAM_BOXES, data, 1));
	const uint64_t nobody = 0x0170000100000022;
	CHECK(!FoehnSteamSend(&nobody, NX_STEAM_PLAY, data, 1));
	send_one(BO, NX_STEAM_PLAY, 9);
	CHECK(take_one(NX_STEAM_PLAY, &from, 2000) == 9);
	FoehnSteamDrop(&BO);
	CHECK(about(BO) == NX_STEAM_NOBODY);
	nap(300);
	CHECK(about(BO) == NX_STEAM_NOBODY);
}

static void joins()
{
	uint64_t from;
	uint8_t small[10];
	CHECK(look_until(NX_STEAM_READY, 4000) && self == BO);
	int opened = 0;
	for (int i = 0; about(ADA) != NX_STEAM_HIDDEN; i++, nap(5)) {
		if (i % 10 == 0) send_one(ADA, NX_STEAM_OPEN, 45);
		CHECK(i < 1600);
	}
	send_one(ADA, NX_STEAM_OPEN, 45);
	while (take_one(NX_STEAM_OPEN, &from, 300) == 45 && from == ADA) opened++;
	CHECK(opened >= 1 && opened <= 11);
	take_all_sizes(ADA);
	for (int size : sizes) send_one(ADA, NX_STEAM_PLAY, size);
	for (int i = 0; i < 1000; i += 5, nap(5)) CHECK(FoehnSteamTake(NX_STEAM_PLAY, &from, small, 8) == -1);
	send_one(ADA, NX_STEAM_PLAY, 9);
	for (int i = 0; i < 400 && about(ADA) != NX_STEAM_NOBODY; i++) nap(5);
	CHECK(about(ADA) == NX_STEAM_NOBODY && look() == NX_STEAM_READY);
}

static volatile uint32_t *handed;

static void hears_everybody(bool reads, uint32_t loudest)
{
	uint64_t from;
	uint32_t was[256], got[256] = {};
	for (int k = 0; k < 256; k++) was[k] = handed[k];
	const uint32_t begin = now_ms();
	const auto came = [&](uint64_t who) { return handed[who % 256] - was[who % 256]; };
	const auto read_all = [&] { while (take_one(NX_STEAM_PLAY, &from, 0) > 0) got[from % 256]++; };
	do {
		take_one(NX_STEAM_OPEN, &from, 0);
		if (reads) read_all();
		nap(10);
		CHECK(now_ms() - begin < 60000);
	} while (came(CY) < 20 || came(BO) < loudest);
	read_all();
	const uint32_t all = came(CY), sure = reads || all < SHARE ? all : (uint32_t)SHARE;
	if (got[CY % 256] + 5 < sure) fprintf(stderr, "FAIL: %s: %u of %u packets of the quiet player\n", part_name, got[CY % 256], all), _exit(1);
	CHECK(got[BO % 256] >= SHARE);
}

static int loud_size = 1, loud_pause = 500;

static void flooded()
{
	static const uint64_t all[] = {BO, CY, DAN, EVE};
	CHECK(look_until(NX_STEAM_READY, 4000));
	for (int i = 0, met = 0; met < (loud_size > 1 ? 4 : 2); i++, nap(5)) {
		met = 0;
		for (uint64_t who : all) {
			if (i % 20 == 0 && (loud_size > 1 || who < DAN)) send_one(who, NX_STEAM_OPEN, 45);
			met += about(who) == NX_STEAM_HIDDEN;
		}
		CHECK(i < 1600);
	}
	hears_everybody(false, 1000);
	hears_everybody(true, 1000);
	hears_everybody(false, 1000);
	for (uint64_t who : all) FoehnSteamDrop(&who);
	nap(200);
}

static void floods()
{
	uint64_t from;
	uint8_t data[NX_STEAM_LONGEST];
	for (int i = 0; i < loud_size; i++) data[i] = pattern(loud_size, i);
	CHECK(look_until(NX_STEAM_READY, 4000));
	for (int i = 0; about(ADA) != NX_STEAM_HIDDEN; i++, nap(5)) {
		if (i % 20 == 0) send_one(ADA, NX_STEAM_OPEN, 45);
		CHECK(i < 1600);
	}
	for (int i = 0; about(ADA) == NX_STEAM_HIDDEN; i++) {
		for (int k = 0; k < 30; k++) FoehnSteamSend(&ADA, NX_STEAM_PLAY, data, loud_size);
		take_one(NX_STEAM_OPEN, &from, 0);
		usleep(loud_pause);
		CHECK(i < 400000);
	}
}

static void talks_slowly()
{
	uint64_t from;
	CHECK(look_until(NX_STEAM_READY, 4000));
	for (int i = 0; i < 200 || about(ADA) == NX_STEAM_HIDDEN; i++, nap(50)) {
		send_one(ADA, about(ADA) == NX_STEAM_HIDDEN ? NX_STEAM_PLAY : NX_STEAM_OPEN, 45);
		take_one(NX_STEAM_OPEN, &from, 0);
		if (about(ADA) != NX_STEAM_HIDDEN && i > 80) break;
	}
}

static void seen()
{
	uint64_t from;
	CHECK(look_until(NX_STEAM_READY, 4000));
	const uint64_t other = BO;
	for (int i = 0; about(other) != NX_STEAM_SEEN; i++, nap(5)) {
		if (i % 20 == 0) send_one(other, NX_STEAM_OPEN, 45);
		take_one(NX_STEAM_OPEN, &from, 0);
		CHECK(i < 1600);
	}
	CHECK(look_while(NX_STEAM_READY, 1000) == NX_STEAM_OFF && about(other) == NX_STEAM_SEEN);
	for (int i = 0; i < 3; i++, nap(5000)) CHECK(look() == NX_STEAM_OFF && !strcmp(FoehnSteamWhy(), "Steam connected without its relays, so it is not used any more"));
	FoehnSteamDrop(&other);
	CHECK(about(other) == NX_STEAM_NOBODY);
}

static void asks_for_a_while()
{
	uint64_t from;
	CHECK(look_until(NX_STEAM_READY, 4000));
	for (int i = 0; i < 50; i++, nap(100)) send_one(ADA, NX_STEAM_OPEN, 45), take_one(NX_STEAM_OPEN, &from, 0);
	CHECK(look() == NX_STEAM_READY && about(ADA) != NX_STEAM_SEEN);
}

static void steam_goes_and_comes()
{
	const pid_t helper = child_of(getpid());
	CHECK(look_until(NX_STEAM_READY, 4000));
	const pid_t in = child_of(helper);
	CHECK(in > 1);
	steam_ends();
	write_text(pid_file, "999999999\n");
	CHECK(look_while(NX_STEAM_READY, 3000) == NX_STEAM_OFF && !self && !strcmp(FoehnSteamWhy(), "Steam is not running") && gone(in, 100));
	nap(1000);
	steam_starts();
	CHECK(look_until(NX_STEAM_READY, 20000) && self == ADA && child_of(helper) != in && !*FoehnSteamWhy());
	steam_ends();
}

static void is_forgotten()
{
	uint64_t from;
	const pid_t helper = child_of(getpid());
	CHECK(look_until(NX_STEAM_READY, 4000));
	const pid_t in = child_of(helper);
	CHECK(in > 1);
	for (int i = 0; i < 90; i++, nap(1000 / pace)) FoehnSteamTake(NX_STEAM_OPEN, &from, &from, 8);
	CHECK(alive(in));
	nap(40000 / pace);
	CHECK(alive(in));
	CHECK(gone(in, 30000 / pace) && alive(helper));
	nap(300);
	const int first = look();
	CHECK(first == NX_STEAM_WARMING);
	CHECK(look_until(NX_STEAM_READY, 4000) && child_of(helper) > 1);
}

static void crashes_late()
{
	const pid_t helper = child_of(getpid());
	CHECK(helper > 1 && !child_of(helper));
	nap(300);
	CHECK(!child_of(helper));
	CHECK(look_until(NX_STEAM_READY, 4000));
	const pid_t in = child_of(helper);
	CHECK(in > 1 && !child_of(in) && !kill(in, SIGSEGV));
	CHECK(look_while(NX_STEAM_READY, 1000) == NX_STEAM_OFF && !strcmp(FoehnSteamWhy(), "Steam's library crashed") && alive(helper));
}

static void freezes()
{
	CHECK(look_until(NX_STEAM_READY, 4000));
	const pid_t in = child_of(child_of(getpid()));
	const uint32_t begin = now_ms();
	CHECK(look_while(NX_STEAM_READY, 9000) == NX_STEAM_OFF && !strcmp(FoehnSteamWhy(), "Steam's library stood still") && gone(in, 100));
	const uint32_t took = now_ms() - begin;
	CHECK(took > 3000 && took < 8000);
}

static void killed_by_others(int how)
{
	int ends[2], status;
	pid_t pids[2];
	CHECK(!pipe(ends));
	const pid_t p = fork();
	if (!p) {
		start_steam_helper();
		CHECK(look_until(NX_STEAM_READY, 4000));
		pids[0] = child_of(getpid());
		pids[1] = child_of(pids[0]);
		CHECK(write(ends[1], pids, sizeof pids) == sizeof pids);
		if (!how) _exit(0);
		for (;;) pause();
	}
	CHECK(read(ends[0], pids, sizeof pids) == sizeof pids && pids[0] > 1 && pids[1] > 1);
	if (how) CHECK(p > 1 && !kill(p, how));
	waitpid(p, &status, 0);
	CHECK(gone(pids[0], 1000) && gone(pids[1], 1000));
}

static void game_ends()
{
	close(game.line);
	killed_by_others(0);
}

static void game_dies()
{
	close(game.line);
	killed_by_others(SIGKILL);
}

static void meet(uint64_t who)
{
	uint64_t from;
	CHECK(look_until(NX_STEAM_READY, 4000));
	for (int i = 0; about(who) != NX_STEAM_HIDDEN; i++, nap(5)) {
		if (i % 20 == 0) send_one(who, NX_STEAM_OPEN, 45);
		CHECK(i < 1600);
	}
	while (take_one(NX_STEAM_OPEN, &from, 200) > 0);
}

static void leaves_at_once()
{
	meet(BO);
	const pid_t in = child_of(child_of(getpid()));
	CHECK(in > 1 && !kill(in, SIGSTOP));
	if (!fork()) nap(150), kill(in, SIGCONT), _exit(0);
}

static void is_left()
{
	meet(ADA);
	for (int i = 0; about(ADA) != NX_STEAM_NOBODY; i++, nap(5)) {
		look();
		CHECK(i < 400);
	}
}

static uint32_t dice()
{
	static uint32_t x = getenv("DICE") ? strtoul(getenv("DICE"), nullptr, 0) : 2463534242;
	x ^= x << 13;
	x ^= x >> 17;
	return x ^= x << 5;
}

union Bent {
	SteamMail mail;
	uint32_t head[6];
	uint8_t raw[HEAD + 4000];
};

static ssize_t bend(Bent &b, int i)
{
	static const uint32_t ends[] = {0, 1, 2, 3, 4, 5, 1202, 1203, 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF};
	for (uint32_t k = 0; k < sizeof b.raw; k++) b.raw[k] = dice();
	if (i % 5 == 0) return dice() % sizeof b.raw;
	b.mail.kind = i % 5 == 1 ? MAIL : 1 + dice() % 4;
	b.mail.box = dice() % 2;
	b.mail.who = b.mail.kind != NEWS && dice() % 3 ? BO : 0;
	b.mail.zero = 0;
	b.mail.size = b.mail.kind == MAIL ? 1 + dice() % NX_STEAM_LONGEST : b.mail.kind == NEWS ? 12 : 0;
	if (i % 5 == 1) b.mail.size = i % 3 ? NX_STEAM_LONGEST + 1 + dice() % 2000 : 0;
	const ssize_t n = HEAD + b.mail.size;
	if (i % 5 == 2) return n + (dice() % 2 ? 1 : -1);
	if (i % 5 > 2) b.head[dice() % 6] = i % 5 == 3 ? ends[dice() % 11] : dice();
	return n;
}

static void bad_orders_outside()
{
	int ended = 0;
	close(game.line);
	for (int i = 0; i < 600; i++) {
		Bent b;
		SteamMail &m = b.mail;
		const ssize_t n = bend(b, i);
		game = {};
		memset(boxes, 0, sizeof boxes);
		start_steam_helper();
		const bool good = n > 0 && n <= (ssize_t)sizeof m && whole(m, n, false);
		CHECK(send(game.line, &b, n, MSG_NOSIGNAL) == n);
		if (!good) {
			struct pollfd p = {game.line, POLLIN, 0};
			CHECK(poll(&p, 1, 2000) == 1 && !recv(game.line, &m, sizeof m, 0) && waitpid(game.helper, nullptr, 0) == game.helper);
			ended++;
		}
		close(game.line);
	}
	CHECK(ended > 300);
	while (waitpid(-1, nullptr, 0) > 0);
}

static void bad_orders_inside()
{
	close(game.line);
	for (int i = 0; i < 24; i++) {
		Bent b;
		ssize_t n;
		do n = bend(b, i); while (n <= 0 || (n <= (ssize_t)sizeof b.mail && whole(b.mail, n, false)));
		game = {};
		memset(boxes, 0, sizeof boxes);
		start_steam_helper();
		CHECK(look_until(NX_STEAM_READY, 4000));
		const pid_t helper = game.helper, in = child_of(helper);
		CHECK(in > 1 && send(game.line, &b, n, MSG_NOSIGNAL) == n);
		CHECK(look_while(NX_STEAM_READY, 2000) == NX_STEAM_OFF && gone(in, 1000) && gone(helper, 1000));
		CHECK(game.line < 0 && look() == NX_STEAM_OFF);
		waitpid(helper, nullptr, 0);
	}
}

static void many_orders()
{
	uint64_t from;
	CHECK(look_until(NX_STEAM_READY, 4000));
	const pid_t in_before = child_of(child_of(getpid()));
	for (int i = 0; i < 60000; i++) {
		SteamMail m;
		for (size_t k = 0; k < sizeof m; k += 4) *(uint32_t *)((uint8_t *)&m + k) = dice();
		const uint64_t who = STEAM_PERSON << 32 | (100 + dice() % 60);
		if (dice() % 50 == 0) FoehnSteamDrop(&who);
		else FoehnSteamSend(&who, dice() % 2, m.data, 1 + dice() % NX_STEAM_LONGEST);
		if (i % 100 == 0) take_one(i / 100 % 2, &from, 0), look(), nap(1);
	}
	for (int i = 0; i < 60; i++) {
		const uint64_t who = STEAM_PERSON << 32 | (100 + i);
		FoehnSteamDrop(&who);
	}
	nap(300);
	CHECK(look() == NX_STEAM_READY && child_of(child_of(getpid())) == in_before);
}

static uint32_t bent_ms()
{
	const char *ms = getenv("BENT_MS");
	return ms ? atoi(ms) : 10000;
}

static void talks_on()
{
	uint64_t from;
	uint8_t data[NX_STEAM_LONGEST] = {};
	CHECK(look_until(NX_STEAM_READY, 4000));
	for (const uint32_t begin = now_ms(); now_ms() - begin < bent_ms() + 1000; usleep(500)) {
		FoehnSteamSend(&ADA, dice() % 2, data, 1 + dice() % NX_STEAM_LONGEST);
		for (int box = 0; box < 2; box++) while (FoehnSteamTake(box, &from, data, sizeof data) > 0);
	}
}

static void bent_answers()
{
	uint64_t from;
	uint32_t ping, got = 0, ready = 0;
	uint8_t data[NX_STEAM_LONGEST] = {};
	for (const uint32_t begin = now_ms(); now_ms() - begin < bent_ms(); usleep(500)) {
		ready += look() == NX_STEAM_READY;
		CHECK(game.line >= 0 && !strstr(FoehnSteamWhy(), "library"));
		const uint64_t who = dice() % 4 ? BO : BO + dice() % 40;
		if (dice() % 2000 == 0) FoehnSteamDrop(&who);
		else FoehnSteamSend(&who, dice() % 2, data, 1 + dice() % NX_STEAM_LONGEST);
		for (int box = 0; box < 2; box++)
			for (int n; (n = FoehnSteamTake(box, &from, data, sizeof data)) >= 0; got++) CHECK(n > 0 && n <= NX_STEAM_LONGEST && from >> 32 == STEAM_PERSON);
		CHECK(FoehnSteamAbout(&who, &ping) <= NX_STEAM_HIDDEN && ping < 60000);
	}
	CHECK(ready > 100 && got > 100);
}

static void bad_news()
{
	uint64_t from;
	uint32_t ping;
	uint8_t data[NX_STEAM_LONGEST];
	int ended = 0;
	close(game.line);
	for (int i = 0; i < 40000; i++) {
		int ends[2];
		Bent b;
		SteamMail &m = b.mail;
		const ssize_t n = bend(b, i);
		if (i == 0 || game.line < 0) {
			CHECK(!socketpair(AF_UNIX, SOCK_SEQPACKET | SOCK_CLOEXEC, 0, ends));
			game.helper = 0;
			game.line = ends[0];
			dup2(ends[1], 100);
			close(ends[1]);
		}
		if (n <= 0) continue;
		const bool good = n <= (ssize_t)sizeof m && whole(m, n, true);
		CHECK(send(100, &b, n, MSG_NOSIGNAL | MSG_DONTWAIT) == n);
		const int state = look();
		CHECK(state >= NX_STEAM_OFF && state <= NX_STEAM_READY && good == (game.line >= 0) && (state == NX_STEAM_READY) == (self != 0));
		CHECK(FoehnSteamAbout(&BO, &ping) <= NX_STEAM_SEEN && ping <= 60000);
		for (int box = 0; box < 3; box++) CHECK(FoehnSteamTake(box, &from, data, 1 + dice() % sizeof data) <= NX_STEAM_LONGEST);
		while (recv(100, &m, sizeof m, MSG_DONTWAIT) > 0);
		ended += !good;
	}
	CHECK(ended > 10000);
	game.line = -1;
	for (int i = 0; i < 2 * RING; i++) {
		SteamMail m = {MAIL, 0, STEAM_PERSON << 32 | (i % 16 + 1), 1, 0, {1}};
		keep_mail(m);
	}
	CHECK(boxes[0].count == RING);
	for (int i = 0; i < PEERS; i++) CHECK(peer(BO + i, true));
	CHECK(!peer(BO + PEERS, true) && peer(BO, true) == &inside.peers[0]);
}

int main(int argc, char **argv)
{
	char path[PATH_MAX + 64], cwd[PATH_MAX];
	const struct passwd *me = getpwuid(getuid());
	if (argc < 4) return 2;
	signal(SIGPIPE, SIG_IGN);
	online_host = "127.0.0.1";
	router_file = argv[1];
	library_file = argv[2];
	CHECK(realpath(argv[3], home) && me && strcmp(home, me->pw_dir) && getcwd(cwd, sizeof cwd));
	unsetenv("SteamAppId");
	unsetenv("SteamGameId");
	unsetenv("SteamPath");
	setenv("HOME", home, 1);
	setenv("PULSE_SERVER", "none", 1);
	static const char *const folders[] = {".steam", ".steam/sdk32", "Steam", "Steam/linux32", "Steam/config"};
	for (const char *f : folders) snprintf(path, sizeof path, "%s/%s", home, f), mkdir(path, 0700);
	snprintf(pid_file, sizeof pid_file, "%s/.steam/steam.pid", home);
	snprintf(path, sizeof path, "%s/.steam/sdk32/steamclient.so", home);
	unlink(path);
	CHECK(!symlink("../../Steam/linux32/steamclient.so", path));
	snprintf(path, sizeof path, "%s/Steam/config/secret.txt", home);
	write_text(path, "secret");
	const char *only = argc > 4 ? argv[4] : "";
	const bool all = !*only;
	unlink(pid_file);
	put_library(library_file);

	if (all || !strcmp(only, "without")) {
		without("no Steam", "Steam is not running");
		write_text(pid_file, "999999999\n");
		without("a Steam that has ended", "Steam is not running");
		steam_starts();
		put_library("/proc/self/exe");
		snprintf(path, sizeof path, "%s/Steam/linux32/steamclient.so", home);
		write_text(path, "this is no library, it is only some text");
		without("a file that is no library", "Steam has no library for 32-bit programs");
		put_library(router_file);
		without("a library for 64-bit programs", "Steam has no library for 32-bit programs");
		put_library(library_file);
		CHECK(!truncate(path, 3000));
		without("half a library", "Steam's library crashed");
		CHECK(!truncate(path, 200));
		without("the first bytes of a library", "Steam's library does not load");
		put_library(library_file);
		without("an old Steam", "Steam's library has no SteamClient020", "old");
		without("nobody signed in", "nobody is signed in to Steam", "nobody");
		without("a missing part", "this Steam lacks a part for playing together", "parts");
		for (const char *f : (const char *const[]){"name", "set", "read"}) without(f, "Steam does not let us hide addresses, so it is not used", f);
		without("no way to the relays", "Steam does not reach its relays", "cannot");
		without("a crash", "Steam's library crashed", "crash");
		Wishes offline;
		offline.fault = "offline";
		run("offline", never_ready, nullptr, nullptr, offline);
		offline.fault = "fails=2500";
		run("relays that answer late", comes_late, nullptr, nullptr, offline);
		offline.fault = "noname=2500";
		run("a name that comes late", comes_late, nullptr, nullptr, offline);
	}
	if (!stand_in) steam_starts();
	if (all || !strcmp(only, "hangs")) {
		without("a hang at the start", "Steam's library stood still", "stall");
		without("a hang in the callbacks", "Steam's library stood still", "hang");
		Wishes w;
		w.fault = "freeze";
		run("a hang later", freezes, nullptr, nullptr, w);
	}
	if (all || !strcmp(only, "flood")) {
		handed = (volatile uint32_t *)mmap(nullptr, 1024, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
		snprintf(path, sizeof path, "%p", (void *)handed);
		CHECK(handed != MAP_FAILED && !setenv("PRETEND_COUNT", path, 1));
		run("a flood of one player", flooded, floods, talks_slowly);
		Wishes w;
		w.dan = w.eve = floods;
		loud_size = NX_STEAM_LONGEST;
		loud_pause = 1500;
		run("a flood of three players with the longest packets", flooded, floods, talks_slowly, w);
		unsetenv("PRETEND_COUNT");
	}
	if (all || !strcmp(only, "talks")) {
		snprintf(path, sizeof path, "%s/Steam/config/secret.txt", home);
		if (getenv("HAS_FENCE")) setenv("PRETEND_SPY", path, 1);
		run("two games", hosts, joins);
		unsetenv("PRETEND_SPY");
		Wishes w;
		w.delay = "60";
		run("two games far away", hosts, joins, nullptr, w);
		w.fault = "slow=4000";
		run("two games that find each other slowly", hosts, joins, nullptr, w);
		w.fault = "";
		w.delay = "5";
		w.fault = "seen";
		w.others_well = true;
		run("an address in sight", seen, asks_for_a_while, nullptr, w);
	}
	if (all || !strcmp(only, "ends")) {
		Wishes w;
		w.fence = false;
		run("a crash later", crashes_late, nullptr, nullptr, w);
		run("one game ends in the middle", leaves_at_once, is_left, nullptr, w);
		run("the game ends", game_ends, nullptr, nullptr, w);
		run("the game is killed", game_dies, nullptr, nullptr, w);
		w.speed = 5;
		run("nobody asks any more", is_forgotten, nullptr, nullptr, w);
		steam_ends();
		steam_starts();
		w.speed = 1;
		run("Steam ends and comes back", steam_goes_and_comes, nullptr, nullptr, w);
		stand_in = 0;
		steam_starts();
	}
	if (all || !strcmp(only, "packets")) {
		Wishes w;
		w.fence = false;
		run("bent orders before the start", bad_orders_outside, nullptr, nullptr, w);
		run("bent orders in play", bad_orders_inside, nullptr, nullptr, w);
		run("60,000 orders", many_orders, nullptr, nullptr, w);
		w.fault = "bent";
		w.others_well = true;
		run("bent answers of the library", bent_answers, talks_on, nullptr, w);
		w.fault = "";
		run("bent news", bad_news, nullptr, nullptr, w);
	}
	steam_ends();
	unlink(pid_file);
	puts("steam helper: pass");
}
