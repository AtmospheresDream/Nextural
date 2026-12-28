enum { MOVES = 1, WEAPONS, HEART, BARE, CHARGES, FIRST_GUN, SHOW_GUN = 160 };

static void show_moves(int t)
{
    press(DUCK, (t >= 60 && t < 150) || (t >= 210 && t < 390) || (t >= 540 && t < 600));
    press(FORWARD, t >= 240 && t < 300);
    press(BACK, t >= 300 && t < 360);
    if (t == 450 || t == 530)
        tap(JUMP);
    float *left = t == 660 ? player_field("ent.hp", 4) : NULL;
    if (left)
        *left = run.keep = plan.keep = 0;
}

static void show_guns(int t)
{
    static const char *const gifts[] = {"gun_tool", "gun_pistol", "gun_shotgun", "gun_subgun", "gun_remote", "gun_launcher",
                                        "gun_flame", "gun_bloop", "ammo_remote", "ammo_grenade", "ammo_flame", "ammo_bloop",
                                        "ammo_shell", "ammo_mach", "ammo_pistol", "ammo_tripmine", "ammo_shell", "ammo_mach"};
    int gun = plan.only ? plan.only : (t - 60) / SHOW_GUN % 9 + 1, now = (t - 60) % SHOW_GUN;
    static int given;
    press(DUCK, plan.duck);
    for (given = t < 3 ? 0 : given; given < (int)NX_COUNT(gifts) && 3 * given < t; ++given)
        nx.api.player_give(nx.api.ctx, gifts[given], &(nx_game_ent){0});
    if (t < 60)
        return;
    if (now < 40 && now % 20 % 4 == 2 && now % 20 < 8)
        strike('0' + gun, now % 20 == 2);
    press(FIRE, now >= 50 && now < 100);
    if (now == 120 || now == 145)
        tell(now == 120 ? WM_RBUTTONDOWN : WM_RBUTTONUP, now == 120 ? MK_RBUTTON : 0, 0);
}

static void show_bare(int t)
{
    int *gun = (int *)(uintptr_t)(nx_addr_of("player.ammo") - 16);
    if (t < 420)
        *gun = 0;
    press(KICK, (t >= 90 && t < 100) || (t >= 330 && t < 340));
    press(FORWARD, t >= 150 && t < 190);
    press(BACK, t >= 190 && t < 230);
    if (t == 240)
        tap(JUMP);
    press(DUCK, t >= 300 && t < 390);
    if (t == 420)
        nx.api.player_give(nx.api.ctx, "gun_pistol", &(nx_game_ent){0});
}

static void show_charges(int t)
{
    static int given, laying;
    int lay = !plan.loaded && t >= 120 && t < 440 && t % 40 < 8;
    for (given = t < 3 ? 0 : given; given < 5 && 3 * given < t; ++given)
        nx.api.player_give(nx.api.ctx, given ? "ammo_remote" : "gun_remote", &(nx_game_ent){0});
    if (t >= 60 && t < 80)
        strike('5', t < 70);
    if (lay != laying)
        tell(lay ? WM_RBUTTONDOWN : WM_RBUTTONUP, lay ? MK_RBUTTON : 0, 0);
    laying = lay;
    press(FIRE, plan.blow && !plan.load && t >= plan.blow * 60 && t < plan.blow * 60 + 90 && t % 60 < 6);
}

static void show_first_gun(int t)
{
    press(FORWARD, t >= 100 && t < 120);
    press(KICK, t >= 180 && t < 190);
    if (t != 300)
        return;
    size_t n = nx.api.find(nx.api.ctx, "*", all, NX_COUNT(all));
    for (size_t i = 0; i < n; ++i) {
        const char *kind = nx.api.ent_kind(nx.api.ctx, all[i].index);
        float at[3];
        if (kind && !strncmp(kind, "gun_", 4) && nx.api.ent_pos(nx.api.ctx, all[i].index, at)) {
            nx_log("coop robot: takes %s", kind);
            stand_at((vec){at[0], at[1] + 40, at[2]});
            return;
        }
    }
    nx_log("coop robot: no weapon among %u things", (unsigned)n);
}

static void show(int t)
{
    look(plan.yaw, 0);
    if (plan.show == MOVES)
        show_moves(t);
    else if (plan.show == WEAPONS)
        show_guns(t);
    else if (plan.show == BARE)
        show_bare(t);
    else if (plan.show == CHARGES)
        show_charges(t);
    else if (plan.show == FIRST_GUN)
        show_first_gun(t);
    else if (plan.show == HEART && t >= 60 && plan.keep > 0) {
        plan.keep = 0;
        nx.api.player_give(nx.api.ctx, "item_heart", &(nx_game_ent){0});
    }
}

static void watch_show(int t)
{
    static int placed, since;
    float friend_at[3], friend_yaw;
    press(FORWARD, t >= 100 && t < 120);
    if (!coop_friend(friend_at, &friend_yaw))
        return;
    vec host = {friend_at[0], friend_at[1] - 120, friend_at[2]};
    if (t < 40 || (placed == 4 && flat(sub(host, run.at)) > 2 * plan.watch + 100)) {
        placed = 0;
        since = t < 40 ? 40 : t;
    }
    if (t >= since + 30 * placed && placed < 4) {
        ++placed;
        for (int i = 0; i < 16; ++i) {
            plan.yaw = friend_yaw + plan.angle * PI / 180 + (float)(i % 2 ? i + 1 : -i) * PI / 16;
            if (free_line(host, along(host, plan.yaw, plan.watch + 40)))
                break;
        }
        stand_at(along(host, plan.yaw, plan.watch));
    }
    look(plan.yaw + PI, -0.05f);
}

static void tour(int t)
{
    static uint64_t start;
    static int at, secondary, previous = -1, primed;
    uint64_t now = coop_clock_us() / 1000, length = (uint64_t)(plan.pause ? plan.pause : 5000), wait = (uint64_t)(plan.press ? plan.press : 1500);
    int was = t < previous ? -1 : previous;
    previous = t;
    if (plan.share && was < 120) {
        for (int step = 20; step <= 60; step += 10)
            if (was < step && step <= t)
                give(step);
        int early = plan.late && plan.role == HOSTS && !primed;
        if (was < 60 && t >= 60)
            stand_at(early ? (vec){-1900, 8, -300} : plan.stop[0].at);
        if (was < 72 && t >= 72)
            tap(GUNS + 1);
        if (early && t >= 60) {
            look(0, 0);
            if (was < 95 && t >= 95) {
                stand_at((vec){-1900, 8, -300});
                press(FIRE, 1);
            }
            if (t >= 115) {
                press(FIRE, 0);
                primed = 1;
            }
        } else
            look(plan.stop[0].yaw, plan.stop[0].pitch);
    }
    if (t < 120) {
        if (secondary) {
            tell(WM_RBUTTONUP, 0, 0);
            secondary = 0;
        }
        start = 0;
        at = -1;
        if (!plan.share) {
            give(t);
            look(plan.stop[0].yaw, plan.stop[0].pitch);
            if (t == 60)
                stand_at(plan.stop[0].at);
        }
        return;
    }
    if (!start)
        start = (now / 10000 + 1) * 10000;
    if (now < start)
        return;
    int next = (int)((now - start) / length), since = (int)((now - start) % length);
    int other = next < plan.stops && plan.stop[next].what == SECONDARY &&
                (uint64_t)since >= wait && (uint64_t)since < wait + 300;
    if (other != secondary) {
        secondary = other;
        tell(other ? WM_RBUTTONDOWN : WM_RBUTTONUP, other ? MK_RBUTTON : 0, 0);
    }
    if (next >= plan.stops)
        return;
    const stop *to = &plan.stop[next];
    if (next != at) {
        at = next;
        robot.still = 0;
        nx_log("coop robot: stop %d at step %d", at, run.last);
        if (to->what != STAYS)
            stand_at(to->at);
        if (plan.share) {
            nx.api.player_give(nx.api.ctx, "ammo_shell", &(nx_game_ent){0});
            tap(GUNS + 1);
        }
    }
    look(to->yaw, to->pitch);
    int shoot = to->what == FIRES && !(plan.share == 2 && next == 0);
    if ((uint64_t)since >= wait && !robot.still) {
        robot.still = 1;
        if (plan.share && shoot) {
            stand_at(to->at);
            char line[32];
            int len = snprintf(line, sizeof line, "P %d\n", next);
            nx_file_write("mods/coop_share.txt", line, (size_t)len, 1);
        }
        if (to->what == PRESSES || to->what == STAYS || to->what == DIES)
            tap(USE);
    }
    if (to->what == DIES && (uint64_t)since >= wait + 100 && robot.still == 1) {
        float *left = player_field("ent.hp", 4);
        robot.still = 2;
        run.keep = plan.keep = 0;
        if (left)
            *left = 0;
    }
    press(FORWARD, to->what == WALKS && (uint64_t)since >= wait && (uint64_t)since < wait + 700);
    uint64_t duration = plan.share && next == 3 ? 120 : 300;
    press(FIRE, shoot && (uint64_t)since >= wait && (uint64_t)since < wait + duration);
}
