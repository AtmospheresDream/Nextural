static void group_host(const letter *hello, int n)
{
    present = n;
    nmail = 0;
    begin(HOST);
    for (int id = JOINER; id <= n; ++id)
        say(id, hello);
    run(10);
}

static void separated(const letter *hello, int n)
{
    nx_game_ent others[NX_NET_PEERS_MAX];
    group_host(hello, n);
    assert(nx_coop_people(others, NX_COUNT(others)) == (size_t)n - 1);
    assert(count_of(READY) == n - 1);
    if (n <= 4)
        assert(last(PEOPLE)->blob[2] == n);
    for (int id = JOINER; id <= n; ++id) {
        int received = 0;
        for (int i = 0; i < nmail; ++i) {
            coop_told t;
            size_t at;
            if (mail[i].msg == PEOPLE && told_of(&mail[i], id, &t, &at)) {
                assert(t.hp == 200 && mail[i].to != id);
                received = 1;
            }
        }
        assert(received && worn[id].gun == 3);
        assert(coop_apart(people[id].shown, world[1].a.pos) >= 55 * 55);
        for (int j = 1; j < id; ++j) {
            assert(coop_colour(id) != coop_colour(j));
            if (j != HOST)
                assert(coop_apart(people[id].shown, people[j].shown) >= 55 * 55);
        }
    }
}

static void confirm_round(unsigned round)
{
    coop_enter_round(round);
    people[HOST].proof = 2;
    nx_net_value v[3] = {{.num = coop.loads}, {.num = round}};
    nx_coop_message(HOST, READY, v, 3);
}

static void join_place(const letter *host, unsigned flags, float x, int id)
{
    present = x == 0 ? NX_NET_PEERS_MAX : 4;
    nmail = 0;
    begin(id);
    if (x == 0 && room_test == 1)
        world[beast("xBrute", -80, 60)].a.pos[2] = 80;
    run(2);
    coop_told t = told_by(host, HOST);
    t.pos[0] = x;
    t.flags = flags | PRESENT;
    letter where = telling(host, t);
    confirm_round(coop.round);
    keep_saying(&where, 40);
}

static void confirm_place(void)
{
    assert(last(READY) && last(READY)->v[2].num && !count_of(USE));
    letter reply = *last(READY);
    ++reply.v[0].num;
    say(HOST, &reply);
    --reply.v[0].num;
    ++reply.v[2].num;
    say(HOST, &reply);
    run(4);
    assert(!count_of(USE));
    --reply.v[2].num;
    say(HOST, &reply);
}

static void safe_places(const letter *host)
{
    room_test = 1;
    for (int i = 0; i < 3; ++i) {
        join_place(host, i == 0 ? ALIVE | RIDING : i == 1 ? ALIVE | IN_AIR : 0, 5000, FOURTH);
        assert(world[1].a.pos[0] == 0);
        keep_saying(host, 40);
        assert(world[1].a.pos[0] > 4700 && world[1].a.pos[0] < 5018 && world[1].a.pos[2] >= -40);
    }
    float positions[NX_NET_PEERS_MAX + 1][3] = {{0}};
    for (int id = JOINER; id <= NX_NET_PEERS_MAX; ++id) {
        join_place(host, ALIVE, 0, id);
        memcpy(positions[id], world[1].a.pos, sizeof positions[id]);
        assert(coop_apart(positions[id], (float[3]){-80, 0, 80}) >= 96 * 96);
        for (int j = HOST; j < id; ++j)
            assert(coop_apart(positions[id], positions[j]) >= 64 * 64);
    }
    for (int id = JOINER; id <= FOURTH; ++id) {
        join_place(host, ALIVE, 5000, id);
        memcpy(positions[id], world[1].a.pos, sizeof positions[id]);
        assert(positions[id][0] > 4700 && positions[id][0] < 5018 && positions[id][2] >= -40);
        for (int j = JOINER; j < id; ++j)
            assert(coop_apart(positions[id], positions[j]) >= 64 * 64);
    }
    room_test = 2;
    join_place(host, ALIVE, 0, 25);
    assert(coop_queued() && told_by(last(PEOPLE), 25).flags == (PRESENT | QUEUED));
    uint32_t button = put("xSwitch", 80, 10);
    nx_engine_use(world[button].a.ent, 1);
    keep_saying(host, 4);
    assert(coop_queued() && !last(USE));
    room_test = 0;
    letter open = telling(host, (coop_told){.id = HOST, .flags = PRESENT | ALIVE});
    keep_saying(&open, 180);
    assert(!coop_queued() && coop_apart(world[1].a.pos, (float[3]){0}) >= 64 * 64);
    confirm_place();
    run(3);
    assert(count_of(USE) == 1);
    room_test = 2;
    present = THIRD;
    for (int i = 0; i < 3; ++i) {
        int id = i ? THIRD : JOINER;
        int other = JOINER + THIRD - id;
        letter apart = host_and(host, (coop_told){.id = other, .flags = PRESENT | ALIVE, .pos = {2400}});
        nmail = 0;
        begin(id);
        run(2);
        confirm_round(coop.round);
        if (i == 2) {
            letter loading = telling(&apart, (coop_told){.id = other});
            keep_saying(&loading, 40);
            assert(world[1].a.pos[0] == 0);
        }
        keep_saying(&apart, 180);
        assert(world[1].a.pos[0] == 5000 && world[1].a.pos[2] == 96);
    }
    room_test = 0;
}

static void early_exit(const letter *host)
{
    present = THIRD;
    coop_told third = {.id = THIRD, .flags = PRESENT | ALIVE, .hp = 100};
    letter both = host_and(host, third);
    meets(&both, JOINER);
    letter loading = telling(&both, (coop_told){.id = THIRD});
    loading = telling(&loading, (coop_told){.id = HOST, .flags = PRESENT | ALIVE | FINISHED});
    keep_saying(&loading, 2);
    press_button();
    assert(!end_flag && told_end(3, 0, JOINER));
    letter end = end_letter(3, 0, HOST);
    say(HOST, &end);
    run(1);
    assert(end_flag == 3);
}

static void group_exit(const letter *hello, int n)
{
    group_host(hello, n);
    letter end = end_letter(3, 0, JOINER);
    letter paused = telling(hello, (coop_told){.id = JOINER, .flags = PRESENT | ALIVE | PAUSED, .hp = 100});
    say(n, &paused);
    for (int id = JOINER; id < n; ++id)
        say(id, &end);
    press_button();
    assert(!end_flag);
    say(n, &end);
    run(1);
    assert(end_flag == 3);
    letter ready = end_letter(0, 0, JOINER);
    int before = went_on;
    assert(!nx_coop_goes_on());
    for (int id = JOINER; id <= n; ++id) {
        assert(went_on == before);
        say(id, &ready);
    }
    assert(went_on == before + 1);
    group_host(hello, n);
    end_flag = 1;
    run(1);
    next_map = "ending";
    ready.v[1].num = coop.round;
    for (int id = n; id >= JOINER; --id)
        say(id, &ready);
    assert(went_on == before + 1 && drew("The campaign ends in 10 s."));
    assert(!nx_coop_goes_on() && went_on == before + 2);
    next_map = NULL;
}

static void slow_arrival(const letter *hello)
{
    group_host(hello, FOURTH);
    letter dead = telling(hello, (coop_told){.id = JOINER, .flags = PRESENT});
    letter loading = telling(hello, (coop_told){.id = JOINER});
    say(THIRD, &dead);
    say(FOURTH, &loading);
    press_button();
    assert(!end_flag && drew("Waiting for Player: 10 s."));
    held_end = FOURTH;
    say(FOURTH, hello);
    run(2);
    held_end = 0;
    nmail = 0;
    run(2);
    assert(last(ENDED) && last(ENDED)->to == FOURTH && last(ENDED)->v[2].num > 0);
    letter end = end_letter(3, 0, JOINER);
    say(JOINER, &end);
    run(1);
    assert(!end_flag && drew("Waiting for Fourth:"));
    say(FOURTH, &end);
    run(1);
    assert(end_flag == 3);
    int before = went_on;
    assert(!nx_coop_goes_on());
    letter ready = end_letter(0, 0, JOINER);
    say(FOURTH, &ready);
    say(JOINER, &ready);
    say(JOINER, &ready);
    assert(went_on == before && drew("Waiting for Third:"));
    say(THIRD, &ready);
    assert(went_on == before + 1);
}

static void changed_mind(const letter *hello)
{
    group_host(hello, FOURTH);
    end_flag = 1;
    run(1);
    letter ready = end_letter(0, 0, JOINER);
    say(JOINER, &ready);
    say(THIRD, &ready);
    run(50);
    nx_coop_left(JOINER);
    assert(drew("Third is ready.") && !drew("Player is ready."));
    nx_coop_left(THIRD);
    assert(!drew("is ready."));
    int before = went_on;
    run(660);
    assert(before == went_on);
}

static void next_votes(const letter *host)
{
    present = THIRD;
    letter both = host_and(host, (coop_told){.id = THIRD, .flags = PRESENT | FINISHED});
    meets(&both, JOINER);
    letter end = end_letter(5, 0, HOST), ready = end_letter(0, 10, HOST);
    say(HOST, &end);
    say(HOST, &ready);
    run(1);
    assert(!nx_coop_goes_on() && drew("Waiting for Third: 10 s."));
}

static void replacement(const letter *hello)
{
    group_host(hello, THIRD);
    letter shot = firing(hello, (coop_fired){.id = THIRD, .kind = NX_SHOT_PLASMA, .n = 1, .speed = 37}, 1);
    nflown = nmail = 0;
    say(THIRD, &shot);
    nx_coop_left(THIRD);
    assert(!people[THIRD].body.gen && !people[THIRD].hp);
    say(THIRD, hello);
    run(12);
    assert(!nflown);
    for (int i = 0; i < nmail; ++i)
        assert(!shots_in(&mail[i]));
    say(THIRD, &shot);
    run(12);
    assert(nflown == 1);
    nx_coop_left(JOINER);
    second = "Nell";
    coop_told t = told_by(hello, JOINER);
    t.gun = 7;
    t.hp = 44;
    letter newcomer = telling(hello, t);
    say(JOINER, &newcomer);
    run(10);
    assert(people[JOINER].hp == 44 && worn[JOINER].gun == 7 && !strcmp(coop_name_of(JOINER), "Nell"));
    assert(told_by(last(PEOPLE), JOINER).hp == 44 && told_by(last(PEOPLE), THIRD).hp == 200);
    second = "Player";
}

static void same_switch(const letter *hello, int n)
{
    group_host(hello, n);
    uint32_t button = put("xSwitch", 80, 10);
    uint32_t key = put("xWalkItem", 180, 10);
    world[key].param = "red key";
    world[key].a.pos[0] = 9000;
    granted = 0;
    letter use = {.msg = USE, .n = 4, .v = {{.vec = {80}}, {.str = "xSwitch", .len = 7}, {.num = coop.round}, {0}}};
    nmail = pressed = 0;
    for (int id = JOINER; id <= n; ++id)
        say(id, &use);
    run(1);
    assert(pressed == button && count_of(USE) == n - 1);
    pressed = 0;
    run(8);
    assert(!pressed);
    use.v[0].vec[0] = 180;
    use.v[1].str = "xWalkItem";
    use.v[1].len = 9;
    nmail = 0;
    say(n, &use);
    run(2);
    assert(granted == 1 && world[key].a.pos[0] == world[1].a.pos[0] && count_of(USE) == n - 1);
    put("xDoorKeyRed", 280, 10);
    lift = (nx_lift){0, 0, 1, 0};
    letter ride = {.msg = RIDE, .n = 4, .v = {{.vec = {280}}, {.num = 50}, {.num = coop.round}, {.num = UP | STILL}}};
    nmail = 0;
    ride.v[1].num = 50000;
    say(n, &ride);
    assert(!lift.up && !lift.frame && !last(RIDE));
    ride.v[1].num = 50;
    say(n, &ride);
    assert(lift.up && lift.still && lift.frame == 50 && count_of(RIDE) == n - 2);
    nmail = 0;
    run(15);
    assert(!last(RIDE));
}

static void switch_queue(const letter *hello)
{
    group_host(hello, FOURTH);
    uint32_t button = put("xSwitch", 80, 10);
    world[button].param = "exit";
    letter press_it = {.msg = USE, .n = 4, .v = {{.vec = {80}}, {.str = "xSwitch", .len = 7}, {.num = coop.round}, {0}}};
    say(THIRD, &press_it);
    nx_coop_left(THIRD);
    say(THIRD, hello);
    run(4);
    assert(!last(ENDED) && !drew("Third is at the exit"));
}

static void several_hits(const letter *hello, int n)
{
    present = n;
    nmail = 0;
    begin(HOST);
    uint32_t brute = beast("xBrute", 500, 400);
    for (int id = JOINER; id <= n; ++id) {
        coop_told t = told_by(hello, JOINER);
        t.pos[0] = id == n ? 510 : 100;
        letter l = telling(hello, t);
        say(id, &l);
    }
    run(12);
    assert(world[brute].a.target == people[n].body.index);
    coop_head head;
    coop_meeting met;
    assert(nxc_take_meets((const uint8_t *)last(MEET)->blob, last(MEET)->v[0].len, &head, &met, 1) == 1);
    uint8_t data[NX_NET_BLOB_MAX];
    size_t used = nxc_put_head(data, sizeof data, &head);
    used = nxc_put_hit(data, sizeof data, used, &(coop_hit){met.id, met.turnover, -1, 10});
    nx_net_value hit = {.str = (const char *)data, .len = used};
    float damage = n <= 4 ? 10 : 10 / sqrtf((float)n / 4);
    assert(eyes.strength && eyes.strength(10, 1) == damage && eyes.strength(10, brute) == 10);
    for (int id = JOINER; id <= n; ++id) {
        nx_coop_message(id, HIT, &hit, 1);
        assert(did.who == people[id].body.index && fabsf(world[brute].a.hp - (400 - (float)(id - 1) * damage)) < 0.001f);
    }
    assert(tally.hits == (unsigned)n - 1);
    if (n > 4) {
        letter queued = telling(hello, (coop_told){.id = JOINER, .flags = PRESENT | QUEUED, .hp = 200});
        say(n, &queued);
        nx_coop_message(n, HIT, &hit, 1);
        run(2);
        assert(tally.hits == (unsigned)n - 1);
        say(n, hello);
        run(2);
        assert(tally.hits == (unsigned)n && did.who == people[n].body.index);
    }
}

static void change_target(const letter *hello)
{
    present = FOURTH;
    nmail = 0;
    begin(HOST);
    uint32_t brute = beast("xBrute", 500, 200);
    unsigned heard = 0;
    for (int step = 0; step < 32; ++step) {
        for (int id = JOINER; id <= FOURTH; ++id) {
            coop_told t = told_by(hello, JOINER);
            t.pos[0] = id == (step < 16 ? JOINER : FOURTH) ? 510 : 100;
            letter l = telling(hello, t);
            say(id, &l);
        }
        nmail = 0;
        run(1);
        for (int j = 0; j < nmail; ++j) {
            letter *l = &mail[j];
            if (l->msg != BEASTS)
                continue;
            coop_head h;
            coop_beat_state beat;
            assert(nxc_take_beats((const uint8_t *)l->blob, l->v[0].len, &h, &beat, 1) == 1);
            if ((beat.has >> BEAT_VITAL & 1) && beat.target == FOURTH)
                heard |= 1u << l->to;
            coop_heard(l->to, (nx_net_value[]){{0}, {.num = h.load}, {.num = h.number}, {.num = coop.round}});
        }
    }
    assert(world[brute].a.target == people[FOURTH].body.index);
    assert(heard == ((1u << JOINER) | (1u << THIRD) | (1u << FOURTH)));
    congested = THIRD;
    nmail = 0;
    for (int i = 0; i < 12; ++i) {
        world[brute].a.pos[0] += 3;
        run(1);
    }
    assert(last(BEASTS));
    for (int i = 0; i < nmail; ++i)
        assert(mail[i].msg != BEASTS || mail[i].to != THIRD);
    congested = 0;
    nmail = 0;
    run(2);
    int caught_up = 0;
    for (int i = 0; i < nmail; ++i)
        caught_up |= mail[i].msg == BEASTS && mail[i].to == THIRD;
    assert(caught_up);
}

static void lift_group(const letter *hello, int n)
{
    group_host(hello, n);
    letter on = stands(hello, 1), off = stands(hello, 0);
    lift = (nx_lift){0, 0, 1, 0};
    put("xVator", LIFT_X, 10);
    for (int i = 0; i < 260; ++i) {
        for (int id = JOINER; id <= n; ++id)
            say(id, i < 150 || id == n ? &on : &off);
        moves();
        run(1);
    }
    assert(lift.up && lift.still && lift.frame == TOP);
    say(n, &off);
    carries(&off, 90);
    assert(!lift.up && !lift.still);
    if (n >= THIRD) {
        letter stop = {.msg = RIDE, .n = 4, .v = {{.vec = {LIFT_X}}, {.num = 45}, {.num = coop.round}, {.num = STUCK}}};
        for (int i = 0; i < 72; ++i) {
            if (i % 6 == 0) {
                stop.v[1].num = 45;
                say(JOINER, &stop);
                if (i < 42) {
                    stop.v[1].num = 80;
                    say(n, &stop);
                }
            }
            moves();
            run(1);
            if (i == 40)
                assert(fabsf(lift.frame - 80) < 2);
        }
        assert(lift.frame < 75);
    }
}

static void volley(const letter *hello, int n)
{
    group_host(hello, n);
    nflown = 0;
    for (int id = JOINER; id <= n; ++id) {
        letter shot = firing(hello, (coop_fired){.id = id, .kind = NX_SHOT_SHELL, .n = COOP_PELLETS, .speed = 300}, 1);
        say(id, &shot);
    }
    for (int i = 0; i < 16; ++i) {
        int before = nflown;
        run(1);
        assert(nflown - before <= 60);
    }
    assert(nflown == (n > 19 ? 18 : n - 1) * COOP_PELLETS);
}

static void full_map(const letter *hello, int n)
{
    unsigned met[NX_NET_PEERS_MAX + 1] = {0}, packets[NX_NET_PEERS_MAX + 1] = {0};
    unsigned bytes[NX_NET_PEERS_MAX + 1] = {0}, seen_by[HERD] = {0};
    uint64_t start = now + 1000;
    present = n;
    begin(HOST);
    for (int id = JOINER; id <= n; ++id)
        put("xCrate", 0, 100);
    for (int i = 0; i < HERD; ++i)
        beast("xBrute", 100 * (float)i, 60);
    for (int id = JOINER; id <= n; ++id)
        world[id].live = 0;
    unsigned warmup = n > 8 ? 420 : 120, seconds = n > 8 ? 6 : 4;
    for (unsigned step = 0; step < warmup + seconds * 60; ++step) {
        now = start + step * 1000 / 60;
        for (int i = 1; i <= HERD; ++i)
            world[n + i].a.pos[0] += 3;
        for (int id = JOINER; id <= n; ++id)
            if (step % 2 == 0)
                say(id, hello);
        nmail = 0;
        nx_coop_frame(session, 1, 1);
        unsigned packed[NX_NET_PEERS_MAX + 1] = {0};
        for (int i = 0; i < nmail; ++i) {
            const letter *l = &mail[i];
            coop_head h;
            unsigned cost = (unsigned)l->v[0].len + 7;
            if (l->msg == MEET) {
                coop_meeting list[32];
                int count_met = nxc_take_meets((const uint8_t *)l->blob, l->v[0].len, &h, list, NX_COUNT(list));
                assert(count_met > 0);
                met[l->to] += (unsigned)count_met;
            } else if (l->msg == BEASTS) {
                coop_beat_state list[80];
                int beats = nxc_take_beats((const uint8_t *)l->blob, l->v[0].len, &h, list, NX_COUNT(list));
                assert(beats > 0 && beats <= 66);
                if (n > 4)
                    assert(l->v[0].len <= nx_net_payload(session, l->to));
                if (n > 8 ? step % 3 : step % 2)
                    coop_heard(l->to, (nx_net_value[]){{.num = 1}, {.num = h.load}, {.num = h.number}, {.num = coop.round}});
                if (step >= warmup) {
                    bytes[l->to] += cost;
                    packed[l->to] += cost;
                    for (int k = 0; k < beats; ++k)
                        seen_by[list[k].id] |= 1u << l->to;
                }
            } else if (l->msg == PEOPLE && step >= warmup) {
                assert(n <= 4 ? l->blob[2] == n : l->blob[2] < n && l->to >= JOINER);
                for (int id = JOINER; id <= n; ++id) {
                    if (l->to != NX_NET_TO_ALL && l->to != id)
                        continue;
                    bytes[id] += cost;
                    packed[id] += cost;
                }
            }
        }
        for (int id = JOINER; id <= n; ++id)
            packets[id] += (packed[id] + NX_NET_PAYLOAD_MAX - 1) / NX_NET_PAYLOAD_MAX;
    }
    unsigned total = 0, udp = 0;
    for (int id = JOINER; id <= n; ++id) {
        assert(met[id] == HERD && people[id].ready);
        assert(bytes[id] <= seconds * 73728 && packets[id] <= seconds * 240);
        for (int i = 0; i < HERD; ++i)
            assert(seen_by[i] >> id & 1);
        total += bytes[id];
        udp += bytes[id] + 28 * packets[id];
    }
    if (n == 8)
        assert(total < 4 * 468090 && udp < 4 * 485730);
    printf("co-op: 512 walking monsters, %d guest%s, %.2f kB/s including records, %.2f kB/s including packet headers\n",
           n - 1, n == 2 ? "" : "s", total / (1000.0 * seconds), udp / (1000.0 * seconds));
}

static void repeat_vote(const letter *hello, const letter *host)
{
    present = JOINER;
    meets(host, JOINER);
    letter end = end_letter(1, 0, 0);
    letter finished = telling(host, (coop_told){.id = HOST, .flags = PRESENT | FINISHED});
    say(HOST, &end);
    keep_saying(&finished, 102);
    assert(!nx_coop_goes_on() && told_end(0, 0, JOINER));
    letter first = *last(ENDED);
    nmail = 0;
    assert(!nx_coop_goes_on() && !last(ENDED));
    confirm_round(coop.round);
    keep_saying(&finished, 100);
    assert(!nx_coop_goes_on() && count_of(ENDED) == 1 && told_end(0, 0, JOINER));
    letter retry = *last(ENDED);
    letter accepted = end_letter(0, 10, JOINER);
    say(HOST, &accepted);
    run(100);
    nmail = 0;
    assert(!nx_coop_goes_on() && !last(ENDED));

    begin(HOST);
    run(2);
    end_flag = 1;
    run(1);
    first.v[1].num = retry.v[1].num = coop.round;
    nmail = 0;
    say(JOINER, &first);
    assert(!last(ENDED));
    finished = telling(hello, (coop_told){.id = JOINER, .flags = PRESENT | FINISHED});
    say(JOINER, &finished);
    run(2);
    assert(last(READY));
    int before = went_on;
    say(JOINER, &retry);
    say(JOINER, &retry);
    assert(went_on == before && !nx_coop_goes_on() && went_on == before + 1);
    run(4);
    assert(went_on == before + 1);
}

static void glass_start(const letter *host)
{
    for (pane = 3; pane <= 9; pane += 6) {
        join_place(host, ALIVE, 5000, JOINER);
        assert(world[1].a.pos[0] > 4700 && world[1].a.pos[2] + 32 < 48);
    }
    pane = 0;
}

static void delayed_start(const letter *host, int exit_now)
{
    present = JOINER;
    nmail = 0;
    begin(JOINER);
    run(2);
    confirm_round(coop.round);
    coop_told t = {.id = HOST, .flags = PRESENT | ALIVE | CROUCHED, .pos = {exit_now ? 0 : 250}};
    letter where = telling(host, t);
    for (int i = 0; i < 200; ++i) {
        world[1].a.pos[0] = exit_now ? 4 : world[1].a.pos[0] - 5;
        say(HOST, &where);
        if (exit_now && i == 15)
            press_button();
        else
            run(1);
    }
    t.flags = PRESENT | ALIVE;
    where = telling(host, t);
    keep_saying(&where, 6);
    assert(world[1].a.pos[0] == (exit_now ? 4 : -1000) && world[1].a.pos[2] == 0);
}

static void host_waiting(const letter *host)
{
    present = JOINER;
    nmail = 0;
    begin(JOINER);
    run(2);
    confirm_round(coop.round);
    keep_saying(host, 20);
    letter wait = end_letter(3, NX_WAIT_FOR_ALL, HOST);
    say(HOST, &wait);
    letter waiting = telling(host, (coop_told){.id = HOST, .flags = PRESENT | ALIVE | FINISHED, .pos = {5000}});
    keep_saying(&waiting, 180);
    assert(drew("waits for you") && world[1].a.pos[0] > 4700);
}

static void round_at_exit(const letter *hello, const letter *host, int id)
{
    present = id;
    begin(id);
    keep_saying(host, 32);
    press_button();
    assert(told_end(3, 0, id));
    letter first = *last(ENDED);
    unsigned round = (coop.round + 1) & 255;
    nmail = 0;
    if (id == THIRD) {
        coop_enter_round(round);
        letter wait = end_letter(3, 10, JOINER);
        say(HOST, &wait);
    }
    confirm_round(round);
    assert(told_end(3, 0, id) && last(ENDED)->v[1].num == round);
    letter retry = *last(ENDED);
    run(5);
    if (id == THIRD)
        nx_coop_left(JOINER);
    run(35);
    press_button();
    assert(count_of(ENDED) == 1);
    nx_coop_round();
    nmail = 0;
    confirm_round(coop.round);
    run(2);
    assert(!last(ENDED));
    group_host(hello, id);
    first.v[1].num = (coop.round + 255) & 255;
    retry.v[1].num = coop.round;
    say(id, &first);
    assert(!last(ENDED));
    if (id == THIRD) {
        letter earlier = end_letter(3, 0, JOINER);
        say(JOINER, &earlier);
    }
    say(id, &retry);
    if (id == THIRD) {
        run(5);
        nx_coop_left(JOINER);
    }
    assert(told_end(3, 10, id));
    letter finished = telling(hello, (coop_told){.id = JOINER, .flags = PRESENT | ALIVE | FINISHED});
    for (int i = 0; i < 335; ++i) {
        say(id, &finished);
        run(2);
    }
    assert(end_flag == 5);
}

static void host_under_lift(const letter *hello, int n)
{
    group_host(hello, n);
    lift = (nx_lift){TOP, 60, 1, 1};
    uint32_t shaft = put("xVator", LIFT_X, 10);
    world[shaft].a.pos[1] = 300;
    run(30);
    lift = (nx_lift){80, 0, 0, 0};
    run(35);
    assert(coop_lift_hangs());
    letter stop = {.msg = RIDE, .n = 4, .v = {{.vec = {LIFT_X}}, {.num = 45}, {.num = coop.round}, {.num = STUCK}}};
    for (int i = 0; i < 108; ++i) {
        if (i % 6 == 0) {
            say(JOINER, hello);
            say(JOINER, &stop);
        }
        moves();
        if (i < 42)
            lift.frame = fmaxf(80, lift.frame);
        else
            world[1].a.pos[0] = 1000;
        run(1);
        if (i == 41)
            assert(last(RIDE)->v[1].num == 80 && coop_lift_hangs());
    }
    assert(!coop_lift_hangs() && last(RIDE)->v[1].num == 45 && fabsf(lift.frame - 45) <= 2);
}

static void shared_start(const letter *hello, int n)
{
    group_host(hello, n);
    world[1].a.pos[0] = 180;
    run(8);
    letter where = *last(PEOPLE);
    if (n > 4) {
        where.blob[2] = (char)n;
        where.v[0].len = 3;
        for (int id = HOST; id <= n; ++id) {
            coop_told t = {.id = id, .flags = PRESENT | ALIVE, .hp = 200, .pos = {id == HOST ? 180 : 0}};
            where.v[0].len += coop_tell_person((uint8_t *)where.blob + where.v[0].len, &t);
        }
        where.blob[where.v[0].len++] = 0;
    }
    float spots[NX_NET_PEERS_MAX + 1][3] = {{0}};
    memcpy(spots[HOST], world[1].a.pos, sizeof spots[HOST]);
    for (int id = JOINER; id <= n; ++id) {
        begin(id);
        run(2);
        confirm_round(coop.round);
        if (n == THIRD && id == THIRD) {
            letter loading = telling(&where, (coop_told){.id = JOINER});
            keep_saying(&loading, 60);
            letter away = telling(&loading, (coop_told){.id = HOST, .flags = PRESENT | ALIVE, .pos = {1500}});
            keep_saying(&away, 40);
            assert(!world[1].a.pos[0] && !world[1].a.pos[2]);
        }
        keep_saying(&where, 180);
        memcpy(spots[id], world[1].a.pos, sizeof spots[id]);
        if (id == JOINER)
            assert(!spots[id][0] && !spots[id][2]);
        for (int j = 1; j < id; ++j)
            assert(coop_apart(spots[id], spots[j]) >= 64 * 64);
    }
}

static void queued_shots(const letter *hello, int n, int monster, int delay)
{
    present = n;
    nmail = 0;
    begin(HOST);
    uint32_t brute = beast("xBrute", 500, 60);
    for (int id = JOINER; id <= n; ++id)
        say(id, hello);
    run(12);
    nmail = 0;
    if (monster) {
        nx_shot s = {.kind = "xBruteBull", .owner = brute, .speed = {28, 0, 1}, .rotation = {0, 0, 0, 1}, .life = 300};
        assert(!eyes.shot(&s));
    } else
        pull(&(nx_body_shot){.kind = NX_SHOT_PLASMA, .speed = {0, 0, 37}});
    if (n == JOINER)
        left = 0;
    else
        blocked_peer = n;
    run(delay);
    int split = nmail;
    blocked_peer = 0;
    left = 100;
    run(16);
    for (int id = JOINER; id <= n; ++id) {
        int copies = 0;
        for (int j = 0; j < nmail; ++j) {
            if (mail[j].to != id && mail[j].to != NX_NET_TO_ALL)
                continue;
            if (monster ? mail[j].msg == ACTS_NOW : shots_in(&mail[j]) > 0) {
                assert(id != n || j >= split);
                ++copies;
            }
        }
        assert(copies == (delay > 45 && id == n ? 0 : monster && n <= 4 ? 3 : 2));
    }
}

static void paused_arrival(const letter *hello)
{
    group_host(hello, JOINER);
    press_button();
    present = THIRD;
    nmail = 0;
    unsigned ticks = coop.ticks;
    for (int i = 0; i < 120; ++i) {
        now += 16;
        if (i % 2 == 0) {
            say(JOINER, hello);
            if (i >= 80)
                say(THIRD, hello);
        }
        nx_coop_frame(session, 0, 1);
    }
    assert(coop.ticks == ticks && !last(BEASTS));
    assert(count_of(READY) == 1 && last(READY)->to == THIRD);
    assert(told_end(3, 9, HOST) && last(ENDED)->to == THIRD);
}
static void waiting_actions(const letter *hello)
{
    letter queued = telling(hello, (coop_told){.id = JOINER, .flags = PRESENT | QUEUED, .hp = 200});
    group_host(&queued, 5);
    uint32_t key = put("xWalkItem", 80, 10);
    world[key].param = "red key";
    uint32_t button = put("xSwitch", 120, 10);
    nmail = granted = pressed = 0;
    fixture_message(JOINER, USE, (nx_net_value[4]){{.vec = {80}}, {.str = "xWalkItem"}, {.num = coop.round}, {.num = 0}}, 4);
    fixture_message(JOINER, USE, (nx_net_value[4]){{.vec = {120}}, {.str = "xSwitch"}, {.num = coop.round}, {.num = 0}}, 4);
    run(2);
    assert(!granted && !pressed && !last(USE));
    say(JOINER, hello);
    run(8);
    say(JOINER, hello);
    run(4);
    assert(granted == 1 && pressed == button && count_of(USE) == 8);
    letter end = end_letter(3, 0, THIRD);
    say(THIRD, &end);
    nx_coop_left(THIRD);
    say(THIRD, hello);
    run(2);
    assert(!last(ENDED));
    end = end_letter(3, 0, FOURTH);
    say(FOURTH, &end);
    run(2);
    assert(!last(ENDED));
    say(FOURTH, hello);
    run(2);
    assert(told_end(3, 10, FOURTH));
}

static void loading_relay(const letter *hello)
{
    group_host(hello, NX_NET_PEERS_MAX);
    budget_limit = 360000u / 4 / (NX_NET_PEERS_MAX - 1);
    unsigned received = 0;
    for (int i = 0; i < 32; ++i) {
        nmail = 0;
        now += 40;
        for (int id = JOINER; id <= present; ++id) {
            coop_told t = {.id = JOINER, .flags = PRESENT | ALIVE | RIDING, .hp = 200, .pos = {(float)i}};
            letter rider = telling(hello, t);
            say(id, &rider);
        }
        coop_share_people(0);
        for (int j = 0; j < nmail; ++j) {
            if (mail[j].to != JOINER || mail[j].msg != PEOPLE)
                continue;
            assert(!told_by(&mail[j], HOST).flags);
            for (int id = THIRD; id <= present; ++id) {
                coop_told t;
                size_t at;
                if (told_of(&mail[j], id, &t, &at))
                    received |= 1u << id;
            }
        }
    }
    budget_limit = 0;
    assert(received == (2u << present) - (1u << THIRD));
}

static size_t two_pages(uint8_t *data, unsigned step)
{
    static unsigned page;
    (void)step;
    memset(data, 0, 169);
    data[0] = 24;
    for (int i = 0; i < 24; ++i)
        data[1 + 7 * i] = (uint8_t)(page * 24 + (unsigned)i);
    page ^= 1;
    return 169;
}

static void light_cycle(const letter *hello)
{
    group_host(hello, NX_NET_PEERS_MAX);
    unsigned pages[NX_NET_PEERS_MAX + 1] = {0};
    placements.light_page = two_pages;
    nmail = 0;
    run(48);
    placements.light_page = NULL;
    for (int i = 0; i < nmail; ++i)
        if (mail[i].msg == PHASE && mail[i].blob[0] == MAP_LIGHT)
            pages[mail[i].to] |= 1u << (mail[i].blob[COOP_HEADER + 1] / 24);
    for (int id = JOINER; id <= present; ++id)
        assert(pages[id] == 3);
}

static void distant_beasts(const letter *hello)
{
    present = 5;
    nmail = 0;
    begin(HOST);
    uint32_t a = beast("xBrute", 1900, 200);
    uint32_t b = beast("xBrute", 2100, 200);
    sights = 0;
    for (int i = 0; i < 360; ++i) {
        world[a].a.pos[2] += 1;
        world[b].a.pos[2] += 1;
        say(JOINER, hello);
        run(1);
    }
    assert(sights == 3);
}

static void urgent_guests(const letter *hello, unsigned riding)
{
    group_host(hello, NX_NET_PEERS_MAX);
    budget_limit = 360000u / 4 / (NX_NET_PEERS_MAX - 1);
    int heard[NX_NET_PEERS_MAX + 1][NX_NET_PEERS_MAX + 1] = {{0}};
    for (int step = 1; step <= 48; ++step) {
        now += 100;
        nmail = 0;
        coop_told t = {.id = JOINER, .flags = PRESENT | ALIVE | riding, .load = (unsigned)step + 100, .hp = 200};
        letter pose = telling(hello, t);
        for (int id = JOINER; id <= present; ++id)
            say(id, &pose);
        coop_share_people(0);
        for (int i = 0; i < nmail; ++i) {
            const letter *l = &mail[i];
            if (l->msg != PEOPLE)
                continue;
            assert(!told_by(l, HOST).flags);
            for (int id = JOINER; id <= present; ++id) {
                size_t at;
                coop_told other;
                if (told_of(l, id, &other, &at))
                    heard[l->to][id] = step;
            }
        }
        for (int to = JOINER; to <= present; ++to)
            for (int id = JOINER; id <= present; ++id)
                assert(to == id || (step - heard[to][id]) * 100 < FRESH_MS);
    }
    budget_limit = 0;
}

static void press_row(int from, int i)
{
    nx_net_value v[4] = {{.vec = {80 + 10 * i}}, {.str = "xSwitch"}, {.num = coop.round}, {.num = 0}};
    fixture_message(from, USE, v, 4);
}

static void waiting_burst(const letter *host, const letter *hello)
{
    room_test = 2;
    join_place(host, ALIVE, 0, 25);
    assert(coop_queued());
    uint32_t buttons[40];
    for (int i = 0; i < 40; ++i)
        buttons[i] = put("xSwitch", 80 + 10 * (float)i, 10);
    assert(use_sink);
    for (int i = 39; i >= 0; --i)
        nx_engine_use(world[buttons[i]].a.ent, 1);
    nx_engine_use(world[buttons[0]].a.ent, 1);
    assert(!count_of(USE));
    room_test = 0;
    letter open = telling(host, (coop_told){.id = HOST, .flags = PRESENT | ALIVE});
    keep_saying(&open, 240);
    assert(!coop_queued());
    uint8_t data[NX_NET_BLOB_MAX] = {MAP_EVENT};
    for (int i = 0; i < 9; ++i)
        assert(!coop_mail(HOST, HIT, data, sizeof data));
    assert(!coop_mail(HOST, GEAR, data, sizeof data));
    assert(!coop_mail(HOST, IMPACT, data, sizeof data));
    confirm_place();
    keep_saying(&open, 240);
    int sent = 0;
    for (int i = 0; i < nmail; ++i)
        if (mail[i].msg == USE) {
            assert(mail[i].v[0].vec[0] == 80 + 10 * (39 - sent % 40));
            ++sent;
        }
    assert(sent == 80);
    nmail = 0;
    for (int i = 39; i >= 0; --i)
        press_row(HOST, i);
    run(43);
    assert(last(USE) && last(USE)->v[0].vec[0] == 80 && last(USE)->blob[11] == 1);
    fixture_message(HOST, USE, (nx_net_value[4]){{.vec = {80}}, {.str = "xSwitch"}, {.num = coop.round}, {.num = 1}}, 4);
    nmail = 0;
    keep_saying(&open, 120);
    assert(!last(USE));

    letter queued = telling(hello, (coop_told){.id = JOINER, .flags = PRESENT | QUEUED, .hp = 200});
    group_host(&queued, 5);
    nmail = 0;
    nx_net_value request[3] = {{.num = people[JOINER].load}, {.num = coop.round}, {.num = PLACE_SEQUENCE + coop_stamp((double)now)}};
    nx_coop_message(JOINER, READY, request, 3);
    for (int i = 0; i < 40; ++i) {
        put("xSwitch", 80 + 10 * (float)i, 10);
        press_row(JOINER, i);
    }
    run(2);
    assert(!last(USE) && !last(READY));
    say(JOINER, hello);
    run(65);
    assert(last(READY) && last(READY)->v[2].num == request[2].num);
    for (int i = 0; i < 40; ++i) {
        say(JOINER, hello);
        press_row(JOINER, i);
        run(3);
    }
    int got[40] = {0};
    for (int i = 0; i < nmail; ++i)
        if (mail[i].msg == USE && mail[i].to == JOINER) {
            int k = ((int)mail[i].v[0].vec[0] - 80) / 10;
            assert(k >= 0 && k < 40);
            ++got[k];
        }
    for (int i = 0; i < 40; ++i)
        assert(got[i] == 1);
    nmail = 0;
    request[2].num = PLACE_SEQUENCE + coop_stamp((double)now);
    nx_coop_message(JOINER, READY, request, 3);
    run(2);
    assert(!last(READY));
    say(JOINER, hello);
    run(2);
    assert(last(READY) && last(READY)->v[2].num == request[2].num);
}

static void groups(const letter *hello, const letter *host)
{
    urgent_guests(hello, 0);
    urgent_guests(hello, RIDING);
    waiting_burst(host, hello);
    waiting_actions(hello);
    loading_relay(hello);
    light_cycle(hello);
    distant_beasts(hello);
    static const int sizes[] = {2, 3, 4, 8, 16, 25};
    for (size_t i = 0; i < NX_COUNT(sizes); ++i) {
        host_under_lift(hello, sizes[i]);
        shared_start(hello, sizes[i]);
        for (int monster = 0; monster <= 1; ++monster) {
            queued_shots(hello, sizes[i], monster, 6);
            queued_shots(hello, sizes[i], monster, 50);
        }
        separated(hello, sizes[i]);
        lift_group(hello, sizes[i]);
        volley(hello, sizes[i]);
        full_map(hello, sizes[i]);
        several_hits(hello, sizes[i]);
        same_switch(hello, sizes[i]);
        group_exit(hello, sizes[i]);
    }
    repeat_vote(hello, host);
    glass_start(host);
    delayed_start(host, 0);
    delayed_start(host, 1);
    host_waiting(host);
    round_at_exit(hello, host, JOINER);
    round_at_exit(hello, host, THIRD);
    paused_arrival(hello);
    change_target(hello);
    safe_places(host);
    early_exit(host);
    slow_arrival(hello);
    changed_mind(hello);
    next_votes(host);
    replacement(hello);
    switch_queue(hello);
}
