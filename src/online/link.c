#include "nx_call.h"
#include "../net/nx_net.h"
#include "nx_proof.h"
#include "nx_signin.h"
#include "nx_sha256.h"

#include <string.h>

enum { ANSWER = NX_LINK_FILE - NX_TOKEN_LEN - NX_LINK_MARK, MARK = NX_TOKEN_LEN + ANSWER, SWITCHES = ANSWER - 1, BOX = 8, FLOOR = 1, CAMPAIGN, TOGETHER, ASK_AFTER = 15, ASK_AGAIN = 600 };

static const char silent[] = "nextural.dev does not answer.", ended[] = "The site has ended this link.";
static const char retained[] = "The site ended the link. It is still saved.\nReopen Account to retry removal.";
static const char unresolved[] = "The link is still saved. Reopen Account.\nEnd it at nextural.dev/account.";
static const char too_old[] = "This Windows is too old for a safe\nconnection to nextural.dev, so the game\ncannot be linked with an account.";
static const char alphabet[] = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";

static uint8_t file[NX_LINK_FILE], fresh[NX_TOKEN_LEN], old[NX_TOKEN_LEN], typed[NX_LINK_CODE_LEN];
static nx_player player;
static const char *line = "", *unsaved, *removal;
static char address[NX_SIGN_TEXT];
static int signing;
static int loaded, linked, refused, due, known, have_fresh, want_link, want_end;
static nx_call_kind running;
static uint32_t deepest, kept, sending;
static uint8_t box[BOX][NX_TOKEN_LEN + 8];
static int boxed;

static int get(int *flag) { return __atomic_load_n(flag, __ATOMIC_ACQUIRE); }
static void put(int *flag, int value) { __atomic_store_n(flag, value, __ATOMIC_RELEASE); }

static int seconds(void) { return (int)(nx_net_now_ms() / 1000) + 1; }

static void load(void)
{
    if (loaded)
        return;
    loaded = 1;
    if (nx_link_load(file) && nx_player_read(file + NX_TOKEN_LEN, &player))
        put(&linked, 1);
}

static void forget(void)
{
    put(&linked, 0);
    put(&known, 0);
    unsaved = NULL;
    removal = nx_link_save(NULL) ? NULL : retained;
    line = removal ? removal : ended;
    memset(file, 0, sizeof file);
    boxed = 0;
    deepest = kept = 0;
}

static const char *retry_removal(void)
{
    if (!linked && removal && nx_link_save(NULL))
        removal = NULL;
    return removal ? removal : "";
}

static void drop_records(void)
{
    boxed = 0;
    deepest = kept;
}

static int save_link(int first)
{
    if (nx_link_save(file)) {
        if (line == unsaved)
            line = "";
        unsaved = removal = NULL;
        return 1;
    }
    if (!unsaved)
        unsaved = first ? "The link lasts until you quit. The game\ncannot write into its folder online."
                         : "The game cannot save your account changes.\nCheck the folder online and reopen Account.";
    return 0;
}

static int learn(const uint8_t *token, const uint8_t *mark, const uint8_t *answer, size_t len)
{
    nx_player who;
    uint8_t next[NX_LINK_FILE];
    int first = !linked;
    if (len != ANSWER || !nx_player_read(answer, &who))
        return -1;
    memcpy(next, token, NX_TOKEN_LEN);
    memcpy(next + NX_TOKEN_LEN, answer, ANSWER);
    memcpy(next + MARK, mark, NX_LINK_MARK);
    if (linked && !memcmp(next, file, sizeof next))
        return !unsaved || save_link(0);
    player = who;
    memcpy(file, next, sizeof next);
    put(&linked, 1);
    if (!nx_link_records())
        drop_records();
    return save_link(first);
}

static const char *trouble(int status)
{
    return status == 429               ? "Too many tries. Wait a minute."
           : status == NX_CALL_NO_TOOL ? "Online play needs the program curl."
           : status == NX_CALL_TOO_OLD ? too_old
           : status == NX_CALL_NO_FIT  ? "Nextural and Foehn do not fit together.\nStart the game with tools/play."
                                       : silent;
}

static void link_answer(int status, const uint8_t *answer, size_t len)
{
    int saved = status == 200 ? learn(fresh, typed + sizeof typed - NX_LINK_MARK, answer, len) : -1;
    if (saved >= 0) {
        memset(fresh, 0, sizeof fresh);
        have_fresh = 0;
    }
    line = saved > 0       ? "This game is linked."
           : !saved        ? unsaved
           : status == 404 ? "This code is wrong or too old.\nMake a new one on the site."
           : status == 409 ? "Five games are linked already.\nEnd one of them on your account page."
                           : trouble(status);
}

static void finish(int status, const uint8_t *answer, size_t len)
{
    nx_call_kind kind = running;
    running = NX_CALL_NONE;
    if (kind == NX_CALL_LINK) {
        link_answer(status, answer, len);
    } else if (kind == NX_CALL_END) {
        int done = status == 204 || status == 410;
        memset(old, 0, sizeof old);
        if (removal)
            line = removal = done ? retained : unresolved;
        else
            line = done ? "This game is no longer linked."
                        : "This game is no longer linked, but the site\nstill lists it. End it there too.";
    } else if (!linked) {
        return;
    } else if (status == 410) {
        forget();
    } else if (kind == NX_CALL_WHO) {
        int saved = status == 200 ? learn(file, file + MARK, answer, len) : -1;
        put(&known, saved >= 0 ? seconds() : 0);
        line = saved < 0 ? trouble(status) : saved ? "" : unsaved;
    } else if (status == 409) {
        file[NX_TOKEN_LEN + SWITCHES] = 0;
        drop_records();
        if (!save_link(0))
            line = unsaved;
    } else if (status == 204 && sending > kept) {
        kept = sending;
    }
}

static void sign_in_answer(void)
{
    char text[NX_SIGN_TEXT] = "";
    const int state = nx_sign_look(text);
    if (state == NX_SIGN_WAITING) {
        memcpy(address, text, sizeof address);
        return;
    }
    signing = 0;
    if (state != NX_SIGN_CODE || !nx_link_begin(text))
        line = state == NX_SIGN_LATE ? "Ten minutes are over. Choose Sign in again." : "Sign in does not work now. Type a code.";
}

static void start(nx_call_kind kind, const void *body, size_t len)
{
    int status = nx_call_start(NX_LANE_ACCOUNT, kind, body, len);
    running = kind;
    if (status <= 0)
        finish(status ? status : NX_CALL_NO_WAY, NULL, 0);
}

static void put_value(uint8_t *r, uint32_t value)
{
    for (int i = 0; i < 4; ++i)
        r[4 + i] = (uint8_t)(value >> 8 * i);
}

static void next_call(void)
{
    uint8_t body[NX_CALL_BODY_MAX];
    if (want_end) {
        want_end = 0;
        start(NX_CALL_END, old, sizeof old);
    } else if (want_link) {
        want_link = 0;
        if (!have_fresh && nx_net_random(fresh, sizeof fresh)) {
            line = "This computer gives no random numbers.";
            return;
        }
        have_fresh = 1;
        memcpy(body, typed, sizeof typed);
        nx_sha256(fresh, sizeof fresh, body + sizeof typed);
        start(NX_CALL_LINK, body, sizeof typed + NX_SHA256_LEN);
    } else if (linked && get(&due) && get(&due) <= seconds()) {
        put(&due, 0);
        start(NX_CALL_WHO, file, NX_TOKEN_LEN);
    } else if (linked && boxed) {
        sending = box[0][0] == FLOOR ? deepest : 0;
        if (sending)
            put_value(box[0], sending);
        memcpy(body, file, NX_TOKEN_LEN);
        memcpy(body + NX_TOKEN_LEN, box[0], sizeof box[0]);
        memmove(box, box + 1, (size_t)--boxed * sizeof box[0]);
        start(NX_CALL_RECORD, body, NX_TOKEN_LEN + sizeof box[0]);
    }
}

void nx_link_poll(void)
{
    uint8_t answer[NX_CALL_ANSWER_MAX];
    size_t len = 0;
    load();
    if (signing)
        sign_in_answer();
    if (get(&refused)) {
        put(&refused, 0);
        if (linked)
            forget();
    }
    if (running) {
        int status = nx_call_look(NX_LANE_ACCOUNT, answer, &len);
        if (status)
            finish(status, answer, len);
    } else {
        next_call();
    }
}

int nx_link_linked(void) { return get(&linked); }

int nx_link_token(uint8_t token[NX_TOKEN_LEN])
{
    if (!get(&linked))
        return 0;
    memcpy(token, file, NX_TOKEN_LEN);
    if (!get(&due) && (!get(&known) || seconds() - get(&known) >= ASK_AGAIN))
        put(&due, seconds() + ASK_AFTER);
    return get(&linked);
}

int nx_link_begin(const char *code)
{
    uint8_t read[NX_LINK_CODE_LEN];
    size_t n = 0;
    for (; *code; ++code) {
        char c = *code;
        if (c == ' ' || c == '-')
            continue;
        if (c >= 'a' && c <= 'z')
            c = (char)(c - 32);
        c = c == 'O' ? '0' : c == 'I' || c == 'L' ? '1' : c;
        if (n == sizeof read || !strchr(alphabet, c))
            return 0;
        read[n++] = (uint8_t)c;
    }
    if (n != sizeof read)
        return 0;
    if (running == NX_CALL_LINK || linked)
        return 1;
    nx_link_sign_in_stop();
    memcpy(typed, read, sizeof typed);
    want_link = 1;
    line = "Asking nextural.dev.";
    return 1;
}

void nx_link_sign_in(void)
{
    if (signing || linked || want_link || running == NX_CALL_LINK)
        return;
    address[0] = 0;
    const int began = nx_sign_start();
    signing = began > 0;
    line = signing ? retry_removal() : began < 0 ? too_old : "Sign in does not work now. Type a code.";
}

void nx_link_sign_in_stop(void)
{
    if (signing)
        nx_sign_stop();
    signing = 0;
}

const char *nx_link_address(void) { return signing ? address : NULL; }

void nx_link_end(void)
{
    if (!linked)
        return;
    memcpy(old, file, sizeof old);
    forget();
    if (removal)
        removal = unresolved;
    want_end = 1;
    line = "Asking nextural.dev.";
}

const char *nx_link_line(void) { return line; }
const nx_player *nx_link_player(void) { return linked ? &player : NULL; }

const char *nx_link_mark(void)
{
    static char mark[NX_LINK_MARK + 1];
    memcpy(mark, file + MARK, NX_LINK_MARK);
    return mark;
}

int nx_link_records(void) { return linked && file[NX_TOKEN_LEN + SWITCHES] & 1; }
void nx_link_refused(void) { put(&refused, 1); }

void nx_link_refresh(void)
{
    line = retry_removal();
    put(&due, 1);
}

static void record(uint8_t kind, uint32_t value, const char *id)
{
    size_t n = strlen(id);
    uint8_t *r = box[boxed];
    if (!nx_link_records() || boxed == BOX || !n || n > 32)
        return;
    memset(r, 0, sizeof box[0]);
    r[0] = kind;
    put_value(r, value);
    memcpy(r + 8, id, n);
    ++boxed;
}

void nx_record_floor(uint32_t floor)
{
    if (!nx_link_records() || floor > 100000)
        return;
    if (floor > deepest)
        deepest = floor;
    for (int i = 0; i < boxed; ++i)
        if (box[i][0] == FLOOR)
            return;
    if (deepest > kept && (running != NX_CALL_RECORD || sending != deepest))
        record(FLOOR, deepest, "bottomless");
}

void nx_record_campaign(const char *id) { record(CAMPAIGN, 1, id); }
void nx_record_together(void) { record(TOGETHER, 1, "together"); }
