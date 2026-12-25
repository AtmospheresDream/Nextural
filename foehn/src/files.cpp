#include "modules.h"
#include <ctype.h>
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <signal.h>
#include <sys/file.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>

static const uint64_t EPOCH_1601 = 116444736000000000ull;
static const uintptr_t FD_TAG = 0x30000;

void fail()
{
	static const struct { int from; DWORD to; } map[] = {
		{ENOENT, 2}, {ENOTDIR, 3}, {EMFILE, 4}, {EACCES, 5}, {EISDIR, 5}, {EROFS, 5}, {EPERM, 5}, {ENXIO, 5}, {EBADF, 6},
		{EXDEV, 5}, {ELOOP, 5}, {ENOSPC, 112}, {EDQUOT, 112}, {ENOTEMPTY, 145}, {ETXTBSY, 32}, {EEXIST, 183}, {ENAMETOOLONG, 206},
	};
	DWORD e = 87;
	for (auto &m : map)
		if (m.from == errno) e = m.to;
	teb()->last_error = e;
}

static int refuse(DWORD error)
{
	teb()->last_error = error;
	return 0;
}

static bool taken(int fd, int lock) { return flock(fd, lock | LOCK_NB) && errno == EWOULDBLOCK; }

int open_shared(const char *path, int flags, int mode, bool writes, DWORD shared)
{
	const bool lets_write = shared & 2, empty = flags & O_TRUNC;
	if (empty && (flags & O_ACCMODE) == O_RDONLY) flags |= O_RDWR;
	int fd = open_beneath(path, flags & ~O_TRUNC, mode);
	if (fd < 0) return fd;
	if ((writes || !lets_write) && taken(fd, writes && !lets_write ? LOCK_EX : LOCK_SH)) errno = ETXTBSY;
	else if (!empty || !ftruncate(fd, 0)) return fd;
	int error = errno;
	close(fd);
	errno = error;
	return -1;
}

bool in_use(const char *path)
{
	int fd = open_beneath(path, O_RDONLY | O_NOFOLLOW);
	if (fd < 0) return false;
	bool used = taken(fd, LOCK_EX);
	close(fd);
	if (used) errno = ETXTBSY;
	return used;
}

static bool exists(const char *path)
{
	int fd = open_beneath(path, O_PATH);
	if (fd >= 0) return !close(fd);
	return errno != ENOENT && errno != ENOTDIR;
}

static void match_case(char *path)
{
	if (exists(path)) return;
	for (char *part = path, *end; *part; part = *end ? end + 1 : end) {
		end = part + strcspn(part, "/");
		char after = *end, best[256] = "";
		*end = 0;
		bool found = exists(path);
		if (!found) {
			if (part > path) part[-1] = 0;
			int fd = open_beneath(part > path ? path : ".", O_RDONLY | O_DIRECTORY);
			if (part > path) part[-1] = '/';
			DIR *d = fd < 0 ? nullptr : fdopendir(fd);
			while (struct dirent *e = d ? readdir(d) : nullptr)
				if (!strcasecmp(e->d_name, part) && (!*best || strcmp(e->d_name, best) < 0)) strcpy(best, e->d_name);
			if (d) closedir(d);
			if (*best) strcpy(part, best), found = true;
		}
		*end = after;
		if (!found) return;
	}
}

bool resolve(const char *in, char *out)
{
	char full[PATH_MAX];
	size_t root = strrchr(image_path, '/') - image_path, n = root;
	*out = 0;
	if (!strncmp(in, "\\\\?\\", 4)) {
		in += 4;
		if (*in && in[1] != ':') return refuse(3);
	}
	if (!*in) return refuse(3);
	if (in[1] == ':') {
		if ((in[0] | 32) != 'z') return refuse(3);
		in += 2;
	}
	if (*in == '/' || *in == '\\') n = 0;
	memcpy(full, image_path, n);
	while (*in) {
		size_t len = strcspn(in, "/\\"), keep = len;
		if (len == 2 && !memcmp(in, "..", 2)) {
			while (n && full[--n] != '/') {}
		} else {
			while (keep && (in[keep - 1] == '.' || in[keep - 1] == ' ')) keep--;
			if (n + keep + 2 > sizeof full) return refuse(206);
			if (keep) full[n++] = '/';
			memcpy(full + n, in, keep);
			n += keep;
		}
		in += len + (in[len] != 0);
	}
	full[n] = 0;
	if (strncasecmp(full, image_path, root) || (full[root] && full[root] != '/')) {
		note("files", "%s is outside the game folder", full);
		return refuse(5);
	}
	strcpy(out, full[root] ? full + root + 1 : ".");
	match_case(out);
	return true;
}

bool resolve_name(const char *in, char *out)
{
	return resolve(in, out) && (!strpbrk(out, "<>:\"|?*") || refuse(123));
}

static int path_error(const char *path)
{
	int error = errno;
	char parent[PATH_MAX];
	strcpy(parent, path);
	char *slash = strrchr(parent, '/');
	if (slash) *slash = 0;
	errno = error == ENOENT && slash && !exists(parent) ? ENOTDIR : error;
	fail();
	return 0;
}

int open_parent(const char *path, const char **base)
{
	char parent[PATH_MAX];
	strcpy(parent, path);
	char *slash = strrchr(parent, '/');
	*base = slash ? path + (slash + 1 - parent) : path;
	if (slash) *slash = 0;
	return open_beneath(slash ? parent : ".", O_PATH | O_DIRECTORY);
}

static int to_fd(HANDLE h)
{
	uintptr_t v = (uintptr_t)h - FD_TAG;
	return v < 0x10000 ? (int)v : -1;
}

static HANDLE from_fd(int fd) { return (HANDLE)(FD_TAG + fd); }

static int open_device(const char *name)
{
	if (!strcasecmp(name, "CONOUT$")) return dup(1);
	return !strcasecmp(name, "NUL") || !strcasecmp(name, "CONIN$") ? open("/dev/null", O_RDWR | O_CLOEXEC) : -1;
}

static HANDLE API CreateFileA(const char *name, DWORD want, DWORD shared, void *, DWORD how, DWORD, HANDLE)
{
	static const int create[] = {0, O_CREAT | O_EXCL, O_CREAT | O_TRUNC, 0, O_CREAT, O_TRUNC};
	if (how < 1 || how > 5) return refuse(87), INVALID_HANDLE;
	bool r = want & 0x90000001, w = want & 0x50000006;
	char path[PATH_MAX];
	int fd = open_device(name);
	if (fd >= 0) return from_fd(fd);
	if (!resolve_name(name, path)) return INVALID_HANDLE;
	bool existed = !(how & 1) && exists(path);
	fd = open_shared(path, (w ? r ? O_RDWR : O_WRONLY : O_RDONLY) | create[how], create[how] & O_CREAT ? 0644 : 0, w, r || w ? shared : 2);
	struct stat st;
	if (fd >= 0 && !fstat(fd, &st) && S_ISDIR(st.st_mode)) {
		close(fd);
		fd = -1;
		errno = EISDIR;
	}
	note("files", "open %s (%s%s) = %d", path, r ? "r" : "", w ? "w" : "", fd);
	if (fd < 0) {
		path_error(path);
		if (how == 1 && teb()->last_error == 183) refuse(80);
		return INVALID_HANDLE;
	}
	if (!(how & 1)) refuse(existed ? 183 : 0);
	return from_fd(fd);
}

static int API ReadFile(HANDLE h, void *buf, DWORD n, DWORD *got, void *)
{
	ssize_t r = read(to_fd(h), buf, n);
	*got = r < 0 ? 0 : r;
	return r < 0 ? fail(), 0 : 1;
}

static ssize_t show(int fd, const char *s, size_t n)
{
	char clean[512];
	if (n > sizeof clean) n = sizeof clean;
	for (size_t i = 0; i < n; i++) {
		uint8_t c = s[i];
		clean[i] = (c < 32 && c != '\t' && c != '\n' && c != '\r') || (c >= 127 && c < 160) ? '?' : c;
	}
	return write(fd, clean, n);
}

static ssize_t show_line(void *fd, const char *s, size_t n)
{
	for (size_t done = 0; done < n;) {
		ssize_t r = show((intptr_t)fd, s + done, n - done);
		if (r < 0) break;
		done += r;
	}
	return n;
}

void clean_output()
{
	static const cookie_io_functions_t to = {nullptr, show_line, nullptr, nullptr};
	if (FILE *f = fopencookie((void *)STDOUT_FILENO, "w", to)) setvbuf(stdout = f, nullptr, _IOLBF, 0);
	if (FILE *f = fopencookie((void *)STDERR_FILENO, "w", to)) setvbuf(stderr = f, nullptr, _IONBF, 0);
}

static pid_t helpers[2];
static bool for_terminal[3];

void close_inherited_files()
{
	int fd;
	while ((fd = open("/dev/null", O_RDWR)) >= 0 && fd <= STDERR_FILENO) {}
	if (fd >= 0) close(fd);
	DIR *d = opendir("/proc/self/fd");
	while (struct dirent *e = d ? readdir(d) : nullptr) {
		fd = atoi(e->d_name);
		if (fd > STDERR_FILENO && !(fcntl(fd, F_GETFD) & FD_CLOEXEC)) close(fd);
	}
	if (d) closedir(d);
}

[[noreturn]] static void pass_on(int to)
{
	static const int ignored[] = {SIGHUP, SIGINT, SIGQUIT, SIGTERM, SIGPIPE};
	char text[4096];
	ssize_t n;
	for (int s : ignored) signal(s, SIG_IGN);
	prctl(PR_SET_NAME, "foehn-output");
	close(to == STDOUT_FILENO ? STDERR_FILENO : STDOUT_FILENO);
	syscall(SYS_close_range, STDERR_FILENO + 1, ~0u, 0);
	while ((n = read(STDIN_FILENO, text, sizeof text)) > 0) show_line((void *)(intptr_t)to, text, n);
	_exit(0);
}

void keep_output_outside()
{
	struct stat a, b;
	const bool same = !fstat(STDOUT_FILENO, &a) && !fstat(STDERR_FILENO, &b) && a.st_dev == b.st_dev && a.st_ino == b.st_ino;
	int ends[2], nothing = open("/dev/null", O_RDONLY | O_CLOEXEC);
	for (int fd = STDOUT_FILENO; fd <= STDERR_FILENO; fd++) for_terminal[fd] = isatty(fd);
	fflush(nullptr);
	for (int i = 0; i < (same ? 1 : 2); i++) {
		if (pipe2(ends, O_CLOEXEC) || (helpers[i] = fork()) < 0) die("cannot start the helper that writes the game's messages: %s", strerror(errno));
		if (!helpers[i]) {
			dup2(ends[0], STDIN_FILENO);
			close(ends[0]);
			close(ends[1]);
			pass_on(STDOUT_FILENO + i);
		}
		dup2(ends[1], STDOUT_FILENO + i);
		close(ends[0]);
		close(ends[1]);
	}
	if (same) dup2(STDOUT_FILENO, STDERR_FILENO);
	dup2(nothing, STDIN_FILENO);
	close(nothing);
}

void leave(int code)
{
	for (int fd = STDOUT_FILENO; fd <= STDERR_FILENO; fd++)
		if (dup2(STDIN_FILENO, fd) < 0) close(fd);
	for (pid_t helper : helpers)
		for (int ms = 0; helper > 0 && ms < 1000 && !waitpid(helper, nullptr, WNOHANG); ms++) usleep(1000);
	_exit(code);
}

static int API WriteFile(HANDLE h, const void *buf, DWORD n, DWORD *put, void *)
{
	DWORD done = 0;
	int fd = to_fd(h);
	bool read_by_people = fd == STDOUT_FILENO || fd == STDERR_FILENO || isatty(fd);
	while (done < n) {
		const char *s = (const char *)buf + done;
		ssize_t r = read_by_people ? show(fd, s, n - done) : write(fd, s, n - done);
		if (r < 0) break;
		done += r;
	}
	*put = done;
	return done < n ? fail(), 0 : 1;
}

static DWORD API SetFilePointer(HANDLE h, int32_t low, int32_t *high, DWORD whence)
{
	off_t off = high ? (int64_t)*high << 32 | (DWORD)low : low;
	off = lseek(to_fd(h), off, whence);
	if (off < 0) return fail(), 0xFFFFFFFF;
	if (high) *high = off >> 32;
	teb()->last_error = 0;
	return off;
}

static int API SetEndOfFile(HANDLE h)
{
	int fd = to_fd(h);
	return ftruncate(fd, lseek(fd, 0, SEEK_CUR)) ? fail(), 0 : 1;
}

static int API FlushFileBuffers(HANDLE h) { return fsync(to_fd(h)) ? fail(), 0 : 1; }

static DWORD API GetFileType(HANDLE h)
{
	struct stat st;
	int fd = to_fd(h);
	if (fstat(fd, &st)) return fail(), 0;
	if (fd >= 0 && fd <= STDERR_FILENO && for_terminal[fd]) return 2;
	return S_ISCHR(st.st_mode) ? 2 : S_ISFIFO(st.st_mode) || S_ISSOCK(st.st_mode) ? 3 : 1;
}

static HANDLE std_handles[] = {(HANDLE)FD_TAG, (HANDLE)(FD_TAG + 1), (HANDLE)(FD_TAG + 2)};

static HANDLE API GetStdHandle(DWORD n) { return -10 - n < 3 ? std_handles[-10 - n] : (refuse(6), INVALID_HANDLE); }

static int API SetStdHandle(DWORD n, HANDLE h)
{
	if (-10 - n >= 3) return refuse(6);
	std_handles[-10 - n] = h;
	return 1;
}

static int API CloseHandle(HANDLE h)
{
	int fd = to_fd(h);
	if (fd < 0) return close_object(h);
	return fd > 2 && close(fd) ? fail(), 0 : 1;
}

static int API DeleteFileA(const char *name)
{
	char path[PATH_MAX];
	const char *base;
	if (!resolve_name(name, path)) return 0;
	note("files", "delete %s", path);
	int dir = open_parent(path, &base), bad = dir < 0 || in_use(path) || unlinkat(dir, base, 0);
	if (bad) path_error(path);
	if (dir >= 0) close(dir);
	return !bad;
}

static int API CreateDirectoryA(const char *name, void *)
{
	char path[PATH_MAX];
	const char *base;
	if (!resolve_name(name, path)) return 0;
	int dir = open_parent(path, &base), bad = dir < 0 || mkdirat(dir, base, 0755);
	if (bad) path_error(path);
	if (dir >= 0) close(dir);
	return !bad;
}

struct FindData {
	DWORD attributes;
	uint32_t created[2], accessed[2], written[2];
	DWORD size_high, size_low, reserved[2];
	char name[260], short_name[14], pad[2];
};
static_assert(sizeof(FindData) == 320, "WIN32_FIND_DATAA layout");

struct Find {
	char dir[PATH_MAX], pattern[256];
	struct dirent **list;
	int count, next;
	bool links;
};

static bool matches(const char *p, const char *s)
{
	if (!*p) return !*s;
	if (*p == '*') return matches(p + 1, s) || (*s && matches(p, s + 1));
	if (!*s) return !strcmp(p, ".*");
	return (*p == '?' || tolower(*p) == tolower(*s)) && matches(p + 1, s + 1);
}

static bool is_dots(const char *s) { return !strcmp(s, ".") || !strcmp(s, ".."); }

static void file_time(uint32_t *out, const struct timespec &t)
{
	uint64_t v = t.tv_sec * 10000000ull + t.tv_nsec / 100 + EPOCH_1601;
	out[0] = v;
	out[1] = v >> 32;
}

static int by_name(const struct dirent **a, const struct dirent **b)
{
	const char *x = (*a)->d_name, *y = (*b)->d_name;
	if (is_dots(x) || is_dots(y)) return is_dots(x) && is_dots(y) ? strcmp(x, y) : is_dots(y) - is_dots(x);
	while (*x && toupper(*x) == toupper(*y)) x++, y++;
	return toupper(*x) - toupper(*y);
}

static int API FindNextFileA(Find *f, FindData *out)
{
	while (f->next < f->count) {
		const struct dirent *e = f->list[f->next++];
		char path[PATH_MAX + 256];
		struct stat64 st;
		if (!matches(f->pattern, e->d_name)) continue;
		snprintf(path, sizeof path, is_dots(e->d_name) ? "%s" : "%s/%s", f->dir, e->d_name);
		if (!stat_beneath(path, is_dots(e->d_name) ? 0 : O_NOFOLLOW, &st)) continue;
		bool link = S_ISLNK(st.st_mode);
		if (link && !stat_beneath(path, 0, &st)) {
			if (!f->links) continue;
			st.st_size = 0;
		}
		memset(out, 0, sizeof *out);
		out->attributes = S_ISDIR(st.st_mode) ? 0x10 : 0x20;
		file_time(out->created, st.st_mtim);
		file_time(out->accessed, st.st_atim);
		file_time(out->written, st.st_mtim);
		out->size_high = S_ISDIR(st.st_mode) ? 0 : st.st_size >> 32;
		out->size_low = S_ISDIR(st.st_mode) ? 0 : st.st_size;
		if (link) out->reserved[0] = 0xA000000C;
		snprintf(out->name, sizeof out->name, "%s", e->d_name);
		return 1;
	}
	return refuse(18);
}

static int API FindClose(Find *f)
{
	for (int i = 0; i < f->count; i++) free(f->list[i]);
	free(f->list);
	free(f);
	return 1;
}

HANDLE find_first(const char *spec, void *out, bool links)
{
	char dir[PATH_MAX];
	const char *pattern = spec;
	for (const char *c = spec; *c; c++)
		if (strchr("/\\:", *c)) pattern = c + 1;
	snprintf(dir, sizeof dir, "%.*s", (int)(pattern - spec), spec);
	Find *f = (Find *)calloc(1, sizeof *f);
	f->links = links;
	int fd = resolve(*dir ? dir : ".", f->dir) ? open_beneath(f->dir, O_RDONLY | O_DIRECTORY) : (errno = 0, -1);
	snprintf(f->pattern, sizeof f->pattern, "%s", pattern);
	f->count = fd < 0 ? -1 : scandirat(fd, ".", &f->list, nullptr, by_name);
	note("files", "find %s in %s: %d entries", f->pattern, f->dir, f->count);
	if (f->count < 0) {
		f->count = 0;
		if (errno) refuse(errno == ENOENT || errno == ENOTDIR ? 3 : 5);
	}
	if (fd >= 0) close(fd);
	if (f->count) {
		if (FindNextFileA(f, (FindData *)out)) return f;
		refuse(2);
	}
	FindClose(f);
	return INVALID_HANDLE;
}

static HANDLE API FindFirstFileA(const char *spec, FindData *out) { return find_first(spec, out, false); }

static int API WriteConsoleA(HANDLE h, const char *s, DWORD n, DWORD *put, void *) { return WriteFile(h, s, n, put, nullptr); }

static int API WriteConsoleW(HANDLE h, const uint16_t *s, DWORD n, DWORD *put, void *)
{
	DWORD i = 0, one;
	for (; i < n; i++) {
		char c = s[i] < 0x80 ? s[i] : '?';
		if (!WriteFile(h, &c, 1, &one, nullptr)) break;
	}
	if (put) *put = i;
	return i == n;
}

const Export file_exports[] = {
	FN(CreateFileA), FN(ReadFile), FN(WriteFile), FN(SetFilePointer), FN(SetEndOfFile), FN(FlushFileBuffers),
	FN(GetFileType), FN(GetStdHandle), FN(SetStdHandle), FN(WriteConsoleA), FN(WriteConsoleW), FN(CloseHandle), FN(DeleteFileA), FN(CreateDirectoryA),
	FN(FindFirstFileA), FN(FindNextFileA), FN(FindClose),
	STUB(AllocConsole, 1), STUB(FreeConsole, 1), STUB(SetConsoleTitleA, 1, const char *),
	STUB(SetConsoleTextAttribute, 1, HANDLE, WORD), STUB(GetConsoleMode, 0, HANDLE, DWORD *),
	{},
};
