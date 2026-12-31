static unsigned pictures, blast_pictures, returns, bangs;
static float last_charge;

static void drawn_charge(const float *pos, unsigned flash)
{
    ++pictures;
    blast_pictures += flash != 0;
    last_charge = pos[0];
}

static void logged_charge(const char *what, unsigned owner, unsigned load, unsigned number, int op)
{
    if (!strcmp(what, "charge")) {
        assert(owner && load && number);
        returns += op == CHARGE_RETURN;
        bangs += op == CHARGE_BLAST;
    }
}

static uint32_t arm_charge(uint32_t ptr, nx_game_ent *e, float *velocity)
{
    if (!e)
        return ptr;
    if (e->index >= WORLD || !world[e->index].live)
        return 0;
    memset(velocity, 0, 12);
    *e = world[e->index].a.ent;
    return 500 + e->index;
}

static void see_charges(int who, unsigned count_now, unsigned burst)
{
    pictures = blast_pictures = 0;
    coop_charge_draw(who, drawn_charge);
    assert(pictures == count_now && blast_pictures == burst);
}

static letter gear(int to, int op)
{
    for (int i = nmail; i-- > 0;)
        if (mail[i].msg == GEAR && mail[i].to == to && mail[i].blob[COOP_HEADER] == op)
            return mail[i];
    abort();
}

static void receive_charge(int from, const letter *l)
{
    coop_hear_map(from, GEAR, (const uint8_t *)l->blob, l->v[0].len);
}

static uint32_t throw_stick(float x)
{
    uint32_t i = put("xRemote", x, 20);
    coop_charge_start(i + 500, world[i].a.pos, (float[3]){0, 0, 28});
    coop_charge_bound(i + 500, world[i].a.ent);
    return i;
}

static void check_charges(const letter *hello)
{
    present = FOURTH;
    nmail = 0;
    begin(JOINER);
    run(2);
    people[HOST].heard = now;
    people[HOST].flags = PRESENT | ALIVE;
    people[HOST].proof = 2;
    coop.ready_at = 1;
    placements.arm = arm_charge;
    coop_row_log = logged_charge;
    uint32_t a = throw_stick(16);
    left = 0;
    coop_charges_frame();
    assert(!last(GEAR));
    left = 100;
    coop_charges_frame();
    letter first = gear(HOST, CHARGE_NEW);
    assert(first.v[0].len == COOP_HEADER + 34);
    uint32_t b = throw_stick(17);
    coop_charges_frame();
    letter next_stick = gear(HOST, CHARGE_NEW);
    assert(memcmp(first.blob + COOP_HEADER + 6, next_stick.blob + COOP_HEADER + 6, 4));
    for (int i = 0; i < 15; ++i)
        coop_charges_frame();
    assert(gear(HOST, CHARGE_SETTLE).v[0].len == COOP_HEADER + 22);
    assert(!coop_charge_result(a + 500, CHARGE_RETURN, world[a].a.pos));
    world[a].live = 0;
    coop_charges_frame();
    letter back = gear(HOST, CHARGE_RETURN);
    assert(throw_stick(18) == a);
    world[a].live = 0;
    coop_charges_frame();
    coop_charges_frame();
    assert(gear(HOST, CHARGE_CLEAR).v[0].len == COOP_HEADER + 22);
    world[b].a.pos[0] = 81;
    assert(coop_charge_result(b + 500, CHARGE_BLAST, world[b].a.pos));
    assert(!coop_charge_result(b + 500, CHARGE_BLAST, world[b].a.pos));
    world[b].live = 0;
    left = 0;
    coop_charges_frame();
    assert(!last(GEAR) || last(GEAR)->blob[COOP_HEADER] != CHARGE_BLAST);
    left = 100;
    coop_charges_frame();
    letter blast = gear(HOST, CHARGE_BLAST);
    assert(bangs == 1 && returns == 1);
    nmail = 0;
    present = NX_NET_PEERS_MAX;
    begin(HOST);
    now += 100000;
    for (int id = JOINER; id <= present; ++id)
        say(id, hello);
    run(20);
    nmail = 0;
    letter bad = first;
    bad.blob[5] ^= 32;
    receive_charge(JOINER, &bad);
    receive_charge(THIRD, &first);
    receive_charge(JOINER, &blast);
    see_charges(JOINER, 0, 0);
    bad = first;
    memcpy(bad.blob + COOP_HEADER + 10, &(float){1500}, 4);
    receive_charge(JOINER, &bad);
    see_charges(JOINER, 0, 0);
    blocked_peer = NX_NET_PEERS_MAX;
    letter queued = telling(hello, (coop_told){.id = JOINER, .flags = PRESENT | QUEUED, .hp = 200});
    say(JOINER, &queued);
    nx_coop_message(JOINER, GEAR, &(nx_net_value){.str = first.blob, .len = first.v[0].len}, 1);
    run(2);
    see_charges(JOINER, 0, 0);
    say(JOINER, hello);
    run(1);
    see_charges(JOINER, 1, 0);
    receive_charge(JOINER, &first);
    receive_charge(JOINER, &next_stick);
    coop_charges_frame();
    see_charges(JOINER, 2, 0);
    receive_charge(JOINER, &back);
    see_charges(JOINER, 1, 0);
    assert(last_charge == 17);
    receive_charge(JOINER, &blast);
    receive_charge(JOINER, &blast);
    see_charges(JOINER, 1, 1);
    assert(last_charge == 81 && bangs == 2 && returns == 2);
    for (int i = 0; i < 20; ++i)
        coop_charges_frame();
    see_charges(JOINER, 0, 0);
    assert(gear(THIRD, CHARGE_BLAST).v[0].len == COOP_HEADER + 22);
    nmail = blocked_peer = 0;
    coop_charges_frame();
    coop_charges_frame();
    assert(count_of(GEAR) == 4 && gear(NX_NET_PEERS_MAX, CHARGE_BLAST).to == NX_NET_PEERS_MAX);
    nmail = 0;
    receive_charge(JOINER, &first);
    receive_charge(JOINER, &blast);
    coop_charges_frame();
    assert(!last(GEAR) && bangs == 2);
    placements.arm = arm_charge;
    for (int i = 0; i < COOP_CHARGES + 8; ++i)
        throw_stick((float)(100 + i));
    see_charges(HOST, COOP_CHARGES, 0);
    letter later = first;
    ++later.blob[COOP_HEADER + 6];
    ++later.blob[COOP_HEADER + 6];
    receive_charge(JOINER, &later);
    see_charges(JOINER, 1, 0);
    nmail = 0;
    coop_charges_reset();
    present = FOURTH;
    begin(HOST);
    for (int id = JOINER; id <= FOURTH; ++id)
        say(id, hello);
    run(20);
    nmail = 0;
    placements.arm = arm_charge;
    placements.charges[0] = put("xRemote", 40, 20);
    coop_charges_reset();
    coop_charges_frame();
    assert(gear(JOINER, CHARGE_ACTIVE).v[0].len == COOP_HEADER + 34);
    assert(count("xRemote") == 1);
    coop_row_log = NULL;
    present = THIRD;
}

static void owner_sample(int owner, unsigned load, unsigned flags, unsigned age)
{
    uint8_t data[48] = {0, 0, 1};
    uint16_t stamp = coop_stamp((double)(now += 16));
    memcpy(data, &stamp, 2);
    size_t len = coop_tell_person(data + 3, &(coop_told){.id = owner, .load = load, .flags = flags, .age = age});
    hears(PEOPLE, data, len + 4);
}

static void delayed_owner(int first)
{
    present = FOURTH;
    nmail = 0;
    begin(HOST);
    run(1);
    people[THIRD] = (person){.ready = 2, .heard = now, .flags = PRESENT | ALIVE, .load = 1};
    placements.arm = arm_charge;
    uint32_t i = throw_stick(30);
    coop_charges_frame();
    letter start = gear(THIRD, CHARGE_NEW);
    assert(coop_charge_result(i + 500, CHARGE_BLAST, world[i].a.pos));
    coop_charges_frame();
    letter end = gear(THIRD, CHARGE_BLAST);
    start.blob[COOP_HEADER + 1] = end.blob[COOP_HEADER + 1] = JOINER;
    begin(THIRD);
    if (first)
        owner_sample(JOINER, first, PRESENT | ALIVE, 0);
    if (first == 2) {
        sounded = 0;
        receive_charge(HOST, &start);
        see_charges(JOINER, 0, 0);
        assert(!sounded);
        receive_charge(HOST, &end);
        see_charges(JOINER, 1, 1);
        return;
    }
    receive_charge(HOST, &start);
    see_charges(JOINER, 1, 0);
    owner_sample(JOINER, 1, PRESENT | ALIVE, 0);
    owner_sample(JOINER, 1, PRESENT, 160);
    see_charges(JOINER, 1, 0);
    assert(people[JOINER].flags & ALIVE);
    owner_sample(JOINER, 2, PRESENT | ALIVE, 0);
    see_charges(JOINER, 0, 0);
    receive_charge(HOST, &end);
    receive_charge(HOST, &end);
    see_charges(JOINER, 1, 1);
    sounded = 0;
    coop_charges_frame();
    assert(sounded == 1);
}

static void down_host(void)
{
    begin(JOINER);
    run(1);
    owner_sample(HOST, 1, PRESENT | ALIVE, 0);
    placements.arm = arm_charge;
    coop.ready_at = 1;
    nmail = 0;
    uint32_t i = throw_stick(40);
    coop_charges_frame();
    owner_sample(HOST, 1, PRESENT, 0);
    assert(coop_charge_result(i + 500, CHARGE_BLAST, world[i].a.pos));
    coop_charges_frame();
    assert(gear(HOST, CHARGE_BLAST).to == HOST);
}

static uint32_t arm_moving(uint32_t ptr, nx_game_ent *e, float *velocity)
{
    uint32_t armed = arm_charge(ptr, e, velocity);
    if (armed && velocity)
        velocity[2] = 28;
    return armed;
}

static void guest_stick(const letter *hello, int op)
{
    present = FOURTH;
    begin(JOINER);
    owner_sample(HOST, 1, PRESENT | ALIVE, 0);
    coop.ready_at = 1;
    placements.arm = op == CHARGE_RETURN ? arm_charge : arm_moving;
    uint32_t i = placements.charges[0] = put("xRemote", 2048, 20);
    nmail = 0;
    coop_charges_reset();
    coop_charges_frame();
    letter start = gear(HOST, CHARGE_ACTIVE);
    coop_charge_result(i + 500, op, world[i].a.pos);
    coop_charges_frame();
    letter end = gear(HOST, op);
    begin(HOST);
    greet(hello);
    nmail = sounded = 0;
    people[JOINER].proof = 3;
    receive_charge(JOINER, &start);
    people[JOINER].proof = 2;
    receive_charge(THIRD, &start);
    letter distant = start;
    distant.blob[COOP_HEADER] = CHARGE_NEW;
    receive_charge(JOINER, &distant);
    see_charges(JOINER, 0, 0);
    receive_charge(JOINER, &start);
    receive_charge(JOINER, &start);
    see_charges(JOINER, 1, 0);
    coop_charges_frame();
    assert(!sounded && last_charge == 2048);
    letter passed_start = gear(THIRD, CHARGE_ACTIVE);
    receive_charge(JOINER, &end);
    receive_charge(JOINER, &end);
    coop_charges_frame();
    letter passed_end = gear(THIRD, op);
    begin(THIRD);
    sounded = 0;
    receive_charge(HOST, &passed_start);
    see_charges(JOINER, 1, 0);
    assert(!sounded);
    receive_charge(HOST, &passed_end);
    receive_charge(HOST, &passed_end);
    coop_charges_frame();
    unsigned boom = op == CHARGE_BLAST;
    see_charges(JOINER, boom, boom);
    assert(sounded == (int)boom);
    present = THIRD;
}
