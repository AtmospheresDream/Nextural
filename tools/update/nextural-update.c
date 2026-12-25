#include "../../src/get/nx_get.h"
#include "../../src/get/nx_get_keys.h"

#include <errno.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

#ifdef NX_GET_TEST_MARK
static const char mark[] __attribute__((used)) = NX_GET_TEST_MARK;
#endif

static const char *const reasons[] = {
    [NX_GET_DAMAGED] = "the list is damaged",
    [NX_GET_NOT_SIGNED] = "the list is not signed with the key of Nextural",
    [NX_GET_OLD_LIST] = "the list is older than the last one",
    [NX_GET_EARLY] = "the list was made later than today, or the clock is wrong",
    [NX_GET_STALE] = "the list has expired",
    [NX_GET_SIZE] = "foehn.zip has another size than the list says",
    [NX_GET_HASH] = "foehn.zip has another checksum than the list says",
    [NX_GET_ARCHIVE] = "foehn.zip does not hold what it should",
    [NX_GET_LINKED] = "there is a link where a file or folder should be",
    [NX_GET_DISK_FULL] = "the disk is full",
    [NX_GET_DISK] = "a file could not be read or written",
    [NX_GET_MEMORY] = "there is not enough memory",
};

static int plain_version(nx_get_version *out)
{
    static const char text[] = NX_VERSION;
    unsigned major, minor, patch;
    char more;

    if (strspn(text, "0123456789.") != sizeof text - 1 ||
        sscanf(text, "%5u.%5u.%5u%c", &major, &minor, &patch, &more) != 3 ||
        major > UINT16_MAX || minor > UINT16_MAX || patch > UINT16_MAX)
        return 0;
    *out = (nx_get_version){(uint16_t)major, (uint16_t)minor, (uint16_t)patch};
    return 1;
}

static int lies_in(const char *path, const char *folder)
{
    char real[PATH_MAX];
    size_t n;

    if (!realpath(folder, real)) return 0;
    n = strlen(real);
    return !strncmp(path, real, n) && (!path[n] || path[n] == '/' || n == 1);
}

static int make_folders(char *path)
{
    for (char *c = path + 1; *c; c++) {
        if (*c != '/') continue;
        *c = 0;
        if (mkdir(path, 0755) && errno != EEXIST) return 0;
        *c = '/';
    }
    return !mkdir(path, 0700) || errno == EEXIST;
}

static const char *find_versions(char out[PATH_MAX])
{
    const char *data = getenv("XDG_DATA_HOME"), *home = getenv("HOME");
    const int given = data && *data == '/';
    char path[PATH_MAX];
    struct stat st;
    const int n = snprintf(path, sizeof path, "%s%s/nextural/versions", given ? data : home ? home : "",
                           given ? "" : "/.local/share");

    if (n < 0 || (size_t)n >= sizeof path || *path != '/') return "there is no home folder";
    if (!make_folders(path) || lstat(path, &st)) return strerror(errno);
    if (!S_ISDIR(st.st_mode) || st.st_uid != geteuid() || st.st_mode & 077)
        return "it is not a folder that only you can open";
    return realpath(path, out) ? NULL : strerror(errno);
}

static int choose(char out[PATH_MAX], const char *game, const char *versions, const char *given)
{
    static const uint8_t keys[][32] = NX_GET_KEYS;
    nx_get_version version;
    nx_get_error error;

    if (!NX_GET_KEY_COUNT || !plain_version(&version)) return 0;
    if (lies_in(versions, game) || lies_in(versions, "/tmp")) {
        fprintf(stderr, "nextural-update: %s lies where the game may write, so Foehn is not updated\n", versions);
        return 0;
    }
    error = nx_update_outside(out, PATH_MAX, game, versions, given, version, keys, NX_GET_KEY_COUNT,
                              time(NULL), NX_GET_SERIAL_MIN);
    if (error != NX_GET_OK)
        fprintf(stderr, "nextural-update: the Foehn in nextural/for-foehn is not used: %s\n",
                (size_t)error < sizeof reasons / sizeof *reasons && reasons[error] ? reasons[error] : "it cannot be used");
    return memchr(out, 0, PATH_MAX) && *out == '/' && (!strcmp(out, given) || !chmod(out, 0755));
}

int main(int argc, char **argv)
{
    char versions[PATH_MAX], out[PATH_MAX] = "";
    const char *trouble;

    if (argc != 3) {
        fputs("usage: nextural-update GAME_FOLDER FOEHN | nextural-update --ended FOEHN\n", stderr);
        return 2;
    }
    if ((trouble = find_versions(versions)))
        fprintf(stderr, "nextural-update: cannot use the folder nextural/versions: %s\n", trouble);
    if (!strcmp(argv[1], "--ended")) return trouble || nx_update_ended(versions, argv[2]) != NX_GET_OK;
    puts(!trouble && choose(out, argv[1], versions, argv[2]) ? out : argv[2]);
    return fflush(stdout) != 0;
}
