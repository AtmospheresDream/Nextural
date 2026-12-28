static struct {
    nx_game_ent ent;
    coop_change state;
    int hits;
} props[COOP_ROWS];
static int tags, prizes, blasts, awards, wrecks;
static int gate;
static uint64_t allow, receive;
static float prize[3];

static int prop_bounds(nx_game_ent ent, float centre[3], float half[3])
{
    if (!coop_same_ent(ent, props[0].ent))
        return 0;
    memset(centre, 0, 3 * sizeof(float));
    half[0] = 640;
    half[1] = 124;
    half[2] = 3;
    return 1;
}

static int prop_read(nx_game_ent ent, coop_change *c)
{
    if (!at(ent))
        return 0;
    uint16_t turn = c->turn;
    *c = props[c->row].state;
    c->turn = turn;
    if (gate && c->row == 2)
        c->delay = (uint8_t)(now < allow ? ((allow - now) * 60 + 999) / 1000 : 0);
    return 1;
}

static int prop_apply(nx_game_ent ent, const coop_change *c, int live)
{
    thing *t = at(ent);
    if (!t)
        return 0;
    int k = c->row;
    assert(coop_same_ent(ent, props[k].ent));
    if (!live) {
        if (gate && k == 2)
            allow = now + c->delay * 1000u / 60;
        props[k].state = *c;
        if (c->kind == PROP_EXIT)
            t->wire.tag = c->flags & PROP_UP ? 0 : 10;
        if (c->flags & PROP_GONE)
            t->live = 0;
        else
            t->a.hp = c->value;
        return 1;
    }
    if (gate && k == 2 && now < allow)
        return 0;
    if (gate && k == 2)
        allow = now + 250;
    ++props[k].hits;
    if (c->kind == PROP_SWITCH || c->kind == PROP_ONCE || c->kind == PROP_DOOR) {
        if (c->kind == PROP_DOOR)
            props[k].state.flags = PROP_UP;
        else
            props[k].state.flags ^= PROP_UP;
        props[k].state.delay = 15;
    } else {
        if (c->kind == PROP_BARREL) {
            ++blasts;
            if (!coop_replaying())
                ++wrecks;
        }
        t->live = 0;
    }
    if (t->wire.sends == 99)
        props[5].state.flags = PROP_UP;
    if (t->wire.sends == 10 && (!gate || now >= receive)) {
        receive = now + 33;
        props[9].state.flags ^= PROP_UP;
        if (props[12].state.kind == PROP_EXIT) {
            at(props[12].ent)->wire.tag = 0;
            props[12].state.flags = PROP_UP;
            props[12].state.wait = 20;
        }
        if (props[6].state.kind == PROP_TIMER) {
            props[6].state.wait++;
            props[10].state.flags ^= PROP_UP;
        }
    }
    if (t->wire.sends == 10 && props[11].state.kind == PROP_COUNTER && --props[11].state.wait == 0) {
        at(props[11].ent)->live = 0;
        props[10].state.flags ^= PROP_UP;
    }
    tags += t->wire.sends != 0;
    if (!coop_replaying()) {
        int drop = c->kind == PROP_CRATE ? c->drop : 0;
        if (drop) {
            coop_prop_roll(c->row, t->a.pos);
            if (!coop_prop_shared()) {
                ++prizes;
                awards = drop;
                memcpy(prize, t->a.pos, sizeof prize);
            }
        }
        coop_prop_hit(c->row, 0, 1, drop);
    }
    return 1;
}

static int prop_prize(const float pos[3], const char *name)
{
    assert(isfinite(pos[0]) && coop_drop_number(name));
    ++prizes;
    memcpy(prize, pos, sizeof prize);
    awards = coop_drop_number(name);
    return 1;
}

static void place_prop(unsigned k, uint8_t kind, int tag, int sends)
{
    uint32_t id = put("xObject", (float)k / 32, 50);
    nx_game_ent ent = world[id].a.ent;
    world[id].wire = (nx_wire){.tag = tag, .sends = sends};
    props[k].ent = ent;
    props[k].state = (coop_change){.row = (uint16_t)k, .kind = kind, .value = kind == PROP_FIELD || kind == PROP_TIMER ? 0 : 50};
    if (kind == PROP_EXIT)
        props[k].state.value = 0;
    if (kind == PROP_COUNTER) {
        props[k].state.value = 0;
        props[k].state.wait = 2;
    }
    coop_placement p = {.ent = ent, .start = {(float)k / 32}, .hp = 50, .tag = tag, .sends = sends,
                        .kind = kind, .loot = kind == PROP_CRATE};
    coop_bind_prop(k, &p);
}

static void prop_room(int many)
{
    memset(props, 0, sizeof props);
    if (many > 0)
        for (unsigned i = 0; i < 500; ++i)
            place_prop(2 * i, many == 2 ? PROP_CRATE : PROP_GLASS, 0, 0);
    else {
        place_prop(0, PROP_GLASS, 0, 99);
        place_prop(1, PROP_CRATE, 0, 0);
        place_prop(2, PROP_SWITCH, 0, 10);
        place_prop(3, PROP_BARREL, 0, 0);
        place_prop(4, PROP_WALL, 0, 99);
        place_prop(5, PROP_FIELD, 99, 0);
        place_prop(7, PROP_ONCE, 0, 10);
        place_prop(8, PROP_DOOR, 0, 0);
        place_prop(9, PROP_FIELD, 10, 0);
    }
    place_prop(4094, PROP_GLASS, 0, 0);
}

static void prop_game(int id, int players, int many)
{
    left = 100;
    present = players;
    begin(id);
    gate = 0;
    allow = receive = 0;
    memset(prize, 0, sizeof prize);
    coop.joined = 1;
    coop.round = 241;
    coop.loads = 13;
    coop.ready_at = 1;
    coop.ticks = 1;
    coop.now = (double)now;
    coop_props = (coop_scenery){NULL, prop_read, prop_apply, prop_prize, prop_bounds};
    tags = prizes = awards = blasts = wrecks = nmail = 0;
    for (int i = 2; i <= players; ++i)
        people[i] = (person){.proof = 2, .flags = PRESENT | ALIVE, .heard = now, .spoke = now, .ready = 1, .load = 13};
    prop_room(many);
    if (id != HOST && many >= 0) {
        side = HOST;
        assert(!coop_break_intro(id));
        side = id;
        const letter *page = last(WORLD_PAGE);
        assert(page);
        coop_hear_map(HOST, WORLD_PAGE, (const uint8_t *)page->blob, page->v[0].len);
        coop_break_ready(coop.round);
        coop_break_frame();
        nmail = 0;
    }
}

static void smash(int k, int drop)
{
    coop_change c = props[k].state;
    c.drop = (uint8_t)drop;
    assert(prop_apply(props[k].ent, &c, 1));
}

static void prop_step(unsigned ms)
{
    now += ms;
    coop.now = (double)now;
    ++coop.ticks;
    coop_break_frame();
}

static letter prop_packet(int msg, int op, int to)
{
    for (int i = nmail; i--;)
        if (mail[i].msg == msg && mail[i].to == to && mail[i].blob[0] == op)
            return mail[i];
    assert(0);
    return (letter){0};
}

static void prop_send(int from, letter l)
{
    l.v[0].str = l.blob;
    nx_coop_message(from, l.msg, l.v, 1);
}

static void prop_ready(int round)
{
    nx_net_value v[3] = {{.num = 13}, {.num = round}};
    nx_coop_message(HOST, READY, v, 3);
}

static void together(int players)
{
    prop_game(players, players, 0);
    showing = 99;
    assert(coop_ignore_prop(0));
    showing = 0;
    smash(0, 0);
    smash(1, 2);
    smash(2, 0);
    assert(tags == 2 && !nmail && !prizes);
    left = 0;
    prop_step(17);
    assert(!nmail);
    left = 100;
    prop_step(17);
    letter theirs = prop_packet(IMPACT, MAP_EVENT, HOST);
    prop_game(HOST, players, 0);
    smash(0, 0);
    smash(1, 5);
    smash(2, 0);
    prop_send(players, theirs);
    prop_send(players, theirs);
    left = 0;
    prop_step(17);
    assert(tags == 2 && !nmail && prizes == 1 && awards == 5);
    left = 100;
    prop_step(17);
    for (int i = 2; i <= players; ++i)
        assert(prop_packet(WORLD_PAGE, MAP_EVENT, i).v[0].len == 62);
    letter won = prop_packet(WORLD_PAGE, MAP_EVENT, players);
    letter fix = prop_packet(WORLD_PAGE, MAP_FIX, players);
    prop_step(180);
    letter echo = prop_packet(PHASE, MAP_ECHO, players);
    prop_game(players, players, 0);
    smash(0, 0);
    smash(1, 2);
    smash(2, 0);
    prop_send(HOST, echo);
    prop_step(17);
    prop_send(HOST, won);
    prop_send(HOST, fix);
    prop_step(17);
    assert(tags == 2 && props[2].hits == 1 && prizes == 1 && awards == 5 && props[5].state.flags == PROP_UP);
    assert(!count_of(IMPACT));
    prop_game(players, players, 0);
    prop_send(HOST, echo);
    prop_step(17);
    prop_send(HOST, won);
    prop_step(17);
    assert(tags == 2 && props[2].hits == 1 && prizes == 1 && awards == 5 && !count_of(IMPACT));
}

static void late_props(int players)
{
    prop_game(HOST, players, 1);
    for (unsigned i = 0; i < 500; ++i)
        smash((int)i * 2, 0);
    left = 0;
    assert(coop_break_intro(players));
    smash(4094, 0);
    left = 100;
    assert(!coop_break_intro(players));
    prop_step(17);
    letter bits = prop_packet(WORLD_PAGE, MAP_BITS, players);
    letter after = prop_packet(WORLD_PAGE, MAP_EVENT, players);
    assert(bits.v[0].len == 533 && after.v[0].len == 30);
    prop_game(players, players, 1);
    coop.ready_at = 0;
    coop_enter_round(241);
    prop_send(HOST, bits);
    prop_step(17);
    assert(count("xObject") == 501);
    prop_ready(241);
    prop_step(17);
    assert(count("xObject") == 1 && !tags && !blasts);
    prop_send(HOST, after);
    prop_step(17);
    assert(!count("xObject") && props[4094].hits == 1);
    prop_game(HOST, players, 1);
    ++coop.round;
    assert(!coop_break_intro(players));
    bits = prop_packet(WORLD_PAGE, MAP_BITS, players);
    prop_game(players, players, 1);
    coop_enter_round(242);
    prop_send(HOST, bits);
    prop_ready(242);
    prop_send(HOST, after);
    prop_step(17);
    assert(count("xObject") == 501);
}

static void bad_props(int players)
{
    prop_game(players, players, 0);
    smash(0, 0);
    smash(2, 0);
    prop_step(16);
    letter ok = prop_packet(IMPACT, MAP_EVENT, HOST);
    prop_game(HOST, players, 0);
    const int corrupt[] = {0, 1, 2, 5, 23, 26, 30, 31, 32};
    for (unsigned i = 0; i < NX_COUNT(corrupt); ++i) {
        letter bad = ok;
        bad.blob[corrupt[i]] = (char)255;
        prop_send(players, bad);
    }
    letter short_one = ok;
    --short_one.v[0].len;
    prop_send(players, short_one);
    short_one.msg = WORLD_PAGE;
    prop_send(players, short_one);
    prop_step(16);
    assert(!tags);
    letter stale = ok;
    stale.v[0].len = 32;
    stale.blob[21] = 2;
    stale.blob[23] = PROP_SWITCH;
    stale.blob[24] = 0;
    stale.blob[30] = 1;
    stale.blob[31] = 0;
    for (int i = 0; i < 96; ++i)
        prop_send(players, stale);
    prop_send(players, ok);
    prop_step(16);
    assert(!tags);
    now += 1000;
    prop_send(players, ok);
    coop_break_left(players);
    ++people[players].load;
    prop_send(players, ok);
    prop_step(16);
    assert(!tags);
    ok.blob[5]++;
    world[props[0].ent.index].a.ent.gen++;
    prop_send(players, ok);
    prop_step(16);
    assert(tags == 1 && !props[0].hits && props[2].hits == 1);
}

static void late_drops(int players)
{
    letter pages[18];
    prop_game(HOST, players, 2);
    for (int i = 0; i < 500; ++i)
        smash(2 * i, 1 + i % 15);
    left = 0;
    assert(coop_break_intro(players) && !nmail);
    left = 100;
    assert(coop_break_intro(players) && nmail == 13);
    assert(!coop_break_intro(players) && nmail == 18);
    memcpy(pages, mail, sizeof pages);
    prop_game(players, players, 2);
    coop.ready_at = 0;
    for (unsigned i = 0; i < NX_COUNT(pages); ++i) {
        assert(pages[i].blob[0] == (i ? MAP_SAVE : MAP_BITS));
        prop_send(HOST, pages[i]);
        prop_step(16);
        assert(count("xObject") == 501 && !prizes);
    }
    prop_ready(241);
    prop_step(16);
    assert(prizes == 500 && count("xObject") == 1 && !tags && !blasts);
    for (int i = 0; i < 500; ++i)
        assert(props[2 * i].state.drop == 1 + i % 15);
    prop_ready(241);
    prop_step(16);
    assert(prizes == 500);
}

static void distant_shot(int players)
{
    const coop_fired shot = {.id = players, .n = 1, .kind = NX_SHOT_SHELL, .seq = 9, .pos = {0, 0, -4000}};
    prop_game(players, players, 0);
    coop_break_shot(&shot);
    smash(0, 0);
    prop_step(16);
    letter hit = prop_packet(IMPACT, MAP_EVENT, HOST);
    prop_game(HOST, players, 0);
    memcpy(people[players].pos, shot.pos, sizeof shot.pos);
    coop_break_shot(&shot);
    letter wrong = hit;
    wrong.blob[29] = NX_SHOT_TOOL;
    prop_send(players, wrong);
    prop_step(751);
    assert(!tags);
    letter denied = prop_packet(WORLD_PAGE, MAP_FIX, players);
    prop_game(players, players, 0);
    smash(0, 0);
    prop_send(HOST, denied);
    prop_step(16);
    assert(coop_break_reload());
    prop_game(HOST, players, 0);
    memcpy(people[players].pos, shot.pos, sizeof shot.pos);
    coop_break_shot(&shot);
    prop_send(players, hit);
    now += 6500;
    nx_coop_frame(session, 0, 1);
    assert(!tags);
    prop_step(16);
    assert(tags == 1);
}

static void damage_props(int players)
{
    prop_game(players, players, 0);
    coop_prop_hit(0, 15, 0, 0);
    prop_step(1);
    assert(count_of(PHASE) == 1);
    coop_prop_hit(0, 10, 0, 0);
    prop_step(249);
    assert(count_of(PHASE) == 1);
    prop_step(1);
    assert(count_of(PHASE) == 2);
    letter hit = prop_packet(PHASE, MAP_DAMAGE, HOST);
    prop_game(HOST, players, 0);
    prop_send(players, hit);
    prop_send(players, hit);
    prop_step(17);
    assert(props[0].state.value == 25);
    prop_send(players, hit);
    prop_step(260);
    assert(props[0].state.value == 25);
    props[0].state.value = 20;
    coop_prop_hit(0, 5, 0, 0);
    hit.blob[7] ^= 1;
    prop_send(players, hit);
    prop_step(260);
    assert(props[0].state.value == 20);
    prop_game(HOST, players, 0);
    props[0].state.value = 25;
    coop_prop_hit(0, 25, 0, 0);
    hit.blob[7] ^= 1;
    prop_send(players, hit);
    prop_step(17);
    assert(tags == 1 && props[0].hits == 1 && count_of(WORLD_PAGE));
}

static void switches_and_barrel(int players)
{
    prop_game(players, players, 0);
    smash(2, 0);
    smash(3, 0);
    smash(4, 0);
    smash(7, 0);
    smash(8, 0);
    prop_step(17);
    letter hit = prop_packet(IMPACT, MAP_EVENT, HOST);
    prop_step(260);
    smash(2, 0);
    smash(7, 0);
    prop_step(17);
    letter again = prop_packet(IMPACT, MAP_EVENT, HOST);
    prop_game(HOST, players, 0);
    gate = 1;
    prop_send(players, hit);
    nx_coop_frame(session, 0, 1);
    assert(!tags);
    prop_step(17);
    assert(tags == 3 && blasts == 1 && !wrecks && props[8].hits == 1);
    uint32_t brute = beast("xBrute", 200, 300);
    coop_share_beasts();
    coop_introduce_beasts(players);
    const letter *intro = last(MEET);
    coop_head head;
    coop_meeting met;
    assert(intro && nxc_take_meets((const uint8_t *)intro->blob, intro->v[0].len, &head, &met, 1) == 1);
    assert(met.reference == coop_row_of(world[brute].a.ent));
    uint8_t room[NX_NET_BLOB_MAX];
    head.number = 4;
    size_t used = nxc_put_head(room, sizeof room, &head);
    coop_hit burn = {met.id, met.turnover, -1, 192};
    used = nxc_put_hit(room, sizeof room, used, &burn);
    letter claim = blob(HIT, room, used);
    claim.blob[1]++;
    prop_send(players, claim);
    claim.blob[1]--;
    prop_send(players == JOINER ? THIRD : JOINER, claim);
    assert(world[brute].a.hp == 300);
    prop_send(players, claim);
    prop_send(players, claim);
    assert(world[brute].a.hp == 108);
    prop_send(players, again);
    prop_step(17);
    assert(tags == 3);
    prop_send(players, again);
    prop_step(260);
    assert(tags == 3);
    again.blob[30] = 3;
    prop_send(players, again);
    prop_step(16);
    assert(tags == 4 && props[2].hits == 2 && props[7].hits == 1 && blasts == 1);
    smash(1, 7);
    coop_break_left(players);
    assert(!coop_break_intro(players));
    letter bits = prop_packet(WORLD_PAGE, MAP_BITS, players);
    letter saved = prop_packet(WORLD_PAGE, MAP_SAVE, players);
    prop_game(players, players, 0);
    prop_send(HOST, bits);
    prop_send(HOST, saved);
    prop_ready(241);
    prop_step(17);
    assert(tags == 0 && blasts == 0 && prizes == 1 && awards == 7 && !at(props[4].ent));
    assert(props[5].state.flags == PROP_UP && props[7].state.flags == PROP_UP && props[8].state.flags == PROP_UP);
    coop_break_history(99, 1);
    assert(at(props[5].ent)->wire.tag != 99);
    coop_break_history(99, 0);
    assert(at(props[5].ent)->wire.tag == 99);
    coop_break_history(99, 1);
    coop.ticks += 60;
    prop_step(16);
    assert(at(props[5].ent)->wire.tag == 99);
}

static void blocked_turns(int players)
{
    prop_game(HOST, players, 0);
    left = 0;
    smash(2, 0);
    prop_step(260);
    smash(2, 0);
    prop_step(16);
    assert(!nmail);
    left = 100;
    prop_step(16);
    letter first = prop_packet(WORLD_PAGE, MAP_EVENT, players);
    prop_step(16);
    letter second_turn = prop_packet(WORLD_PAGE, MAP_EVENT, players);
    assert(first.blob[24] == 1 && second_turn.blob[24] == 2);
    prop_game(players, players, 0);
    gate = 1;
    prop_send(HOST, first);
    prop_step(16);
    prop_send(HOST, second_turn);
    prop_step(16);
    assert(tags == 1);
    prop_step(260);
    assert(tags == 2 && props[2].state.flags == 0 && !count_of(IMPACT));
}

static void refused_turn(int players)
{
    prop_game(players, players, 0);
    smash(2, 0);
    prop_step(16);
    letter one = prop_packet(IMPACT, MAP_EVENT, HOST);
    prop_step(260);
    smash(2, 0);
    prop_step(16);
    letter two = prop_packet(IMPACT, MAP_EVENT, HOST);
    prop_game(HOST, players, 0);
    gate = 1;
    prop_send(players, one);
    prop_step(16);
    assert(props[9].state.flags == PROP_UP);
    prop_send(players, two);
    prop_step(16);
    assert(tags == 1);
    letter fix = prop_packet(WORLD_PAGE, MAP_FIX, players);
    assert(fix.v[0].len == 61);
    prop_game(players, players, 0);
    smash(2, 0);
    smash(2, 0);
    assert(props[9].state.flags == 0);
    prop_send(HOST, fix);
    prop_step(16);
    assert(props[2].state.flags == PROP_UP && props[9].state.flags == PROP_UP && tags == 2);
}

static void fuse_and_loss(int players)
{
    prop_game(players, players, 0);
    coop_prop_hit(3, 40, 0, 0);
    assert(!coop_hold_fuse(3));
    prop_step(16);
    letter light = prop_packet(PHASE, MAP_DAMAGE, HOST);
    prop_game(HOST, players, 0);
    prop_send(players, light);
    prop_step(16);
    assert(props[3].state.value == 10 && coop_hold_fuse(3));
    coop_break_left(players);
    assert(!coop_hold_fuse(3));
    props[3].state.wait = 21;
    prop_step(16);
    assert(!coop_break_intro(players));
    letter bits = prop_packet(WORLD_PAGE, MAP_BITS, players);
    letter lit = prop_packet(WORLD_PAGE, MAP_SAVE, players);
    smash(4, 0);
    prop_step(16);
    prop_step(600);
    nmail = 0;
    prop_step(501);
    letter late = prop_packet(PHASE, MAP_ECHO, players);
    prop_game(players, players, 0);
    prop_send(HOST, bits);
    prop_send(HOST, lit);
    prop_ready(241);
    prop_step(16);
    assert(props[3].state.value == 10 && props[3].state.wait == 21 && coop_hold_fuse(3));
    prop_send(HOST, late);
    prop_send(HOST, late);
    prop_step(16);
    assert(tags == 1 && props[4].hits == 1);
}

static void damage_clock(int players)
{
    prop_game(HOST, players, 0);
    coop_prop_hit(0, 10, 0, 0);
    prop_step(16);
    letter a = prop_packet(PHASE, MAP_HEALTH, players);
    coop_prop_hit(0, 5, 0, 0);
    prop_step(250);
    letter b = prop_packet(PHASE, MAP_HEALTH, players);
    a.blob[13] = a.blob[14] = (char)255;
    b.blob[13] = b.blob[14] = 0;
    prop_game(players, players, 0);
    prop_send(HOST, a);
    prop_send(HOST, b);
    prop_step(16);
    assert(props[0].state.value == 35);
    float stale = 1;
    memcpy(a.blob + 24, &stale, 4);
    prop_send(HOST, a);
    prop_step(16);
    assert(props[0].state.value == 35);
}


static void receive_shot(const coop_fired *f)
{
    uint8_t b[1 + COOP_FIRED_BYTES + 4 * COOP_PELLETS] = {1};
    size_t len = coop_tell_fired(b + 1, f);
    coop_hear_shots(f->id, b, 1 + len, coop.now);
}

static void rockets(int players, int row)
{
    coop_fired a = {.id = players, .n = 1, .kind = NX_SHOT_ROCKET, .seq = 7, .speed = 45, .pos = {0, 0, -4000},
                    .way = {{0, .04f}}};
    coop_fired b = a;
    b.seq = 8;
    b.way[0][0] = 1.57f;
    prop_game(players, players, 0);
    coop_break_shot(&a);
    uint16_t first = coop_prop_launch();
    prop_step(700);
    coop_break_shot(&b);
    assert(coop_prop_launch() != first);
    prop_step(780);
    if (row == 4)
        coop_prop_source(first);
    smash(row, 0);
    coop_prop_source(0);
    prop_step(16);
    letter hit = prop_packet(IMPACT, MAP_EVENT, HOST);
    assert(hit.blob[28] == 7);
    prop_game(HOST, players, 0);
    memcpy(people[players].pos, a.pos, sizeof a.pos);
    for (int i = 0; i < COOP_KNOWN; ++i) {
        coop_told *t = &people[players].told[i];
        *t = (coop_told){.flags = ALIVE, .gun = 6, .yaw = -1.57f};
        memcpy(t->pos, a.pos, sizeof a.pos);
        people[players].told_at[i] = coop.now;
    }
    people[players].ntold = COOP_KNOWN;
    receive_shot(&b);
    prop_send(players, hit);
    prop_step(16);
    assert(!tags);
    receive_shot(&a);
    prop_step(100);
    assert(tags == 1);
    for (int i = 0; i < 16; ++i) {
        prop_send(players, hit);
        prop_step(130);
    }
    assert(tags == 1 && props[row].hits == 1);
    prop_game(HOST, players, 0);
    memcpy(people[players].pos, a.pos, sizeof a.pos);
    receive_shot(&b);
    receive_shot(&a);
    prop_send(players, hit);
    prop_step(16);
    assert(tags == 1 && props[row].hits == 1);
}

static void old_reply(int players)
{
    prop_game(players, players, 0);
    smash(2, 0);
    prop_step(16);
    letter first = prop_packet(IMPACT, MAP_EVENT, HOST);
    prop_step(270);
    smash(2, 0);
    prop_step(16);
    letter next = prop_packet(IMPACT, MAP_EVENT, HOST);
    prop_game(HOST, players, 0);
    gate = 1;
    prop_send(players, first);
    prop_step(16);
    letter reply = prop_packet(WORLD_PAGE, MAP_EVENT, players);
    prop_send(players, next);
    prop_step(238);
    assert(tags == 1);
    letter refusal = prop_packet(WORLD_PAGE, MAP_FIX, players);
    prop_send(players, next);
    prop_step(147);
    assert(tags == 1);
    prop_game(players, players, 0);
    smash(2, 0);
    prop_step(16);
    prop_step(270);
    smash(2, 0);
    prop_step(16);
    prop_send(HOST, reply);
    prop_step(91);
    assert(count_of(IMPACT) == 2);
    prop_send(HOST, refusal);
    prop_step(254);
    prop_step(501);
    assert(tags == 2 && props[2].state.flags == PROP_UP && count_of(IMPACT) == 2);
    next.msg = WORLD_PAGE;
    prop_send(HOST, next);
    prop_step(16);
    assert(tags == 2);
}

static void linked_game(int id, int players)
{
    prop_game(id, players, 0);
    gate = 1;
    place_prop(6, PROP_TIMER, 10, 11);
    place_prop(10, PROP_FIELD, 11, 0);
}

static void blocked_receiver(int players)
{
    linked_game(players, players);
    smash(2, 0);
    prop_step(16);
    letter shot = prop_packet(IMPACT, MAP_EVENT, HOST);
    linked_game(HOST, players);
    prop_send(players, shot);
    prop_step(16);
    letter first = prop_packet(WORLD_PAGE, MAP_EVENT, players);
    smash(7, 0);
    prop_step(16);
    assert(tags == 2 && props[9].state.flags == PROP_UP);
    letter last_turn = prop_packet(WORLD_PAGE, MAP_EVENT, players);
    letter fix = prop_packet(WORLD_PAGE, MAP_FIX, players);
    linked_game(players, players);
    smash(2, 0);
    prop_send(HOST, first);
    prop_step(120);
    prop_send(HOST, last_turn);
    prop_send(HOST, fix);
    prop_step(16);
    assert(tags == 2 && props[9].state.flags == PROP_UP);
    assert(props[6].state.wait == 1 && props[10].state.flags == PROP_UP);
}

static void pending_turns(int players)
{
    prop_game(HOST, players, 0);
    smash(2, 0);
    prop_step(16);
    letter one = prop_packet(WORLD_PAGE, MAP_EVENT, players);
    coop_break_left(players);
    assert(!coop_break_intro(players));
    letter bits = prop_packet(WORLD_PAGE, MAP_BITS, players);
    letter saved = prop_packet(WORLD_PAGE, MAP_SAVE, players);
    prop_step(260);
    smash(2, 0);
    prop_step(16);
    letter two = prop_packet(WORLD_PAGE, MAP_EVENT, players);
    letter fix = prop_packet(WORLD_PAGE, MAP_FIX, players);
    for (int late = 0; late < 2; ++late) {
        prop_game(players, players, 0);
        gate = 1;
        if (late) {
            prop_send(HOST, bits);
            prop_send(HOST, saved);
            prop_ready(241);
        } else
            prop_send(HOST, one);
        prop_step(16);
        prop_send(HOST, two);
        prop_send(HOST, fix);
        prop_step(16);
        assert(tags == 1 - late);
        prop_step(260);
        prop_send(HOST, two);
        prop_step(16);
        assert(tags == 2 - late && !props[2].state.flags && !props[9].state.flags);
    }
}

static void no_map(int players)
{
    prop_game(HOST, players, 0);
    place_prop(6, PROP_CHAIR, 0, 0);
    assert(!coop_break_intro(players));
    letter bits = prop_packet(WORLD_PAGE, MAP_BITS, players);
    for (int changed = 0; changed < 2; ++changed) {
        prop_game(players, players, -1);
        coop.ready_at = 0;
        if (changed) {
            smash(1, 7);
            people[HOST].proof = 3;
            prop_send(HOST, bits);
        }
        prop_ready(241);
        prop_step(16);
        if (!changed)
            smash(1, 7);
        prop_step(22500);
        assert(!coop_prop_shared() && !count_of(IMPACT) && prizes == 1 && awards == 7);
    }
    prop_game(players, players, -1);
    coop.ready_at = 0;
    smash(1, 7);
    assert(!prizes);
    coop_break_left(HOST);
    assert(prizes == 1 && awards == 7);
}

static void burst(int players)
{
    prop_game(players, players, 0);
    for (unsigned i = 0; i < 48; ++i) {
        place_prop(50 + i, PROP_GLASS, 0, 0);
        smash(50 + (int)i, 0);
    }
    prop_step(16);
    prop_step(114);
    prop_step(371);
    smash(7, 0);
    prop_step(16);
    int early = nmail;
    prop_step(520);
    prop_step(520);
    static letter sent[32];
    int count_sent = nmail;
    assert(count_sent < 32);
    memcpy(sent, mail, (size_t)count_sent * sizeof *sent);
    prop_game(HOST, players, 0);
    for (unsigned i = 0; i < 48; ++i)
        place_prop(50 + i, PROP_GLASS, 0, 0);
    for (int i = 0; i < early; ++i)
        prop_send(players, sent[i]);
    prop_step(16);
    assert(props[7].hits == 1);
    prop_game(HOST, players, 0);
    for (unsigned i = 0; i < 48; ++i)
        place_prop(50 + i, PROP_GLASS, 0, 0);
    for (int i = early; i < count_sent; ++i)
        prop_send(players, sent[i]);
    prop_step(16);
    assert(props[7].hits == 1);
}

static void paused_blast(int players)
{
    prop_game(players, players, 0);
    smash(3, 0);
    prop_step(16);
    letter hit = prop_packet(IMPACT, MAP_EVENT, HOST);
    prop_game(HOST, players, 0);
    beast("xBrute", 200, 300);
    coop_share_beasts();
    coop_introduce_beasts(players);
    letter meet = *last(MEET);
    prop_send(players, hit);
    prop_step(16);
    letter win = prop_packet(WORLD_PAGE, MAP_EVENT, players);
    prop_game(players, players, 0);
    uint32_t id = beast("xBrute", 200, 300);
    int before = did.bled;
    coop_follow_beasts();
    prop_send(HOST, meet);
    coop_prop_blast(4);
    assert(eyes.hurt(world[id].a.ent, 160, 0, -1));
    assert(eyes.hurt(world[id].a.ent, 32, 0, -1));
    assert(did.bled == before + 2);
    coop_prop_blast(0);
    smash(3, 0);
    prop_step(11000);
    people[HOST].flags = PRESENT;
    people[HOST].heard = now;
    coop_follow_beasts();
    assert(!count_of(HIT));
    prop_send(HOST, win);
    prop_step(16);
    coop_follow_beasts();
    coop_follow_beasts();
    coop_head head;
    coop_hit hits[2];
    const letter *l = last(HIT);
    assert(count_of(HIT) == 1 && l && nxc_take_hits((const uint8_t *)l->blob, l->v[0].len, &head, hits, 2) == 1 &&
           head.number == 4 && hits[0].damage == 192);
}

static void old_frames(int players)
{
    prop_game(HOST, players, 0);
    smash(2, 0);
    smash(8, 0);
    props[8].state.value = 1;
    prop_step(16);
    letter fix = prop_packet(WORLD_PAGE, MAP_FIX, players);
    props[8].state.flags = 0;
    props[8].state.value = 10;
    prop_step(32);
    letter reverse = prop_packet(WORLD_PAGE, MAP_FIX, players);
    prop_game(players, players, 0);
    smash(2, 0);
    smash(8, 0);
    props[8].state.value = 17;
    props[2].state.flags = 0;
    props[2].state.delay = 0;
    prop_send(HOST, fix);
    prop_step(1110);
    assert(!props[2].state.flags && !props[2].state.delay && props[8].state.value == 17);
    prop_send(HOST, reverse);
    prop_step(16);
    assert(!props[8].state.flags && props[8].state.value == 10);
    prop_send(HOST, fix);
    prop_step(16);
    assert(!props[8].state.flags && props[8].state.value == 10 && tags == 1);
}

static void moved_drop(int players)
{
    const float moved[3] = {512, 173, -87};
    coop_fired shell = {.id = players, .n = 1, .kind = NX_SHOT_SHELL, .seq = 7, .speed = 200, .pos = {512, 0, -700}};
    prop_game(players, players, 0);
    coop_break_shot(&shell);
    memcpy(at(props[1].ent)->a.pos, moved, sizeof moved);
    smash(1, 7);
    prop_step(16);
    letter hit = prop_packet(IMPACT, MAP_EVENT, HOST);
    prop_game(HOST, players, 0);
    letter bad = hit;
    float far = 9000;
    memcpy(bad.blob + 30, &far, sizeof far);
    people[players].pos[0] = far;
    prop_send(players, bad);
    prop_step(751);
    assert(!prizes && !props[1].hits);
    memcpy(people[players].pos, shell.pos, sizeof shell.pos);
    coop_break_shot(&shell);
    prop_send(players, hit);
    prop_step(16);
    assert(prizes == 1 && awards == 7 && !memcmp(prize, moved, sizeof moved));
    letter win = prop_packet(WORLD_PAGE, MAP_EVENT, players);
    coop_break_left(players);
    assert(!coop_break_intro(players));
    letter bits = prop_packet(WORLD_PAGE, MAP_BITS, players);
    letter saved = prop_packet(WORLD_PAGE, MAP_SAVE, players);
    prop_game(players, players, 0);
    memcpy(at(props[1].ent)->a.pos, moved, sizeof moved);
    smash(1, 7);
    assert(!prizes);
    prop_send(HOST, win);
    prop_step(16);
    assert(prizes == 1 && awards == 7 && !memcmp(prize, moved, sizeof moved));
    prop_game(players, players, -1);
    prop_send(HOST, bits);
    prop_send(HOST, saved);
    prop_ready(241);
    prop_step(16);
    assert(prizes == 1 && awards == 7 && !memcmp(prize, moved, sizeof moved));
}

static void delayed_pair(int players)
{
    coop_fired shot = {.id = players, .n = 1, .kind = NX_SHOT_SHELL, .seq = 7, .speed = 200, .pos = {0, 0, -700}};
    prop_game(players, players, 0);
    coop_break_shot(&shot);
    smash(2, 0);
    prop_step(16);
    letter one = prop_packet(IMPACT, MAP_EVENT, HOST);
    prop_step(260);
    shot.seq = 8;
    coop_break_shot(&shot);
    smash(2, 0);
    prop_step(16);
    letter two = prop_packet(IMPACT, MAP_EVENT, HOST);
    assert(one.blob[28] == 7 && two.blob[28] == 8);
    prop_step(530);
    letter retry = prop_packet(IMPACT, MAP_EVENT, HOST);
    assert(retry.blob[28] == 7);
    prop_game(players, players, 0);
    smash(0, 0);
    prop_step(16);
    letter window_hit = prop_packet(IMPACT, MAP_EVENT, HOST);
    for (int full = 0; full < 2; ++full) {
        prop_game(HOST, players, 0);
        gate = 1;
        if (full) {
            for (int i = 0; i < 96; ++i)
                prop_send(players, window_hit);
            prop_step(966);
        }
        memcpy(people[players].pos, shot.pos, sizeof shot.pos);
        int before = tags;
        prop_send(players, one);
        prop_step(276);
        shot.seq = 8;
        coop_break_shot(&shot);
        prop_send(players, two);
        prop_step(16);
        shot.seq = 7;
        coop_break_shot(&shot);
        prop_step(16);
        prop_step(517);
        prop_send(players, retry);
        prop_step(16);
        prop_send(players, two);
        prop_step(266);
        prop_step(260);
        assert(tags == before + 2 && props[2].hits == 2);
    }
    prop_game(HOST, players, 0);
    memcpy(people[players].pos, shot.pos, sizeof shot.pos);
    prop_send(players, one);
    prop_step(751);
    letter no = prop_packet(WORLD_PAGE, MAP_FIX, players);
    prop_game(players, players, 0);
    smash(2, 0);
    prop_step(276);
    smash(2, 0);
    prop_step(16);
    prop_send(HOST, no);
    prop_step(510);
    assert(count_of(IMPACT) == 3 && prop_packet(IMPACT, MAP_EVENT, HOST).blob[30] == 2);
}

static void local_blasts(int players)
{
    uint32_t ids[8];
    prop_game(HOST, players, 0);
    for (unsigned i = 0; i < 8; ++i)
        beast("xBrute", 200, 300);
    coop_share_beasts();
    coop_introduce_beasts(players);
    letter meet = *last(MEET);
    prop_game(players, players, -1);
    coop.ready_at = 0;
    for (unsigned i = 0; i < 8; ++i)
        ids[i] = beast("xBrute", 200, 300);
    for (unsigned i = 0; i < 12; ++i)
        place_prop(20 + i, PROP_BARREL, 0, 0);
    coop_follow_beasts();
    prop_send(HOST, meet);
    prop_ready(241);
    for (int i = 0; i < 12; ++i) {
        coop_prop_blast(21 + i);
        for (unsigned j = 0; j < 8; ++j)
            assert(eyes.hurt(world[ids[j]].a.ent, 16, 0, -1));
        coop_prop_blast(0);
        coop_follow_beasts();
    }
    prop_step(18000);
    people[HOST].flags = PRESENT;
    people[HOST].heard = now;
    assert(eyes.hurt(world[ids[0]].a.ent, 20, 1, -1));
    coop_follow_beasts();
    coop_head head;
    coop_hit hit;
    const letter *l = last(HIT);
    assert(count_of(HIT) == 1 && l && nxc_take_hits((const uint8_t *)l->blob, l->v[0].len, &head, &hit, 1) == 1 &&
           !head.number && hit.damage == 20);
}

static void relock(int players)
{
    prop_game(players, players, 0);
    place_prop(12, PROP_EXIT, 10, 0);
    smash(7, 0);
    prop_step(16);
    letter hit = prop_packet(IMPACT, MAP_EVENT, HOST);
    prop_game(HOST, players, 0);
    place_prop(12, PROP_EXIT, 10, 0);
    people[players].pos[2] = -1000;
    prop_send(players, hit);
    prop_step(751);
    assert(!tags);
    letter fix = prop_packet(WORLD_PAGE, MAP_FIX, players);
    for (int stale = 0; stale <= 1; ++stale) {
        prop_game(players, players, 0);
        place_prop(12, PROP_EXIT, 10, 0);
        smash(7, 0);
        prop_step(350);
        thing *exit_button = at(props[12].ent);
        props[12].state.wait = 0;
        assert(!exit_button->wire.tag && props[12].state.flags == PROP_UP);
        if (stale)
            ++exit_button->a.ent.gen;
        prop_send(HOST, fix);
        prop_step(16);
        assert(coop_break_reload() == stale);
        assert(stale || (exit_button->wire.tag == 10 && !props[12].state.flags && !props[12].state.wait));
    }
}

static void off_centre(int players, int row)
{
    coop_fired shot = {.id = players, .n = 1, .kind = NX_SHOT_SHELL, .seq = 7, .speed = 200, .pos = {512, 0, -700}};
    prop_game(players, players, 0);
    coop_break_shot(&shot);
    if (row)
        at(props[row].ent)->a.pos[0] = 512;
    coop_prop_source(coop_prop_launch());
    smash(row, row ? 7 : 0);
    coop_prop_source(0);
    prop_step(16);
    letter impact = prop_packet(IMPACT, MAP_EVENT, HOST);
    for (int miss = 0; miss < 2; ++miss) {
        prop_game(HOST, players, 0);
        shot.pos[0] = miss ? 1600 : 512;
        memcpy(people[players].pos, shot.pos, sizeof shot.pos);
        coop_break_shot(&shot);
        prop_send(players, impact);
        prop_step(751);
        if (!miss) {
            assert(props[row].hits == 1 && (!row || (prizes == 1 && awards == 7 && prize[0] == 512)));
            continue;
        }
        assert(!props[row].hits && !prizes);
        letter denied = prop_packet(WORLD_PAGE, MAP_FIX, players);
        smash(row, row ? 5 : 0);
        prop_step(16);
        letter winner = prop_packet(WORLD_PAGE, MAP_EVENT, players);
        prop_game(players, players, 0);
        smash(row, row ? 7 : 0);
        prop_step(16);
        prop_send(HOST, denied);
        prop_step(16);
        assert(!prizes && (row || coop_break_reload()));
        prop_send(HOST, winner);
        prop_step(16);
        assert(!row || (prizes == 1 && awards == 5));
    }
}

static void counter_game(int id, int players)
{
    prop_game(id, players, 0);
    place_prop(10, PROP_FIELD, 11, 0);
    place_prop(11, PROP_COUNTER, 10, 11);
    gate = 1;
}

static void count_turns(int players)
{
    counter_game(players, players);
    smash(2, 0);
    prop_step(16);
    letter first = prop_packet(IMPACT, MAP_EVENT, HOST);
    prop_step(254);
    smash(2, 0);
    prop_step(16);
    letter next = prop_packet(IMPACT, MAP_EVENT, HOST);
    counter_game(HOST, players);
    prop_send(players, first);
    prop_step(16);
    letter yes = prop_packet(WORLD_PAGE, MAP_EVENT, players);
    prop_send(players, next);
    prop_step(232);
    assert(tags == 1 && props[11].state.wait == 1);
    letter no = prop_packet(WORLD_PAGE, MAP_FIX, players);
    assert(!coop_break_intro(players));
    letter bits = prop_packet(WORLD_PAGE, MAP_BITS, players);
    letter saved = prop_packet(WORLD_PAGE, MAP_SAVE, players);
    prop_step(260);
    smash(2, 0);
    prop_step(16);
    assert(props[10].state.flags);
    coop_break_left(players);
    assert(!coop_break_intro(players));
    letter finished = prop_packet(WORLD_PAGE, MAP_BITS, players);
    letter complete = prop_packet(WORLD_PAGE, MAP_SAVE, players);
    counter_game(players, players);
    smash(2, 0);
    prop_step(270);
    smash(2, 0);
    prop_step(16);
    assert(props[10].state.flags && !at(props[11].ent));
    prop_send(HOST, yes);
    prop_send(HOST, no);
    prop_step(16);
    assert(coop_break_reload() && !props[10].state.flags);
    counter_game(players, players);
    prop_send(HOST, bits);
    prop_send(HOST, saved);
    prop_ready(241);
    prop_step(16);
    assert(props[11].state.wait == 1 && !props[10].state.flags && !tags);
    counter_game(players, players);
    prop_send(HOST, finished);
    prop_send(HOST, complete);
    prop_ready(241);
    prop_step(16);
    assert(!at(props[11].ent) && props[10].state.flags && !tags);
}

static void resume_door(int players)
{
    prop_game(HOST, players, 0);
    props[8].state.flags = PROP_UP | PROP_STOP;
    smash(8, 0);
    props[8].state.value = 1;
    prop_step(16);
    letter fix = prop_packet(WORLD_PAGE, MAP_FIX, players);
    prop_game(players, players, 0);
    props[8].state.flags = PROP_UP | PROP_STOP;
    props[8].state.value = 0;
    prop_send(HOST, fix);
    prop_step(16);
    assert(props[8].state.flags == PROP_UP && props[8].state.value == 1);
}

static void breakables(void)
{
    static const int sizes[] = {2, 3, 4, 8};
    for (size_t i = 0; i < NX_COUNT(sizes); ++i) {
        int players = sizes[i];
        delayed_pair(players);
        relock(players);
        local_blasts(players);
        off_centre(players, 0);
        off_centre(players, 1);
        count_turns(players);
        resume_door(players);
        rockets(players, 0);
        rockets(players, 4);
        old_reply(players);
        blocked_receiver(players);
        pending_turns(players);
        no_map(players);
        burst(players);
        paused_blast(players);
        old_frames(players);
        moved_drop(players);
        together(players);
        late_props(players);
        late_drops(players);
        bad_props(players);
        distant_shot(players);
        damage_props(players);
        switches_and_barrel(players);
        blocked_turns(players);
        refused_turn(players);
        fuse_and_loss(players);
        damage_clock(players);
    }
    puts("co-op: breaks, drops, damage, switches and 500 late removals passed with 2, 3, 4 and 8 players");
}

static void shared_breaks(void)
{
    letter hit[2], won[2];
    for (int id = JOINER; id <= THIRD; ++id) {
        prop_game(id, THIRD, 0);
        smash(0, 0);
        smash(1, id);
        smash(2, 0);
        prop_step(16);
        hit[id - JOINER] = prop_packet(IMPACT, MAP_EVENT, HOST);
    }
    prop_game(HOST, THIRD, 0);
    prop_send(THIRD, hit[1]);
    prop_send(JOINER, hit[0]);
    prop_step(16);
    assert(tags == 2 && props[0].hits == 1 && props[2].hits == 1 && prizes == 1 && awards == THIRD);
    for (int id = JOINER; id <= THIRD; ++id)
        won[id - JOINER] = prop_packet(WORLD_PAGE, MAP_EVENT, id);
    present = FOURTH;
    people[FOURTH] = (person){.proof = 2, .flags = PRESENT | ALIVE, .heard = now, .spoke = now, .load = 13};
    blocked_peer = FOURTH;
    assert(coop_break_intro(FOURTH));
    nx_coop_left(THIRD);
    prop_send(THIRD, hit[1]);
    nmail = 0;
    prop_step(16);
    assert(!nmail && tags == 2 && prizes == 1);
    blocked_peer = 0;
    assert(!coop_break_intro(FOURTH));
    letter bits = prop_packet(WORLD_PAGE, MAP_BITS, FOURTH);
    letter saved = prop_packet(WORLD_PAGE, MAP_SAVE, FOURTH);
    people[FOURTH].ready = 1;
    nmail = 0;
    smash(4, 0);
    prop_step(16);
    assert(count_of(WORLD_PAGE) >= 2);
    for (int i = 0; i < nmail; ++i)
        assert(mail[i].to != THIRD);
    letter next = prop_packet(WORLD_PAGE, MAP_EVENT, FOURTH);
    assert(prop_packet(WORLD_PAGE, MAP_EVENT, JOINER).v[0].len == next.v[0].len);
    for (int id = JOINER; id <= THIRD; ++id) {
        prop_game(id, THIRD, 0);
        prop_send(HOST, won[id - JOINER]);
        prop_step(16);
        prop_send(HOST, won[id - JOINER]);
        prop_step(16);
        assert(tags == 2 && props[0].hits == 1 && props[2].hits == 1 && prizes == 1 && awards == THIRD);
    }
    prop_game(FOURTH, FOURTH, -1);
    coop.ready_at = 0;
    prop_send(HOST, bits);
    prop_send(HOST, saved);
    prop_step(16);
    assert(at(props[0].ent) && !prizes && !props[2].state.flags);
    prop_ready(241);
    prop_send(HOST, next);
    prop_step(16);
    assert(!at(props[0].ent) && !at(props[1].ent) && prizes == 1 && awards == THIRD);
    assert(props[2].state.flags == PROP_UP && !props[2].hits && tags == 1 && props[4].hits == 1);
    puts("co-op: two guests shared one break and switch turn, a late guest caught up as another left");
}

static void shared_exit(void)
{
    prop_game(HOST, FOURTH, 0);
    place_prop(12, PROP_EXIT, 10, 0);
    for (int id = JOINER; id <= FOURTH; ++id) {
        people[id].ready = 0;
        people[id].load = (unsigned)id + 9;
    }
    smash(0, 0);
    smash(2, 0);
    blocked_peer = THIRD;
    run(4);
    assert(count_of(READY) == 2 && !people[THIRD].ready && !at(props[12].ent)->wire.tag);
    blocked_peer = 0;
    run(4);
    assert(count_of(READY) == 3);
    for (int id = JOINER; id <= FOURTH; ++id) {
        int pages = 0;
        for (int i = 0; i < nmail; ++i) {
            const letter *l = &mail[i];
            if (l->to != id)
                continue;
            if (l->msg == WORLD_PAGE) {
                assert((uint8_t)l->blob[1] == coop.round && l->blob[5] == id + 9);
                assert(l->blob[0] == (pages ? MAP_SAVE : MAP_BITS));
                ++pages;
            } else if (l->msg == READY)
                assert(pages == 2 && l->v[0].num == id + 9 && l->v[1].num == coop.round);
        }
        assert(pages == 2 && people[id].ready == 2);
    }
    letter bits = prop_packet(WORLD_PAGE, MAP_BITS, FOURTH);
    letter saved = prop_packet(WORLD_PAGE, MAP_SAVE, FOURTH);
    press_button();
    letter end = end_letter(3, 0, JOINER);
    say(JOINER, &end);
    nx_coop_left(THIRD);
    run(1);
    assert(!end_flag);
    say(FOURTH, &end);
    run(1);
    assert(end_flag == 3);
    end_flag = nmail = 0;
    world[1].a.hp = 0;
    nx_coop_round();
    world[1].a.hp = 200;
    people[JOINER].proof = people[FOURTH].proof = 2;
    people[FOURTH].load = 14;
    prop_room(0);
    place_prop(12, PROP_EXIT, 10, 0);
    run(4);
    assert(!end_flag && coop.round == 242 && count_of(READY) == 2);
    assert(count_of(WORLD_PAGE) == 2 && at(props[12].ent)->wire.tag == 10);
    letter clean = prop_packet(WORLD_PAGE, MAP_BITS, FOURTH);
    assert(clean.blob[5] == 14 && clean.v[0].len == bits.v[0].len);
    prop_game(FOURTH, FOURTH, -1);
    place_prop(12, PROP_EXIT, 10, 0);
    coop.ready_at = 0;
    prop_send(HOST, bits);
    prop_send(HOST, saved);
    prop_ready(241);
    prop_step(16);
    assert(!at(props[0].ent) && !at(props[12].ent)->wire.tag && !tags);
    nx_coop_round();
    prop_room(0);
    place_prop(12, PROP_EXIT, 10, 0);
    prop_send(HOST, bits);
    prop_send(HOST, saved);
    prop_ready(241);
    prop_step(16);
    assert(!coop.ready_at);
    people[HOST].proof = 2;
    prop_send(HOST, clean);
    nx_net_value ready[3] = {{.num = 14}, {.num = 242}};
    nx_coop_message(HOST, READY, ready, 3);
    prop_step(16);
    assert(coop.ready_at && coop_prop_shared() && at(props[0].ent)->a.hp == 50);
    assert(!props[2].state.flags && at(props[12].ent)->wire.tag == 10 && !tags);
}
