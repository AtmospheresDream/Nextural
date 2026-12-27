#include "../src/foehn.h"
#include <dirent.h>
#include <fcntl.h>
#include <limits.h>
#include <pthread.h>
#include <semaphore.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static const char *root;

static const char *below_root(const char *path)
{
	static char full[2 * PATH_MAX];
	snprintf(full, sizeof full, "%s%s", *path == '/' ? root : "", path);
	return full;
}

static int open_below(const char *path, int how) { return open(below_root(path), how); }
static DIR *list_below(const char *path) { return opendir(strcmp(path, "/proc/self/task") ? below_root(path) : path); }

static char *resolve_below(const char *path, char *out)
{
	char real[PATH_MAX];
	size_t n = strlen(root);
	if (!realpath(below_root(path), real) || strncmp(real, root, n)) return nullptr;
	return strcpy(out, real[n] ? real + n : "/");
}

#define open open_below
#define opendir list_below
#define realpath resolve_below
#include "../src/fence.cpp"
#undef open

void note(const char *, const char *, ...) {}
void die(const char *fmt, ...)
{
	va_list ap;
	va_start(ap, fmt);
	vprintf(fmt, ap);
	va_end(ap);
	exit(1);
}

static pthread_mutex_t raised = PTHREAD_MUTEX_INITIALIZER;
static sem_t started;
static char **paths;

static void *try_paths(void *own_filter)
{
	sock_filter yes = BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW);
	sock_fprog all = {1, &yes};
	if (own_filter && (prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) || syscall(SYS_seccomp, SECCOMP_SET_MODE_FILTER, 0, &all))) exit(2);
	sem_post(&started);
	pthread_mutex_lock(&raised);
	for (char **path = paths; *path; path++) {
		int fd = open(below_root(*path), O_RDONLY);
		if (fd < 0 && errno != EACCES) {
			perror(*path);
			exit(2);
		}
		if (fd >= 0) close(fd);
		printf("%s%s", fd < 0 ? "-" : "+", path[1] ? "" : "\n");
	}
	pthread_mutex_unlock(&raised);
	return nullptr;
}

int main(int argc, char **argv)
{
	root = argv[1];
	if (argc < 4 || chdir(below_root("/game")) || setenv("HOME", argv[2], 1)) return 2;
	paths = argv + 3;
	pthread_t early;
	const char *threaded = getenv("EARLY_THREAD");
	pthread_mutex_lock(&raised);
	if (threaded && (pthread_create(&early, nullptr, try_paths, strcmp(threaded, "filter") ? nullptr : &raised) || sem_wait(&started))) return 2;
	raise_fence();
	if (getenv("PLUG")) {
		char ready;
		int fd = open("plug", O_RDONLY);
		if (fd < 0 || read(fd, &ready, 1) != 1) return 2;
		close(fd);
	}
	pthread_mutex_unlock(&raised);
	if (threaded) pthread_join(early, nullptr);
	else try_paths(nullptr);
}
