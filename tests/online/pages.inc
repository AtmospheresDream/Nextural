static struct {
    nx_call_kind kind;
    uint8_t body[NX_CALL_BODY_MAX], answer[42];
    size_t len, answer_len;
    int status;
} call;

static struct {
    nx_online_view view;
    int hosted, direct, left, alone, ended, keeps, warm;
    char joined[65];
} online;

int nx_online_there(void) { return 1; }
void nx_online_poll(uint64_t now) { (void)now; }
void nx_online_end(unsigned wait_ms) { (void)wait_ms; }
void nx_online_alone(void) { ++online.alone; }
void nx_online_look(nx_online_view *out) { *out = online.view; }
static int update_there;
const char *nx_online_line(void) { return update_there ? "" : "The state of online play."; }
static const char *pretended_out = "The old way\nstill works.";
const char *nx_online_way_out(void) { return online.view.why ? pretended_out : ""; }

void nx_online_warm(void) { ++online.warm; }

int nx_online_host(int signed_only, int direct)
{
    online.hosted = 1 + signed_only;
    online.direct = direct;
    online.view = (nx_online_view){.step = NX_ONLINE_STARTING, .host = 1, .direct = direct};
    return 1;
}

int nx_online_join(const char *text, int direct)
{
    if (strlen(text) != 14)
        return 0;
    online.direct = direct;
    snprintf(online.joined, sizeof online.joined, "%s", text);
    online.view = (nx_online_view){.step = NX_ONLINE_KNOCKING, .code = "K7QM-2XRA-7ZN4"};
    return 1;
}

void nx_online_leave(void)
{
    ++online.left;
    memset(&online.view, 0, sizeof online.view);
    nx_net_leave(nx_session_net());
}

int nx_online_ended(const char *reason)
{
    (void)reason;
    ++online.ended;
    if (online.keeps)
        online.view.step = NX_ONLINE_LOST;
    return online.keeps;
}

static struct {
    int starts, stops, state;
    const char *text;
} sign;

int nx_sign_start(void) { return ++sign.starts; }
void nx_sign_stop(void) { ++sign.stops; }

int nx_sign_look(char text[NX_SIGN_TEXT])
{
    strcpy(text, sign.text);
    return sign.state;
}

int nx_call_start(nx_call_lane lane, nx_call_kind kind, const void *body, size_t len)
{
    assert(lane == NX_LANE_ACCOUNT && !call.kind && len <= sizeof call.body);
    call.kind = kind;
    call.len = len;
    memcpy(call.body, body, len);
    return 1;
}

int nx_call_look(nx_call_lane lane, uint8_t answer[NX_CALL_ANSWER_MAX], size_t *len)
{
    int status = call.status;
    assert(lane == NX_LANE_ACCOUNT && call.kind);
    if (status) {
        memcpy(answer, call.answer, *len = call.answer_len);
        memset(&call, 0, sizeof call);
    }
    return status;
}

#ifndef _WIN32
int nx_file_private(const char *path, const void *data, size_t len)
{
    make_dir("online");
    return nx_file_io.remove_file(NULL, path) && nx_file_write(path, data, len, 0);
}
#endif

enum { UNLINK = 70, LINK_CODE = 71, LINK_NOW = 73, SURE = 74, NOT_SURE = 75, CLEAR = 76, ACCOUNT = 77, PLAYED = 78, SIGN_IN = 86, COPY_ADDRESS = 87, STOP_SIGN_IN = 88, FIRST_PAGE = 89 };

static void answer(nx_ctx *ctx, nx_call_kind kind, int status, const char *name, int records)
{
    nx_mod_online.frame(ctx, 0);
    assert(call.kind == kind);
    call.status = status;
    if (name) {
        memset(call.answer, 9, NX_PLAYER_LEN);
        call.answer[16] = (uint8_t)strlen(name);
        memcpy(call.answer + 17, name, strlen(name));
        call.answer[41] = (uint8_t)records;
        call.answer_len = sizeof call.answer;
    }
    nx_mod_online.frame(ctx, 0);
    assert(!call.kind);
}

static void put_players(void)
{
    static char zone[] = "TZ=AES-10";
    char list[2400] = "nonsense\n-5 - x\n5 0011 x\n6 - \n7 - a\tb\n8  c\n";
    putenv(zone);
    for (int i = 1; i <= 30; ++i)
        if (i & 1)
            sprintf(list + strlen(list), "%d %02x112233445566778899aabbccddee%02x %s %d%s\n", 1766692800 + 86400 * i, i == 25 ? 0xab : 0, i,
                    i == 25 ? "1337" : "Player", i > 26 ? 2 : i, i == 27 ? "O" : i == 29 ? "0" : "");
        else
            sprintf(list + strlen(list), "%d - Player %d\n", 1766692800 + 86400 * i, i);
    make_dir("online");
    put("online/players.txt", list);
}

static void sign_in_test(nx_ctx *ctx)
{
    static const char *const notices[] = {NX_MSG_SAFE_MODE, NX_MSG_READ_ONLY, NX_MSG_LINKED, NX_MSG_NO_LOG, NX_MSG_LOCK_STAYS};
    const nx_mode mode = ctx->mode;
    const char *notice = ctx->notice;
    press(0);
    for (size_t i = 0; i < NX_COUNT(notices); ++i) {
        ctx->notice = notices[i];
        shows(notices[i]);
        shows("Sign in");
    }
    ctx->notice = notice;
    press(BACK);
    for (int modded = 0; modded < 2; ++modded) {
        ctx->mode = modded ? NX_MODE_MODDED : NX_MODE_MENU_ONLY;
        press(0);
        shows("Sign in");
        sign.state = NX_SIGN_WAITING;
        sign.text = "https://nextural.dev/account/link?port=40000&state=00112233445566778899aabbccddeeff";
        press(FIRST_PAGE);
        assert(sign.starts == 2 * modded + 1);
        shows("Your browser opens. Sign in there");
        shows("Does the browser not find the game? Go back there and choose Type a code instead.");
        if (modded) {
            assert(!drew("Copy address"));
            nx_mod_online.frame(ctx, 0);
        }
        press(COPY_ADDRESS);
#ifdef _WIN32
        shows("Address copied.");
#else
        shows("Could not copy the address.");
#endif
        press_and_stay(STOP_SIGN_IN, "Copy address", "Sign in");
        assert(sign.stops == modded + 1 && !call.kind);
        shows("The first time that makes your account.");
        press_and_stay(SIGN_IN, "Sign in", "Cancel");
        assert(sign.starts == 2 * modded + 2);
        press(BACK);
        shows("Sign in");
        sign.state = NX_SIGN_CODE;
        sign.text = "K7QM2XRA";
        if (modded)
            nx_mod_online.frame(ctx, 0);
        else
            press(-1);
        assert(call.kind == NX_CALL_LINK && !memcmp(call.body, "K7QM2XRA", 8));
        answer(ctx, NX_CALL_LINK, 200, "Olive The Dog", 0);
        shows("Olive The Dog");
        assert(!drew("Sign in"));
        press(FIRST_PAGE);
        answer(ctx, NX_CALL_WHO, 200, "Olive The Dog", 0);
        shows("This game is linked with Olive The Dog (2XRA).");
        press(UNLINK);
        press(SURE);
        answer(ctx, NX_CALL_END, 204, NULL, 0);
        press(BACK);
        shows("Sign in");
        press(BACK);
    }
    ctx->mode = mode;
}

static void online_test(nx_ctx *ctx)
{
    unsigned char *data;
    size_t len, met;
    sign_in_test(ctx);
    press(0);
    press(MULTIPLAYER);
    nx_mod_online.frame(ctx, 0);
    press(ACCOUNT);
    nx_mod_online.frame(ctx, 0);
    assert(!call.kind);
    shows("Or open nextural.dev/account/link");
    shows("only if you switch them on");
    press(LINK_CODE);
    type("k7qm-2x!");
    shows("k7qm-2x!");
    press(LINK_NOW);
    shows("eight letters and digits");
    type("\b");
    assert(!nx.notice[0]);
    type("\r");
    shows("eight letters and digits");
    type("RAA");
    shows("k7qm-2xRA");
    assert(!nx.notice[0]);
    type("\r");
    shows("Asking nextural.dev.");
    answer(ctx, NX_CALL_LINK, 404, NULL, 0);
    shows("This code is wrong or too old.");
    press(LINK_CODE);
    type("K7QM2XRA");
    assert(!drew("This code is wrong or too old."));
    press(LINK_NOW);
    answer(ctx, NX_CALL_LINK, 200, "WWWWWWWWWWWWWWWWWWWWWWWW", 0);
    shows("This game is linked with WWWWWWWWWWWWWWWWWWWWWWWW (2XRA).");
    shows("If two have this name, you are 0909.");
    shows("Records are off.");
    assert(nx_file_read("online/token", 100, &data, &len) && len == NX_LINK_FILE);
    free(data);
    assert(!nx_refused_file("online/token", 0) && !nx_refused_file("ONLINE\\token", 1) &&
           !nx_refused_file("data/../online/token", 0) && !nx_asset_read("online/token", 12, &data, &len));

    press(BACK);
    shows("WWWWWWWWWWWWWWWWWWWWWWWW, the name");
    press(ACCOUNT);
    answer(ctx, NX_CALL_WHO, 200, "FEED WWWWWWWWWWWWWWWWWWW", 1);
    shows("This game is linked with FEED WWWWWWWWWWWWWWWWWWW (2XRA).");
    shows("Players you meet see 0909 in front of this name, as it begins with four such characters.");
    shows("Anybody who is not signed in is marked.");
    assert(!drew("If two have this name"));
    press(BACK);
    shows("0909 FEED WWWWWWWWWWWWWW, the name of your account.");
    press(ACCOUNT);
    answer(ctx, NX_CALL_WHO, 200, "Kim", 1);
    shows("Records are on.");
    int *state = &game_state;
    *state = -25;
    nx_campaign_map("campaign__first");
    ctx->test_run = NX_RUN_AUTHOR;
    nx_mod_online.frame(ctx, 0);
    nx_mod_online.frame(ctx, 0);
    assert(!call.kind);
    ctx->test_run = 0;
    nx_mod_online.frame(ctx, 0);
    nx_mod_online.frame(ctx, 0);
    assert(call.kind == NX_CALL_RECORD && call.len == 72 && call.body[32] == 2 && !strcmp((char *)call.body + 40, "campaign"));
    answer(ctx, NX_CALL_RECORD, 204, NULL, 0);
    *state = -50;
    nx_mod_online.frame(ctx, 0);
    nx_mod_online.frame(ctx, 0);
    assert(!call.kind);
    *state = 0;

    press(UNLINK);
    shows("End the link?");
    press(NOT_SURE);
    shows("linked with Kim (2XRA).");
    press(UNLINK);
    press(SURE);
    shows("Or open nextural.dev/account/link");
    assert(nx_file_missing("online/token"));
    answer(ctx, NX_CALL_END, 204, NULL, 0);
    shows("no longer linked");
    press(BACK);

#ifndef _WIN32
    for (int ended_at_site = 0; ended_at_site < 2; ++ended_at_site) {
        press(ACCOUNT);
        press(LINK_CODE);
        type("K7QM2XRA\r");
        answer(ctx, NX_CALL_LINK, 200, "Olive", 1);
        answer(ctx, NX_CALL_WHO, 200, "Olive", 1);
        assert(!chmod("online", 0500));
        press(UNLINK);
        press(SURE);
        press(BACK);
        answer(ctx, NX_CALL_END, ended_at_site ? 204 : NX_CALL_NO_WAY, NULL, 0);
        press(ACCOUNT);
        shows("still saved");
        shows(ended_at_site ? "site ended" : "nextural.dev/account");
        press(BACK);
        assert(!chmod("online", 0700));
        press(ACCOUNT);
        shows("Sign in");
        assert(nx_file_missing("online/token") && !drew("still saved"));
        press(BACK);
    }
    press(ACCOUNT);
    assert(!chmod("online", 0500));
    press(LINK_CODE);
    type("K7QM2XRA\r");
    answer(ctx, NX_CALL_LINK, 200, "Olive", 1);
    answer(ctx, NX_CALL_WHO, 200, "Olive", 1);
    shows("until you quit");
    assert(!chmod("online", 0700));
    nx_record_together();
    answer(ctx, NX_CALL_RECORD, 409, NULL, 0);
    shows("Records are off.");
    assert(!drew("until you quit"));
    assert(nx_file_read("online/token", NX_LINK_FILE, &data, &len) && len == NX_LINK_FILE && !data[len - NX_LINK_MARK - 1]);
    free(data);
    press(UNLINK);
    press(SURE);
    answer(ctx, NX_CALL_END, 204, NULL, 0);
    press(BACK);
#endif

    press(PLAYED);
    shows("Player 30");
    shows("not signed in");
    shows("Player 20");
    shows("Player 2O");
    shows("0011");
    shows("1337 25 AB11");
    shows("25 Jan 2026");
    assert(nx_players_met(&met) && met == 30);
    press(NEXT);
    press(NEXT);
    shows("Player 10");
    press(CLEAR);
    shows("Clear the list?");
    press(SURE);
    shows("Nobody yet.");
    assert(nx_file_missing("online/players.txt"));
    press(BACK);
    press(BACK);
    press(BACK);
}

#ifdef NX_TEST_DATAGRAMS
static void play_test(nx_ctx *ctx)
{
    enum { LEAVE_IT = 30, OLD_CODE = 31, FIELD = 35, JOIN_NOW = 36, COPY_CODE = 49, ONLINE_NOW = 79, SIGNED = 80, AGAIN = 83,
           OTHER = 84, COPY_LINK = 85 };
    int left;
    memset(&online, 0, sizeof online);
    press(0);
    press(MULTIPLAYER);
    press(HOST);
    shows("Everybody who has the code can join.");
    press(SIGNED);
    shows("Only signed-in players: on");
    shows("Only players whose game is linked with");
    ctx->test_run = NX_RUN_AUTHOR;
    press(ONLINE_NOW);
    shows(NX_MSG_ALONE);
    ctx->test_run = 0;
    assert(!online.hosted);
    nx.notice[0] = 0;
    press(ONLINE_NOW);
    assert(online.hosted == 2 && !online.direct && online.warm);
    shows("The state of online play.");
    shows("Cancel");
    assert(!drew("Your game tries again by itself."));
    online.view.why = NX_WHY_NO_SERVICE;
    shows("The old way still works.");
    shows("Your game tries again by itself.");
    shows("Host with a forwarded port");
    online.view.unlinked = 1;
    shows("The site has ended the link of this game.");
    online.view.unlinked = 0;
    online.view.why = NX_WHY_NONE;
    pretended = 1;
    pretended_note = "";
    online.view.step = NX_ONLINE_WAITING;
    strcpy(online.view.code, "WWWW-WWWW-WWWW");
    guests = 0;
    shows("WWWW-WWWW-WWWW");
    shows("The state of online play.");
    shows("They choose Join and type the code. No player sees your IP address.");
    press(COPY_CODE);
    shows("Could not copy the code.");
    press(COPY_LINK);
    shows("Could not copy the link.");
    skipped_ms += 5001;
    press(-1);
    assert(!drew("Could not copy the link."));
    online.view.missed = 1;
    shows("A player could not reach you.");
    shows("both of you can allow direct connections.");
    online.view.direct = 1;
    shows("Perhaps your routers do not let the games meet.");
    online.view.missed = 0;
    shows("Players who connect directly see your IP address.");
    press(OLD_CODE);
    shows("ZT-255.255.255.255:");
    online.view.coming = 1;
    shows("One player is coming.");
    online.view.coming = 7;
    pretended_way = NX_NET_DIRECT;
    for (guests = 0; guests < NX_NET_PEERS_MAX; ++guests)
        for (ctx->in_level = 0; ctx->in_level < 2; ++ctx->in_level) {
            shows(guests < NX_NET_PEERS_MAX - 1 ? "7 players are coming." : "Your game is full.");
            assert(drew("not signed in") == (guests > 0));
        }
    ctx->in_level = 0;
    pretended_way = -1;
    --guests;
    online.view.coming = 0;
    shows("Your game is full.");
    --guests;
    shows("Your game is open. Others can still join.");
    online.view.missed = 1;
    shows("forward UDP port 27960 and send the old join code.");
    online.view.missed = 0;
    ++guests;
    online.view.why = NX_WHY_NO_SERVICE;
    ctx->in_level = 1;
    shows("The state of online play.");
    shows("The old way still works.");
    shows("Your game tries again by itself.");
    pretended_out = "Your game keeps trying the relay. Or start\nSteam.";
    shows("Your game keeps trying the relay. Or start Steam.");
    assert(!drew("Your game tries again by itself."));
    pretended_out = "The old way\nstill works.";
    ctx->in_level = 0;
    online.view.why = NX_WHY_NONE;
    pretended_way = NX_NET_STEAM;
    shows("Your game is full.");
    shows("Steam does not run any more. Players who came through Steam come back through the relay.");
    online.view.steam = 2;
    shows("Start a map. The others come along.");
    online.view.steam = 0;
    pretended_way = -1;
    left = online.left;
    press(LEAVE_IT);
    pretended = 0;
    assert(online.left == left + 1);
    shows("The name other players see");

    press(HOST);
    press(SIGNED);
    press(DIRECT);
    shows("Everybody who has the code can then see your IP address, and you see the address of each player who joins directly. Allow it?");
    press(SAY_NO);
    shows("Direct connections: off");
    press(DIRECT);
    press(BACK);
    shows("Direct connections: off");
    press(DIRECT);
    press(SAY_YES);
    shows("Direct connections: on");
    shows("Players may connect directly. Then you see each other's IP address.");
    press(ONLINE_NOW);
    assert(online.hosted == 1 && online.direct);
    online.view = (nx_online_view){.step = NX_ONLINE_FAILED, .why = NX_WHY_NO_ADDRESS, .host = 1};
    shows("The old way still works.");
    press(AGAIN);
    shows("Cancel");
    online.view = (nx_online_view){.step = NX_ONLINE_FAILED, .why = NX_WHY_NO_ADDRESS, .host = 1};
    press(FORWARDED);
    shows("The join code contains your IP address");
    assert(!online.view.step);
    press(SAY_YES);
    shows("Start hosting");
    press(BACK);
    press(DIRECT);
    shows("Direct connections: off");
    press(BACK);

    press(JOIN);
    press(43);
    shows("The host's address, the UDP port and the key");
    press(43);
    press(51);
    press(FIELD);
    type("k7qm2xra7zn");
    press(JOIN_NOW);
    shows("twelve letters and digits");
    nx.notice[0] = 0;
    type("\r");
    shows("twelve letters and digits");
    type("\b\b\b\b\b\b\b-2xra-7zn4");
    ctx->test_run = NX_RUN_AUTHOR;
    type("\r");
    shows(NX_MSG_ALONE);
    ctx->test_run = 0;
    assert(!online.joined[0]);
    type("\r");
    assert(!strcmp(online.joined, "k7qm-2xra-7zn4"));
    shows("K7QM-2XRA-7ZN4");
    press(LEAVE_IT);
    shows("Join the last session again");
    press(39);
    assert(!online.direct);
    online.view = (nx_online_view){.step = NX_ONLINE_FAILED, .why = NX_WHY_ASK_DIRECT, .code = "K7QM-2XRA-7ZN4"};
    shows("Neither Steam nor the relay led to the host.");
    shows("then sees your IP address, and you see the address of the host. Connect directly?");
    press(SAY_NO);
    assert(!online.view.step && !online.direct);
    shows("Direct connections: off");
    press(36);
    online.view = (nx_online_view){.step = NX_ONLINE_FAILED, .why = NX_WHY_ASK_DIRECT, .code = "K7QM-2XRA-7ZN4"};
    press(SAY_YES);
    assert(online.view.step == NX_ONLINE_KNOCKING && online.direct);
    press(LEAVE_IT);
    press(39);
    assert(!online.direct);
    press(LEAVE_IT);
    press(JOIN);
    press(DIRECT);
    shows("The host then sees your IP address, and you see the address of the host. Connect directly if the host allows it too?");
    press(SAY_YES);
    shows("Direct connections: on");
    press(36);
    assert(online.direct);
    press(LEAVE_IT);
    press(JOIN);
    press(DIRECT);
    press(BACK);
    press(39);
    assert(!online.direct);
    online.view = (nx_online_view){.step = NX_ONLINE_FAILED, .why = NX_WHY_ROUTERS, .code = "K7QM-2XRA-7ZN4"};
    shows("The state of online play.");
    press(BACK);
    shows("The name other players see");
    assert(!online.view.step);
    press(39);
    online.view = (nx_online_view){.step = NX_ONLINE_FAILED, .why = NX_WHY_NO_GAME, .code = "K7QM-2XRA-7ZN4"};
    press(OTHER);
    shows("Type the short code from the host");
    press(BACK);
    online.view = (nx_online_view){.step = NX_ONLINE_JOINED, .code = "K7QM-2XRA-7ZN4"};
    pretended = 3;
    shows("Your game starts together with the host's next map.");
    for (pretended_way = NX_NET_DIRECT; pretended_way <= NX_NET_RELAY; ++pretended_way)
        shows(pretended_way == NX_NET_STEAM   ? "Through Steam. No player sees your IP address."
              : pretended_way == NX_NET_RELAY ? "Through the relay. No player sees your IP address."
                                              : "Direct. The host sees your IP address.");
    pretended_way = -1;
    online.view.hidden_only = 1;
    shows("The host allows no direct connection. Your game goes through Steam or the relay.");
    pretended = 0;
    memset(&online.view, 0, sizeof online.view);
    pretended_note = NULL;
    press(BACK);
    press(BACK);
}
#endif
