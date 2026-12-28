enum { TOP = 114, LIFT_X = 60 };

static void moves(void)
{
    static int wait;
    int here = ridden != 0;
    if (!lift.still) {
        lift.frame += lift.up ? 1 : -1;
        if (lift.up ? lift.frame >= TOP : lift.frame <= 0)
            lift = (nx_lift){lift.up ? TOP : 0, lift.up ? 60 : 0, 1, lift.up};
    } else if (lift.up && !here && --lift.wait <= 0)
        lift = (nx_lift){TOP, 0, 0, 0};
    wait = here && lift.still && !lift.up ? wait + 1 : 0;
    if (wait == 12)
        lift = (nx_lift){0, 60, 0, 1};
}

static letter stands(const letter *hello, int rides)
{
    static const float start[3] = {LIFT_X, 0, 0};
    coop_told t = told_by(hello, JOINER);
    t.flags = PRESENT | ALIVE | (rides ? RIDING : 0);
    t.lift = coop_mark("xVator", start) & 0xffff;
    t.on[1] = 136;
    return telling(hello, t);
}

static void carries(const letter *stood, int ticks)
{
    for (int i = 0; i < ticks; ++i) {
        if (i % 2 == 0)
            deliver(stood, 1);
        moves();
        run(1);
    }
}

static void lift_of_host(const letter *hello, int ready, int ride)
{
    letter on = stands(hello, 1), off = stands(hello, 0), stop = {.msg = ride, .n = 4};
    begin(HOST);
    now += 100000;
    ridden = 0;
    lift = (nx_lift){0, 0, 1, 0};
    put("xVator", LIFT_X, 10);
    carries(&off, 60);
    assert(lift.still && !lift.up);
    stop.v[2].num = last(ready)->v[1].num;
    nmail = 0;
    carries(&on, 20);
    assert(!lift.still && lift.up && last(ride) && last(ride)->v[3].num == UP);
    carries(&on, 400);
    assert(lift.still && lift.up && lift.frame == TOP);
    carries(&off, 100);
    assert(!lift.still && !lift.up && lift.frame > 40);
    stop.v[0].vec[0] = LIFT_X;
    stop.v[1].num = 70;
    stop.v[3].num = STUCK;
    for (int i = 0; i < 60; ++i) {
        if (i % 6 == 0)
            nx_coop_message(JOINER, stop.msg, stop.v, stop.n);
        carries(&off, 1);
    }
    assert(fabsf(lift.frame - 70) <= 2 && (int)last(ride)->v[3].num == STUCK);
    stop.v[1].num = 90000;
    for (int i = 0; i < 60; ++i) {
        if (i % 6 == 0)
            nx_coop_message(JOINER, stop.msg, stop.v, stop.n);
        carries(&off, 1);
    }
    assert(lift.frame <= TOP + 1);
    carries(&off, 200);
    assert(lift.still && !lift.up && lift.frame == 0 && !drew("Step aside"));

    uint32_t shaft = WORLD - 1;
    while (!world[shaft].live || strcmp(world[shaft].a.kind, "xVator"))
        --shaft;
    world[shaft].a.pos[1] = 300;
    lift = (nx_lift){50, 0, 0, 0};
    run(20);
    assert(!drew("Step aside"));
    run(30);
    assert(drew("Step aside, then the lift comes down."));
    nx.ctx->in_level = 0;
    assert(!drew("Step aside"));
    nx.ctx->in_level = 1;
    world[shaft].a.pos[1] = 0;
    lift = (nx_lift){0, 0, 1, 0};
    run(4);
    assert(!drew("Step aside"));
}

static void lift_of_guest(const letter *go, int ride, int rides)
{
    letter tells = {.msg = ride, .n = 4};
    float host = 0, before = 0, least = 9, most = 0;
    begin(JOINER);
    now += 100000;
    ridden = 0;
    lift = (nx_lift){0, 0, 1, 0};
    uint32_t vator = put("xVator", LIFT_X, 10);
    nmail = 0;
    run(120);
    letter begun = *go;
    begun.v[0].num = told_by(last(PEOPLE), JOINER).load;
    nx_coop_message(HOST, begun.msg, begun.v, begun.n);
    tells.v[0].vec[0] = LIFT_X;
    tells.v[2].num = begun.v[1].num;
    ridden = rides ? vator : 0;
    for (int i = 0; i < 400; ++i) {
        int late = i - 14 - rand() % 3;
        host = late < 0 ? 0 : late < TOP ? (float)late : TOP;
        tells.v[1].num = host;
        tells.v[3].num = late <= 0 ? STILL : late < TOP ? UP : UP | STILL;
        if (i % 6 == 0 && rand() % 20)
            nx_coop_message(HOST, tells.msg, tells.v, tells.n);
        before = lift.frame;
        moves();
        run(1);
        float step = lift.frame - before;
        if (before > 1 && lift.frame < TOP - 1) {
            least = fminf(least, step);
            most = fmaxf(most, step);
        }
    }
    assert(lift.still && lift.up && lift.frame == TOP);
    assert(least > 0.2f && most < 2);
    if (rides)
        assert(least > 0.7f && most < 1.3f);
    ridden = 0;
}

static letter lift_begins(const letter *hello, int ready)
{
    begin(HOST);
    nmail = 0;
    deliver(hello, 1);
    run(30);
    return *last(ready);
}

static void pressed_before(const letter *hello)
{
    begin(HOST);
    uint32_t lever = put("xSwitch", 40, 10);
    put("xSwitch", 140, 10);
    placements.at[300] = (coop_row){.seen = 1, .roots = 1, .removed = 1, .name = "xTrig"};
    lift = (nx_lift){0, 0, 1, 1};
    nmail = 0;
    greet(hello);
    keep_saying(hello, 12);
    int told = 0;
    for (int i = 0; i < nmail; ++i)
        if (mail[i].msg == USE && mail[i].to == JOINER) {
            const uint8_t *b = (const uint8_t *)mail[i].blob;
            unsigned row = b[8] | b[9] << 8;
            assert(b[11] == 1 && b[10] == (row == 300 ? 130 : 129) && row >= lever);
            ++told;
        }
    assert(told == 3);
}

static void pressed_by_two(const letter *hello, int ready, int use)
{
    letter theirs = {.msg = use, .n = 4};
    begin(HOST);
    now += 100000;
    uint32_t lever = put("xSwitch", 40, 10);
    greet(hello);
    theirs.v[0].vec[0] = 40;
    theirs.v[1].str = "xSwitch";
    theirs.v[1].len = 7;
    theirs.v[2].num = last(ready)->v[1].num;
    nx_engine_use(world[lever].a.ent, 1);
    pressed = 0;
    nmail = 0;
    fixture_message(JOINER, theirs.msg, theirs.v, theirs.n);
    greet(hello);
    assert(!pressed && last(use) && last(use)->blob[11] == 0);
    theirs.v[3].num = 1;
    fixture_message(JOINER, theirs.msg, theirs.v, theirs.n);
    greet(hello);
    assert(pressed == lever && last(use) && last(use)->to == THIRD && last(use)->blob[11] == 1);
    pressed = 0;
}

static void on_a_lift(const letter *hello)
{
    letter on = stands(hello, 1);
    uint8_t bytes[COOP_PERSON_BYTES + COOP_RIDING_BYTES];
    coop_told t = told_by(&on, JOINER), back;
    assert(coop_tell_person(bytes, &t) == sizeof bytes && coop_told_person(bytes, sizeof bytes, &back) == sizeof bytes);
    assert(back.lift == t.lift && back.on[1] == 136 && back.flags & RIDING);
    for (size_t n = 0; n < sizeof bytes; ++n)
        assert(!coop_told_person(bytes, n, &back));
    begin(HOST);
    now += 100000;
    ridden = 0;
    lift = (nx_lift){0, 0, 1, 0};
    uint32_t vator = put("xVator", LIFT_X, 10);
    carries(&on, 40);
    world[vator].a.pos[1] = 300;
    carries(&on, 2);
    assert(fabsf(worn[JOINER].feet[1] + 128 - 436) < 9);
}
