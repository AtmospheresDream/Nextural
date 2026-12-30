#define NX_LUAU_NET_NAMESPACED
#define nx_steps_open steps_open
#define nx_steps_awake steps_awake
#define nx_steps_frame steps_frame
#define person steps_person
#define NOBODY STEPS_NOBODY
#define STAYS STEPS_STAYS
#include "../../src/loader/mod_steps.c"
#undef STAYS
#undef NOBODY
#undef person
#undef nx_steps_open
#undef nx_steps_awake
#undef nx_steps_frame
#include "nx_film.h"
#include "nx_menu.h"
#include "robot.h"

#define PLAN "mods/coop_test.txt"
#define CODE "mods/coop_code.txt"
#define JOIN "mods/coop_join.txt"
#define ORDERS "mods/coop_orders.txt"
#define SHOTS "mods/coop_shots.txt"

enum { NOBODY, HOSTS, JOINS };
enum { ROUND = 600, ROAM = 180, FIGHT = 480 };
enum { STOPS = 16, LOOKS = 0, PRESSES, WALKS, STAYS, FIRES, DIES, SECONDARY };

typedef struct {
    vec at;
    float yaw, pitch;
    int what;
} stop;

static struct {
    int role, port, shots, die, kill, late, waiting, has_place, stage, duel, show, only, duck, blow, leave, save, load, loaded, flood;
    float keep, yaw, angle, watch, pace;
    vec place;
    int stops, pause, press, players, seat, share, rows, puzzle, film;
    stop stop[STOPS];
} plan;

static struct {
    int began, down, still, lonely, alone;
    float yaw, pitch, base;
    uint64_t second;
} robot;

static void save_slot(int slot)
{
    typedef struct {
        uint32_t words[7];
    } string;
    string at;
    char path[] = "save/slot0.sav";
    uint32_t save = nx_addr_of("save.written");
    path[9] = (char)('0' + slot);
    if (save && !nx_gstr_make(&at, path, sizeof path - 1))
        ((void (*)(string))(uintptr_t)save)(at);
}

static void load_slot(int slot)
{
    int *pending = (int *)(uintptr_t)nx_addr_of("save.pending_slot");
    if (pending)
        *pending = slot;
}

#include "ends.inc"
#include "arena.inc"

void nx_steps_open(int route);
void nx_steps_awake(int playing);
int nx_steps_frame(void);
int coop_test_start(const char *map, int skill);

void nx_steps_open(int route)
{
    unsigned char *data;
    size_t len;
    static char text[16384];
    memset(text, 0, sizeof text);
    steps_open(route);
    arena_open();
    memset(&plan, 0, sizeof plan);
    plan.players = 2;
    memset(&robot, 0, sizeof robot);
    if (!nx_file_read(PLAN, sizeof text - 1, &data, &len))
        return;
    memcpy(text, data, len);
    free(data);
    nx_file_io.remove_file(NULL, PLAN);
    for (char *line = strtok(text, "\r\n"); line; line = strtok(NULL, "\r\n")) {
        char *value = strstr(line, " = ");
        if (!value)
            continue;
        *value = 0;
        value += 3;
        int whole = (int)strtoul(value, NULL, 10);
        if (!strcmp(line, "role"))
            plan.role = !strcmp(value, "host") ? HOSTS : JOINS;
        else if (!strcmp(line, "players") && whole >= 2 && whole <= NX_NET_PEERS_MAX)
            plan.players = whole;
        else if (!strcmp(line, "seat") && whole >= 0 && whole < NX_NET_PEERS_MAX)
            plan.seat = whole;
        else if (!strcmp(line, "place")) {
            plan.place.x = (float)strtod(value, &value);
            plan.place.y = (float)strtod(value, &value);
            plan.place.z = (float)strtod(value, &value);
            plan.has_place = 1;
            plan.yaw = (float)strtod(value, &value);
        } else if (!strcmp(line, "stop") && plan.stops < STOPS) {
            stop *to = &plan.stop[plan.stops++];
            float *const parts[] = {&to->at.x, &to->at.y, &to->at.z, &to->yaw, &to->pitch};
            for (size_t i = 0; i < NX_COUNT(parts); ++i)
                *parts[i] = (float)strtod(value, &value);
            to->what = (int)strtoul(value, NULL, 10);
        } else if (!strcmp(line, "rows")) {
            plan.rows = whole;
        } else if (!strcmp(line, "puzzle")) {
            plan.puzzle = whole;
        } else if (!strcmp(line, "share")) {
            plan.share = whole;
        } else if (!strcmp(line, "pause"))
            plan.pause = whole;
        else if (!strcmp(line, "press"))
            plan.press = whole;
        else if (!strcmp(line, "stage"))
            plan.stage = whole;
        else if (!strcmp(line, "duel"))
            plan.duel = whole;
        else if (!strcmp(line, "show"))
            plan.show = whole;
        else if (!strcmp(line, "only"))
            plan.only = whole;
        else if (!strcmp(line, "duck"))
            plan.duck = whole;
        else if (!strcmp(line, "blow"))
            plan.blow = whole;
        else if (!strcmp(line, "leave"))
            plan.leave = whole;
        else if (!strcmp(line, "save"))
            plan.save = whole;
        else if (!strcmp(line, "load"))
            plan.load = whole;
        else if (!strcmp(line, "flood"))
            plan.flood = whole;
        else if (!strcmp(line, "pace"))
            plan.pace = (float)strtod(value, NULL);
        else if (!strcmp(line, "watch"))
            plan.watch = (float)whole;
        else if (!strcmp(line, "angle"))
            plan.angle = (float)whole;
        else if (!strcmp(line, "keep"))
            plan.keep = (float)whole;
        else if (!strcmp(line, "leg"))
            add_leg(value);
        else if (!strcmp(line, "map"))
            snprintf(act_map, sizeof act_map, "%s", value);
        else if (!strcmp(line, "act"))
            add_act(value);
        else if (!strcmp(line, "port"))
            plan.port = whole;
        else if (!strcmp(line, "shots"))
            plan.shots = whole;
        else if (!strcmp(line, "die"))
            plan.die = whole;
        else if (!strcmp(line, "kill"))
            plan.kill = whole;
        else if (!strcmp(line, "late"))
            plan.late = whole;
        else
            arena_option(line, value, whole);
    }
    if (horde.enabled)
        leg_count = act_count = 0;
    if (plan.role == JOINS && (!plan.seat || plan.seat >= plan.players))
        plan.seat = 1;
    nx_log("coop robot: role %d port %d seat %d of %d", plan.role, plan.port, plan.seat + 1, plan.players);
}

void coop_test_film(void)
{
    plan.film = 1;
    nx_film_open();
}

int coop_test_start(const char *map, int skill)
{
    char ticket[66];
    if (plan.role == JOINS)
        return plan.waiting = 1;
    if (plan.role == HOSTS) {
        const char *trouble = nx_session_host("127.0.0.1", "127.0.0.1", (unsigned)plan.port);
        if (trouble || !nx_session_code(ticket)) {
            nx_log("coop robot: cannot host: %s", trouble ? trouble : "no code");
            return 0;
        }
        nx_file_write(CODE, ticket, strlen(ticket), 0);
    }
    return nx_menu_start(map, skill);
}

static int take_file(const char *path, char *out, size_t cap)
{
    unsigned char *data;
    size_t len;
    if (!nx_file_read(path, cap - 1, &data, &len))
        return 0;
    memcpy(out, data, len);
    out[len] = 0;
    free(data);
    return nx_file_io.remove_file(NULL, path);
}

static void take_orders(void)
{
    char text[512], what[16], more[64];
    if (!take_file(ORDERS, text, sizeof text))
        return;
    for (char *line = strtok(text, "\r\n"); line; line = strtok(NULL, "\r\n"))
        if (sscanf(line, "%15s %63[^\r\n]", what, more) == 2)
            do_act(what, more);
}

void nx_steps_awake(int playing)
{
    char ticket[66] = "";
    steps_awake(leg_count || act_count ? 0 : playing);
    if (leg_count || act_count)
        ends_frame();
    if (plan.role)
        take_orders();
    if (!plan.waiting || !take_file(JOIN, ticket, sizeof ticket))
        return;
    ticket[strcspn(ticket, "\r\n")] = 0;
    nx_log("coop robot: join %s", nx_session_join(ticket, 0) ? "sent" : "refused");
}

static int free_line(vec a, vec b)
{
    uint32_t line[6];
    uint64_t seen = 0;
    float all_six[6] = {a.x, a.y, a.z, b.x, b.y, b.z};
    memcpy(line, all_six, sizeof line);
    return !nx_game_call("world.sight", line, 6, &seen) && (uint32_t)seen;
}

static vec along(vec from, float yaw, float reach)
{
    return (vec){from.x - sinf(yaw) * reach, from.y, from.z - cosf(yaw) * reach};
}

static int ground(vec at, float *floor)
{
    vec top = at, low = at;
    top.y += 60;
    low.y -= 300;
    if (free_line(top, low))
        return 0;
    for (int i = 0; i < 10; ++i) {
        vec middle = at;
        middle.y = (top.y + low.y) / 2;
        if (free_line(top, middle))
            top = middle;
        else
            low = middle;
    }
    *floor = low.y;
    return 1;
}

static int walkable(float yaw, float reach)
{
    vec eye = run.at;
    float floor;
    eye.y += 90;
    vec to = along(eye, yaw, reach);
    return free_line(eye, to) && ground(to, &floor) && fabsf(floor - run.at.y) < 70;
}

static void stand_at(vec to)
{
    uint32_t place = nx_addr_of("vt.stand");
    uint8_t *me = player(), *table;
    stand_fn stand;
    if (!place || !me)
        return;
    memcpy(&table, me, sizeof table);
    memcpy(&stand, table + place, sizeof stand);
    stand(me, to.x, to.y, to.z);
}

static int place_near(vec foe_at)
{
    float best = 0, floor;
    vec spot = {0}, eye = foe_at;
    eye.y += 40;
    for (int i = 0; i < 16; ++i) {
        float yaw = (float)((plan.seat + 1) * 5 + i) * PI / 8;
        for (float reach = 560; reach > 160 && reach > best; reach -= 80) {
            vec to = along(eye, yaw, reach);
            if (!free_line(eye, along(eye, yaw, reach + 60)) || !ground(to, &floor))
                continue;
            best = reach;
            spot = (vec){to.x, floor + 8, to.z};
            robot.yaw = yaw + PI;
        }
    }
    if (best > 0)
        stand_at(spot);
    return best > 0;
}

static void find_fight(void)
{
    enum { TRIES = 8 };
    struct {
        float gap;
        vec at;
    } nearest[TRIES + 1];
    float friend_at[3], friend_yaw;
    int found = 0;
    vec me = run.at, at;
    double hp;
    if (plan.role == JOINS && coop_friend(friend_at, &friend_yaw))
        me = (vec){friend_at[0], friend_at[1], friend_at[2]};
    size_t n = nx.api.find(nx.api.ctx, "*", all, NX_COUNT(all));
    for (size_t i = 0; i < n; ++i) {
        if (!living(all[i].index, &at, &hp))
            continue;
        vec way = sub(at, me);
        float gap = flat(way) + 2 * fabsf(way.y);
        int k = found;
        for (; k > 0 && nearest[k - 1].gap > gap; --k)
            nearest[k] = nearest[k - 1];
        nearest[k].gap = gap;
        nearest[k].at = at;
        found += found < TRIES;
    }
    for (int i = 0; i < found && !place_near(nearest[i].at); ++i)
        ;
}

static float steered(float yaw, float pitch, float most)
{
    float turn = remainderf(yaw - robot.yaw, 2 * PI), tilt = pitch - robot.pitch;
    float left = fabsf(turn) + fabsf(tilt);
    robot.yaw += turn > most ? most : turn < -most ? -most : turn;
    robot.pitch += tilt > most ? most : tilt < -most ? -most : tilt;
    look(robot.yaw, robot.pitch);
    return left;
}

static void give(int t)
{
    static const char *const gifts[] = {"gun_pistol", "gun_shotgun", "gun_subgun", "ammo_shell", "ammo_mach"};
    if (t >= 20 && t < 20 + (int)NX_COUNT(gifts) * 10 && t % 10 == 0)
        nx.api.player_give(nx.api.ctx, gifts[t / 10 - 2], &(nx_game_ent){0});
    else if (t % 300 == 200)
        nx.api.player_give(nx.api.ctx, t % 600 == 200 ? "ammo_shell" : "ammo_mach", &(nx_game_ent){0});
}

static int picture(int t)
{
    uint64_t now = coop_clock_us(), second = now / 1000000;
    float health, friend_at[3], friend_yaw;
    char line[48];
    vec at, way;
    if (t < 900 || run.shots >= plan.shots || (now + 1200000) / 1000000 % 9 > 1 || second == robot.second)
        return 0;
    for (int i = 0; i < CONTROLS; ++i)
        press(i, 0);
    if (plan.role == JOINS && coop_friend(friend_at, &friend_yaw)) {
        float side = friend_yaw + (plan.seat % 2 ? -PI : PI) / 2;
        float distance = 100 * (float)((plan.seat + 1) / 2);
        vec host = {friend_at[0], friend_at[1] - 60, friend_at[2]}, beside = along(host, side, distance);
        if (!free_line(host, beside))
            beside = along(host, side + PI, distance);
        for (float ahead = 300; plan.duel && ahead > 80; ahead -= 40)
            if (free_line(host, beside = along(along(host, friend_yaw, ahead), side, distance - 50)))
                break;
        if (flat(sub(beside, run.at)) > 60)
            stand_at(beside);
        robot.yaw = friend_yaw + (plan.duel ? PI : 0);
        look(robot.yaw, robot.pitch = 0);
    } else if (!plan.duel && foe(&at, &health)) {
        way = sub(at, run.at);
        steered(atan2f(-way.x, -way.z), 0, 0.09f);
    }
    press(FIRE, plan.duel);
    if (second % 9)
        return 1;
    robot.second = second;
    run.shots = nx_test_run_shot();
    coop_record_mark(run.shots);
    nx_file_write(SHOTS, line, (size_t)snprintf(line, sizeof line, "%d %u\n", run.shots, (unsigned)second), 1);
    return 1;
}

static void strike(int key, int down)
{
    UINT scan = MapVirtualKeyA((UINT)key, 0);
    tell(down ? WM_KEYDOWN : WM_KEYUP, (WPARAM)key, (LPARAM)(1 | scan << 16 | (down ? 0u : 0xC0000000u)));
}

static void write_slot(int t)
{
    if (plan.save <= 0 || t < plan.save * 60)
        return;
    plan.save = 0;
    save_slot(plan.loaded);
}

static void read_slot(int t)
{
    if (!plan.load || t < plan.load * 60)
        return;
    plan.load = 0;
    plan.loaded = 1;
    plan.save = -3;
    load_slot(0);
}

static void stage(int t)
{
    enum { TURN = 200 };
    static const char *const gifts[] = {"gun_tool", "gun_pistol", "gun_shotgun", "gun_subgun", "gun_remote", "gun_launcher",
                                        "gun_flame", "gun_bloop", "ammo_remote", "ammo_grenade", "ammo_flame", "ammo_bloop",
                                        "ammo_shell", "ammo_mach", "ammo_pistol", "ammo_tripmine"};
    int now = t % TURN, gun = t / TURN % 9 + 1;
    if (t < 10)
        robot.yaw = plan.yaw;
    look(robot.yaw, plan.stage == 2 ? 0.1f : 0);
    if (t < (int)NX_COUNT(gifts) * 3 && t % 3 == 0)
        nx.api.player_give(nx.api.ctx, gifts[t / 3], &(nx_game_ent){0});
    if (plan.stage != 2)
        return;
    if (now == 5)
        strike('0' + gun, 1);
    if (now == 8)
        strike('0' + gun, 0);
    press(FIRE, now >= 60 && now < 90);
    if (now == 120 || now == 150)
        tell(now == 120 ? WM_RBUTTONDOWN : WM_RBUTTONUP, now == 120 ? MK_RBUTTON : 0, 0);
}

static void act(int t)
{
    int now = (t + ROUND * plan.seat / plan.players) % ROUND, gun;
    float health = 0;
    vec at = {0}, way;
    int seen = foe(&at, &health);
    vec eye = run.at;
    eye.y += 80;
    seen = seen && free_line(eye, at);
    robot.lonely = seen ? 0 : robot.lonely + 1;
    if (robot.lonely > 90) {
        robot.lonely = 0;
        find_fight();
        return;
    }
    if (now < ROAM) {
        press(FIRE, 0);
        robot.still = flat(run.speed) < 2 ? robot.still + 1 : 0;
        if (!walkable(robot.yaw, 130) || robot.still > 25) {
            robot.base = robot.yaw + 1.7f;
            robot.still = 0;
        }
        steered(robot.base + 0.8f * sinf((float)now * 2 * PI / 150), 0, 0.06f);
        press(FORWARD, walkable(robot.yaw, 130));
        press(BACK, 0);
    } else if (now < FIGHT) {
        if (now == ROAM && (gun = armed()) >= 0)
            tap(GUNS + (number("player.guns", guns[(t / ROUND + 1) % 3 + 1].id) > 0 ? (t / ROUND + 1) % 3 + 1 : gun));
        if (!seen) {
            press(FIRE, 0);
            press(FORWARD, 0);
            return;
        }
        if (health < run.target_health - 0.5f) {
            run.target_health = health;
            run.target_since = run.last;
        }
        if (run.last - run.target_since > 240)
            skipped[run.skips++ % SKIPPED_MAX] = run.target;
        way = sub(at, run.at);
        way.y -= EYE - 80;
        float off = steered(atan2f(-way.x, -way.z), atan2f(way.y, flat(way)), 0.09f);
        press(FIRE, off < 0.12f && t % 60 < 45);
        press(FORWARD, flat(way) > 420 && walkable(robot.yaw, 130));
        press(BACK, flat(way) < 220 && walkable(robot.yaw + PI, 130));
        robot.base = robot.yaw;
    } else {
        press(FIRE, 0);
        press(FORWARD, 0);
        press(BACK, 0);
        if (now == FIGHT + 10)
            tap(JUMP);
        press(DUCK, now > FIGHT + 80 && now < ROUND - 10);
        if (now < FIGHT + 90)
            steered(robot.yaw + 0.07f, 0.5f * sinf((float)(now - FIGHT) * 2 * PI / 90), 0.07f);
        robot.base = robot.yaw;
        run.skips = 0;
    }
}

#include "show.inc"

static void row_charges(int elapsed)
{
    static int supplied, next, down, returned, steps;
    static size_t before;
    static nx_game_ent first;
    if (plan.role != HOSTS)
        return;
    if (elapsed < 3) {
        supplied = next = down = returned = steps = 0;
        first.gen = 0;
    }
    int t = ++steps;
    if (supplied < 5 && t > 5 * supplied) {
        nx.api.player_give(nx.api.ctx, supplied ? "ammo_remote" : "gun_remote", &(nx_game_ent){0});
        ++supplied;
    }
    if (t >= 60 && t < 80)
        strike('5', t < 70);
    if (t < 120)
        return;
    look(3.14159f, 0);
    size_t n = nx.api.find(nx.api.ctx, "xRemote", all, NX_COUNT(all));
    if (n && !first.gen)
        first = all[0];
    if (down && (n > before || t >= next - 40)) {
        tell(WM_RBUTTONUP, 0, 0);
        down = 0;
    }
    if (!returned && n < 2 && t >= next) {
        before = n;
        down = 1;
        next = t + 48;
        tell(WM_RBUTTONDOWN, MK_RBUTTON, 0);
    }
    if (n == 2 && !returned && !coop_together(plan.players))
        next = t + 120;
    if (n == 2 && !returned && t >= next && first.gen) {
        nx_game_ent me;
        if (nx.api.player_get(nx.api.ctx, &me) && nx_engine_use(first, me.index)) {
            returned = 1;
            next = t + 40;
        }
    }
    press(FIRE, returned && n == 1 && t >= next && t < next + 5);
}

static void count_charges(void)
{
    static int known;
    int n = (int)nx.api.find(nx.api.ctx, "xRemote", all, NX_COUNT(all));
    if (n != known)
        nx_log("coop robot: %d sticks of dynamite at step %d", n, run.last);
    known = n;
}

int nx_steps_frame(void)
{
    int before = run.last;
    if (!plan.role && !horde.enabled)
        return steps_frame();
    if (!run.told) {
        run.told = 1;
        coop_record_start();
    }
    if (plan.puzzle)
        coop_record_puzzle();
    if (leg_count || act_count)
        return 1;
    watch();
    if (run.last == before)
        return 1;
    if (horde.enabled) {
        if (plan.die && run.last > plan.die * 60) {
            float *left = player_field("ent.hp", 4);
            plan.die = 0;
            if (left)
                *left = 0;
        }
        if (horde.weak && run.last > horde.weak * 60) {
            float *left = player_field("ent.hp", 4);
            horde.weak = 0;
            if (left)
                *left = 2;
        }
        if (plan.leave && run.last > plan.leave * 60) {
            plan.leave = 0;
            nx_session_leave();
        }
        return arena(run.last);
    }
    count_charges();
    if (plan.rows)
        coop_record_rows(coop_together(plan.players), plan.late);
    if (plan.share)
        coop_record_share();
    if (plan.stops)
        coop_record_movers();
    if (run.last < before || !robot.began) {
        robot.began = run.last ? run.last : 1;
        plan.save = abs(plan.save);
    }
    if (robot.alone < (plan.late ? 30 : 3600) && plan.stage != 2 && !coop_together(plan.players)) {
        ++robot.alone;
        robot.began = run.last ? run.last : 1;
        run.keep = plan.keep;
        return 1;
    }
    robot.alone = 3600;
    int t = run.last - robot.began;
    if (run.health <= 0) {
        for (int i = 0; i < FIRE; ++i)
            press(i, 0);
        if (++robot.down > 150 && robot.down % 40 == 0)
            tap(FIRE);
        return 1;
    }
    robot.down = 0;
    run.keep = plan.die && t > plan.die * 60 ? 0 : plan.keep;
    if (plan.die && t > plan.die * 60) {
        float *left = player_field("ent.hp", 4);
        plan.die = 0;
        if (left)
            *left = 0;
        return 1;
    }
    if (plan.kill && t > ROUND && coop_record_silence() > 120) {
        plan.kill = 0;
        coop_record_kill();
    }
    if (t < 60 && plan.has_place) {
        plan.has_place = 0;
        stand_at(plan.place);
        return 1;
    }
    if (t % 60 == 0)
        coop_record_flush();
    if (plan.leave && t > plan.leave * 60) {
        plan.leave = 0;
        nx_session_leave();
    }
    write_slot(t);
    read_slot(t);
    if (plan.flood && t > 300)
        coop_record_flood(plan.flood - 1, plan.pace, (float[3]){run.at.x, run.at.y + 80, run.at.z}, robot.yaw);
    if (plan.stage) {
        uint64_t second = coop_clock_us() / 1000000;
        stage(t);
        if (plan.stage == 1 && second % 4 == 2 && second != robot.second && run.shots < plan.shots) {
            char line[48];
            robot.second = second;
            run.shots = nx_test_run_shot();
            nx_file_write(SHOTS, line, (size_t)snprintf(line, sizeof line, "%d %u\n", run.shots, (unsigned)(second / 4 % 8)), 1);
        }
        return 1;
    }
    if (plan.rows) {
        row_charges(t);
        picture(t);
        return 1;
    }
    if (plan.stops) {
        tour(t);
        return 1;
    }
    if (plan.show || plan.watch > 0) {
        plan.show ? show(t) : watch_show(t);
        return 1;
    }
    give(t);
    if (!picture(t))
        act(t);
    return 1;
}
