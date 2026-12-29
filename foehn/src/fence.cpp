#include "calls.h"
#include "foehn.h"
#include <ctype.h>
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <linux/netlink.h>
#include <sched.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>

enum { CREATE_RULESET = 444, ADD_RULE = 445, RESTRICT_SELF = 446, KNOWS_TRUNCATE = 3, KNOWS_PORTS = 4, KNOWS_ORDERS = 5, KNOWS_SIGNALS = 6, KNOWS_THREADS = 8, ALL_THREADS = 1 << 3 };
enum : uint64_t {
	EXECUTE = 1 << 0,
	WRITE_FILE = 1 << 1, READ_FILE = 1 << 2, READ_FOLDER = 1 << 3, REMOVE_FOLDER = 1 << 4, REMOVE_FILE = 1 << 5, MAKE_FOLDER = 1 << 7,
	MAKE_FILE = 1 << 8, MOVE = 1 << 13, TRUNCATE = 1 << 14, EVERYTHING = (1 << 15) - 1, ORDERS = 1 << 15,
	READ = READ_FILE | READ_FOLDER, FOR_FILES = EXECUTE | READ_FILE | WRITE_FILE | TRUNCATE | ORDERS,
	CHANGE = READ | WRITE_FILE | TRUNCATE | MAKE_FILE | REMOVE_FILE | MAKE_FOLDER | REMOVE_FOLDER | MOVE,
};
enum : uint64_t { LISTEN = 1 << 0, CONNECT = 1 << 1, HIDDEN_SOCKETS = 1 << 0, SIGNALS = 1 << 1 };

static int ruleset;
static uint64_t guarded = EVERYTHING;
static char closed[][PATH_MAX] = {
	"/home", "/home", "/root", "/mnt", "/media", "/srv", "/run/user", "/run/media", "/sysroot",
	"/proc/interrupts", "/proc/softirqs", "/proc/stat", "/proc/schedstat", "/proc/sched_debug", "/proc/timer_list",
	"/proc/loadavg", "/proc/pressure", "/proc/vmstat", "/proc/diskstats", "/proc/uptime", "/proc/locks",
	"/sys/kernel/irq", "/sys/kernel/debug", "/sys/fs/cgroup",
};
static char *const home = closed[0];

long Calls::raise(unsigned otherwise)
{
	answer(otherwise);
	sock_fprog program = {n, code};
	return syscall(SYS_seccomp, SECCOMP_SET_MODE_FILTER, SECCOMP_FILTER_FLAG_TSYNC, &program);
}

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

static const unsigned shared_memory[] = {
	SYS_ipc, SYS_semget, SYS_semctl, SYS_shmget, SYS_shmctl, SYS_shmat, SYS_msgget, SYS_msgsnd, SYS_msgrcv, SYS_msgctl, SYS_semtimedop_time64,
};

static void refuse_what_nobody_needs(Calls &c)
{
	enum { CLONE3 = 435, OPENAT2 = 437 };
	static const unsigned refused[] = {
		SYS_execveat, SYS_fork, SYS_vfork, SYS_tkill, SYS_pidfd_send_signal,
		SYS_chmod, SYS_fchmod, SYS_fchmodat, SYS_chown, SYS_fchown, SYS_lchown, SYS_chown32, SYS_fchown32, SYS_lchown32, SYS_fchownat,
		SYS_utime, SYS_utimes, SYS_futimesat, SYS_utimensat, SYS_utimensat_time64,
		SYS_setxattr, SYS_lsetxattr, SYS_fsetxattr, SYS_removexattr, SYS_lremovexattr, SYS_fremovexattr,
		SYS_getxattr, SYS_lgetxattr, SYS_fgetxattr, SYS_listxattr, SYS_llistxattr, SYS_flistxattr,
		SYS_ptrace, SYS_process_vm_readv, SYS_process_vm_writev, SYS_process_madvise, SYS_pidfd_getfd, SYS_kcmp, SYS_perf_event_open,
		SYS_add_key, SYS_request_key, SYS_keyctl, SYS_mq_open, SYS_mq_unlink,
		SYS_inotify_add_watch, SYS_fanotify_mark, SYS_io_uring_setup, SYS_open_by_handle_at,
		SYS_unshare, SYS_setns, SYS_chroot, SYS_pivot_root, SYS_mount, SYS_umount, SYS_umount2,
		SYS_fsopen, SYS_fsconfig, SYS_fsmount, SYS_fspick, SYS_open_tree, SYS_move_mount, SYS_mount_setattr,
	};
	static const unsigned clocks[] = {SYS_clock_gettime, SYS_clock_gettime64, SYS_clock_nanosleep, SYS_clock_nanosleep_time64, SYS_timer_create};
	static const unsigned CLOCK_OF_PROGRAM = 1u << 31;
	c.on(Calls::FIRST_UNKNOWN, c.MISSING, BPF_JGE);
	c.on(CLONE3, c.MISSING);
	c.on(OPENAT2, c.MISSING);
	for (unsigned call : refused) c.on(call, c.NO);
	if (has_sound_server())
		for (unsigned call : shared_memory) c.on(call, c.NO);
	c.on_opening_for_nothing(SYS_open, 1);
	c.on_opening_for_nothing(SYS_openat, 2);
	for (unsigned call : clocks) c.on_argument(call, 0, BPF_JSET, CLOCK_OF_PROGRAM, c.NO);
	c.on_argument(SYS_prlimit64, 0, BPF_JEQ, 0, c.YES);
	c.on_argument(SYS_prlimit64, 0, BPF_JEQ, getpid(), c.YES);
	c.on(SYS_prlimit64, c.NO);
	c.refuse_orders(SYS_ioctl);
	c.refuse_signals_of_files(SYS_fcntl);
	c.refuse_signals_of_files(SYS_fcntl64);
}

static void refuse_calls()
{
	enum { OLD_SOCKET = 1, OLD_LISTEN = 4, OLD_PAIR = 8 };
	static const unsigned signals[] = {SYS_kill, SYS_tgkill, SYS_rt_sigqueueinfo, SYS_rt_tgsigqueueinfo};
	static const uint8_t families[] = {AF_UNIX, AF_INET, AF_INET6};
	Calls c(AUDIT_ARCH_I386, Calls::MISSING);
	c.on_argument(SYS_ioctl, 1, BPF_JEQ, ASK_MEMORY_MAP, c.YES);
	refuse_what_nobody_needs(c);
	c.on(SYS_execve, c.NO);
	c.on_arguments(SYS_socket, 0, AF_NETLINK, 2, BPF_JEQ, NETLINK_ROUTE, c.YES);
	c.on_arguments(SYS_socket, 0, AF_NETLINK, 2, BPF_JEQ, NETLINK_KOBJECT_UEVENT, c.YES);
	c.on_socket(SYS_socket, families, sizeof families);
	c.on_socket(SYS_socketpair, families, 1);
	c.on_argument(SYS_socketcall, 0, BPF_JEQ, OLD_SOCKET, c.NO);
	c.on_argument(SYS_socketcall, 0, BPF_JEQ, OLD_LISTEN, c.NO);
	c.on_argument(SYS_socketcall, 0, BPF_JEQ, OLD_PAIR, c.NO);
	c.on(SYS_listen, c.NO);
	c.on_argument(SYS_clone, 0, BPF_JSET, CLONE_THREAD, c.YES);
	c.on(SYS_clone, c.NO);
	for (unsigned call : signals) {
		c.on_argument(call, 0, BPF_JEQ, getpid(), c.YES);
		c.on(call, c.NO);
	}
	const long outside = c.raise();
	if (outside > 0)
		die("a library that was loaded before the game, for example by LD_PRELOAD, has started a thread with a filter for calls of its own, so that thread would stay outside the fence. Start the game without it");
	if (outside) fprintf(stderr, "foehn: no filter for calls to Linux around the game, this kernel refuses it: %s\n", strerror(errno));
}

static bool add_rule(int kind, const void *rule) { return !syscall(ADD_RULE, ruleset, kind, rule, 0); }

static void allow_fd(int fd, const char *path, uint64_t rights)
{
	struct stat st;
	const bool folder = !fstat(fd, &st) && S_ISDIR(st.st_mode);
	if (folder && !(rights & READ_FOLDER)) rights = 0;
	rights &= folder ? guarded : guarded & FOR_FILES;
	struct __attribute__((packed)) {
		uint64_t rights;
		int fd;
	} rule = {rights, fd};
	if (rights && !add_rule(1, &rule)) note("fence", "no rule for %s", path);
}

static void allow(const char *path, uint64_t rights, int how = 0)
{
	int fd = open(path, O_PATH | O_CLOEXEC | how);
	if (fd < 0) return;
	allow_fd(fd, path, rights);
	close(fd);
}

static void allow_around_closed(const char *folder, uint64_t rights)
{
	size_t n = strlen(folder);
	bool split = false;
	if (n == 1) return;
	if (!strncmp(folder, "/proc/", 6) && (isdigit(folder[6]) || !strcmp(folder + 6, "self"))) return;
	for (const char *c : closed) {
		size_t m = strlen(c);
		if (!strncmp(folder, c, m) && (!folder[m] || folder[m] == '/')) return;
		split |= !strncmp(c, folder, n) && c[n] == '/';
	}
	if (!split) return allow(folder, rights, O_NOFOLLOW);
	const bool proc = !strcmp(folder, "/proc");
	DIR *d = opendir(n ? folder : "/");
	while (struct dirent *e = d ? readdir(d) : nullptr) {
		char path[PATH_MAX];
		if (e->d_type == DT_LNK || !strcmp(e->d_name, ".") || !strcmp(e->d_name, "..") || (proc && isdigit(*e->d_name))) continue;
		if ((size_t)snprintf(path, sizeof path, "%s/%s", folder, e->d_name) < sizeof path) allow_around_closed(path, rights);
	}
	if (d) closedir(d);
}

static void keep_process_entry(DIR *d, const char *name, uint64_t rights)
{
	int fd = openat(dirfd(d), name, O_PATH | O_CLOEXEC | O_NOFOLLOW);
	if (fd >= 0) allow_fd(fd, name, rights);
}

static void allow_own_process()
{
	DIR *d = opendir("/proc/self");
	if (!d) return;
	while (struct dirent *e = readdir(d)) {
		if (e->d_type == DT_LNK || *e->d_name == '.' || !strcmp(e->d_name, "net")) continue;
		keep_process_entry(d, e->d_name, !strcmp(e->d_name, "task") ? READ_FOLDER : READ);
	}
	char children[40];
	snprintf(children, sizeof children, "task/%d/children", getpid());
	keep_process_entry(d, children, READ_FILE);
	closedir(d);
}

static void allow_in(const char *folder, const char *name, uint64_t rights)
{
	char path[PATH_MAX];
	if (folder && *folder == '/' && (size_t)snprintf(path, sizeof path, "%s/%s", folder, name) < sizeof path) allow(path, rights);
}

static int landlock() { return syscall(CREATE_RULESET, nullptr, 0, 1); }

static bool start_rules(uint64_t ports, uint64_t others)
{
	const int version = landlock();
	if (version >= KNOWS_ORDERS) guarded |= ORDERS;
	const uint64_t rules[] = {guarded, version >= KNOWS_PORTS ? ports : 0, version >= KNOWS_SIGNALS ? others : 0};
	ruleset = version >= KNOWS_TRUNCATE ? syscall(CREATE_RULESET, rules, sizeof rules, 0) : -1;
	return ruleset >= 0;
}

static bool keep_rules(unsigned how = 0)
{
	bool kept = !syscall(RESTRICT_SELF, ruleset, how);
	close(ruleset);
	return kept;
}

static void find_closed()
{
	const char *user = getenv("HOME");
	if (user && *user) snprintf(home, PATH_MAX, "%s", user);
	for (char *c : closed) {
		char real[PATH_MAX];
		if (realpath(c, real) && real[1]) strcpy(c, real);
	}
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
		if (realpath(folder, real)) allow_around_closed(real, READ);
	while (const char *folder = strsep(&rest, ":"))
		if (*folder == '/' && realpath(folder, real)) allow_around_closed(real, READ);
	free(list);
}

static void allow_devices()
{
	static const char *const needed[] = {"dri", "dsp", "dxg", "full", "input", "null", "nvidia", "random", "snd", "urandom", "zero"};
	DIR *d = opendir("/dev");
	while (struct dirent *e = d ? readdir(d) : nullptr)
		for (const char *name : needed)
			if (!strncmp(e->d_name, name, strlen(name))) allow_in("/dev", e->d_name, READ | WRITE_FILE | TRUNCATE | ORDERS);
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
	const char *wish = getenv("FOEHN_FENCE");
	if (wish && !strcmp(wish, "off")) return;
	prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
	refuse_calls();
	if (!start_rules(0, SIGNALS)) {
		fputs("foehn: no fence around your files, that needs Linux 6.2 or newer with Landlock\n", stderr);
		return;
	}
	find_closed();
	allow_reading_system();
	allow_own_process();
	allow_devices();
	allow(".", CHANGE);
	for (const char *s : settings) allow_in(home, s, READ);
	use_own_cache();
	allow_in(getenv("XDG_RUNTIME_DIR"), "pulse", READ);
	for (const char *s : named)
		if (const char *path = getenv(s)) allow(path, READ_FILE);
	const bool all = landlock() >= KNOWS_THREADS;
	if (!all && has_other_threads())
		die("a library that was loaded before the game, for example by LD_PRELOAD, has started a thread that would stay outside the fence. Start the game without it. Only Linux 7.0 or newer can fence it too");
	if (!keep_rules(all ? ALL_THREADS : 0)) fputs("foehn: the fence around the game could not be raised\n", stderr);
}

bool fence_helper(unsigned port, const char *curl)
{
	enum { PORT_RULE = 2, NAMES = 53 };
	prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
	prctl(PR_SET_DUMPABLE, 0, 0, 0, 0);
	Calls c(AUDIT_ARCH_I386, Calls::YES);
	refuse_what_nobody_needs(c);
	if (c.raise() || !refuse_calls_of_curl()) return false;
	if (!start_rules(LISTEN | CONNECT, HIDDEN_SOCKETS | SIGNALS)) return true;
	find_closed();
	allow_around_closed("", READ | EXECUTE);
	allow(curl, READ | EXECUTE);
	const uint64_t ports[][2] = {{CONNECT, port}, {CONNECT, NAMES}};
	for (auto &rule : ports) add_rule(PORT_RULE, rule);
	return keep_rules();
}

bool fence_steam_helper()
{
	prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
	prctl(PR_SET_DUMPABLE, 0, 0, 0, 0);
	Calls c(AUDIT_ARCH_I386, Calls::MISSING);
	c.on(SYS_execve, c.NO);
	c.on(SYS_fchmod, c.YES);
	for (unsigned call : shared_memory) c.on(call, c.YES);
	refuse_what_nobody_needs(c);
	return !c.raise();
}

static void allow_inside(const char *folder, const char *const *but, uint64_t rights)
{
	DIR *d = opendir(folder);
	while (struct dirent *e = d ? readdir(d) : nullptr) {
		bool kept = *e->d_name == '.';
		for (const char *const *name = but; *name; name++) kept |= !strcmp(e->d_name, *name);
		if (kept) continue;
		const int fd = openat(dirfd(d), e->d_name, O_PATH | O_CLOEXEC | O_NOFOLLOW);
		if (fd < 0) continue;
		allow_fd(fd, e->d_name, rights);
		close(fd);
	}
	if (d) closedir(d);
}

bool fence_steam(const char *library)
{
	static const char *const secrets[] = {"config", "userdata", "steamapps", "debian-installation", nullptr};
	static const char *const devices[] = {"null", "zero", "random", "urandom"};
	static const unsigned signals[] = {SYS_kill, SYS_tgkill, SYS_rt_sigqueueinfo, SYS_rt_tgsigqueueinfo};
	prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
	prctl(PR_SET_DUMPABLE, 1, 0, 0, 0);
	Calls c(AUDIT_ARCH_I386, Calls::MISSING);
	c.on_argument(SYS_clone, 0, BPF_JSET, CLONE_THREAD, c.YES);
	c.on(SYS_clone, c.NO);
	c.on_argument(SYS_kill, 1, BPF_JEQ, 0, c.YES);
	for (unsigned call : signals) {
		c.on_argument(call, 0, BPF_JEQ, getpid(), c.YES);
		c.on(call, c.NO);
	}
	if (c.raise()) return false;
	if (!start_rules(0, 0)) return true;
	char folder[PATH_MAX];
	find_closed();
	allow_around_closed("", READ);
	allow("/proc", READ);
	allow("/tmp", CHANGE);
	allow("/dev/shm", CHANGE);
	for (const char *device : devices) allow_in("/dev", device, READ | WRITE_FILE);
	if ((size_t)snprintf(folder, sizeof folder, "%s/.steam", home) >= sizeof folder) return false;
	allow_inside(folder, secrets, READ);
	allow_in(folder, "steam.pipe", READ | WRITE_FILE);
	snprintf(folder, sizeof folder, "%s", library);
	for (int up = 0; up < 2; up++)
		if (char *end = strrchr(folder, '/')) *end = 0;
	allow_inside(folder, secrets, READ);
	return keep_rules();
}

bool fence_curl(const char *curl, const char *loader)
{
	static const char *const folders[] = {
		"/usr", "/bin", "/lib", "/lib64", "/etc", "/etc/resolv.conf", "/var/lib/ca-certificates",
		"/run/systemd/resolve", "/run/resolvconf", "/run/NetworkManager", "/run/connman",
		"/dev/null", "/dev/random", "/dev/urandom", "/proc/sys/crypto",
	};
	static const unsigned last_calls[] = {SYS_execve, SYS_write, SYS_exit_group};
	if (start_rules(0, 0)) {
		for (const char *s : folders) allow(s, READ);
		allow(curl, READ | EXECUTE);
		allow(loader, READ | EXECUTE);
		if (!keep_rules()) return false;
	}
	Calls c(AUDIT_ARCH_I386, Calls::YES);
	for (unsigned call : last_calls) c.on(call, c.YES);
	return !c.raise(c.NO);
}
