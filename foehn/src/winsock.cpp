#include "modules.h"
#include <errno.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <poll.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <unistd.h>

static const uintptr_t NO_SOCKET = (uintptr_t)-1;
static const int WIN_INET6 = 23, SOL_WIN = 0xFFFF, MESSAGE_TOO_LONG = 10040;

static int wsa_error(int e)
{
	static const struct { int from, to; } map[] = {
		{EINTR, 10004}, {EACCES, 10013}, {EPERM, 10013}, {EFAULT, 10014}, {EINVAL, 10022}, {EMFILE, 10024}, {EAGAIN, 10035}, {EINPROGRESS, 10035},
		{EALREADY, 10037}, {EBADF, 10038}, {ENOTSOCK, 10038}, {EDESTADDRREQ, 10039}, {EMSGSIZE, MESSAGE_TOO_LONG}, {EPROTOTYPE, 10041},
		{ENOPROTOOPT, 10042}, {EPROTONOSUPPORT, 10043}, {ESOCKTNOSUPPORT, 10044}, {EOPNOTSUPP, 10045}, {EAFNOSUPPORT, 10047},
		{EADDRINUSE, 10048}, {EADDRNOTAVAIL, 10049}, {ENETDOWN, 10050}, {ENETUNREACH, 10051}, {ENETRESET, 10052}, {ECONNABORTED, 10053},
		{ECONNRESET, 10054}, {ENOBUFS, 10055}, {EISCONN, 10056}, {ENOTCONN, 10057}, {EPIPE, 10058}, {ETIMEDOUT, 10060},
		{ECONNREFUSED, 10061}, {EHOSTDOWN, 10064}, {EHOSTUNREACH, 10065},
	};
	for (auto &m : map)
		if (m.from == e) return m.to;
	return e ? 10022 : 0;
}

static int bad(int error)
{
	teb()->last_error = error;
	return -1;
}

static int check(int r) { return r < 0 ? bad(wsa_error(errno)) : r; }
static int fd_of(uintptr_t s) { return s - FILE_HANDLES < 0x10000 ? (int)(s - FILE_HANDLES) : -1; }

struct Address {
	struct sockaddr_storage s = {};
	socklen_t n = sizeof s;
	Address() {}
	Address(const void *from, int size)
	{
		n = size < 0 ? 0 : (size_t)size < sizeof s ? size : sizeof s;
		memcpy(&s, from, n);
		if (s.ss_family == WIN_INET6) s.ss_family = AF_INET6;
	}
	operator struct sockaddr *() { return (struct sockaddr *)&s; }
	int give(void *out, int *room)
	{
		if (!out || !room) return 0;
		if ((socklen_t)*room < n) return bad(10014);
		if (s.ss_family == AF_INET6) s.ss_family = WIN_INET6;
		memcpy(out, &s, n);
		*room = n;
		return 0;
	}
};

static int API ws_WSAStartup(WORD version, uint8_t *data)
{
	memset(data, 0, 400);
	memcpy(data, &version, 2);
	memcpy(data + 2, "\2\2", 2);
	return 0;
}

static int API ws_WSAGetLastError() { return teb()->last_error; }

static uintptr_t keep(int fd) { return check(fd) < 0 ? NO_SOCKET : FILE_HANDLES + fd; }

static uintptr_t API ws_socket(int family, int type, int protocol)
{
	if (family != AF_INET && family != WIN_INET6) return bad(10047), NO_SOCKET;
	int fd = socket(family == WIN_INET6 ? AF_INET6 : AF_INET, type | SOCK_CLOEXEC, protocol);
	note("sockets", "socket family %d type %d = %d", family, type, fd);
	return keep(fd);
}

static int API ws_closesocket(uintptr_t s)
{
	note("sockets", "close %d", fd_of(s));
	watch_arrivals(fd_of(s), nullptr);
	return check(close(fd_of(s)));
}

static int API ws_bind(uintptr_t s, const void *a, int n)
{
	Address to(a, n);
	int r = bind(fd_of(s), to, to.n);
	const uint8_t *b = (const uint8_t *)&to.s;
	int e = errno;
	note("sockets", "bind %d to %u.%u.%u.%u:%u: %s", fd_of(s), b[4], b[5], b[6], b[7], b[2] << 8 | b[3], r ? strerror(e) : "ok");
	errno = e;
	return check(r);
}

static int API ws_connect(uintptr_t s, const void *a, int n)
{
	Address to(a, n);
	return check(connect(fd_of(s), to, to.n));
}

static int API ws_listen(uintptr_t s, int backlog) { return check(listen(fd_of(s), backlog)); }

static uintptr_t API ws_accept(uintptr_t s, void *out, int *room)
{
	Address from;
	uintptr_t r = keep(accept4(fd_of(s), from, &from.n, SOCK_CLOEXEC));
	if (r != NO_SOCKET) from.give(out, room);
	return r;
}

static int API ws_getsockname(uintptr_t s, void *out, int *room)
{
	Address a;
	return check(getsockname(fd_of(s), a, &a.n)) ? -1 : a.give(out, room);
}

static int API ws_getpeername(uintptr_t s, void *out, int *room)
{
	Address a;
	return check(getpeername(fd_of(s), a, &a.n)) ? -1 : a.give(out, room);
}

static int API ws_send(uintptr_t s, const void *p, int n, int flags) { return check(send(fd_of(s), p, n, (flags & 7) | MSG_NOSIGNAL)); }

static int API ws_sendto(uintptr_t s, const void *p, int n, int flags, const void *a, int size)
{
	Address to(a, a ? size : 0);
	return check(sendto(fd_of(s), p, n, (flags & 7) | MSG_NOSIGNAL, a ? (struct sockaddr *)to : nullptr, to.n));
}

static int API ws_recvfrom(uintptr_t s, void *p, int n, int flags, void *a, int *size)
{
	Address from;
	struct iovec part = {p, (size_t)n};
	struct msghdr m = {};
	m.msg_name = &from.s;
	m.msg_namelen = from.n;
	m.msg_iov = &part;
	m.msg_iovlen = 1;
	int r = check(recvmsg(fd_of(s), &m, flags & 7));
	from.n = m.msg_namelen;
	if (r < 0 || (from.n && from.give(a, size))) return -1;
	return m.msg_flags & MSG_TRUNC ? bad(MESSAGE_TOO_LONG) : r;
}

static int API ws_recv(uintptr_t s, void *p, int n, int flags) { return ws_recvfrom(s, p, n, flags, nullptr, nullptr); }
static int API ws_shutdown(uintptr_t s, int how) { return check(shutdown(fd_of(s), how)); }

static int API ws_ioctlsocket(uintptr_t s, DWORD what, DWORD *arg)
{
	int fd = fd_of(s);
	if (what == 0x8004667E) return check(ioctl(fd, FIONBIO, arg));
	if (what == 0x4004667F) return check(ioctl(fd, FIONREAD, arg));
	return bad(10022);
}

static int API ws_WSAIoctl(uintptr_t, DWORD what, void *, DWORD, void *, DWORD, DWORD *got, void *, void *)
{
	static const DWORD UDP_CONNRESET = 0x9800000C;
	if (got) *got = 0;
	return what == UDP_CONNRESET ? 0 : bad(10045);
}

static int API ws_WSAEventSelect(uintptr_t s, HANDLE event, int what)
{
	static const int FD_READ = 1;
	DWORD on = 1;
	if (what & ~FD_READ) return bad(10045);
	if (ws_ioctlsocket(s, 0x8004667E, &on)) return -1;
	return watch_arrivals(fd_of(s), what ? event : nullptr) ? 0 : bad(10022);
}

static bool option(int &level, int &name)
{
	static const struct { int win, unix_name; } map[] = {
		{0x0004, SO_REUSEADDR}, {0x0008, SO_KEEPALIVE}, {0x0010, SO_DONTROUTE}, {0x0020, SO_BROADCAST}, {0x0080, SO_LINGER}, {0x0100, SO_OOBINLINE},
		{0x1001, SO_SNDBUF}, {0x1002, SO_RCVBUF}, {0x1005, SO_SNDTIMEO}, {0x1006, SO_RCVTIMEO}, {0x1007, SO_ERROR}, {0x1008, SO_TYPE},
	};
	if (level == IPPROTO_TCP) return name == 1;
	if (level == IPPROTO_IPV6) return name == 27 ? name = IPV6_V6ONLY : false;
	if (level != SOL_WIN) return false;
	for (auto &m : map)
		if (m.win == name) {
			level = SOL_SOCKET;
			name = m.unix_name;
			return true;
		}
	return false;
}

static const int EXCLUSIVE = ~4;

static int API ws_setsockopt(uintptr_t s, int level, int name, const void *in, int n)
{
	if (level == SOL_WIN && name == EXCLUSIVE) return 0;
	if (!option(level, name)) return bad(10042);
	int v = 0;
	memcpy(&v, in, n < 0 ? 0 : n < 4 ? n : 4);
	if (level == SOL_SOCKET && (name == SO_SNDTIMEO || name == SO_RCVTIMEO)) {
		struct timeval t = {v / 1000, v % 1000 * 1000};
		return check(setsockopt(fd_of(s), level, name, &t, sizeof t));
	}
	if (level == SOL_SOCKET && name == SO_LINGER) {
		struct linger l = {v & 0xFFFF, v >> 16};
		return check(setsockopt(fd_of(s), level, name, &l, sizeof l));
	}
	return check(setsockopt(fd_of(s), level, name, &v, sizeof v));
}

static int API ws_getsockopt(uintptr_t s, int level, int name, void *out, int *room)
{
	int v[2] = {};
	socklen_t n = sizeof v;
	if (level == SOL_WIN && name == EXCLUSIVE) v[0] = 1;
	else if (!option(level, name)) return bad(10042);
	else if (check(getsockopt(fd_of(s), level, name, v, &n))) return -1;
	if (level == SOL_SOCKET && (name == SO_SNDTIMEO || name == SO_RCVTIMEO)) v[0] = v[0] * 1000 + v[1] / 1000;
	if (level == SOL_SOCKET && name == SO_LINGER) v[0] = v[0] | v[1] << 16;
	if (level == SOL_SOCKET && name == SO_ERROR) v[0] = wsa_error(v[0]);
	if (*room > 4) *room = 4;
	memcpy(out, v, *room);
	return 0;
}

struct SocketSet {
	DWORD count;
	uintptr_t sockets[64];
};

static int API ws_select(int, SocketSet *r, SocketSet *w, SocketSet *x, const struct timeval *t)
{
	SocketSet *const sets[] = {r, w, x};
	static const short want[] = {POLLIN, POLLOUT, POLLPRI}, hit[] = {POLLIN | POLLHUP | POLLERR, POLLOUT, POLLPRI | POLLERR};
	struct pollfd p[192];
	int n = 0, ready = 0;
	for (int k = 0; k < 3; k++)
		for (DWORD i = 0; sets[k] && i < sets[k]->count && i < 64; i++) p[n++] = {fd_of(sets[k]->sockets[i]), want[k], 0};
	if (!n) return bad(10022);
	if (check(poll(p, n, t ? t->tv_sec * 1000 + (t->tv_usec + 999) / 1000 : -1)) < 0) return -1;
	n = 0;
	for (int k = 0; k < 3; k++) {
		DWORD kept = 0;
		for (DWORD i = 0; sets[k] && i < sets[k]->count && i < 64; i++)
			if (p[n++].revents & hit[k]) sets[k]->sockets[kept++] = sets[k]->sockets[i];
		if (sets[k]) sets[k]->count = kept;
		ready += kept;
	}
	return ready;
}

static int API ws___WSAFDIsSet(uintptr_t s, const SocketSet *set)
{
	for (DWORD i = 0; i < set->count && i < 64; i++)
		if (set->sockets[i] == s) return 1;
	return 0;
}

static DWORD API ws_htonl(DWORD v) { return htonl(v); }
static WORD API ws_htons(WORD v) { return htons(v); }

#define WS(n) {#n, (void *)ws_##n, false}

const Export winsock_exports[] = {
	WS(WSAStartup), WS(WSAGetLastError), WS(WSAIoctl), WS(WSAEventSelect), WS(socket), WS(closesocket), WS(bind), WS(connect), WS(listen), WS(accept),
	WS(getsockname), WS(getpeername), WS(send), WS(sendto), WS(recv), WS(recvfrom), WS(shutdown), WS(ioctlsocket),
	WS(setsockopt), WS(getsockopt), WS(select), WS(__WSAFDIsSet), WS(htonl), WS(htons), {"ntohl", (void *)ws_htonl, false}, {"ntohs", (void *)ws_htons, false},
	STUB(WSACleanup, 0),
	{},
};
