#include "modules.h"
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

struct Way {
	int folders[64], depth = 0;
	int here() const { return depth ? folders[depth - 1] : AT_FDCWD; }
	void back() { close(folders[--depth]); }
	~Way()
	{
		const int error = errno;
		while (depth) back();
		errno = error;
	}
};

static int stop(int error)
{
	errno = error;
	return -1;
}

static int walk(const char *name, int flags, int mode)
{
	enum { LINKS = 40, DEPTH = sizeof(Way::folders) / sizeof(int) };
	char left[2 * PATH_MAX], target[PATH_MAX], part[NAME_MAX + 1];
	Way way;
	int links = 0;
	if (strlen(name) >= PATH_MAX) return stop(ENAMETOOLONG);
	const char *path = strcpy(left, name);
	while (true) {
		if (*path == '/') return stop(EXDEV);
		const size_t length = strcspn(path, "/");
		if (length >= sizeof part) return stop(ENAMETOOLONG);
		memcpy(part, path, length);
		part[length] = 0;
		path += length;
		const int folder = *path ? O_DIRECTORY : 0;
		path += strspn(path, "/");
		const bool last = !*path;
		if (!strcmp(part, "..")) {
			if (!way.depth) return stop(EXDEV);
			way.back();
			strcpy(part, ".");
		}
		if (!last && !strcmp(part, ".")) continue;
		const int wanted = folder | (last ? flags : O_PATH | O_CLOEXEC);
		const bool stays = !folder && (wanted & O_NOFOLLOW || (last && (flags & (O_CREAT | O_EXCL)) == (O_CREAT | O_EXCL)));
		const ssize_t n = stays ? 0 : readlinkat(way.here(), part, target, sizeof target);
		if (n > 0) {
			const size_t rest = strlen(path) + 1;
			if (++links > LINKS) return stop(ELOOP);
			if (n == sizeof target || n + 1 + rest > sizeof left) return stop(ENAMETOOLONG);
			memmove(left + n + 1, path, rest);
			memcpy(left, target, n);
			left[n] = folder ? '/' : 0;
			path = left;
			continue;
		}
		const int fd = openat(way.here(), part, wanted | O_NOFOLLOW, mode);
		if (last || fd < 0) return fd;
		if (way.depth == DEPTH) {
			close(fd);
			return stop(ENAMETOOLONG);
		}
		way.folders[way.depth++] = fd;
	}
}

int open_beneath(const char *path, int flags, int mode)
{
	const int fd = walk(path, flags | O_CLOEXEC | (flags & O_PATH ? 0 : O_LARGEFILE | O_NONBLOCK), mode);
	struct stat st;
	if (fd < 0 || flags & O_PATH || (!fstat(fd, &st) && (S_ISREG(st.st_mode) || S_ISDIR(st.st_mode)))) return fd;
	close(fd);
	errno = EACCES;
	return -1;
}
