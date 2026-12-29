#include "modules.h"
#include "../../src/net/nx_steam.h"
#include "../../src/online/nx_online_keys.h"
#include "steam_calls.h"
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <linux/sockios.h>
#include <poll.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/prctl.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <unistd.h>

enum : uint32_t { START = 1, STATE = 1, MAIL, DROP, ABOUT = 3, NEWS };
enum { FIRST_MS = 10000, LIFE_MS = 5000, AGAIN_MS = 10000, IDLE_MS = 60000, WANTED_MS = 5000, BYE_MS = 500 };
enum { HEAD = 24, PEERS = 128, SHARE = 64, FEW = 8, RING = 512, LINE_BYTES = 212992, WRONG = 99, LINES = 16 };

struct SteamMail {
	uint32_t kind, box;
	uint64_t who;
	uint32_t size, zero;
	uint8_t data[NX_STEAM_LONGEST];
};
static_assert(offsetof(SteamMail, data) == HEAD, "packets of the Steam helper");

enum Step { NONE, RUNS, LIBRARY, FENCE, LOADS, CLIENT, PIPE, USER, PARTS, HIDES, RELAYS, CERTIFICATE, NAME, SHOWN, CRASHED, STOOD_STILL, STEPS };
static const char *const steps[STEPS][2] = {
	{},
	{"Steam runs", "Steam is not running"},
	{"its library for 32-bit programs is there", "Steam has no library for 32-bit programs"},
	{"the fence around the helper stands", "the fence around the helper cannot be raised"},
	{"the library loads", "Steam's library does not load"},
	{"it has SteamClient020", "Steam's library has no SteamClient020"},
	{"Steam answers", "Steam does not answer its library"},
	{"a player is signed in", "nobody is signed in to Steam"},
	{"it has all parts for playing together", "this Steam lacks a part for playing together"},
	{"direct connections are off, addresses stay hidden", "Steam does not let us hide addresses, so it is not used"},
	{"Steam's relays answer", "Steam does not reach its relays"},
	{"Steam has given a certificate", "Steam gives no certificate for this player"},
	{"Steam says who the player is", "Steam does not say who the player is"},
	{"", "Steam connected without its relays, so it is not used any more"},
	{"", "Steam's library crashed"},
	{"", "Steam's library stood still"},
};

static bool whole(const SteamMail &m, ssize_t n, bool for_game)
{
	if (n < HEAD || m.zero) return false;
	if (m.kind == NEWS) return for_game && !m.who && m.box < NX_STEAM_TOPICS && m.size == 3 * sizeof(int32_t) && n == (ssize_t)(HEAD + m.size);
	if ((m.kind == MAIL ? m.size - 1 >= NX_STEAM_LONGEST || n != (ssize_t)(HEAD + m.size) : n != HEAD)) return false;
	const bool person = m.who >> 32 == STEAM_PERSON;
	if (m.kind == MAIL) return person && m.box < NX_STEAM_BOXES;
	if (!for_game) return !m.box && !m.size && (m.kind == START ? !m.who : m.kind == DROP && person);
	if (m.kind == STATE) return m.box <= NX_STEAM_READY && m.size < STEPS && (m.box == NX_STEAM_READY ? person : !m.who);
	return m.kind == ABOUT && person && m.box <= NX_STEAM_SEEN && m.size <= 60000;
}

static bool post(int line, uint32_t kind, uint32_t box, uint64_t who, uint32_t size, const void *data = nullptr)
{
	SteamMail m;
	m.kind = kind, m.box = box, m.who = who, m.size = size, m.zero = 0;
	if (data) memcpy(m.data, data, size);
	const ssize_t all = HEAD + (data ? size : 0);
	return send(line, &m, all, MSG_NOSIGNAL | MSG_DONTWAIT) == all;
}

struct Peer {
	uint64_t who;
	uint32_t state, ping, sent, told, waiting;
	bool open, asked;
	int32_t was[3];
};

static struct {
	SteamClient *client;
	SteamUtils *utils;
	SteamNetwork *network;
	SteamMessages *messages;
	SteamSockets *sockets;
	bool (*next)(int pipe, SteamNews *news, int *call);
	void (*done)(int pipe);
	int pipe, user, life;
	bool talks;
	uint32_t now, wanted, failed;
	int32_t relays_were[3], login_was[3], sent_was[3];
	Peer peers[PEERS];
} inside;

static void tell(uint32_t topic, int32_t was[3], int32_t a, int32_t b = 0, int32_t c = 0)
{
	const int32_t line[] = {a, b, c};
	if (memcmp(was, line, sizeof line) && !inside.talks && post(HELPER_LINE, NEWS, topic, 0, sizeof line, line)) memcpy(was, line, sizeof line);
}

static bool step(Step s, bool good)
{
	if (inside.talks) printf("%s  %s\n", good ? "yes" : "NO ", steps[s][!good]), fflush(stdout);
	if (!good) _exit(s);
	return good;
}

static bool in_home(const char *name, char *path)
{
	const char *home = getenv("HOME");
	return home && *home == '/' && (size_t)snprintf(path, PATH_MAX, "%s/%s", home, name) < PATH_MAX;
}

static bool steam_runs()
{
	char path[PATH_MAX], text[16] = "";
#ifdef NX_ONLINE_TEST_MARK
	if (!getenv("PRETEND_STEAM")) return false;
#endif
	const int fd = in_home(".steam/steam.pid", path) ? open(path, O_RDONLY | O_CLOEXEC | O_NONBLOCK) : -1;
	if (fd < 0) return false;
	const ssize_t n = read(fd, text, sizeof text - 1);
	close(fd);
	const int pid = n > 0 ? atoi(text) : 0;
	snprintf(path, sizeof path, "/proc/%d", pid);
	return pid > 1 && !access(path, F_OK);
}

static bool find_library(char *real)
{
	static const char *const places[] = {".steam/sdk32/steamclient.so", ".steam/steam/linux32/steamclient.so", ".local/share/Steam/linux32/steamclient.so"};
	for (const char *place : places) {
		char path[PATH_MAX];
		uint8_t head[20] = {};
		const int fd = in_home(place, path) && realpath(path, real) ? open(real, O_RDONLY | O_CLOEXEC | O_NONBLOCK) : -1;
		if (fd < 0) continue;
		const ssize_t n = read(fd, head, sizeof head);
		close(fd);
		if (n == sizeof head && !memcmp(head, "\x7F" "ELF\1\1", 6) && head[18] == 3 && !head[19]) return true;
	}
	return false;
}

static nxs_identity person(uint64_t who)
{
	nxs_identity id = {NXS_ID_STEAM, sizeof who, {}};
	id.u.steam = who;
	return id;
}

static bool hides_addresses()
{
	static const int limits[][2] = {{NXS_RECEIVE_BYTES, 262144}, {NXS_RECEIVE_MESSAGES, 256}, {NXS_RECEIVE_LONGEST, 1300}};
	int type = 0, scope = 0, value = 0;
	size_t size = sizeof value;
	const char *name = inside.network->describe(NXS_ICE, &type, &scope);
	if (!name || !strstr(name, "ICE_Enable") || !inside.network->set(NXS_ICE, NXS_GLOBAL, 0, NXS_INT32, &value)) return false;
	value = -1, type = 0;
	if (inside.network->get(NXS_ICE, NXS_GLOBAL, 0, &type, &value, &size) <= 0 || type != NXS_INT32 || size != sizeof value || value) return false;
	for (auto &limit : limits) inside.network->set(limit[0], NXS_GLOBAL, 0, NXS_INT32, &limit[1]);
	return true;
}

template <class T> static bool part(T *&to, int user, const char *version)
{
	to = (T *)inside.client->part(user, inside.pipe, version);
	return to;
}

static void open_steam(bool fenced)
{
	char library[PATH_MAX], app[16];
	step(RUNS, steam_runs());
	step(LIBRARY, find_library(library));
	if (fenced) step(FENCE, fence_steam(library));
	snprintf(app, sizeof app, "%d", NX_STEAM_APP);
	setenv("SteamAppId", app, 1);
	setenv("SteamGameId", app, 1);
	void *so = dlopen(library, RTLD_NOW | RTLD_LOCAL);
	if (!so && inside.talks) printf("     %s\n", dlerror());
	step(LOADS, so);
	const auto create = (void *(*)(const char *, int *))dlsym(so, "CreateInterface");
	inside.next = (bool (*)(int, SteamNews *, int *))dlsym(so, "Steam_BGetCallback");
	inside.done = (void (*)(int))dlsym(so, "Steam_FreeLastCallback");
	step(CLIENT, create && (inside.client = (SteamClient *)create("SteamClient020", nullptr)));
	inside.pipe = inside.client->open_pipe();
	step(PIPE, inside.pipe);
	inside.user = inside.client->join_user(inside.pipe);
	step(USER, inside.user);
	step(PARTS, part(inside.network, 0, "SteamNetworkingUtils004") && part(inside.sockets, inside.user, "SteamNetworkingSockets012") &&
		part(inside.messages, inside.user, "SteamNetworkingMessages002"));
	part(inside.utils, 0, "SteamUtils010");
	step(HIDES, hides_addresses());
	inside.network->measure(1e10f);
	inside.sockets->sign_in();
}

static void pump()
{
	SteamNews news;
	int call;
	if (inside.utils) inside.utils->run_frame();
	for (int i = 0; i < 256 && inside.next && inside.done && inside.next(inside.pipe, &news, &call); i++) inside.done(inside.pipe);
}

static uint32_t readiness(uint64_t *self, Step *why)
{
	nxs_network network = {};
	const int got[] = {inside.network->relays(&network), inside.sockets->signed_in(nullptr)};
	*self = 0;
	*why = NONE;
	tell(NX_STEAM_RELAYS, inside.relays_were, got[0], network.config, network.any);
	tell(NX_STEAM_LOGIN, inside.login_was, got[1]);
	for (int i = 0; i < 2; i++) {
		if (got[i] != NXS_NETWORK_FAILED && got[i] != NXS_NETWORK_CANNOT) continue;
		if (!inside.failed) inside.failed = inside.now | 1;
		if ((int)(inside.now - inside.failed) < NX_STEAM_FAILS_MS) return NX_STEAM_WARMING;
		return *why = i ? CERTIFICATE : RELAYS, NX_STEAM_OFF;
	}
	inside.failed = 0;
	if (got[0] != NXS_NETWORK_READY || got[1] != NXS_NETWORK_READY) return NX_STEAM_WARMING;
	nxs_identity id = {};
	if (!inside.sockets->own(&id) || id.type != NXS_ID_STEAM || id.u.steam >> 32 != STEAM_PERSON) return NX_STEAM_WARMING;
	*self = id.u.steam;
	return NX_STEAM_READY;
}

static int since(uint32_t then) { return inside.now - then; }

static Peer *peer(uint64_t who, bool make)
{
	Peer *empty = nullptr;
	for (Peer &p : inside.peers) {
		if (p.who == who) return &p;
		if (!p.who && !empty) empty = &p;
	}
	if (!make || !empty) return nullptr;
	*empty = {};
	empty->who = who;
	return empty;
}

[[noreturn]] static void let_go(int code)
{
	for (Peer &p : inside.peers)
		if (p.who) inside.messages->close(person(p.who));
	inside.client->leave_user(inside.pipe, inside.user);
	inside.client->close_pipe(inside.pipe);
	_exit(code);
}

static void look_at(Peer &p)
{
	static const uint8_t nowhere[sizeof(nxs_address::ip)] = {};
	nxs_info info = {};
	nxs_quick quick = {};
	const int state = inside.messages->look(person(p.who), &info, &quick);
	tell(NX_STEAM_SESSION, p.was, state, info.end, info.flags);
	const uint32_t ping = quick.ping > 0 && quick.ping < 60000 ? quick.ping : 0;
	p.open = state == NXS_CONNECTED;
	uint32_t next = p.open ? NX_STEAM_HIDDEN : state == NXS_CONNECTING || state == NXS_FINDING_ROUTE ? NX_STEAM_CONNECTING : NX_STEAM_NOBODY;
	if (memcmp(info.address.ip, nowhere, sizeof nowhere)) next = NX_STEAM_SEEN;
	const bool changed = next != p.state || !p.told;
	p.state = next;
	p.ping = ping;
	if ((changed || since(p.told) >= 2000) && post(HELPER_LINE, ABOUT, p.state, p.who, p.ping)) p.told = inside.now | 1;
	if (p.state == NX_STEAM_SEEN) let_go(SHOWN);
}

static void send_mail(const SteamMail &m)
{
	Peer *p = peer(m.who, true);
	if (!p) return;
	if (!p->open && p->asked) {
		look_at(*p);
		if (!p->open && since(p->sent) < 900) return;
	}
	const int result = inside.messages->send(person(m.who), m.data, m.size, NXS_SEND_FLAGS, m.box);
	if (result != 1) tell(NX_STEAM_SENT, inside.sent_was, result);
	p->sent = inside.now;
	p->asked = true;
}

static void close_session(uint64_t who)
{
	inside.messages->close(person(who));
	if (Peer *p = peer(who, false)) *p = {};
	post(HELPER_LINE, ABOUT, NX_STEAM_NOBODY, who, 0);
}

static void read_orders()
{
	SteamMail m;
	for (int i = 0; i < 256; i++) {
		const ssize_t n = recv(HELPER_LINE, &m, sizeof m, MSG_TRUNC | MSG_DONTWAIT);
		if (n < 0 && (errno == EAGAIN || errno == EINTR)) return;
		if (n <= 0) let_go(NONE);
		if (!whole(m, n, false)) let_go(WRONG);
		inside.wanted = inside.now;
		if (m.kind == MAIL) send_mail(m);
		else if (m.kind == DROP) close_session(m.who);
	}
}

static bool has_room(const Peer &p)
{
	int unread = 0;
	return p.waiting < FEW || (p.waiting < SHARE && !ioctl(HELPER_LINE, SIOCOUTQ, &unread) && unread < LINE_BYTES);
}

static void bring_mail(int box)
{
	nxs_message *got[32];
	for (int round = 0, n = 32; round < 64 && n == 32; round++) {
		n = inside.messages->take(box, got, 32);
		for (int i = 0; i < n; i++) {
			const nxs_message &m = *got[i];
			Peer *p = m.who.type == NXS_ID_STEAM && m.who.u.steam ? peer(m.who.u.steam, false) : nullptr;
			if (p && m.size > 0 && m.size <= NX_STEAM_LONGEST && has_room(*p) && post(HELPER_LINE, MAIL, box, p->who, m.size, m.data)) p->waiting++;
			got[i]->release(got[i]);
		}
	}
}

static bool any_peers()
{
	for (const Peer &p : inside.peers)
		if (p.who) return true;
	return false;
}

[[noreturn]] static void run_inside(pid_t outside, int life)
{
	prctl(PR_SET_PDEATHSIG, SIGKILL, 0, 0, 0);
	if (getppid() != outside) _exit(0);
	inside.life = life;
	open_steam(true);
	prctl(PR_SET_NAME, "foehn-steam-in", 0, 0, 0);
	inside.wanted = now_ms();
	uint32_t pumped = inside.wanted - 1000, looked = pumped, told = pumped;
	for (;;) {
		int unread = 0;
		struct pollfd p = {HELPER_LINE, POLLIN, 0};
		const bool busy = any_peers();
		poll(&p, 1, busy ? 2 : 50);
		inside.now = now_ms();
		if (p.revents) read_orders();
		if (since(pumped) >= 20) pump(), pumped = inside.now;
		if (!ioctl(HELPER_LINE, SIOCOUTQ, &unread) && !unread)
			for (Peer &peer : inside.peers) peer.waiting = 0;
		for (int box = 0; busy && box < NX_STEAM_BOXES; box++) bring_mail(box);
		if (busy && since(looked) >= 100) {
			looked = inside.now;
			for (Peer &peer : inside.peers)
				if (peer.who) look_at(peer);
		}
		if (since(told) < 1000) continue;
		uint64_t self;
		Step why;
		if (!steam_runs()) _exit(RUNS);
		if (since(inside.wanted) >= IDLE_MS) let_go(NONE);
		const uint32_t state = readiness(&self, &why);
		post(HELPER_LINE, STATE, state, self, why);
		if (write(life, "", 1) < 0 && errno != EAGAIN) _exit(0);
		told = inside.now;
	}
}

[[noreturn]] static void run_helper(int line, pid_t game)
{
	const int end = settle_helper(line, game, "foehn-steam");
	if (end >= 0) prctl(PR_SET_PDEATHSIG, 0, 0, 0, 0);
	pid_t in = 0;
	uint32_t started = 0, heard = 0, last = NONE;
	int life = -1, patience = 0;
	if (!fence_steam_helper()) _exit(1);
	for (;;) {
		struct pollfd p[] = {{HELPER_LINE, (short)(in ? 0 : POLLIN), 0}, {end, POLLIN, 0}, {life, POLLIN, 0}};
		SteamMail m;
		char beats[64];
		poll(p, 3, in ? 250 : -1);
		if (p[1].revents || p[0].revents & ~POLLIN) {
			struct pollfd bye = {life, 0, 0};
			if (in) poll(&bye, 1, BYE_MS);
			_exit(0);
		}
		const uint32_t now = now_ms();
		if (!in) {
			if (!p[0].revents) continue;
			const ssize_t n = recv(HELPER_LINE, &m, sizeof m, MSG_TRUNC | MSG_DONTWAIT);
			if (n < 0 && (errno == EAGAIN || errno == EINTR)) continue;
			if (!whole(m, n, false)) _exit(0);
			if (m.kind != START) continue;
			int ends[2];
			if (last == SHOWN || (started && (int)(now - started) < AGAIN_MS) || pipe2(ends, O_CLOEXEC | O_NONBLOCK)) {
				post(HELPER_LINE, STATE, NX_STEAM_OFF, 0, last);
				continue;
			}
			const pid_t self = getpid();
			started = now | 1;
			in = fork();
			if (!in) {
				close(ends[0]);
				run_inside(self, ends[1]);
			}
			close(ends[1]);
			if (in < 0) {
				in = 0;
				close(ends[0]);
				continue;
			}
			life = ends[0];
			heard = now;
			patience = FIRST_MS;
			continue;
		}
		ssize_t n = p[2].revents ? read(life, beats, sizeof beats) : -1;
		if (n > 0) heard = now, patience = LIFE_MS;
		const bool still = n < 0 && (int)(now - heard) >= patience;
		if (n && !still) continue;
		int status = 0;
		if (still) kill(in, SIGKILL);
		while (waitpid(in, &status, 0) < 0 && errno == EINTR);
		close(life);
		life = -1;
		in = 0;
		const int code = WIFEXITED(status) ? WEXITSTATUS(status) : CRASHED;
		if (code == WRONG) _exit(0);
		last = still ? STOOD_STILL : code < STEPS ? code : CRASHED;
		post(HELPER_LINE, STATE, NX_STEAM_OFF, 0, last);
	}
}

struct Ring {
	uint32_t head, count;
	SteamMail mail[RING];
};

static struct {
	pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
	pid_t helper = 0;
	int line = -1;
	bool began = false;
	uint32_t state = NX_STEAM_OFF, why = NONE, asked = 0, looked = 0;
	uint64_t self = 0;
	uint32_t line_at = 0, lines = 0;
	int32_t news[LINES][4] = {};
	struct {
		uint64_t who;
		uint32_t state, ping;
	} about[PEERS] = {};
} game;
static Ring boxes[NX_STEAM_BOXES];

struct Turn {
	Turn() { pthread_mutex_lock(&game.lock); }
	~Turn() { pthread_mutex_unlock(&game.lock); }
};

void start_steam_helper()
{
	const pid_t self = getpid();
	int ends[2], room = LINE_BYTES;
	if (!*NX_ONLINE_HOST || socketpair(AF_UNIX, SOCK_SEQPACKET | SOCK_CLOEXEC, 0, ends)) return;
	for (int e : ends) setsockopt(e, SOL_SOCKET, SO_SNDBUF, &room, sizeof room);
	game.helper = fork();
	if (!game.helper) run_helper(ends[1], self);
	close(ends[1]);
	if (game.helper > 0) game.line = ends[0];
	else close(ends[0]);
}

static void lose_helper()
{
	note("steam", "the helper has stopped");
	close(game.line);
	waitpid(game.helper, nullptr, WNOHANG);
	game.line = -1;
	game.state = NX_STEAM_OFF;
	game.self = 0;
}

static void keep_mail(const SteamMail &m)
{
	Ring &r = boxes[m.box];
	uint32_t waiting = 0;
	for (uint32_t i = 0; i < r.count; i++) waiting += r.mail[(r.head + i) % RING].who == m.who;
	if (r.count == RING || waiting == SHARE) return;
	memcpy(&r.mail[(r.head + r.count++) % RING], &m, HEAD + m.size);
}

static void keep_about(const SteamMail &m)
{
	auto *place = &game.about[0];
	for (auto &a : game.about) {
		if (a.who == m.who) {
			place = &a;
			break;
		}
		if (a.state == NX_STEAM_NOBODY) place = &a;
	}
	*place = {m.who, m.box, m.size};
}

static void keep_news(const SteamMail &m)
{
	if (game.lines == LINES) return;
	int32_t *line = game.news[(game.line_at + game.lines++) % LINES];
	line[0] = m.box;
	memcpy(line + 1, m.data, 3 * sizeof *line);
}

static void read_news()
{
	SteamMail m;
	for (int i = 0; game.line >= 0 && i < 2 * RING; i++) {
		const ssize_t n = recv(game.line, &m, sizeof m, MSG_TRUNC | MSG_DONTWAIT);
		if (n < 0 && (errno == EAGAIN || errno == EINTR)) return;
		if (!whole(m, n, true)) return lose_helper();
		if (m.kind == MAIL) keep_mail(m);
		else if (m.kind == ABOUT) keep_about(m);
		else if (m.kind == NEWS) keep_news(m);
		else {
			if (m.size && m.size != game.why) fprintf(stderr, "foehn: no way through Steam: %s\n", steps[m.size][1]);
			if (m.size || m.box == NX_STEAM_READY) game.why = m.size;
			game.state = m.box;
			game.self = m.who;
		}
	}
}

static void want_steam()
{
	const uint32_t now = now_ms();
	if (game.line < 0 || (game.began && (int)(now - game.asked) < WANTED_MS)) return;
	if (!post(game.line, START, 0, 0, 0)) return;
	game.asked = now;
	game.began = true;
}

static int API FoehnSteamLook(uint64_t *self)
{
	Turn turn;
	const uint32_t now = now_ms();
	read_news();
	if (game.line >= 0 && game.state == NX_STEAM_OFF && game.why != SHOWN && (!game.began || (int)(now - game.looked) >= AGAIN_MS)) {
		game.state = NX_STEAM_WARMING;
		game.why = NONE;
	}
	want_steam();
	game.looked = now;
	*self = game.self;
	return game.state;
}

static int API FoehnSteamSend(const uint64_t *to, uint32_t box, const void *data, uint32_t size)
{
	Turn turn;
	if (game.state == NX_STEAM_OFF || *to >> 32 != STEAM_PERSON || box >= NX_STEAM_BOXES || size - 1 >= NX_STEAM_LONGEST) return 0;
	return post(game.line, MAIL, box, *to, size, data);
}

static int API FoehnSteamTake(uint32_t box, uint64_t *from, void *data, uint32_t room)
{
	Turn turn;
	if (box >= NX_STEAM_BOXES) return -1;
	read_news();
	if (game.state != NX_STEAM_OFF) want_steam();
	Ring &r = boxes[box];
	while (r.count) {
		const SteamMail &m = r.mail[r.head];
		r.head = (r.head + 1) % RING;
		r.count--;
		if (m.size > room) continue;
		*from = m.who;
		memcpy(data, m.data, m.size);
		return m.size;
	}
	return -1;
}

static void API FoehnSteamDrop(const uint64_t *who)
{
	Turn turn;
	for (auto &a : game.about)
		if (a.who == *who) a = {};
	if (game.line >= 0 && *who >> 32 == STEAM_PERSON) post(game.line, DROP, 0, *who, 0);
}

static int API FoehnSteamAbout(const uint64_t *who, uint32_t *ping)
{
	Turn turn;
	read_news();
	*ping = 0;
	for (const auto &a : game.about)
		if (a.who == *who && (game.state != NX_STEAM_OFF || a.state == NX_STEAM_SEEN)) return *ping = a.ping, a.state;
	return NX_STEAM_NOBODY;
}

static const char *API FoehnSteamWhy()
{
	Turn turn;
	return game.why ? steps[game.why][1] : "";
}

static int API FoehnSteamNews(int32_t *out)
{
	Turn turn;
	if (!game.lines) return 0;
	memcpy(out, game.news[game.line_at], sizeof game.news[0]);
	game.line_at = (game.line_at + 1) % LINES;
	game.lines--;
	return 1;
}

const Export steam_exports[] = {
	FN(FoehnSteamLook), FN(FoehnSteamSend), FN(FoehnSteamTake), FN(FoehnSteamDrop), FN(FoehnSteamAbout), FN(FoehnSteamWhy), FN(FoehnSteamNews),
	{},
};

[[noreturn]] static void check_inside(bool fenced)
{
	uint64_t self;
	Step why = NONE;
	uint32_t state = NX_STEAM_WARMING;
	inside.talks = true;
	open_steam(fenced);
	const uint32_t begin = now_ms();
	while (state == NX_STEAM_WARMING && now_ms() - begin < 30000) {
		pump();
		usleep(20000);
		inside.now = now_ms();
		state = readiness(&self, &why);
	}
	const int relays = inside.network->relays(nullptr), certificate = inside.sockets->signed_in(nullptr);
	printf("     after %.1f s: relays %d, certificate %d\n", (now_ms() - begin) / 1000.0, relays, certificate);
	inside.client->leave_user(inside.pipe, inside.user);
	step(RELAYS, relays == NXS_NETWORK_READY);
	step(CERTIFICATE, certificate == NXS_NETWORK_READY);
	step(NAME, state == NX_STEAM_READY);
	_exit(0);
}

int check_steam()
{
	static const bool ways[] = {true, false};
	for (bool fenced : ways) {
		int status = 0;
		if (!fenced) puts("\nOnce more, without the fence around the helper:");
		fflush(stdout);
		const pid_t in = fork();
		if (!in) check_inside(fenced);
		if (in < 0 || waitpid(in, &status, 0) != in) return 1;
		if (!status) {
			puts(fenced ? "Steam is ready." : "Steam is ready, but only without the fence. Please report this.");
			return 0;
		}
		if (!WIFEXITED(status)) printf("NO   %s\n", steps[CRASHED][1]);
		else if (WEXITSTATUS(status) <= LIBRARY) return 1;
	}
	return 1;
}
