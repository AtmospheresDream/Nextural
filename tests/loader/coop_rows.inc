static void row_use(int id, uint16_t row, uint16_t seq, uint8_t action)
{
    uint8_t b[13];
    memcpy(b, &coop.round, 4);
    memcpy(b + 4, &people[id].load, 4);
    memcpy(b + 8, &row, 2);
    b[10] = action;
    memcpy(b + 11, &seq, 2);
    nx_coop_message(id, USE, &(nx_net_value){.str = (const char *)b, .len = sizeof b}, 1);
}

static void loaded_after_presses(const letter *hello)
{
    for (int restored = 0; restored < 2; ++restored)
        for (int up = 0; up < 2; ++up)
            for (int turn = 1; turn < 3; ++turn) {
                begin(JOINER);
                uint32_t lever = put("xSwitch", 40, 10);
                placements.restored = (uint8_t)restored;
                keep_saying(hello, 30);
                lift = (nx_lift){0, 0, 1, up};
                pressed = 0;
                people[HOST].load = coop.loads;
                row_use(HOST, (uint16_t)lever, (uint16_t)turn, 129);
                run(2);
                assert(!!pressed == (!restored || up != (turn & 1)));
            }
    placements.restored = 0;
}

static void check_rows(const letter *hello)
{
    nx_actor a;
    present = THIRD;
    nmail = pressed = 0;
    begin(HOST);
    uint32_t x = put("xSwitch", 80, 10), y = put("xSwitch", 80, 10);
    placements.at[x].ent.gen = placements.at[y].ent.gen = 0;
    place_at(0, x);
    place_at(4094, y);
    assert(coop_actor_at(0, &a) && a.ent.index == x);
    assert(coop_actor_at(4094, &a) && a.ent.index == y && !coop_actor_at(4095, &a));
    placements.at[0].roots = 2;
    assert(!coop_actor_at(0, &a));
    placements.at[0].roots = 1;
    greet(hello);
    row_use(JOINER, 0, 0, 1);
    row_use(THIRD, 0, 0, 1);
    run(1);
    assert(pressed == x);
    pressed = 0;
    run(1);
    assert(!pressed);
    row_use(JOINER, 4094, 0, 1);
    row_use(THIRD, 0, 1, 1);
    run(1);
    uint32_t first = pressed;
    run(1);
    assert(first != pressed && first + pressed == x + y);
    pressed = 0;
    row_use(JOINER, 4095, 0, 1);
    row_use(JOINER, 0, 1, 1);
    row_use(THIRD, 0, 2, 2);
    run(3);
    assert(!pressed);
    world[x].wire.ready = 0;
    row_use(JOINER, 0, 2, 1);
    run(1);
    assert(!pressed);
    ++world[x].a.ent.gen;
    assert(!coop_actor_at(0, &a));
    ++world[x].a.ent.gen;
    assert(!coop_actor_at(0, &a));
    coop_rows_left(JOINER);
    nmail = 0;
    assert(!coop_prove(JOINER));
    letter offer = *last(WORLD_PAGE);
    assert(offer.v[0].len == COOP_HEADER + 34 && offer.blob[0] == MAP_PROOF);
    offer.blob[5] ^= 32;
    coop_hear_map(JOINER, IMPACT, (const uint8_t *)offer.blob, offer.v[0].len);
    assert(people[JOINER].proof == 1);
    offer.blob[5] ^= 32;
    offer.blob[COOP_HEADER + 2] ^= 1;
    coop_hear_map(JOINER, IMPACT, (const uint8_t *)offer.blob, offer.v[0].len);
    assert(people[JOINER].proof == 3 && coop_prove(JOINER));
    row_use(JOINER, 4094, 1, 1);
    run(1);
    assert(!pressed);
    coop_rows_left(JOINER);
    assert(!coop_prove(JOINER));
    offer.blob[COOP_HEADER + 2] ^= 1;
    coop_hear_map(JOINER, IMPACT, (const uint8_t *)offer.blob, offer.v[0].len);
    assert(coop_exact(JOINER));
    placements.gone[0] = 1;
    strcpy(placements.at[9].name, "xDeco");
    strcpy(placements.at[10].name, "xDeco");
    strcpy(placements.at[11].name, "xTrig");
    placements.at[9].removed = placements.at[10].removed = placements.at[11].removed = 1;
    assert(coop_prove(JOINER));
    letter gone = *last(WORLD_PAGE);
    assert(gone.blob[0] == MAP_GONE && gone.blob[COOP_HEADER + 1] == 6);
    begin(JOINER);
    x = beast("xBrute", 1000, 10);
    world[x].a.pos[0] = 2000;
    placements.at[x].ent.gen = 0;
    place_at(0, x);
    coop_props.pass = prop_pass;
    uint32_t rock = put("xDeco", 0, 9000), crate = put("xDeco", 0, 50);
    placements.at[9] = (coop_row){.ent = world[rock].a.ent, .seen = 1, .roots = 1, .name = "xDeco"};
    placements.at[10] = (coop_row){.ent = world[crate].a.ent, .seen = 1, .roots = 1, .name = "xDeco", .kind = PROP_DECO};
    coop_hear_map(HOST, WORLD_PAGE, (const uint8_t *)gone.blob, gone.v[0].len);
    coop_rows_frame();
    assert(!world[x].live && !world[rock].live && world[crate].live && !woken);
    rock = put("xDeco", 0, 9000);
    placements.at[9].ent = world[rock].a.ent;
    coop.ready_at = 1;
    coop_hear_map(HOST, WORLD_PAGE, (const uint8_t *)gone.blob, gone.v[0].len);
    coop_rows_frame();
    assert(woken == rock);
}

static void a_rock_falls(const letter *hello)
{
    present = JOINER;
    begin(HOST);
    greet(hello);
    run(40);
    assert(people[JOINER].ready);
    nmail = 0;
    strcpy(placements.at[9].name, "xDeco");
    strcpy(placements.at[10].name, "xBrute");
    placements.at[9].removed = placements.at[10].removed = 1;
    run(60);
    letter fell = prop_packet(WORLD_PAGE, MAP_GONE, JOINER);
    assert(fell.blob[COOP_HEADER + 1] == 2);
    nmail = 0;
    run(60);
    for (int i = 0; i < nmail; ++i)
        assert(mail[i].msg != WORLD_PAGE || mail[i].blob[0] != MAP_GONE);
}

static void unmatched_wave(const letter *hello, int changed)
{
    present = THIRD;
    nmail = 0;
    begin(HOST);
    placements.valid = placements.digest[0] = (uint8_t)changed;
    uint32_t guard = beast("xBrute", 500, 60);
    prop_send(JOINER, *hello);
    run(2);
    letter offer = prop_packet(WORLD_PAGE, MAP_PROOF, JOINER);
    assert((uint8_t)offer.blob[COOP_HEADER + 1] == (changed ? 15 : 255) && !last(MEET));
    letter reply = offer;
    reply.blob[COOP_HEADER + 2] = 0;
    reply.msg = IMPACT;
    prop_send(JOINER, reply);
    run(3);
    assert(people[JOINER].proof == 3 && people[JOINER].ready && !last(MEET));
    letter ready = *last(READY);
    coop_touched(JOINER, 10, guard);
    coop_pushed(JOINER, 1, 0, 0);
    run(1);
    assert(!last(TOUCH));
    uint32_t wave = beast("xBrute", 800, 60);
    placements.at[2001].ent.gen = 0;
    eyes.born(world[wave].a.ent);
    run(5);
    assert(last(MEET) && last(BEASTS));
    letter met = *last(MEET), pose = *last(BEASTS);
    coop_touched(JOINER, 10, wave);
    run(1);
    assert(last(TOUCH));
    uint16_t slot = (uint16_t)coop_beast_number(world[wave].a.ent);
    uint8_t hits[64];
    coop_head head = {.round = coop.round, .load = people[JOINER].load};
    size_t n = nxc_put_head(hits, sizeof hits, &head);
    coop_hit hit = {.id = slot, .turnover = 1, .damage = 7};
    n = nxc_put_hit(hits, sizeof hits, n, &hit);
    nx_coop_message(JOINER, HIT, &(nx_net_value){.str = (const char *)hits, .len = n}, 1);
    assert(world[wave].a.hp == 53);
    begin(JOINER);
    people[HOST].proof = 0;
    uint32_t local = beast("xBrute", 500, 60);
    prop_send(HOST, offer);
    nx_coop_message(HOST, READY, ready.v, ready.n);
    prop_send(HOST, met);
    prop_send(HOST, pose);
    nmail = 0;
    run(50);
    assert(coop.ready_at && count("xBrute") == 2 && !creatures[local].held);
    assert(!eyes.hurt(world[local].a.ent, 5, 1, 0));
    for (unsigned i = 1; i < WORLD; ++i)
        if (world[i].live && !strcmp(world[i].a.kind, "xBrute") && i != local)
            assert(eyes.hurt(world[i].a.ent, 5, 1, 0));
    run(2);
    assert(last(HIT));
}

static void waiting_for_proof(void)
{
    begin(JOINER);
    people[HOST].proof = 0;
    run(2);
    uint32_t local = beast("xBrute", 777, 60);
    if (eyes.born)
        eyes.born(world[local].a.ent);
    run(190);
    assert(world[local].live && !creatures[local].held);
    uint8_t data[COOP_HEADER + 34] = {0};
    coop_page_start(data, HOST, MAP_PROOF);
    hears(WORLD_PAGE, data, sizeof data);
    run(3);
    assert(people[HOST].proof == 3 && world[local].live && !creatures[local].held);
}

static void missing_guard(int dead)
{
    begin(JOINER);
    uint32_t guard = beast("xBrute", 500, 60), neighbour = beast("xBrute", 800, 60);
    if (!dead) {
        world[guard].live = 0;
        placements.at[2000].removed = 1;
        placements.at[2000].ent = (nx_game_ent){0};
    }
    run(2);
    if (dead == NX_BEAST_GONE) {
        uint8_t gone[COOP_HEADER + COOP_BITS] = {0};
        coop_page_start(gone, HOST, MAP_GONE);
        gone[COOP_HEADER + 2000 / 8] = 1;
        hears(WORLD_PAGE, gone, sizeof gone);
        run(3);
        assert(!world[guard].live);
    }
    uint8_t buf[128];
    coop_head head = {.round = coop.round, .load = coop.loads};
    coop_meeting m = {.turnover = 1, .reference = 2000, .kind = "xBrute", .hp_max = 60, .scale = 1,
                      .over = (uint8_t)dead};
    size_t n = nxc_put_head(buf, sizeof buf, &head);
    hears(MEET, buf, nxc_put_meet(buf, sizeof buf, n, &m));
    nx_net_value v[3] = {{.num = coop.loads}, {.num = coop.round}};
    nx_coop_message(HOST, READY, v, 3);
    assert(world[neighbour].live && puppet_number(world[neighbour].a.ent) < 0);
    if (dead)
        assert(coop.ready_at && !coop_break_reload() && world[guard].a.hp <= 0 && !did.deaths);
    else
        assert(!coop.ready_at && coop_break_reload());
}

static void a_death_calls(int calls, int shown)
{
    begin(JOINER);
    uint32_t guard = beast("xBrute", 500, 60);
    world[guard].wire.sends = 77;
    run(2);
    uint8_t buf[128];
    coop_head head = {.round = coop.round, .load = coop.loads};
    coop_meeting m = {.turnover = 1, .reference = 2000, .kind = "xBrute", .hp_max = 60, .scale = 1};
    size_t n = nxc_put_head(buf, sizeof buf, &head);
    hears(MEET, buf, nxc_put_meet(buf, sizeof buf, n, &m));
    nx_net_value v[3] = {{.num = coop.loads}, {.num = coop.round}};
    nx_coop_message(HOST, READY, v, 3);
    run(2);
    sent_tag = 0;
    head.stamp = coop_stamp((double)now);
    coop_end e = {.turnover = 1, .how = (uint8_t)(NX_BEAST_FALL | calls), .stamp = head.stamp};
    if (shown) {
        coop_beat_state lies = {.turnover = 1, .has = 1 << BEAT_VITAL, .pos = {500}, .over = NX_BEAST_FALL};
        n = nxc_put_head(buf, sizeof buf, &head);
        hears(BEASTS, buf, nxc_put_beat(buf, sizeof buf, n, &lies));
        run(60);
        assert(world[guard].a.hp <= 0 && !sent_tag);
    }
    n = nxc_put_head(buf, sizeof buf, &head);
    hears(GONE, buf, nxc_put_end(buf, sizeof buf, n, &e));
    run(60);
    assert(world[guard].a.hp <= 0 && sent_tag == (calls ? 77 : 0));
    sent_tag = 0;
    run(60);
    assert(!sent_tag);
}

static void saved_pane(int counter)
{
    prop_game(HOST, THIRD, 0);
    placements.at[0] = (coop_row){.seen = 1, .roots = 1, .removed = 1, .kind = PROP_GLASS};
    placements.at[1] = (coop_row){.seen = 1, .roots = 1, .removed = 1, .kind = PROP_CRATE, .granted = 1};
    placements.at[2] = (coop_row){.seen = 1, .roots = 1, .removed = 1, .kind = PROP_FIELD};
    coop_break_reset();
    if (counter)
        place_prop(11, PROP_COUNTER, 31, 0);
    assert(!coop_break_intro(JOINER));
    letter bits = prop_packet(WORLD_PAGE, MAP_BITS, JOINER);
    assert(bits.blob[COOP_HEADER] == 3);
    for (int removed = 0; removed <= 1; ++removed) {
        prop_game(JOINER, THIRD, -1);
        if (removed) {
            placements.at[0] = (coop_row){.seen = 1, .roots = 1, .removed = 1, .kind = PROP_GLASS};
            placements.at[1] = (coop_row){.seen = 1, .roots = 1, .removed = 1, .kind = PROP_CRATE, .granted = 1};
            coop_break_reset();
        }
        prop_send(HOST, bits);
        prop_ready(241);
        prop_step(16);
        assert(coop_prop_shared() && !coop_break_reload() && !prizes && !tags);
        if (!removed)
            assert(!at(props[0].ent) && !at(props[1].ent));
        else
            assert(placements.at[1].granted);
    }
}

static void guard_counters(void)
{
    prop_game(HOST, THIRD, 0);
    place_prop(12, PROP_COUNTER, 31, 0);
    place_prop(13, PROP_COUNTER, 32, 0);
    uint32_t guard = beast("xBrute", 500, 60), other = beast("xBrute", 564, 60);
    world[guard].wire.sends = 31;
    world[other].wire.sends = 32;
    people[THIRD].flags = 0;
    run(2);
    assert(nx_engine_beast_hurt(world[guard].a.ent, 65, 1, -1));
    --props[12].state.wait;
    assert(!eyes.kill(world[other].a.ent, 0));
    world[other].live = 0;
    run(10);
    assert(last(GONE));
    letter fix = prop_packet(WORLD_PAGE, MAP_FIX, JOINER);
    assert(!coop_break_intro(THIRD));
    letter bits = prop_packet(WORLD_PAGE, MAP_BITS, THIRD);
    letter saved = prop_packet(WORLD_PAGE, MAP_SAVE, THIRD);
    for (int id = JOINER; id <= THIRD; ++id) {
        prop_game(id, THIRD, 0);
        place_prop(12, PROP_COUNTER, 31, 0);
        place_prop(13, PROP_COUNTER, 32, 0);
        if (id == JOINER)
            prop_send(HOST, fix);
        else {
            prop_send(HOST, bits);
            prop_send(HOST, saved);
            prop_ready(241);
        }
        for (int k = 0; k < 75; ++k)
            prop_step(16);
        assert(props[12].state.wait == 1 && props[13].state.wait == 2 && !tags);
    }
}

static void guest_rules(int save)
{
    nmail = 0;
    begin(JOINER);
    respawn = 1;
    no_drops = 0;
    for (int i = 0; i < 512; ++i)
        put("xWalkItem", (float)i, 1);
    run(32);
    assert(!respawn && no_drops);
    if (save) {
        nx_coop_people_out();
        assert(respawn && !no_drops);
        run(1);
        assert(!respawn && no_drops);
    }
    nx_coop_round();
    assert(respawn && !no_drops);
    for (int maxed = 1; maxed >= 0; --maxed)
        for (int later = 0; later < 2; ++later) {
            respawn = (uint8_t)maxed;
            difficulty = maxed ? 5 : 2;
            people[HOST].proof = 2;
            run(2);
            assert(!respawn);
            respawn = (uint8_t)!maxed;
            difficulty = maxed ? 2 : 5;
            run(later);
            nx_coop_round();
            assert(respawn == !maxed);
        }
    difficulty = 2;
    respawn = 0;
}

static void retry_button(const letter *hello, int before)
{
    begin(JOINER);
    uint32_t lever = put("xSwitch", 80, 10);
    run(62);
    nmail = 0;
    if (before) {
        people[HOST].proof = 0;
        nx_engine_use(world[lever].a.ent, 1);
        assert(!last(USE));
        people[HOST].proof = 2;
    }
    letter sent[3];
    for (int k = 0; k < 3; ++k) {
        nmail = 0;
        nx_engine_use(world[lever].a.ent, 1);
        assert(last(USE));
        sent[k] = *last(USE);
    }
    begin(HOST);
    lever = put("xSwitch", 80, 10);
    greet(hello);
    nmail = pressed = 0;
    for (int k = 0; k < 3; ++k) {
        world[lever].wire.ready = before || k;
        prop_send(JOINER, sent[k]);
        run(2);
        assert((pressed == lever) == (before ? k == 0 : k == 1));
        pressed = 0;
    }
    for (int k = 0; k < nmail; ++k)
        if (mail[k].msg == USE && mail[k].to == JOINER) {
            letter ack = mail[k];
            begin(JOINER);
            lever = put("xSwitch", 80, 10);
            run(62);
            if (before)
                people[HOST].proof = 0;
            nx_engine_use(world[lever].a.ent, 1);
            people[HOST].proof = 2;
            pressed = 0;
            prop_send(HOST, ack);
            run(1);
            assert(!pressed);
            nx_engine_use(world[lever].a.ent, 1);
            assert(last(USE)->blob[11] == 1);
            return;
        }
    assert(0);
}

static void blocked_button(const letter *hello, int turns, int joining)
{
    group_host(hello, FOURTH);
    uint32_t lever = put("xSwitch", 80, 10);
    run(62);
    blocked_peer = FOURTH;
    nmail = 0;
    for (int i = 0; i < turns; ++i) {
        if (joining && i == 1)
            coop_uses_restart(FOURTH);
        say(FOURTH, hello);
        say(JOINER, hello);
        if (!i && turns == 2)
            row_use(JOINER, (uint16_t)lever, 0, 1);
        else
            nx_engine_use(world[lever].a.ent, 1);
        run(1);
    }
    nx_coop_left(THIRD);
    blocked_peer = 0;
    nmail = 0;
    keep_saying(hello, turns + 4);
    letter queued[8];
    int n = 0;
    for (int i = 0; i < nmail; ++i)
        if (mail[i].to == FOURTH && mail[i].msg == USE) {
            assert(n < turns && mail[i].blob[11] == n);
            queued[n++] = mail[i];
        }
    assert(n == turns);
    begin(FOURTH);
    uint32_t other = put("xSwitch", 80, 10);
    placements.at[other].ent.gen = 0;
    place_at(lever, other);
    run(62);
    for (int i = 0; i < n; ++i) {
        pressed = 0;
        prop_send(HOST, queued[i]);
        run(1);
        assert(pressed == other);
    }
    nx_engine_use(world[other].a.ent, 1);
    assert(last(USE)->blob[11] == turns);
    present = THIRD;
}
