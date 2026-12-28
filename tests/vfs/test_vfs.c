#include "nx_vfs.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifndef _WIN32
#include "vfs_int.h"
#include <errno.h>
#include <fcntl.h>
#include <ftw.h>
#include <sys/stat.h>
#include <unistd.h>
#endif

static int fails, checks;

#define CHECK(c)                                                                  \
    do {                                                                          \
        checks++;                                                                 \
        if (!(c)) {                                                               \
            fails++;                                                              \
            printf("FAIL %s:%d: %s\n", __FILE__, __LINE__, #c);                   \
        }                                                                         \
    } while (0)

#define CHECK_ERR(got, want)                                                      \
    do {                                                                          \
        nx_vfs_err g_ = (got), w_ = (want);                                       \
        checks++;                                                                 \
        if (g_ != w_) {                                                           \
            fails++;                                                              \
            printf("FAIL %s:%d: %s gave '%s', want '%s'\n", __FILE__, __LINE__,   \
                   #got, nx_vfs_strerror(g_), nx_vfs_strerror(w_));               \
        }                                                                         \
    } while (0)

static void show(const char *s, size_t n)
{
    size_t i;
    for (i = 0; i < n && i < 80; i++) {
        unsigned char u = (unsigned char)s[i];
        if (u >= 0x20 && u < 0x7f)
            putchar(u);
        else
            printf("\\x%02x", u);
    }
    if (n > 80)
        printf("...(%u bytes)", (unsigned)n);
}

static void expect_norm(const char *in, size_t len, unsigned flags, nx_vfs_err want,
                        const char *out, int line)
{
    char buf[NX_VFS_PATH_MAX + 1];
    nx_vfs_err e;

    memset(buf, 'Z', sizeof buf);
    e = nx_vfs_path_normalize(in, len, flags, buf);
    checks++;
    if (e != want || (want == NX_VFS_OK && out && strcmp(buf, out) != 0) ||
        (want != NX_VFS_OK && buf[0] != '\0')) {
        fails++;
        printf("FAIL line %d: normalize(\"", line);
        show(in, len);
        printf("\", %u) gave '%s' \"%s\", want '%s' \"%s\"\n", flags, nx_vfs_strerror(e),
               e == NX_VFS_OK ? buf : "", nx_vfs_strerror(want), out ? out : "");
    }
}

#define NORM(in, flags, want, out) expect_norm(in, strlen(in), flags, want, out, __LINE__)
#define NORML(in, len, flags, want) expect_norm(in, len, flags, want, NULL, __LINE__)
#define F NX_VFS_FILE

static void test_normalize_cases(void)
{
    NORM("Data/Textures/Foo.PNG", F, NX_VFS_OK, "data/textures/foo.png");
    NORM("Data/Textures/Foo.PNG", F | NX_VFS_KEEP_CASE, NX_VFS_OK, "Data/Textures/Foo.PNG");
    NORM("a\\b\\c.png", F, NX_VFS_OK, "a/b/c.png");
    NORM("a//b.png", F, NX_VFS_OK, "a/b.png");
    NORM("a\\\\b.png", F, NX_VFS_OK, "a/b.png");
    NORM("a/\\/\\b.png", F, NX_VFS_OK, "a/b.png");
    NORM("my file.png", F, NX_VFS_OK, "my file.png");
    NORM("%2e%2e/x.png", F, NX_VFS_OK, "%2e%2e/x.png");
    NORM("a~b.png", F, NX_VFS_OK, "a~b.png");
    NORM("a~.png", F, NX_VFS_OK, "a~.png");
    NORM("con_fig.png", F, NX_VFS_OK, "con_fig.png");
    NORM("console.png", F, NX_VFS_OK, "console.png");
    NORM("com10.png", F, NX_VFS_OK, "com10.png");
    NORM("lpt.png", F, NX_VFS_OK, "lpt.png");
    NORM("nul_.png", F, NX_VFS_OK, "nul_.png");
    NORM("coms.png", F, NX_VFS_OK, "coms.png");
    NORM("conout.png", F, NX_VFS_OK, "conout.png");
    NORM("xcon.png", F, NX_VFS_OK, "xcon.png");
    NORM(".hidden.png", F, NX_VFS_OK, ".hidden.png");
    NORM("a..b.png", F, NX_VFS_OK, "a..b.png");
    NORM("..a/x.png", F, NX_VFS_OK, "..a/x.png");
    NORM(" lead.png", F, NX_VFS_OK, " lead.png");
    NORM("maps/foo", 0, NX_VFS_OK, "maps/foo");
    NORM("Music", 0, NX_VFS_OK, "music");
    NORM("x.Script", F, NX_VFS_OK, "x.script");

    NORML("", 0, F, NX_VFS_E_EMPTY);
    NORM("x.png/", F, NX_VFS_E_EMPTY, NULL);
    NORM("maps/", 0, NX_VFS_E_EMPTY, NULL);
    NORM("x.png\\", F, NX_VFS_E_EMPTY, NULL);

    NORM("..", 0, NX_VFS_E_DOT, NULL);
    NORM(".", 0, NX_VFS_E_DOT, NULL);
    NORM("../x.png", F, NX_VFS_E_DOT, NULL);
    NORM("..\\x.png", F, NX_VFS_E_DOT, NULL);
    NORM("a/../x.png", F, NX_VFS_E_DOT, NULL);
    NORM("a\\..\\..\\x.png", F, NX_VFS_E_DOT, NULL);
    NORM("a/./x.png", F, NX_VFS_E_DOT, NULL);
    NORM("./x.png", F, NX_VFS_E_DOT, NULL);
    NORM("a/..", 0, NX_VFS_E_DOT, NULL);
    NORM("assets/data/../../../../etc/passwd.txt", F, NX_VFS_E_DOT, NULL);

    NORM("/x.png", F, NX_VFS_E_ABSOLUTE, NULL);
    NORM("\\x.png", F, NX_VFS_E_ABSOLUTE, NULL);
    NORM("/", 0, NX_VFS_E_ABSOLUTE, NULL);
    NORM("/etc/passwd.txt", F, NX_VFS_E_ABSOLUTE, NULL);
    NORM("\\??\\C:\\x.png", F, NX_VFS_E_ABSOLUTE, NULL);
    NORM("\\Windows\\win.ini.txt", F, NX_VFS_E_ABSOLUTE, NULL);

    NORM("\\\\server\\share\\x.png", F, NX_VFS_E_UNC, NULL);
    NORM("//server/share/x.png", F, NX_VFS_E_UNC, NULL);
    NORM("\\/server/x.png", F, NX_VFS_E_UNC, NULL);
    NORM("\\\\?\\C:\\x.png", F, NX_VFS_E_UNC, NULL);
    NORM("\\\\.\\PhysicalDrive0", 0, NX_VFS_E_UNC, NULL);
    NORM("\\\\.\\pipe\\x.png", F, NX_VFS_E_UNC, NULL);
    NORM("//?/c:/x.png", F, NX_VFS_E_UNC, NULL);
    NORM("\\\\?\\UNC\\server\\share\\x.png", F, NX_VFS_E_UNC, NULL);

    NORM("C:x.png", F, NX_VFS_E_DRIVE, NULL);
    NORM("c:\\x.png", F, NX_VFS_E_DRIVE, NULL);
    NORM("C:/Windows/x.png", F, NX_VFS_E_DRIVE, NULL);
    NORM("z:", 0, NX_VFS_E_DRIVE, NULL);

    NORM("x.png::$DATA", F, NX_VFS_E_COLON, NULL);
    NORM("x.png:stream", F, NX_VFS_E_COLON, NULL);
    NORM("x.png:stream:$DATA", F, NX_VFS_E_COLON, NULL);
    NORM("a/b:c/x.png", F, NX_VFS_E_COLON, NULL);
    NORM("1:x.png", F, NX_VFS_E_COLON, NULL);
    NORM("dir::$INDEX_ALLOCATION/x.png", F, NX_VFS_E_COLON, NULL);

    NORML("x\0.png", 6, F, NX_VFS_E_BYTE);
    NORML("x.png\0.exe", 10, F, NX_VFS_E_BYTE);
    NORML("\0", 1, 0, NX_VFS_E_BYTE);
    NORM("x\x01.png", F, NX_VFS_E_BYTE, NULL);
    NORM("x\x1f.png", F, NX_VFS_E_BYTE, NULL);
    NORM("x\x7f.png", F, NX_VFS_E_BYTE, NULL);
    NORM("x\t.png", F, NX_VFS_E_BYTE, NULL);
    NORM("x\r\n.png", F, NX_VFS_E_BYTE, NULL);
    NORM("\xc0\xae\xc0\xae/x.png", F, NX_VFS_E_BYTE, NULL);
    NORM("\xc0\xaf..\xc0\xafx.png", F, NX_VFS_E_BYTE, NULL);
    NORM("\xe0\x80\xae\xe0\x80\xae/x.png", F, NX_VFS_E_BYTE, NULL);
    NORM("\xef\xbc\x8e\xef\xbc\x8e/x.png", F, NX_VFS_E_BYTE, NULL);
    NORM("a\xef\xbc\x8f..\xef\xbc\x8fx.png", F, NX_VFS_E_BYTE, NULL);
    NORM("caf\xc3\xa9.png", F, NX_VFS_E_BYTE, NULL);
    NORM("\xef\xbb\xbfx.png", F, NX_VFS_E_BYTE, NULL);
    NORM("x\xe2\x80\xae\x67np.txt", F, NX_VFS_E_BYTE, NULL);
    NORM("com\xc2\xb9.png", F, NX_VFS_E_BYTE, NULL);
    NORM("\xff\xfe.png", F, NX_VFS_E_BYTE, NULL);

    NORM("x<.png", F, NX_VFS_E_CHAR, NULL);
    NORM("x>.png", F, NX_VFS_E_CHAR, NULL);
    NORM("x\".png", F, NX_VFS_E_CHAR, NULL);
    NORM("x|.png", F, NX_VFS_E_CHAR, NULL);
    NORM("x?.png", F, NX_VFS_E_CHAR, NULL);
    NORM("x*.png", F, NX_VFS_E_CHAR, NULL);
    NORM("*", 0, NX_VFS_E_CHAR, NULL);

    NORM("a./x.png", F, NX_VFS_E_TRAILING, NULL);
    NORM("a /x.png", F, NX_VFS_E_TRAILING, NULL);
    NORM("x.png.", F, NX_VFS_E_TRAILING, NULL);
    NORM("x.png ", F, NX_VFS_E_TRAILING, NULL);
    NORM("x.png. . .", F, NX_VFS_E_TRAILING, NULL);
    NORM("...", 0, NX_VFS_E_TRAILING, NULL);
    NORM("... /x.png", F, NX_VFS_E_TRAILING, NULL);
    NORM(".. /x.png", F, NX_VFS_E_TRAILING, NULL);
    NORM("../ /x.png", F, NX_VFS_E_DOT, NULL);
    NORM(" ", 0, NX_VFS_E_TRAILING, NULL);
    NORM("con ", 0, NX_VFS_E_TRAILING, NULL);

    NORM("PROGRA~1/x.png", F, NX_VFS_E_SHORTNAME, NULL);
    NORM("x~1.png", F, NX_VFS_E_SHORTNAME, NULL);
    NORM("ABCDEF~9.PNG", F, NX_VFS_E_SHORTNAME, NULL);
    NORM("a/b~0c/x.png", F, NX_VFS_E_SHORTNAME, NULL);

    NORM("con.png", F, NX_VFS_E_DEVICE, NULL);
    NORM("CON.png", F, NX_VFS_E_DEVICE, NULL);
    NORM("con", 0, NX_VFS_E_DEVICE, NULL);
    NORM("a/nul.txt", F, NX_VFS_E_DEVICE, NULL);
    NORM("nul/x.png", F, NX_VFS_E_DEVICE, NULL);
    NORM("con .png", F, NX_VFS_E_DEVICE, NULL);
    NORM("con  .png", F, NX_VFS_E_DEVICE, NULL);
    NORM("nul.tar.png", F, NX_VFS_E_DEVICE, NULL);
    NORM("con..png", F, NX_VFS_E_DEVICE, NULL);
    NORM("CONIN$.txt", F, NX_VFS_E_DEVICE, NULL);
    NORM("conout$.png", F, NX_VFS_E_DEVICE, NULL);
    NORM("Lpt9.ogg", F, NX_VFS_E_DEVICE, NULL);

    NORM("x.exe", F, NX_VFS_E_EXT, NULL);
    NORM("x.dll", F, NX_VFS_E_EXT, NULL);
    NORM("x.bat", F, NX_VFS_E_EXT, NULL);
    NORM("x.cmd", F, NX_VFS_E_EXT, NULL);
    NORM("x.lnk", F, NX_VFS_E_EXT, NULL);
    NORM("x.luauc", F, NX_VFS_E_EXT, NULL);
    NORM("x.png.exe", F, NX_VFS_E_EXT, NULL);
    NORM("x", F, NX_VFS_E_EXT, NULL);
    NORM(".png", F, NX_VFS_E_EXT, NULL);
    NORM("a/.png", F, NX_VFS_E_EXT, NULL);
    NORM("data.dat", F, NX_VFS_E_EXT, NULL);
    NORM("data3.dat", F, NX_VFS_E_EXT, NULL);
    NORM("x.zip", F, NX_VFS_E_EXT, NULL);
    NORM("x.pngx", F, NX_VFS_E_EXT, NULL);
    NORM("x.pn", F, NX_VFS_E_EXT, NULL);
    NORM("png", F, NX_VFS_E_EXT, NULL);
    NORM("x.png/y", F, NX_VFS_E_EXT, NULL);
}

static void test_normalize_generated(void)
{
    static const char *const allowed[] = {
        "png", "ogg", "wav", "mdx4", "xskb", "xska", "xms", "xfnt", "script",
        "surf", "zone", "mdv4", "pbin", "luau", "gd", "txt",
    };
    static const char *const devices[] = {
        "con", "prn", "aux", "nul", "conin$", "conout$",
    };
    char in[NX_VFS_PATH_MAX * 4], want[NX_VFS_PATH_MAX + 1];
    size_t i, j;
    int c;

    for (c = 0; c < 256; c++) {
        nx_vfs_err w = NX_VFS_OK;
        in[0] = '_';
        in[1] = (char)c;
        memcpy(in + 2, "b.png", 6);
        if (c < 0x20 || c >= 0x7f)
            w = NX_VFS_E_BYTE;
        else if (c == ':')
            w = NX_VFS_E_COLON;
        else if (strchr("<>\"|?*", c))
            w = NX_VFS_E_CHAR;
        if (c == '/' || c == '\\')
            strcpy(want, "_/b.png");
        else
            sprintf(want, "_%cb.png", (c >= 'A' && c <= 'Z') ? c + 32 : c);
        expect_norm(in, 7, F, w, w == NX_VFS_OK ? want : NULL, __LINE__);
    }

    for (i = 0; i < sizeof allowed / sizeof allowed[0]; i++) {
        sprintf(in, "x.%s", allowed[i]);
        sprintf(want, "x.%s", allowed[i]);
        NORM(in, F, NX_VFS_OK, want);
        for (j = 2; in[j]; j++)
            if (in[j] >= 'a' && in[j] <= 'z')
                in[j] = (char)(in[j] - 32);
        NORM(in, F, NX_VFS_OK, want);
        CHECK(nx_vfs_ext_allowed(allowed[i], strlen(allowed[i])));
    }
    CHECK(!nx_vfs_ext_allowed("", 0));
    CHECK(!nx_vfs_ext_allowed("pngpngpng", 9));
    CHECK(!nx_vfs_ext_allowed(NULL, 3));

    for (i = 0; i < sizeof devices / sizeof devices[0] + 20; i++) {
        char dev[16];
        if (i < sizeof devices / sizeof devices[0])
            strcpy(dev, devices[i]);
        else
            sprintf(dev, "%s%u", i % 2 ? "com" : "lpt", (unsigned)(i / 2) % 10);
        sprintf(in, "%s.png", dev);
        NORM(in, F, NX_VFS_E_DEVICE, NULL);
        sprintf(in, "a/%s/b.png", dev);
        NORM(in, F, NX_VFS_E_DEVICE, NULL);
        sprintf(in, "%s", dev);
        NORM(in, 0, NX_VFS_E_DEVICE, NULL);
        for (j = 0; in[j]; j++)
            if (in[j] >= 'a' && in[j] <= 'z')
                in[j] = (char)(in[j] - 32);
        NORM(in, 0, NX_VFS_E_DEVICE, NULL);
        sprintf(in, "%s .x.png", dev);
        NORM(in, F, NX_VFS_E_DEVICE, NULL);
        sprintf(in, "%sx.png", dev);
        NORM(in, F, NX_VFS_OK, NULL);
        sprintf(in, "x%s.png", dev);
        NORM(in, F, NX_VFS_OK, NULL);
    }

    memset(in, 'a', NX_VFS_PATH_MAX - 4);
    memcpy(in + NX_VFS_PATH_MAX - 4, ".png", 5);
    NORM(in, F, NX_VFS_OK, in);
    memset(in, 'a', NX_VFS_PATH_MAX - 3);
    memcpy(in + NX_VFS_PATH_MAX - 3, ".png", 5);
    NORM(in, F, NX_VFS_E_TOO_LONG, NULL);

    memset(in, 'a', 100);
    memset(in + 100, '/', 400);
    memset(in + 500, 'b', 100);
    memcpy(in + 600, ".png", 5);
    memset(want, 'a', 100);
    want[100] = '/';
    memset(want + 101, 'b', 100);
    memcpy(want + 201, ".png", 5);
    NORM(in, F, NX_VFS_OK, want);

    for (i = 0; i + 2 < NX_VFS_PATH_MAX * 2; i += 2)
        in[i] = 'a', in[i + 1] = '/';
    memcpy(in + i, "x.png", 6);
    NORM(in, F, NX_VFS_E_TOO_LONG, NULL);

    {
        size_t big = 1u << 20;
        char *huge = malloc(big + 8);
        CHECK(huge != NULL);
        if (huge) {
            memset(huge, 'a', big);
            memcpy(huge + big, ".png", 5);
            NORML(huge, big + 4, F, NX_VFS_E_TOO_LONG);
            memset(huge, '/', big);
            huge[0] = 'a';
            NORML(huge, big, F, NX_VFS_E_EMPTY);
            memcpy(huge + big, "x.pn", 4);
            NORML(huge, big + 4, F, NX_VFS_E_EXT);
            memcpy(huge + big, "x.png", 5);
            expect_norm(huge, big + 5, F, NX_VFS_OK, "a/x.png", __LINE__);
            free(huge);
        }
    }

    CHECK_ERR(nx_vfs_path_normalize(NULL, 3, F, want), NX_VFS_E_EMPTY);
    CHECK_ERR(nx_vfs_path_normalize("x.png", 5, F, NULL), NX_VFS_E_ARG);
}

static void test_names(void)
{
    CHECK(nx_vfs_valid_mod_id("ember_station", 13));
    CHECK(nx_vfs_valid_mod_id("ab", 2));
    CHECK(nx_vfs_valid_mod_id("a1_", 3));
    CHECK(nx_vfs_valid_mod_id("abcdefghijklmnopqrstuvwxyz012345", 32));
    CHECK(!nx_vfs_valid_mod_id("abcdefghijklmnopqrstuvwxyz0123456", 33));
    CHECK(!nx_vfs_valid_mod_id("a", 1));
    CHECK(!nx_vfs_valid_mod_id("", 0));
    CHECK(!nx_vfs_valid_mod_id("_tainted", 8));
    CHECK(!nx_vfs_valid_mod_id("1abc", 4));
    CHECK(!nx_vfs_valid_mod_id("Ember", 5));
    CHECK(!nx_vfs_valid_mod_id("a__b", 4));
    CHECK(!nx_vfs_valid_mod_id("a-b", 3));
    CHECK(!nx_vfs_valid_mod_id("a.b", 3));
    CHECK(!nx_vfs_valid_mod_id("a/b", 3));
    CHECK(!nx_vfs_valid_mod_id("ab\0c", 4));
    CHECK(!nx_vfs_valid_mod_id(NULL, 2));

    CHECK(nx_vfs_valid_local_name("a", 1));
    CHECK(nx_vfs_valid_local_name("1", 1));
    CHECK(nx_vfs_valid_local_name("ember_a", 7));
    CHECK(nx_vfs_valid_local_name("abcdefghijklmnopqrstuvwx", 24));
    CHECK(!nx_vfs_valid_local_name("abcdefghijklmnopqrstuvwxy", 25));
    CHECK(!nx_vfs_valid_local_name("_a", 2));
    CHECK(!nx_vfs_valid_local_name("a__b", 4));
    CHECK(!nx_vfs_valid_local_name("", 0));
    CHECK(!nx_vfs_valid_local_name("A", 1));
    CHECK(!nx_vfs_valid_local_name("a b", 3));
}

static void expect_map(const char *id, const nx_vfs_mapdir *dirs, size_t nd, const char *p,
                       nx_vfs_err want, const char *vpath, int lo, int line)
{
    char out[NX_VFS_PATH_MAX + 1];
    int got_lo = -1;
    nx_vfs_err e = nx_vfs_map_path(id, dirs, nd, p, out, &got_lo);

    checks++;
    if (e != want || (want == NX_VFS_OK && (strcmp(out, vpath) != 0 || got_lo != lo))) {
        fails++;
        printf("FAIL line %d: map(%s, %s) gave '%s' \"%s\" lo=%d, want '%s' \"%s\" lo=%d\n",
               line, id, p, nx_vfs_strerror(e), out, got_lo, nx_vfs_strerror(want),
               vpath ? vpath : "", lo);
    }
}

#define MAP(p, want, vpath, lo) expect_map("ember", dirs, 2, p, want, vpath, lo, __LINE__)

static void test_map(void)
{
    static const nx_vfs_mapdir dirs[] = {{"levels/boss", "boss"}, {"levels/x/a", "deep"}};
    char longp[NX_VFS_PATH_MAX + 1];

    MAP("assets/data/textures/a.png", NX_VFS_OK, "data/textures/a.png", 0);
    MAP("assets/data3/s.wav", NX_VFS_OK, "data3/s.wav", 0);
    MAP("assets/data5/m.ogg", NX_VFS_OK, "data5/m.ogg", 0);
    MAP("maps/map_ember_a/map.surf", NX_VFS_OK, "custom/map_ember__ember_a/map.surf", 0);
    MAP("maps/map_1/sub/x.png", NX_VFS_OK, "custom/map_ember__1/sub/x.png", 0);
    MAP("music/theme.ogg", NX_VFS_OK, "custom/ember__theme.ogg", 0);
    MAP("sky/dusk/front.png", NX_VFS_OK, "custom/sky/ember__dusk/front.png", 0);
    MAP("mapskin/tile.png", NX_VFS_OK, "data/custom/mapskin/tile.png", 0);
    MAP("mapskin/a/tile.png", NX_VFS_OK, "data/custom/mapskin/a/tile.png", 0);
    MAP("scripts/main.luau", NX_VFS_OK, "scripts/main.luau", 1);
    MAP("scripts/util/m.luau", NX_VFS_OK, "scripts/util/m.luau", 1);
    MAP("gamedata/ember.gd", NX_VFS_OK, "gamedata/ember.gd", 1);
    MAP("levels/boss/map.surf", NX_VFS_OK, "custom/map_ember__boss/map.surf", 0);
    MAP("levels/x/a/b/c.png", NX_VFS_OK, "custom/map_ember__deep/b/c.png", 0);

    MAP("mod.txt", NX_VFS_E_FOLDER, NULL, 0);
    MAP("log.txt", NX_VFS_E_FOLDER, NULL, 0);
    MAP("save/main/slot1.txt", NX_VFS_E_FOLDER, NULL, 0);
    MAP("assets/x.png", NX_VFS_E_FOLDER, NULL, 0);
    MAP("assets/data", NX_VFS_E_FOLDER, NULL, 0);
    MAP("assets/data4/x.png", NX_VFS_E_FOLDER, NULL, 0);
    MAP("assets/datax/x.png", NX_VFS_E_FOLDER, NULL, 0);
    MAP("maps/x.png", NX_VFS_E_FOLDER, NULL, 0);
    MAP("maps/map_/x.png", NX_VFS_E_FOLDER, NULL, 0);
    MAP("maps/mapa/x.png", NX_VFS_E_FOLDER, NULL, 0);
    MAP("maps/map_ending/x.png", NX_VFS_E_NAME, NULL, 0);
    MAP("maps/map_a__b/x.png", NX_VFS_E_NAME, NULL, 0);
    MAP("maps/map__a/x.png", NX_VFS_E_NAME, NULL, 0);
    MAP("maps/map_a b/x.png", NX_VFS_E_NAME, NULL, 0);
    MAP("maps/map_abcdefghijklmnopqrstuvwxy/x.png", NX_VFS_E_NAME, NULL, 0);
    MAP("music/a/b.ogg", NX_VFS_E_FOLDER, NULL, 0);
    MAP("music/a.wav", NX_VFS_E_FOLDER, NULL, 0);
    MAP("music/.ogg", NX_VFS_E_FOLDER, NULL, 0);
    MAP("music/a.b.ogg", NX_VFS_E_NAME, NULL, 0);
    MAP("music/a__b.ogg", NX_VFS_E_NAME, NULL, 0);
    MAP("sky/x.png", NX_VFS_E_FOLDER, NULL, 0);
    MAP("sky/a__b/x.png", NX_VFS_E_NAME, NULL, 0);
    MAP("sky/_a/x.png", NX_VFS_E_NAME, NULL, 0);
    MAP("scripts/a.png", NX_VFS_E_FOLDER, NULL, 0);
    MAP("scripts/a.gd", NX_VFS_E_FOLDER, NULL, 0);
    MAP("gamedata/a.luau", NX_VFS_E_FOLDER, NULL, 0);
    MAP("levels/boss", NX_VFS_E_FOLDER, NULL, 0);
    MAP("levels/bossy/x.png", NX_VFS_E_FOLDER, NULL, 0);
    MAP("x.png", NX_VFS_E_FOLDER, NULL, 0);

    memset(longp, 'a', sizeof longp);
    memcpy(longp, "maps/map_m/", 11);
    memcpy(longp + NX_VFS_PATH_MAX - 4, ".png", 5);
    MAP(longp, NX_VFS_E_TOO_LONG, NULL, 0);
    memcpy(longp, "music/", 6);
    MAP(longp, NX_VFS_E_FOLDER, NULL, 0);

    expect_map("Ember", NULL, 0, "assets/data/x.png", NX_VFS_E_NAME, NULL, 0, __LINE__);
    expect_map("a__b", NULL, 0, "assets/data/x.png", NX_VFS_E_NAME, NULL, 0, __LINE__);
    {
        static const nx_vfs_mapdir bad[] = {{"levels/a", "a__b"}};
        expect_map("ember", bad, 1, "levels/a/x.png", NX_VFS_E_NAME, NULL, 0, __LINE__);
    }
}

typedef struct log_rec {
    int slot;
    char path[NX_VFS_PATH_MAX + 8];
    nx_vfs_err err;
} log_rec;

typedef struct log_buf {
    log_rec rec[256];
    size_t n;
} log_buf;

static void log_cb(void *ctx, int slot, const char *path, nx_vfs_err err)
{
    log_buf *b = ctx;
    size_t i;

    for (i = 0; path[i]; i++)
        CHECK((unsigned char)path[i] >= 0x20 && (unsigned char)path[i] < 0x7f);
    CHECK(i <= NX_VFS_PATH_MAX + 3);
    if (b->n < sizeof b->rec / sizeof b->rec[0]) {
        b->rec[b->n].slot = slot;
        strncpy(b->rec[b->n].path, path, sizeof b->rec[b->n].path - 1);
        b->rec[b->n].err = err;
        b->n++;
    }
}

static int logged(const log_buf *b, int slot, const char *path, nx_vfs_err err)
{
    size_t i;
    for (i = 0; i < b->n; i++)
        if (b->rec[i].slot == slot && strcmp(b->rec[i].path, path) == 0 && b->rec[i].err == err)
            return 1;
    return 0;
}

#define CHECK_LOGGED(b, slot, path, err)                                          \
    do {                                                                          \
        checks++;                                                                 \
        if (!logged(b, slot, path, err)) {                                        \
            fails++;                                                              \
            printf("FAIL %s:%d: no log line '%s' '%s'\n", __FILE__, __LINE__,     \
                   path, nx_vfs_strerror(err));                                   \
        }                                                                         \
    } while (0)

typedef struct each_buf {
    char out[2048];
} each_buf;

static void each_cb(void *ctx, const char *vpath, const int *slots, size_t n)
{
    each_buf *b = ctx;
    size_t i, o = strlen(b->out);

    o += (size_t)snprintf(b->out + o, sizeof b->out - o, "%s", vpath);
    for (i = 0; i < n && o < sizeof b->out; i++)
        o += (size_t)snprintf(b->out + o, sizeof b->out - o, " %d", slots[i]);
    if (o < sizeof b->out - 1)
        b->out[o++] = ';', b->out[o] = '\0';
}

static void test_index(void)
{
    static const nx_vfs_mapdir dirs[] = {{"Levels\\Boss", "boss"}};
    static const nx_vfs_mapdir bad_dirs[][1] = {
        {{"assets/data", "x"}}, {{"scripts/x", "x"}}, {{"save/x", "x"}}, {{"../x", "x"}},
        {{"levels/x", "ending"}}, {{"levels/x", "A"}}, {{"", "x"}}, {{"Music", "x"}},
        {{"c:/x", "x"}}, {{"levels/x", NULL}}, {{"LOG.TXT", "x"}}, {{"store.dat/x", "x"}}, {{"Mod.txt", "x"}},
    };
    nx_vfs_index *idx = nx_vfs_index_new();
    const nx_vfs_entry *e;
    log_buf lb;
    each_buf eb;
    int a, b, c, s;
    size_t i;
    char p[64];

    CHECK(idx != NULL);
    if (!idx)
        return;
    memset(&lb, 0, sizeof lb);
    CHECK_ERR(nx_vfs_index_add_mod(idx, "alpha", dirs, 1, &a), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_add_mod(idx, "beta", NULL, 0, &b), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_add_mod(idx, "gamma", NULL, 0, &c), NX_VFS_OK);
    CHECK(a == 0 && b == 1 && c == 2);
    CHECK_ERR(nx_vfs_index_add_mod(idx, "Bad", NULL, 0, &s), NX_VFS_E_NAME);
    CHECK(s == -1);
    CHECK_ERR(nx_vfs_index_add_mod(idx, "x", NULL, 0, &s), NX_VFS_E_NAME);
    for (i = 0; i < sizeof bad_dirs / sizeof bad_dirs[0]; i++) {
        nx_vfs_err want = NX_VFS_E_FOLDER;
        if (i == 3)
            want = NX_VFS_E_DOT;
        else if (i == 4 || i == 5)
            want = NX_VFS_E_NAME;
        else if (i == 6)
            want = NX_VFS_E_EMPTY;
        else if (i == 8)
            want = NX_VFS_E_DRIVE;
        else if (i == 9)
            want = NX_VFS_E_ARG;
        CHECK_ERR(nx_vfs_index_add_mod(idx, "delta", bad_dirs[i], 1, &s), want);
    }

#define ADD(slot, path, size, want) \
    CHECK_ERR(nx_vfs_index_add_file(idx, slot, path, strlen(path), size), want)

    ADD(a, "assets/data/textures/wall.png", 10, NX_VFS_OK);
    ADD(b, "Assets\\Data\\Textures\\Wall.PNG", 20, NX_VFS_OK);
    ADD(c, "assets/data/textures/wall.png", 30, NX_VFS_OK);
    ADD(a, "assets/data/only_a.png", 1, NX_VFS_OK);
    ADD(b, "assets/data3/s.wav", 1, NX_VFS_OK);
    ADD(a, "maps/map_one/map.surf", 1, NX_VFS_OK);
    ADD(b, "maps/map_one/map.surf", 1, NX_VFS_OK);
    ADD(a, "levels/boss/map.surf", 1, NX_VFS_OK);
    ADD(a, "scripts/main.luau", 1, NX_VFS_OK);
    ADD(b, "scripts/main.luau", 1, NX_VFS_OK);
    ADD(a, "assets/data/textures/DUP.png", 5, NX_VFS_OK);
    ADD(a, "assets/data/textures/dup.png", 6, NX_VFS_OK);
    ADD(a, "assets/data/Textures/dup.png", 7, NX_VFS_OK);
    ADD(a, "assets/data/textures/../../../x.png", 1, NX_VFS_E_DOT);
    ADD(a, "/etc/passwd.txt", 1, NX_VFS_E_ABSOLUTE);
    ADD(a, "assets/data/x.exe", 1, NX_VFS_E_EXT);
    ADD(a, "assets/data/x.png::$DATA", 1, NX_VFS_E_COLON);
    ADD(a, "mod.txt", 1, NX_VFS_E_FOLDER);
    ADD(a, "assets/data/big.png", NX_VFS_FILE_SIZE_MAX + 1, NX_VFS_E_SIZE);
    ADD(a, "assets/data/max.png", NX_VFS_FILE_SIZE_MAX, NX_VFS_OK);
    ADD(a, "assets/data/huge.png", UINT64_MAX, NX_VFS_E_SIZE);
    ADD(a, "assets/data/a/b/c/d/e/f/g/h/i/j/k/l/m/n/x.png", 1, NX_VFS_OK);
    ADD(a, "assets/data/a/b/c/d/e/f/g/h/i/j/k/l/m/n/o/x.png", 1, NX_VFS_E_DEPTH);
    CHECK_ERR(nx_vfs_index_add_file(idx, 7, "assets/data/x.png", 17, 1), NX_VFS_E_ARG);
    CHECK_ERR(nx_vfs_index_add_file(idx, -1, "assets/data/x.png", 17, 1), NX_VFS_E_ARG);
    CHECK_ERR(nx_vfs_index_add_file(idx, a, NULL, 17, 1), NX_VFS_E_ARG);

    CHECK(nx_vfs_resolve(idx, "data/textures/wall.png", 22, -1) == NULL);
    nx_vfs_index_finish(idx, log_cb, &lb);
    CHECK(lb.n == 2);
    CHECK_LOGGED(&lb, a, "assets/data/textures/DUP.png", NX_VFS_E_DUP);
    CHECK_LOGGED(&lb, a, "assets/data/textures/dup.png", NX_VFS_E_DUP);

    e = nx_vfs_resolve(idx, "data/textures/wall.png", 22, -1);
    CHECK(e && e->slot == c && e->size == 30 && strcmp(e->src, "assets/data/textures/wall.png") == 0);
    e = nx_vfs_resolve(idx, "DATA\\Textures\\WALL.png", 22, b);
    CHECK(e && e->slot == b && strcmp(e->src, "Assets/Data/Textures/Wall.PNG") == 0);
    e = nx_vfs_resolve(idx, "data//textures/wall.png", 23, a);
    CHECK(e && e->slot == a);
    e = nx_vfs_resolve(idx, "data/textures/wall.png", 22, 99);
    CHECK(e && e->slot == c);
    e = nx_vfs_resolve(idx, "data/only_a.png", 15, b);
    CHECK(e && e->slot == a);
    e = nx_vfs_resolve(idx, "custom/map_alpha__one/map.surf", 30, -1);
    CHECK(e && e->slot == a);
    e = nx_vfs_resolve(idx, "custom/map_beta__one/map.surf", 29, -1);
    CHECK(e && e->slot == b);
    e = nx_vfs_resolve(idx, "custom/map_alpha__boss/map.surf", 31, -1);
    CHECK(e && e->slot == a && strcmp(e->src, "levels/boss/map.surf") == 0);
    e = nx_vfs_resolve(idx, "data/textures/dup.png", 21, -1);
    CHECK(e && e->size == 7 && strcmp(e->src, "assets/data/Textures/dup.png") == 0);
    CHECK(nx_vfs_resolve(idx, "scripts/main.luau", 17, -1) == NULL);
    CHECK(nx_vfs_resolve(idx, "data.dat", 8, -1) == NULL);
    CHECK(nx_vfs_resolve(idx, "data3.dat", 9, -1) == NULL);
    CHECK(nx_vfs_resolve(idx, "data/../data/textures/wall.png", 30, -1) == NULL);
    CHECK(nx_vfs_resolve(idx, "C:\\game\\data\\textures\\wall.png", 30, -1) == NULL);
    CHECK(nx_vfs_resolve(idx, "data/textures/missing.png", 25, -1) == NULL);
    CHECK(nx_vfs_resolve(idx, "data/textures/wall.png", 21, -1) == NULL);
    CHECK(nx_vfs_resolve(idx, NULL, 0, -1) == NULL);

    CHECK(nx_vfs_index_count(idx) == 13);
    CHECK(nx_vfs_index_at(idx, 13) == NULL);
    for (i = 0; i + 1 < nx_vfs_index_count(idx); i++) {
        const nx_vfs_entry *x = nx_vfs_index_at(idx, i), *y = nx_vfs_index_at(idx, i + 1);
        CHECK(x->loader_only < y->loader_only ||
              (x->loader_only == y->loader_only && strcmp(x->vpath, y->vpath) <= 0));
    }
    e = nx_vfs_index_at(idx, nx_vfs_index_count(idx) - 1);
    CHECK(e && e->loader_only && strcmp(e->vpath, "scripts/main.luau") == 0);

    memset(&eb, 0, sizeof eb);
    CHECK_ERR(nx_vfs_each_vpath(idx, b, each_cb, &eb), NX_VFS_OK);
    CHECK(strstr(eb.out, "data/textures/wall.png 1 2 0;") != NULL);
    CHECK(strstr(eb.out, "data/only_a.png 0;") != NULL);
    CHECK(strstr(eb.out, "scripts/") == NULL);
    memset(&eb, 0, sizeof eb);
    CHECK_ERR(nx_vfs_each_vpath(idx, -1, each_cb, &eb), NX_VFS_OK);
    CHECK(strstr(eb.out, "data/textures/wall.png 2 1 0;") != NULL);

    for (i = 0; i < NX_VFS_FILES_MAX - 5; i++) {
        sprintf(p, "assets/data/n/%u.png", (unsigned)i);
        if (nx_vfs_index_add_file(idx, b, p, strlen(p), 0) != NX_VFS_OK)
            break;
    }
    CHECK(i == NX_VFS_FILES_MAX - 5);
    sprintf(p, "assets/data/n/last.png");
    ADD(b, p, 0, NX_VFS_OK);
    ADD(b, "assets/data/n/over.png", 0, NX_VFS_E_COUNT);
    ADD(b, "mod.txt", 0, NX_VFS_E_FOLDER);
    ADD(c, "assets/data/n/c.png", 0, NX_VFS_OK);

    for (i = 0; i < 7; i++) {
        sprintf(p, "assets/data/big%u.png", (unsigned)i);
        ADD(c, p, NX_VFS_FILE_SIZE_MAX, NX_VFS_OK);
    }
    ADD(c, "assets/data/fill.png", NX_VFS_FILE_SIZE_MAX - 30, NX_VFS_OK);
    ADD(c, "assets/data/over.png", 1, NX_VFS_E_MOD_SIZE);
    ADD(c, "assets/data/zero.png", 0, NX_VFS_OK);
    ADD(a, "assets/data/other.png", NX_VFS_FILE_SIZE_MAX, NX_VFS_OK);

    memset(&lb, 0, sizeof lb);
    nx_vfs_index_finish(idx, log_cb, &lb);
    CHECK(lb.n == 0);
    e = nx_vfs_resolve(idx, "data/n/last.png", 15, -1);
    CHECK(e && e->slot == b);
#undef ADD
    nx_vfs_index_free(idx);
    nx_vfs_index_free(NULL);
    CHECK(nx_vfs_index_count(NULL) == 0);
    CHECK(nx_vfs_resolve(NULL, "x.png", 5, 0) == NULL);
}

static void test_misplaced_files(void)
{
    nx_vfs_index *idx = nx_vfs_index_new();
    log_buf lb = {0};
    int a, b;

    CHECK_ERR(nx_vfs_index_add_mod(idx, "alpha", NULL, 0, &a), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_add_mod(idx, "beta", NULL, 0, &b), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_add_file(idx, a, "assets/data/a.wav", 17, 1), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_add_file(idx, b, "assets/data/a.wav", 17, 1), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_add_file(idx, a, "assets/data/sub/b.wav", 21, 1), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_add_file(idx, a, "mapskin/sub/b.wav", 17, 1), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_add_file(idx, a, "assets/data/z.wav", 17, 1), NX_VFS_OK);
    nx_vfs_index_finish(idx, log_cb, &lb);
    CHECK_LOGGED(&lb, a, "assets/data/a.wav", NX_VFS_E_PLACE);
    CHECK_LOGGED(&lb, b, "assets/data/a.wav", NX_VFS_E_PLACE);
    CHECK_LOGGED(&lb, a, "assets/data/sub/b.wav", NX_VFS_E_PLACE);
    CHECK_LOGGED(&lb, a, "mapskin/sub/b.wav", NX_VFS_E_PLACE);
    CHECK(!logged(&lb, a, "assets/data/z.wav", NX_VFS_E_PLACE));
    CHECK(lb.n == 4);
    CHECK(!strcmp(nx_vfs_index_at(idx, 2)->vpath, "data/custom/mapskin/sub/b.wav"));
    CHECK(!strcmp(nx_vfs_index_at(idx, 4)->vpath, "data/z.wav"));
    nx_vfs_index_free(idx);
}

static void test_custom_audio(void)
{
    nx_vfs_index *idx = nx_vfs_index_new();
    log_buf lb = {0};
    int slot;

    CHECK_ERR(nx_vfs_index_add_mod(idx, "map_pack", NULL, 0, &slot), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_add_file(idx, slot, "music/theme.ogg", 15, 1), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_add_file(idx, slot, "sky/dusk/song.ogg", 17, 1), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_add_file(idx, slot, "maps/map_a/hit.wav", 18, 1), NX_VFS_OK);
    nx_vfs_index_finish(idx, log_cb, &lb);
    CHECK(!logged(&lb, slot, "music/theme.ogg", NX_VFS_E_PLACE));
    CHECK_LOGGED(&lb, slot, "sky/dusk/song.ogg", NX_VFS_E_PLACE);
    CHECK_LOGGED(&lb, slot, "maps/map_a/hit.wav", NX_VFS_E_PLACE);
    nx_vfs_index_free(idx);
}

static int contains(const unsigned char *b, size_t n, const char *s)
{
    size_t k = strlen(s), i;
    for (i = 0; i + k <= n; i++)
        if (memcmp(b + i, s, k) == 0)
            return 1;
    return 0;
}

static void expect_read(const nx_vfs_root *r, const char *path, uint64_t size, nx_vfs_err want,
                        const char *content, int line)
{
    unsigned char *buf = (unsigned char *)"x";
    size_t len = 99;
    nx_vfs_err e = nx_vfs_read(r, path, size, &buf, &len);

    checks++;
    if (e != want || (e == NX_VFS_OK && content &&
                      (len != strlen(content) || memcmp(buf, content, len) != 0)) ||
        (e != NX_VFS_OK && (buf != NULL || len != 0))) {
        fails++;
        printf("FAIL line %d: read(%s) gave '%s', want '%s'\n", line, path, nx_vfs_strerror(e),
               nx_vfs_strerror(want));
    }
    if (e == NX_VFS_OK)
        free(buf);
}

#define READ(r, path, size, want, content) expect_read(r, path, size, want, content, __LINE__)

static int read_rejected(const nx_vfs_root *r, const char *path)
{
    unsigned char *buf;
    size_t len;
    nx_vfs_err e = nx_vfs_read(r, path, NX_VFS_SIZE_ANY, &buf, &len);
    printf("  read %-36s %s\n", path, nx_vfs_strerror(e));
    if (e == NX_VFS_OK) {
        free(buf);
        return 0;
    }
    return 1;
}

static nx_vfs_root *open_root(const char *base, const char *name)
{
    char p[1024];
    nx_vfs_root *r = NULL;
    snprintf(p, sizeof p, "%s/%s", base, name);
    CHECK_ERR(nx_vfs_root_open(p, &r), NX_VFS_OK);
    return r;
}

static void test_fs(const char *base, int exact)
{
    static const nx_vfs_mapdir dirs1[] = {{"levels/boss", "boss"}};
    static const char *const want_vpaths[] = {
        "custom/alpha_mod__theme.ogg",
        "custom/map_alpha_mod__boss/map.surf",
        "custom/map_alpha_mod__first/map.surf",
        "custom/sky/alpha_mod__dusk/sky.png",
        "data/custom/mapskin/tile.png",
        "data/deep/4/5/6/7/8/9/10/11/12/13/14/15/16/ok.png",
        "data/dir.png/inner.png",
        "data/pump.wav",
        "data/textures/a.png",
        "data/textures/a.png",
        "data/textures/dup.png",
        "data3/pump.png",
        "data3/pump.wav",
        "data5/bgm/x.ogg",
        "gamedata/ember.gd",
        "scripts/main.luau",
        "ui/badge.png",
    };
    nx_vfs_index *idx = nx_vfs_index_new();
    nx_vfs_root *r1 = open_root(base, "m1"), *r2 = open_root(base, "m2");
    const nx_vfs_entry *e;
    log_buf lb;
    int s1 = -1, s2 = -1;
    size_t i;

    CHECK(idx != NULL);
    if (!idx || !r1 || !r2) {
        nx_vfs_index_free(idx);
        nx_vfs_root_close(r1);
        nx_vfs_root_close(r2);
        return;
    }
    memset(&lb, 0, sizeof lb);
    CHECK_ERR(nx_vfs_index_add_mod(idx, "alpha_mod", dirs1, 1, &s1), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_add_mod(idx, "beta_mod", NULL, 0, &s2), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_scan(idx, s1, r1, log_cb, &lb), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_scan(idx, s2, r2, log_cb, &lb), NX_VFS_OK);
    nx_vfs_index_finish(idx, log_cb, &lb);

    CHECK(logged(&lb, s1, "ui/a.wav", NX_VFS_E_FOLDER) !=
          logged(&lb, s1, "ui/b.wav", NX_VFS_E_FOLDER));
    CHECK(logged(&lb, s1, "sounds/a.wav", NX_VFS_E_FOLDER) !=
          logged(&lb, s1, "sounds/b.wav", NX_VFS_E_FOLDER));
    CHECK(logged(&lb, s1, "shot.wav", NX_VFS_E_FOLDER) !=
          logged(&lb, s1, "click.wav", NX_VFS_E_FOLDER));
    CHECK_LOGGED(&lb, s1, "sounds/pump/shot.wav", NX_VFS_E_FOLDER);
    CHECK_LOGGED(&lb, s1, "sounds/rifle/shot.wav", NX_VFS_E_FOLDER);

    printf("  index:\n");
    for (i = 0; i < nx_vfs_index_count(idx); i++) {
        e = nx_vfs_index_at(idx, i);
        printf("    %d %s <- %s\n", e->slot, e->vpath, e->src);
    }
    printf("  log:\n");
    for (i = 0; i < lb.n; i++)
        printf("    %d %s: %s\n", lb.rec[i].slot, lb.rec[i].path, nx_vfs_strerror(lb.rec[i].err));

    for (i = 0; i < nx_vfs_index_count(idx); i++) {
        unsigned char *buf;
        size_t len;
        nx_vfs_err err;
        e = nx_vfs_index_at(idx, i);
        err = nx_vfs_read(e->slot == s1 ? r1 : r2, e->src, e->size, &buf, &len);
        if (err == NX_VFS_OK) {
            CHECK(!contains(buf, len, "SECRET"));
            free(buf);
        }
        if (exact)
            CHECK(strstr(e->src, "evil") == NULL && strstr(e->src, "linkdir") == NULL &&
                  strstr(e->src, "hard") == NULL);
    }

    CHECK(read_rejected(r1, "assets/data/evil.png"));
    CHECK(read_rejected(r1, "assets/data/evil_abs.png"));
    CHECK(read_rejected(r1, "assets/data/linkdir/x.png"));
    CHECK(read_rejected(r1, "assets/data/hard.png"));
    CHECK(read_rejected(r1, "assets/data/fifo.png"));
    CHECK(read_rejected(r1, "assets/data/dir.png"));
    CHECK(read_rejected(r2, "sky/x.png"));
    CHECK(read_rejected(r1, "../outside/secret.png"));
    CHECK(read_rejected(r1, "..\\outside\\secret.png"));
    READ(r1, "assets/data/textures/a.png", NX_VFS_SIZE_ANY, NX_VFS_OK, "m1-a");
    READ(r2, "assets/data/textures/a.png", NX_VFS_SIZE_ANY, NX_VFS_OK, "m2-a");

    e = nx_vfs_resolve(idx, "DATA\\textures\\A.png", 19, -1);
    CHECK(e && e->slot == s2);
    if (e)
        READ(r2, e->src, e->size, NX_VFS_OK, "m2-a");
    e = nx_vfs_resolve(idx, "data/textures/a.png", 19, s1);
    CHECK(e && e->slot == s1);
    if (e)
        READ(r1, e->src, e->size, NX_VFS_OK, "m1-a");
    if (exact) {
        CHECK(nx_vfs_resolve(idx, "data/evil.png", 13, -1) == NULL);
        CHECK(nx_vfs_index_count(idx) == sizeof want_vpaths / sizeof want_vpaths[0]);
        for (i = 0; i < nx_vfs_index_count(idx) && i < sizeof want_vpaths / sizeof want_vpaths[0];
             i++) {
            e = nx_vfs_index_at(idx, i);
            if (strcmp(e->vpath, want_vpaths[i]) != 0) {
                CHECK(strcmp(e->vpath, want_vpaths[i]) == 0);
                printf("    at %u: %s, want %s\n", (unsigned)i, e->vpath, want_vpaths[i]);
            }
        }
        e = nx_vfs_resolve(idx, "data/textures/dup.png", 21, -1);
        CHECK(e && strcmp(e->src, "assets/data/TEXTURES/DUP.PNG") == 0);
        CHECK_LOGGED(&lb, s1, "assets/data/textures/dup.png", NX_VFS_E_DUP);
        CHECK_LOGGED(&lb, s1, "assets/data/evil.png", NX_VFS_E_REPARSE);
        CHECK_LOGGED(&lb, s1, "assets/data/evil_abs.png", NX_VFS_E_REPARSE);
        CHECK_LOGGED(&lb, s1, "assets/data/linkdir", NX_VFS_E_REPARSE);
        CHECK_LOGGED(&lb, s1, "assets/data/chain.png", NX_VFS_E_REPARSE);
        CHECK_LOGGED(&lb, s1, "assets/data/inner.png", NX_VFS_E_REPARSE);
        CHECK_LOGGED(&lb, s1, "assets/data/hard.png", NX_VFS_E_LINKS);
        CHECK_LOGGED(&lb, s1, "assets/data/fifo.png", NX_VFS_E_NOT_REGULAR);
        CHECK_LOGGED(&lb, s1, "assets/data/con.png", NX_VFS_E_DEVICE);
        CHECK_LOGGED(&lb, s1, "assets/data/bad:name.png", NX_VFS_E_COLON);
        CHECK_LOGGED(&lb, s1, "assets/data/ctl?.png", NX_VFS_E_BYTE);
        CHECK_LOGGED(&lb, s1, "assets/data/caf??.png", NX_VFS_E_BYTE);
        CHECK_LOGGED(&lb, s1, "assets/data/tool.exe", NX_VFS_E_EXT);
        CHECK_LOGGED(&lb, s1, "assets/data/PROGRA~1.png", NX_VFS_E_SHORTNAME);
        CHECK_LOGGED(&lb, s1, "assets/data/trail.png.", NX_VFS_E_TRAILING);
        CHECK_LOGGED(&lb, s1, "assets/data/space.png ", NX_VFS_E_TRAILING);
        CHECK_LOGGED(&lb, s1, "assets/data/deep/4/5/6/7/8/9/10/11/12/13/14/15/16/17",
                     NX_VFS_E_DEPTH);
        CHECK_LOGGED(&lb, s1, "maps/map_ending/map.surf", NX_VFS_E_NAME);
        CHECK_LOGGED(&lb, s1, "maps/notes.txt", NX_VFS_E_FOLDER);
        CHECK_LOGGED(&lb, s1, "music/sub/x.ogg", NX_VFS_E_FOLDER);
        CHECK_LOGGED(&lb, s1, "scripts/evil.png", NX_VFS_E_FOLDER);
        CHECK_LOGGED(&lb, s2, "sky", NX_VFS_E_REPARSE);
        CHECK_LOGGED(&lb, s1, "assets/sound/shot.wav", NX_VFS_E_FOLDER);
        CHECK_LOGGED(&lb, s1, "assets/data/pump.wav", NX_VFS_E_PLACE);
        CHECK_LOGGED(&lb, s1, "assets/data3/pump.png", NX_VFS_E_PLACE);
        CHECK(!logged(&lb, s1, "assets/data3/pump.wav", NX_VFS_E_PLACE));
        CHECK(!logged(&lb, s1, "assets/data5/bgm/x.ogg", NX_VFS_E_PLACE));
        CHECK(!logged(&lb, s1, "preview.png", NX_VFS_E_FOLDER));
        CHECK(!logged(&lb, s1, "readme.txt", NX_VFS_E_FOLDER));
        CHECK(!logged(&lb, s1, ".git/x.png", NX_VFS_E_FOLDER));
        for (i = 0; i < lb.n; i++)
            CHECK(strncmp(lb.rec[i].path, "save", 4) != 0 &&
                  strncmp(lb.rec[i].path, "mod.txt", 7) != 0);

        READ(r1, "assets/data/evil.png", NX_VFS_SIZE_ANY, NX_VFS_E_REPARSE, NULL);
        READ(r1, "assets/data/evil_abs.png", NX_VFS_SIZE_ANY, NX_VFS_E_REPARSE, NULL);
        READ(r1, "assets/data/linkdir/x.png", NX_VFS_SIZE_ANY, NX_VFS_E_REPARSE, NULL);
        READ(r1, "assets/data/hard.png", NX_VFS_SIZE_ANY, NX_VFS_E_LINKS, NULL);
        READ(r1, "assets/data/fifo.png", NX_VFS_SIZE_ANY, NX_VFS_E_NOT_REGULAR, NULL);
        READ(r1, "assets/data/dir.png", NX_VFS_SIZE_ANY, NX_VFS_E_NOT_REGULAR, NULL);
        READ(r2, "sky/x.png", NX_VFS_SIZE_ANY, NX_VFS_E_REPARSE, NULL);
        READ(r1, "../outside/secret.png", NX_VFS_SIZE_ANY, NX_VFS_E_DOT, NULL);
        READ(r1, "/etc/passwd.txt", NX_VFS_SIZE_ANY, NX_VFS_E_ABSOLUTE, NULL);
        READ(r1, "assets/data/missing.png", NX_VFS_SIZE_ANY, NX_VFS_E_NOTFOUND, NULL);
        READ(r1, "assets/data/textures/a.png/x.png", NX_VFS_SIZE_ANY, NX_VFS_E_NOTFOUND, NULL);
        READ(r1, "nothere/x.png", NX_VFS_SIZE_ANY, NX_VFS_E_NOTFOUND, NULL);
        READ(r1, "assets/data/textures/a.png", 3, NX_VFS_E_CHANGED, NULL);
        READ(r1, "assets/data/textures/a.png", 4, NX_VFS_OK, "m1-a");
        READ(r1, "assets/data/x.exe", NX_VFS_SIZE_ANY, NX_VFS_E_EXT, NULL);
        READ(r1, "mod.txt", NX_VFS_SIZE_ANY, NX_VFS_OK, "id = alpha_mod\n");
        READ(r1, "assets/data/chain.png", NX_VFS_SIZE_ANY, NX_VFS_E_REPARSE, NULL);
        READ(r1, "assets/data/inner.png", NX_VFS_SIZE_ANY, NX_VFS_E_REPARSE, NULL);
    } else {
        nx_vfs_root *rl = open_root(base, "m1link");
        for (i = 0; i < nx_vfs_index_count(idx); i++) {
            e = nx_vfs_index_at(idx, i);
            CHECK(strstr(e->src, "evil") == NULL && strstr(e->src, "chain") == NULL &&
                  strcmp(e->src, "assets/data/inner.png") != 0 && strstr(e->src, "hard") == NULL &&
                  strstr(e->src, "fifo") == NULL);
        }
        CHECK_LOGGED(&lb, s1, "assets/data/evil.png", NX_VFS_E_REPARSE);
        CHECK_LOGGED(&lb, s1, "assets/data/evil_abs.png", NX_VFS_E_REPARSE);
        CHECK_LOGGED(&lb, s1, "assets/data/chain.png", NX_VFS_E_REPARSE);
        CHECK_LOGGED(&lb, s1, "assets/data/inner.png", NX_VFS_E_REPARSE);
        CHECK_LOGGED(&lb, s1, "assets/data/linkdir", NX_VFS_E_REPARSE);
        CHECK_LOGGED(&lb, s1, "assets/data/hard.png", NX_VFS_E_LINKS);
        CHECK_LOGGED(&lb, s1, "assets/data/fifo.png", NX_VFS_E_NOT_REGULAR);
        CHECK_LOGGED(&lb, s2, "sky", NX_VFS_E_REPARSE);
        READ(r1, "assets/data/evil.png", NX_VFS_SIZE_ANY, NX_VFS_E_REPARSE, NULL);
        READ(r1, "assets/data/evil_abs.png", NX_VFS_SIZE_ANY, NX_VFS_E_REPARSE, NULL);
        READ(r1, "assets/data/chain.png", NX_VFS_SIZE_ANY, NX_VFS_E_REPARSE, NULL);
        READ(r1, "assets/data/inner.png", NX_VFS_SIZE_ANY, NX_VFS_E_REPARSE, NULL);
        READ(r1, "assets/data/linkdir/x.png", NX_VFS_SIZE_ANY, NX_VFS_E_REPARSE, NULL);
        READ(r1, "assets/data/hard.png", NX_VFS_SIZE_ANY, NX_VFS_E_LINKS, NULL);
        READ(r1, "assets/data/fifo.png", NX_VFS_SIZE_ANY, NX_VFS_E_NOT_REGULAR, NULL);
        READ(r2, "sky/x.png", NX_VFS_SIZE_ANY, NX_VFS_E_REPARSE, NULL);
        READ(r1, "MUSIC/THEME.OGG", NX_VFS_SIZE_ANY, NX_VFS_OK, "OggS");
        READ(r1, "mod.txt", NX_VFS_SIZE_ANY, NX_VFS_OK, "id = alpha_mod\n");
        if (rl) {
            READ(rl, "assets/data/textures/a.png", 4, NX_VFS_OK, "m1-a");
            READ(rl, "assets/data/evil.png", NX_VFS_SIZE_ANY, NX_VFS_E_REPARSE, NULL);
            nx_vfs_root_close(rl);
        }
    }

    {
        unsigned char *buf = NULL;
        size_t len = 0;
        CHECK_ERR(nx_vfs_read(NULL, "x.png", 1, &buf, &len), NX_VFS_E_ARG);
        CHECK_ERR(nx_vfs_read(r1, NULL, 1, &buf, &len), NX_VFS_E_ARG);
        CHECK_ERR(nx_vfs_read(r1, "x.png", 1, NULL, &len), NX_VFS_E_ARG);
    }

    nx_vfs_index_free(idx);
    nx_vfs_root_close(r1);
    nx_vfs_root_close(r2);
}

#ifndef _WIN32

static void put_file(const char *base, const char *rel, const char *content)
{
    char p[1024];
    FILE *f;
    snprintf(p, sizeof p, "%s/%s", base, rel);
    f = fopen(p, "wb");
    CHECK(f != NULL);
    if (f) {
        fputs(content, f);
        fclose(f);
    }
}

static void put_dir(const char *base, const char *rel)
{
    char p[1024], *s;
    snprintf(p, sizeof p, "%s/%s", base, rel);
    for (s = p + strlen(base) + 1; *s; s++) {
        if (*s == '/') {
            *s = '\0';
            mkdir(p, 0755);
            *s = '/';
        }
    }
    CHECK(mkdir(p, 0755) == 0 || errno == EEXIST);
}

static void put_link(const char *base, const char *rel, const char *target)
{
    char p[1024];
    snprintf(p, sizeof p, "%s/%s", base, rel);
    CHECK(symlink(target, p) == 0);
}

static int rm_cb(const char *path, const struct stat *st, int flag, struct FTW *ftw)
{
    (void)st;
    (void)flag;
    (void)ftw;
    return remove(path);
}

static void make_fixture(const char *base)
{
    static const char *const files[][2] = {
        {"outside/secret.png", "SECRET-OUTSIDE"},
        {"outside/dir/x.png", "SECRET-DIR"},
        {"outside/x.png", "SECRET-SKY"},
        {"outside/hard_target.png", "SECRET-HARD"},
        {"m1/mod.txt", "id = alpha_mod\n"},
        {"m1/assets/data/textures/a.png", "m1-a"},
        {"m1/assets/data/textures/dup.png", "m1-dup-lower"},
        {"m1/assets/data/TEXTURES/DUP.PNG", "m1-dup-upper"},
        {"m1/assets/data/dir.png/inner.png", "m1-inner"},
        {"m1/assets/data/con.png", "x"},
        {"m1/assets/data/bad:name.png", "x"},
        {"m1/assets/data/ctl\x01.png", "x"},
        {"m1/assets/data/caf\xc3\xa9.png", "x"},
        {"m1/assets/data/tool.exe", "x"},
        {"m1/assets/data/map.xtmap", "x"},
        {"m1/assets/data/light.xca", "x"},
        {"m1/assets/data/light.xcm", "x"},
        {"m1/assets/data/PROGRA~1.png", "x"},
        {"m1/assets/data/trail.png.", "x"},
        {"m1/assets/data/space.png ", "x"},
        {"m1/assets/data/deep/4/5/6/7/8/9/10/11/12/13/14/15/16/ok.png", "m1-deep"},
        {"m1/assets/data/deep/4/5/6/7/8/9/10/11/12/13/14/15/16/17/no.png", "x"},
        {"m1/maps/map_first/map.surf", "<surf/>"},
        {"m1/maps/map_ending/map.surf", "<surf/>"},
        {"m1/maps/notes.txt", "x"},
        {"m1/music/theme.ogg", "OggS"},
        {"m1/music/sub/x.ogg", "OggS"},
        {"m1/sky/dusk/sky.png", "m1-sky"},
        {"m1/mapskin/tile.png", "m1-tile"},
        {"m1/scripts/main.luau", "return 1"},
        {"m1/scripts/evil.png", "x"},
        {"m1/gamedata/ember.gd", "x"},
        {"m1/ui/badge.png", "x"},
        {"m1/ui/a.wav", "x"},
        {"m1/ui/b.wav", "x"},
        {"m1/levels/boss/map.surf", "<surf/>"},
        {"m1/save/slot1.txt", "x"},
        {"m1/save/slot1.png", "x"},
        {"m1/preview.png", "x"},
        {"m1/readme.txt", "x"},
        {"m1/shot.wav", "x"},
        {"m1/click.wav", "x"},
        {"m1/.git/x.png", "x"},
        {"m1/sounds/readme.txt", "x"},
        {"m1/sounds/a.wav", "x"},
        {"m1/sounds/b.wav", "x"},
        {"m1/sounds/pump/shot.wav", "x"},
        {"m1/sounds/rifle/shot.wav", "x"},
        {"m1/assets/sound/shot.wav", "x"},
        {"m1/assets/data/pump.wav", "x"},
        {"m1/assets/data3/pump.png", "x"},
        {"m1/assets/data3/pump.wav", "x"},
        {"m1/assets/data5/bgm/x.ogg", "x"},
        {"m2/assets/data/textures/a.png", "m2-a"},
    };
    char p[8192], q[8192], abs_base[4096];
    size_t i;

    CHECK(realpath(base, abs_base) != NULL);
    for (i = 0; i < sizeof files / sizeof files[0]; i++) {
        char *slash;
        snprintf(p, sizeof p, "%s", files[i][0]);
        slash = strrchr(p, '/');
        *slash = '\0';
        put_dir(base, p);
        put_file(base, files[i][0], files[i][1]);
    }
    put_link(base, "m1/assets/data/evil.png", "../../../outside/secret.png");
    snprintf(p, sizeof p, "%s/outside/secret.png", abs_base);
    put_link(base, "m1/assets/data/evil_abs.png", p);
    put_link(base, "m1/assets/data/linkdir", "../../../outside/dir");
    put_link(base, "outside/chain1.png", "secret.png");
    put_link(base, "m1/assets/data/chain.png", "../../../outside/chain1.png");
    put_link(base, "m1/assets/data/inner.png", "textures/a.png");
    put_link(base, "m2/sky", "../outside");
    put_link(base, "m1link", "m1");
    snprintf(p, sizeof p, "%s/outside/hard_target.png", base);
    snprintf(q, sizeof q, "%s/m1/assets/data/hard.png", base);
    CHECK(link(p, q) == 0);
    snprintf(p, sizeof p, "%s/m1/assets/data/fifo.png", base);
    CHECK(mkfifo(p, 0644) == 0);
}

static void test_fs_posix_only(const char *base)
{
    char p[1024];
    nx_vfs_root *r = NULL, *r1;
    nx_vfs_index *idx;
    const nx_vfs_entry *e;
    FILE *f;
    int s;

    snprintf(p, sizeof p, "%s/m1link", base);
    CHECK_ERR(nx_vfs_root_open(p, &r), NX_VFS_OK);
    READ(r, "assets/data/textures/a.png", 4, NX_VFS_OK, "m1-a");
    nx_vfs_root_close(r);
    snprintf(p, sizeof p, "%s/nothere", base);
    CHECK_ERR(nx_vfs_root_open(p, &r), NX_VFS_E_NOTFOUND);
    CHECK(r == NULL);
    snprintf(p, sizeof p, "%s/m1/mod.txt", base);
    CHECK_ERR(nx_vfs_root_open(p, &r), NX_VFS_E_NOTFOUND);
    CHECK_ERR(nx_vfs_root_open("", &r), NX_VFS_E_ARG);

    r1 = open_root(base, "m1");
    idx = nx_vfs_index_new();
    if (!r1 || !idx) {
        nx_vfs_root_close(r1);
        nx_vfs_index_free(idx);
        return;
    }
    CHECK_ERR(nx_vfs_index_add_mod(idx, "alpha_mod", NULL, 0, &s), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_scan(idx, s, r1, NULL, NULL), NX_VFS_OK);
    nx_vfs_index_finish(idx, NULL, NULL);
    e = nx_vfs_resolve(idx, "data/custom/mapskin/tile.png", 28, -1);
    CHECK(e != NULL);
    if (e) {
        READ(r1, e->src, e->size, NX_VFS_OK, "m1-tile");
        snprintf(p, sizeof p, "%s/m1/mapskin/tile.png", base);
        f = fopen(p, "ab");
        CHECK(f != NULL);
        if (f) {
            fputs("-grown", f);
            fclose(f);
        }
        READ(r1, e->src, e->size, NX_VFS_E_CHANGED, NULL);
    }
    nx_vfs_index_free(idx);
    nx_vfs_root_close(r1);
}

static void test_disk_names(const char *base)
{
    nx_vfs_mapdir dir = {"Chapters/First", "first"};
    nx_vfs_root *root;
    nx_vfs_index *idx = nx_vfs_index_new();
    const nx_vfs_entry *file;
    int slot;
    put_dir(base, "spelling/Chapters/First");
    put_dir(base, "spelling/mapskin");
    put_file(base, "spelling/Chapters/First/map.txt", "level");
    put_file(base, "spelling/mapskin/menu\\text.txt", "literal");
    root = open_root(base, "spelling");
    CHECK_ERR(nx_vfs_index_add_mod(idx, "alpha", &dir, 1, &slot), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_scan(idx, slot, root, NULL, NULL), NX_VFS_OK);
    nx_vfs_index_finish(idx, NULL, NULL);
    file = nx_vfs_resolve(idx, "custom/map_alpha__first/map.txt", strlen("custom/map_alpha__first/map.txt"), -1);
    CHECK(file && !strcmp(file->src, "Chapters/First/map.txt"));
    CHECK(!nx_vfs_resolve(idx, "data/custom/mapskin/menu/text.txt", strlen("data/custom/mapskin/menu/text.txt"), -1));
    nx_vfs_index_free(idx);
    nx_vfs_root_close(root);
}

static size_t comparisons;
int __real_strncmp(const char *a, const char *b, size_t n);
int __wrap_strncmp(const char *a, const char *b, size_t n)
{
    comparisons++;
    return __real_strncmp(a, b, n);
}

static void test_unused_folder_cost(void)
{
    enum { maps = 300 };
    nx_vfs_mapdir dirs[maps];
    char names[maps][16];
    nx_vfs_index *idx = nx_vfs_index_new();
    int slot;

    for (int i = 0; i < maps; i++) {
        snprintf(names[i], sizeof names[i], "d%d", i + 1);
        dirs[i] = (nx_vfs_mapdir){names[i], names[i]};
    }
    CHECK_ERR(nx_vfs_index_add_mod(idx, "alpha", dirs, maps, &slot), NX_VFS_OK);
    comparisons = 0;
    CHECK(nx_vfs__stray(idx, slot, "unused/sub", 1));
    printf("  unused folder with %d maps: %zu comparisons\n", maps, comparisons);
    CHECK(comparisons <= 2 * maps);
    CHECK(!nx_vfs__stray(idx, slot, "d300/sub", 1));
    CHECK(!nx_vfs__stray(idx, slot, "assets/data", 1));
    nx_vfs_index_free(idx);
}

static void test_mixed_case_roots(const char *base)
{
    nx_vfs_mapdir dir = {"Maps/Start", "first"};
    nx_vfs_index *idx = nx_vfs_index_new();
    nx_vfs_root *root;
    const nx_vfs_entry *file;
    log_buf lb = {0};
    int slot;

    put_dir(base, "mixed/Assets/Data");
    put_dir(base, "mixed/Maps/Start");
    put_dir(base, "mixed/Scripts");
    put_file(base, "mixed/Assets/Data/Tile.PNG", "tile");
    put_file(base, "mixed/Maps/Start/map.surf", "map");
    put_file(base, "mixed/Scripts/Main.luau", "return 1");
    root = open_root(base, "mixed");
    CHECK_ERR(nx_vfs_index_add_mod(idx, "mixed", &dir, 1, &slot), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_scan(idx, slot, root, log_cb, &lb), NX_VFS_OK);
    nx_vfs_index_finish(idx, log_cb, &lb);
    CHECK(lb.n == 0);
    CHECK(nx_vfs_index_count(idx) == 3);
    file = nx_vfs_resolve(idx, "data/tile.png", 13, -1);
    CHECK(file && !strcmp(file->src, "Assets/Data/Tile.PNG"));
    if (file)
        READ(root, file->src, file->size, NX_VFS_OK, "tile");
    file = nx_vfs_index_at(idx, 2);
    CHECK(file && file->loader_only && !strcmp(file->src, "Scripts/Main.luau"));
    nx_vfs_index_free(idx);

    put_dir(base, "mixed/maps");
    put_dir(base, "mixed/scripts");
    put_file(base, "mixed/scripts/main.luau", "return 2");
    idx = nx_vfs_index_new();
    lb.n = 0;
    CHECK_ERR(nx_vfs_index_add_mod(idx, "mixed", &dir, 1, &slot), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_scan(idx, slot, root, log_cb, &lb), NX_VFS_OK);
    nx_vfs_index_finish(idx, log_cb, &lb);
    CHECK_LOGGED(&lb, slot, "Scripts/Main.luau", NX_VFS_E_FOLDER);
    CHECK(nx_vfs_index_count(idx) == 3);
    file = nx_vfs_index_at(idx, 2);
    CHECK(file && file->loader_only && !strcmp(file->src, "scripts/main.luau"));
    nx_vfs_index_free(idx);
    nx_vfs_root_close(root);

    put_dir(base, "lower/maps/start");
    put_file(base, "lower/maps/start/map.surf", "map");
    root = open_root(base, "lower");
    idx = nx_vfs_index_new();
    lb.n = 0;
    CHECK_ERR(nx_vfs_index_add_mod(idx, "lower", &dir, 1, &slot), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_scan(idx, slot, root, log_cb, &lb), NX_VFS_OK);
    nx_vfs_index_finish(idx, log_cb, &lb);
    CHECK(lb.n == 0 && nx_vfs_index_count(idx) == 1);
    nx_vfs_index_free(idx);
    nx_vfs_root_close(root);
}

static void test_total_scan_size(const char *base)
{
    nx_vfs_index *idx = nx_vfs_index_new();
    nx_vfs_root *root;
    int slot;
    char path[1024];
    put_dir(base, "total/mapskin");
    for (unsigned i = 0; i < 9; i++) {
        snprintf(path, sizeof path, "%s/total/mapskin/%u.txt", base, i);
        int fd = open(path, O_WRONLY | O_CREAT, 0644);
        CHECK(fd >= 0);
        if (fd >= 0) {
            CHECK(ftruncate(fd, (off_t)NX_VFS_FILE_SIZE_MAX) == 0);
            close(fd);
        }
    }
    root = open_root(base, "total");
    CHECK_ERR(nx_vfs_index_add_mod(idx, "budget", NULL, 0, &slot), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_scan(idx, slot, root, NULL, NULL), NX_VFS_E_MOD_SIZE);
    nx_vfs_root_close(root);
    nx_vfs_index_free(idx);
}

static void test_scan_caps(const char *base)
{
    char p[1024];
    nx_vfs_root *r;
    nx_vfs_index *idx = nx_vfs_index_new();
    log_buf lb;
    int s, fd;
    size_t i;

    memset(&lb, 0, sizeof lb);
    put_dir(base, "m3/assets/data/many");
    for (i = 0; i < NX_VFS_FILES_MAX; i++) {
        snprintf(p, sizeof p, "%s/m3/assets/data/many/%u.png", base, (unsigned)i);
        fd = open(p, O_WRONLY | O_CREAT | O_TRUNC, 0644);
        CHECK(fd >= 0);
        if (fd >= 0)
            close(fd);
    }
    r = open_root(base, "m3");
    if (!r || !idx) {
        nx_vfs_root_close(r);
        nx_vfs_index_free(idx);
        return;
    }
    CHECK_ERR(nx_vfs_index_add_mod(idx, "gamma_mod", NULL, 0, &s), NX_VFS_OK);
    CHECK_ERR(nx_vfs_index_scan(idx, s, r, log_cb, &lb), NX_VFS_OK);
    CHECK(nx_vfs_index_count(idx) == NX_VFS_FILES_MAX);
    nx_vfs_index_free(idx);
    idx = nx_vfs_index_new();
    CHECK_ERR(nx_vfs_index_add_mod(idx, "gamma_mod", NULL, 0, &s), NX_VFS_OK);
    put_file(base, "m3/assets/data/many/extra.png", "");
    CHECK_ERR(nx_vfs_index_scan(idx, s, r, log_cb, &lb), NX_VFS_E_COUNT);
    CHECK(nx_vfs_index_count(idx) <= NX_VFS_FILES_MAX);
    CHECK(lb.n >= 1 && lb.rec[lb.n - 1].err == NX_VFS_E_COUNT);
    nx_vfs_index_free(idx);
    nx_vfs_root_close(r);
}

#endif

int main(int argc, char **argv)
{
    const char *dir = NULL;
    int keep = 0, i;

    for (i = 1; i < argc; i++) {
        if (strcmp(argv[i], "--keep") == 0)
            keep = 1;
        else
            dir = argv[i];
    }

    test_normalize_cases();
    test_normalize_generated();
    test_names();
    test_map();
    test_index();
    test_misplaced_files();
    test_custom_audio();

#ifndef _WIN32
    if (dir) {
        if (mkdir(dir, 0755) != 0) {
            printf("FAIL cannot create fixture folder %s: %s\n", dir, strerror(errno));
            fails++;
        } else {
            make_fixture(dir);
            printf("filesystem tests in %s\n", dir);
            test_fs(dir, 1);
            test_fs_posix_only(dir);
            if (!keep) {
                test_disk_names(dir);
                test_unused_folder_cost();
                test_mixed_case_roots(dir);
                test_scan_caps(dir);
                test_total_scan_size(dir);
                nftw(dir, rm_cb, 16, FTW_DEPTH | FTW_PHYS);
            }
        }
    } else {
        printf("no fixture folder given: filesystem tests skipped\n");
    }
#else
    (void)keep;
    if (dir) {
        printf("filesystem tests in %s\n", dir);
        test_fs(dir, 0);
    } else {
        printf("no fixture folder given: filesystem tests skipped\n");
    }
#endif

    printf("%d checks, %d failed\n", checks, fails);
    return fails ? 1 : 0;
}
