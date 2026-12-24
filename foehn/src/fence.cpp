#include "foehn.h"
#include <dirent.h>
#include <fcntl.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>

enum { CREATE_RULESET = 444, ADD_RULE = 445, RESTRICT_SELF = 446, KNOWS_TRUNCATE = 3, KNOWS_SIGNALS = 6 };
enum : uint64_t {
	WRITE_FILE = 1 << 1, READ_FILE = 1 << 2, READ_FOLDER = 1 << 3, REMOVE_FOLDER = 1 << 4, REMOVE_FILE = 1 << 5, MAKE_FOLDER = 1 << 7,
	MAKE_FILE = 1 << 8, MOVE = 1 << 13, TRUNCATE = 1 << 14, EVERYTHING = (1 << 15) - 1,
	READ = READ_FILE | READ_FOLDER, FOR_FILES = READ_FILE | WRITE_FILE | TRUNCATE,
	CHANGE = READ | WRITE_FILE | TRUNCATE | MAKE_FILE | REMOVE_FILE | MAKE_FOLDER | REMOVE_FOLDER | MOVE,
};
static const uint64_t SIGNALS = 1 << 1;

static int ruleset;
static char home[PATH_MAX];
static const char *const closed[] = {home, "/home", "/root", "/mnt", "/media", "/srv", "/run/user", "/run/media"};

static void allow(const char *path, uint64_t rights)
{
	struct stat st;
	int fd = open(path, O_PATH | O_CLOEXEC);
	if (fd < 0) return;
	if (fstat(fd, &st) || !S_ISDIR(st.st_mode)) rights &= FOR_FILES;
	struct __attribute__((packed)) {
		uint64_t rights;
		int fd;
	} rule = {rights, fd};
	if (syscall(ADD_RULE, ruleset, 1, &rule, 0)) note("fence", "no rule for %s", path);
	close(fd);
}

static void allow_reading_around_closed(const char *folder)
{
	size_t n = strlen(folder);
	bool split = !n;
	for (const char *c : closed) {
		if (!strcmp(c, folder) && n) return;
		split |= !strncmp(c, folder, n) && c[n] == '/';
	}
	if (!split) return allow(folder, READ);
	DIR *d = opendir(n ? folder : "/");
	while (struct dirent *e = d ? readdir(d) : nullptr) {
		char path[PATH_MAX];
		if (e->d_type == DT_LNK || !strcmp(e->d_name, ".") || !strcmp(e->d_name, "..")) continue;
		if ((size_t)snprintf(path, sizeof path, "%s/%s", folder, e->d_name) < sizeof path) allow_reading_around_closed(path);
	}
	if (d) closedir(d);
}

static void allow_in(const char *folder, const char *name, uint64_t rights)
{
	char path[PATH_MAX];
	if (folder && *folder == '/' && (size_t)snprintf(path, sizeof path, "%s/%s", folder, name) < sizeof path) allow(path, rights);
}

void raise_fence()
{
	static const char *const settings[] = {".Xauthority", ".XCompose", ".alsoftrc", ".asoundrc", ".drirc", ".icons", ".config/alsoft.conf", ".config/pulse", ".config/pipewire", ".local/share/icons"};
	static const char *const named[] = {"XAUTHORITY", "ALSOFT_CONF"};
	static const char *const caches[] = {".nv", ".cache/nvidia", ".cache/mesa_shader_cache", ".cache/mesa_shader_cache_db"};
	const char *wish = getenv("FOEHN_FENCE"), *user = getenv("HOME");
	if (wish && !strcmp(wish, "off")) return;
	prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
	int version = syscall(CREATE_RULESET, nullptr, 0, 1);
	const uint64_t rules[] = {EVERYTHING, 0, version >= KNOWS_SIGNALS ? SIGNALS : 0ull};
	ruleset = version >= KNOWS_TRUNCATE ? syscall(CREATE_RULESET, rules, sizeof rules, 0) : -1;
	if (ruleset < 0) {
		fputs("foehn: no fence around the game, that needs Linux 6.2 or newer with Landlock\n", stderr);
		return;
	}
	if (!user || !realpath(user, home) || !home[1]) strcpy(home, "/home");
	allow_reading_around_closed("");
	allow("/dev", CHANGE);
	allow("/tmp", CHANGE);
	allow(".", CHANGE);
	for (const char *s : settings) allow_in(home, s, READ);
	for (const char *s : caches) allow_in(home, s, CHANGE);
	allow_in(getenv("XDG_RUNTIME_DIR"), "pulse", READ);
	for (const char *s : named)
		if (const char *path = getenv(s)) allow(path, READ);
	if (syscall(RESTRICT_SELF, ruleset, 0)) fputs("foehn: the fence around the game could not be raised\n", stderr);
	close(ruleset);
}
