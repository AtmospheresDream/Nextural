#include "modules.h"
#include "../../src/online/nx_callback.h"
#include <poll.h>
#include <stdlib.h>
#include <sys/prctl.h>
#include <sys/random.h>
#include <sys/wait.h>

#ifndef NX_SIGN_OPENER
#define NX_SIGN_OPENER "/usr/bin/xdg-open"
#endif

enum : uint32_t { START = 1, STOP, OPENINGS = 10, PAUSE_MS = 5000 };

struct Order {
	uint32_t kind, ticket;
};

struct News {
	uint32_t state, ticket;
	char text[NX_SIGN_TEXT];
};
static_assert(sizeof(Order) == 8 && sizeof(News) == 136, "packets of the helper");

static struct {
	int game;
	uint32_t ticket, openings, last;
	bool unopened;
	nx_callback door;
} helper;

static void tell(uint32_t state, const char *text)
{
	News news = {state, helper.ticket, {}};
	strcpy(news.text, text);
	if (send(helper.game, &news, sizeof news, MSG_NOSIGNAL | MSG_DONTWAIT) != sizeof news) _exit(0);
}

[[noreturn]] static void become_browser(char *address)
{
	static const char *const for_game[] = {"LD_", "__", "SDL_", "FOEHN_", "ALSOFT_", "DRI_PRIME="};
	static char name[] = "xdg-open";
	char *const words[] = {name, address, nullptr};
	char **kept = environ;
	for (char **e = environ; *e; e++) {
		bool drop = false;
		for (const char *start : for_game) drop |= !strncmp(*e, start, strlen(start));
		if (!drop) *kept++ = *e;
	}
	*kept = nullptr;
	if (dup2(STDIN_FILENO, STDERR_FILENO) == STDERR_FILENO) execve(NX_SIGN_OPENER, words, environ);
	_exit(127);
}

static void open_browser()
{
	char address[NX_SIGN_TEXT];
	helper.unopened = false;
	helper.last = now_ms();
	helper.openings++;
	nx_callback_address(&helper.door, address);
	note("fetch", "browser %u opens %s", helper.openings, address);
	const pid_t between = fork();
	if (!between) {
		setsid();
		if (fork()) _exit(0);
		become_browser(address);
	}
	if (between > 0) waitpid(between, nullptr, 0);
}

static void start_visit()
{
	uint8_t chance[NX_CALLBACK_STATE / 2];
	char address[NX_SIGN_TEXT];
	if (helper.openings == OPENINGS || getrandom(chance, sizeof chance, 0) != sizeof chance || !nx_callback_open(&helper.door, chance, now_ms())) return tell(NX_SIGN_FAILED, "");
	nx_callback_address(&helper.door, address);
	tell(NX_SIGN_WAITING, address);
	helper.unopened = true;
}

static void read_order()
{
	Order order;
	const ssize_t n = recv(helper.game, &order, sizeof order, MSG_TRUNC | MSG_DONTWAIT);
	if (n < 0 && errno == EAGAIN) return;
	if (n != sizeof order || (order.kind != START && order.kind != STOP)) _exit(0);
	nx_callback_close(&helper.door);
	helper.ticket = order.ticket;
	if (order.kind == START) start_visit();
}

static void look_at_door()
{
	const uint32_t now = now_ms();
	if (helper.unopened && (!helper.openings || now - helper.last >= PAUSE_MS)) open_browser();
	if (nx_callback_step(&helper.door, now)) tell(NX_SIGN_CODE, helper.door.code);
	else if (now - helper.door.opened >= NX_CALLBACK_MS) tell(NX_SIGN_LATE, "");
	else return;
	nx_callback_close(&helper.door);
}

[[noreturn]] static void run_helper(int line, pid_t game)
{
	const int end = settle_helper(line, game, "foehn-signin");
	prctl(PR_SET_DUMPABLE, 0, 0, 0, 0);
	helper.game = HELPER_LINE;
	helper.door.door = helper.door.guest = NX_NO_SOCKET;
	for (;;) {
		const bool open = helper.door.door != NX_NO_SOCKET;
		struct pollfd p[] = {
			{helper.game, POLLIN, 0},
			{end, POLLIN, 0},
			{helper.door.guest != NX_NO_SOCKET ? helper.door.guest : helper.door.door, POLLIN, 0},
		};
		poll(p, 3, open ? 100 : -1);
		if (p[1].revents) _exit(0);
		if (p[0].revents) read_order();
		else if (open) look_at_door();
	}
}

static struct {
	pid_t helper;
	int line = -1;
	News news;
} game;

void start_signin_helper()
{
	const pid_t self = getpid();
	int ends[2];
	if (!*NX_ONLINE_HOST || socketpair(AF_UNIX, SOCK_SEQPACKET | SOCK_CLOEXEC, 0, ends)) return;
	game.helper = fork();
	if (!game.helper) run_helper(ends[1], self);
	close(ends[1]);
	if (game.helper > 0) game.line = ends[0];
	else close(ends[0]);
}

static bool order(uint32_t kind, uint32_t ticket)
{
	const Order o = {kind, ticket};
	return send(game.line, &o, sizeof o, MSG_NOSIGNAL | MSG_DONTWAIT) == sizeof o;
}

static int API FoehnSignStart()
{
	const uint32_t ticket = game.news.ticket + 1;
	if (game.line < 0 || !order(START, ticket)) return 0;
	game.news = {NX_SIGN_WAITING, ticket, {}};
	return 1;
}

static int API FoehnSignLook(char *text)
{
	News news;
	ssize_t n = 0;
	while (game.news.state == NX_SIGN_WAITING && (n = recv(game.line, &news, sizeof news, MSG_DONTWAIT)) == sizeof news)
		if (news.ticket == game.news.ticket) game.news = news;
	if (!n) game.news.state = NX_SIGN_FAILED;
	memcpy(text, game.news.text, sizeof game.news.text);
	return game.news.state;
}

static void API FoehnSignStop()
{
	if (game.news.state == NX_SIGN_WAITING) order(STOP, game.news.ticket);
	game.news.state = NX_SIGN_NONE;
}

const Export signin_exports[] = {FN(FoehnSignStart), FN(FoehnSignLook), FN(FoehnSignStop), {}};
