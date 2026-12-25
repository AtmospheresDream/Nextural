#include "../src/modules.h"
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <linux/openat2.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>

static int by_the_kernel(const char *path, int flags)
{
	struct open_how how = {};
	how.flags = flags | O_CLOEXEC | (flags & O_PATH ? 0 : O_LARGEFILE | O_NONBLOCK);
	how.mode = flags & O_CREAT ? 0644 : 0;
	how.resolve = RESOLVE_BENEATH;
	int fd;
	do fd = syscall(SYS_openat2, AT_FDCWD, path, &how, sizeof how);
	while (fd < 0 && errno == EAGAIN);
	return fd;
}

static void opened_at(int fd, char *path)
{
	char link[40];
	snprintf(link, sizeof link, "/proc/self/fd/%d", fd);
	const ssize_t n = readlink(link, path, PATH_MAX - 1);
	path[n < 0 ? 0 : n] = 0;
}

static void remove_new(const char *path)
{
	const char *name = strrchr(path, '/');
	if (name && strcmp(name, "/f")) unlink(path);
}

static void tree()
{
	static const char *const folders[] = {"a", "a/b", "a/b/c", "out", "out/x"}, *const files[] = {"f", "a/f", "a/b/f", "a/b/c/f", "out/f", "out/x/f"};
	static const char *const links[][2] = {
		{"b", "a/l"}, {"..", "a/up"}, {".", "a/self"}, {"../..", "a/b/top"}, {"../../..", "a/b/over"}, {"../out", "over"}, {"../out/f", "a/file"}, {"f", "a/near"},
		{"new", "fresh"}, {"../fresh", "a/fresh"}, {"../../out/new", "a/b/fresh"}, {"../out/new", "away"}, {"loop", "loop"}, {"a/l/../up/a/l/c/", "far"}, {"/etc", "root"}, {"/proc/self/cwd/a", "proc"}, {"gone/f", "gone"}, {"a/b/c/../../../far/f", "round"}, {"l/top/round", "a/two"},
	};
	for (auto path : folders) mkdir(path, 0755);
	for (auto path : files) close(open(path, O_CREAT | O_WRONLY, 0644));
	for (auto &l : links) (void)!symlink(l[0], l[1]);
}

int main(int, char **argv)
{
	static const char *const parts[] = {"a", "b", "c", "f", "l", "up", "self", "top", "over", "file", "near", "loop", "far", "root", "proc", "gone", "round", "two", "fresh", "away", "new", "out", "x", "..", ".", "none", ""};
	static const int ways[] = {O_RDONLY, O_PATH, O_PATH | O_NOFOLLOW, O_RDONLY | O_NOFOLLOW, O_RDONLY | O_DIRECTORY, O_PATH | O_DIRECTORY, O_WRONLY, O_WRONLY | O_CREAT, O_RDWR | O_CREAT | O_EXCL, O_WRONLY | O_CREAT | O_NOFOLLOW};
	if (chdir(argv[1]) || mkdir("in", 0755) || mkdir("out", 0755) || chdir("in")) return 2;
	tree();
	srand(1);
	int opened = 0;
	for (int round = 0; round < 300000; round++) {
		char path[200] = "";
		for (int n = 1 + rand() % 6; n; n--) {
			strcat(path, parts[rand() % (sizeof parts / sizeof *parts)]);
			if (n > 1 || !(rand() % 4)) strcat(path, "/");
		}
		const int flags = ways[rand() % (sizeof ways / sizeof *ways)];
		struct stat a = {}, b = {};
		char mine_at[PATH_MAX], theirs_at[PATH_MAX];
		const int mine = open_beneath(path, flags, 0644), my_error = errno;
		if (mine >= 0) opened_at(mine, mine_at), fstat(mine, &a), close(mine);
		if (mine >= 0 && flags & O_CREAT) remove_new(mine_at);
		const int theirs = by_the_kernel(path, flags), error = errno;
		if (theirs >= 0) opened_at(theirs, theirs_at), fstat(theirs, &b), close(theirs);
		if (theirs >= 0 && flags & O_CREAT) remove_new(theirs_at);
		opened += mine >= 0;
		if ((mine < 0) != (theirs < 0) || (mine >= 0 && strcmp(mine_at, theirs_at)) || (!(flags & O_CREAT) && (a.st_ino != b.st_ino || a.st_dev != b.st_dev))) {
			printf("FAIL: %s with %o: %s here, %s in the kernel\n", path, flags, mine < 0 ? strerror(my_error) : "opened", theirs < 0 ? strerror(error) : "opened");
			return 1;
		}
	}
	const int none = open("/dev/null", O_RDONLY);
	if (opened < 10000 || none > 5) return printf("FAIL: %d opened, next number %d\n", opened, none), 1;
	printf("paths beneath the game folder: pass, %d of 300000 opened\n", opened);
}
