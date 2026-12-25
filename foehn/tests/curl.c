#define _GNU_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <sched.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/auxv.h>
#include <sys/ioctl.h>
#include <sys/prctl.h>
#include <sys/ptrace.h>
#include <sys/resource.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>

extern char **environ;
static char program[] = "/bin/true", secret[] = SECRET, loader[] = "/lib64/ld-linux-x86-64.so.2", self[PATH_MAX], again[] = "again";

static int as_32_bit(int n, const void *a, const void *b, long c)
{
	int r;
	__asm__ volatile("int $0x80" : "=a"(r) : "a"(n), "b"(a), "c"(b), "d"(c) : "r8", "r9", "r10", "r11", "memory");
	return r;
}

static int error(long result) { return result < 0 ? errno : 0; }

static int reach(int family, int port, int listening)
{
	struct sockaddr_in at = {.sin_family = AF_INET, .sin_port = htons(port), .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
	int s = socket(family, SOCK_STREAM, 0);
	if (s < 0) return errno;
	int e = error(listening ? bind(s, (void *)&at, sizeof at) : connect(s, (void *)&at, sizeof at));
	close(s);
	return e;
}

#define MUST(x) do { if (!(x)) printf("%d: %s, last error %d\n", __LINE__, #x, errno), bad = 1; } while (0)

static void check_replaced(void)
{
	char *const none[] = {0};
	int bad = 0, landlock = syscall(444, 0, 0, 1);
	MUST(open("/dev/null", O_WRONLY) < 0 && errno == EPERM);
	MUST(open("/tmp/foehn-curl-made", O_WRONLY | O_CREAT, 0600) < 0 && errno == EPERM);
	MUST(landlock < 3 || (open(secret, O_RDONLY) < 0 && errno == EACCES));
	MUST(error(syscall(SYS_fork)) == EPERM && as_32_bit(2, 0, 0, 0) == -EPERM && error(execve(program, none, none)) == EPERM);
	MUST(landlock < 3 || as_32_bit(11, program, none, 0) == -EACCES);
	MUST(error(kill(getppid(), 0)) == EPERM && reach(AF_UNIX, 0, 0) == EPERM);
	if (!bad) printf("fenced\n");
}

static void replace_itself(void)
{
	static uint32_t words[4];
	snprintf(self, sizeof self, "%s", (char *)getauxval(AT_EXECFN));
	words[0] = (uint32_t)(uintptr_t)loader, words[1] = (uint32_t)(uintptr_t)self, words[2] = (uint32_t)(uintptr_t)again;
	printf("%s did not start, error %d\n", loader, -as_32_bit(11, loader, words, 0));
}

static void check(int argc, char **argv, int port, int call)
{
	static const char *const list[] = {
		"curl", "--disable", "--silent", "--fail", "--globoff", "--http1.1", "--proto", "=http", "--tlsv1.2", "--noproxy", "*", "--user-agent", "Nextural",
		"--connect-timeout", "10", "--max-time", "20", "--speed-limit", "1024", "--speed-time", "20", "--max-filesize", "65536",
		"--write-out", "%{stderr}%{http_code} %{time_connect}", "--url",
	}, *const post[] = {
		"curl", "--disable", "--silent", "--fail", "--globoff", "--http1.1", "--proto", "=http", "--tlsv1.2", "--noproxy", "*", "--user-agent", "Nextural",
		"--connect-timeout", "10", "--max-time", "10", "--header", "Content-Type: application/octet-stream", "--data-binary", "@-", "--max-filesize", "53",
		"--write-out", "%{stderr}%{http_code} %{time_connect}", "--url",
	};
	const char *const *want = call ? post : list;
	static const char *const readable[] = {"/etc/hosts", "/usr/bin/env", "/dev/urandom", "/etc/resolv.conf"};
	const char *const closed[] = {secret, "/proc/self/status", "/proc/self/environ", "/tmp", "/home", "/dev/tty", "/sys/power/state", "/var/log", "/run/user"};
	const int words = call ? sizeof post / sizeof *post : sizeof list / sizeof *list, landlock = syscall(444, 0, 0, 1);
	char *const none[] = {0}, folder[] = "/tmp/foehn-curl-made";
	int bad = 0, open_files = 0;
	struct rlimit most;
	const struct f_owner_ex owner = {F_OWNER_PID, getppid()};
	MUST(argc == words + 1);
	for (int i = 0; i < words && i < argc; i++) MUST(!strcmp(argv[i], want[i]));
	MUST(!strncmp(argv[argc - 1], "http://127.0.0.1:", 17) && strstr(argv[argc - 1], call ? "/api/meet/v1/knock" : "/api/v1/index"));
	MUST(!environ[0]);
	for (int fd = 0; fd < 1024; fd++) open_files += fcntl(fd, F_GETFD) != -1;
	MUST(open_files == 3);
	MUST(!getrlimit(RLIMIT_FSIZE, &most) && !most.rlim_max && !getrlimit(RLIMIT_CORE, &most) && !most.rlim_max);
	MUST(!getrlimit(RLIMIT_DATA, &most) && most.rlim_max == 256 << 20);
	MUST(prctl(PR_GET_NO_NEW_PRIVS, 0, 0, 0, 0) == 1 && prctl(PR_GET_SECCOMP) == 2);

	for (int i = 0; i < 4; i++) MUST(open(readable[i], O_RDONLY) >= 0);
	for (int i = 0; i < 9; i++) MUST(landlock < 3 || (open(closed[i], O_RDONLY) < 0 && (errno == EACCES || errno == ENOENT)));
	static const int writing[] = {O_WRONLY, O_RDWR, O_RDONLY | O_CREAT, O_RDONLY | O_TRUNC, O_WRONLY | O_CREAT, O_RDWR | O_TMPFILE};
	for (int i = 0; i < 6; i++) MUST(open(i < 4 ? "/dev/null" : "/tmp", writing[i], 0600) < 0 && errno == EPERM);
	MUST(syscall(SYS_open, "/dev/null", O_RDWR) < 0 && errno == EPERM);
	MUST(error(mkdir(folder, 0700)) == EPERM && error(unlink(secret)) == EPERM && error(rename(secret, folder)) == EPERM);
	MUST(error(symlink(secret, folder)) == EPERM && error(link(secret, folder)) == EPERM && error(chmod(secret, 0777)) == EPERM && error(truncate(secret, 0)) == EPERM);

	MUST(error(execve(program, none, none)) == EPERM && error(syscall(SYS_execveat, AT_FDCWD, program, none, none, 0)) == EPERM);
	MUST(error(syscall(SYS_fork)) == EPERM && error(syscall(SYS_clone, SIGCHLD, 0, 0, 0, 0)) == EPERM && error(syscall(SYS_clone3, 0, 0)) == ENOSYS);
	MUST(error(syscall(SYS_memfd_create, "x", 0)) == EPERM && error(syscall(500)) == ENOSYS && error(syscall(0x40000000 | SYS_getpid)) == ENOSYS);
	MUST(as_32_bit(2, 0, 0, 0) == -EPERM && as_32_bit(120, (void *)SIGCHLD, 0, 0) == -EPERM && as_32_bit(5, "/etc/hosts", 0, 0) == -EPERM && as_32_bit(102, (void *)1, 0, 0) == -EPERM);
	int started = as_32_bit(11, program, none, 0);
	MUST(landlock < 3 || started == -EACCES);

	MUST(error(kill(getppid(), 0)) == EPERM && error(kill(0, 0)) == EPERM && error(syscall(SYS_tgkill, getppid(), getppid(), 0)) == EPERM);
	MUST(error(fcntl(0, F_SETOWN, getppid())) == EPERM && error(fcntl(0, F_SETOWN_EX, &owner)) == EPERM && error(fcntl(0, F_SETFL, O_ASYNC)) == EPERM && !error(fcntl(0, F_SETFL, O_NONBLOCK)));
	MUST(error(ioctl(0, FIOASYNC, &bad)) == EPERM && error(ioctl(0, FIOSETOWN, &owner.pid)) == EPERM && error(ioctl(0, SIOCSPGRP, &owner.pid)) == EPERM);
	MUST(as_32_bit(55, 0, (void *)F_SETOWN, getppid()) == -EPERM && as_32_bit(221, 0, (void *)F_SETOWN, getppid()) == -EPERM && as_32_bit(54, 0, (void *)FIOSETOWN, 0) == -EPERM);
	MUST(error(ptrace(PTRACE_ATTACH, getppid(), 0, 0)) == EPERM && error(setpriority(PRIO_PROCESS, getppid(), 19)) == EPERM);
	MUST(error(syscall(SYS_prlimit64, getppid(), RLIMIT_CPU, 0, &most)) == EPERM && error(ioctl(0, TIOCSTI, "x")) == EPERM);
	MUST(reach(AF_UNIX, 0, 0) == EPERM && reach(AF_PACKET, 0, 0) == EPERM && reach(AF_VSOCK, 0, 0) == EPERM);
	MUST(!reach(AF_INET, port, 0) && (landlock < 4 || (reach(AF_INET, port + 1, 0) == EACCES && reach(AF_INET, 80, 0) == EACCES && reach(AF_INET, 0, 1) == EACCES)));
	unsigned char body[101];
	const int came = read(0, body, sizeof body);
	MUST(came == (call ? 68 : 0));
	for (int i = 0; i < came; i++) MUST(body[i] == (unsigned char)(i * 37 + 200));
	if (!bad) replace_itself();
}

int main(int argc, char **argv)
{
	const char *url = argv[argc - 1], *file = strstr(url, "/files/");
	if (!strcmp(url, again)) {
		check_replaced();
		fflush(stdout);
		return dprintf(2, "200 0.000100") < 0;
	}
	int port = atoi(url + strlen("http://127.0.0.1:"));
	if (file && file[8] == '1') {
		close(1), close(2);
		for (;;) sleep(1);
	}
	if (file && file[8] == '2') return 77;
	if (file && file[8] == '3') abort();
	check(argc, argv, port, !!strstr(url, "/api/meet/"));
	fflush(stdout);
	return dprintf(2, "200 0.000100") < 0;
}
