static letter end_letter(int how, int seconds, int who)
{
    letter l = {.msg = ENDED, .n = 4};
    l.v[0].num = how;
    l.v[1].num = coop.round;
    l.v[2].num = seconds;
    l.v[3].num = who;
    return l;
}

static int told_end(int how, int seconds, int who)
{
    const letter *l = last(ENDED);
    return l && l->v[0].num == how && l->v[2].num == seconds && l->v[3].num == who;
}

static void wait_of(int seconds)
{
    while (nx_coop_patience(0) != seconds)
        nx_coop_patience(1);
    assert(atoi(kept) == seconds);
}

static void meets(const letter *hello, int who)
{
    begin(who);
    keep_saying(hello, 60);
    logged[0] = 0;
    nmail = 0;
}

static void press_button(void)
{
    end_flag = 3;
    run(1);
}

static void loads_at_the_exit(const letter *hello)
{
    present = 2;
    meets(hello, JOINER);
    press_button();
    assert(drew("You are at the exit. Waiting for"));
    nx_coop_round();
    assert(!drew("Waiting for"));
    letter again = end_letter(3, 9, JOINER);
    say(HOST, &again);
    assert(coop_at_exit() && drew("You are at the exit. Waiting for"));
    nx_coop_round();
    again = end_letter(3, 9, THIRD);
    say(HOST, &again);
    assert(!coop_at_exit());
}

static void exit_of_host(const letter *hello)
{
    letter there = telling(hello, (coop_told){.id = JOINER, .flags = PRESENT | ALIVE | FINISHED, .hp = 200, .load = 1});
    letter dead = telling(hello, (coop_told){.id = JOINER, .flags = PRESENT, .load = 1}), pressed_it;
    present = 2;

    meets(hello, HOST);
    press_button();
    assert(!end_flag && told_end(3, 10, HOST) && !strcmp(logged, "Player 1 is at the exit."));
    assert(drew("You are at the exit. Waiting for Player: 10 s."));
    second = "Big Bob";
    assert(drew("Waiting for Big Bob: 10 s."));
    second = "A.B";
    assert(drew("Waiting for A.B: 10 s."));
    second = "Al: Ana";
    assert(drew("Waiting for \"Al: Ana\": 10 s."));
    second = "WWWWWWWWWWWWWWWWWWWWW. A";
    assert(drew("...\": 10 s."));
    second = "Player";
    coop_say_ended("Host ended the level. Al");
    assert(drew("\"Host ended the level. Al\" ended the level."));
    coop_say_ended("Al. Bob");
    assert(drew("\"Al. Bob\" ended the level."));
    coop_say_ended("Al! Bob");
    assert(drew("\"Al! Bob\" ended the level."));
    coop_say_ended("Al? Bob");
    assert(drew("\"Al? Bob\" ended the level."));
    coop_say_ended("Bob left.");
    assert(drew("\"Bob left.\" ended the level."));
    coop_say_ended("Al\"Bob");
    assert(drew("\"Al'Bob\" ended the level."));
    nx_coop_say("");
    world[1].a.hp = 90;
    keep_saying(hello, 70);
    assert(world[1].a.hp == 200 && told_by(last(PEOPLE), HOST).flags & FINISHED);
    press_button();
    assert(!end_flag && count_of(ENDED) == 1 && drew("9 s."));
    keep_saying(hello, 540);
    assert(!end_flag);
    keep_saying(hello, 30);
    assert(end_flag == 5 && told_end(3, 0, HOST) && !strcmp(logged, "Player 1 ended the level."));

    meets(hello, HOST);
    press_button();
    keep_saying(&there, 1);
    assert(end_flag == 3 && told_end(3, 0, HOST));

    meets(hello, HOST);
    press_button();
    pressed_it = end_letter(3, 0, JOINER);
    deliver(&pressed_it, 1);
    assert(!drew("Waiting for"));
    run(1);
    assert(end_flag == 3 && told_end(3, 0, HOST));

    meets(hello, HOST);
    pressed_it = end_letter(5, 0, JOINER);
    deliver(&pressed_it, 1);
    run(1);
    assert(!end_flag && told_end(5, 10, JOINER) && drew("Player is at the exit. The level ends in 10 s."));
    nx_coop_left(JOINER);
    present = 1;
    run(700);
    assert(!end_flag && !drew("exit"));
    present = 2;

    letter third = telling(hello, (coop_told){.id = THIRD, .flags = PRESENT | ALIVE | FINISHED, .hp = 200, .load = 1});
    present = THIRD;
    meets(hello, HOST);
    say(THIRD, &third);
    run(2);
    pressed_it = end_letter(5, 0, JOINER);
    deliver(&pressed_it, 1);
    pressed_it.v[3].num = THIRD;
    say(THIRD, &pressed_it);
    run(2);
    assert(!end_flag && told_end(5, 10, JOINER));
    nx_coop_left(JOINER);
    assert(told_end(5, 10, THIRD));
    present = 2;

    meets(hello, HOST);
    keep_saying(&dead, 4);
    press_button();
    assert(end_flag == 3 && told_end(3, 0, HOST));

    meets(hello, HOST);
    end_flag = 1;
    run(1);
    assert(end_flag == 1 && told_end(1, 0, 0) && !logged[0]);

    meets(hello, HOST);
    coop_pressed(HOST);
    end_flag = 1;
    run(1);
    assert(!end_flag && told_end(1, 10, HOST));

    meets(hello, HOST);
    wait_of(0);
    press_button();
    assert(end_flag == 3 && told_end(3, 0, HOST));

    meets(hello, HOST);
    wait_of(NX_WAIT_FOR_ALL);
    press_button();
    assert(told_end(3, NX_WAIT_FOR_ALL, HOST));
    for (int i = 0; i < 30; ++i, nmail = 0)
        keep_saying(hello, 60);
    assert(!end_flag && drew("You are at the exit. Waiting for Player."));
    run(130);
    assert(!end_flag && drew("You are at the exit. Waiting for Player."));
    keep_saying(hello, 60);
    assert(!end_flag);
    state = NX_NET_NONE;
    nx_coop_frame(session, 1, 1);
    assert(end_flag == 5);
    wait_of(10);

    static const int bad[][3] = {{7, 0, JOINER}, {2, 0, JOINER}, {3, 0, 200}};
    meets(hello, HOST);
    for (size_t i = 0; i < NX_COUNT(bad); ++i) {
        pressed_it = end_letter(bad[i][0], bad[i][1], bad[i][2]);
        deliver(&pressed_it, 1);
    }
    pressed_it = end_letter(3, 0, JOINER);
    pressed_it.v[1].num = (coop.round + 9) & 255;
    deliver(&pressed_it, 1);
    say(FOURTH, &(letter){.msg = ENDED, .n = 4, .v = {{.num = 3}, {.num = coop.round}, {.num = 0}, {.num = FOURTH}}});
    run(2);
    assert(!end_flag && !last(ENDED));
}

static void next_map_of_host(const letter *hello)
{
    letter ready = end_letter(0, 0, JOINER);
    meets(hello, HOST);
    assert(nx_coop_goes_on());
    end_flag = 1;
    run(1);
    went_on = 0;
    assert(!nx_coop_goes_on() && !went_on && told_end(0, 10, HOST) && drew("Waiting for Player: 10 s."));
    keep_saying(hello, 300);
    ready.v[1].num = coop.round;
    deliver(&ready, 1);
    assert(went_on == 1);

    meets(hello, HOST);
    end_flag = 1;
    run(1);
    ready.v[1].num = coop.round;
    deliver(&ready, 1);
    assert(went_on == 1 && told_end(0, 10, JOINER) && drew("Player is ready. It goes on in 10 s."));
    next_map = "mod__second";
    assert(drew("Player is ready. The next map starts in 10 s."));
    next_map = "ending";
    assert(drew("Player is ready. The campaign ends in 10 s."));
    next_map = NULL;
    run(130);
    assert(went_on == 1);
    keep_saying(hello, 640);
    assert(went_on == 2);
    keep_saying(hello, 10);
    assert(went_on == 2);
}

static letter host_and(const letter *of_host, coop_told other)
{
    letter l = {.msg = PEOPLE, .n = 1};
    coop_told host = told_by(of_host, HOST);
    l.blob[2] = 2;
    l.v[0].len = 3 + coop_tell_person((uint8_t *)l.blob + 3, &host);
    l.v[0].len += coop_tell_person((uint8_t *)l.blob + l.v[0].len, &other);
    l.blob[l.v[0].len++] = 0;
    return l;
}

static void exit_of_guest(const letter *of_host)
{
    letter l;
    meets(of_host, JOINER);
    press_button();
    assert(!end_flag && told_end(3, 0, JOINER));
    assert(drew("You are at the exit. Waiting for Host."));
    l = end_letter(3, 20, JOINER);
    deliver(&l, 1);
    assert(drew("You are at the exit. Waiting for Host: 20 s."));
    l = end_letter(3, 0, JOINER);
    keep_saying(of_host, 100);
    deliver(&l, 1);
    run(1);
    assert(end_flag == 5);
    nmail = 0;
    assert(!nx_coop_goes_on() && told_end(0, 0, JOINER));
    l = end_letter(0, 10, HOST);
    deliver(&l, 1);
    assert(!drew("Waiting for"));
    assert(!nx_coop_goes_on());
    run(130);
    assert(nx_coop_follows());

    coop_told third = told_by(of_host, HOST);
    third.id = THIRD;
    present = 3;
    meets(of_host, JOINER);
    l = host_and(of_host, third);
    keep_saying(&l, 10);
    third.flags = SILENT;
    l = host_and(of_host, third);
    keep_saying(&l, 60);
    press_button();
    run(2);
    assert(!end_flag && told_end(3, 0, JOINER) && drew("Waiting for 2 players."));
    l = end_letter(0, 0, HOST);
    deliver(&l, 1);
    assert(!drew("Waiting for 2 players.") && drew("You are at the exit. Waiting for Third."));
    present = 2;

    meets(of_host, JOINER);
    l = end_letter(3, 10, HOST);
    deliver(&l, 1);
    assert(drew("Host is at the exit. The level ends in 10 s."));
    for (int i = 0; i < 30; ++i) {
        menu_open = 1;
        now += 16;
        nx_coop_frame(session, 0, 1);
    }
    l = end_letter(3, 0, HOST);
    deliver(&l, 1);
    nx_coop_frame(session, 0, 1);
    assert(!end_flag && !menu_open);
    run(1);
    assert(end_flag == 5 && drew("Host ended the level."));
    nx_coop_round();
    assert(!drew("ended the level."));
    nx_coop_say("Ana joined.");
    nx_coop_round();
    assert(drew("Ana joined."));

    meets(of_host, JOINER);
    l = end_letter(3, 10, HOST);
    deliver(&l, 1);
    press_button();
    assert(!drew("Waiting for"));
    assert(!end_flag);

    meets(of_host, JOINER);
    press_button();
    l = end_letter(3, 10, JOINER);
    deliver(&l, 1);
    now += 10000;
    assert(!drew("0 s."));
    l = end_letter(3, 0, JOINER);
    deliver(&l, 1);
    run(1);
    l = end_letter(0, 10, HOST);
    deliver(&l, 1);
    now += 10000;
    assert(!drew("0 s."));

    meets(of_host, JOINER);
    left = 0;
    press_button();
    assert(!last(ENDED));
    left = 100;
    run(1);
    assert(told_end(3, 0, JOINER));
    present = 3;
    end_flag = 0;
}
