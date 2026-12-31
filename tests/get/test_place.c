#ifndef _WIN32
#define _GNU_SOURCE
#endif
#include "../../src/get/nx_job.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <windows.h>
#include <process.h>
#define make_folder(path) CreateDirectoryA(path, NULL)
typedef intptr_t child;
#else
#include <sys/stat.h>
#include <sys/time.h>
#include <sys/wait.h>
#include <unistd.h>
#define make_folder(path) mkdir(path, 0755)
typedef pid_t child;
#endif

#define TEXT_OF(x) #x
#define LINE_OF(x) TEXT_OF(x)
#define CHECK(x) do { if (!(x)) { \
    say("test_place.c:" LINE_OF(__LINE__) ": " #x "\n"); leave(1); } } while (0)

#ifdef _WIN32
#define leave(code) ExitProcess(code)
static void say(const char *text)
{
    DWORD put;
    WriteFile(GetStdHandle(STD_OUTPUT_HANDLE), text, (DWORD)strlen(text), &put, NULL);
}
#else
#define leave(code) exit(code)
static void say(const char *text)
{
    fputs(text, stdout);
    fflush(stdout);
}
#endif

static const char *self, *data_dir, *game;
static nx_get_list list;
static uint8_t key[2][32];
static char list_text[8192], old_zip[8192], new_zip[8192];
static size_t list_len, old_len, new_len;
static const nx_get_build now_version = {{1, 1, 0}, 0}, first_version = {{1, 0, 0}, 0};
static const int64_t today = 1700001000;

static const char *path_of(const char *folder, const char *name)
{
    static char path[1024];
    size_t n = strlen(folder), m = strlen(name);

    CHECK(n + m + 2 < sizeof path);
    memcpy(path, folder, n);
    path[n] = '/';
    memcpy(path + n + 1, name, m + 1);
    return path;
}

#ifdef _WIN32
static size_t load(const char *folder, const char *name, void *out, size_t cap)
{
    HANDLE h = CreateFileA(path_of(folder, name), GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, 0, NULL);
    DWORD got = 0;

    if (h == INVALID_HANDLE_VALUE)
        return 0;
    ReadFile(h, out, (DWORD)cap, &got, NULL);
    CloseHandle(h);
    return got;
}

static void save(const char *name, const char *text)
{
    HANDLE h = CreateFileA(path_of(game, name), GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, 0, NULL);
    DWORD put = 0;

    CHECK(h != INVALID_HANDLE_VALUE);
    CHECK(WriteFile(h, text, (DWORD)strlen(text), &put, NULL) && put == strlen(text));
    CloseHandle(h);
}
#else
static size_t load(const char *folder, const char *name, void *out, size_t cap)
{
    FILE *f = fopen(path_of(folder, name), "rb");
    size_t n;

    if (!f)
        return 0;
    n = fread(out, 1, cap, f);
    fclose(f);
    return n;
}

static void save(const char *name, const char *text)
{
    FILE *f = fopen(path_of(game, name), "wb");

    CHECK(f);
    fputs(text, f);
    fclose(f);
}
#endif

#ifdef _WIN32
int __real_nx_vfs_unlinked(const wchar_t *dir, const wchar_t *path);
int __wrap_nx_vfs_unlinked(const wchar_t *dir, const wchar_t *path);
static int like_windows;

int __wrap_nx_vfs_unlinked(const wchar_t *dir, const wchar_t *path)
{
    return like_windows || __real_nx_vfs_unlinked(dir, path);
}
#endif

static int there(const char *name)
{
    char byte;
    return load(game, name, &byte, 1) > 0;
}

static nx_get_error read_as(nx_get_build nextural, int64_t now, uint32_t least)
{
    return nx_get_list_read(&list, game, list_text, list_len, (const uint8_t (*)[32])key, 1,
                            nextural, now, least);
}

static nx_get_local look(void)
{
    nx_get_local local;
    CHECK(nx_get_look(&local, game, &list.mods[0]) == NX_GET_OK);
    return local;
}

static nx_get_error put(int newer, const nx_get_local *seen, unsigned flags, int *waiting)
{
    return nx_get_install(game, &list.mods[0], seen, newer ? new_zip : old_zip,
                          newer ? new_len : old_len, flags, NULL, NULL, waiting);
}

#ifndef NX_PLACE_DLL
static child start(const char *mode)
{
#ifdef _WIN32
    child c = _spawnl(_P_NOWAIT, self, "test", data_dir, game, mode, NULL);
    CHECK(c != -1);
#else
    child c = fork();
    CHECK(c >= 0);
    if (c == 0) {
        execl(self, self, data_dir, game, mode, (char *)NULL);
        _exit(127);
    }
#endif
    return c;
}

static int ended(child c)
{
    int status = -1;
#ifdef _WIN32
    CHECK(_cwait(&status, c, 0) != -1);
    return status;
#else
    CHECK(waitpid(c, &status, 0) == c);
    return WIFEXITED(status) ? WEXITSTATUS(status) : 1000;
#endif
}

#endif

static void lists(void)
{
    char wrong[8192];
    const nx_get_mod *m = &list.mods[0];

    CHECK(read_as(now_version, today, 0) == NX_GET_OK);
    CHECK(list.serial == 5 && list.count == 2 && !list.stale && list.made == 1700000000 &&
          list.until == 1710000000);
    CHECK(!strcmp(m->id, "ember") && !strcmp(m->title, "Ember") && !strcmp(m->author, "Somebody") &&
          !strcmp(m->about, "A mod for a test."));
    CHECK(m->fits && m->releases == 2 && m->version.minor == 1 && m->nextural.version.minor == 1 &&
          m->size == new_len && m->files == 7 && !m->stale);
    CHECK(m->saves_from_count == 1 && m->saves_from[0].major == 1 && m->saves_from[0].minor == 0);
    CHECK(m->needs_count == 3 && !strcmp(m->needs[0].id, "later") &&
          m->needs[0].compare == NX_MOD_AT_LEAST && m->needs[0].version.major == 1 &&
          m->needs[0].version.minor == 2 && !strcmp(m->needs[1].id, "base_lib") &&
          m->needs[1].compare == NX_MOD_EQUAL && m->needs[1].version.major == 2 &&
          !strcmp(m->needs[2].id, "tools") && m->needs[2].compare == NX_MOD_ANY);
    CHECK(!list.mods[1].needs_count);
    CHECK(!memcmp(m->known[0], m->tree, 32) && memcmp(m->known[1], m->tree, 32));
    CHECK(!list.mods[1].fits && list.mods[1].nextural.version.major == 9 && !list.mods[1].author[0]);
    CHECK(there("modsget/state.txt"));

    CHECK(read_as(now_version, today, 6) == NX_GET_OLD_LIST && list.count == 0);
    CHECK(read_as(now_version, 1700000000 - 172801, 0) == NX_GET_EARLY && list.count == 0);
    CHECK(read_as(now_version, 1700000000 - 172800, 0) == NX_GET_OK);
    CHECK(read_as(now_version, 1710000000, 0) == NX_GET_OK && list.stale && list.mods[0].stale);
    CHECK(put(1, &(nx_get_local){0}, 0, NULL) == NX_GET_STALE);
    save("modsget/state.txt", "serial = 6\n");
    CHECK(read_as(now_version, today, 0) == NX_GET_OLD_LIST);
    save("modsget/state.txt", "serial = 5\n");

    memcpy(wrong, list_text, list_len);
    wrong[list_len - 3] ^= 1;
    CHECK(nx_get_list_read(&list, game, wrong, list_len, (const uint8_t (*)[32])key, 1, now_version,
                           today, 0) == NX_GET_NOT_SIGNED);
    CHECK(nx_get_list_read(&list, game, list_text, list_len, (const uint8_t (*)[32])key + 1, 1,
                           now_version, today, 0) == NX_GET_NOT_SIGNED);
    CHECK(nx_get_list_read(&list, game, list_text, list_len, NULL, 0, now_version, today, 0) ==
          NX_GET_NOT_SIGNED);
    CHECK(nx_get_list_read(&list, game, NULL, 0, (const uint8_t (*)[32])key, 1, now_version, today,
                           0) == NX_GET_NOT_SIGNED);
    CHECK(nx_get_list_read(&list, game, list_text, (size_t)-1, (const uint8_t (*)[32])key, 1,
                           now_version, today, 0) == NX_GET_NOT_SIGNED);
    CHECK(nx_get_list_read(NULL, game, list_text, list_len, (const uint8_t (*)[32])key, 1,
                           now_version, today, 0) == NX_GET_MEMORY);
    CHECK(nx_get_list_read(&list, NULL, list_text, list_len, (const uint8_t (*)[32])key, 1,
                           now_version, today, 0) == NX_GET_DISK);
}

static int stop_at(void *ctx, uint32_t done, uint32_t total)
{
    int *left = ctx;
    CHECK(done <= total);
    return --*left == 0;
}

static void places(void)
{
    nx_get_local seen;
    int waiting = 7, left;

    CHECK(read_as(first_version, today, 0) == NX_GET_OK && list.mods[0].version.minor == 0);
    seen = look();
    CHECK(seen.state == NX_GET_ABSENT);
    CHECK(put(1, &seen, 0, &waiting) == NX_GET_HASH && waiting == 0);
    CHECK(nx_get_install(game, &list.mods[0], &seen, old_zip, old_len - 1, 0, NULL, NULL, NULL) ==
          NX_GET_SIZE);
    old_zip[60] ^= 1;
    CHECK(put(0, &seen, 0, NULL) == NX_GET_HASH);
    old_zip[60] ^= 1;
    for (left = 1; left < 16; left++) {
        int n = left;
        CHECK(nx_get_install(game, &list.mods[0], &seen, old_zip, old_len, 0, stop_at, &n, NULL) ==
              NX_GET_STOPPED);
    }
    CHECK(look().state == NX_GET_ABSENT && !there("modsget/new-1/mod.txt"));
    CHECK(put(0, &seen, 0, &waiting) == NX_GET_OK && waiting == 0);
    CHECK(look().state == NX_GET_SAME && there("mods/ember/scripts/main.luau"));
    save("mods/ember/log.txt", "log");
    CHECK(look().state == NX_GET_SAME);

    CHECK(read_as(now_version, today, 0) == NX_GET_OK);
    seen = look();
    CHECK(seen.state == NX_GET_UPDATE && !seen.saves_lost && seen.version.minor == 0);
    save("mods/ember/notes.txt", "mine");
    CHECK(put(1, &seen, NX_GET_REPLACE, &waiting) == NX_GET_CHANGED);
    save("mods/ember/mod.txt", "format = 1\nid = ember\ntitle = Ember\nversion = 1.0.0\nrequires = old_lib = 1.2.3\n");
    nx_mod_dependency needs[16];
    CHECK(nx_get_local_needs(game, &list.mods[0], needs) == 1);
    CHECK(!strcmp(needs[0].id, "old_lib") && needs[0].compare == NX_MOD_EQUAL && needs[0].version.minor == 2);
    seen = look();
    CHECK(seen.state == NX_GET_MINE);
    CHECK(put(1, &seen, 0, &waiting) == NX_GET_CHANGED && there("mods/ember/notes.txt"));
    CHECK(put(1, &seen, NX_GET_REPLACE, &waiting) == NX_GET_OK && waiting == 0);
    CHECK(look().state == NX_GET_SAME && !there("mods/ember/notes.txt"));
    CHECK(there("modsget/kept/ember-1/notes.txt") && there("modsget/kept/ember-1/log.txt"));

    CHECK(read_as(first_version, today, 0) == NX_GET_OK);
    seen = look();
    CHECK(seen.state == NX_GET_NEWER && seen.version.minor == 1);
    CHECK(put(0, &seen, NX_GET_REPLACE | NX_GET_LOADED, &waiting) == NX_GET_OK && waiting == 1);
    CHECK(look().state == NX_GET_WAITING && there("modsget/ready/ember/mod.txt"));
    nx_get_begin(game, 1);
    CHECK(look().state == NX_GET_SAME && !there("modsget/ready/ember.txt"));
    nx_get_end();
    CHECK(read_as(now_version, today, 0) == NX_GET_OK);
    seen = look();
    CHECK(put(1, &seen, NX_GET_LOADED, &waiting) == NX_GET_OK && waiting);
    CHECK(look().state == NX_GET_WAITING);
    CHECK(nx_get_local_needs(game, &list.mods[0], needs) == 0);
    save("modsget/ready/ember/scripts/main.luau", "changed");
    CHECK(nx_get_look(&seen, game, &list.mods[0]) == NX_GET_CHANGED && seen.state == NX_GET_UNREADABLE);
    nx_get_begin(game, 1);
    CHECK(look().state == NX_GET_UPDATE && !there("modsget/ready/ember/mod.txt"));
    nx_get_end();
}

#ifndef NX_PLACE_DLL
static void processes(void)
{
    nx_get_local seen;
    child c[6];
    int i, n, stopped = 0;

    nx_get_begin(game, 1);
    CHECK(read_as(now_version, today, 0) == NX_GET_OK);
    CHECK(look().state == NX_GET_UPDATE);
    CHECK(ended(start("waits")) == 0);
    CHECK(look().state == NX_GET_WAITING);
    CHECK(ended(start("busy")) == 0);
    CHECK(look().state == NX_GET_WAITING);
    nx_get_end();
    nx_get_begin(game, 1);
    CHECK(look().state == NX_GET_SAME);
    nx_get_end();

    for (n = 0; n < 5; n++) {
        for (i = 0; i < 6; i++)
            c[i] = start(i % 2 ? "swap-old" : "swap-new");
        for (i = 0; i < 6; i++)
            CHECK(ended(c[i]) == 0);
        nx_get_begin(game, 0);
        seen = look();
        CHECK(seen.state == NX_GET_SAME || seen.state == NX_GET_UPDATE);
        CHECK(!there("modsget/ready/ember.txt") && !there("modsget/new-1/mod.txt"));
        nx_get_end();
    }
#ifndef _WIN32
    for (n = 0; n < 150; n++) {
        char mode[32];
        snprintf(mode, sizeof mode, "dies-%d", 300 + n * 37);
        stopped += ended(start(mode)) == 1000;
        nx_get_begin(game, 0);
        seen = look();
        CHECK(seen.state == NX_GET_SAME || seen.state == NX_GET_UPDATE);
        nx_get_end();
    }
    printf("%d of 150 were stopped in the middle\n", stopped);
    CHECK(stopped > 20);
#else
    (void)stopped;
#endif
}

#endif

static void links(void)
{
    nx_get_local seen;

    CHECK(read_as(now_version, today, 0) == NX_GET_OK);
    seen = look();
    CHECK(seen.state == NX_GET_IS_LINK);
    CHECK(put(1, &seen, NX_GET_REPLACE, NULL) == NX_GET_LINKED);
    CHECK(there("mods/ember/mine.txt") && !there("mods/ember/mod.txt"));
}

static void linked_file(void)
{
    nx_get_local seen;
    int waiting = 7;

    CHECK(read_as(now_version, today, 0) == NX_GET_OK);
    seen = look();
    CHECK(seen.state == NX_GET_MINE);
    CHECK(put(1, &seen, 0, NULL) == NX_GET_CHANGED);
    CHECK(put(1, &seen, NX_GET_REPLACE, &waiting) == NX_GET_OK && waiting == 0);
    CHECK(look().state == NX_GET_SAME);
}

static void linked_mods(void)
{
    nx_get_local seen;

    CHECK(read_as(now_version, today, 0) == NX_GET_OK);
    seen = look();
#ifdef _WIN32
    CHECK(seen.state == NX_GET_MODS_LINK);
#else
    CHECK(seen.state == NX_GET_MINE);
#endif
    CHECK(put(1, &seen, NX_GET_REPLACE, NULL) == NX_GET_LINKED);
}

static void load_owner(uint8_t owner_key[1][32])
{
    char about[1024] = "";
    const char *hex;
    int i;

    CHECK(load(data_dir, "open/about.txt", about, sizeof about - 1));
    hex = strstr(about, "owner = ") + 8;
    for (i = 0; i < 32; i++) {
        char two[3] = {hex[2 * i], hex[2 * i + 1], 0};
        owner_key[0][i] = (uint8_t)strtoul(two, NULL, 16);
    }
}

static nx_get_error with_owner(const char *owner_name, const char *open_name)
{
    static char owner[8192], open[8192];
    uint8_t owner_key[1][32];
    size_t owner_len = load(data_dir, owner_name, owner, sizeof owner);
    size_t open_len = load(data_dir, open_name, open, sizeof open);
    CHECK(owner_len && open_len);
    load_owner(owner_key);
    CHECK(nx_get_list_read(&list, game, owner, owner_len, (const uint8_t (*)[32])owner_key, 1,
                           now_version, 1798300000, 0) == NX_GET_OK);
    CHECK(list.count == 1 && list.own == 1 && !list.mods[0].open);
    return nx_get_open_read(&list, game, owner, owner_len, open, open_len,
                            (const uint8_t (*)[32])owner_key, 1, now_version, 1798300000);
}

static nx_get_local look_at(size_t i)
{
    nx_get_local local;
    CHECK(nx_get_look(&local, game, &list.mods[i]) == NX_GET_OK);
    return local;
}

static nx_get_error take(size_t i, const char *zip_name, unsigned flags)
{
    static char zip[8192];
    size_t len = load(data_dir, zip_name, zip, sizeof zip);
    nx_get_local seen = look_at(i);
    int waiting = 7;
    nx_get_error error;

    CHECK(len);
    error = nx_get_install(game, &list.mods[i], &seen, zip, len, flags, NULL, NULL, &waiting);
    CHECK(!waiting);
    return error;
}

static int cancel_visit(void *ctx, uint32_t done, uint32_t total)
{
    (void)ctx;
    (void)done;
    (void)total;
    return 1;
}

static void visit_open(void)
{
    uint8_t zip[8192];
    size_t len = load(data_dir, "open/yard-1.0.1.zip", zip, sizeof zip);
    CHECK(with_owner("open/owner.txt", "open/open.txt") == NX_GET_OK);
    nx_get_mod *m = &list.mods[1];
    CHECK(m->open && m->fits && look_at(1).new_maker && !there("mods/yard/mod.txt"));
    CHECK(nx_visit_folder(game, 1, m, 1, 1) == NX_GET_OK);
    CHECK(nx_visit_put(game, 1, m, zip, len, NULL) == NX_GET_OK);
    CHECK(nx_visit_folder(game, 1, m, 1, 0) == NX_GET_OK);
#ifndef NX_PLACE_DLL
    CHECK(ended(start("starts")) == 0);
    CHECK(there("modsget/visit-00000001/yard/mod.txt"));
#endif
    CHECK(!there("mods/yard/mod.txt") && !there("mods/active.txt") && look_at(1).new_maker);
    nx_get_begin(game, 2);
    CHECK(there("modsget/visit-00000001/yard/mod.txt"));
    nx_get_end();
    nx_get_begin(game, 1);
    CHECK(!there("modsget/visit-00000001/yard/mod.txt"));
    nx_get_end();
    CHECK(with_owner("open/owner.txt", "open/open-program.txt") == NX_GET_OK);
    len = load(data_dir, "open/lift.zip", zip, sizeof zip);
    CHECK(nx_visit_folder(game, 7, m, 1, 1) == NX_GET_OK);
    CHECK(nx_visit_put(game, 7, m, zip, len, NULL) == NX_GET_ARCHIVE);
    CHECK(!there("modsget/visit-00000007/lift/mod.txt") && !there("mods/lift/mod.txt"));
}

static void visit_owner(void)
{
    nx_get_source source = {(const uint8_t (*)[32])key, 1, today, 0, now_version};
    CHECK(read_as(first_version, today, 0) == NX_GET_OK);
    nx_get_mod m = list.mods[0];
    CHECK(read_as(now_version, today, 0) == NX_GET_OK);
    CHECK(m.version.minor == 0 && list.mods[0].version.minor == 1);
    m.tree[0] ^= 1;
    CHECK(nx_visit_exact(&m, (const uint8_t *)list_text, list_len, &source) == NX_GET_CHANGED);
    m.tree[0] ^= 1;
    CHECK(nx_visit_exact(&m, (const uint8_t *)list_text, list_len, &source) == NX_GET_OK);
    CHECK(m.version.minor == 0 && m.fits && m.size == old_len);
    nx_get_local seen = look();
    CHECK(put(1, &seen, 0, NULL) == NX_GET_OK);
    save("mods/ember/store.dat", "my data");
    CHECK(nx_visit_folder(game, 2, &m, 1, 1) == NX_GET_OK);
    CHECK(nx_visit_put(game, 2, &m, (const uint8_t *)old_zip, old_len, NULL) == NX_GET_OK);
    CHECK(nx_visit_folder(game, 2, &m, 1, 0) == NX_GET_OK);
    nx_get_mod local = {.id = "ember"};
    CHECK(nx_visit_local(game, &local, 0) == NX_GET_OK && local.version.minor == 1);
    CHECK(nx_visit_local(game, &local, 2) == NX_GET_OK && local.version.minor == 0);
    save("modsget/visit-00000002/ember/mod.txt", "changed");
    CHECK(nx_visit_folder(game, 2, &m, 1, 0) == NX_GET_CHANGED);
    CHECK(nx_visit_local(game, &local, 0) == NX_GET_OK);
    CHECK(nx_visit_folder(game, 3, &local, 1, 1) == NX_GET_OK);
    CHECK(nx_visit_put(game, 3, &local, NULL, 0, NULL) == NX_GET_OK);
    CHECK(nx_visit_folder(game, 3, &local, 1, 0) == NX_GET_OK);
    CHECK(there("mods/ember/store.dat") && !there("modsget/visit-00000003/ember/store.dat"));
    CHECK(nx_visit_folder(game, 4, &m, 1, 1) == NX_GET_OK);
    CHECK(nx_visit_put(game, 4, &m, (const uint8_t *)old_zip, old_len, cancel_visit) == NX_GET_STOPPED);
    CHECK(nx_visit_folder(game, 4, &m, 1, 0) != NX_GET_OK);
    CHECK(nx_visit_folder(game, 5, &m, 1, 1) == NX_GET_OK);
    old_zip[60] ^= 1;
    CHECK(nx_visit_put(game, 5, &m, (const uint8_t *)old_zip, old_len, NULL) != NX_GET_OK);
    CHECK(nx_visit_folder(game, 6, &m, 14, 1) == NX_GET_SIZE);
    m.unpacked = (512u << 20) + 1;
    CHECK(nx_visit_folder(game, 6, &m, 1, 1) == NX_GET_SIZE);
}

static void open_mods(void)
{
    char notes[4096] = "";
    const nx_get_mod *yard = &list.mods[1];
    nx_get_local seen;

    CHECK(with_owner("open/owner-withdrawn.txt", "open/open.txt") == NX_GET_NOT_SIGNED && !list.sites);
    CHECK(with_owner("open/owner.txt", "open/refused/one-letter-in-the-title.txt") == NX_GET_NOT_SIGNED);
    CHECK(list.sites == 1 && list.count == 1 && !nx_get_open_used(game));

    CHECK(with_owner("open/owner.txt", "open/open-program.txt") == NX_GET_OK && list.count == 2);
    CHECK(take(1, "open/lift.zip", NX_GET_TAKE_MAKER) == NX_GET_ARCHIVE && !there("mods/lift/mod.txt"));

    CHECK(with_owner("open/owner.txt", "open/open.txt") == NX_GET_OK && list.count == 3);
    CHECK(yard->open && yard->fits && !yard->stale && !strcmp(yard->id, "yard") && !strcmp(yard->author, "Rosa"));
    seen = look_at(1);
    CHECK(seen.state == NX_GET_ABSENT && seen.new_maker);
    CHECK(take(1, "open/yard-1.0.1.zip", 0) == NX_GET_CHANGED && !there("mods/yard/mod.txt"));
    CHECK(take(1, "open/yard-1.0.1.zip", NX_GET_TAKE_MAKER) == NX_GET_OK && there("mods/yard/mod.txt"));
    seen = look_at(1);
    CHECK(seen.state == NX_GET_SAME && !seen.new_maker && nx_get_open_used(game));
    CHECK(look_at(2).new_maker);

    CHECK(with_owner("open/owner.txt", "open/open-taken-over.txt") == NX_GET_OK);
    seen = look_at(1);
    CHECK(seen.state == NX_GET_OTHER_MAKER && seen.new_maker && seen.version.patch == 1);
    CHECK(take(1, "open/yard-1.0.2.zip", NX_GET_REPLACE) == NX_GET_CHANGED);
    CHECK(with_owner("open/owner.txt", "open/open.txt") == NX_GET_OLD_LIST && list.count == 1);

    CHECK(with_owner("open/owner.txt", "open/open-update.txt") == NX_GET_OK);
    seen = look_at(1);
    CHECK(seen.state == NX_GET_UPDATE && !seen.new_maker && !seen.saves_lost);
    CHECK(load(game, "modsget/makers.txt", notes, sizeof notes - 1));
    save("modsget/makers.txt", "");
    seen = look_at(1);
    CHECK(seen.state == NX_GET_MINE && seen.new_maker);
    save("modsget/makers.txt", notes);
    CHECK(take(1, "open/yard-1.0.2.zip", 0) == NX_GET_OK && look_at(1).state == NX_GET_SAME);
    CHECK(!there("modsget/kept/yard-1/mod.txt"));

    CHECK(with_owner("open/owner-next-key.txt", "open/open-next-key.txt") == NX_GET_OK && list.count == 3);
    CHECK(look_at(1).state == NX_GET_NEWER);
}

#ifndef NX_PLACE_DLL
static int during_unpack(void *ctx, uint32_t done, uint32_t total)
{
    const char **mode = ctx;
    CHECK(done <= total);
    if (*mode) {
        CHECK(ended(start(*mode)) == 0);
        *mode = NULL;
    }
    return 0;
}
#endif

static void from_disk(const char *mode)
{
    static nx_get_file files[NX_GET_MODS_MAX];
    nx_get_source source = {(const uint8_t (*)[32])key, 1, today, 0, now_version};
    nx_get_mod *m = list.mods;
    int waiting = 0, left = 1;
    if (!strcmp(mode, "open") || !strcmp(mode, "refresh")) {
        load_owner(key);
        source.now = 1798300000;
    }
    if (!strcmp(mode, "list")) {
        CHECK(nx_get_disk_read(&list, files, game, &source, NULL, NULL) == NX_GET_NOT_SIGNED);
        CHECK(!list.count);
        return;
    }
    CHECK(nx_get_disk_read(&list, files, game, &source, stop_at, &left) == NX_GET_STOPPED);
    CHECK(nx_get_disk_read(&list, files, game, &source, NULL, NULL) == NX_GET_OK);
    if (!strcmp(mode, "bad")) {
        CHECK(list.count == 4 && files[0].error == NX_GET_FORBIDDEN && files[1].error == NX_GET_INCOMPLETE);
        CHECK(!strcmp(files[0].detail, "scripts/helper.dll"));
        CHECK(files[2].error == NX_GET_LINKED && !files[3].error);
        return;
    }
    if (!strcmp(mode, "names")) {
        CHECK(list.count == 3);
        for (size_t i = 0; i < list.count; ++i)
            CHECK(files[i].error == NX_GET_BAD_NAME);
        return;
    }
    if (!strcmp(mode, "missing")) {
        CHECK(list.count == 5 && files[0].error == NX_GET_MANY_NEEDS);
        CHECK(files[1].error == NX_GET_MISSING && !strcmp(files[1].detail, "gamedata/main.gd"));
        for (size_t i = 2; i <= 3; ++i)
            CHECK(files[i].error == NX_GET_MISSING && !strcmp(files[i].detail, "maps/map_yard"));
        CHECK(files[4].error == NX_GET_MISSING && !strcmp(files[4].detail, "scripts/main.luau"));
        nx_get_local prior = {0};
        for (size_t i = 0; i < list.count; ++i)
            CHECK(nx_get_disk_install(game, &source, &files[i], &m[i], &prior, NX_GET_UNSIGNED | NX_GET_REPLACE |
                                      NX_GET_LOADED, NULL, NULL, &waiting) != NX_GET_OK && !waiting);
        nx_get_end();
        nx_get_begin(game, 1);
        CHECK(read_as(first_version, today, 0) == NX_GET_OK && look().state == NX_GET_SAME);
        CHECK(!there("modsget/ready/ember/mod.txt") && there("mods/ember/scripts/main.luau"));
        nx_get_end();
        return;
    }
    if (!strcmp(mode, "unlisted")) {
        CHECK(list.count == 3 && files[0].error == NX_GET_HASH);
        CHECK(!files[1].error && m[1].releases && !files[1].duplicate);
        CHECK(!files[2].error && !m[2].releases && !strcmp(m[2].id, "yard"));
        return;
    }
    CHECK(list.count && !files[0].error && m->fits);
    nx_get_local seen = look();
#ifndef NX_PLACE_DLL
    if (!strcmp(mode, "refresh")) {
        const char *child_mode = "refresh";
        nx_get_begin(game, 1);
        CHECK(nx_get_disk_install(game, &source, files, m, &seen, NX_GET_TAKE_MAKER,
                                  during_unpack, &child_mode, &waiting) == NX_GET_OK);
        CHECK(!child_mode && look().state == NX_GET_SAME);
        CHECK(nx_get_disk_read(&list, files, game, &source, NULL, NULL) == NX_GET_OLD_LIST);
        nx_get_end();
        return;
    }
    if (!strcmp(mode, "during")) {
        const char *child_mode = "waits";
        nx_get_begin(game, 1);
        CHECK(nx_get_disk_install(game, &source, files, m, &seen, 0, during_unpack, &child_mode, &waiting) == NX_GET_CHANGED);
        CHECK(!child_mode && !waiting && look().state == NX_GET_PENDING);
        char note[128] = "", makers[256] = "";
        CHECK(load(game, "modsget/ready/ember.txt", note, sizeof note - 1));
        CHECK(load(game, "modsget/makers.txt", makers, sizeof makers - 1));
        CHECK(!strncmp(note, "tree = ", 7) && strstr(makers, note + 7));
        nx_get_end();
        nx_get_begin(game, 0);
        CHECK(read_as(now_version, today, 0) == NX_GET_OK && look().state == NX_GET_SAME);
        nx_get_end();
        return;
    }
    if (!strcmp(mode, "race-old") || !strcmp(mode, "race-new")) {
        int older = !strcmp(mode, "race-old");
        nx_get_begin(game, 1);
        CHECK(seen.state == NX_GET_ABSENT);
        CHECK(ended(start(older ? "waits" : "waits-old")) == 0);
        CHECK(nx_get_disk_install(game, &source, files, m, &seen, 0, NULL, NULL, &waiting) == NX_GET_CHANGED);
        CHECK(there("modsget/ready/ember/mod.txt") && !there("mods/ember/mod.txt"));
        CHECK(look().state == NX_GET_PENDING && look().version.minor == older);
        nx_get_end();
        nx_get_begin(game, 0);
        nx_get_end();
        CHECK(read_as(older ? now_version : first_version, today, 0) == NX_GET_OK);
        CHECK(look().state == NX_GET_SAME);
        return;
    }
#endif
#ifndef _WIN32
    if (!strcmp(mode, "ready") || !strcmp(mode, "old")) {
        const char *folder = !strcmp(mode, "ready") ? "modsget/ready" : "modsget/old";
        CHECK(nx_get_disk_install(game, &source, files, m, &seen, NX_GET_LOADED, NULL, NULL, &waiting) == NX_GET_OK);
        CHECK(waiting && !chmod(path_of(game, folder), 0555));
        for (int attempt = 0; attempt < 2; ++attempt) {
            nx_get_begin(game, 1);
            nx_get_local result = look();
            nx_get_end();
            CHECK(result.state == (!strcmp(mode, "ready") ? NX_GET_BLOCKED_READY : NX_GET_BLOCKED));
            CHECK(there("mods/ember/mod.txt") && there("modsget/ready/ember/mod.txt"));
        }
        CHECK(!chmod(path_of(game, folder), 0755));
        nx_get_begin(game, 1);
        CHECK(look().state == NX_GET_SAME);
        nx_get_end();
        return;
    }
    if (!strncmp(mode, "blocked", 7) || !strcmp(mode, "backup")) {
        int backup = !strcmp(mode, "backup"), loaded = !strcmp(mode, "blocked-live");
        const char *folder = backup ? "modsget/kept" : "mods";
        CHECK(seen.state == NX_GET_MINE && seen.saves_lost);
        CHECK(!chmod(path_of(game, folder), 0555));
        unsigned flags = NX_GET_UNSIGNED | NX_GET_REPLACE | (loaded ? NX_GET_LOADED : 0);
        nx_get_error e = nx_get_disk_install(game, &source, files, m, &seen, flags, NULL, NULL, &waiting);
        nx_get_end();
        nx_get_begin(game, 0);
        nx_get_local result = look();
        CHECK(!chmod(path_of(game, folder), 0755));
        CHECK(loaded ? waiting && !e : backup ? !waiting && !e : e == NX_GET_DISK);
        CHECK(result.state == (backup ? NX_GET_BACKUP : NX_GET_BLOCKED));
        CHECK(there(backup ? "modsget/old/ember/mod.txt" : "modsget/ready/ember/mod.txt"));
        nx_get_end();
        nx_get_begin(game, 0);
        CHECK(look().state == NX_GET_SAME && there("modsget/kept/ember-1/mod.txt"));
        nx_get_end();
        return;
    }
#endif
    if (!strcmp(mode, "double")) {
        CHECK(list.count == 2 && files[0].duplicate && files[1].duplicate);
        CHECK(m[0].version.minor == 0 && m[1].version.minor == 1);
        CHECK(nx_get_disk_install(game, &source, files, m, &seen, 0, NULL, NULL, NULL) == NX_GET_CHANGED);
        return;
    }
    CHECK(list.count == 1 && !files[0].duplicate);
    if (!strcmp(mode, "unsigned")) {
        CHECK(!m->releases && files->script && !files->net && !strcmp(files->name, "mod.ZIP"));
        CHECK(nx_get_disk_install(game, &source, files, m, &seen, 0, NULL, NULL, NULL) == NX_GET_NOT_SIGNED);
        CHECK(!there("mods/ember/mod.txt"));
        CHECK(nx_get_disk_install(game, &source, files, m, &seen, NX_GET_UNSIGNED, NULL, NULL, &waiting) == NX_GET_OK);
        CHECK(!waiting && look().state == NX_GET_SAME && !there("modsget/makers.txt"));
    } else if (!strcmp(mode, "update")) {
        CHECK(seen.state == NX_GET_UPDATE && m->releases == 2 && m->needs_count == 3 && !seen.saves_lost);
        source.now = 1710000000;
        CHECK(nx_get_disk_install(game, &source, files, m, &seen, 0, NULL, NULL, NULL) == NX_GET_STALE);
        source.now = today;
        CHECK(nx_get_disk_install(game, &source, files, m, &seen, NX_GET_LOADED, NULL, NULL, &waiting) == NX_GET_OK);
        CHECK(waiting && look().state == NX_GET_WAITING && there("mods/ember/mod.txt"));
        nx_get_begin(game, 0);
        nx_get_end();
        CHECK(look().state == NX_GET_SAME);
    } else if (!strcmp(mode, "newer")) {
        CHECK(seen.state == NX_GET_NEWER && m->version.minor == 0);
        CHECK(nx_get_disk_install(game, &source, files, m, &seen, NX_GET_REPLACE, NULL, NULL, NULL) == NX_GET_CHANGED);
        CHECK(look().state == NX_GET_NEWER);
    } else if (!strcmp(mode, "open")) {
        CHECK(m->open && m->releases && !strcmp(m->author, "Rosa") && seen.new_maker);
        CHECK(!list.nextural.loader.size && list.until == 1799423200);
        CHECK(nx_get_disk_install(game, &source, files, m, &seen, 0, NULL, NULL, NULL) == NX_GET_CHANGED);
        CHECK(nx_get_disk_install(game, &source, files, m, &seen, NX_GET_TAKE_MAKER, NULL, NULL, NULL) == NX_GET_OK);
        CHECK(look().state == NX_GET_SAME && nx_get_open_used(game));
    } else {
        CHECK(!strcmp(mode, "change"));
        save("mods/from_disk/mod.zip", "short");
        CHECK(nx_get_disk_install(game, &source, files, m, &seen, 0, NULL, NULL, NULL) == NX_GET_SIZE);
        CHECK(!there("mods/ember/mod.txt"));
        source.serial_min = 6;
        CHECK(nx_get_disk_read(&list, files, game, &source, NULL, NULL) == NX_GET_OLD_LIST);
    }
}

int main(int argc, char **argv)
{
    const char *mode = argc > 3 ? argv[3] : "";
    int waiting = 0, i;
    nx_get_local seen;

    CHECK(argc > 2);
    self = argv[0];
    data_dir = argv[1];
    game = argv[2];
    CHECK(load(data_dir, "key.bin", key[0], 32) == 32);
    list_len = load(data_dir, "list.txt", list_text, sizeof list_text);
    old_len = load(data_dir, "old.zip", old_zip, sizeof old_zip);
    new_len = load(data_dir, "new.zip", new_zip, sizeof new_zip);
    CHECK(list_len && old_len && new_len);

    if (!strcmp(mode, "visit-open")) {
        visit_open();
    } else if (!strcmp(mode, "visit-owner")) {
        visit_owner();
    } else if (!strncmp(mode, "disk-", 5)) {
        from_disk(mode + 5);
    } else if (!strcmp(mode, "refresh")) {
        CHECK(with_owner("open/owner.txt", "open/open-update.txt") == NX_GET_OK);
    } else if (!strcmp(mode, "links")) {
        links();
    } else if (!strcmp(mode, "linked-mods")) {
        linked_mods();
    } else if (!strcmp(mode, "linked-file")) {
        linked_file();
    } else if (!strncmp(mode, "installs", 8)) {
        int newer = !strcmp(mode, "installs-new");
        CHECK(read_as(newer ? now_version : first_version, today, 0) == NX_GET_OK);
        seen = look();
        CHECK(put(newer, &seen, 0, &waiting) == NX_GET_OK && waiting == 0);
    } else if (!strncmp(mode, "starts", 6)) {
#ifdef _WIN32
        like_windows = !strcmp(mode, "starts-like-windows");
#endif
        nx_get_begin(game, 1);
        nx_get_end();
    } else if (!strncmp(mode, "waits", 5)) {
        int newer = !strcmp(mode, "waits");
        nx_get_begin(game, 1);
        CHECK(read_as(newer ? now_version : first_version, today, 0) == NX_GET_OK);
        seen = look();
        CHECK(put(newer, &seen, 0, &waiting) == NX_GET_OK && waiting == 1);
        nx_get_end();
    } else if (!strcmp(mode, "holds")) {
        nx_get_begin(game, 1);
        say("held\n");
#ifndef NX_PLACE_DLL
        while (getchar() != EOF)
            ;
#endif
        nx_get_end();
    } else if (!strcmp(mode, "busy")) {
        nx_get_begin(game, 1);
        CHECK(read_as(now_version, today, 0) == NX_GET_OK);
        CHECK(look().state == NX_GET_WAITING);
        nx_get_end();
    } else if (!strncmp(mode, "swap", 4) || !strncmp(mode, "dies", 4)) {
#ifndef _WIN32
        if (mode[0] == 'd') {
            struct itimerval t = {{0, 0}, {0, atoi(mode + 5)}};
            setitimer(ITIMER_REAL, &t, NULL);
        }
#endif
        for (i = 0; i < (mode[0] == 'd' ? 1000 : 12); i++) {
            int newer = mode[0] == 'd' ? i % 2 : !strcmp(mode, "swap-new");
            nx_get_begin(game, i % 3 == 0);
            CHECK(read_as(newer ? now_version : first_version, today, 0) == NX_GET_OK);
            if (nx_get_look(&seen, game, &list.mods[0]) == NX_GET_OK && seen.state != NX_GET_SAME)
                put(newer, &seen, NX_GET_REPLACE, &waiting);
            nx_get_end();
        }
    } else {
        make_folder(game);
        nx_get_begin(game, 0);
        nx_get_end();
        CHECK(!there("mods/use.lock"));
        lists();
        places();
#ifndef NX_PLACE_DLL
        processes();
#endif
        open_mods();
        say("get: all of it is right\n");
    }
    return 0;
}

#ifdef NX_PLACE_DLL
BOOL WINAPI DllMain(HINSTANCE module, DWORD reason, LPVOID reserved)
{
    char name[] = "test", data[] = "data", folder[] = ".", mode[32] = "";
    char *args[5];

    (void)module;
    (void)reserved;
    args[0] = name;
    args[1] = data;
    args[2] = folder;
    args[3] = mode;
    args[4] = NULL;
    if (reason == DLL_PROCESS_ATTACH) {
        load(data, "mode.txt", mode, sizeof mode - 1);
        ExitProcess(main(4, args) ? 1 : 7);
    }
    return TRUE;
}
#endif
