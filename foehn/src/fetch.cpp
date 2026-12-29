#include "modules.h"
#include "../../src/get/nx_fetch.h"
#include "../../src/get/nx_get_keys.h"
#include "../../src/online/nx_call.h"
#include "../../src/online/nx_online_keys.h"
#include <elf.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <netdb.h>
#include <poll.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/resource.h>
#include <sys/socket.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>

#ifndef NX_GET_CURL
#define NX_GET_CURL "/usr/bin/curl"
#endif

enum { DATA = 1, END, FAILED, STOP = 3 };
enum : uint32_t { LIST_BYTES = 65536, OPEN_BYTES = 524288, ARCHIVE_BYTES = 67108864, PACKET = 16384, LIST_SECONDS = 20, ARCHIVE_SECONDS = 900, SPARE_SECONDS = 3 };
static const char NEVER_CONNECTED[] = "000 0.000000";

struct Request {
	uint32_t kind, ticket, limit, zero;
	uint8_t sha256[32];
};

struct Answer {
	uint32_t kind, ticket, value;
	uint8_t data[PACKET];
};
static const ssize_t HEAD = offsetof(Answer, data);
struct Call {
	uint32_t kind, ticket, size;
	uint8_t body[NX_CALL_BODY_MAX];
};
static_assert(sizeof(Request) == 48 && sizeof(Call) == 176 && HEAD == 12 && sizeof(Answer) == 16396, "packets of the helper");

static const struct {
	const char *path;
	uint32_t body, answer, seconds;
} calls[NX_CALL_KINDS] = {
	{},
#define ROW(name, path, body, answer, seconds) {path, body, answer, seconds},
	NX_CALLS(ROW)
#undef ROW
	{nullptr, 0, 4 * NX_CALL_NAMES, 10},
	{nullptr, 0, 4 * NX_CALL_NAMES, 10},
};

struct Job {
	uint32_t ticket, limit, seconds;
	const Call *call;
	char url[256];
};

static uint32_t most_bytes(uint32_t kind)
{
	if (kind == NX_FETCH_LIST) return LIST_BYTES;
	if (kind == NX_FETCH_OPEN) return OPEN_BYTES;
	return kind == NX_FETCH_ARCHIVE ? +ARCHIVE_BYTES : 0;
}

static struct {
	bool calls;
	int game, end, out, err;
	pid_t curl;
	uint32_t ticket, left, total, due;
	char told[16];
	size_t told_size, waiting;
	Answer answer;
} helper;

static void answer(uint32_t kind, uint32_t value, size_t data = 0)
{
	helper.answer.kind = kind;
	helper.answer.ticket = helper.ticket;
	helper.answer.value = value;
	helper.waiting = HEAD + data;
}

static void shut(int *fd)
{
	if (*fd >= 0) close(*fd);
	*fd = -1;
}

static void stop_curl()
{
	if (helper.curl > 1) {
		kill(helper.curl, SIGKILL);
		waitpid(helper.curl, nullptr, 0);
	}
	helper.curl = 0;
	shut(&helper.out);
	shut(&helper.err);
}

static void give_up(int error)
{
	stop_curl();
	note("fetch", "transfer %u failed (%d)", helper.ticket, error);
	answer(FAILED, -error);
}

static bool read_program(const char *path, char (&loader)[PATH_MAX])
{
	Elf64_Ehdr e;
	Elf64_Phdr p;
	int fd = open(path, O_RDONLY | O_CLOEXEC);
	bool good = fd >= 0 && pread(fd, &e, sizeof e, 0) == sizeof e && !memcmp(e.e_ident, ELFMAG, SELFMAG) && e.e_ident[EI_CLASS] == ELFCLASS64 && e.e_machine == EM_X86_64;
	memset(loader, 0, sizeof loader);
	for (int i = 0; good && i < e.e_phnum; i++)
		if (pread(fd, &p, sizeof p, e.e_phoff + i * sizeof p) == sizeof p && p.p_type == PT_INTERP && p.p_filesz < sizeof loader)
			good = pread(fd, loader, p.p_filesz, p.p_offset) == (ssize_t)p.p_filesz;
	if (fd >= 0) close(fd);
	return good;
}

static void set_limit(int what, rlim_t most)
{
	const struct rlimit limit = {most, most};
	setrlimit((__rlimit_resource)what, &limit);
}

[[noreturn]] static void become_curl(const Job &job, const char *loader)
{
	char bytes[16], seconds[8];
	snprintf(bytes, sizeof bytes, "%u", job.limit);
	snprintf(seconds, sizeof seconds, "%u", job.seconds);
	static const char *const pace[] = {"--speed-limit", "1024", "--speed-time", "20", nullptr};
	static const char *const post[] = {"--header", "Content-Type: application/octet-stream", "--data-binary", "@-", nullptr};
	const char *const last[] = {"--max-filesize", bytes, "--write-out", "%{stderr}%{http_code} %{time_connect}", "--url", job.url, nullptr};
	const char *words[40] = {
		"curl", "--disable", "--silent", "--fail", "--globoff", "--http1.1", "--proto", strncmp(job.url, "https:", 6) ? "=http" : "=https", "--tlsv1.2",
		"--noproxy", "*", "--user-agent", "Nextural", "--connect-timeout", "10", "--max-time", seconds,
	};
	const char **at = words;
	while (*at) at++;
	for (const char *const *w = job.call ? post : pace; *w; w++) *at++ = *w;
	for (const char *const *w = last; *w; w++) *at++ = *w;
	const char *const no_settings[] = {nullptr};
	set_limit(RLIMIT_FSIZE, 0);
	set_limit(RLIMIT_CORE, 0);
	set_limit(RLIMIT_DATA, 256 << 20);
	if (!fence_curl(NX_GET_CURL, loader)) _exit(126);
	execve(NX_GET_CURL, (char *const *)words, (char *const *)no_settings);
	_exit(127);
}

[[noreturn]] static void find_names(const char *name)
{
	struct addrinfo want = {}, *all = nullptr;
	want.ai_family = AF_INET;
	want.ai_socktype = SOCK_DGRAM;
	if (getaddrinfo(name, nullptr, &want, &all)) _exit(6);
	for (int n = 0; all && n < NX_CALL_NAMES; all = all->ai_next, n++)
		if (write(1, &((struct sockaddr_in *)all->ai_addr)->sin_addr, 4) != 4) _exit(6);
	_exit(write(2, "200 ", 4) != 4);
}

static void start_job(const Job &job)
{
	char loader[PATH_MAX];
	int in[2] = {-1, -1}, out[2] = {-1, -1}, err[2] = {-1, -1};
	helper.ticket = job.ticket;
	helper.left = job.limit;
	helper.total = helper.told_size = 0;
	helper.due = now_ms() + 1000 * (job.seconds + SPARE_SECONDS);
	memset(helper.told, 0, sizeof helper.told);
	if (*job.url && !read_program(NX_GET_CURL, loader)) return give_up(NX_FETCH_NO_CURL);
	const pid_t self = getpid();
	const ssize_t size = job.call ? job.call->size : 0;
	const bool ready = !(size && pipe2(in, O_CLOEXEC)) && !pipe2(out, O_CLOEXEC) && !pipe2(err, O_CLOEXEC) && (!size || write(in[1], job.call->body, size) == size);
	helper.curl = ready ? fork() : -1;
	if (!helper.curl) {
		prctl(PR_SET_PDEATHSIG, SIGKILL, 0, 0, 0);
		if (getppid() != self || (size && dup2(in[0], 0) < 0) || dup2(out[1], 1) < 0 || dup2(err[1], 2) < 0) _exit(127);
		if (!*job.url) find_names(job.call->kind == NX_CALL_TURN_NAME ? NX_ONLINE_TURN : NX_ONLINE_STUN);
		become_curl(job, loader);
	}
	shut(&in[0]);
	shut(&in[1]);
	shut(&out[1]);
	shut(&err[1]);
	helper.out = out[0];
	helper.err = err[0];
	note("fetch", "transfer %u: %s, at most %u bytes, curl is %d", job.ticket, *job.url ? job.url : "names", job.limit, helper.curl);
	if (helper.curl < 0) give_up(NX_FETCH_BROKEN);
}

static void start_curl(const Request &r)
{
	Job job = {r.ticket, r.limit, r.kind == NX_FETCH_ARCHIVE ? +ARCHIVE_SECONDS : +LIST_SECONDS, nullptr, {}};
	const char *const path = r.kind == NX_FETCH_LIST ? "/api/v1/index" : r.kind == NX_FETCH_OPEN ? "/api/v1/open" : "/files/";
	char *const url = job.url;
	size_t n = snprintf(url, sizeof job.url, "%s://%s:%u%s", NX_GET_SECURE ? "https" : "http", NX_GET_HOST, (unsigned)NX_GET_PORT, path);
	if (r.kind == NX_FETCH_ARCHIVE) {
		for (uint8_t byte : r.sha256) n += snprintf(url + n, sizeof job.url - n, "%02x", byte);
		snprintf(url + n, sizeof job.url - n, ".zip");
	}
	start_job(job);
}

static void start_call(const Call &c)
{
	const auto &row = calls[c.kind];
	Job job = {c.ticket, row.answer, row.seconds, &c, {}};
	if (row.path) snprintf(job.url, sizeof job.url, "%s://%s:%u%s", NX_ONLINE_SECURE ? "https" : "http", NX_ONLINE_HOST, (unsigned)NX_ONLINE_PORT, row.path);
	start_job(job);
}

static int meaning(int code)
{
	static const uint8_t cut_off[] = {5, 6, 7, 16, 18, 52, 55, 56}, unsafe[] = {35, 51, 53, 54, 58, 59, 60, 64, 66, 77, 80, 82, 83, 90, 91, 98};
	if (!code) return strncmp(helper.told, "200 ", 4) ? NX_FETCH_STATUS : NX_FETCH_END;
	for (int c : cut_off)
		if (code == c) return NX_FETCH_OFFLINE;
	for (int c : unsafe)
		if (code == c) return NX_FETCH_UNSAFE;
	if (code == 1 || code == 8 || code == 22) return NX_FETCH_STATUS;
	if (code == 28) return strcmp(helper.told, NEVER_CONNECTED) ? NX_FETCH_SLOW : NX_FETCH_OFFLINE;
	return code == 63 ? NX_FETCH_TOO_BIG : code == 127 ? NX_FETCH_NO_CURL : NX_FETCH_BROKEN;
}

static void end_transfer()
{
	int status;
	if (waitpid(helper.curl, &status, WNOHANG) != helper.curl) return;
	helper.curl = 0;
	note("fetch", "transfer %u: curl ended with %x after %u bytes, \"%s\"", helper.ticket, status, helper.total, helper.told);
	const int http = atoi(helper.told);
	int code = WIFEXITED(status) ? WEXITSTATUS(status) : -1;
	if (code == 63 && http != 200) code = 22;
	if (helper.calls && (!code || code == 22) && http >= 200 && http < 600) return answer(END, http);
	if (int error = meaning(code)) return give_up(error);
	answer(END, helper.total);
}

static void read_curl()
{
	if (helper.out < 0) {
		if (helper.told_size == sizeof helper.told - 1 || read(helper.err, &helper.told[helper.told_size], 1) != 1) shut(&helper.err);
		else helper.told_size++;
		return;
	}
	ssize_t n = read(helper.out, helper.answer.data, helper.left < PACKET ? helper.left + 1 : PACKET);
	if (n <= 0) return shut(&helper.out);
	if ((uint32_t)n > helper.left) return give_up(NX_FETCH_TOO_BIG);
	helper.left -= n;
	helper.total += n;
	answer(DATA, n, n);
}

[[noreturn]] static void leave()
{
	stop_curl();
	_exit(0);
}

static bool stopped(bool stop, uint32_t ticket)
{
	if (!stop || !ticket || ticket > helper.ticket) return false;
	if (ticket < helper.ticket) return true;
	stop_curl();
	helper.waiting = 0;
	return true;
}

static void read_call()
{
	Call c;
	ssize_t n = recv(helper.game, &c, sizeof c, MSG_TRUNC | MSG_DONTWAIT);
	if (n < 0 && errno == EAGAIN) return;
	if (n != sizeof c || c.kind >= NX_CALL_KINDS || c.size != calls[c.kind].body) leave();
	if (stopped(!c.kind, c.ticket)) return;
	if (helper.curl || helper.waiting || !c.kind || c.ticket != helper.ticket + 1) leave();
	start_call(c);
	explicit_bzero(&c, sizeof c);
}

static void read_request()
{
	static const uint8_t none[32] = {};
	Request r;
	ssize_t n = recv(helper.game, &r, sizeof r, MSG_TRUNC | MSG_DONTWAIT);
	if (n < 0 && errno == EAGAIN) return;
	if (n != sizeof r || r.zero) leave();
	bool hashed = memcmp(r.sha256, none, sizeof none);
	if (stopped(r.kind == STOP && !r.limit && !hashed, r.ticket)) return;
	bool free = !helper.curl && !helper.waiting;
	if (!free || !r.limit || r.limit > most_bytes(r.kind) || (r.kind != NX_FETCH_ARCHIVE && hashed) || r.ticket != helper.ticket + 1) leave();
	start_curl(r);
}

static void send_answer()
{
	ssize_t n = send(helper.game, &helper.answer, helper.waiting, MSG_NOSIGNAL | MSG_DONTWAIT);
	if (n < 0 && errno == EAGAIN) return;
	if (n < 0) leave();
	helper.waiting = 0;
}

[[noreturn]] static void serve(int game, int end, bool calls)
{
	helper.calls = calls;
	helper.game = game;
	helper.end = end;
	helper.out = helper.err = -1;
	for (;;) {
		bool ending = helper.curl && helper.out < 0 && helper.err < 0;
		int left = helper.due - now_ms();
		struct pollfd p[] = {
			{game, (short)(helper.waiting ? POLLIN | POLLOUT : POLLIN), 0},
			{helper.waiting ? -1 : helper.out >= 0 ? helper.out : helper.err, POLLIN, 0},
			{helper.end, POLLIN, 0},
		};
		poll(p, 3, !helper.curl ? -1 : left < 0 ? 0 : ending && left > 2 ? 2 : left);
		if (p[2].revents) leave();
		if (p[0].revents & ~POLLOUT) calls ? read_call() : read_request();
		else if (p[0].revents) send_answer();
		else if (p[1].revents) read_curl();
		else if (ending) end_transfer();
		if (helper.curl && (int)(helper.due - now_ms()) <= 0) give_up(NX_FETCH_SLOW);
	}
}

int settle_helper(int line, pid_t game, const char *name)
{
	const int own = HELPER_LINE, end = own + 1;
	prctl(PR_SET_PDEATHSIG, SIGKILL, 0, 0, 0);
	prctl(PR_SET_NAME, name, 0, 0, 0);
	if (line != own && dup3(line, own, O_CLOEXEC) < 0) _exit(1);
	const int life = syscall(SYS_pidfd_open, game, 0);
	if (getppid() != game || (life >= 0 && life != end && dup3(life, end, O_CLOEXEC) < 0)) _exit(1);
	const int first = life < 0 ? end : end + 1;
	int null = open("/dev/null", O_RDWR | O_CLOEXEC);
	if (null < 0 || dup2(null, 0) < 0 || dup2(null, 1) < 0 || (!tracing("fetch") && dup2(null, 2) < 0)) _exit(1);
	if (syscall(SYS_close_range, first, ~0u, 0))
		for (int fd = first; fd < 1024; fd++) close(fd);
	if (chdir("/")) _exit(1);
	return life < 0 ? -1 : end;
}

[[noreturn]] static void run_helper(int line, pid_t game, bool calls)
{
	const int end = settle_helper(line, game, calls ? "foehn-call" : "foehn-fetch");
	if (!fence_helper(calls ? NX_ONLINE_PORT : NX_GET_PORT, NX_GET_CURL)) _exit(1);
	serve(HELPER_LINE, end, calls);
}

struct Line {
	pthread_mutex_t lock;
	bool calls;
	pid_t helper;
	int line, ticket, result;
	uint32_t last, left;
	size_t at, end;
	Answer answer;
};
static Line files = {PTHREAD_MUTEX_INITIALIZER, false, 0, -1, 0, 0, 0, 0, 0, 0, {}};

static struct {
	Line line;
	uint8_t got[NX_CALL_ANSWER_MAX];
	uint32_t size;
} lanes[NX_LANES];

struct Alone {
	Line &g;
	Alone(Line &line) : g(line) { pthread_mutex_lock(&g.lock); }
	~Alone() { pthread_mutex_unlock(&g.lock); }
};

static void start(Line &g, bool calls)
{
	int ends[2];
	const pid_t self = getpid();
	if (socketpair(AF_UNIX, SOCK_SEQPACKET | SOCK_CLOEXEC, 0, ends)) return;
	g.calls = calls;
	g.helper = fork();
	if (!g.helper) run_helper(ends[1], self, calls);
	close(ends[1]);
	g.line = ends[0];
	if (g.helper < 0) shut(&g.line);
}

void start_helper()
{
#ifdef NX_GET_TEST_MARK
	fprintf(stderr, "foehn: %s, mods come from %s:%u\n", NX_GET_TEST_MARK, NX_GET_HOST, (unsigned)NX_GET_PORT);
#endif
#ifdef NX_ONLINE_TEST_MARK
	fprintf(stderr, "foehn: %s, online play goes through %s:%u\n", NX_ONLINE_TEST_MARK, NX_ONLINE_HOST, (unsigned)NX_ONLINE_PORT);
#endif
	if (NX_GET_KEY_COUNT) start(files, false);
	for (auto &lane : lanes)
		if (*NX_ONLINE_HOST) start(lane.line, true);
}

static int lose_helper(Line &g)
{
	note("fetch", "the helper has stopped");
	shut(&g.line);
	waitpid(g.helper, nullptr, 0);
	g.helper = 0;
	return g.result = NX_FETCH_BROKEN;
}

static bool ask(uint32_t kind, uint32_t ticket, uint32_t limit, const uint8_t *sha256)
{
	Request r = {kind, ticket, limit, 0, {}};
	if (sha256) memcpy(r.sha256, sha256, sizeof r.sha256);
	return send(files.line, &r, sizeof r, MSG_NOSIGNAL) == sizeof r;
}

static bool call(Line &g, uint32_t kind, uint32_t ticket, const uint8_t *body)
{
	Call c = {kind, ticket, calls[kind].body, {}};
	if (c.size) memcpy(c.body, body, c.size);
	const bool sent = send(g.line, &c, sizeof c, MSG_NOSIGNAL) == sizeof c;
	explicit_bzero(&c, sizeof c);
	return sent;
}

static void take_answer(Line &g)
{
	const Answer &a = g.answer;
	ssize_t n = recv(g.line, &g.answer, sizeof a, MSG_TRUNC | MSG_DONTWAIT);
	if (n < 0 && (errno == EAGAIN || errno == EINTR)) return;
	bool whole = n >= HEAD && n <= (ssize_t)sizeof a && (a.kind == DATA ? n > HEAD && a.value == (uint32_t)(n - HEAD) : n == HEAD);
	if (!whole || a.kind < DATA || a.kind > FAILED || (a.kind == FAILED && (a.value < -NX_FETCH_OFFLINE || a.value > -NX_FETCH_BROKEN)) ||
	    (g.calls && a.kind == END && (a.value < 200 || a.value > 599))) {
		lose_helper(g);
		return;
	}
	if (a.ticket != (uint32_t)g.ticket) return;
	if ((size_t)(n - HEAD) > g.left) {
		lose_helper(g);
		return;
	}
	g.left -= n - HEAD;
	g.at = 0;
	g.end = n - HEAD;
	if (a.kind != DATA) g.result = a.kind == FAILED ? -(int)a.value : g.calls ? (int)a.value : NX_FETCH_END;
}

static int begin(Line &g, uint32_t limit)
{
	g.result = NX_FETCH_WAIT;
	g.left = limit;
	g.at = g.end = 0;
	return g.ticket = ++g.last;
}

static int API FoehnFetchStart(uint32_t kind, const uint8_t *sha256, uint32_t limit)
{
	Alone alone(files);
	if (files.ticket) return NX_FETCH_BUSY;
	bool archive = kind == NX_FETCH_ARCHIVE;
	if (files.line < 0 || !limit || limit > most_bytes(kind) || (archive && !sha256)) return NX_FETCH_BROKEN;
	if (!ask(kind, files.last + 1, limit, archive ? sha256 : nullptr)) return lose_helper(files);
	return begin(files, limit);
}

static int API FoehnFetchRead(int ticket, void *out, uint32_t room, uint32_t wait)
{
	Line &g = files;
	Alone alone(g);
	if (ticket <= 0 || ticket != g.ticket || !room) return NX_FETCH_BROKEN;
	const uint32_t until = now_ms() + (wait < 60000 ? wait : 60000);
	while (g.at == g.end && g.result == NX_FETCH_WAIT) {
		int left = until - now_ms();
		struct pollfd p = {g.line, POLLIN, 0};
		if (!poll(&p, 1, left < 0 ? 0 : left)) return NX_FETCH_WAIT;
		take_answer(g);
	}
	size_t n = g.end - g.at;
	if (!n) return g.result;
	if (n > room) n = room;
	memcpy(out, g.answer.data + g.at, n);
	g.at += n;
	return n;
}

static void API FoehnFetchStop(int ticket)
{
	Alone alone(files);
	if (ticket <= 0 || ticket != files.ticket) return;
	files.ticket = 0;
	if (files.result == NX_FETCH_WAIT && !ask(STOP, ticket, 0, nullptr)) lose_helper(files);
}

static void API FoehnCallStop(uint32_t which)
{
	if (which >= NX_LANES) return;
	Line &g = lanes[which].line;
	Alone alone(g);
	const int ticket = g.ticket;
	g.ticket = 0;
	if (ticket && g.result == NX_FETCH_WAIT && !call(g, NX_CALL_NONE, ticket, nullptr)) lose_helper(g);
}

static int API FoehnCallStart(uint32_t which, uint32_t kind, const uint8_t *body, uint32_t size)
{
	if (which >= NX_LANES || kind == NX_CALL_NONE || kind >= NX_CALL_KINDS || size != calls[kind].body) return 0;
	Line &g = lanes[which].line;
	Alone alone(g);
	if (g.ticket || g.helper <= 0) return 0;
	if (!call(g, kind, g.last + 1, body)) return lose_helper(g), 0;
	lanes[which].size = 0;
	return begin(g, calls[kind].answer) > 0;
}

static int API FoehnCallLook(uint32_t which, uint8_t *answer, uint32_t *size)
{
	*size = 0;
	if (which >= NX_LANES) return NX_CALL_BAD;
	auto &lane = lanes[which];
	Line &g = lane.line;
	Alone alone(g);
	if (!g.ticket) return NX_CALL_BAD;
	while (g.result == NX_FETCH_WAIT) {
		struct pollfd p = {g.line, POLLIN, 0};
		if (!poll(&p, 1, 0)) return NX_CALL_RUNNING;
		take_answer(g);
		memcpy(lane.got + lane.size, g.answer.data, g.end);
		lane.size += g.end;
		g.end = 0;
	}
	g.ticket = 0;
	if (g.result == 200) memcpy(answer, lane.got, *size = lane.size);
	if (g.result > 0) return g.result;
	return g.result == NX_FETCH_NO_CURL ? NX_CALL_NO_TOOL : g.result >= NX_FETCH_UNSAFE || g.result == NX_FETCH_SLOW ? NX_CALL_NO_WAY : NX_CALL_BAD;
}

static const char version_text[] __attribute__((used)) = "nextural version " NX_VERSION;

static void API FoehnVersion(uint16_t *out)
{
	const char *version = version_text + strlen("nextural version ");
	unsigned v[3] = {};
	char more;
	const bool updates = getenv("FOEHN_UPDATES") && sscanf(version, "%5u.%5u.%5u%c", &v[0], &v[1], &v[2], &more) == 3;
	for (int i = 0; i < 3; i++) out[i] = updates ? v[i] : 0xFFFF;
}

static int API FoehnBuild(uint16_t *out)
{
	unsigned v[4] = {};
	char more;
	const char *version = version_text + strlen("nextural version ");
	const bool known = sscanf(version, "%5u.%5u.%5u-beta.%5u%c", &v[0], &v[1], &v[2], &v[3], &more) == 4 || sscanf(version, "%5u.%5u.%5u%c", &v[0], &v[1], &v[2], &more) == 3;
	if (!known || !getenv("FOEHN_UPDATES")) return 0;
	for (int i = 0; i < 4; i++) out[i] = v[i];
	return 1;
}

static bool again;

static int API FoehnAgain(int now)
{
	if (!getenv("FOEHN_AGAIN")) return 0;
	again = again || now;
	return 1;
}

int end_status(int code) { return again && !code ? START_AGAIN : code; }

const Export fetch_exports[] = {
	FN(FoehnFetchStart), FN(FoehnFetchRead), FN(FoehnFetchStop),
	FN(FoehnCallStart), FN(FoehnCallLook), FN(FoehnCallStop), FN(FoehnVersion), FN(FoehnBuild), FN(FoehnAgain),
	{},
};
