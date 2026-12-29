#include "nx_call.h"
#include "nx_proof.h"
#include "nx_signin.h"
#include "nx_sha256.h"
#include "vectors.h"

#include <stdio.h>
#include <string.h>

static int failed;
static uint8_t disk[NX_LINK_FILE];
static int on_disk, disk_full, read_only, saves;
static uint64_t clock_ms;

static struct {
    nx_call_kind kind;
    uint8_t body[NX_CALL_BODY_MAX];
    size_t len;
    int status, starts, calls;
    uint8_t answer[42];
    size_t answer_len;
} net = {.starts = 1};

#define CHECK(x) (void)((x) || (printf("FAIL %s:%d %s\n", __FILE__, __LINE__, #x), ++failed))

uint64_t __wrap_nx_net_now_ms(void);
uint64_t __wrap_nx_net_now_ms(void) { return clock_ms; }

int nx_link_load(uint8_t file[NX_LINK_FILE])
{
    memcpy(file, disk, sizeof disk);
    return on_disk;
}

int nx_link_save(const uint8_t *file)
{
    ++saves;
    if (read_only || (file && disk_full))
        return 0;
    on_disk = file != NULL;
    if (on_disk)
        memcpy(disk, file, sizeof disk);
    else
        memset(disk, 0, sizeof disk);
    return 1;
}

int nx_call_start(nx_call_lane lane, nx_call_kind kind, const void *body, size_t len)
{
    CHECK(lane == NX_LANE_ACCOUNT && !net.kind && len <= sizeof net.body);
    if (net.starts <= 0)
        return net.starts;
    net.kind = kind;
    net.len = len;
    net.status = 0;
    ++net.calls;
    memcpy(net.body, body, len);
    return 1;
}

int nx_call_look(nx_call_lane lane, uint8_t answer[NX_CALL_ANSWER_MAX], size_t *len)
{
    CHECK(lane == NX_LANE_ACCOUNT && net.kind);
    if (net.status)
        net.kind = NX_CALL_NONE;
    memcpy(answer, net.answer, net.answer_len);
    *len = net.answer_len;
    return net.status;
}

static struct {
    int broken, starts, stops, state;
    const char *text;
} sign;

int nx_sign_start(void)
{
    ++sign.starts;
    return sign.broken > 1 ? -1 : !sign.broken;
}

int nx_sign_look(char text[NX_SIGN_TEXT])
{
    strcpy(text, sign.text);
    return sign.state;
}

void nx_sign_stop(void) { ++sign.stops; }

static void person(const char *name, int records)
{
    memset(net.answer, 0, sizeof net.answer);
    memset(net.answer, 7, NX_PLAYER_LEN);
    net.answer[16] = (uint8_t)strlen(name);
    memcpy(net.answer + 17, name, strlen(name));
    net.answer[41] = (uint8_t)records;
}

static int answered(nx_call_kind kind, int status, size_t len)
{
    nx_link_poll();
    if (net.kind != kind)
        return 0;
    net.status = status;
    net.answer_len = len;
    nx_link_poll();
    return !net.kind;
}

static int says(const char *part) { return strstr(nx_link_line(), part) != NULL; }

static void proofs(void)
{
    static const struct {
        int at, change;
    } changes[] = {{0, 1}, {4, 1}, {5, 1}, {20, 0x80}, {21, 1}, {22, 1}, {25, 'x'}, {45, 1}, {46, 1}, {77, 1}, {109, 0x40}};
    uint8_t proof[NX_PROOF_LEN], bind[NX_BIND_LEN], other[NX_BIND_LEN], nonce[16], key[16], pub[32];
    nx_player who = {{0}, "untouched"};
    uint64_t end = V_STATEMENT[1] | (uint64_t)V_STATEMENT[2] << 8 | (uint64_t)V_STATEMENT[3] << 16 | (uint64_t)V_STATEMENT[4] << 24;
    nx_proof_bind(V_KEY, 2, V_NONCE, V_GUEST_PUBLIC, bind);
    CHECK(!memcmp(bind, V_BIND_GUEST, sizeof bind));
    nx_proof_bind(V_KEY, 1, V_NONCE, V_HOST_PUBLIC, other);
    CHECK(!memcmp(other, V_BIND_HOST, sizeof other));
    CHECK(!nx_proof_check(V_STATEMENT, other, end, &who) && !strcmp(who.name, "untouched"));
    CHECK(nx_proof_check(V_STATEMENT, bind, end - 86400, &who) && !strcmp(who.name, "Kim"));
    CHECK(who.id[0] == 0x70 && who.id[15] == 0x7f);
    CHECK(nx_proof_check(V_STATEMENT, bind, end + 86400, &who) && !nx_proof_check(V_STATEMENT, bind, end + 86401, &who));
    CHECK(nx_proof_check(V_STATEMENT, bind, end - 2 * 86400, &who) && !nx_proof_check(V_STATEMENT, bind, end - 2 * 86400 - 1, &who));
    CHECK(!nx_proof_check(V_STATEMENT, bind, 0, &who) && !nx_proof_check(V_STATEMENT, bind, UINT64_MAX - 5, &who));
    for (size_t i = 0; i < sizeof changes / sizeof *changes; ++i) {
        memcpy(proof, V_STATEMENT, sizeof proof);
        proof[changes[i].at] ^= (uint8_t)changes[i].change;
        CHECK(!nx_proof_check(proof, bind, end, &who));
    }
    for (int i = 0; i < 16; ++i) {
        memcpy(nonce, V_NONCE, 16);
        memcpy(key, V_KEY, 16);
        memcpy(pub, V_GUEST_PUBLIC, 32);
        pub[2 * i] ^= 1;
        nonce[i] ^= 1;
        nx_proof_bind(V_KEY, 2, nonce, V_GUEST_PUBLIC, other);
        CHECK(!nx_proof_check(V_STATEMENT, other, end, &who));
        key[i] ^= 1;
        nx_proof_bind(key, 2, V_NONCE, V_GUEST_PUBLIC, other);
        CHECK(!nx_proof_check(V_STATEMENT, other, end, &who));
        nx_proof_bind(V_KEY, 2, V_NONCE, pub, other);
        CHECK(!nx_proof_check(V_STATEMENT, other, end, &who));
    }
}

static void names(void)
{
    static const char *const bad[] = {"", " a", "a ", "a\nb", "a\x7f", "a\xe9"};
    uint8_t in[NX_PLAYER_LEN + 25] = {0};
    nx_player who;
    for (size_t i = 0; i < sizeof bad / sizeof *bad; ++i) {
        memset(in, 0, sizeof in);
        in[16] = (uint8_t)strlen(bad[i]);
        memcpy(in + 17, bad[i], strlen(bad[i]));
        CHECK(!nx_player_read(in, &who));
    }
    memset(in, 'a', sizeof in);
    in[16] = 24;
    CHECK(nx_player_read(in, &who) && strlen(who.name) == 24);
    in[16] = 23;
    CHECK(!nx_player_read(in, &who));
    in[16] = 25;
    CHECK(!nx_player_read(in, &who));
}

static void linking(void)
{
    static const char *const wrong[] = {"", "K7QM2XR", "K7QM2XRAA", "K7QM2XRU", "K7QM_2XR", "K7QM2XR\xc3"};
    uint8_t hash[32], token[32], first[32];
    nx_link_poll();
    CHECK(!nx_link_linked() && !nx_link_player() && !nx_link_token(token) && !net.calls && !saves);
    nx_link_refresh();
    nx_record_floor(5);
    nx_link_poll();
    CHECK(!net.calls);
    for (size_t i = 0; i < sizeof wrong / sizeof *wrong; ++i)
        CHECK(!nx_link_begin(wrong[i]));

    CHECK(nx_link_begin("k7qm-2xro"));
    nx_link_poll();
    CHECK(net.kind == NX_CALL_LINK && net.len == 40 && !memcmp(net.body, "K7QM2XR0", 8));
    memcpy(first, net.body + 8, 32);
    CHECK(nx_link_begin("00000000") && !nx_link_linked() && !on_disk);
    CHECK(answered(NX_CALL_LINK, 404, 0) && says("wrong or too old") && !nx_link_linked());
    static const struct {
        int status;
        const char *line;
    } answers[] = {{409, "Five games"}, {429, "Too many"}, {503, "does not answer"}, {NX_CALL_NO_WAY, "does not answer"}, {NX_CALL_BAD, "does not answer"}, {200, "does not answer"}};
    for (size_t i = 0; i < sizeof answers / sizeof *answers; ++i) {
        CHECK(nx_link_begin("K7QM2XR0") && answered(NX_CALL_LINK, answers[i].status, 0) && says(answers[i].line));
        CHECK(!memcmp(first, net.body + 8, 32) && !nx_link_linked() && !on_disk);
    }
    person("Olive The Dog", 0);
    CHECK(nx_link_begin("K7QM2XR0") && answered(NX_CALL_LINK, 200, 42) && says("is linked"));
    CHECK(nx_link_linked() && !strcmp(nx_link_player()->name, "Olive The Dog") && !nx_link_records() && on_disk);
    CHECK(nx_link_token(token));
    nx_sha256(token, 32, hash);
    CHECK(!memcmp(hash, first, 32) && !memcmp(token, disk, 32));
    CHECK(!strcmp(nx_link_mark(), "2XR0") && !memcmp(disk + sizeof disk - NX_LINK_MARK, "2XR0", NX_LINK_MARK));
}

static void records(void)
{
    int calls;
    uint8_t token[32];
    CHECK(answered(NX_CALL_WHO, 503, 0));
    for (int i = 0; i < 2; ++i) {
        calls = net.calls;
        CHECK(nx_link_token(token));
        nx_link_poll();
        CHECK(net.calls == calls);
        clock_ms += 15000;
        CHECK(answered(NX_CALL_WHO, 200, 42) && nx_link_token(token));
        clock_ms += 599000;
        CHECK(nx_link_token(token));
        nx_link_poll();
        CHECK(!net.kind);
        clock_ms += 1000;
    }
    nx_link_refresh();
    CHECK(answered(NX_CALL_WHO, 200, 41) && says("does not answer"));
    CHECK(nx_link_token(token));
    clock_ms += 15000;
    CHECK(answered(NX_CALL_WHO, 200, 42) && !*nx_link_line());
    calls = net.calls;
    nx_record_floor(3);
    nx_record_campaign("outposts");
    nx_record_together();
    nx_link_poll();
    CHECK(net.calls == calls);

    person("Olive", 1);
    nx_link_refresh();
    CHECK(answered(NX_CALL_WHO, 200, 42) && nx_link_records() && !strcmp(nx_link_player()->name, "Olive") && !strcmp(nx_link_line(), ""));
    CHECK(!strcmp(nx_link_mark(), "2XR0") && !memcmp(disk + sizeof disk - NX_LINK_MARK, "2XR0", NX_LINK_MARK));
    nx_record_floor(3);
    nx_record_floor(2);
    nx_record_floor(7);
    CHECK(answered(NX_CALL_RECORD, NX_CALL_NO_WAY, 0) && net.len == 72 && net.body[32] == 1 && net.body[36] == 7);
    CHECK(!memcmp(net.body + 40, "bottomless\0\0", 12) && !memcmp(net.body, disk, 32));
    nx_link_poll();
    CHECK(!net.kind);
    nx_record_floor(1);
    CHECK(answered(NX_CALL_RECORD, 204, 0) && net.body[36] == 7);
    nx_record_floor(6);
    nx_link_poll();
    CHECK(!net.kind);
    nx_record_floor(300);
    nx_link_poll();
    CHECK(net.kind == NX_CALL_RECORD && net.body[36] == 44 && net.body[37] == 1);
    nx_record_floor(300);
    nx_record_floor(100001);
    CHECK(answered(NX_CALL_RECORD, 204, 0));
    nx_link_poll();
    CHECK(!net.kind);

    for (int i = 0; i < 20; ++i)
        nx_record_campaign("0123456789012345678901234567890_");
    nx_record_campaign("");
    nx_record_campaign("0123456789012345678901234567890_x");
    for (int i = 0; i < 8; ++i)
        CHECK(answered(NX_CALL_RECORD, 204, 0) && net.body[32] == 2 && net.body[36] == 1 && net.body[71] == '_');
    nx_link_poll();
    CHECK(!net.kind);

    nx_record_floor(500);
    CHECK(answered(NX_CALL_RECORD, 409, 0) && !nx_link_records() && !disk[NX_LINK_FILE - NX_LINK_MARK - 1] && nx_link_linked());
    nx_link_refresh();
    CHECK(answered(NX_CALL_WHO, 200, 42) && nx_link_records());
    nx_record_floor(301);
    CHECK(answered(NX_CALL_RECORD, 204, 0) && net.body[36] == 45 && net.body[37] == 1);

    person("Olive", 0);
    nx_link_refresh();
    nx_link_poll();
    nx_record_floor(400);
    nx_record_campaign("outposts");
    CHECK(answered(NX_CALL_WHO, 200, 42) && !nx_link_records());
    calls = net.calls;
    nx_link_poll();
    CHECK(net.calls == calls);
    person("Olive", 1);
    nx_link_refresh();
    CHECK(answered(NX_CALL_WHO, 200, 42) && nx_link_records());
    nx_record_floor(302);
    CHECK(answered(NX_CALL_RECORD, 204, 0) && net.body[32] == 1 && net.body[36] == 46 && net.body[37] == 1);

    nx_record_together();
    nx_record_campaign("outposts");
    disk_full = 1;
    CHECK(answered(NX_CALL_RECORD, 409, 0) && !nx_link_records() && nx_link_linked() && says("cannot save"));
    nx_link_poll();
    CHECK(!net.kind);
    disk_full = 0;
    person("Olive", 0);
    nx_link_refresh();
    CHECK(answered(NX_CALL_WHO, 200, 42) && !disk[NX_LINK_FILE - NX_LINK_MARK - 1] && !*nx_link_line());
}

static void endings(void)
{
    uint8_t token[32], was[32];
    memcpy(was, disk, 32);
    nx_link_end();
    CHECK(!nx_link_linked() && !on_disk && !nx_link_token(token));
    CHECK(answered(NX_CALL_END, 503, 0) && !memcmp(net.body, was, 32) && says("End it there too"));

    person("Kim", 1);
    CHECK(nx_link_begin("00000000") && answered(NX_CALL_LINK, 200, 42) && nx_link_linked() && memcmp(was, disk, 32));
    nx_record_together();
    nx_link_refused();
    nx_link_poll();
    CHECK(!nx_link_linked() && !on_disk && says("has ended") && !net.kind);

    CHECK(nx_link_begin("00000000") && answered(NX_CALL_LINK, 200, 42) && nx_link_token(token));
    clock_ms += 15000;
    CHECK(answered(NX_CALL_WHO, 403, 0) && nx_link_linked() && on_disk && says("does not answer"));
    nx_link_refresh();
    CHECK(answered(NX_CALL_WHO, 200, 42) && nx_link_records());
    nx_record_together();
    CHECK(answered(NX_CALL_RECORD, 403, 0) && nx_link_linked() && on_disk && nx_link_records());
    nx_link_refresh();
    CHECK(answered(NX_CALL_WHO, 410, 0) && !nx_link_linked() && !on_disk && says("has ended"));

    CHECK(nx_link_begin("00000000") && answered(NX_CALL_LINK, 200, 42) && nx_link_linked());
    nx_link_end();
    CHECK(answered(NX_CALL_END, 403, 0) && says("End it there too"));
    CHECK(nx_link_begin("00000000") && answered(NX_CALL_LINK, 200, 42) && nx_link_linked());
    nx_link_end();
    CHECK(answered(NX_CALL_END, 410, 0) && says("no longer linked") && !says("End it there too"));

    CHECK(nx_link_begin("00000000") && answered(NX_CALL_LINK, 200, 42) && on_disk);
    read_only = 1;
    nx_link_end();
    CHECK(answered(NX_CALL_END, NX_CALL_NO_WAY, 0) && !nx_link_linked() && on_disk);
    nx_link_refresh();
    CHECK(says("still saved") && says("nextural.dev/account"));
    read_only = 0;
    nx_link_refresh();
    CHECK(!on_disk && !says("still saved"));

    CHECK(nx_link_begin("00000000") && answered(NX_CALL_LINK, 200, 42) && on_disk);
    read_only = 1;
    nx_link_end();
    CHECK(answered(NX_CALL_END, 204, 0) && says("site ended") && says("still saved"));
    nx_link_refresh();
    CHECK(says("still saved") && on_disk && !nx_link_linked());
    read_only = 0;
    nx_link_refresh();
    uint8_t restart[NX_LINK_FILE];
    CHECK(!nx_link_load(restart) && !says("still saved"));

    disk_full = 1;
    CHECK(nx_link_begin("00000000") && answered(NX_CALL_LINK, 200, 42) && nx_link_linked() && says("until you quit"));
    nx_link_refresh();
    CHECK(answered(NX_CALL_WHO, 200, 42) && says("until you quit") && !on_disk);
    disk_full = 0;
    nx_link_refresh();
    CHECK(answered(NX_CALL_WHO, 200, 42) && on_disk && !*nx_link_line());
    CHECK(nx_link_token(token) && !memcmp(token, disk, sizeof token));
    nx_link_end();
    CHECK(answered(NX_CALL_END, 204, 0) && says("no longer linked"));
    disk_full = 1;
    CHECK(nx_link_begin("00000000") && answered(NX_CALL_LINK, 200, 42) && says("until you quit"));
    disk_full = 0;
    nx_record_together();
    CHECK(answered(NX_CALL_RECORD, 409, 0) && on_disk && !disk[NX_LINK_FILE - NX_LINK_MARK - 1]);
    CHECK(!nx_link_records() && !says("until you quit"));
    nx_link_end();
    CHECK(answered(NX_CALL_END, 204, 0));
    net.starts = NX_CALL_NO_FIT;
    CHECK(nx_link_begin("00000000"));
    nx_link_poll();
    CHECK(says("Nextural and Foehn do not fit together") && !nx_link_linked());
    net.starts = 1;
    CHECK(nx_link_begin("00000000") && answered(NX_CALL_LINK, NX_CALL_NO_TOOL, 0) && says("curl") && !nx_link_linked());
    CHECK(nx_link_begin("00000000") && answered(NX_CALL_LINK, NX_CALL_TOO_OLD, 0) && says("This Windows is too old") && !nx_link_linked());
}

static void signing_in(void)
{
    static const char at[] = "https://nextural.dev/account/link?port=40000&state=0";
    CHECK(!nx_link_address());
    sign.broken = 1;
    nx_link_sign_in();
    CHECK(says("Type a code") && !nx_link_address());
    sign.broken = 2;
    nx_link_sign_in();
    CHECK(says("This Windows is too old") && !nx_link_address());
    sign.broken = 0;
    for (int late = 0; late < 2; ++late) {
        nx_link_sign_in();
        CHECK(!strcmp(nx_link_address(), "") && !strcmp(nx_link_line(), ""));
        sign.state = NX_SIGN_WAITING;
        sign.text = at;
        nx_link_poll();
        CHECK(!strcmp(nx_link_address(), at) && !net.kind);
        nx_link_sign_in();
        sign.state = late ? NX_SIGN_LATE : NX_SIGN_FAILED;
        nx_link_poll();
        CHECK(!nx_link_address() && says(late ? "Ten minutes" : "Type a code") && !net.kind);
    }
    CHECK(sign.starts == 4 && !sign.stops);

    sign.state = NX_SIGN_WAITING;
    nx_link_sign_in();
    CHECK(!nx_link_begin("K7QM") && nx_link_address() && nx_link_begin("k7qm-2xra") && !nx_link_address() && sign.stops == 1);
    nx_link_sign_in();
    CHECK(sign.starts == 5 && answered(NX_CALL_LINK, 404, 0));

    nx_link_sign_in();
    nx_link_sign_in_stop();
    nx_link_sign_in_stop();
    CHECK(sign.starts == 6 && sign.stops == 2 && !nx_link_address());

    nx_link_sign_in();
    sign.state = NX_SIGN_CODE;
    sign.text = "K7QM2XRA";
    person("Olive", 0);
    CHECK(answered(NX_CALL_LINK, 200, 42) && !memcmp(net.body, "K7QM2XRA", 8) && nx_link_linked() && says("is linked"));
    nx_link_sign_in();
    CHECK(sign.starts == 7 && !nx_link_address() && !strcmp(nx_link_mark(), "2XRA"));
    nx_link_end();
    CHECK(answered(NX_CALL_END, 204, 0) && !nx_link_linked());
}

static void sign_in_with_removal_pending(void)
{
    sign.broken = 2;
    for (int ended = 0; ended <= 1; ++ended) {
        person("Olive", 0);
        CHECK(nx_link_begin("00000000") && answered(NX_CALL_LINK, 200, 42) && on_disk);
        read_only = 1;
        nx_link_end();
        CHECK(answered(NX_CALL_END, ended ? 204 : NX_CALL_TOO_OLD, 0) && says("still saved"));
        int calls = net.calls;
        nx_link_sign_in();
        nx_link_poll();
        CHECK(!nx_link_address() && !nx_link_linked() && on_disk && net.calls == calls);
        CHECK(!strcmp(nx_link_line(), "This Windows is too old for a safe\nconnection to nextural.dev, so the game\n"
                                      "cannot be linked with an account."));
        nx_link_refresh();
        CHECK(says("still saved") && says(ended ? "retry removal" : "nextural.dev/account"));
        read_only = 0;
        nx_link_refresh();
        CHECK(!on_disk && !*nx_link_line());
    }
}

int main(void)
{
    proofs();
    names();
    linking();
    records();
    endings();
    net.starts = 1;
    signing_in();
    sign_in_with_removal_pending();
    printf("%s\n", failed ? "FAILED" : "statements, linking and records are right");
    return failed != 0;
}
