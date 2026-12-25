#include "foehn.h"
#include <ctype.h>
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <linux/audit.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <sched.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/prctl.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>

enum { CREATE_RULESET = 444, ADD_RULE = 445, RESTRICT_SELF = 446, KNOWS_TRUNCATE = 3, KNOWS_ORDERS = 5, KNOWS_SIGNALS = 6, KNOWS_THREADS = 8, ALL_THREADS = 1 << 3 };
enum : uint64_t {
	WRITE_FILE = 1 << 1, READ_FILE = 1 << 2, READ_FOLDER = 1 << 3, REMOVE_FOLDER = 1 << 4, REMOVE_FILE = 1 << 5, MAKE_FOLDER = 1 << 7,
	MAKE_FILE = 1 << 8, MOVE = 1 << 13, TRUNCATE = 1 << 14, EVERYTHING = (1 << 15) - 1, ORDERS = 1 << 15,
	READ = READ_FILE | READ_FOLDER, FOR_FILES = READ_FILE | WRITE_FILE | TRUNCATE | ORDERS,
	CHANGE = READ | WRITE_FILE | TRUNCATE | MAKE_FILE | REMOVE_FILE | MAKE_FOLDER | REMOVE_FOLDER | MOVE,
};
static const uint64_t SIGNALS = 1 << 1;

static int ruleset;
static uint64_t guarded = EVERYTHING;
static char closed[][PATH_MAX] = {"/home", "/home", "/root", "/mnt", "/media", "/srv", "/proc/interrupts", "/proc/softirqs", "/proc/stat", "/sys/kernel/irq"};
static char *const home = closed[0];

struct Calls {
	enum : unsigned { YES = SECCOMP_RET_ALLOW, NO = SECCOMP_RET_ERRNO | EPERM, MISSING = SECCOMP_RET_ERRNO | ENOSYS };
	sock_filter code[512];
	unsigned short n = 0;

	void load(size_t at) { code[n++] = BPF_STMT(BPF_LD | BPF_W | BPF_ABS, (unsigned)at); }
	void load_call() { load(offsetof(seccomp_data, nr)); }
	void answer(unsigned what) { code[n++] = BPF_STMT(BPF_RET | BPF_K, what); }
	void skip_unless(unsigned test, unsigned value, uint8_t count) { code[n++] = BPF_JUMP(BPF_JMP | BPF_K | test, value, 0, count); }
	void on(unsigned call, unsigned what, unsigned test = BPF_JEQ)
	{
		skip_unless(test, call, 1);
		answer(what);
	}
	void on_argument(unsigned call, int i, unsigned test, unsigned value, unsigned what)
	{
		skip_unless(BPF_JEQ, call, 4);
		load(offsetof(seccomp_data, args) + 8 * i);
		on(value, what, test);
		load_call();
	}
	void on_kind_of_order(const uint8_t *kinds, uint8_t count, unsigned what)
	{
		skip_unless(BPF_JEQ, SYS_ioctl, 3 + 2 * count);
		load(offsetof(seccomp_data, args) + 8);
		code[n++] = BPF_STMT(BPF_ALU | BPF_AND | BPF_K, 0xFF00);
		for (int i = 0; i < count; i++) on(kinds[i] << 8, what);
		load_call();
	}
	void on_socket(unsigned call, const uint8_t *families, uint8_t count)
	{
		skip_unless(BPF_JEQ, call, 2 + 2 * count);
		load(offsetof(seccomp_data, args));
		for (int i = 0; i < count; i++) on(families[i], YES);
		answer(NO);
	}
	void on_opening_for_nothing(unsigned call, int i)
	{
		skip_unless(BPF_JEQ, call, 5);
		load(offsetof(seccomp_data, args) + 8 * i);
		code[n++] = BPF_STMT(BPF_ALU | BPF_AND | BPF_K, O_ACCMODE);
		on(O_ACCMODE, NO);
		load_call();
	}
	void on_flags(unsigned call, unsigned order, unsigned flags, unsigned what)
	{
		skip_unless(BPF_JEQ, call, 6);
		load(offsetof(seccomp_data, args) + 8);
		skip_unless(BPF_JEQ, order, 3);
		load(offsetof(seccomp_data, args) + 16);
		on(flags, what, BPF_JSET);
		load_call();
	}
};

extern "C" int socket(int family, int type, int protocol) noexcept { return syscall(SYS_socket, family, type, protocol); }
extern "C" int socketpair(int family, int type, int protocol, int *ends) noexcept { return syscall(SYS_socketpair, family, type, protocol, ends); }

static bool has_sound_server()
{
	static const char *const sockets[] = {"pulse/native", "pipewire-0"};
	const char *folder = getenv("XDG_RUNTIME_DIR");
	char path[PATH_MAX];
	for (const char *s : sockets)
		if (folder && (size_t)snprintf(path, sizeof path, "%s/%s", folder, s) < sizeof path && !access(path, F_OK)) return true;
	return getenv("PULSE_SERVER") || !access("/run/pulse/native", F_OK);
}

static void refuse_calls()
{
	enum { CLONE3 = 435, OPENAT2 = 437, FIRST_UNKNOWN = 452, OLD_SOCKET = 1, OLD_PAIR = 8, SET_DELEGATION = F_SETLEASE + 16 };
	static const unsigned refused[] = {
		SYS_execve, SYS_execveat, SYS_fork, SYS_vfork, SYS_tkill, SYS_pidfd_send_signal,
		SYS_chmod, SYS_fchmod, SYS_fchmodat, SYS_chown, SYS_fchown, SYS_lchown, SYS_chown32, SYS_fchown32, SYS_lchown32, SYS_fchownat,
		SYS_utime, SYS_utimes, SYS_futimesat, SYS_utimensat, SYS_utimensat_time64,
		SYS_setxattr, SYS_lsetxattr, SYS_fsetxattr, SYS_removexattr, SYS_lremovexattr, SYS_fremovexattr,
		SYS_getxattr, SYS_lgetxattr, SYS_fgetxattr, SYS_listxattr, SYS_llistxattr, SYS_flistxattr,
		SYS_ptrace, SYS_process_vm_readv, SYS_process_vm_writev, SYS_process_madvise, SYS_pidfd_getfd, SYS_kcmp,
		SYS_add_key, SYS_request_key, SYS_keyctl, SYS_mq_open, SYS_mq_unlink,
		SYS_inotify_add_watch, SYS_fanotify_mark, SYS_io_uring_setup, SYS_open_by_handle_at,
		SYS_unshare, SYS_setns, SYS_chroot, SYS_pivot_root, SYS_mount, SYS_umount, SYS_umount2,
		SYS_fsopen, SYS_fsconfig, SYS_fsmount, SYS_fspick, SYS_open_tree, SYS_move_mount, SYS_mount_setattr,
	};
	static const unsigned shared_memory[] = {
		SYS_ipc, SYS_semget, SYS_semctl, SYS_shmget, SYS_shmctl, SYS_shmat, SYS_msgget, SYS_msgsnd, SYS_msgrcv, SYS_msgctl, SYS_semtimedop_time64,
	};
	static const unsigned signals[] = {SYS_kill, SYS_tgkill, SYS_rt_sigqueueinfo, SYS_rt_tgsigqueueinfo};
	static const unsigned orders[] = {TIOCSTI, TIOCLINUX, FIOSETOWN, SIOCSPGRP, FIOASYNC};
	static const unsigned file_calls[] = {SYS_fcntl, SYS_fcntl64};
	static const unsigned file_orders[] = {F_SETOWN, F_SETOWN_EX, F_SETSIG, F_NOTIFY, F_SETLEASE, SET_DELEGATION};
	static const unsigned clocks[] = {SYS_clock_gettime, SYS_clock_gettime64};
	static const uint8_t file_systems[] = {'f', 'v', 'X', 'r', 0x94, 0xF5, 0xBC, 0xCF};
	static const uint8_t families[] = {AF_UNIX, AF_INET, AF_INET6, AF_NETLINK};
	static const unsigned CLOCK_OF_PROGRAM = 1u << 31;
	const unsigned self = getpid();
	Calls c;
	c.load(offsetof(seccomp_data, arch));
	c.skip_unless(BPF_JEQ, AUDIT_ARCH_I386, 2);
	c.load_call();
	c.on(FIRST_UNKNOWN, c.MISSING, BPF_JGE);
	c.on(CLONE3, c.MISSING);
	c.on(OPENAT2, c.MISSING);
	for (unsigned call : refused) c.on(call, c.NO);
	if (has_sound_server())
		for (unsigned call : shared_memory) c.on(call, c.NO);
	c.on_opening_for_nothing(SYS_open, 1);
	c.on_opening_for_nothing(SYS_openat, 2);
	c.on_socket(SYS_socket, families, sizeof families);
	c.on_socket(SYS_socketpair, families, 1);
	c.on_argument(SYS_socketcall, 0, BPF_JEQ, OLD_SOCKET, c.NO);
	c.on_argument(SYS_socketcall, 0, BPF_JEQ, OLD_PAIR, c.NO);
	c.on_argument(SYS_clone, 0, BPF_JSET, CLONE_THREAD, c.YES);
	c.on(SYS_clone, c.NO);
	for (unsigned call : signals) {
		c.on_argument(call, 0, BPF_JEQ, self, c.YES);
		c.on(call, c.NO);
	}
	c.on_argument(SYS_prlimit64, 0, BPF_JEQ, 0, c.YES);
	c.on_argument(SYS_prlimit64, 0, BPF_JEQ, self, c.YES);
	c.on(SYS_prlimit64, c.NO);
	for (unsigned call : clocks) c.on_argument(call, 0, BPF_JSET, CLOCK_OF_PROGRAM, c.NO);
	for (unsigned order : orders) c.on_argument(SYS_ioctl, 1, BPF_JEQ, order, c.NO);
	c.on_argument(SYS_ioctl, 1, BPF_JEQ, ASK_MEMORY_MAP, c.YES);
	c.on_kind_of_order(file_systems, sizeof file_systems, c.NO);
	for (unsigned call : file_calls) {
		for (unsigned order : file_orders) c.on_argument(call, 1, BPF_JEQ, order, c.NO);
		c.on_flags(call, F_SETFL, O_ASYNC, c.NO);
	}
	c.answer(c.YES);
	sock_fprog program = {c.n, c.code};
	const long outside = syscall(SYS_seccomp, SECCOMP_SET_MODE_FILTER, SECCOMP_FILTER_FLAG_TSYNC, &program);
	if (outside > 0)
		die("a library that was loaded before the game, for example by LD_PRELOAD, has started a thread with a filter for calls of its own, so that thread would stay outside the fence. Start the game without it");
	if (outside) fprintf(stderr, "foehn: no filter for calls to Linux around the game, this kernel refuses it: %s\n", strerror(errno));
}

static void allow(const char *path, uint64_t rights, int how = 0)
{
	struct stat st;
	int fd = open(path, O_PATH | O_CLOEXEC | how);
	if (fd < 0) return;
	const bool folder = !fstat(fd, &st) && S_ISDIR(st.st_mode);
	if (folder && !(rights & READ_FOLDER)) rights = 0;
	rights &= folder ? guarded : guarded & FOR_FILES;
	struct __attribute__((packed)) {
		uint64_t rights;
		int fd;
	} rule = {rights, fd};
	if (rights && syscall(ADD_RULE, ruleset, 1, &rule, 0)) note("fence", "no rule for %s", path);
	close(fd);
}

static void allow_reading_around_closed(const char *folder)
{
	size_t n = strlen(folder);
	bool split = false;
	if (n < 2) return;
	for (const char *c : closed) {
		size_t m = strlen(c);
		if (!strncmp(folder, c, m) && (!folder[m] || folder[m] == '/')) return;
		split |= !strncmp(c, folder, n) && c[n] == '/';
	}
	if (!split) return allow(folder, READ, O_NOFOLLOW);
	DIR *d = opendir(folder);
	while (struct dirent *e = d ? readdir(d) : nullptr) {
		char path[PATH_MAX];
		if (e->d_type == DT_LNK || !strcmp(e->d_name, ".") || !strcmp(e->d_name, "..") || (!strcmp(folder, "/proc") && isdigit(*e->d_name))) continue;
		if ((size_t)snprintf(path, sizeof path, "%s/%s", folder, e->d_name) < sizeof path) allow_reading_around_closed(path);
	}
	if (d) closedir(d);
}

static void allow_own_process()
{
	if (open("/proc/self", O_PATH | O_CLOEXEC) >= 0) allow("/proc/self", READ);
}

static void allow_in(const char *folder, const char *name, uint64_t rights)
{
	char path[PATH_MAX];
	if (folder && *folder == '/' && (size_t)snprintf(path, sizeof path, "%s/%s", folder, name) < sizeof path) allow(path, rights);
}

static void allow_reading_system()
{
	static const char *const folders[] = {
		"/usr", "/etc", "/bin", "/sbin", "/lib", "/lib32", "/lib64", "/libx32", "/opt", "/nix", "/gnu", "/app", "/snap", "/proc", "/sys",
		"/run/udev", "/run/dbus", "/run/systemd", "/run/opengl-driver", "/run/opengl-driver-32", "/run/current-system",
		"/run/host/usr", "/run/host/etc", "/run/host/lib", "/run/host/lib32", "/run/host/lib64",
		"/var/lib/dbus", "/var/lib/snapd/lib", "/var/cache/fontconfig", "/var/cache/libx11",
	};
	const char *named = getenv("LD_LIBRARY_PATH");
	char real[PATH_MAX], *list = strdup(named ? named : ""), *rest = list;
	for (const char *folder : folders)
		if (realpath(folder, real)) allow_reading_around_closed(real);
	while (const char *folder = strsep(&rest, ":"))
		if (*folder == '/' && realpath(folder, real)) allow_reading_around_closed(real);
	free(list);
}

static void allow_devices()
{
	static const char *const needed[] = {"dri", "dsp", "dxg", "full", "input", "null", "nvidia", "random", "snd", "urandom", "zero"};
	DIR *d = opendir("/dev");
	while (struct dirent *e = d ? readdir(d) : nullptr)
		for (const char *name : needed)
			if (!strncmp(e->d_name, name, strlen(name))) allow_in("/dev", e->d_name, READ | FOR_FILES);
	if (d) closedir(d);
}

static bool has_other_threads()
{
	int threads = 0;
	DIR *d = opendir("/proc/self/task");
	while (struct dirent *e = d ? readdir(d) : nullptr) threads += *e->d_name != '.';
	if (d) closedir(d);
	return threads > 1;
}

static void use_own_cache()
{
	static const char *const names[] = {"MESA_SHADER_CACHE_DIR", "MESA_GLSL_CACHE_DIR", "__GL_SHADER_DISK_CACHE_PATH", "TMPDIR"};
	const char *named = getenv("XDG_CACHE_HOME");
	const bool given = named && *named == '/';
	char path[PATH_MAX];
	size_t n = snprintf(path, sizeof path, "%s%s", given ? named : home, given ? "" : "/.cache");
	if (n + sizeof "/foehn" > sizeof path) return;
	mkdir(path, 0700);
	strcpy(path + n, "/foehn");
	mkdir(path, 0700);
	allow(path, CHANGE);
	for (const char *name : names) setenv(name, path, 1);
}

void raise_fence()
{
	static const char *const settings[] = {".Xauthority", ".XCompose", ".alsoftrc", ".asoundrc", ".drirc", ".icons", ".config/alsoft.conf", ".config/pulse", ".config/pipewire", ".local/share/icons"};
	static const char *const named[] = {"XAUTHORITY", "ALSOFT_CONF"};
	const char *wish = getenv("FOEHN_FENCE"), *user = getenv("HOME");
	if (wish && !strcmp(wish, "off")) return;
	prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
	refuse_calls();
	int version = syscall(CREATE_RULESET, nullptr, 0, 1);
	if (version >= KNOWS_ORDERS) guarded |= ORDERS;
	const uint64_t rules[] = {guarded, 0, version >= KNOWS_SIGNALS ? SIGNALS : 0ull};
	ruleset = version >= KNOWS_TRUNCATE ? syscall(CREATE_RULESET, rules, sizeof rules, 0) : -1;
	if (ruleset < 0) {
		fputs("foehn: no fence around your files, that needs Linux 6.2 or newer with Landlock\n", stderr);
		return;
	}
	if (user && *user) snprintf(home, PATH_MAX, "%s", user);
	for (char *c : closed) {
		char real[PATH_MAX];
		if (realpath(c, real) && real[1]) strcpy(c, real);
	}
	allow_reading_system();
	allow_own_process();
	allow_devices();
	allow(".", CHANGE);
	for (const char *s : settings) allow_in(home, s, READ);
	use_own_cache();
	allow_in(getenv("XDG_RUNTIME_DIR"), "pulse", READ);
	for (const char *s : named)
		if (const char *path = getenv(s)) allow(path, READ_FILE);
	if (version < KNOWS_THREADS && has_other_threads())
		die("a library that was loaded before the game, for example by LD_PRELOAD, has started a thread that would stay outside the fence. Start the game without it. Only Linux 7.0 or newer can fence it too");
	if (syscall(RESTRICT_SELF, ruleset, version >= KNOWS_THREADS ? ALL_THREADS : 0)) fputs("foehn: the fence around the game could not be raised\n", stderr);
	close(ruleset);
}
