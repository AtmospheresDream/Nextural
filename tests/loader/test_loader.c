#include "tbl2c.c"

#include "nx_loader.h"
#include "nx_sha256.h"
#include "victims.h"

static int fails, checks;

#define CHECK(c)                                                                  \
    do {                                                                          \
        checks++;                                                                 \
        if (!(c)) {                                                               \
            fails++;                                                              \
            printf("FAIL %s:%d: %s\n", __FILE__, __LINE__, #c);                   \
        }                                                                         \
    } while (0)

#define H64 "e73c2183f18284b54749d29a006073eb9f885ec8447122a88e177f36d22adc10"
#define HEAD "format = 1\nbuild = 7\nexe_sha256 = " H64 "\n"

static int parse(const char *s, size_t len, ttab *t, char *err)
{
    return tbl_parse("x.tbl", s, len, t, err, 256);
}

static void expect_bad(const char *body, int with_head)
{
    char buf[8192], err[256];
    ttab t;
    int n = snprintf(buf, sizeof buf, "%s%s", with_head ? HEAD : "", body);
    int rc = parse(buf, (size_t)n, &t, err);
    checks++;
    if (rc == 0) {
        fails++;
        printf("FAIL: table accepted: %s\n", body);
    } else if (!strstr(err, "x.tbl:")) {
        fails++;
        printf("FAIL: error without location: %s\n", err);
    }
    tbl_free(&t);
}

static void test_parse(void)
{
    static const char good[] =
        "\xEF\xBB\xBF# comment\r\nformat=1\r\nbuild = 7\r\nexe_sha256 = " H64 "\r\n\r\n"
        "  hook = a.b detour 0x10 cdecl 8 5 16 " H64 "\r\n"
        "hook = a.c call 0x20 thiscall 4 - 8 " H64 "\n"
        "\tfield = a.d 0x24 cstr<4096>\n"
        "data = a.e 0x30 vec3f rw 0x10 4 " H64 "\n"
        "gd = s.k_1 0x40 f32 -1.5 2e3 0x10 4 " H64 "\n"
        "site = melee:ebp 0x81 0x51\nsite = melee 0x71\nsite = shot_or_kick:edi 0x61\n"
        "hook = a.f detour 0xFFFFFFF0 custom:eax=a1,ecx=a2 0 5 16 " H64;
    char err[256], big[1100];
    ttab t;
    CHECK(parse(good, sizeof good - 1, &t, err) == 0);
    CHECK(t.build == 7 && t.n == 6 && t.hash[0] == 0xe7 && t.hash[31] == 0x10);
    CHECK(t.nsites == 4 && t.sites[0].addr == 0x51 && t.sites[3].addr == 0x81);
    CHECK(!strcmp(t.sites[1].reg, "edi") && !strcmp(t.sites[2].id, "site.melee") && !t.sites[2].reg[0]);
    CHECK(t.e[0].kind == K_DETOUR && t.e[0].conv == C_CDECL && t.e[0].addr == 0x10 &&
          t.e[0].steal == 5 && t.e[0].check_len == 16 && t.e[0].arg_bytes == 8 &&
          t.e[0].check_addr == 0x10);
    CHECK(t.e[1].kind == K_CALL && t.e[1].conv == C_THISCALL && t.e[1].steal == 0);
    CHECK(t.e[2].kind == K_FIELD && t.e[2].type == T_CSTR && t.e[2].type_len == 4096 &&
          t.e[2].addr == 0x24);
    CHECK(t.e[3].kind == K_DATA && t.e[3].type == T_VEC3F && t.e[3].writable &&
          t.e[3].check_addr == 0x10 && t.e[3].check_len == 4);
    CHECK(t.e[4].kind == K_GD && t.e[4].min == -1.5 && t.e[4].max == 2000.0);
    CHECK(t.e[5].conv == C_CUSTOM && strcmp(t.e[5].custom, "eax=a1,ecx=a2") == 0);
    {
        static const char hooks[] = HEAD "hook = a.b detour 0x10 cdecl 8 5 16 " H64 " call a.c\n"
                                         "hook = a.d call 0x20 thiscall 4 - 8 " H64 " call a.e\n";
        ttab u;
        CHECK(parse(hooks, sizeof hooks - 1, &u, err) == 0 && u.n == 4);
        if (u.n == 4) {
            CHECK(u.e[0].kind == K_DETOUR && u.e[0].steal == 5 && !strcmp(u.e[1].id, "a.c"));
            CHECK(u.e[2].kind == K_CALL && !strcmp(u.e[3].id, "a.e"));
            for (size_t i = 0; i < 4; i += 2) {
                const tent *a = &u.e[i], *b = &u.e[i + 1];
                CHECK(b->kind == K_CALL && !b->steal && a->addr == b->addr && a->conv == b->conv &&
                      a->arg_bytes == b->arg_bytes && a->check_addr == b->check_addr &&
                      a->check_len == b->check_len && !memcmp(a->check, b->check, sizeof a->check));
            }
        }
        tbl_free(&u);
    }
    {
        static const char g[] =
            HEAD "data = a.g 0x34 gstr<16> rw 0x10 4 " H64 "\n";
        ttab u;
        CHECK(parse(g, sizeof g - 1, &u, err) == 0 && u.n == 1 && u.e[0].type == T_GSTR &&
              u.e[0].type_len == 16 && u.e[0].writable);
        tbl_free(&u);
    }
    {
        static const char b[] = HEAD "field = a.b 0x50 u8\n";
        ttab u;
        CHECK(parse(b, sizeof b - 1, &u, err) == 0 && u.n == 1 && u.e[0].type == T_U8 &&
              u.e[0].addr == 0x50);
        tbl_free(&u);
    }
    {
        FILE *f = tmpfile();
        char out[8192];
        size_t n;
        CHECK(f && tbl_emit(f, &t, 1) == 0);
        if (f) {
            rewind(f);
            n = fread(out, 1, sizeof out - 1, f);
            out[n] = 0;
            fclose(f);
            CHECK(strstr(out, "nx_addr_ntables = 1;") != NULL);
            CHECK(strstr(out, "\"eax=a1,ecx=a2\"") != NULL);
            CHECK(strstr(out, "0xfffffff0u") != NULL);
            CHECK(strstr(out, "{0x00000061u, \"shot_or_kick\", \"edi\"}") && strstr(out, "nx_s0, 4}"));
        }
    }
    tbl_free(&t);
    {
        FILE *f = tmpfile();
        CHECK(f && tbl_emit(f, NULL, 0) == 0);
        if (f)
            fclose(f);
    }

    expect_bad("", 0);
    expect_bad("hook = a.b call 0x10 cdecl 4 - 8 " H64 " call a.b\n", 1);
    expect_bad("hook = a.b call 0x10 cdecl 4 - 8 " H64 " call INVALID\n", 1);
    expect_bad("hook = a.b call 0x10 cdecl 4 - 8 " H64 " detour a.c\n", 1);
    expect_bad("field = a.b 0x24 i32 call a.c\n", 1);
    expect_bad("site = hit\n", 1);
    expect_bad("site = hit 12\n", 1);
    expect_bad("site = hit 0x0\n", 1);
    expect_bad("site = hit 0x100000000\n", 1);
    expect_bad("site = hit 0x1 0x2 0x3 0x4 0x5 0x6 0x7 0x8 0x9 0xa 0xb 0xc\n", 1);
    expect_bad("site = hit 0x1 0x01\n", 1);
    expect_bad("site = hit 0x2\nsite = shot:ebx 0x2\n", 1);
    expect_bad("site = hit:eax 0x1\n", 1);
    expect_bad("site = hit: 0x1\n", 1);
    expect_bad("site = :esi 0x1\n", 1);
    expect_bad("site = hit2 0x1\n", 1);
    expect_bad("site = Hit 0x1\n", 1);
    expect_bad("format = 1\nbuild = 7\n", 0);
    expect_bad("format = 2\nbuild = 7\nexe_sha256 = " H64 "\n", 0);
    expect_bad("build = 8\n", 1);
    expect_bad("format = 1\nbuild = 99999999999\nexe_sha256 = " H64 "\n", 0);
    expect_bad("format = 1\nbuild = 7\nexe_sha256 = abc\n", 0);
    expect_bad("format = 1\nbuild = 7\nexe_sha256 = " H64 " x\n", 0);
    expect_bad("format = 1\nbuild = -7\nexe_sha256 = " H64 "\n", 0);
    expect_bad("hook = a.b detour 0x10 cdecl 8 4 16 " H64 "\n", 1);
    expect_bad("hook = a.b detour 0x10 cdecl 8 33 64 " H64 "\n", 1);
    expect_bad("hook = a.b detour 0x10 cdecl 8 6 5 " H64 "\n", 1);
    expect_bad("hook = a.b detour 0x10 cdecl 8 6 4097 " H64 "\n", 1);
    expect_bad("hook = a.b detour 0x10 cdecl 6 6 16 " H64 "\n", 1);
    expect_bad("hook = a.b detour 0x10 cdecl 260 6 16 " H64 "\n", 1);
    expect_bad("hook = a.b detour 0x0 cdecl 8 6 16 " H64 "\n", 1);
    expect_bad("hook = a.b detour 0x123456789 cdecl 8 6 16 " H64 "\n", 1);
    expect_bad("hook = a.b detour 16 cdecl 8 6 16 " H64 "\n", 1);
    expect_bad("hook = a.b detour 0x cdecl 8 6 16 " H64 "\n", 1);
    expect_bad("hook = a.b detour 0xfffffff8 cdecl 8 6 16 " H64 "\n", 1);
    expect_bad("hook = a.b detour 0x10 pascal 8 6 16 " H64 "\n", 1);
    expect_bad("hook = a.b detour 0x10 custom: 8 6 16 " H64 "\n", 1);
    expect_bad("hook = a.b detour 0x10 custom:a!b 8 6 16 " H64 "\n", 1);
    expect_bad("hook = a.b detour 0x10 custom:"
               "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 8 6 16 " H64 "\n",
               1);
    expect_bad("hook = a.b call 0x10 cdecl 8 6 16 " H64 "\n", 1);
    expect_bad("hook = a.b jump 0x10 cdecl 8 6 16 " H64 "\n", 1);
    expect_bad("hook = a.b detour 0x10 cdecl 8 6 16 " H64 " extra\n", 1);
    expect_bad("hook = a.b detour 0x10 cdecl 8 6 16\n", 1);
    expect_bad("hook = a.b detour 0x10 cdecl 8 6 16 " H64 "0\n", 1);
    expect_bad("hook = Fs.open detour 0x10 cdecl 8 6 16 " H64 "\n", 1);
    expect_bad("hook = fs detour 0x10 cdecl 8 6 16 " H64 "\n", 1);
    expect_bad("hook = fs..x detour 0x10 cdecl 8 6 16 " H64 "\n", 1);
    expect_bad("hook = fs. detour 0x10 cdecl 8 6 16 " H64 "\n", 1);
    expect_bad("hook = .fs detour 0x10 cdecl 8 6 16 " H64 "\n", 1);
    expect_bad("hook = a.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb detour 0x10 "
               "cdecl 8 6 16 " H64 "\n",
               1);
    expect_bad("hook = a.b detour 0x10 cdecl 8 6 16 " H64 "\nhook = a.b call 0x10 cdecl 8 - 16 " H64
               "\n",
               1);
    expect_bad("hooks = a.b detour 0x10 cdecl 8 6 16 " H64 "\n", 1);
    expect_bad("[campaign x]\n", 1);
    expect_bad("= 1\n", 1);
    expect_bad("hook\n", 1);
    expect_bad("hook =\n", 1);
    expect_bad("hook = a.b detour 0x10 cdecl 8 6 16 " H64 "\x01\n", 1);
    expect_bad("hook = a.b detour 0x10 cdecl 8 6 16 " H64 "\x80\n", 1);
    expect_bad("hook = a.b detour 0x10 cdecl 8 6 16 " H64 "\rx\n", 1);
    expect_bad("a b c d e f g h i j k l m\n", 1);
    expect_bad("hook = 1 2 3 4 5 6 7 8 9 10 11 12 13\n", 1);
    expect_bad("field = a.d 0x100000 i32\n", 1);
    expect_bad("field = a.d 0x24 cstr<0>\n", 1);
    expect_bad("field = a.d 0x24 cstr<4097>\n", 1);
    expect_bad("field = a.d 0x24 cstr<>\n", 1);
    expect_bad("field = a.d 0x24 cstr<12345678901>\n", 1);
    expect_bad("field = a.d 0x24 gstr<0>\n", 1);
    expect_bad("field = a.d 0x24 gstr<4097>\n", 1);
    expect_bad("field = a.d 0x24 i64\n", 1);
    expect_bad("field = a.d -1 i32\n", 1);
    expect_bad("data = a.e 0x30 i32 w 0x10 4 " H64 "\n", 1);
    expect_bad("data = a.e 0x30 i32 r\n", 1);
    expect_bad("data = a.e 0x30 i32 r 0x0 4 " H64 "\n", 1);
    expect_bad("data = a.e 0x30 i32 r 0xFFFFFFF0 32 " H64 "\n", 1);
    expect_bad("gd = s.k 0x40 f32 5 1 0x10 4 " H64 "\n", 1);
    expect_bad("gd = s.k 0x40 f32 nan 1 0x10 4 " H64 "\n", 1);
    expect_bad("gd = s.k 0x40 f32 1 inf 0x10 4 " H64 "\n", 1);
    expect_bad("gd = s.k 0x40 f32 1 1e999 0x10 4 " H64 "\n", 1);
    expect_bad("gd = s.k 0x40 f32 1x 2 0x10 4 " H64 "\n", 1);
    expect_bad("gd = s.k 0x40 f32 1 2 0x10 4 " H64 "\n", 0);

    {
        char buf[64];
        static const char nul[] = "format = 1\0\nbuild = 7\n";
        CHECK(parse(nul, sizeof nul - 1, &t, err) != 0);
        tbl_free(&t);
        memset(big, 'x', sizeof big);
        memcpy(big, "# ", 2);
        CHECK(parse(big, sizeof big, &t, err) != 0 && strstr(err, "longer") != NULL);
        tbl_free(&t);
        (void)buf;
    }
    {
        size_t cap = TBL_FILE_MAX + 2, n = 0, i;
        char *huge = malloc(cap);
        CHECK(huge != NULL);
        if (huge) {
            memset(huge, '\n', cap);
            CHECK(tbl_parse("x.tbl", huge, cap, &t, err, sizeof err) != 0);
            tbl_free(&t);
            n = (size_t)snprintf(huge, cap, HEAD);
            for (i = 0; i <= TBL_ENTRIES_MAX; i++)
                n += (size_t)snprintf(huge + n, cap - n, "field = f.x%u 0x24 i32\n", (unsigned)i);
            CHECK(tbl_parse("x.tbl", huge, n, &t, err, sizeof err) != 0 && strstr(err, "more than"));
            tbl_free(&t);
            free(huge);
        }
    }
}

static void test_numbers(void)
{
    static const char prov[] = "| `gun.*` | numbers | me | you | 2026-12-27 |\n";
    static const char good[] =
        HEAD "num = gun.a here i8 0x10 1 -1 0x10 16 " H64 "\n"
             "num = gun.a.2 here i32 0x11 0.5 2 0x10 16 " H64 "\n"
             "num = gun.b cell f64 0x15 -1 0 0x10 16 " H64 "\n"
             "num = gun.c live i32 0x80 1 0 0x10 16 " H64 "\n"
             "num = gun.d here f32 0x19 1 0 0x10 16 " H64 "\n"
             "num = gun.e cell f32 0x20 1 0 0x20 4 " H64 "\n";
    static const char other[] = HEAD "field = gun.a 0x18 i32\n";
    static const char outside[] = HEAD "num = guns.a live i32 0x80 1 0 0x10 16 " H64 "\n";
    tprov p;
    ttab t;
    char err[256];
    CHECK(!tbl_prov_load(prov, sizeof prov - 1, &p, err, sizeof err));
    CHECK(!parse(good, sizeof good - 1, &t, err) && !tbl_prov_check(&t, &p, err, sizeof err));
    CHECK(t.n == 6 && t.e[0].kind == NX_K_NUM && t.e[0].type == NX_T_I8 && t.e[0].mode == NX_NUM_HERE &&
          t.e[1].min == 0.5 && t.e[1].max == 2 && t.e[2].mode == NX_NUM_CELL && t.e[3].mode == NX_NUM_LIVE);
    tbl_free(&t);
    CHECK(!parse(other, sizeof other - 1, &t, err) && tbl_prov_check(&t, &p, err, sizeof err));
    tbl_free(&t);
    CHECK(!parse(outside, sizeof outside - 1, &t, err) && tbl_prov_check(&t, &p, err, sizeof err));
    tbl_free(&t);
    tbl_prov_free(&p);
    expect_bad("num = a.b here f64 0x10 1 0 0x10 16 " H64, 1);
    expect_bad("num = a.b cell i32 0x10 1 0 0x10 16 " H64, 1);
    expect_bad("num = a.b live f32 0x10 1 0 0x10 16 " H64, 1);
    expect_bad("num = a.b here i8 0x10 nan 0 0x10 16 " H64, 1);
    expect_bad("num = a.b here i32 0x1d 1 0 0x10 16 " H64, 1);
    expect_bad("num = a.b live i32 0xfffffffe 1 0 0x10 16 " H64, 1);
    expect_bad("num = a.b cell f64 0x12 1 0 0x10 16 " H64 "\n"
               "num = a.c here i8 0x15 1 0 0x10 16 " H64, 1);
    expect_bad("hook = a.a detour 0x10 cdecl 0 5 16 " H64 "\n"
               "num = a.b here i32 0x14 1 0 0x10 16 " H64, 1);
    expect_bad("num = a.b here i32 0x14 1 0 0x10 16 " H64 "\n"
               "hook = a.a detour 0x17 cdecl 0 5 16 " H64, 1);
}

static void test_prov(void)
{
    static const char sites[] = HEAD "site = hit:ebx 0x2\nsite = hit:esi 0x1\n";
    static const char row[] = "| site.hit | n | a | r | d |\n";
    static const char prov[] =
        "# Provenance\n\n| Id | Note | Author | Reviewer | Date |\n|-|-|-|-|-|\n"
        "| `a.b` | n1 | me | you | 2026-12-08 |\n"
        "  | a.c | [open \\| read](n2) | me | you | 2026-12-08 |\r\n"
        "| a.d | n3 | me | | 2026-12-08 |\n"
        "| a.d | n3 | me | | 2026-12-08 | extra |\n"
        "| a.d | [open \\| read](n2) | me | you | |\n"
        "| a.e | n4 | me | you |\n"
        "| a.f | n4 | me | you | 2026 \n"
        "| `aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa` | n | m | y | d |\n";
    static const char tab[] = HEAD "hook = a.b detour 0x10 cdecl 8 6 16 " H64 "\n"
                                   "hook = a.c call 0x10 cdecl 8 - 16 " H64 "\n";
    static const char tab2[] = HEAD "field = a.d 0x24 i32\n";
    static const char tab3[] = HEAD "field = a.f 0x24 i32\n";
    static const char alias[] = HEAD "hook = a.b detour 0x10 cdecl 8 6 16 " H64 " call a.d\n";
    char err[256];
    tprov p;
    ttab t;
    CHECK(tbl_prov_load(prov, sizeof prov - 1, &p, err, sizeof err) == 0);
    CHECK(p.n == 2);
    CHECK(parse(sites, sizeof sites - 1, &t, err) == 0 && tbl_prov_check(&t, &p, err, sizeof err) != 0 &&
          strstr(err, "site.hit has no provenance row"));
    tprov rows;
    CHECK(tbl_prov_load(row, sizeof row - 1, &rows, err, sizeof err) == 0);
    CHECK(tbl_prov_check(&t, &rows, err, sizeof err) == 0);
    tbl_free(&t);
    tbl_prov_free(&rows);
    const nx_addr_site list[] = {{3, "head", ""}, {7, "shot", ""}, {11, "melee", "esi"}};
    nx_addr_table table = {.sites = list, .nsites = 3};
    CHECK(nx_addr_site_at(&table, 3) == list && nx_addr_site_at(&table, 7) == list + 1 &&
          nx_addr_site_at(&table, 11) == list + 2);
    CHECK(!nx_addr_site_at(NULL, 7) && !nx_addr_site_at(&table, 2) && !nx_addr_site_at(&table, 9) &&
          !nx_addr_site_at(&table, 12));
    CHECK(parse(tab, sizeof tab - 1, &t, err) == 0 && tbl_prov_check(&t, &p, err, sizeof err) == 0);
    tbl_free(&t);
    CHECK(parse(alias, sizeof alias - 1, &t, err) == 0 && tbl_prov_check(&t, &p, err, sizeof err) != 0 &&
          strstr(err, "a.d has no provenance row") != NULL);
    tbl_free(&t);
    CHECK(parse(tab2, sizeof tab2 - 1, &t, err) == 0 && tbl_prov_check(&t, &p, err, sizeof err) != 0 &&
          strstr(err, "a.d has no provenance row") != NULL);
    tbl_free(&t);
    CHECK(parse(tab3, sizeof tab3 - 1, &t, err) == 0 && tbl_prov_check(&t, &p, err, sizeof err) != 0);
    tbl_free(&t);
    tbl_prov_free(&p);
    CHECK(tbl_prov_load("", 0, &p, err, sizeof err) == 0 && p.n == 0);
    tbl_prov_free(&p);
}

static int fake_hash(uint32_t addr, uint32_t len, uint8_t out[32])
{
    if (addr < NX_VICTIM_BASE || (uint64_t)addr + len > (uint64_t)NX_VICTIM_BASE + NX_VICTIM_SIZE)
        return -1;
    nx_sha256(nx_victims + (addr - NX_VICTIM_BASE), len, out);
    return 0;
}

static void exe_hash(char tag, uint8_t out[32])
{
    nx_sha256_ctx c;
    nx_sha256_init(&c);
    nx_sha256_update(&c, nx_victims, NX_VICTIM_SIZE);
    nx_sha256_update(&c, &tag, 1);
    nx_sha256_final(&c, out);
}

static void test_tables(void)
{
    uint8_t h[32], ok[64];
    const nx_addr_table *a, *b, *c, *d;
    size_t i;
    long k;
    CHECK(nx_addr_ntables == 4);
    exe_hash('A', h);
    a = nx_addr_find(nx_addr_tables, nx_addr_ntables, h);
    exe_hash('B', h);
    b = nx_addr_find(nx_addr_tables, nx_addr_ntables, h);
    exe_hash('C', h);
    c = nx_addr_find(nx_addr_tables, nx_addr_ntables, h);
    exe_hash('D', h);
    d = nx_addr_find(nx_addr_tables, nx_addr_ntables, h);
    exe_hash('Z', h);
    CHECK(nx_addr_find(nx_addr_tables, nx_addr_ntables, h) == NULL);
    CHECK(a && b && c && d);
    if (!a || !b || !c || !d)
        return;
    CHECK(a->build == 9001 && b->build == 9002 && c->build == 9003 && d->build == 9004 &&
          a->n <= sizeof ok);
    k = nx_addr_index(a, "fs.open_read");
    CHECK(k == 0 && a->entries[0].kind == NX_K_DETOUR && a->entries[0].conv == NX_CONV_CDECL &&
          a->entries[0].addr == NX_VICTIM_BASE && a->entries[0].steal == 6);
    CHECK(nx_addr_index(a, "nope.x") < 0 && nx_addr_index(NULL, "fs.open_read") < 0);
    k = nx_addr_index(a, "t.custom");
    CHECK(k >= 0 && a->entries[k].conv == NX_CONV_CUSTOM && strcmp(a->entries[k].custom, "a1=ecx") == 0);
    CHECK(nx_addr_verify(a, fake_hash, ok) == 1);
    for (i = 0; i < a->n; i++)
        CHECK(ok[i] == (strcmp(a->entries[i].id, "t.unverified") != 0));
    CHECK(nx_addr_core_ok(a, ok) && nx_addr_menu_ok(a, ok));
    const char *const menu[] = {"menu.frame", "menu.button", "menu.open", "menu.page"};
    for (size_t j = 0; j < sizeof menu / sizeof menu[0]; ++j) {
        long row = nx_addr_index(a, menu[j]);
        CHECK(row >= 0);
        if (row >= 0) {
            ok[row] = 0;
            CHECK(!nx_addr_menu_ok(a, ok));
            ok[row] = 1;
        }
    }
    CHECK(nx_addr_verify(b, fake_hash, ok) == 2);
    CHECK(!nx_addr_core_ok(b, ok) && nx_addr_menu_ok(b, ok));
    CHECK(nx_addr_verify(c, fake_hash, ok) == 2);
    CHECK(nx_addr_core_ok(c, ok) && !nx_addr_menu_ok(c, ok));
    CHECK(nx_addr_verify(d, fake_hash, ok) == 2);
    CHECK(nx_addr_core_ok(d, ok) && nx_addr_menu_ok(d, ok));
    k = nx_addr_index(a, "t.open_str28");
    CHECK(k >= 0 && a->entries[k].conv == NX_CONV_CUSTOM && a->entries[k].steal == 6 &&
          strcmp(a->entries[k].custom, NX_CUSTOM_STR28) == 0);
    memset(ok, 1, sizeof ok);
    ok[nx_addr_index(a, "fs.open_read")] = 0;
    CHECK(!nx_addr_core_ok(a, ok));
    memset(ok, 1, sizeof ok);
    ok[nx_addr_index(a, "crt.free")] = 0;
    CHECK(!nx_addr_core_ok(a, ok));
}

static void test_core_fallback(void)
{
    static const char *const ids[] = {"save.path",     "map.load_begin", "crt.malloc",   "crt.free",
                                      "fs.load_image", "fs.load_model",  "fs.load_skeleton",
                                      "fs.load_anim",  "fs.load_sound",  "fs.load_music",
                                      "fs.load_script", "fs.load_map_file"};
    nx_addr_entry e[12];
    nx_addr_table t;
    uint8_t ok[12];
    size_t i;
    memset(e, 0, sizeof e);
    for (i = 0; i < 12; i++) {
        e[i].id = ids[i];
        e[i].kind = NX_K_CALL;
        e[i].addr = e[i].check_addr = NX_VICTIM_BASE;
        e[i].check_len = 16;
        nx_sha256(nx_victims, 16, e[i].check);
    }
    e[11].check_addr = NX_VICTIM_BASE + NX_VICTIM_SIZE;
    memset(&t, 0, sizeof t);
    t.entries = e;
    t.n = 12;
    CHECK(nx_addr_verify(&t, fake_hash, ok) == 1);
    CHECK(!nx_addr_core_ok(&t, ok));
    e[11].check_addr = NX_VICTIM_BASE;
    CHECK(nx_addr_verify(&t, fake_hash, ok) == 0);
    CHECK(nx_addr_core_ok(&t, ok) && !nx_addr_menu_ok(&t, ok));
    e[0].check_len = 0;
    CHECK(nx_addr_verify(&t, fake_hash, ok) == 1 && !ok[0]);
    e[0].check_len = 5000;
    CHECK(nx_addr_verify(&t, fake_hash, ok) == 1 && !ok[0]);
    e[0].check_len = 16;
    e[0].check_addr = 0xFFFFFFF8u;
    CHECK(nx_addr_verify(&t, fake_hash, ok) == 1 && !ok[0]);
}

static void test_decide(void)
{
    nx_reason r;
    CHECK(nx_decide_early(1, 1, 1, 1, 1, &r) == NX_MODE_VANILLA && r == NX_R_NOMODS);
    CHECK(nx_decide_early(1, 0, 0, 0, 0, &r) == NX_MODE_VANILLA && r == NX_R_NOMODS);
    CHECK(nx_decide_early(0, 0, 1, 1, 1, &r) == NX_MODE_VANILLA && r == NX_R_UNKNOWN_BUILD);
    CHECK(nx_decide_early(0, 1, 0, 1, 1, &r) == NX_MODE_VANILLA && r == NX_R_MENU_HOOKS);
    CHECK(nx_decide_early(0, 1, 1, 1, 0, &r) == NX_MODE_MENU_ONLY && r == NX_R_SAFE_MODE);
    CHECK(nx_decide_early(0, 1, 1, 0, 0, &r) == NX_MODE_MENU_ONLY && r == NX_R_CORE_HOOKS);
    CHECK(nx_decide_early(0, 1, 1, 0, 1, &r) == -1 && r == NX_R_CONTINUE);
    CHECK(nx_decide_late(0, 1, &r) == NX_MODE_MENU_ONLY && r == NX_R_NO_MODS);
    CHECK(nx_decide_late(3, 0, &r) == NX_MODE_MENU_ONLY && r == NX_R_LOCK_FAILED);
    CHECK(nx_decide_late(1, 1, &r) == NX_MODE_MODDED && r == NX_R_MODS_ACTIVE);
    CHECK(strcmp(nx_mode_name(NX_MODE_MENU_ONLY), "menu-only") == 0);
    CHECK(strcmp(nx_reason_text(NX_R_UNKNOWN_BUILD), "unknown game build") == 0);
}

static void test_proxy(void)
{
    char s[NX_ACH_NAME_MAX + 1], long_name[200];
    int e;
    for (e = 0; e < NX_EXP_COUNT; e++)
        CHECK(nx_proxy_forwards((nx_export)e, 0));
    CHECK(nx_proxy_forwards(NX_EXP_START, 1) && nx_proxy_forwards(NX_EXP_STOP, 1));
    CHECK(!nx_proxy_forwards(NX_EXP_ACH, 1) && !nx_proxy_forwards(NX_EXP_DELACH, 1) &&
          !nx_proxy_forwards(NX_EXP_RESET, 1));
    CHECK(!nx_proxy_forwards(NX_EXP_COUNT, 0));
    nx_sanitize_name(NULL, s);
    CHECK(strcmp(s, "(null)") == 0);
    nx_sanitize_name("ACH_\x01\n\x7f\xc3\xa9ok", s);
    CHECK(strcmp(s, "ACH_?????ok") == 0);
    memset(long_name, 'a', sizeof long_name - 1);
    long_name[sizeof long_name - 1] = 0;
    nx_sanitize_name(long_name, s);
    CHECK(strlen(s) == NX_ACH_NAME_MAX);
}

static int cmdline(const char *s, int (*check)(const uint16_t *))
{
    uint16_t w[256];
    size_t i;
    for (i = 0; s[i] && i < 255; i++)
        w[i] = (uint16_t)(unsigned char)s[i];
    w[i] = 0;
    return check(w);
}

static int cl(const char *s)
{
    return cmdline(s, nx_cmdline_has_nomods);
}

static void test_cmdline(void)
{
    CHECK(cl("game.exe -nomods"));
    CHECK(cl("\"C:\\a b\\game.exe\"   -NoMods  -x"));
    CHECK(cl("g.exe\t\"-nomods\""));
    CHECK(!cl("g.exe"));
    CHECK(!cl("-nomods"));
    CHECK(!cl("\"C:\\x -nomods\\g.exe\""));
    CHECK(!cl("g.exe -nomodsx"));
    CHECK(!cl("g.exe -nomod"));
    CHECK(!cl("g.exe --nomods"));
    CHECK(!cl(""));
    CHECK(!nx_cmdline_has_nomods(NULL));
    CHECK(cmdline("game.exe -FULLWORLD", nx_cmdline_fullworld));
    CHECK(!cmdline("game.exe -fullworldx", nx_cmdline_fullworld));
    CHECK(!cmdline("game.exe -nomods", nx_cmdline_fullworld));
}

static void test_binds(void)
{
    nx_addr_entry e;
    const char *why;
    memset(&e, 0, sizeof e);
    e.kind = NX_K_DETOUR;
    e.conv = NX_CONV_THISCALL;
    e.addr = e.check_addr = 0x1000;
    e.steal = 6;
    e.check_len = 16;
    e.arg_bytes = 12;
    CHECK(nx_bind_check(&e, NX_CONV_THISCALL, NULL, &why) && why == NULL);
    CHECK(!nx_bind_check(&e, NX_CONV_CDECL, NULL, &why) && why);
    CHECK(nx_bind_check(&e, NX_CONV_NOTIFY, NULL, &why));
    CHECK(nx_bind_check(&e, NX_CONV_NOOP, NULL, &why) && nx_noop_pop(&e) == 8);
    e.conv = NX_CONV_STDCALL;
    CHECK(nx_noop_pop(&e) == 12);
    e.conv = NX_CONV_CDECL;
    CHECK(nx_noop_pop(&e) == 0);
    e.conv = NX_CONV_FASTCALL;
    CHECK(nx_noop_pop(&e) == 4);
    e.arg_bytes = 4;
    CHECK(nx_noop_pop(&e) == 0);
    e.arg_bytes = 6;
    CHECK(nx_noop_pop(&e) == -1);
    e.arg_bytes = 0;
    e.conv = NX_CONV_THISCALL;
    CHECK(nx_noop_pop(&e) == -1 && !nx_bind_check(&e, NX_CONV_NOOP, NULL, &why));
    e.conv = NX_CONV_CUSTOM;
    e.custom = "eax=a1";
    CHECK(!nx_bind_check(&e, NX_CONV_NOOP, NULL, &why));
    CHECK(nx_bind_check(&e, NX_CONV_NOTIFY, NULL, &why));
    CHECK(!nx_bind_check(&e, NX_CONV_CUSTOM, NULL, &why));
    CHECK(!nx_bind_check(&e, NX_CONV_CUSTOM, "eax=a2", &why));
    CHECK(!nx_bind_check(&e, NX_CONV_CUSTOM, "eax=a1", &why) && strstr(why, "hand-written"));
    e.custom = NX_CUSTOM_STR28;
    CHECK(!nx_bind_check(&e, NX_CONV_CUSTOM, "eax=a1", &why) && strstr(why, "differs"));
    CHECK(nx_bind_check(&e, NX_CONV_CUSTOM, NX_CUSTOM_STR28, &why));
    CHECK(nx_custom_known(NX_CUSTOM_STR28) && !nx_custom_known("ecx=size_out") && !nx_custom_known(NULL));
    CHECK(!nx_bind_check(&e, NX_CONV_CDECL, NULL, &why));
    e.conv = NX_CONV_CDECL;
    e.steal = 4;
    CHECK(!nx_bind_check(&e, NX_CONV_CDECL, NULL, &why));
    e.steal = 6;
    e.check_len = 5;
    CHECK(!nx_bind_check(&e, NX_CONV_CDECL, NULL, &why));
    e.check_len = 16;
    e.check_addr = 0x2000;
    CHECK(!nx_bind_check(&e, NX_CONV_NOTIFY, NULL, &why));
    e.check_addr = 0x1000;
    e.kind = NX_K_CALL;
    CHECK(!nx_bind_check(&e, NX_CONV_NOTIFY, NULL, &why));
    CHECK(nx_bind_allowed(NX_MODE_MODDED, "fs.open_read"));
    CHECK(nx_bind_allowed(NX_MODE_MENU_ONLY, "menu.frame"));
    CHECK(nx_bind_allowed(NX_MODE_MENU_ONLY, "save.path"));
    CHECK(nx_bind_allowed(NX_MODE_MENU_ONLY, "save.written"));
    CHECK(nx_bind_allowed(NX_MODE_MENU_ONLY, "input.text"));
    CHECK(!nx_bind_allowed(NX_MODE_MENU_ONLY, "save.loaded"));
    CHECK(!nx_bind_allowed(NX_MODE_VANILLA, "save.written"));
    CHECK(!nx_bind_allowed(NX_MODE_MENU_ONLY, "frame.menu_tick"));
    CHECK(!nx_bind_allowed(NX_MODE_MENU_ONLY, "menux.frame"));
    CHECK(!nx_bind_allowed(NX_MODE_VANILLA, "menu.frame"));
    CHECK(!nx_bind_allowed(NX_MODE_VANILLA, "input.text"));
}

static void test_calls(void)
{
    nx_addr_entry e;
    const char *why;
    memset(&e, 0, sizeof e);
    e.kind = NX_K_CALL;
    e.conv = NX_CONV_FASTCALL;
    e.arg_bytes = 12;
    CHECK(nx_call_check(&e, 3, &why) && nx_call_regs(NX_CONV_FASTCALL, 3) == 2);
    CHECK(!nx_call_check(&e, 2, &why) && !nx_call_check(&e, 4, &why));
    CHECK(!nx_call_check(&e, 0x40000003u, &why));
    CHECK(nx_call_regs(NX_CONV_FASTCALL, 1) == 1 && nx_call_regs(NX_CONV_THISCALL, 3) == 1);
    CHECK(nx_call_regs(NX_CONV_THISCALL, 0) == 0 && nx_call_regs(NX_CONV_CDECL, 3) == 0 &&
          nx_call_regs(NX_CONV_STDCALL, 3) == 0);
    e.conv = NX_CONV_THISCALL;
    e.arg_bytes = 0;
    CHECK(!nx_call_check(&e, 0, &why));
    e.conv = NX_CONV_CUSTOM;
    e.arg_bytes = 4;
    CHECK(!nx_call_check(&e, 1, &why) && strstr(why, "custom"));
    e.conv = NX_CONV_NOTIFY;
    CHECK(!nx_call_check(&e, 1, &why));
    e.conv = NX_CONV_CDECL;
    e.kind = NX_K_DETOUR;
    CHECK(!nx_call_check(&e, 1, &why));
}

static void put32le(uint8_t *p, uint32_t v)
{
    p[0] = (uint8_t)v;
    p[1] = (uint8_t)(v >> 8);
    p[2] = (uint8_t)(v >> 16);
    p[3] = (uint8_t)(v >> 24);
}

static void test_gstr(void)
{
    uint8_t o[NX_GSTR_SIZE];
    uint32_t len, heap;
    memset(o, 0, sizeof o);
    memcpy(o + 4, "data/a.txt", 10);
    put32le(o + 20, 10);
    put32le(o + 24, 15);
    CHECK(nx_gstr_view(o, &len, &heap) == 0 && len == 10 && heap == 0);
    put32le(o + 20, 15);
    CHECK(nx_gstr_view(o, &len, &heap) == 0 && len == 15);
    put32le(o + 20, 16);
    CHECK(nx_gstr_view(o, &len, &heap) == -1 && len == 0);
    put32le(o + 24, 14);
    put32le(o + 20, 3);
    CHECK(nx_gstr_view(o, &len, &heap) == -1);
    put32le(o + 4, 0x10000000u);
    put32le(o + 20, 40);
    put32le(o + 24, 47);
    CHECK(nx_gstr_view(o, &len, &heap) == 1 && len == 40 && heap == 0x10000000u);
    put32le(o + 20, 48);
    CHECK(nx_gstr_view(o, &len, &heap) == -1);
    put32le(o + 4, 0);
    put32le(o + 20, 20);
    CHECK(nx_gstr_view(o, &len, &heap) == -1);
    put32le(o + 4, 0xFFFFFFF0u);
    put32le(o + 20, 0xFFFFFF00u);
    put32le(o + 24, 0xFFFFFFFFu);
    CHECK(nx_gstr_view(o, &len, &heap) == -1);
    put32le(o + 4, 0xFFFFFFF0u);
    put32le(o + 20, 15);
    CHECK(nx_gstr_view(o, &len, &heap) == 1 && len == 15);
    put32le(o + 20, 16);
    CHECK(nx_gstr_view(o, &len, &heap) == -1);
}

int main(void)
{
    test_parse();
    test_numbers();
    test_prov();
    test_tables();
    test_core_fallback();
    test_decide();
    test_proxy();
    test_cmdline();
    test_binds();
    test_calls();
    test_gstr();
    printf("loader tests: %d checks, %d failures\n", checks, fails);
    return fails ? 1 : 0;
}
