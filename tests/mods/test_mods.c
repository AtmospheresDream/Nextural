#include "nx_mods.h"
#include "../../src/common/nx_sha256.h"
#include <assert.h>
#include <float.h>
#include <math.h>
#include <stdlib.h>
#include <string.h>
#ifndef _WIN32
#include <sys/stat.h>
#include <unistd.h>
#include <ftw.h>
#endif

#define BASE "format = 1\nid = alpha\ntitle = Alpha\nversion = 1.2.3\n"
#define COUNT(a) (sizeof(a) / sizeof((a)[0]))
#define WIDE_EPISODES 256

#ifndef _WIN32
#ifdef __SANITIZE_ADDRESS__
size_t __sanitizer_get_current_allocated_bytes(void);
static size_t heap_bytes(void) { return __sanitizer_get_current_allocated_bytes(); }
#else
static size_t heap_bytes(void) { return 0; }
#endif

#endif
typedef struct { unsigned errors, warnings; char last[256]; } logs;
static void log_line(void *opaque, const char *s)
{
    logs *l = opaque;
    size_t i;
    for (i = 0; s[i]; ++i) assert((unsigned char)s[i] >= 32 && (unsigned char)s[i] < 127);
    if (strstr(s, "warning:") || strstr(s, "ignored")) ++l->warnings;
    else ++l->errors;
    snprintf(l->last, sizeof l->last, "%s", s);
}
static int same_version(nx_mod_version a, nx_mod_version b)
{
    return a.major == b.major && a.minor == b.minor && a.patch == b.patch;
}
static void check(const void *data, size_t len, nx_mod_error expect)
{
    nx_mod_manifest m;
    nx_mod_issue issue;
    logs l = {0};
    nx_mod_error e = nx_mod_manifest_parse(&m, "alpha", data, len, &issue, log_line, &l);
    if (e != expect) fprintf(stderr, "manifest error %d expected %d: %s\n", e, expect, issue.text);
    assert(e == expect);
    if (e) {
        assert(issue.code == e && issue.text[0] && l.errors == 1);
        assert(strstr(issue.text, "alpha/mod.txt:"));
        assert(!strcmp(issue.text, l.last));
    }
    nx_mod_manifest_free(&m);
}
static void manifest_cases(void)
{
    static const struct { const char *text; nx_mod_error code; } cases[] = {
        { BASE, NX_MOD_OK },
        { BASE "author = A # B\nunknown = value\n[custom a]\nfuture=1\n", NX_MOD_OK },
        { BASE "bad line\n", NX_MOD_SYNTAX },
        { BASE "Bad = x\n", NX_MOD_SYNTAX },
        { BASE "[campaign]\n", NX_MOD_SYNTAX },
        { BASE "[map a] garbage\n", NX_MOD_SYNTAX },
        { "format=1\nid=alpha\ntitle=Alpha\n", NX_MOD_REQUIRED },
        { "format=2\nid=alpha\ntitle=Alpha\nversion=1.0.0\n", NX_MOD_VALUE },
        { "format=1\nid=a__b\ntitle=Alpha\nversion=1.0.0\n", NX_MOD_VALUE },
        { "format=1\nid=alpha\ntitle=\nversion=1.0.0\n", NX_MOD_VALUE },
        { "format=1\nid=alpha\ntitle=Bad\"Title\nversion=1.0.0\n", NX_MOD_VALUE },
        { "format=1\nid=alpha\ntitle=Bad\\Title\nversion=1.0.0\n", NX_MOD_VALUE },
        { "format=1\nid=alpha\ntitle=\xc3\xa9\nversion=1.0.0\n", NX_MOD_VALUE },
        { "format=1\nid=alpha\ntitle=Alpha\nversion=65536.0.0\n", NX_MOD_VALUE },
        { "format=1\nid=alpha\ntitle=Alpha\nversion=1.0\n", NX_MOD_VALUE },
        { "format=1\nid=alpha\ntitle=Alpha\nversion=-1.0.0\n", NX_MOD_VALUE },
        { BASE "scope = other\n", NX_MOD_VALUE },
        { BASE "net = udp\n", NX_MOD_VALUE },
        { BASE "title = Again\n", NX_MOD_DUP_KEY },
        { BASE "other = X\nother = Y\n", NX_MOD_OK },
        { BASE "[future Thing]\nx = 1\n", NX_MOD_OK },
        { BASE "[compat some_really_long_mod_identifier]\n", NX_MOD_OK },
        { BASE "[future a]\n[future a]\n", NX_MOD_OK },
        { BASE "[future a b]\n", NX_MOD_SYNTAX },
        { BASE "[campaign nul]\ntitle=N\nepisode=e\n[episode e]\ntitle=E\nmaps=x ending\n", NX_MOD_SYNTAX },
        { BASE "[campaign c]\ntitle=C\nepisode=e\n[episode e]\ntitle=E\nmaps=aux ending\n", NX_MOD_VALUE },
        { BASE "[campaign c]\ntitle=C\nepisode=e\n[episode e]\ntitle=E\nmaps=ending\n", NX_MOD_VALUE },
        { BASE "[map a]\n[map a]\n", NX_MOD_DUP_SECTION },
        { BASE "[map ending]\n", NX_MOD_VALUE },
        { BASE "[campaign a]\nepisode=b\n", NX_MOD_REQUIRED },
        { BASE "[campaign a]\ntitle=A\nepisode=b\n", NX_MOD_REFERENCE },
        { BASE "[episode b]\ntitle=B\nmaps = x ending\n", NX_MOD_REFERENCE },
        { BASE "[campaign a]\ntitle=A\nepisode=b,b\n[episode b]\ntitle=B\nmaps=x ending\n", NX_MOD_REFERENCE },
        { BASE "[campaign a]\ntitle=A\nepisode=b,c\n[episode b]\ntitle=B\nmaps=x ending\n[episode c]\ntitle=C\nmaps=x ending\n", NX_MOD_REFERENCE },
        { BASE "[campaign a]\ntitle=A\nepisode=b\n[episode b]\ntitle=B\nmaps=x\n", NX_MOD_VALUE },
        { BASE "[campaign a]\ntitle=A\nepisode=b\n[episode b]\ntitle=B\nmaps=x ending y\n", NX_MOD_VALUE },
        { "format=1\nid=other\ntitle=Alpha\nversion=1.0.0\n", NX_MOD_ID_MISMATCH },
        { BASE "script = scripts/../a.luau\n", NX_MOD_VALUE },
        { BASE "script = scripts/./a.luau\n", NX_MOD_VALUE },
        { BASE "script = scripts/a.luauc\n", NX_MOD_VALUE },
        { BASE "script = scripts/a:stream.luau\n", NX_MOD_VALUE },
        { BASE "script = scripts/A~1.luau\n", NX_MOD_VALUE },
        { BASE "script = scripts/a .luau/x.luau\n", NX_MOD_OK },
        { BASE "script = scripts/a /x.luau\n", NX_MOD_VALUE },
        { BASE "script = /scripts/a.luau\n", NX_MOD_VALUE },
        { BASE "script = \\\\server\\scripts\\a.luau\n", NX_MOD_VALUE },
        { BASE "script = scripts/\xc3\xa9.luau\n", NX_MOD_VALUE },
        { BASE "script = scripts/a?.luau\n", NX_MOD_VALUE },
        { BASE "script = scripts/a.dll\n", NX_MOD_VALUE },
        { BASE "script = assets/a.luau\n", NX_MOD_VALUE },
        { BASE "script = scripts/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/x.luau\n", NX_MOD_VALUE },
        { BASE "gamedata = gamedata/con.gd\n", NX_MOD_VALUE },
        { BASE "gamedata = gamedata/a.gd,\n", NX_MOD_VALUE },
        { BASE "gamedata = save/a.gd\n", NX_MOD_VALUE },
        { BASE "[map a]\ndir = C:\\a\n", NX_MOD_VALUE },
        { BASE "[map a]\ndir = save/data\n", NX_MOD_VALUE },
        { BASE "[map a]\ndir = maps/a.\n", NX_MOD_VALUE },
        { BASE "[map a]\ndir = maps/x\n[map b]\ndir = maps/x/y\n", NX_MOD_VALUE },
        { BASE "memory_mb = 999999999999\n", NX_MOD_VALUE },
        { BASE "memory_mb = 0\n", NX_MOD_VALUE },
        { BASE "memory_mb = 65\n", NX_MOD_VALUE },
        { BASE "script_required = 0\n", NX_MOD_OK },
        { BASE "script_required = yes\n", NX_MOD_VALUE },
        { BASE "game_build = -2147483648\n", NX_MOD_OK },
        { BASE "game_build = 2147483648\n", NX_MOD_VALUE },
        { BASE "requires=bravo >= 1.2\n", NX_MOD_OK },
        { BASE "requires=bravo = 2\n", NX_MOD_OK },
        { BASE "requires=bravo >= 1.2.\n", NX_MOD_VALUE },
        { BASE "requires=bravo >= 1.2.3.4\n", NX_MOD_VALUE },
        { BASE "requires=bravo >=\n", NX_MOD_VALUE },
        { BASE "requires=bravo > 1.2.3\n", NX_MOD_VALUE },
        { BASE "requires=bravo,,delta\n", NX_MOD_VALUE },
        { BASE "load_after = a\n", NX_MOD_VALUE },
        { BASE "conflicts = _internal\n", NX_MOD_VALUE },
        { BASE "[map a]\nsun = nan 2 3 4\n", NX_MOD_VALUE },
        { BASE "[map a]\nsun = 1e999999 2 3 4\n", NX_MOD_VALUE },
        { BASE "[map a]\nsun = 1 2 3\n", NX_MOD_VALUE },
        { BASE "[map a]\nsun = 0x1p0 2 3 4\n", NX_MOD_VALUE },
        { BASE "[map a]\nsky = @sky/../a\n", NX_MOD_VALUE },
        { BASE "[map a]\nsky = sky plane extra\n", NX_MOD_VALUE },
        { BASE "[map a]\nbgm = @music/con\n", NX_MOD_VALUE },
        { BASE "[map a]\nbgm = bad-name\n", NX_MOD_VALUE },
        { BASE "# \xff\n", NX_MOD_SYNTAX },
        { BASE "# \xed\xa0\x80\n", NX_MOD_SYNTAX },
        { BASE "# \xc0\x80\n", NX_MOD_SYNTAX },
        { BASE "# \xf4\x90\x80\x80\n", NX_MOD_SYNTAX },
        { BASE "# \x7f\n", NX_MOD_SYNTAX },
        { BASE "# \x01\n", NX_MOD_SYNTAX },
        { BASE "# bad\rline\n", NX_MOD_SYNTAX }
    };
    size_t i;
    for (i = 0; i < COUNT(cases); i++) check(cases[i].text, strlen(cases[i].text), cases[i].code);
    {
        const char nul[] = BASE "# a\0b\n";
        check(nul, sizeof nul - 1, NX_MOD_SYNTAX);
    }
    {
        char *b = malloc(NX_MODS_FILE_MAX + 1);
        assert(b);
        memset(b, '#', NX_MODS_FILE_MAX + 1);
        check(b, NX_MODS_FILE_MAX + 1, NX_MOD_LIMIT);
        check(b, 1025, NX_MOD_LIMIT);
        memset(b, '\n', NX_MODS_LINES_MAX + 1);
        check(b, NX_MODS_LINES_MAX + 1, NX_MOD_LIMIT);
        strcpy(b, BASE);
        i = strlen(b);
        while (i < NX_MODS_FILE_MAX) {
            size_t n = NX_MODS_FILE_MAX - i;
            if (n > 1025) n = 1025;
            memset(b + i, '#', n); b[i + n - 1] = '\n'; i += n;
        }
        check(b, NX_MODS_FILE_MAX, NX_MOD_OK);
        strcpy(b, BASE);
        i = strlen(b); memset(b + i, '\n', NX_MODS_LINES_MAX - 4);
        check(b, i + NX_MODS_LINES_MAX - 4, NX_MOD_OK);
        strcpy(b, BASE "description=");
        i = strlen(b); memset(b + i, 'x', 513);
        check(b, i + 512, NX_MOD_OK);
        check(b, i + 513, NX_MOD_VALUE);
        strcpy(b, BASE "[campaign a]\ntitle=A\nepisode=b\n[episode b]\ntitle=B\nmaps=");
        i = strlen(b);
        for (size_t j = 0; j < 64; ++j) i += (size_t)sprintf(b + i, "m%zu ", j);
        memcpy(b + i, "ending", 6); check(b, i + 6, NX_MOD_OK);
        i += (size_t)sprintf(b + i, "m64 ");
        memcpy(b + i, "ending", 6); check(b, i + 6, NX_MOD_LIMIT);
        strcpy(b, BASE);
        for (i = 0; i < 17; ++i) strcat(b, "gamedata=gamedata/a.gd\n");
        check(b, strlen(b), NX_MOD_LIMIT);
        free(b);
    }
    {
        const char valid[] = "\xef\xbb\xbf# comment\r\nformat = 1\r\nid = alpha\r\ntitle = Alpha\r\nversion = 65535.0.12\r\n"
            "author = \xc3\xa9 # name\r\ndescription = text\r\ngame_build = -12\r\nrequires = bravo, charlie >= 1.2.3\r\nrequires = delta=0.0.0\r\n"
            "load_after = bravo,delta\r\nconflicts = echo\r\nnet = host_authority\r\nmemory_mb = 64\r\nscript = scripts\\Main.LUAU\r\nscript_required = 1\r\n"
            "gamedata = gamedata/a.gd,gamedata/b.gd\r\nsaves_from = 1.0.0, 0.9.12\r\n[campaign camp]\r\ntitle = Camp\r\ndescription = Details\r\nepisode = ep\r\n"
            "[episode ep]\r\ntitle = Episode\r\nmaps = zeta beta ending\r\n[map beta]\r\ndir = levels/beta\r\nbgm = @music/track\r\n"
            "sky = @sky/cloud plane\r\nsun = .5 -2e2 +3.0 4\r\ntitle = Beta";
        nx_mod_manifest m;
        nx_mod_issue issue;
        assert(nx_mod_manifest_parse(&m, "alpha", valid, sizeof valid - 1, &issue, NULL, NULL) == NX_MOD_OK);
        assert(m.version.major == 65535 && m.version.patch == 12 && m.game_build == -12);
        assert(m.scope == NX_MOD_CAMPAIGN && m.net == NX_MOD_NET_HOST_AUTHORITY && m.memory_mb == 64 && m.script_required == 1);
        assert(!strcmp(m.author, "\xc3\xa9 # name") && !strcmp(m.script, "scripts/Main.LUAU"));
        {
            char ascii[513]; nx_mod_text_ascii(ascii, m.author); assert(!strcmp(ascii, "? # name"));
        }
        assert(m.requires_count == 3 && m.requires[1].compare == NX_MOD_AT_LEAST && m.requires[2].compare == NX_MOD_EQUAL);
        assert(m.load_after_count == 2 && m.conflict_count == 1 && m.gamedata_count == 2);
        assert(m.saves_from_count == 2 && m.saves_from[0].major == 1 && m.saves_from[1].minor == 9 && m.saves_from[1].patch == 12);
        assert(m.campaign_count == 1 && m.episode_count == 1 && m.map_count == 2);
        assert(m.maps[0].custom_bgm && m.maps[0].custom_sky && m.maps[0].plane && m.maps[0].has_sun);
        assert(m.maps[0].sun[0] == .5 && m.maps[0].sun[1] == -200 && m.maps[0].sun[2] == 3);
        assert(!strcmp(m.maps[1].dir, "maps/map_zeta") && !strcmp(m.maps[1].title, "zeta"));
        nx_mod_manifest_free(&m);
    }
    {
        const char example[] = "# mods/ember_station/mod.txt\nformat = 1\nid = ember_station\ntitle = Ember Station\n"
            "version = 1.0.0\nauthor = Example Author\ndescription = Three maps and a boss on a burning station.\n"
            "game_build = 2008\nrequires = base_tweaks >= 1.0\nload_after = base_tweaks\nconflicts = old_ember\n"
            "scope = campaign\nnet = none\nmemory_mb = 24\nscript = scripts/main.luau\ngamedata = gamedata/ember.gd\n\n"
            "[campaign ember]\ntitle = Ember Station\nepisode = ember1\n\n[episode ember1]\ntitle = Ember Station 1\n"
            "maps = ember_a ember_b ember_boss ending\n\n[map ember_a]\ndir = maps/map_ember_a\nbgm = zortch63\n"
            "sky = canyon plane\nsun = 350.0 400.0 -33.0 1.0\n\n[map ember_boss]\nbgm = @music/ember_boss\n";
        const char prose[] = BASE "requires = aa, bb >= 1.2\n";
        nx_mod_manifest m;
        nx_mod_issue issue;
        nx_mod_version v100 = {1, 0, 0}, v120 = {1, 2, 0};
        assert(nx_mod_manifest_parse(&m, "ember_station", example, sizeof example - 1, &issue, NULL, NULL) == NX_MOD_OK);
        assert(m.requires_count == 1 && !strcmp(m.requires[0].id, "base_tweaks"));
        assert(m.requires[0].compare == NX_MOD_AT_LEAST && same_version(m.requires[0].version, v100));
        assert(m.episode_count == 1 && m.episodes[0].map_count == 4 && m.map_count == 3);
        nx_mod_manifest_free(&m);
        assert(nx_mod_manifest_parse(&m, "alpha", prose, sizeof prose - 1, &issue, NULL, NULL) == NX_MOD_OK);
        assert(m.requires_count == 2 && m.requires[1].compare == NX_MOD_AT_LEAST);
        assert(same_version(m.requires[1].version, v120));
        nx_mod_manifest_free(&m);
    }
}
static void sun_rounding(void)
{
    const uint64_t mantissa = UINT64_C(466596778230536788);
    const int powers[] = {-341, -326, -140, -3, 0, 31, 289};
    for (size_t i = 0; i < COUNT(powers); ++i) {
        char text[160];
        nx_mod_manifest m;
        long double scaled = (long double)mantissa * powl(10.L, (long double)powers[i]);
        int len = snprintf(text, sizeof text, BASE "[map x]\nsun=%llue%d 0 0 1\n",
            (unsigned long long)mantissa, powers[i]);
        assert(len > 0 && (size_t)len < sizeof text);
        if (scaled > FLT_MAX) {
            assert(nx_mod_manifest_parse(&m, "alpha", text, (size_t)len, NULL, NULL, NULL) == NX_MOD_VALUE);
            continue;
        }
        assert(nx_mod_manifest_parse(&m, "alpha", text, (size_t)len, NULL, NULL, NULL) == NX_MOD_OK);
        assert(m.maps[0].sun[0] == (double)scaled);
        nx_mod_manifest_free(&m);
    }
}
static void config_cases(void)
{
    nx_mod_active a;
    nx_mod_order o;
    nx_mod_issue issue;
    const char valid[] = "\xef\xbb\xbf" "format = 1\r\n# comment\r\nenabled = alpha, bravo\r\nenabled = delta\r\nlast_campaign=alpha:camp\r\nallow_hash_mismatch=1";
    const char invalid[] = "format=1\nenabled=alpha\nallow_hash_mismatch=2\n";
    const char order[] = "# comment\r\n bravo \r\n\r\nalpha\r\nunknown\r\nbravo\r\nINVALID\n";
    const char future[] = "format=1\nfuture=a\nfuture=b\nenabled=alpha\n";
    assert(nx_mod_active_parse(&a, valid, sizeof valid - 1, &issue, NULL, NULL) == NX_MOD_OK);
    assert(a.enabled_count == 3 && a.allow_hash_mismatch && !strcmp(a.last_campaign, "alpha:camp"));
    nx_mod_active_free(&a);
    assert(nx_mod_active_parse(&a, future, sizeof future - 1, &issue, NULL, NULL) == NX_MOD_OK && a.enabled_count == 1);
    nx_mod_active_free(&a);
    assert(nx_mod_active_parse(&a, invalid, sizeof invalid - 1, &issue, NULL, NULL) == NX_MOD_OK && a.enabled_count == 1 &&
        !a.allow_hash_mismatch);
    nx_mod_active_free(&a);
    assert(nx_mod_active_parse(&a, "format=2\nenabled=alpha\n", 23, &issue, NULL, NULL) == NX_MOD_VALUE && !a.enabled_count);
    assert(nx_mod_order_parse(&o, order, sizeof order - 1, &issue, NULL, NULL) == NX_MOD_OK);
    assert(o.count == 4 && !strcmp(o.ids[0], "bravo") && !strcmp(o.ids[2], "unknown"));
    nx_mod_order_free(&o);
}
#ifndef _WIN32
static void path_for(char out[1024], const char *base, const char *rel)
{
    int n = snprintf(out, 1024, "%s/%s", base, rel);
    assert(n > 0 && n < 1024);
}
static void folder(const char *base, const char *rel)
{
    char p[1024]; path_for(p, base, rel); assert(mkdir(p, 0700) == 0);
}
static void write_file(const char *base, const char *rel, const char *text)
{
    char p[1024]; FILE *f;
    path_for(p, base, rel); f = fopen(p, "wb"); assert(f);
    assert(fwrite(text, 1, strlen(text), f) == strlen(text)); assert(!fclose(f));
}
static void make_mod(const char *base, const char *id, const char *extra)
{
    char rel[64], text[2048];
    folder(base, id); snprintf(rel, sizeof rel, "%s/mod.txt", id);
    snprintf(text, sizeof text, "format=1\nid=%s\ntitle=%s\nversion=1.2.3\n%s", id, id, extra);
    write_file(base, rel, text);
}
static nx_mod_record *find_record(nx_mod_set *s, const char *id)
{
    size_t i;
    for (i = 0; i < s->count; ++i) if (!strcmp(s->mods[i].folder, id)) return &s->mods[i];
    return NULL;
}
static nx_mod_record *record(nx_mod_set *s, const char *id)
{
    nx_mod_record *m = find_record(s, id);
    assert(m); return m;
}
static void expect_order(nx_mod_set *s, const char *const *ids, size_t n)
{
    size_t i;
    assert(s->enabled_count == n);
    for (i = 0; i < n; ++i) assert(!strcmp(s->mods[s->order[i]].folder, ids[i]));
}
static void read_conflicts(const char *dir, const char *expected)
{
    char p[1024], data[1024]; FILE *f; size_t n;
    path_for(p, dir, "conflicts.log"); f = fopen(p, "rb"); assert(f);
    n = fread(data, 1, sizeof data - 1, f); assert(feof(f)); assert(!fclose(f));
    data[n] = 0; assert(!strcmp(data, expected));
}
static unsigned base_game(void *ctx, const char *vpath)
{
    (void)ctx;
    if (!strcmp(vpath, "data/x.png") || !strcmp(vpath, "data/foo.txt")) return NX_MOD_BASE_FILE;
    return strncmp(vpath, "data/maps/", 10) ? 0u : NX_MOD_BASE_MAP;
}
static unsigned kept_game(void *ctx, const char *vpath)
{
    unsigned base = base_game(ctx, vpath);
    return base ? base | NX_MOD_BASE_KEPT : 0u;
}
static void ref_record(nx_sha256_ctx *h, const char *id, const char *path, const char *bytes)
{
    uint8_t digest[32]; char hex[65], prefix[300];
    size_t n = strlen(id), p = strlen(path);
    memcpy(prefix, id, n + 1); memcpy(prefix + n + 1, "1.2.3", 6);
    memcpy(prefix + n + 7, path, p + 1);
    nx_sha256(bytes, strlen(bytes), digest); nx_sha256_hex(digest, hex);
    nx_sha256_update(h, prefix, n + 8 + p);
    nx_sha256_update(h, hex, 64); nx_sha256_update(h, "\n", 1);
}
static int remove_one(const char *p, const struct stat *st, int type, struct FTW *walk)
{
    (void)st; (void)type; (void)walk;
    return remove(p);
}
static void invalid_conflict_arguments(void)
{
    nx_mod_set set = {0};
    nx_mod_record record = {0};
    nx_vfs_index *index = nx_vfs_index_new();
    size_t order = 1;
    assert(index);
    assert(nx_mod_conflicts_write(NULL, NULL, -1, "", NULL, NULL) == NX_MOD_VALUE);
    assert(nx_mod_conflicts_write(&set, NULL, -1, "", NULL, NULL) == NX_MOD_VALUE);
    set.count = set.enabled_count = 1;
    set.mods = &record;
    set.order = &order;
    assert(nx_mod_conflicts_write(&set, index, -1, "", NULL, NULL) == NX_MOD_VALUE);
    nx_vfs_index_free(index);
}

static void collect(void *opaque, const char *s)
{
    char *all = opaque;
    size_t n = strlen(all);
    snprintf(all + n, 4096 - n, "%s\n", s);
}
static void surface_pictures(void)
{
    const unsigned char surf[] = "<vecsurf skin='unused'><mesh skin='Wall'/><mesh skin='wall'/></vecsurf>";
    char names[4096] = "";
    nx_mod_skins(surf, sizeof surf - 1, collect, names);
    assert(!strcmp(names, "wall\n"));
}
static void misplaced(void)
{
    static const char *const lines[] = {
        "mods/pack.zip: an archive has to be unpacked into a folder; skipped\n",
        "mods/moon_jump-main: rename the folder to moon_jump; skipped\n",
        "mods/Nested Mod: move its folder inner straight into mods; skipped\n",
        "mods/deep_mod: move its folder deep_mod straight into mods; skipped\n",
        "mods/M??n: a folder name needs 2 to 32 of a-z, 0-9 and _, starting with a letter; skipped\n",
        "mods/notes: no mod.txt in this folder; skipped\n",
        "mods/away: a link is not followed, use a real folder; skipped\n",
        "mods/music: a part of a mod, move it into the folder of that mod; skipped\n",
        "mods/twice: rename its file mod.txt.txt to mod.txt; skipped\n",
        "needy/mod.txt:0: error: needs lib 2.0.0 or newer, but 1.2.3 is installed\n",
        "lost/mod.txt:0: error: needs ghost 1.0.0, which is not installed\n",
        "later/mod.txt:1: error: format: this mod needs a newer Nextural\n"};
    char dir[] = "build/mods/fixture-XXXXXX", p[1024], all[4096] = "";
    nx_mod_set set;
    assert(mkdtemp(dir));
    make_mod(dir, "lib", "");
    make_mod(dir, "needy", "requires=lib>=2\n");
    make_mod(dir, "lost", "requires=ghost=1.0.0\n");
    folder(dir, "later"); write_file(dir, "later/mod.txt", "format=2\n");
    write_file(dir, "pack.zip", "PK"); write_file(dir, "readme.txt", "no mod");
    folder(dir, "moon_jump-main"); write_file(dir, "moon_jump-main/mod.txt", "format=1\nid=moon_jump\n");
    folder(dir, "Nested Mod"); make_mod(dir, "Nested Mod/inner", "");
    folder(dir, "deep_mod"); make_mod(dir, "deep_mod/deep_mod", "");
    folder(dir, "M\xc3\xb6n"); write_file(dir, "M\xc3\xb6n/mod.txt", "format=1\n");
    folder(dir, "music"); folder(dir, "twice"); write_file(dir, "twice/mod.txt.txt", "format=1\n");
    folder(dir, "notes"); folder(dir, "_tainted"); folder(dir, "_tainted/save");
    path_for(p, dir, "away"); assert(!symlink("lib", p));
    write_file(dir, "active.txt", "format=1\nenabled=lib,needy,lost\n");
    assert(nx_mod_discover(&set, dir, 7, collect, all) == NX_MOD_OK && set.count == 4 && set.enabled_count == 1);
    for (size_t i = 0; i < COUNT(lines); ++i)
        if (!strstr(all, lines[i])) { fprintf(stderr, "no line: %sin:\n%s", lines[i], all); abort(); }
    assert(!strstr(all, "_tainted") && !strstr(all, "readme.txt"));
    nx_mod_set_free(&set);
    all[0] = '\0';
    write_file(dir, "mod.txt", "format=1\nid=moon_jump\n");
    folder(dir, "assets"); folder(dir, "scripts");
    assert(nx_mod_discover(&set, dir, 7, collect, all) == NX_MOD_OK && set.count == 4);
    assert(strstr(all, "mods/mod.txt: this mod needs a folder named moon_jump, move mod.txt and all that came with it there; skipped\n"));
    assert(!strstr(all, "mods/assets") && !strstr(all, "mods/scripts") && !strstr(all, "mods/music"));
    nx_mod_set_free(&set);
    assert(!nftw(dir, remove_one, 16, FTW_DEPTH | FTW_PHYS));
}

static void linked_settings(void)
{
    char dir[] = "build/mods/links-XXXXXX", path[1024], other[1024];
    struct stat st;
    nx_mod_order order = {0};
    nx_mod_active active = {0};
    assert(mkdtemp(dir));
    path_for(path, dir, "loadorder.txt");
    assert(!symlink("my-order.txt", path));
    assert(nx_mod_order_write(dir, &order) == NX_MOD_IO);
    assert(!lstat(path, &st) && S_ISLNK(st.st_mode));
    path_for(path, dir, "active.txt");
    path_for(other, dir, "my-mods.txt");
    write_file(dir, "my-mods.txt", "format=1\nenabled=alpha\n");
    assert(!link(other, path));
    assert(nx_mod_active_write(dir, &active) == NX_MOD_IO);
    assert(!lstat(path, &st) && st.st_nlink == 2);
    assert(!nftw(dir, remove_one, 16, FTW_DEPTH | FTW_PHYS));
}

static void fixture(void)
{
    char dir[] = "build/mods/fixture-XXXXXX", p[1024], q[1024];
    char first[65], second[65], expected[65];
    nx_mod_set set;
    nx_vfs_index *idx;
    nx_mod_active active = {0}; nx_mod_order order = {0};
    nx_mod_issue issue;
    nx_sha256_ctx h; uint8_t digest[32];
    const char *const initial[] = {"bravo", "alpha", "charlie", "hotel"};
    const char *const reversed[] = {"alpha", "bravo"};
    const char *const swapped[] = {"bravo", "alpha"};
    const char all[] = "format=1\nenabled=alpha,bravo,charlie,delta,echo,foxtrot,golf,hotel,india,juliet\n";
    const char two[] = "format=1\nenabled=alpha,bravo\nlast_campaign=alpha:camp\nallow_hash_mismatch=1\n";
    logs l = {0};
    assert(mkdtemp(dir));
    make_mod(dir, "alpha", ""); make_mod(dir, "bravo", "conflicts=delta\n");
    make_mod(dir, "charlie", "requires=alpha >= 1.0.0\n");
    make_mod(dir, "delta", ""); make_mod(dir, "echo", "requires=delta\n");
    make_mod(dir, "foxtrot", "load_after=golf\n"); make_mod(dir, "golf", "requires=foxtrot\n");
    make_mod(dir, "hotel", "load_after=foxtrot\n"); make_mod(dir, "india", "requires=foxtrot\n");
    make_mod(dir, "juliet", "requires=alpha = 1.2.4\n");
    make_mod(dir, "broken", "memory_mb=0\n");
    make_mod(dir, "unknownmap", "[campaign camp]\ntitle=Camp\nepisode=ep\n[episode ep]\ntitle=Ep\nmaps=missing ending\n");
    make_mod(dir, "warn", "game_build=5\n");
    folder(dir, "empty"); folder(dir, "INVALID");
    path_for(p, dir, "linkmod"); assert(!symlink("alpha", p));
    folder(dir, "hardlinked"); folder(dir, "linkedfile"); folder(dir, "oversized");
    path_for(p, dir, "hardlinked/mod.txt"); path_for(q, dir, "warn/mod.txt"); assert(!link(q, p));
    path_for(p, dir, "linkedfile/mod.txt"); assert(!symlink("../alpha/mod.txt", p));
    path_for(p, dir, "oversized/mod.txt");
    { FILE *f = fopen(p, "wb"); assert(f); assert(!ftruncate(fileno(f), NX_MODS_FILE_MAX + 1)); assert(!fclose(f)); }
    folder(dir, "alpha/assets"); folder(dir, "alpha/assets/data");
    folder(dir, "bravo/assets"); folder(dir, "bravo/assets/data");
    folder(dir, "alpha/scripts"); folder(dir, "alpha/save");
    write_file(dir, "alpha/assets/data/Foo.TXT", "alpha data");
    write_file(dir, "bravo/assets/data/foo.txt", "bravo data");
    write_file(dir, "alpha/scripts/main.luau", "return 1");
    write_file(dir, "alpha/save/ignored.txt", "ignored");
    write_file(dir, "alpha/store.dat", "ignored"); write_file(dir, "alpha/log.txt", "ignored");
    write_file(dir, "alpha/assets/data/ignored.dll", "ignored");
    assert(nx_mod_discover(&set, dir, 7, log_line, &l) == NX_MOD_OK && !set.enabled_count);
    assert(record(&set, "broken")->issue.code == NX_MOD_VALUE);
    assert(record(&set, "hardlinked")->issue.code == NX_MOD_IO && record(&set, "linkedfile")->issue.code == NX_MOD_IO);
    assert(record(&set, "oversized")->issue.code == NX_MOD_LIMIT);
    assert(record(&set, "unknownmap")->issue.code == NX_MOD_REFERENCE);
    nx_mod_set_free(&set);
    path_for(p, dir, "hardlinked/mod.txt"); assert(!unlink(p));
    write_file(dir, "active.txt", all); write_file(dir, "loadorder.txt", "unknown\nbravo\nalpha\n");
    assert(nx_mod_discover(&set, dir, 7, log_line, &l) == NX_MOD_OK);
    assert(record(&set, "warn")->build_warning);
    expect_order(&set, initial, COUNT(initial));
    assert(record(&set, "delta")->issue.code == NX_MOD_CONFLICT && record(&set, "echo")->issue.code == NX_MOD_DEPENDENCY);
    assert(record(&set, "foxtrot")->issue.code == NX_MOD_CYCLE && record(&set, "golf")->issue.code == NX_MOD_CYCLE);
    assert(strstr(record(&set, "foxtrot")->issue.text, "golf"));
    assert(record(&set, "india")->issue.code == NX_MOD_DEPENDENCY && record(&set, "juliet")->issue.code == NX_MOD_VERSION);
    nx_mod_set_free(&set);
    assert(nx_mod_active_parse(&active, two, sizeof two - 1, &issue, NULL, NULL) == NX_MOD_OK);
    assert(nx_mod_active_write(dir, &active) == NX_MOD_OK); nx_mod_active_free(&active);
    assert(nx_mod_order_parse(&order, "alpha\nbravo\n", 12, &issue, NULL, NULL) == NX_MOD_OK);
    assert(nx_mod_order_write(dir, &order) == NX_MOD_OK); nx_mod_order_free(&order);
    assert(nx_mod_discover(&set, dir, 7, NULL, NULL) == NX_MOD_OK);
    expect_order(&set, reversed, 2);
    assert(set.active.allow_hash_mismatch && !strcmp(set.active.last_campaign, "alpha:camp"));
    assert(nx_mod_build_index(&set, &idx, NULL, NULL) == NX_MOD_OK);
    assert(nx_mod_set_hash(&set, idx, first) == NX_MOD_OK);
    nx_sha256_init(&h);
    ref_record(&h, "alpha", "assets/data/foo.txt", "alpha data");
    ref_record(&h, "alpha", "mod.txt", "format=1\nid=alpha\ntitle=alpha\nversion=1.2.3\n");
    ref_record(&h, "alpha", "scripts/main.luau", "return 1");
    ref_record(&h, "bravo", "assets/data/foo.txt", "bravo data");
    ref_record(&h, "bravo", "mod.txt", "format=1\nid=bravo\ntitle=bravo\nversion=1.2.3\nconflicts=delta\n");
    nx_sha256_final(&h, digest); nx_sha256_hex(digest, expected); assert(!strcmp(first, expected));
    assert(nx_mod_conflicts_write(&set, idx, -1, dir, NULL, NULL) == NX_MOD_OK);
    read_conflicts(dir, "asset\tdata/foo.txt\tbravo\talpha\n");
    assert(record(&set, "alpha")->asset_conflicts == 1 && record(&set, "bravo")->asset_conflicts == 1);
    assert(nx_mod_conflicts_write(&set, idx, record(&set, "alpha")->slot, dir, NULL, NULL) == NX_MOD_OK);
    read_conflicts(dir, "asset\tdata/foo.txt\talpha\tbravo\n");
    {
        int slots[] = {record(&set, "bravo")->slot, record(&set, "alpha")->slot};
        nx_mod_game_conflict row = {"player.run_speed", slots, 2};
        assert(nx_mod_conflicts_write_full(&set, idx, -1, dir, &row, 1, NULL, NULL) == NX_MOD_OK);
        read_conflicts(dir, "asset\tdata/foo.txt\tbravo\talpha\ngamedata\tplayer.run_speed\tbravo\talpha\n");
        row.key = "bad\nkey";
        assert(nx_mod_conflicts_write_full(&set, idx, -1, dir, &row, 1, NULL, NULL) == NX_MOD_VALUE);
        read_conflicts(dir, "asset\tdata/foo.txt\tbravo\talpha\ngamedata\tplayer.run_speed\tbravo\talpha\n");
    }
    assert(nx_mod_conflicts_write(&set, idx, -1, dir, base_game, NULL) == NX_MOD_OK);
    read_conflicts(dir, "asset\tdata/foo.txt\tbravo\talpha\t_game\n");
    assert(record(&set, "alpha")->asset_conflicts == 1 && !record(&set, "alpha")->replaces_base_map);
    nx_vfs_index_free(idx); nx_mod_set_free(&set);
    write_file(dir, "loadorder.txt", "bravo\nalpha\n");
    write_file(dir, "alpha/save/ignored.txt", "changed ignored");
    assert(nx_mod_discover(&set, dir, 7, NULL, NULL) == NX_MOD_OK);
    expect_order(&set, swapped, 2);
    assert(nx_mod_build_index(&set, &idx, NULL, NULL) == NX_MOD_OK);
    assert(nx_mod_set_hash(&set, idx, second) == NX_MOD_OK && !strcmp(first, second));
    uint8_t marks[2][4];
    memcpy(marks[0], record(&set, "alpha")->mark, 4);
    memcpy(marks[1], record(&set, "bravo")->mark, 4);
    assert(memcmp(marks[0], marks[1], 4));
    write_file(dir, "alpha/assets/data/Foo.TXT", "alpha edit");
    assert(nx_mod_set_hash(&set, idx, second) == NX_MOD_OK && strcmp(first, second));
    assert(memcmp(marks[0], record(&set, "alpha")->mark, 4) && !memcmp(marks[1], record(&set, "bravo")->mark, 4));
    write_file(dir, "alpha/assets/data/Foo.TXT", "longer alpha edit");
    assert(nx_mod_set_hash(&set, idx, second) == NX_MOD_IO && !second[0]);
    assert(record(&set, "alpha")->issue.code == NX_MOD_IO && !record(&set, "alpha")->enabled);
    assert(strstr(record(&set, "alpha")->issue.text, "assets/data/Foo.TXT"));
    assert(record(&set, "bravo")->enabled && !record(&set, "bravo")->issue.code);
    assert(nx_mod_set_hash(&set, idx, second) == NX_MOD_VALUE && !second[0]);
    nx_vfs_index_free(idx);
    assert(nx_mod_build_index(&set, &idx, NULL, NULL) == NX_MOD_OK && set.enabled_count == 1);
    assert(record(&set, "alpha")->slot < 0 && record(&set, "bravo")->slot == 0);
    assert(nx_mod_set_hash(&set, idx, second) == NX_MOD_OK);
    nx_sha256_init(&h);
    ref_record(&h, "bravo", "assets/data/foo.txt", "bravo data");
    ref_record(&h, "bravo", "mod.txt", "format=1\nid=bravo\ntitle=bravo\nversion=1.2.3\nconflicts=delta\n");
    nx_sha256_final(&h, digest); nx_sha256_hex(digest, expected); assert(!strcmp(second, expected));
    nx_vfs_index_free(idx); nx_mod_set_free(&set);
    assert(!nftw(dir, remove_one, 16, FTW_DEPTH | FTW_PHYS));
}
static void base_override(void)
{
    char dir[] = "build/mods/base-XXXXXX";
    nx_mod_set set;
    nx_vfs_index *idx;
    assert(mkdtemp(dir));
    make_mod(dir, "solo", "");
    folder(dir, "solo/assets"); folder(dir, "solo/assets/data"); folder(dir, "solo/assets/data/maps");
    write_file(dir, "solo/assets/data/x.png", "png");
    write_file(dir, "solo/assets/data/maps/new.txt", "new");
    write_file(dir, "solo/assets/data/only.txt", "mod only");
    write_file(dir, "active.txt", "format=1\nenabled=solo\n");
    assert(nx_mod_discover(&set, dir, 7, NULL, NULL) == NX_MOD_OK && set.enabled_count == 1);
    assert(nx_mod_build_index(&set, &idx, NULL, NULL) == NX_MOD_OK);
    assert(nx_mod_conflicts_write(&set, idx, -1, dir, NULL, NULL) == NX_MOD_OK);
    read_conflicts(dir, "");
    assert(nx_mod_conflicts_write(&set, idx, -1, dir, base_game, NULL) == NX_MOD_OK);
    read_conflicts(dir, "asset\tdata/x.png\tsolo\t_game\n");
    assert(nx_mod_conflicts_write(&set, idx, -1, dir, kept_game, NULL) == NX_MOD_OK);
    read_conflicts(dir, "asset\tdata/x.png\t_game\tsolo\n");
    assert(record(&set, "solo")->asset_conflicts == 1 && record(&set, "solo")->replaces_base_map);
    assert(nx_mod_conflicts_write(&set, idx, -1, dir, NULL, NULL) == NX_MOD_OK);
    assert(!record(&set, "solo")->asset_conflicts && !record(&set, "solo")->replaces_base_map);
    char path[1024];
    path_for(path, dir, "missing");
    assert(nx_mod_conflicts_write(&set, idx, -1, path, base_game, NULL) == NX_MOD_IO);
    assert(record(&set, "solo")->replaces_base_map);
    assert(nx_mod_conflicts_write(&set, idx, -1, dir, NULL, NULL) == NX_MOD_OK);
    path_for(path, dir, "conflicts.log");
    assert(!unlink(path));
    folder(dir, "conflicts.log");
    assert(nx_mod_conflicts_write(&set, idx, -1, dir, base_game, NULL) == NX_MOD_IO);
    assert(record(&set, "solo")->replaces_base_map);
    nx_vfs_index_free(idx); nx_mod_set_free(&set);
    assert(!nftw(dir, remove_one, 16, FTW_DEPTH | FTW_PHYS));
}
static void folder_limit(void)
{
    char dir[] = "build/mods/limit-XXXXXX", id[8];
    nx_mod_set set;
    unsigned i;
    assert(mkdtemp(dir));
    for (i = 0; i <= NX_MODS_DISCOVERY_MAX; ++i) { snprintf(id, sizeof id, "m%03u", i); make_mod(dir, id, ""); }
    folder(dir, "nomanifest");
    write_file(dir, "active.txt", "format=1\nenabled=m256,m001\n");
    assert(nx_mod_discover(&set, dir, 7, NULL, NULL) == NX_MOD_OK);
    assert(set.count == NX_MODS_DISCOVERY_MAX && set.over_limit == 1);
    assert(!find_record(&set, "m255") && record(&set, "m256")->enabled && record(&set, "m001")->enabled);
    assert(set.enabled_count == 2);
    nx_mod_set_free(&set);
    assert(!nftw(dir, remove_one, 16, FTW_DEPTH | FTW_PHYS));
}
typedef struct { unsigned count, missing; } vfs_logs;
static void vfs_log(void *opaque, int slot, const char *path, nx_vfs_err err)
{
    vfs_logs *l = opaque;
    (void)slot; (void)path;
    l->count += err == NX_VFS_E_COUNT;
    l->missing += err == NX_VFS_E_NOTFOUND;
}
static void map_folder_case(void)
{
    char dir[] = "build/mods/case-XXXXXX", p[1024];
    nx_mod_set set;
    nx_vfs_index *idx;
    assert(mkdtemp(dir));
    make_mod(dir, "alpha", "[map first]\ndir=Maps/Start\n");
    folder(dir, "alpha/maps"); folder(dir, "alpha/maps/start");
    write_file(dir, "alpha/maps/start/map.surf", "<surf/>");
    make_mod(dir, "beta", "[map a]\n");
    folder(dir, "beta/Maps"); folder(dir, "beta/Maps/Map_A");
    write_file(dir, "beta/Maps/Map_A/map.surf", "<surf/>");
    make_mod(dir, "linked", "[map a]\n");
    path_for(p, dir, "linked/Maps"); assert(!symlink("../beta/Maps", p));
    make_mod(dir, "leaf", "[map a]\n");
    folder(dir, "leaf/maps");
    path_for(p, dir, "leaf/maps/Map_A"); assert(!symlink("../../beta/Maps/Map_A", p));
    write_file(dir, "active.txt", "format=1\nenabled=alpha,beta,linked,leaf\n");
    assert(nx_mod_discover(&set, dir, 7, NULL, NULL) == NX_MOD_OK);
    assert(record(&set, "alpha")->enabled && record(&set, "beta")->enabled);
    assert(!record(&set, "linked")->enabled && !record(&set, "leaf")->enabled);
    assert(nx_mod_build_index(&set, &idx, NULL, NULL) == NX_MOD_OK);
    assert(nx_vfs_index_count(idx) == 2);
    assert(!strcmp(nx_vfs_index_at(idx, 0)->vpath, "custom/map_alpha__first/map.surf"));
    assert(!strcmp(nx_vfs_index_at(idx, 1)->vpath, "custom/map_beta__a/map.surf"));
    nx_vfs_index_free(idx); nx_mod_set_free(&set);
    assert(!nftw(dir, remove_one, 16, FTW_DEPTH | FTW_PHYS));
}
static void index_failures(void)
{
    char dir[] = "build/mods/index-XXXXXX", rel[64];
    nx_mod_set set;
    nx_vfs_index *idx;
    vfs_logs vl = {0, 0};
    char hash[65];
    unsigned i;
    assert(mkdtemp(dir));
    make_mod(dir, "good", "script = scripts/MAIN.luau\ngamedata = GameData/a.gd\n");
    folder(dir, "good/scripts"); folder(dir, "good/gamedata");
    write_file(dir, "good/scripts/main.luau", "return 1"); write_file(dir, "good/gamedata/a.gd", "x");
    make_mod(dir, "big", "");
    folder(dir, "big/assets"); folder(dir, "big/assets/data");
    for (i = 0; i <= NX_VFS_FILES_MAX; ++i) {
        snprintf(rel, sizeof rel, "big/assets/data/f%05u.zzz", i);
        write_file(dir, rel, "");
    }
    make_mod(dir, "needsbig", "requires = big\n");
    make_mod(dir, "cased", "script = SCRIPTS/main.luau\n");
    folder(dir, "cased/SCRIPTS"); folder(dir, "cased/scripts");
    write_file(dir, "cased/SCRIPTS/main.luau", "return 1"); write_file(dir, "cased/scripts/other.luau", "return 2");
    make_mod(dir, "deep", "script = scripts/sub/main.luau\n");
    folder(dir, "deep/scripts"); folder(dir, "deep/scripts/Sub"); folder(dir, "deep/scripts/sub");
    write_file(dir, "deep/scripts/Sub/main.luau", "return 1"); write_file(dir, "deep/scripts/sub/main.luau", "return 2");
    write_file(dir, "active.txt", "format=1\nenabled=good,big,needsbig,cased,deep\n");
    assert(nx_mod_discover(&set, dir, 7, NULL, NULL) == NX_MOD_OK && set.enabled_count == 5);
    assert(nx_mod_build_index(&set, &idx, vfs_log, &vl) == NX_MOD_OK);
    assert(set.enabled_count == 2 && vl.count >= 1 && vl.missing == 1);
    assert(record(&set, "big")->issue.code == NX_MOD_LIMIT && !record(&set, "big")->enabled && record(&set, "big")->slot < 0);
    assert(record(&set, "needsbig")->issue.code == NX_MOD_DEPENDENCY && !record(&set, "needsbig")->enabled);
    assert(record(&set, "cased")->issue.code == NX_MOD_REFERENCE && !record(&set, "cased")->enabled);
    assert(record(&set, "good")->slot >= 0 && record(&set, "deep")->slot >= 0);
    assert(!strcmp(record(&set, "good")->manifest.script, "scripts/main.luau"));
    assert(!strcmp(record(&set, "good")->manifest.gamedata[0], "gamedata/a.gd"));
    assert(!strcmp(record(&set, "deep")->manifest.script, "scripts/Sub/main.luau"));
    assert(nx_mod_set_hash(&set, idx, hash) == NX_MOD_OK && hash[0]);
    nx_vfs_index_free(idx); nx_mod_set_free(&set);
    assert(!nftw(dir, remove_one, 16, FTW_DEPTH | FTW_PHYS));
}
static size_t wide_manifest(char *b, const char *id)
{
    size_t n = (size_t)sprintf(b, "format=1\nid=%s\ntitle=%s\nversion=1.2.3\n[campaign c]\ntitle=C\n", id, id);
    unsigned i;
    for (i = 0; i < WIDE_EPISODES; ++i)
        n += (size_t)sprintf(b + n, "%s%se%03u", i % 100 ? "" : i ? "\n" : "", i % 100 ? "," : "episode=", i);
    b[n++] = '\n';
    for (i = 0; i < WIDE_EPISODES; ++i) n += (size_t)sprintf(b + n, "[episode e%03u]\ntitle=t\nmaps=m%03u ending\n", i, i);
    assert(n <= NX_MODS_FILE_MAX);
    return n;
}
static void memory_bounds(void)
{
    char dir[] = "build/mods/memory-XXXXXX", rel[64];
    char *b = malloc(NX_MODS_FILE_MAX + 1);
    nx_mod_manifest m;
    nx_mod_issue issue;
    nx_mod_set set;
    size_t n, before;
    unsigned i;
    assert(b);
    n = wide_manifest(b, "alpha");
    before = heap_bytes();
    assert(nx_mod_manifest_parse(&m, "alpha", b, n, &issue, NULL, NULL) == NX_MOD_OK);
    assert(m.campaign_count == 1 && m.episode_count == WIDE_EPISODES && m.map_count == WIDE_EPISODES);
    assert(m.episodes[WIDE_EPISODES - 1].map_count == 2 && !strcmp(m.episodes[WIDE_EPISODES - 1].maps[0], "m255"));
    assert(!strcmp(m.episodes[WIDE_EPISODES - 1].maps[1], "ending"));
    assert(heap_bytes() - before < 256 * 1024);
    nx_mod_manifest_free(&m);
    assert(heap_bytes() == before);
    assert(mkdtemp(dir));
    for (i = 0; i < 4; ++i) {
        snprintf(rel, sizeof rel, "w%u", i); folder(dir, rel);
        n = wide_manifest(b, rel);
        snprintf(rel, sizeof rel, "w%u/mod.txt", i); b[n] = 0; write_file(dir, rel, b);
    }
    make_mod(dir, "kept", "[campaign c]\ntitle=C\nepisode=e\n[episode e]\ntitle=E\nmaps=x ending\n");
    folder(dir, "kept/maps"); folder(dir, "kept/maps/map_x");
    make_mod(dir, "spare", "[campaign c]\ntitle=C\nepisode=e\n[episode e]\ntitle=E\nmaps=x ending\n");
    folder(dir, "spare/maps"); folder(dir, "spare/maps/map_x");
    write_file(dir, "active.txt", "format=1\nenabled=kept,w3\n");
    before = heap_bytes();
    assert(nx_mod_discover(&set, dir, 7, NULL, NULL) == NX_MOD_OK && set.count == 6 && set.enabled_count == 1);
    assert(heap_bytes() - before < 6 * 16384);
    for (i = 0; i < 5; ++i) {
        nx_mod_record *r;
        snprintf(rel, sizeof rel, "w%u", i);
        r = record(&set, i < 4 ? rel : "spare");
        assert(r->trimmed == NX_MOD_TRIMMED_CAMPAIGN && !r->enabled && !r->manifest.campaigns && !r->manifest.episodes && !r->manifest.maps);
        assert(!r->manifest.campaign_count && !r->manifest.episode_count && !r->manifest.map_count);
        assert(r->manifest.scope == NX_MOD_CAMPAIGN && r->manifest.version.patch == 3);
        assert(i < 4 ? r->issue.code == NX_MOD_REFERENCE : !r->issue.code);
    }
    assert(record(&set, "w3")->requested && !record(&set, "kept")->trimmed);
    assert(record(&set, "kept")->enabled && record(&set, "kept")->manifest.episodes[0].map_count == 2);
    nx_mod_active_free(&set.active);
    assert(nx_mod_active_parse(&set.active, "format=1\nenabled=kept,spare\n", 28, &issue, NULL, NULL) == NX_MOD_OK);
    assert(nx_mod_resolve(&set, NULL, NULL) == NX_MOD_OK && set.enabled_count == 1);
    assert(record(&set, "spare")->requested && !record(&set, "spare")->enabled);
    assert(record(&set, "spare")->issue.code == NX_MOD_IO && strstr(record(&set, "spare")->issue.text, "discover again"));
    nx_mod_set_free(&set);
    free(b);
    assert(!nftw(dir, remove_one, 16, FTW_DEPTH | FTW_PHYS));
}
#endif
int main(void)
{
    manifest_cases(); config_cases(); sun_rounding();
#ifndef _WIN32
    invalid_conflict_arguments(); misplaced(); linked_settings(); surface_pictures();
    fixture(); base_override(); folder_limit(); map_folder_case(); index_failures(); memory_bounds();
#endif
    puts("mods tests passed");
    return 0;
}
