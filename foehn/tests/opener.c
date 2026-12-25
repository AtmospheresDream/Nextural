#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

extern char **environ;

int main(int argc, char **argv)
{
	char files[256] = "files", line[256];
	const char *told = getenv("OPENER_TOLD");
	int null = 0;
	for (int fd = 0; fd < 1024; fd++) {
		char path[64], to[64] = "";
		if (fcntl(fd, F_GETFD) < 0) continue;
		snprintf(files + strlen(files), sizeof files - strlen(files), " %d", fd);
		snprintf(path, sizeof path, "/proc/self/fd/%d", fd);
		if (readlink(path, to, sizeof to - 1) > 0) null += !strcmp(to, "/dev/null");
	}
	FILE *out = fopen(told ? told : "/dev/null", "a"), *status = fopen("/proc/self/status", "r");
	if (!out || !status) return 1;
	fprintf(out, "%s\nnull %d\nwords %d\n", files, null, argc - 1);
	if (getsid(0) != getsid(getppid())) fprintf(out, "own session\n");
	while (fgets(line, sizeof line, status))
		if (!strncmp(line, "NoNewPrivs:", 11) || !strncmp(line, "Seccomp:", 8)) fputs(line, out);
	for (char **e = environ; *e; e++) fprintf(out, "%.*s=\n", (int)strcspn(*e, "="), *e);
	fprintf(out, "pid %d\naddress %s\n", getpid(), argc > 1 ? argv[1] : "");
	fclose(out);
	sleep(3);
	return 0;
}
