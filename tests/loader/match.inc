#include "mod_visit.h"

enum { TAKE = 980, OWN, MODS_BUTTON, GET_BUTTON, WHY, START_AGAIN_HERE, UPDATE_HERE = 59, LAST_SESSION = 39, MATCH_PORT = 36242 };

static int slot_of(const char *id) { return nx.set.mods[record(id)].slot; }

static int same_outcome(const char *a, const char *b, const char *c, const char *d, const char *e)
{
    uint8_t mine[NX_NET_TAG_LEN], other[NX_NET_TAG_LEN];
    const int slots[] = {slot_of(a), slot_of(b), slot_of(c), slot_of(d), slot_of(e)}, own[] = {0, 1, 2, 3, 4};
    nx_match_tag(own, 5, mine);
    nx_match_tag(slots, 5, other);
    return !memcmp(mine, other, sizeof mine);
}

static void line_is(const char *want)
{
    for (int i = 0; i < nx_match_lines(); ++i)
        if (!strcmp(nx_match_line(i), want))
            return;
    for (int i = 0; i < nx_match_lines(); ++i)
        fprintf(stderr, "%s\n", nx_match_line(i));
    fprintf(stderr, "no line: %s\n", want);
    abort();
}

#ifdef NX_TEST_DATAGRAMS
static int text_is(const char *path, const char *want)
{
    unsigned char *data;
    size_t len;
    if (!nx_file_read(path, 65536, &data, &len))
        return 0;
    int same = len == strlen(want) && !memcmp(data, want, len);
    if (!same)
        fprintf(stderr, "%s: %.*s", path, (int)len, data);
    free(data);
    return same;
}

static int salad_heard(nx_net *peer, const char *number)
{
    unsigned char *data;
    size_t len;
    (void)peer;
    nx_scripts_status();
    if (!nx_file_read("mods/salad/log.txt", NX_LUAU_LOG_FILE_MAX, &data, &len))
        return 0;
    int found = len > 2 && !memcmp(data + len - 3, number, 2);
    free(data);
    return found;
}

static nx_net *hosts(nx_ctx *ctx, const char *const *order, char invite[65], int variant)
{
    uint8_t key[16], wires[8], clash[NX_NET_TAG_LEN];
    int slot, coop, slots[8], n = 0;
    char was = nx.hash[0];
    if (variant)
        nx.hash[0] = was == '0' ? '1' : '0';
    nx_net *host = peer_new(ctx, &slot, &coop);
    nx.hash[0] = was;
    const nx_net_field n8 = {"n", NX_NET_U8};
    assert(host && nx_coop_define(host, coop) && !strcmp(host->mods[3].id, "salad") && !nx_net_define(host, 3, "hi", &n8, 1, 1, 0));
    for (; order[n]; ++n) {
        slots[n] = slot_of(order[n]);
        for (wires[n] = 0; strcmp(host->mods[wires[n]].id, order[n]); ++wires[n])
            ;
    }
    nx_match_tag(slots, n, clash);
    nx_net_order_set(host, wires, n, clash);
    assert(!nx_net_host(host, 0, MATCH_PORT, "Host", "_lobby", nx_net_now_ms()) && !nx_net_session_key(host, key));
    assert(!nx_net_join_code_format(0x7f000001, MATCH_PORT, key, invite));
    return host;
}

static void joins(nx_ctx *ctx, const char *const *order, int variant, int state)
{
    char invite[65];
    nx_net *host = hosts(ctx, order, invite, variant);
    assert(nx_session_join(invite, 0) && both_until(ctx, host, settled, NULL));
    assert(nx_session_state() == state);
    if (state == NX_NET_JOINED) {
        const nx_net_value value = {.num = 77};
        assert(slot_of("salad") == 4 && nx_net_send(host, 3, NX_NET_TO_ALL, 0, &value, 1) && both_until(ctx, host, salad_heard, "77"));
    }
    nx_session_leave();
    nx_net_leave(host);
    nx_net_destroy(host);
}

static const char *with_mark(char out[600], const char *body)
{
    uint8_t sum[32];
    nx_sha256(body, strlen(body), sum);
    sprintf(out, "# The order of a host you wanted to join. Your own order is in loadorder.mine.txt. %02x%02x%02x%02x\n%s", sum[0], sum[1], sum[2],
            sum[3], body);
    return out;
}

static void comes_back(nx_ctx *ctx)
{
    nx_match_clear();
    make_dir("online");
    for (int answer = 0; answer < 3; ++answer) {
        char invite[65], saved[80];
        assert(!nx_net_join_code_format(0x7f000001, 36241, (const uint8_t *)"sixteen letters!", invite));
        snprintf(saved, sizeof saved, "join %s\n", invite);
        put("mods/join.txt", saved);
        assert(!nx_mod_menu.init(ctx) && nx_file_missing("mods/join.txt"));
        shows("This code leads directly to the host. The");
        assert(drew("host sees your IP address, and you see the") && !nx_session_state());
        press(-1);
        assert(drew("This code leads directly to the host. The") && !nx_session_state());
        press(answer == 0 ? BACK : answer == 1 ? SAY_NO : SAY_YES);
        assert(nx_session_state() == (answer < 2 ? NX_NET_NONE : NX_NET_JOINING) && !online.joined[0]);
        press(-1);
        assert(!drew("This code leads directly to the host. The"));
    }
    nx_session_leave();
    ctx->visiting = again_can = 1;
    shows("Join the last session again");
    assert(drew("Back to my mods"));
    press(LAST_SESSION);
    assert(drew("This code leads directly to the host. The") && !nx_session_state());
    press(SAY_YES);
    assert(nx_session_state() == NX_NET_JOINING);
    nx_session_leave();
    ctx->visiting = again_can = 0;
    put("mods/join.txt", "K7QM-2XRA-7ZN4");
    assert(!nx_mod_menu.init(ctx));
    shows("Join session");
    assert(!online.joined[0]);
    press(BACK);
    put("mods/join.txt", "join K7QM-2XRA-7ZN4\n");
    assert(!nx_mod_menu.init(ctx) && nx_file_missing("mods/join.txt"));
    press(-1);
    assert(!strcmp(online.joined, "K7QM-2XRA-7ZN4") && online.view.step == NX_ONLINE_KNOCKING);
    online.view.step = NX_ONLINE_FAILED;
    ctx->visiting = again_can = 1;
    online.joined[0] = 0;
    shows("Back to my mods");
    assert(drew("Join the last session again"));
    press(LAST_SESSION);
    assert(!strcmp(online.joined, "K7QM-2XRA-7ZN4") && online.view.step == NX_ONLINE_KNOCKING);
    ctx->visiting = again_can = 0;
    online.view.step = NX_ONLINE_FAILED;
    shows("Enter another code");
    press(BACK);
    online.joined[0] = 0;
    press(-1);
    assert(!online.joined[0] && nx_file_missing("mods/join.txt"));
    press(BACK);
    press(BACK);
    put("mods/join.txt", "K7QM-2XRA-7ZN4\nmore");
    assert(!nx_mod_menu.init(ctx) && nx_file_missing("mods/join.txt"));
    press(-1);
    assert(!online.joined[0]);
}

static void stop_guest(nx_ctx *ctx)
{
    nx_mod_net.shutdown(ctx);
    nx_mod_luau.shutdown(ctx);
    nx_mod_gamedata.shutdown(ctx);
    nx_mod_campaign.shutdown(ctx);
    nx_mod_filter.shutdown(ctx);
    nx_mod_vfs.shutdown(ctx);
    nx_mod_mods.shutdown(ctx);
}

static void start_guest(nx_ctx *ctx)
{
    nx.restart = 0;
    assert(!nx_mod_mods.init(ctx) && !nx_mod_vfs.init(ctx) && !nx_mod_filter.init(ctx) && !nx_mod_campaign.init(ctx));
    assert(!nx_mod_gamedata.init(ctx) && !nx_mod_menu.init(ctx) && !nx_mod_luau.init(ctx) && !nx_mod_net.init(ctx));
}

static void one_restart(nx_ctx *ctx)
{
    static const char *const reversed[] = {"apple", "zebra", "plain", "fruit", "salad", NULL};
    static const char own[] = "zebra\nspare\napple\nplain\nfruit\nsalad\n";
    char invite[65];
    nx_net *host = hosts(ctx, reversed, invite, 0);
    nx_get_mod *m = job_list.mods;
    strcpy(m->id, "zebra");
    memcpy(m->manifest, nx.set.mods[record("zebra")].manifest_hash, 32);
    stop_guest(ctx);
    assert(!rename("mods/fruit", "fruit") && !rename("mods/zebra", "zebra"));
    mod("zebra", "scope=global\n");
    put("mods/zebra/mod.txt", "format=1\nid=zebra\ntitle=zebra\nversion=1.2.2\nscope=global\n");
    put("mods/spare/mod.txt", "format=1\nid=spare\ntitle=spare\nversion=1.2.3\nscope=global\nconflicts=zebra\n");
    put("mods/salad/assets/data/shared.txt", "older");
    put("mods/plain/scripts/main.luau", "error('broken')");
    put("mods/active.txt", "format=1\nenabled=zebra,spare,apple,plain,salad\n");
    put("mods/loadorder.txt", own);
    start_guest(ctx);
    job_ready = again_can = 1;
    agains = 0;
    press(0);
    press(MULTIPLAYER);
    press(JOIN);
    press(CLEAR_FIELD);
    type(invite);
    press(36);
    assert(drew("This code leads directly to the host. The") && !nx_session_state());
    press(SAY_YES);
    assert(both_until(ctx, host, settled, NULL) && !nx_session_state());
    assert(nx_match_todo() == (NX_MATCH_CHANGE | NX_MATCH_GET | NX_MATCH_UPDATE));
    uint8_t wires[NX_NET_MODS_MAX];
    assert(nx_net_host_order(nx_session_net(), wires) == 5 && !memcmp(wires, "\0\4\2\1\3", 5));
    nx_net *mine = nx_session_net();
    uint8_t packet[17 + NX_NET_DETAIL_MAX] = {0};
    nxn_hdr h = {.type = NXN_T_REJECT, .ack = 5, .payload = packet, .len = (uint16_t)(17 + mine->nhost_detail + 5)};
    nxn_reject_p reply;
    packet[16] = NXN_REJ_MODS;
    memcpy(packet + 17, mine->host_detail, mine->nhost_detail + 5);
    assert(nxn_dec_reject(&h, &reply));
    --h.len;
    assert(!nxn_dec_reject(&h, &reply));
    ++h.len;
    packet[h.len - 1] = 0;
    assert(!nxn_dec_reject(&h, &reply));
    h.ack = 0;
    assert(!nxn_dec_reject(&h, &reply));
    h.len -= 5;
    assert(nxn_dec_reject(&h, &reply));
    nx_net_about rows[5];
    int total;
    assert(nx_net_host_mods(mine, rows, 5, &total) == 5 && total == 5);
    line_is("\"plain\" cannot run. See its page under MODS.");
    put("mods/plain/scripts/main.luau", "on('pickup',function() end)");
    put("mods/salad/assets/data/shared.txt", "salad");
    press(GET_BUTTON);
    assert(!rename("fruit", "mods/fruit"));
    assert(!remove("mods/fruit/assets/data/shared.txt"));
    job_view = (nx_job_view){.state = NX_JOB_DONE, .listed = 1, .looked = 2, .mod = 1};
    job_list.count = 2;
    strcpy(m[1].id, "fruit");
    strcpy(m[1].title, "Fruit");
    m[1].fits = 1;
    job_local[1].state = NX_GET_SAME;
    ++job_added;
    press(FIRST_GET + 1);
    job_view.state = NX_JOB_DONE;
    job_view.before = NX_GET_OTHER_MAKER;
    shows("Your old copy is in modsget/kept.");
    assert(drew("Choose Enable to use this mod."));
    press(TURN_ON);
    assert(nx_menu_listed("fruit") && nx_match_blocked());
    line_is("\"plain\" is switched on now. Start the game again.");
    assert(nx.set.mods[record("plain")].issue.code == NX_MOD_RUNTIME && nx_script_stopped(slot_of("plain")));
    line_is("\"fruit\" 1.2.3: a file is not the same as the host's. Get this mod again.");
    shows("Check Multiplayer before restarting.");
    press(START_AGAIN_HERE);
    assert(!agains && nx_file_missing("mods/join.txt"));
    update_there = 1;
    press(UPDATE_HERE);
    shows("Updates");
    assert(!make_dir("modsget/ready") && !rename("zebra", "modsget/ready/zebra"));
    job_local[0].state = NX_GET_WAITING;
    staged_count = 1;
    update_view = (nx_update_view){.state = NX_UPDATE_READY, .mods = 1};
    ++m->manifest[0];
    ++job_added;
    press(-1);
    assert(nx_match_blocked() && !agains);
    --m->manifest[0];
    ++job_added;
    skipped_ms += 600;
    shows("Check mods");
    assert(drew("Update ready. Check Multiplayer"));
    press(AGAIN_BUTTON);
    update_there = 0;
    press(-1);
    assert(nx_match_blocked() && !nx_match_takes());
    press(START_AGAIN_HERE);
    assert(!agains && nx_file_missing("mods/join.txt"));
    put("mods/fruit/assets/data/shared.txt", "fruit");
    nx_menu_changed();
    shows("Use the host's order");
    assert(nx_match_takes() && nx_menu_set()->enabled_count == 5 && nx.set.enabled_count == 4);
    assert(nx_slot(0)->manifest.version.patch == 2 && !agains && text_is("mods/loadorder.txt", own));
    job_view = (nx_job_view){.state = NX_JOB_FAILED};
    staged_count = -1;
    nx_menu_changed();
    shows("Check again");
    assert(!drew("Use the host's order") && nx_file_missing("mods/join.txt"));
    staged_count = 1;
    press(MODS_BUTTON);
    shows("Use the host's order");
    press(TAKE);
    shows("conflicts with spare");
    assert(!agains && text_is("mods/loadorder.txt", own) && nx_file_missing("mods/join.txt"));
    assert(nx_menu_switch("spare", 0));
    press(-1);
    press(BACK);
    press(JOIN);
    press(CLEAR_FIELD);
    type("K7QM-2XRA-7ZN4");
    press(36);
    assert(!nx_match_lines() && online.view.step == NX_ONLINE_KNOCKING);
    online.view.step = NX_ONLINE_FAILED;
    online.view.why = NX_WHY_NO_GAME;
    press(BACK);
    assert(!nx_match_takes() && !nx_match_lines());
    press(JOIN);
    press(CLEAR_FIELD);
    type(invite);
    press(36);
    press(SAY_YES);
    assert(both_until(ctx, host, settled, NULL) && nx_match_takes());
    ctx->in_level = 1;
    press(TAKE);
    assert(!agains && !nx_file_missing("mods/join.txt"));
    press(OWN);
    assert(nx_file_missing("mods/join.txt") && text_is("mods/loadorder.txt", own));
    press(LAST_SESSION);
    press(SAY_YES);
    assert(both_until(ctx, host, settled, NULL) && nx_match_takes());
    put("mods/join.txt", "join K7QM-2XRA-7ZN4\n");
    press(NO);
    assert(nx_file_missing("mods/join.txt") && !agains);
    ctx->in_level = 0;
    press(LAST_SESSION);
    press(SAY_YES);
    assert(both_until(ctx, host, settled, NULL) && nx_match_takes());
    nx_match_mods(rows, 4, 5);
    assert(!nx_match_blocked() && !nx_match_takes());
    again_can = 0;
    shows("Save code");
    press(START_AGAIN_HERE);
    assert(!agains && !nx_file_missing("mods/join.txt"));
    press(START_AGAIN_HERE);
    assert(nx_file_missing("mods/join.txt"));
    press(LAST_SESSION);
    press(SAY_YES);
    assert(both_until(ctx, host, settled, NULL));
    nx_match_mods(rows, 5, 5);
    shows("Save code");
    press(START_AGAIN_HERE);
    assert(!agains && !nx_file_missing("mods/join.txt"));
    press(LAST_SESSION);
    press(SAY_YES);
    assert(nx_file_missing("mods/join.txt") && both_until(ctx, host, settled, NULL));
    again_can = 1;
    assert(!make_dir("mods/join.txt"));
    put("mods/join.txt/keep", "keep");
    press(TAKE);
    shows("Could not save the code");
    assert(!agains && text_is("mods/loadorder.txt", own));
    assert(!remove("mods/join.txt/keep") && !rmdir("mods/join.txt"));
    no_writing = 1;
    press(TAKE);
    no_writing = 0;
    assert(!agains && nx_file_missing("mods/join.txt") && text_is("mods/loadorder.txt", own));
    press(TAKE);
    assert(agains == 1 && nx_file_missing("mods/join.txt") && text_is("mods/loadorder.txt", own));
    press(TAKE);
    assert(agains == 2 && !nx_file_missing("mods/join.txt") && text_is("mods/loadorder.mine.txt", own));
    stop_guest(ctx);
    assert(!rename("mods/zebra", "old") && !rename("modsget/ready/zebra", "mods/zebra"));
    staged_count = 0;
    memset(&job_view, 0, sizeof job_view);
    start_guest(ctx);
    assert(nx_file_missing("mods/join.txt") && !nx_session_state());
    for (int i = 0; reversed[i]; ++i)
        assert(!strcmp(nx_slot(i)->folder, reversed[i]));
    press(-1);
    assert(drew("This code leads directly to the host. The") && !nx_session_state());
    press(SAY_YES);
    assert(both_until(ctx, host, settled, NULL) && nx_session_state() == NX_NET_JOINED);
    nx_session_leave();
    nx_net_destroy(host);
    char prior[600];
    with_mark(prior, "apple\nspare\nzebra\nplain\nfruit\nsalad\n");
    assert(text_is("mods/loadorder.txt", prior));
    put("mods/spare/mod.txt", "format=1\nid=spare\ntitle=spare\nversion=1.2.3\nscope=global\nconflicts=apple\n");
    for (int edit = 0; edit < 2; ++edit) {
        press(JOIN);
        press(CLEAR_FIELD);
        type("K7QM-2XRA-7ZN4");
        press(36);
        assert(online.view.step == NX_ONLINE_KNOCKING);
        nx_online_leave();
        int other[] = {slot_of("zebra"), slot_of("apple"), slot_of("plain"), slot_of("fruit"), slot_of("salad")};
        nx_match_order(other, 5);
        if (!edit) {
            const char newer[] = "format=1\nid=fruit\ntitle=fruit\nversion=1.2.4\nscope=global\n";
            assert(!make_dir("modsget/ready/fruit"));
            put("modsget/ready/fruit/mod.txt", newer);
            strcpy(m->id, "fruit");
            nx_sha256(newer, sizeof newer - 1, m->manifest);
            staged_count = 1;
            int attempts = agains;
            press(TAKE);
            shows("you have version 1.2.4, the host has 1.2.3");
            assert(!nx_match_takes() && agains == attempts && nx_file_missing("mods/join.txt") && text_is("mods/loadorder.txt", prior));
            staged_count = 0;
            assert(!remove("modsget/ready/fruit/mod.txt") && !rmdir("modsget/ready/fruit"));
            assert(nx_menu_switch("spare", 1));
            press(TAKE);
            shows("conflicts with spare");
            assert(nx_file_missing("mods/join.txt") && text_is("mods/loadorder.txt", prior));
            assert(nx_menu_switch("spare", 0));
        }
        press(TAKE);
        assert(!nx_file_missing("mods/join.txt") && text_is("mods/loadorder.mine.txt", own));
        stop_guest(ctx);
        start_guest(ctx);
        press(-1);
        assert(online.view.step == NX_ONLINE_KNOCKING && nx_file_missing("mods/join.txt"));
        if (edit)
            put("mods/loadorder.txt", "# edited\nplain\n");
        online.view.step = NX_ONLINE_FAILED;
        online.view.why = NX_WHY_NO_GAME;
        shows("Enter another code");
        assert(text_is("mods/loadorder.txt", edit ? "# edited\nplain\n" : prior));
        assert(text_is("mods/loadorder.mine.txt", own));
        if (!edit)
            shows("Your previous order will apply next time");
        press(BACK);
    }
    job_ready = again_can = agains = 0;
}

static void order_page(nx_ctx *ctx)
{
    static const char *const harmless[] = {"zebra", "plain", "apple", "fruit", "salad", NULL};
    static const char *const reversed[] = {"apple", "zebra", "plain", "fruit", "salad", NULL};
    static const char own[] = "# mine\r\nzebra\nspare\nsalad\napple";
    char text[600];
    *binding(&nx_mod_menu, "menu.frame")->orig = original_frame;
    menu_open = 1;
    joins(ctx, harmless, 0, NX_NET_JOINED);
    assert(!nx_match_lines());
    press(0);
    press(MULTIPLAYER);
    put("mods/loadorder.txt", own);
    joins(ctx, reversed, 0, NX_NET_NONE);
    assert(strstr(nx_session_note(), "in another order") && !nx_session_behind());
    line_is("\"zebra\" and \"apple\" change the same thing, and the host has them the other way round.");
    assert(nx_match_lines() == 1 && text_is("mods/loadorder.txt", own) && nx_file_missing("mods/loadorder.mine.txt"));
    shows("Your order is saved. Use My order back here to restore it.");
    assert(drew("then restart the game to retry your join code") && !agains);
    press(NO);
    assert(!agains && nx_file_missing("mods/join.txt") && text_is("mods/loadorder.txt", own));
    joins(ctx, reversed, 0, NX_NET_NONE);
    assert(!make_dir("mods/join.txt"));
    put("mods/join.txt/keep", "keep");
    press(NO);
    shows("Could not remove mods/join.txt");
    assert(!remove("mods/join.txt/keep") && !rmdir("mods/join.txt"));
    joins(ctx, reversed, 0, NX_NET_NONE);
    press(BACK);
    shows("Join with the host's mods for one game.");
    assert(drew("You cannot join yet, because of the order of your mods.") && drew("See why"));
    press(WHY);
    shows("change the same thing");
    press(BACK);
    press(BACK);
    press(MULTIPLAYER);
    shows("change the same thing");

    joins(ctx, reversed, 0, NX_NET_NONE);
    again_can = agains = 1;
    shows("The game restarts once and retries your join code.");
    press(TAKE);
    assert(agains == 2 && nx.restart && text_is("mods/loadorder.mine.txt", own));
    assert(text_is("mods/loadorder.txt", with_mark(text, "apple\nzebra\nplain\nfruit\nsalad\nspare\n")));
    nx_mod_set next;
    assert(!nx_mod_discover(&next, "mods", 0, NULL, NULL) && next.enabled_count == 5);
    for (int i = 0; reversed[i]; ++i)
        assert(!strcmp(next.mods[next.order[i]].folder, reversed[i]));
    nx_mod_set_free(&next);
    shows("Your game has the host's order now.");
    assert(drew("You're using the host's mod order. Your own order is saved."));

    joins(ctx, reversed, 0, NX_NET_NONE);
    press(TAKE);
    assert(text_is("mods/loadorder.mine.txt", own) && nx_match_kept());
    press(OWN);
    assert(text_is("mods/loadorder.txt", own) && nx_file_missing("mods/loadorder.mine.txt"));
    shows("Your mod order is restored. Restart the game to use it.");
    assert(drew("Join with the host's mods for one game."));
    agains = 0;
    press(START_AGAIN_HERE);
    assert(agains == 1);

    joins(ctx, reversed, 0, NX_NET_NONE);
    press(TAKE);
    with_mark(text, "apple\nzebra\nplain\nfruit\nsalad\nspare\n");
    strcat(text, "# by hand\n");
    put("mods/loadorder.txt", text);
    nx_match_moved();
    assert(!nx_match_kept());
    joins(ctx, reversed, 0, NX_NET_NONE);
    press(TAKE);
    assert(text_is("mods/loadorder.mine.txt", text) && nx_match_kept());
    put("mods/loadorder.txt", own);
    nx_match_moved();

    joins(ctx, reversed, 0, NX_NET_NONE);
    press(TAKE);
    assert(nx_match_kept() && nx_menu_move(record("zebra"), 1) && !nx_match_kept());
    snprintf(text, sizeof text, "apple\nspare\nplain\nzebra\nfruit\nsalad\n");
    assert(text_is("mods/loadorder.txt", text));
    joins(ctx, reversed, 0, NX_NET_NONE);
    press(TAKE);
    assert(text_is("mods/loadorder.mine.txt", text));

    assert(!remove("mods/loadorder.txt") && !remove("mods/loadorder.mine.txt"));
    nx_match_moved();
    joins(ctx, reversed, 0, NX_NET_NONE);
    press(TAKE);
    assert(nx_match_kept() && text_is("mods/loadorder.mine.txt", ""));
    press(OWN);
    assert(!nx_match_kept() && nx_file_missing("mods/loadorder.txt") && nx_file_missing("mods/loadorder.mine.txt"));

    joins(ctx, reversed, 0, NX_NET_NONE);
    no_writing = 1;
    press(TAKE);
    no_writing = 0;
    assert(nx_match_lines() && nx_file_missing("mods/loadorder.txt"));
    shows("Could not write mods/loadorder.txt.");
    press(BACK);
    again_can = agains = 0;

    joins(ctx, harmless, 1, NX_NET_NONE);
    line_is("The names and versions are the same, but a file is not. Copy the mod folders of the host.");
    shows("The mods are not the same.");
    press(WHY);
    press(MODS_BUTTON);
    assert(drew("If mods clash, the lower one wins."));
    press(MULTIPLAYER);
    shows("a file is not.");
    press(BACK);
    press(BACK);
    press(BACK);
}

static void refusals_told(nx_ctx *ctx)
{
    static const uint16_t old[4] = {0}, beta[4] = {2, 0, 0, 1}, older[4] = {1, 1, 0, 3};
    uint8_t key[16];
    char invite[65];
    uint32_t ip;
    uint16_t port;
    int slot, coop;
    nx.hash[0] ^= 1;
    nx_net *peer = peer_new(ctx, &slot, &coop);
    nx.hash[0] ^= 1;
    assert(peer && nx_coop_define(peer, coop) && !nx_session_host("0.0.0.0", "127.0.0.1", MATCH_PORT) && nx_session_code(invite));
    assert(!nx_net_join_code_parse(invite, strlen(invite), &ip, &port, key));
    assert(!nx_net_join(peer, 0, ip, port, key, "K\"im", nx_net_now_ms()));
    assert(both_until(ctx, peer, noted, "could not join") && !strcmp(last_log, nx_session_note()));
    assert(!strcmp(last_log, "\"K'im\" could not join: you do not both have the same mods. The other game says who has to change what."));
    assert(!nx_session_behind());
    nx_net *mine = nx_session_net();
    mine->cb.refused(NULL, "", "version", old);
    assert(!strcmp(last_log, "Somebody could not join: you have Nextural " NX_VERSION ", the other one has an older one.") && !nx_session_behind());
    mine->cb.refused(NULL, "Kim", "version", beta);
    assert(strstr(last_log, "the other one has 2.0.0-beta.1.") && nx_session_behind() == 1);
    mine->cb.refused(NULL, "Kim", "version", older);
    assert(strstr(last_log, "the other one has 1.1.0-beta.3.") && !nx_session_behind());
    mine->cb.refused(NULL, "Kim", "version", mine->version);
    assert(strstr(last_log, "Different network versions. Install the same build on both computers.") && !nx_session_behind());
    for (size_t i = 1; i < NXN_REJ_COUNT; ++i) {
        if (i == NXN_REJ_VISIT)
            continue;
        static const char *const all[] = {"", "full", "build", "mods", "schema", "version", "banned", "busy", "signed", "order"};
        mine->cb.refused(NULL, "WWWWWWWWWWWWWWWWWWWWWWWW", all[i], beta);
        assert((i == NXN_REJ_VERSION) == !!strstr(last_log, "you have Nextural") && last_log[strlen(last_log) - 1] == '.');
    }
    static const char last[] = "More players could not join. This session writes no more of them down.";
    unsigned before = logs;
    for (int i = 0; i < 100; ++i)
        mine->cb.refused(NULL, "Kim", i % 2 ? "banned" : "version", beta);
    assert(logs == before + 51 - 4 - 2 && !strcmp(last_log, last));
    before = logs;
    for (int i = 0; i < 100; ++i)
        mine->cb.refused(NULL, "Kim", "full", beta);
    assert(logs == before + 51 - 1 - 7 && !strcmp(last_log, last));
    mine->host_code = NXN_REJ_VERSION;
    mine->nhost_detail = sizeof mine->version;
    memcpy(mine->host_detail, mine->version, mine->nhost_detail);
    mine->cb.session_end(NULL, "version");
    assert(!strcmp(nx_session_note(), "Refused: your copies of Nextural " NX_VERSION " use different network versions. "
                                      "Install the same build on both computers.") && !nx_session_behind());
    for (mine->unproven = 0; mine->unproven < 2; ++mine->unproven) {
        mine->cb.session_end(NULL, "banned");
        assert(!!strstr(nx_session_note(), "somebody else in your home") == mine->unproven);
        assert(!!strstr(nx_session_note(), "start Steam") == mine->unproven && strstr(nx_session_note(), mine->unproven ? "The host can let you in." : "Banned players"));
    }
    nx_session_leave();
    nx_net_destroy(peer);
}
#endif

static void differences(void)
{
    static nx_net_about rest[6];
    static nx_net_about host[7] = {{"apple", "Evil", {1, 2, 3}, {0}, 0},
                                   {"fruit", "x", {1, 2, 4}, {0}, 0},
                                   {"gone", "Join evil.com now! \"Refused\"", {4, 5, 6}, {0}, 0},
                                   {"nameless", "", {1, 0, 0}, {0}, 0},
                                   {"plain", "x", {1, 2, 3}, {0}, 1},
                                   {"spare", "x", {1, 2, 2}, {0}, 0},
                                   {"zebra", "x", {1, 2, 3}, {0}, 0}};
    memcpy(host[0].mark, nx.set.mods[record("apple")].mark, 4);
    memcpy(host[4].mark, nx.set.mods[record("plain")].mark, 4);
    nx_match_mods(host, 7, 7);
    assert(nx_match_lines() == 8 && nx_match_todo() == (NX_MATCH_UPDATE | NX_MATCH_GET | NX_MATCH_CHANGE));
    line_is("\"fruit\": the host has version 1.2.4, you have 1.2.3. Update yours.");
    line_is("You do not have \"Join evilcom now Refused\" 4.5.6. Ask the host for the folder \"gone\" from the game's folder \"mods\", "
            "and put it into your folder \"mods\".");
    job_ready = 1;
    nx_match_refresh();
    line_is("You do not have \"nameless\" 1.0.0. Look under Get mods. Or ask the host for the folder \"nameless\" from the game's "
            "folder \"mods\", and put it into your folder \"mods\".");
    line_is("The script of \"plain\" stopped at the host. The host has to start the game again.");
    line_is("\"spare\": you have version 1.2.3, the host has 1.2.2. The host has to update it.");
    line_is("\"spare\" is switched off in your game. Switch it on.");
    line_is("\"zebra\" 1.2.3: a file is not the same as the host's. Get this mod again.");
    line_is("The host does not have \"salad\" 1.2.3 switched on. Switch it off in your game.");
    nx_match_mods(host, 1, 3);
    assert(nx_match_lines() == 1);
    line_is("The host has 2 more mods. They did not fit into this list.");
    nx_match_mods(host, -1, 0);
    assert(nx_match_lines() == 1);
    line_is("The host's game does not say what is different. Compare your mods with the host's.");
    nx_match_mods(host, 7, 7);
    menu_open = 1;
    *binding(&nx_mod_menu, "menu.frame")->orig = original_frame;
    press(0);
    press(MULTIPLAYER);
    shows("You cannot join yet. The mods are not the same. There are 8 differences. Here are 1 to 4.");
    assert(drew("Get mods"));
    press(NEXT);
    shows("The host does not have \"salad\" 1.2.3 switched on.");
    assert(drew("Here are 5 to 8."));

    assert(!make_dir("mods/gone") && nx_menu_switch("spare", 1) && nx_menu_switch("salad", 0));
    put("mods/gone/mod.txt", "x");
    put("mods/fruit/mod.txt", "format=1\nid=fruit\ntitle=fruit\nversion=1.2.4\nscope=global\n");
    nx.restart = 0;
    press(MODS_BUTTON);
    shows("fruit  1.2.3, then 1.2.4");
    assert(nx.restart);
    nx.notice[0] = 0;
    ((nx_ctx *)(uintptr_t)nx.ctx)->mode = NX_MODE_MENU_ONLY;
    press(MULTIPLAYER);
    assert(!strncmp(nx.notice, "Multiplayer needs at least", 26) && drew("Campaigns"));
    ((nx_ctx *)(uintptr_t)nx.ctx)->mode = NX_MODE_MODDED;
    press(MULTIPLAYER);
    line_is("\"spare\" is switched on now. Start the game again.");
    line_is("\"salad\" is switched off now. Start the game again.");
    line_is("\"fruit\" 1.2.4: a file is not the same as the host's. Get this mod again.");
    line_is("\"gone\" cannot run. See its page under MODS.");
    put("mods/gone/mod.txt", "format=1\nid=gone\ntitle=Gone\nversion=4.5.6\nscope=global\n");
    assert(nx_menu_scan());
    nx_match_refresh();
    line_is("\"Gone\" is switched off in your game. Switch it on.");
    assert(nx_menu_switch("gone", 1));
    press(-1);
    nx_net_about *own = memcpy(rest, (const nx_net_about[]){host[0], host[1], host[2], host[4], host[5], host[6]}, sizeof rest);
    own[3].stopped = 0;
    own[4].version[2] = 3;
    nx_mod_set next;
    nx_vfs_index *index;
    char hash[65];
    assert(!nx_mod_discover(&next, "mods", 0, NULL, NULL) && !nx_mod_build_index(&next, &index, NULL, NULL));
    assert(!nx_mod_set_hash(&next, index, hash));
    for (size_t i = 0; i < NX_COUNT(rest); ++i)
        for (size_t j = 0; j < next.count; ++j)
            if (!strcmp(own[i].id, next.mods[j].folder))
                memcpy(own[i].mark, next.mods[j].mark, sizeof own[i].mark);
    nx_vfs_index_free(index);
    nx_mod_set_free(&next);
    nx_match_mods(own, 6, 6);
    line_is("\"Gone\" is switched on now. Start the game again.");
    line_is("\"fruit\" has changed now. Start the game again.");
    assert(nx_match_lines() == 4 && nx_match_todo() == NX_MATCH_RESTART);
    shows("Save the code, then restart by hand to join.");
    press(BACK);
    assert(drew("The name other players see") && drew("See why") && drew("The mods are not the same."));
    assert(nx_menu_switch("gone", 0) && nx_menu_switch("spare", 0) && nx_menu_switch("salad", 1));
    assert(!remove("mods/gone/mod.txt") && !rmdir("mods/gone"));
    put("mods/fruit/mod.txt", "format=1\nid=fruit\ntitle=fruit\nversion=1.2.3\nscope=global\n");
    job_ready = nx.restart = 0;
    nx_match_clear();
    press(BACK);
    press(BACK);
}

static void only_the_host(void)
{
    static nx_net_about host[5];
    static const char *const ids[] = {"apple", "fruit", "plain", "salad", "zebra"};
    for (int i = 0; i < 5; ++i) {
        strcpy(host[i].id, ids[i]);
        memcpy(host[i].version, (const uint16_t[3]){1, 2, i == 1 ? 1 : 3}, sizeof host[i].version);
        memcpy(host[i].mark, nx.set.mods[record(ids[i])].mark, 4);
    }
    nx_match_mods(host, 5, 5);
    assert(nx_match_lines() == 1 && !nx_match_todo());
    line_is("\"fruit\": you have version 1.2.3, the host has 1.2.1. The host has to update it.");
    press(0);
    press(MULTIPLAYER);
    shows("Ask the host to change this, then join again.");
    press(NO);
    assert(!nx_match_lines() && nx_file_missing("mods/join.txt"));
    press(BACK);
    press(BACK);
}

static void campaigns_together(nx_ctx *ctx)
{
    static const char *const both[] = {"cave", "dune"};
    char path[64];
    uint8_t one[NX_NET_TAG_LEN], other[NX_NET_TAG_LEN];
    for (int i = 0; i < 2; ++i) {
        mod(both[i], "scope=campaign\nscript=scripts/main.luau\n[campaign main]\ntitle=T\nepisode=e\n[episode e]\ntitle=T\nmaps=one ending\n");
        for (int k = 0; k < 5; ++k) {
            snprintf(path, sizeof path, "mods/%s/%s", both[i], (const char *[]){"maps", "maps/map_one", "scripts", "assets", "assets/data"}[k]);
            assert(!make_dir(path));
        }
        snprintf(path, sizeof path, "mods/%s/scripts/main.luau", both[i]);
        put(path, "on('pickup',function() end)");
    }
    for (int files = 0; files < 2; ++files) {
        if (files) {
            put("mods/cave/assets/data/both.txt", "cave");
            put("mods/dune/assets/data/both.txt", "dune");
        }
        nx_mod_filter.shutdown(ctx);
        nx_mod_mods.shutdown(ctx);
        put("mods/active.txt", "format=1\nenabled=cave,dune,plain\n");
        put("mods/loadorder.txt", "plain\ncave\ndune\n");
        assert(!nx_mod_mods.init(ctx) && !nx_mod_vfs.init(ctx) && !nx_mod_filter.init(ctx) && !nx_mod_campaign.init(ctx));
        assert(!nx_mod_gamedata.init(ctx) && !nx_mod_luau.init(ctx));
        assert(slot_of("plain") == 0 && slot_of("cave") == 1 && nx_luau_handles(nx.host, 1, NX_EV_PICKUP) && nx_luau_handles(nx.host, 2, NX_EV_PICKUP));
        nx_match_tag((const int[]){0, 1, 2}, 3, one);
        nx_match_tag((const int[]){0, 2, 1}, 3, other);
        assert(!memcmp(one, other, sizeof one) == !files);
        nx_match_tag((const int[]){1, 0, 2}, 3, other);
        assert(memcmp(one, other, sizeof one));
        nx_match_order((const int[]){1, 0, 2}, 3);
        line_is("\"plain\" and \"cave\" change the same thing, and the host has them the other way round.");
        nx_match_order((const int[]){0, 2, 1}, 3);
        line_is(files ? "\"cave\" and \"dune\" change the same thing, and the host has them the other way round."
                      : "The host has the same mods in another order, and with these mods the order makes a difference.");
        nx_match_clear();
        nx_mod_luau.shutdown(ctx);
        nx_mod_gamedata.shutdown(ctx);
        nx_mod_campaign.shutdown(ctx);
        nx_mod_vfs.shutdown(ctx);
    }
}

static void test_handover(void)
{
    char folder[128];
    const char *code = "K7QM-2XRA-7ZN4";
    int direct;
    assert(!nx_visit_place(code));
    nx_visit_hold(42);
    assert(!nx_visit_begin("./", folder, sizeof folder, 1));
    assert(!nx_visit_place("another room") && nx_visit_place(code) == 42);
    nx_visit_hold(0);
    assert(!nx_visit_begin("./", folder, sizeof folder, 1) && !nx_visit_place(code));

    nx_get_mod fruit = {.id = "fruit"};
    assert(!nx_visit_local("./", &fruit, 0));
    assert(!nx_visit_folder("./", 123, &fruit, 1, 1));
    assert(!nx_visit_put("./", 123, &fruit, NULL, 0, NULL));
    nx_trip.number = 123;
    nx_trip.offer.count = 1;
    strcpy(nx_trip.offer.mods[0].id, "fruit");
    memcpy(nx_trip.offer.mods[0].tree, fruit.tree, 32);
    again_can = agains = 1;
    assert(nx_visit_restart(code, 1) == 1);
    assert(!nx_visit_begin("./", folder, sizeof folder, 1) && nx_file_missing("mods/visit.txt"));
    again_can = agains = 0;
    assert(!nx_visit_restart(code, 1));
    assert(nx_visit_begin("./", folder, sizeof folder, 1));
    assert(!strcmp(folder, "./modsget/visit-0000007b"));
    assert(!strcmp(nx_visit_code(&direct), code) && direct);
    assert(!nx_visit_begin("./", folder, sizeof folder, 1));
    assert(!nx_visit_restart(code, 0));
    put("modsget/visit-0000007b/loadorder.txt", "zebra");
    assert(!nx_visit_begin("./", folder, sizeof folder, 1) && nx_file_missing("mods/visit.txt"));
    assert(!nx_visit_restart(code, 0));
    nx_visit_cancel();
    assert(nx_file_missing("mods/visit.txt"));
}

static void test_match(nx_ctx *ctx)
{
    mod("zebra", "scope=global\ngamedata=gamedata/a.gd\n");
    mod("apple", "scope=global\ngamedata=gamedata/a.gd\n");
    mod("plain", "scope=global\nscript=scripts/main.luau\nscript_required=1\n");
    mod("fruit", "scope=global\n");
    mod("salad", "scope=global\nscript=scripts/main.luau\nnet=host_authority\n");
    mod("spare", "scope=global\n");
    static const char *const folders[] = {"zebra/gamedata", "apple/gamedata", "plain/scripts", "salad/scripts", "plain/assets", "plain/assets/data",
                                          "fruit/assets", "fruit/assets/data", "salad/assets", "salad/assets/data"};
    char path[64];
    for (size_t i = 0; i < NX_COUNT(folders); ++i) {
        snprintf(path, sizeof path, "mods/%s", folders[i]);
        assert(!make_dir(path));
    }
    put("mods/zebra/gamedata/a.gd", "[player]\njump_speed = 5\n");
    put("mods/apple/gamedata/a.gd", "[player]\njump_speed *= 1.5\n[skill.visitor]\nplayerDmg *= 3\n");
    put("mods/plain/scripts/main.luau", "on('pickup',function() end)");
    put("mods/salad/scripts/main.luau", "on('spawn',function() end)\nnet.define('hi',{n='u8'},{reliable=true})\nnet.on('hi',function(_,p) log.info('hi',p.n) end)");
    put_dot("mods/plain/assets/data/pic.png");
    put_dot("mods/fruit/assets/data/pic.png");
    put("mods/fruit/assets/data/shared.txt", "fruit");
    put("mods/salad/assets/data/shared.txt", "salad");
    put("mods/active.txt", "format=1\nenabled=zebra,apple,plain,fruit,salad\n");
    put("mods/loadorder.txt", "zebra\napple\nplain\nfruit\nsalad\n");
    assert(!nx_mod_mods.init(ctx) && !nx_mod_vfs.init(ctx) && !nx_mod_filter.init(ctx) && !nx_mod_campaign.init(ctx));
    test_handover();
    assert(!nx_mod_gamedata.init(ctx));
    nx_engine_fill_api(&nx.api);
    assert(!nx_mod_luau.init(ctx) && !nx_mod_net.init(ctx));
    assert(slot_of("zebra") == 0 && slot_of("salad") == 4);
    assert(same_outcome("zebra", "apple", "plain", "fruit", "salad") && same_outcome("plain", "zebra", "fruit", "salad", "apple"));
    assert(!same_outcome("apple", "zebra", "plain", "fruit", "salad") && !same_outcome("zebra", "apple", "plain", "salad", "fruit"));
    assert(nx_luau_handles(nx.host, 2, NX_EV_PICKUP) && !nx_luau_handles(nx.host, 4, NX_EV_PICKUP));
    differences();
    only_the_host();
#ifdef NX_TEST_DATAGRAMS
    refusals_told(ctx);
    order_page(ctx);
    comes_back(ctx);
    one_restart(ctx);
#endif
    nx_mod_net.shutdown(ctx);
    nx_mod_luau.shutdown(ctx);
    nx_mod_gamedata.shutdown(ctx);
    nx_mod_campaign.shutdown(ctx);
    nx_mod_vfs.shutdown(ctx);
    campaigns_together(ctx);
    puts("loader match ok");
}
