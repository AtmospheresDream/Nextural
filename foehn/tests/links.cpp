#include "../src/foehn.h"
#include <dirent.h>
#include <fcntl.h>
#include <limits.h>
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
static DIR *list_below(const char *path) { return opendir(below_root(path)); }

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

int main(int argc, char **argv)
{
	root = argv[1];
	if (argc < 4 || chdir(below_root("/game")) || setenv("HOME", argv[2], 1)) return 2;
	raise_fence();
	for (int i = 3; i < argc; i++) {
		int fd = open(below_root(argv[i]), O_RDONLY);
		printf("%s%s", fd < 0 ? "-" : "+", i < argc - 1 ? "" : "\n");
	}
}
