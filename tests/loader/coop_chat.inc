static void type_line(const char *text, int finish)
{
    assert(nx_chat_begin('T') && nx_chat_typing());
    for (; *text; ++text)
        nx_chat_edit(*text);
    nx_chat_edit(finish);
    assert(!nx_chat_typing() && !*coop.chat.draft);
}

static void incoming(int from, int id, const char *text)
{
    uint8_t data[COOP_CHAT_BYTES];
    size_t n = coop_tell_chat(data, id, text, strlen(text));
    assert(n);
    nx_net_value v = {.str = (const char *)data, .len = n};
    nx_coop_message(from, CHAT, &v, 1);
}

static void check_chat_pad(void)
{
    enum { START = 1 << 7, TRIGGER = 1 << 11, JUMP = 1 };
    const double neutral[4] = {0};
    *nx_chat_pad.orig = read_pad;
    raw_buttons = START | TRIGGER;
    for (int i = 0; i < 4; ++i)
        raw_sticks[i] = (i - 1.5) / 2;
    nx_chat_pad.handler();
    assert(pad_buttons == raw_buttons && !memcmp(pad_sticks, raw_sticks, sizeof pad_sticks));
    assert(nx_chat_begin('T'));
    assert(!pad_buttons && !memcmp(pad_sticks, neutral, sizeof pad_sticks));
    raw_buttons = 0xffff;
    for (int i = 0; i < 4; ++i)
        raw_sticks[i] = -raw_sticks[i];
    nx_chat_pad.handler();
    assert(!pad_buttons && !memcmp(pad_sticks, neutral, sizeof pad_sticks));
    raw_buttons = START | TRIGGER;
    nx_chat_pad.handler();
    nx_chat_edit(27);
    raw_buttons |= JUMP;
    nx_chat_pad.handler();
    assert(pad_buttons == JUMP && !memcmp(pad_sticks, raw_sticks, sizeof pad_sticks));
    raw_buttons = START;
    nx_chat_pad.handler();
    assert(!pad_buttons);
    raw_buttons |= TRIGGER;
    nx_chat_pad.handler();
    assert(pad_buttons == TRIGGER);
    assert(nx_chat_begin('T'));
    nx_chat_edit(13);
    nx_chat_pad.handler();
    assert(!pad_buttons);
    raw_buttons = 0;
    nx_chat_pad.handler();
    raw_buttons = 0xffff;
    nx_chat_pad.handler();
    assert(pad_buttons == raw_buttons);
    raw_buttons = 0;
    memset(raw_sticks, 0, sizeof raw_sticks);
    nx_chat_pad.handler();
}

static void check_chat(void)
{
    present = THIRD;
    nmail = sounded = menu_open = 0;
    begin(HOST);
    run(1);
    assert(nx_chat_enabled() && !nx_chat_begin('X'));
    assert(drew("Press T to chat."));
    check_chat_pad();
    type_line("cancel", 27);
    type_line("   ", 13);
    type_line("a\b", 13);
    incoming(JOINER, 0, "before ready");
    assert(!last(CHAT) && !coop.chat.count);
    people[JOINER].ready = 1;
    incoming(JOINER, THIRD, "spoof");
    assert(!last(CHAT) && !coop.chat.count);
    nx_chat_mute(JOINER, 1);
    incoming(JOINER, 0, "muted");
    assert(nx_chat_muted(JOINER) && !last(CHAT) && !coop.chat.count && !sounded);
    nx_chat_mute(JOINER, 0);
    assert(!nx_chat_muted(JOINER));
    logged[0] = 0;
    incoming(JOINER, 0, "first");
    assert(count_of(CHAT) == 1 && last(CHAT)->to == JOINER && last(CHAT)->blob[0] == JOINER);
    assert(!*logged && sounded == 1 && drew("Player:first"));
    second = "Changed";
    assert(drew("Player:first"));
    second = "Player";
    people[THIRD].ready = 1;
    type_line("hold?\b!", 13);
    assert(count_of(CHAT) == 3 && last(CHAT)->to == THIRD && last(CHAT)->blob[0] == HOST);
    assert(sounded == 1 && drew("Host:hold!"));
    for (int i = 0; i < 8; ++i)
        incoming(JOINER, 0, "same");
    assert(count_of(CHAT) == 11 && sounded == 5 && coop.chat.count == 6);
    incoming(THIRD, 0, "next");
    assert(count_of(CHAT) == 13 && sounded == 6 && !drew("first"));
    assert(nx_chat_begin('T') && drew("first") && strstr(lines, "Say: "));
    nx_chat_edit(27);
    now += COOP_CHAT_MS;
    assert(!drew("next") && !drew("Press T to chat."));
    assert(nx_chat_begin('T') && drew("next"));
    for (int i = 0; i < 130; ++i)
        nx_chat_edit('w');
    nx_chat_edit(0xff);
    assert(strlen(coop.chat.draft) == COOP_CHAT_MAX);
    nx_chat_edit(13);
    assert(last(CHAT)->v[0].len == COOP_CHAT_BYTES);
    strcpy(chat_temp, "old");
    assert(nx_chat_toggle() && !strcmp(chat_setting, "off T\n") && !nx_chat_enabled());
    assert(!nx_chat_begin('T') && !drew("next"));
    incoming(JOINER, 0, "still relayed");
    assert(count_of(CHAT) == 17 && !coop.chat.count && sounded == 6);
    short_write = 1;
    assert(!nx_chat_toggle() && !*chat_temp && !strcmp(chat_setting, "off T\n"));
    short_write = 0;
    fail_replace = 1;
    assert(!nx_chat_toggle() && !*chat_temp && !strcmp(chat_setting, "off T\n"));
    fail_replace = 0;
    assert(nx_chat_toggle() && !strcmp(chat_setting, "on T\n") && nx_chat_enabled());
    coop_chat_frame(1);
    nmail = 0;
    blocked_peer = THIRD;
    type_line("one", 13);
    type_line("two", 13);
    assert(count_of(CHAT) == 2 && last(CHAT)->to == JOINER);
    blocked_peer = 0;
    coop_chat_frame(1);
    assert(count_of(CHAT) == 4 && mail[2].to == THIRD && mail[3].to == THIRD);
    assert(!memcmp(mail[2].blob + 2, "one", 3) && !memcmp(mail[3].blob + 2, "two", 3));
    assert(nx_chat_begin('T'));
    nx_chat_edit('a');
    nx_coop_round();
    assert(!nx_chat_typing() && !nx_chat_begin('T'));
    coop_chat_frame(1);
    assert(!drew("Press T to chat.") && nx_chat_begin('T') && drew("one"));
    begin(JOINER);
    run(1);
    assert(!coop.chat.count && !nx_chat_typing() && !nx_chat_begin('T'));
    incoming(HOST, THIRD, "early");
    assert(!coop.chat.count);
    coop.ready_at = 1;
    coop_chat_frame(1);
    nmail = sounded = 0;
    type_line("reply", 13);
    assert(count_of(CHAT) == 1 && last(CHAT)->to == HOST && !last(CHAT)->blob[0] && !coop.chat.count);
    incoming(THIRD, HOST, "fake");
    assert(!coop.chat.count);
    incoming(HOST, JOINER, "reply");
    assert(coop.chat.count == 1 && !sounded && drew("Player:reply"));
    incoming(HOST, THIRD, "real");
    assert(coop.chat.count == 2 && sounded == 1 && drew("Third:real"));
    nx_chat_mute(THIRD, 1);
    nx_coop_left(THIRD);
    assert(!nx_chat_muted(THIRD));
    present = JOINER;
    incoming(HOST, THIRD, "gone");
    assert(coop.chat.count == 2 && !drew("gone"));
    ctx.test_run = NX_RUN_TOOL;
    coop_chat_frame(1);
    assert(!nx_chat_begin('T') && !drew("reply"));
    ctx.test_run = 0;
    menu_open = 1;
    coop_chat_frame(1);
    assert(!nx_chat_begin('T'));
    menu_open = 0;
    world[1].a.hp = 0;
    coop_chat_frame(1);
    assert(nx_chat_begin('T'));
    char wide[COOP_CHAT_MAX + 1] = {0};
    memset(wide, 'W', COOP_CHAT_MAX);
    for (int i = 0; i < CHAT_HISTORY; ++i) {
        wide[0] = (char)('A' + i);
        incoming(HOST, HOST, wide);
    }
    assert(drew("JWW") && !drew("AWW") && drew("PgUp"));
    for (int i = 0; i < CHAT_HISTORY && coop.chat.older; ++i) {
        nx_chat_scroll(1);
        assert(drew("PgDn"));
    }
    assert(drew("AWW") && !drew("JWW"));
    while (coop.chat.offset)
        nx_chat_scroll(0);
    assert(drew("JWW") && !drew("PgDn"));
    state = NX_NET_NONE;
    run(1);
    assert(!nx_chat_typing() && !nx_chat_begin('T') && !coop.chat.count && !drew("real"));
    puts("co-op: chat, mute, relay, history and session end passed");
}
