#include "modules.h"
#include "sdl.h"
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <pthread.h>
#include <linux/futex.h>
#include <sched.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/random.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <sys/statvfs.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

static const uint64_t EPOCH_1601 = 116444736000000000ull;
static const DWORD INFINITE = 0xFFFFFFFF, CP_UTF8 = 65001, NO_ATTRIBUTES = 0xFFFFFFFF;
enum { ACCESS_DENIED = 5, INVALID_PARAMETER = 87, FILE_EXISTS = 80, LOCK_VIOLATION = 33, ALREADY_EXISTS = 183, SMALL_BUFFER = 122, NO_ENVVAR = 203, INVALID_ADDRESS = 487,
	BAD_UNICODE = 1113, TIMED_OUT = 1460 };

static int refuse(DWORD error)
{
	teb()->last_error = error;
	return 0;
}

template <class F> static F other(const char *name) { return (F)find_export(name); }
#define OTHER(n, R, ...) other<R(API *)(__VA_ARGS__)>(#n)

static size_t decode(const char *s, const char *end, uint32_t *c)
{
	uint8_t b = *s;
	size_t n = b < 0x80 ? 1 : b >= 0xC2 && b < 0xE0 ? 2 : b >= 0xE0 && b < 0xF0 ? 3 : b >= 0xF0 && b < 0xF5 ? 4 : 0;
	uint32_t v = n == 1 ? b : b & (0x7F >> n);
	*c = 0xFFFD;
	if (!n || n > (size_t)(end - s)) return 1;
	for (size_t i = 1; i < n; i++) {
		if ((s[i] & 0xC0) != 0x80) return 1;
		v = v << 6 | (s[i] & 0x3F);
	}
	if ((n == 3 && v < 0x800) || (n == 4 && (v < 0x10000 || v > 0x10FFFF)) || (v >= 0xD800 && v < 0xE000)) return 1;
	*c = v;
	return n;
}

static size_t widen(const char *in, size_t n, uint16_t *out, size_t room, bool *bad)
{
	size_t used = 0;
	for (const char *end = in + n; in < end;) {
		uint32_t c;
		size_t step = decode(in, end, &c);
		if (c == 0xFFFD && step == 1) *bad = true;
		in += step;
		uint16_t u[2] = {(uint16_t)c};
		int units = c > 0xFFFF ? 2 : 1;
		if (units == 2) u[0] = 0xD7C0 + (c >> 10), u[1] = 0xDC00 | (c & 0x3FF);
		for (int i = 0; i < units; i++, used++)
			if (used < room) out[used] = u[i];
	}
	return used;
}

static size_t narrow(const uint16_t *in, size_t n, char *out, size_t room)
{
	size_t used = 0;
	for (size_t i = 0; i < n; i++) {
		uint32_t c = in[i];
		if (c >= 0xD800 && c < 0xDC00 && i + 1 < n && (in[i + 1] & 0xFC00) == 0xDC00) c = 0x10000 + ((c & 0x3FF) << 10) + (in[++i] & 0x3FF);
		else if (c >= 0xD800 && c < 0xE000) c = 0xFFFD;
		int more = c < 0x80 ? 0 : c < 0x800 ? 1 : c < 0x10000 ? 2 : 3;
		static const uint8_t lead[] = {0, 0xC0, 0xE0, 0xF0};
		if (used < room) out[used] = lead[more] | c >> (6 * more);
		used++;
		while (more--) {
			if (used < room) out[used] = 0x80 | (c >> (6 * more) & 0x3F);
			used++;
		}
	}
	return used;
}

static int API lstrlenW(const uint16_t *s)
{
	int n = 0;
	while (s && s[n]) n++;
	return n;
}

size_t to_utf16(const char *in, uint16_t *out, size_t room)
{
	bool bad;
	size_t n = widen(in, strlen(in), out, room - 1, &bad);
	out[n < room ? n : room - 1] = 0;
	return n;
}

size_t to_utf8(const uint16_t *in, char *out, size_t room)
{
	size_t n = narrow(in, lstrlenW(in), out, room - 1);
	out[n < room ? n : room - 1] = 0;
	return n;
}

static int API MultiByteToWideChar(DWORD page, DWORD flags, const char *in, int n, uint16_t *out, int room)
{
	if (page != CP_UTF8) return OTHER(MultiByteToWideChar, int, DWORD, DWORD, const char *, int, uint16_t *, int)(page, flags, in, n, out, room);
	bool bad = false;
	int used = widen(in, n < 0 ? strlen(in) + 1 : n, out, room, &bad);
	if (bad && flags & 8) return refuse(BAD_UNICODE);
	return room && used > room ? refuse(SMALL_BUFFER) : used;
}

static int API WideCharToMultiByte(DWORD page, DWORD flags, const uint16_t *in, int n, char *out, int room, const char *spare, int *lost)
{
	if (page != CP_UTF8)
		return OTHER(WideCharToMultiByte, int, DWORD, DWORD, const uint16_t *, int, char *, int, const char *, int *)(page, flags, in, n, out, room, spare, lost);
	int used = narrow(in, n < 0 ? lstrlenW(in) + 1 : n, out, room);
	return room && used > room ? refuse(SMALL_BUFFER) : used;
}

void dos_path(const char *path, char *out, size_t room)
{
	snprintf(out, room, "Z:%s", path);
	for (char *c = out; *c; c++)
		if (*c == '/') *c = '\\';
}

struct Narrow {
	char s[PATH_MAX];
	Narrow(const uint16_t *in) { to_utf8(in, s, sizeof s); }
};

struct Path {
	char s[PATH_MAX];
	bool ok;
	Path(const char *in) : ok(resolve_name(in, s)) {}
	Path(const uint16_t *in) : Path(Narrow(in).s) {}
};

struct Parent {
	const char *base;
	int fd;
	Parent(const Path &p) : fd(p.ok ? open_parent(p.s, &base) : -1)
	{
		if (p.ok && fd < 0) fail();
	}
	~Parent()
	{
		if (fd >= 0) close(fd);
	}
};

static int done(int bad) { return bad ? fail(), 0 : 1; }

static int fd_of(HANDLE h) { return (uintptr_t)h - FILE_HANDLES < 0x10000 ? (int)((uintptr_t)h - FILE_HANDLES) : -1; }

static HANDLE open_file(const Path &path, DWORD access, DWORD shared, const void *rights, DWORD how, DWORD flags)
{
	static const int create[] = {0, O_CREAT | O_EXCL, O_CREAT | O_TRUNC, 0, O_CREAT, O_TRUNC};
	if (how < 1 || how > 5) return refuse(INVALID_PARAMETER), INVALID_HANDLE;
	if (!path.ok) return INVALID_HANDLE;
	bool r = access & 0x90000001, w = access & 0x50000002, append = access & 4 && !w;
	int mode = (w || append ? r ? O_RDWR : O_WRONLY : r || create[how] ? O_RDONLY : O_PATH) | create[how];
	if (append) mode |= O_APPEND;
	if (flags & 0x00200000) mode |= O_NOFOLLOW;
	int fd = open_shared(path.s, mode, mode & O_CREAT ? rights ? 0600 : 0644 : 0, w || append, r || w || append ? shared : 2);
	struct stat64 st;
	if (fd >= 0 && !(flags & 0x02000000) && !fstat64(fd, &st) && S_ISDIR(st.st_mode)) {
		close(fd);
		fd = -1;
		errno = EISDIR;
	}
	int error = errno;
	note("files", "open %s (access %x, how %u, flags %x) = %d", path.s, access, how, flags, fd);
	if (fd >= 0) return (HANDLE)(FILE_HANDLES + fd);
	errno = error;
	fail();
	if (how == 1 && error == EEXIST) refuse(FILE_EXISTS);
	return INVALID_HANDLE;
}

static HANDLE API CreateFileA(const char *name, DWORD access, DWORD shared, void *rights, DWORD how, DWORD flags, HANDLE) { return open_file(name, access, shared, rights, how, flags); }
static HANDLE API CreateFileW(const uint16_t *name, DWORD access, DWORD shared, void *rights, DWORD how, DWORD flags, HANDLE) { return open_file(name, access, shared, rights, how, flags); }

struct FileTime {
	uint32_t low, high;
	void set(const struct timespec &t)
	{
		uint64_t v = t.tv_sec * 10000000ull + t.tv_nsec / 100 + EPOCH_1601;
		low = v;
		high = v >> 32;
	}
};

static DWORD attributes(const struct stat64 &st, bool link_to_dir)
{
	DWORD a = S_ISDIR(st.st_mode) || link_to_dir ? 0x10 : S_ISREG(st.st_mode) || S_ISLNK(st.st_mode) ? 0 : 0x40;
	if (S_ISLNK(st.st_mode)) a |= 0x400;
	if (!(st.st_mode & 0222)) a |= 1;
	return a ? a : 0x80;
}

bool stat_beneath(const char *path, int flags, struct stat64 *st)
{
	int fd = open_beneath(path, O_PATH | flags);
	if (fd < 0) return false;
	bool ok = !fstat64(fd, st);
	close(fd);
	return ok;
}

static DWORD path_attributes(const Path &p, struct stat64 *st)
{
	struct stat64 target;
	if (!p.ok) return NO_ATTRIBUTES;
	if (!stat_beneath(p.s, O_NOFOLLOW, st)) return fail(), NO_ATTRIBUTES;
	return attributes(*st, S_ISLNK(st->st_mode) && stat_beneath(p.s, 0, &target) && S_ISDIR(target.st_mode));
}

static DWORD get_attributes(const Path &p)
{
	struct stat64 st;
	return path_attributes(p, &st);
}

static DWORD API GetFileAttributesA(const char *name) { return get_attributes(name); }
static DWORD API GetFileAttributesW(const uint16_t *name) { return get_attributes(name); }

struct FileInfo {
	DWORD attributes;
	FileTime created, accessed, written;
};

static void fill(FileInfo *out, DWORD a, const struct stat64 &st)
{
	out->attributes = a;
	out->created.set(st.st_mtim);
	out->accessed.set(st.st_atim);
	out->written.set(st.st_mtim);
}

static int API GetFileAttributesExW(const uint16_t *name, int, FileInfo *out)
{
	struct stat64 st;
	DWORD a = path_attributes(name, &st), *size = (DWORD *)(out + 1);
	if (a == NO_ATTRIBUTES) return 0;
	fill(out, a, st);
	size[0] = st.st_size >> 32;
	size[1] = st.st_size;
	return 1;
}

static int API GetFileInformationByHandle(HANDLE h, FileInfo *out)
{
	struct stat64 st;
	DWORD *d = (DWORD *)(out + 1);
	if (fstat64(fd_of(h), &st)) return fail(), 0;
	fill(out, attributes(st, false), st);
	d[0] = st.st_dev;
	d[1] = st.st_size >> 32;
	d[2] = st.st_size;
	d[3] = st.st_nlink;
	d[4] = st.st_ino >> 32;
	d[5] = st.st_ino;
	return 1;
}

static int API GetFileInformationByHandleEx(HANDLE h, int what, DWORD *out, DWORD size)
{
	struct stat64 st;
	if (what != 9 || size < 8) return refuse(INVALID_PARAMETER);
	if (fstat64(fd_of(h), &st)) return fail(), 0;
	out[0] = attributes(st, false);
	out[1] = S_ISLNK(st.st_mode) ? 0xA000000C : 0;
	return 1;
}

static int API GetFileSizeEx(HANDLE h, int64_t *out)
{
	struct stat64 st;
	if (fstat64(fd_of(h), &st)) return fail(), 0;
	*out = st.st_size;
	return 1;
}

static DWORD API GetFileSize(HANDLE h, DWORD *high)
{
	int64_t n;
	if (!GetFileSizeEx(h, &n)) return 0xFFFFFFFF;
	if (high) *high = n >> 32;
	teb()->last_error = 0;
	return n;
}

static int API GetFileTime(HANDLE h, FileTime *created, FileTime *accessed, FileTime *written)
{
	struct stat64 st;
	if (fstat64(fd_of(h), &st)) return fail(), 0;
	if (created) created->set(st.st_mtim);
	if (accessed) accessed->set(st.st_atim);
	if (written) written->set(st.st_mtim);
	return 1;
}

static int API SetFilePointerEx(HANDLE h, int64_t to, int64_t *now, DWORD whence)
{
	int64_t at = lseek64(fd_of(h), to, whence);
	if (at < 0) return fail(), 0;
	if (now) *now = at;
	return 1;
}

struct Overlapped {
	DWORD status, count, low, high;
	HANDLE event;
};

static int lock(HANDLE h, short kind, bool wait, const Overlapped *at, uint64_t n)
{
	struct flock l = {};
	l.l_type = kind;
	l.l_start = (uint64_t)at->high << 32 | at->low;
	l.l_len = n > (uint64_t)INT64_MAX - l.l_start ? 0 : n;
	int bad;
	do bad = fcntl(fd_of(h), wait ? F_OFD_SETLKW : F_OFD_SETLK, &l);
	while (bad && errno == EINTR);
	return bad && (errno == EAGAIN || errno == EACCES) ? refuse(LOCK_VIOLATION) : done(bad);
}

static int API LockFileEx(HANDLE h, DWORD flags, DWORD, DWORD low, DWORD high, const Overlapped *at) { return lock(h, flags & 2 ? F_WRLCK : F_RDLCK, !(flags & 1), at, (uint64_t)high << 32 | low); }
static int API UnlockFileEx(HANDLE h, DWORD, DWORD low, DWORD high, const Overlapped *at) { return lock(h, F_UNLCK, false, at, (uint64_t)high << 32 | low); }

static int API GetDiskFreeSpaceExW(const uint16_t *name, uint64_t *mine, uint64_t *all, uint64_t *unused)
{
	struct statvfs v;
	Path p(name ? Narrow(name).s : ".");
	int fd = p.ok ? open_beneath(p.s, O_PATH) : -1, bad = fd < 0 || fstatvfs(fd, &v);
	if (bad && p.ok) fail();
	if (fd >= 0) close(fd);
	if (bad) return 0;
	if (mine) *mine = (uint64_t)v.f_bavail * v.f_frsize;
	if (all) *all = (uint64_t)v.f_blocks * v.f_frsize;
	if (unused) *unused = (uint64_t)v.f_bfree * v.f_frsize;
	return 1;
}

static DWORD give(const char *s, uint16_t *out, DWORD room)
{
	uint16_t wide[PATH_MAX + 8];
	DWORD n = to_utf16(s, wide, PATH_MAX + 8);
	if (n >= room) return n + 1;
	memcpy(out, wide, (n + 1) * 2);
	return n;
}

static DWORD API GetFinalPathNameByHandleW(HANDLE h, uint16_t *out, DWORD room, DWORD flags)
{
	char link[64], path[PATH_MAX], dos[PATH_MAX + 8] = "\\\\?\\";
	if (flags & 7) return refuse(INVALID_PARAMETER);
	snprintf(link, sizeof link, "/proc/self/fd/%d", fd_of(h));
	ssize_t n = readlink(link, path, sizeof path - 1);
	if (n < 0) return fail(), 0;
	path[n] = 0;
	dos_path(path, dos + 4, sizeof dos - 4);
	return give(dos, out, room);
}

static DWORD API GetCurrentDirectoryW(DWORD room, uint16_t *out)
{
	char path[PATH_MAX], dos[PATH_MAX + 8];
	if (!getcwd(path, sizeof path)) return fail(), 0;
	dos_path(path, dos, sizeof dos);
	return give(dos, out, room);
}

static int remove(const Path &p, int flags)
{
	Parent at(p);
	return at.fd < 0 ? 0 : done((!flags && in_use(p.s)) || unlinkat(at.fd, at.base, flags));
}

static int API DeleteFileW(const uint16_t *name) { return remove(name, 0); }
static int API RemoveDirectoryW(const uint16_t *name) { return remove(name, AT_REMOVEDIR); }

static int API CreateDirectoryW(const uint16_t *name, void *)
{
	Parent at(name);
	return at.fd < 0 ? 0 : done(mkdirat(at.fd, at.base, 0755));
}

static int move(const Path &from, const Path &to, DWORD flags)
{
	enum { KEEP_TARGET = 1 };
	Parent a(from), b(to);
	if (a.fd < 0 || b.fd < 0) return 0;
	if (in_use(from.s) || in_use(to.s)) return done(1);
	int how = flags & 1 ? 0 : KEEP_TARGET, bad = syscall(SYS_renameat2, a.fd, a.base, b.fd, b.base, how);
	if (bad && errno == EINVAL && how) {
		if (!faccessat(b.fd, b.base, F_OK, AT_SYMLINK_NOFOLLOW)) return refuse(ALREADY_EXISTS);
		bad = syscall(SYS_renameat2, a.fd, a.base, b.fd, b.base, 0);
	}
	return done(bad);
}

static int API MoveFileExA(const char *from, const char *to, DWORD flags) { return to ? move(from, to, flags) : refuse(INVALID_PARAMETER); }
static int API MoveFileExW(const uint16_t *from, const uint16_t *to, DWORD flags) { return to ? move(from, to, flags) : refuse(INVALID_PARAMETER); }

struct FindA {
	DWORD attributes, rest[8], tag, reserved;
	char name[260], short_name[14], pad[2];
};
struct FindW {
	DWORD attributes, rest[8], tag, reserved;
	uint16_t name[260], short_name[14];
};
static_assert(sizeof(FindA) == 320 && sizeof(FindW) == 592, "WIN32_FIND_DATA layouts");

static void convert(const FindA &a, FindW *w)
{
	memcpy(w, &a, offsetof(FindA, name));
	if (a.tag) w->attributes = (w->attributes & ~0x80) | 0x400;
	to_utf16(a.name, w->name, 260);
	w->short_name[0] = 0;
}

static HANDLE API FindFirstFileExW(const uint16_t *spec, int, FindW *out, int, void *, DWORD)
{
	FindA a;
	HANDLE h = find_first(Narrow(spec).s, &a, true);
	if (h != INVALID_HANDLE) convert(a, out);
	return h;
}

static HANDLE API FindFirstFileW(const uint16_t *spec, FindW *out) { return FindFirstFileExW(spec, 0, out, 0, nullptr, 0); }

static int API FindNextFileW(HANDLE h, FindW *out)
{
	FindA a;
	if (!OTHER(FindNextFileA, int, HANDLE, FindA *)(h, &a)) return 0;
	convert(a, out);
	return 1;
}

struct IoStatus {
	DWORD status, count;
};

static DWORD nt_io(HANDLE h, IoStatus *out, void *buf, DWORD n, const int64_t *at, bool put)
{
	int fd = fd_of(h);
	ssize_t r = put ? at && *at >= 0 ? pwrite64(fd, buf, n, *at) : write(fd, buf, n) : at && *at >= 0 ? pread64(fd, buf, n, *at) : read(fd, buf, n);
	out->count = r < 0 ? 0 : r;
	return out->status = r < 0 ? 0xC0000001 : !r && n && !put ? 0xC0000011 : 0;
}

static DWORD API NtReadFile(HANDLE h, HANDLE, void *, void *, IoStatus *out, void *buf, DWORD n, const int64_t *at, DWORD *) { return nt_io(h, out, buf, n, at, false); }
static DWORD API NtWriteFile(HANDLE h, HANDLE, void *, void *, IoStatus *out, void *buf, DWORD n, const int64_t *at, DWORD *) { return nt_io(h, out, buf, n, at, true); }
static DWORD API RtlNtStatusToDosError(DWORD s) { return !s ? 0 : s == 0xC0000011 ? 38 : 317; }

static const uint16_t *API GetCommandLineW()
{
	static uint16_t line[sizeof command_line];
	if (!line[0]) to_utf16(command_line, line, sizeof command_line);
	return line;
}

static DWORD API GetEnvironmentVariableW(const uint16_t *name, uint16_t *out, DWORD room)
{
	char key[256];
	to_utf8(name, key, sizeof key);
	const char *v = getenv(key);
	if (!v || strlen(v) >= PATH_MAX) return refuse(NO_ENVVAR);
	teb()->last_error = 0;
	return give(v, out, room);
}

static HANDLE API CreateEventW(void *safety, int manual, int signaled, const uint16_t *) { return OTHER(CreateEventA, HANDLE, void *, int, int, const char *)(safety, manual, signaled, nullptr); }

static uint64_t clock_ns(clockid_t c)
{
	struct timespec t;
	clock_gettime(c, &t);
	return t.tv_sec * 1000000000ull + t.tv_nsec;
}

static int API GetThreadTimes(HANDLE, uint64_t *born, uint64_t *gone, uint64_t *kernel, uint64_t *user)
{
	*born = *gone = *kernel = 0;
	*user = clock_ns(CLOCK_THREAD_CPUTIME_ID) / 100;
	return 1;
}

static uint64_t API GetTickCount64() { return clock_ns(CLOCK_MONOTONIC) / 1000000; }

static int API QueryPerformanceCounter(uint64_t *v) { return *v = clock_ns(CLOCK_MONOTONIC), 1; }
static int API QueryPerformanceFrequency(uint64_t *v) { return *v = 1000000000, 1; }
static void API GetSystemTimePreciseAsFileTime(uint64_t *v) { *v = clock_ns(CLOCK_REALTIME) / 100 + EPOCH_1601; }

static void API GetSystemInfo(DWORD *si)
{
	static const DWORD info[] = {0, 4096, 0x10000, 0x7FFEFFFF, 0, 0, 586, 0x10000, 6};
	memcpy(si, info, sizeof info);
	si[5] = sysconf(_SC_NPROCESSORS_ONLN);
	si[4] = si[5] >= 32 ? 0xFFFFFFFF : (1u << si[5]) - 1;
}

struct Region {
	uint32_t start, end;
	int prot;
};

struct MapQuery {
	uint64_t size, flags, address, start, end, prot, page, offset, inode;
	DWORD major, minor, name_room, id_room;
	uint64_t name, id;
};

static bool ask_kernel(uint32_t a, Region *r)
{
	static int maps = -1;
	if (maps < 0) maps = open("/proc/self/maps", O_RDONLY | O_CLOEXEC);
	MapQuery q = {};
	q.size = sizeof q;
	q.flags = 0x10;
	q.address = a;
	if (ioctl(maps, ASK_MEMORY_MAP, &q)) return errno == ENOENT;
	if (q.start > a) r->end = q.start;
	else *r = {(uint32_t)q.start, (uint32_t)q.end, (int)(q.prot & 7)};
	return true;
}

static Region region_at(uint32_t a)
{
	Region r = {0, 0xFFFFF000, -1};
	if (ask_kernel(a, &r)) return r;
	FILE *f = fopen("/proc/self/maps", "re");
	char line[PATH_MAX + 100];
	while (f && fgets(line, sizeof line, f)) {
		uint32_t start, end;
		char p[5];
		if (sscanf(line, "%x-%x %4s", &start, &end, p) != 3) continue;
		if (end <= a) {
			r.start = end;
			continue;
		}
		if (start > a) r.end = start;
		else r = {start, end, (p[0] == 'r' ? PROT_READ : 0) | (p[1] == 'w' ? PROT_WRITE : 0) | (p[2] == 'x' ? PROT_EXEC : 0)};
		break;
	}
	if (f) fclose(f);
	return r;
}

static const DWORD PAGE_OF[] = {0x01, 0x02, 0x04, 0x04, 0x10, 0x20, 0x40, 0x40};

static int prot_of(DWORD page)
{
	for (int i = 0; i < 8; i++)
		if (PAGE_OF[i] == (page & 0xFF)) return i == 2 ? PROT_READ | PROT_WRITE : i == 6 ? 7 : i;
	return page & 0x08 ? PROT_READ | PROT_WRITE : page & 0x80 ? 7 : -1;
}

static size_t API VirtualQuery(uint32_t a, DWORD *out, size_t room)
{
	if (room < 28) return 0;
	Region r = region_at(a);
	bool used = r.prot >= 0;
	Module *m = module_at((void *)a);
	out[0] = a & ~0xFFF;
	out[1] = !used ? 0 : m ? (uint32_t)m->base : r.start;
	out[2] = used ? 0x40 : 0;
	out[3] = r.end - out[0];
	out[4] = used ? 0x1000 : 0x10000;
	out[5] = used ? PAGE_OF[r.prot] : 1;
	out[6] = !used ? 0 : m ? 0x1000000 : 0x20000;
	return 28;
}

static int API VirtualProtect(uint32_t a, size_t n, DWORD page, DWORD *old)
{
	Region r = region_at(a);
	int prot = prot_of(page);
	uint32_t start = a & ~0xFFF;
	if (r.prot < 0 || prot < 0) return refuse(r.prot < 0 ? INVALID_ADDRESS : INVALID_PARAMETER);
	if (mprotect((void *)start, a + n - start, prot)) return refuse(INVALID_ADDRESS);
	*old = PAGE_OF[r.prot];
	return 1;
}

static long futex(volatile void *p, int op, uint32_t v, const struct timespec *t = nullptr) { return syscall(SYS_futex, p, op | FUTEX_PRIVATE_FLAG, v, t, nullptr, 0); }
static void wake_all(volatile void *p) { futex(p, FUTEX_WAKE, INT_MAX); }

static bool wait_ms(volatile void *p, uint32_t seen, DWORD ms)
{
	struct timespec t = {(time_t)(ms / 1000), (long)(ms % 1000) * 1000000};
	return !(futex(p, FUTEX_WAIT, seen, ms == INFINITE ? nullptr : &t) && errno == ETIMEDOUT);
}

static const uint32_t WRITER = 0x80000000;

static void API InitializeSRWLock(uint32_t *l) { *l = 0; }

static void API AcquireSRWLockExclusive(uint32_t *l)
{
	for (uint32_t v = 0; !__atomic_compare_exchange_n(l, &v, WRITER, false, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST); v = 0) wait_ms(l, v, INFINITE);
}

static void API AcquireSRWLockShared(uint32_t *l)
{
	uint32_t v = __atomic_load_n(l, __ATOMIC_SEQ_CST);
	for (;;) {
		if (v & WRITER) {
			wait_ms(l, v, INFINITE);
			v = __atomic_load_n(l, __ATOMIC_SEQ_CST);
		} else if (__atomic_compare_exchange_n(l, &v, v + 1, false, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST)) {
			return;
		}
	}
}

static void API ReleaseSRWLockExclusive(uint32_t *l)
{
	__atomic_store_n(l, 0, __ATOMIC_SEQ_CST);
	wake_all(l);
}

static void API ReleaseSRWLockShared(uint32_t *l)
{
	if (!__atomic_sub_fetch(l, 1, __ATOMIC_SEQ_CST)) wake_all(l);
}

static void API InitializeConditionVariable(uint32_t *c) { *c = 0; }

static void API WakeAllConditionVariable(uint32_t *c)
{
	__atomic_add_fetch(c, 1, __ATOMIC_SEQ_CST);
	wake_all(c);
}

static void API WakeConditionVariable(uint32_t *c)
{
	__atomic_add_fetch(c, 1, __ATOMIC_SEQ_CST);
	futex(c, FUTEX_WAKE, 1);
}

static int API SleepConditionVariableCS(uint32_t *c, void *lock, DWORD ms)
{
	uint32_t seen = __atomic_load_n(c, __ATOMIC_SEQ_CST);
	OTHER(LeaveCriticalSection, void, void *)(lock);
	bool woken = wait_ms(c, seen, ms);
	OTHER(EnterCriticalSection, void, void *)(lock);
	return woken ? 1 : refuse(TIMED_OUT);
}

static int API TryEnterCriticalSection(pthread_mutex_t *m) { return !pthread_mutex_trylock(m); }

static int API InitOnceBeginInitialize(uint32_t *once, DWORD flags, int *pending, void **context)
{
	for (;;) {
		uint32_t v = 0;
		if (flags & 1 ? !(v = __atomic_load_n(once, __ATOMIC_SEQ_CST)) : __atomic_compare_exchange_n(once, &v, 1, false, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST)) {
			*pending = 1;
			return flags & 1 ? refuse(31) : 1;
		}
		if (v & 2) {
			*pending = 0;
			if (context) *context = (void *)(v & ~3);
			return 1;
		}
		wait_ms(once, v, INFINITE);
	}
}

static int API InitOnceComplete(uint32_t *once, DWORD flags, void *context)
{
	__atomic_store_n(once, flags & 4 ? 0 : (uint32_t)context | 2, __ATOMIC_SEQ_CST);
	wake_all(once);
	return 1;
}

static int API WaitOnAddress(volatile void *p, const void *seen, size_t n, DWORD ms)
{
	if (n > 4) die("WaitOnAddress on %zu bytes is not supported", n);
	volatile uint32_t *word = (volatile uint32_t *)((uintptr_t)p & ~3);
	uint32_t v = __atomic_load_n(word, __ATOMIC_SEQ_CST);
	if (memcmp((uint8_t *)&v + ((uintptr_t)p & 3), seen, n)) return 1;
	return wait_ms(word, v, ms) ? 1 : refuse(TIMED_OUT);
}

static void API WakeByAddressAll(void *p) { wake_all((void *)((uintptr_t)p & ~3)); }
static void API WakeByAddressSingle(void *p) { WakeByAddressAll(p); }

static HANDLE API CreateToolhelp32Snapshot(DWORD what, DWORD)
{
	int fd = what & 4 ? memfd_create("threads", MFD_CLOEXEC) : -1;
	if (fd < 0) return refuse(INVALID_PARAMETER), INVALID_HANDLE;
	DIR *tasks = opendir("/proc/self/task");
	while (struct dirent *e = tasks ? readdir(tasks) : nullptr) {
		DWORD tid = atoi(e->d_name);
		if (tid && write(fd, &tid, 4) != 4) break;
	}
	if (tasks) closedir(tasks);
	return (HANDLE)(FILE_HANDLES + fd);
}

static int API Thread32Next(HANDLE h, DWORD *out)
{
	DWORD tid;
	if (read(fd_of(h), &tid, 4) != 4) return refuse(18);
	memset(out + 1, 0, 24);
	out[2] = tid;
	out[3] = teb()->pid;
	out[4] = 8;
	return 1;
}

static int API Thread32First(HANDLE h, DWORD *out)
{
	lseek(fd_of(h), 0, SEEK_SET);
	return Thread32Next(h, out);
}

static int fold_ascii(int c) { return c >= 'a' && c <= 'z' ? c - 32 : c; }

static int API CompareStringOrdinal(const uint16_t *a, int na, const uint16_t *b, int nb, int fold)
{
	if (na < 0) na = lstrlenW(a);
	if (nb < 0) nb = lstrlenW(b);
	for (int i = 0; i < na && i < nb; i++) {
		int x = fold ? fold_ascii(a[i]) : a[i], y = fold ? fold_ascii(b[i]) : b[i];
		if (x != y) return x < y ? 1 : 3;
	}
	return na < nb ? 1 : na > nb ? 3 : 2;
}

static DWORD API SleepEx(DWORD ms, int) { return OTHER(Sleep, void, DWORD)(ms), 0; }
static DWORD API WaitForSingleObjectEx(HANDLE h, DWORD ms, int) { return OTHER(WaitForSingleObject, DWORD, HANDLE, DWORD)(h, ms); }
static int API SwitchToThread() { return !sched_yield(); }
static void *API AddVectoredExceptionHandler(DWORD, void *handler) { return handler; }

static int API ProcessPrng(void *out, size_t n)
{
	for (uint8_t *p = (uint8_t *)out; n;) {
		ssize_t r = getrandom(p, n, 0);
		if (r < 0 && errno != EINTR) die("getrandom: %s", strerror(errno));
		if (r > 0) p += r, n -= r;
	}
	return 1;
}

static int32_t API BCryptGenRandom(void *, void *out, DWORD n, DWORD) { return ProcessPrng(out, n), 0; }

static int API SetThreadPriority(HANDLE thread, int level)
{
	return (intptr_t)thread == -2 && !setpriority(PRIO_PROCESS, 0, -5 * level);
}

static void *API WindowFromDC(void *dc) { return dc; }
static void *API wglGetCurrentContext() { return sdl.GL_GetCurrentContext(); }

static int API GetClientRect(HANDLE w, int *r)
{
	if (!OTHER(GetWindowRect, int, HANDLE, int *)(w, r)) return 0;
	r[2] -= r[0];
	r[3] -= r[1];
	r[0] = r[1] = 0;
	return 1;
}

static int API PostMessageA(HANDLE w, DWORD message, uintptr_t a, uintptr_t b)
{
	uintptr_t m[] = {(uintptr_t)w, message, a, b, now_ms(), 0, 0};
	OTHER(DispatchMessageA, int, const uintptr_t *)(m);
	return 1;
}

static void *API GlobalAlloc(DWORD, size_t n) { return OTHER(HeapAlloc, void *, HANDLE, DWORD, size_t)(nullptr, 0, n); }
static void *API GlobalLock(void *p) { return p; }
static void *API GlobalFree(void *p) { return OTHER(HeapFree, int, HANDLE, DWORD, void *)(nullptr, 0, p) ? nullptr : p; }
static Window *API GetActiveWindow() { return main_window; }

static void *API SetClipboardData(DWORD kind, void *text)
{
	if (kind != 1 || !text || sdl.SetClipboardText((char *)text)) return nullptr;
	GlobalFree(text);
	return text;
}

static char *pasted;

static char *API GetClipboardData(DWORD kind)
{
	if (kind != 1) return nullptr;
	if (pasted) sdl.free(pasted);
	return pasted = sdl.GetClipboardText();
}

static size_t API GlobalSize(void *p) { return p && p == pasted ? strlen(pasted) + 1 : 0; }

static int API wvsprintfA(char *out, const char *fmt, va_list ap) { return format(out, 1025, fmt, ap); }

static int wsprintfA(char *out, const char *fmt, ...)
{
	va_list ap;
	va_start(ap, fmt);
	int n = wvsprintfA(out, fmt, ap);
	va_end(ap);
	return n;
}

const Export kernel_dll_exports[] = {
	FN(lstrlenW), FN(MultiByteToWideChar), FN(WideCharToMultiByte), FN(CompareStringOrdinal), FN(GetCommandLineW), FN(GetEnvironmentVariableW),
	FN(CreateFileA), FN(CreateFileW), FN(GetFileAttributesA), FN(GetFileAttributesW), FN(GetFileAttributesExW),
	FN(GetFileInformationByHandle), FN(GetFileInformationByHandleEx), FN(GetFileSize), FN(GetFileSizeEx), FN(GetFileTime), FN(SetFilePointerEx),
	FN(GetFinalPathNameByHandleW), FN(GetCurrentDirectoryW), FN(CreateDirectoryW), FN(RemoveDirectoryW), FN(DeleteFileW),
	FN(MoveFileExA), FN(MoveFileExW), FN(LockFileEx), FN(UnlockFileEx), FN(GetDiskFreeSpaceExW), FN(FindFirstFileW), FN(FindFirstFileExW), FN(FindNextFileW),
	FN(NtReadFile), FN(NtWriteFile), FN(RtlNtStatusToDosError),
	FN(CreateEventW), FN(GetTickCount64), FN(GetThreadTimes), FN(QueryPerformanceCounter), FN(QueryPerformanceFrequency), FN(GetSystemTimePreciseAsFileTime), FN(GetSystemInfo),
	FN(VirtualQuery), FN(VirtualProtect),
	FN(InitializeSRWLock), FN(AcquireSRWLockExclusive), FN(AcquireSRWLockShared), FN(ReleaseSRWLockExclusive), FN(ReleaseSRWLockShared),
	FN(InitializeConditionVariable), FN(WakeAllConditionVariable), FN(WakeConditionVariable), FN(SleepConditionVariableCS), FN(TryEnterCriticalSection),
	FN(InitOnceBeginInitialize), FN(InitOnceComplete), FN(WaitOnAddress), FN(WakeByAddressAll), FN(WakeByAddressSingle),
	FN(CreateToolhelp32Snapshot), FN(Thread32First), FN(Thread32Next), FN(SleepEx), FN(WaitForSingleObjectEx), FN(SwitchToThread),
	FN(ProcessPrng), FN(BCryptGenRandom), FN(WindowFromDC), FN(SetThreadPriority), FN(wglGetCurrentContext), FN(GetClientRect), FN(PostMessageA), {"PostMessageW", (void *)PostMessageA, false}, FN(wvsprintfA), FN(wsprintfA),
	FN(GlobalAlloc), FN(GlobalLock), FN(GlobalFree), FN(GetActiveWindow), FN(SetClipboardData), FN(GetClipboardData), FN(GlobalSize),
	STUB(OpenClipboard, 1, void *), STUB(EmptyClipboard, 1), STUB(CloseClipboard, 1), STUB(GlobalUnlock, 1, void *),
	{"AddVectoredExceptionHandler", (void *)AddVectoredExceptionHandler, true},
	STUB(FlushInstructionCache, 1, HANDLE, void *, size_t), STUB(SetThreadStackGuarantee, 1, void *), STUB(IsThreadAFiber, 0),
	STUB(IsDBCSLeadByteEx, 0, DWORD, uint8_t), STUB(SetHandleInformation, 1, HANDLE, DWORD, DWORD), STUB(GetCurrentThread, -2),
	STUB(FreeEnvironmentStringsW, 1, void *), STUB(GetConsoleOutputCP, 65001),
	{},
};
