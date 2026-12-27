#define USE COOP_USE
#define STUCK COOP_STUCK
#include "../../src/loader/mod_coop_state.h"
#include "../../src/loader/mod_body.h"
#undef STUCK
#undef USE

static int free_line(vec a, vec b);
static int ground(vec at, float *floor);
static int walkable(float yaw, float reach);
static float steered(float yaw, float pitch, float most);
static void strike(int key, int down);

enum { LEFT_STEP, RIGHT_STEP, RELOAD_KEY, LAUNCHER_KEY, BLOOP_KEY, EXTRA_KEYS };
enum { MIX, TAKE_LEFT, TAKE_RIGHT };
#define ARENA_LOG "mods/arena_robot.txt"

static struct {
    int enabled, start, take, again, clumsy, idle, weak;
    int key[EXTRA_KEYS];
} horde;

static struct {
    int last, second, side, stuck, detour, last_fight, offer, right, heal, change, reload, release_at;
    int down[EXTRA_KEYS];
    vec centre, mark;
    int marked, leaves_until;
    float way_out;
    float course, error, health, best_gap;
    nx_game_ent target, hunting, blocked;
    int noticed, adjust, progress, avoid_until, turn, pause_until, respawn;
    uint32_t seed;
} arena_state;

static void arena_open(void)
{
    memset(&horde, 0, sizeof horde);
    horde.start = 6;
    memset(&arena_state, 0, sizeof arena_state);
}

static void arena_option(const char *line, const char *value, int whole)
{
    if (!strcmp(line, "horde"))
        horde.enabled = whole;
    else if (!strcmp(line, "start"))
        horde.start = whole < 0 ? 0 : whole > 600 ? 600 : whole;
    else if (!strcmp(line, "take"))
        horde.take = !strcmp(value, "left") ? TAKE_LEFT : !strcmp(value, "right") ? TAKE_RIGHT : MIX;
    else if (!strcmp(line, "again"))
        horde.again = whole;
    else if (!strcmp(line, "clumsy"))
        horde.clumsy = whole < 0 ? 0 : whole > 100 ? 100 : whole;
    else if (!strcmp(line, "weak"))
        horde.weak = whole;
    else if (!strcmp(line, "idle"))
        horde.idle = whole;
}

static void arena_key(int which, int down)
{
    if (down != arena_state.down[which]) {
        strike(horde.key[which], down);
        arena_state.down[which] = down;
    }
}

static struct {
    int n;
    nx_game_ent ent[1024];
} arena_locals;

static void arena_begin(void)
{
    static const char *const names[] = {"k_left ", "k_right ", "k_reload ", "k_gun6 ", "k_gun9 "};
    static const int defaults[] = {'A', 'D', 'R', '6', '9'};
    static char text[1 << 16];
    arena_locals.n = 0;
    release();
    for (int i = 0; i < EXTRA_KEYS; ++i)
        arena_key(i, 0);
    memcpy(horde.key, defaults, sizeof defaults);
    nx_settings_text(text, sizeof text);
    for (char *line = strtok(text, "\r\n"); line; line = strtok(NULL, "\r\n"))
        if (!strncmp(line, "SETK ", 5))
            for (int i = 0; i < EXTRA_KEYS; ++i) {
                size_t n = strlen(names[i]);
                int key = strncmp(line + 5, names[i], n) ? 0 : atoi(line + 5 + n);
                if (key >= 5 && key < 256)
                    horde.key[i] = key;
            }
    memset(&arena_state, 0, sizeof arena_state);
    arena_state.second = -1;
    nx_file_io.remove_file(NULL, ARENA_LOG);
    arena_state.centre = run.at;
    arena_state.side = plan.role == JOINS ? -1 : 1;
    arena_state.seed = 421u + (unsigned)plan.role;
    robot.yaw = decimal("player.yaw");
    robot.pitch = decimal("player.pitch");
    run.speed = (vec){0};
}

static float arena_length(vec delta)
{
    return sqrtf(delta.x * delta.x + delta.y * delta.y + delta.z * delta.z);
}

static float bearing(vec delta)
{
    return atan2f(-delta.x, -delta.z);
}

static float arena_random(void)
{
    arena_state.seed = arena_state.seed * 1664525u + 1013904223u;
    return (float)(arena_state.seed >> 8) / 16777216.0f;
}

static int biter(const char *kind)
{
    static const char *const names[] = {"dino", "sawbot", "spider", "creep", "insect", "biginsect", "wasp", "bat", "skull", "rocketbot",
                                        "undead", "unclimb", "hollow", "monsthand", "fishy", "jelly", "zombiecow"};
    if (!kind || strncmp(kind, "beast_", 6))
        return 0;
    for (size_t i = 0; i < NX_COUNT(names); ++i)
        if (!strncmp(kind + 6, names[i], strlen(names[i])))
            return 1;
    return 0;
}

typedef struct {
    int live, bites, down;
    float nearest, range;
    vec closest, aim, friend_at;
    nx_game_ent target;
} arena_view;

typedef struct {
    nx_game_ent ent;
    vec at;
    float gap;
} quarry;

static vec arena_hunt(int t, quarry first, quarry second)
{
    if (second.ent.gen && t < arena_state.avoid_until && coop_same_ent(first.ent, arena_state.blocked))
        return second.at;
    if (!coop_same_ent(first.ent, arena_state.hunting) || first.gap < arena_state.best_gap - 8) {
        arena_state.hunting = first.ent;
        arena_state.best_gap = first.gap;
        arena_state.progress = t;
    } else if (second.ent.gen && t - arena_state.progress >= 180) {
        arena_state.blocked = first.ent;
        arena_state.avoid_until = t + 300;
        arena_state.hunting = (nx_game_ent){0};
        arena_state.detour = arena_state.stuck = 0;
        return second.at;
    }
    return first.at;
}

static int arena_local(nx_game_ent ent, int first_look)
{
    for (int i = 0; i < arena_locals.n; ++i)
        if (coop_same_ent(arena_locals.ent[i], ent))
            return 1;
    if (first_look && arena_locals.n < (int)NX_COUNT(arena_locals.ent))
        arena_locals.ent[arena_locals.n++] = ent;
    return first_look;
}

static arena_view arena_scan(int t)
{
    static nx_actor beasts[1024];
    arena_view sight = {.nearest = -1};
    quarry first = {0}, second = {0};
    vec eye = run.at;
    eye.y += EYE;
    float pos[3], dir[3], best = 1e30f;
    if (nx.api.player_view && nx.api.player_view(nx.api.ctx, pos, dir))
        eye = (vec){pos[0], pos[1], pos[2]};
    size_t n = nx_engine_actors(coop_monster, 0, 1, beasts, NX_COUNT(beasts));
    for (size_t i = 0; i < n; ++i) {
        nx_game_ent ent = beasts[i].ent;
        double hp;
        vec at;
        int awake;
        if (beasts[i].asleep && (plan.role != JOINS || !nx.api.ent_awake ||
                                 !nx.api.ent_awake(nx.api.ctx, ent.index, &awake) || !awake))
            continue;
        if (beasts[i].hp <= 0 || !living(ent.index, &at, &hp))
            continue;
        vec way = sub(at, eye);
        float distance = arena_length(way);
        if (arena_local(ent, t < horde.start * 60)) {
            if (distance > 1200)
                continue;
        } else {
            ++sight.live;
            if (!first.ent.gen || distance < first.gap) {
                second = first;
                first = (quarry){ent, at, distance};
            } else if (!second.ent.gen || distance < second.gap)
                second = (quarry){ent, at, distance};
        }
        float score = distance - (coop_same_ent(ent, arena_state.target) ? 180 : 0);
        float dot = way.y * sinf(robot.pitch) - (way.x * sinf(robot.yaw) + way.z * cosf(robot.yaw)) * cosf(robot.pitch);
        if (score >= best || dot < 0.574f * distance)
            continue;
        if (!free_line(eye, at)) {
            at.y += 48;
            if (!free_line(eye, at))
                continue;
            way = sub(at, eye);
        }
        best = score;
        sight.target = ent;
        sight.aim = way;
        sight.range = flat(way);
        sight.bites = biter(nx.api.ent_kind(nx.api.ctx, ent.index));
    }
    float near_friend = 1e30f;
    for (int id = 1; plan.role && id <= NX_NET_PEERS_MAX; ++id) {
        const person *p = &people[id];
        if (id == coop_me() || !coop_here(id) || (p->flags & ALIVE))
            continue;
        vec feet = {p->pos[0], p->pos[1] - 128, p->pos[2]};
        float distance = arena_length(sub(feet, run.at));
        if (distance < near_friend) {
            near_friend = distance;
            sight.down = id;
            sight.friend_at = feet;
        }
    }
    if (sight.live) {
        sight.nearest = first.gap;
        sight.closest = first.at;
    }
    if (sight.live && !sight.target.gen && !sight.down && !coop.down && run.health > 0)
        sight.closest = arena_hunt(t, first, second);
    else
        arena_state.hunting = (nx_game_ent){0};
    return sight;
}

static int arena_look(int t, const arena_view *v, vec goal)
{
    float yaw = robot.yaw + 0.026f, pitch = 0;
    if (horde.idle || !v->target.gen) {
        arena_state.target = (nx_game_ent){0};
        if (arena_state.turn) {
            yaw = robot.yaw + 2 * PI / 90;
            pitch = robot.pitch - fmaxf(-0.05f, fminf(robot.pitch, 0.05f));
        } else if (!horde.idle && v->live) {
            vec way = sub(v->closest, run.at);
            yaw = bearing(way);
            pitch = atan2f(way.y - EYE, flat(way));
        } else if (!horde.idle && (v->down || flat(goal) > 160))
            yaw = bearing(goal);
    } else {
        if (!coop_same_ent(v->target, arena_state.target)) {
            arena_state.target = v->target;
            arena_state.noticed = t;
            arena_state.adjust = t;
        }
        if (t >= arena_state.adjust) {
            int miss = arena_random() * 100 < (float)horde.clumsy;
            float offset = arena_random() * 2 - 1;
            arena_state.error = miss ? offset * PI / 30 : copysignf(0.012f, offset);
            arena_state.adjust = t + 24;
        }
        yaw = bearing(v->aim) + arena_state.error;
        pitch = atan2f(v->aim.y, v->range);
    }
    float x = remainderf(yaw - robot.yaw, 2 * PI), y = pitch - robot.pitch;
    float length = hypotf(x, y);
    if (length > 0.09f) {
        yaw = robot.yaw + x * 0.09f / length;
        pitch = robot.pitch + y * 0.09f / length;
    }
    steered(yaw, pitch, 0.09f);
    return v->target.gen && t - arena_state.noticed >= 15 && length < 0.055f;
}

static void arena_walk(float yaw, int move, int sprint)
{
    float forward = cosf(yaw - robot.yaw), left = sinf(yaw - robot.yaw);
    press(FORWARD, move && forward > 0.38f);
    press(BACK, move && forward < -0.38f);
    arena_key(LEFT_STEP, move && left > 0.38f);
    arena_key(RIGHT_STEP, move && left < -0.38f);
    press(RUN, move && sprint);
}

static void arena_path(int t, vec goal, float stop_at, int sprint)
{
    float gap = flat(goal), yaw = bearing(goal);
    if (gap < stop_at) {
        float speed = flat(run.speed);
        arena_walk(bearing(run.speed) + PI, speed > 2, 0);
        arena_state.detour = arena_state.stuck = 0;
        return;
    }
    float reach = fminf(gap, sprint ? 210 : 140);
    int blocked = arena_state.stuck > 16;
    if (!blocked && t < arena_state.detour && walkable(arena_state.course, reach)) {
        yaw = arena_state.course;
    } else if (blocked || !walkable(yaw, reach)) {
        float best = 1e30f;
        for (int i = 0; i < 16; ++i) {
            float angle = (float)i * PI / 8;
            float turn = remainderf(angle - yaw, 2 * PI);
            if ((blocked && fabsf(turn) < 1) || !walkable(angle, reach))
                continue;
            float score = flat(sub(along((vec){0}, angle, reach), goal));
            if (arena_state.detour && cosf(angle - arena_state.course) < -0.4f)
                score += reach;
            if (score < best) {
                best = score;
                arena_state.course = angle;
            }
        }
        if (best == 1e30f) {
            arena_walk(0, 0, 0);
            return;
        }
        yaw = arena_state.course;
        arena_state.detour = t + 16;
        arena_state.stuck = 0;
    } else
        arena_state.detour = 0;
    if (gap < stop_at + 120 && !arena_state.detour) {
        float slow = fminf(1, (gap - stop_at) * 0.15f / WALK_SPEED);
        vec wish = along((vec){0}, yaw, WALK_SPEED * slow);
        yaw = bearing(sub(wish, run.speed));
    }
    arena_walk(yaw, 1, sprint && gap > stop_at + 280);
}

static int arena_leaves(int t, int busy)
{
    if (t < arena_state.leaves_until)
        return 1;
    if (!busy || flat(sub(run.at, arena_state.mark)) > 130) {
        arena_state.mark = run.at;
        arena_state.marked = t;
    }
    if (t - arena_state.marked < 240)
        return 0;
    float best = 0, turn = arena_random() * 2 * PI;
    for (int i = 0; i < 16; ++i)
        for (float reach = 100; reach <= 500; reach += 100) {
            vec eye = run.at;
            float floor, angle = turn + (float)i * PI / 8;
            eye.y += 90;
            vec to = along(eye, angle, reach);
            if (!free_line(eye, to) || !ground(to, &floor) || floor > run.at.y + 70 || floor < run.at.y - 300)
                break;
            if (reach > best) {
                best = reach;
                arena_state.way_out = angle;
            }
        }
    arena_state.marked = t;
    arena_state.leaves_until = best > 0 ? t + 150 : 0;
    return best > 0;
}

static void arena_dodge(const arena_view *v)
{
    float near_limit = v->bites ? 610 : 350, far_limit = v->bites ? 1100 : 900;
    float yaw = bearing(v->aim);
    int retreat = v->range < near_limit;
    float angle = retreat ? 3 * PI / 4 : v->range > far_limit ? PI / 4 : PI / 2;
    float course = yaw + (float)arena_state.side * angle;
    if (arena_state.stuck > 12 || !walkable(course, 170)) {
        arena_state.side = -arena_state.side;
        arena_state.stuck = 0;
        course = yaw + (float)arena_state.side * angle;
        if (!walkable(course, 170)) {
            course = yaw + (float)arena_state.side * PI / 2;
            if (!walkable(course, 110)) {
                course = yaw + (retreat ? PI : 0);
                if (!walkable(course, 110))
                    course += PI;
            }
        }
    }
    arena_walk(course, 1, retreat);
}

typedef struct {
    int id, clip, spare, capacity;
} arena_gun;

static arena_gun arena_weapon(void)
{
    static const int slots[] = {-1, -1, 5, 0, 4, -1, 6, 7, -1, -1};
    static const int capacity[] = {0, 0, 20, 12, 50, 0, 6, 20, 0, 0};
    nx_game_ent me;
    nx_body body;
    int id = nx.api.player_get(nx.api.ctx, &me) && nx_body_read(me, &body) ? body.gun : 0;
    if (id < 1 || id >= (int)NX_COUNT(slots))
        return (arena_gun){0};
    int clip = slots[id] < 0 ? 0 : number("player.loaded", slots[id]);
    return (arena_gun){id, clip, number("player.ammo", id), capacity[id]};
}

static int arena_loaded(int id)
{
    return number("player.guns", id) && (number("player.ammo", id) > 0 || (id == 6 && number("player.loaded", 6) > 0));
}

static const char *arena_attack(int t, arena_gun gun, int aim, const arena_view *v)
{
    if (t >= arena_state.release_at)
        for (int i = RELOAD_KEY; i < EXTRA_KEYS; ++i)
            arena_key(i, 0);
    if (run.health < 80 && number("player.ammo", 10) > 0 && t >= arena_state.heal) {
        tap(HEAL);
        arena_state.heal = t + 60;
        press(FIRE, 0);
        return "heal";
    }
    if ((!gun.capacity && gun.id != 9) || gun.clip + gun.spare <= 0) {
        press(FIRE, 0);
        int next = armed();
        if (next < 0 && !arena_loaded(9) && !arena_loaded(6)) {
            if (aim && v->range < 160 && t % 40 < 4 && !tapped[KICK])
                tap(KICK);
            return "empty";
        }
        if (t >= arena_state.change) {
            if (next >= 0)
                tap(GUNS + next);
            else
                arena_key(arena_loaded(9) ? BLOOP_KEY : LAUNCHER_KEY, 1);
            arena_state.release_at = t + TAP;
            arena_state.change = t + 30;
        }
        return "switch";
    }
    if (gun.capacity && gun.spare > 0 && (!gun.clip || (!v->live && gun.clip < gun.capacity))) {
        press(FIRE, 0);
        if (t >= arena_state.reload && !number("player.loaded", gun.id == 3 ? 1 : 3)) {
            arena_key(RELOAD_KEY, 1);
            arena_state.release_at = t + TAP;
            arena_state.reload = t + 45;
        }
        return "reload";
    }
    press(FIRE, aim && t % 12 < 9 && (gun.id != 6 || v->range > 350));
    return held[FIRE] ? "shoot" : NULL;
}

static const char *arena_wave(int t, int live)
{
    int first = t - horde.start * 60;
    if (plan.role != JOINS && first < 78) {
        press(USE, first >= 0);
        return first >= 0 ? "start" : NULL;
    }
    if (live) {
        arena_state.last_fight = t;
        arena_state.offer = t + 90;
    }
    int quiet = t - arena_state.last_fight;
    if (arena_state.last_fight && quiet < 25 * 60) {
        if (!tapped[USE])
            press(USE, 0);
        if (t < arena_state.offer)
            return NULL;
        int right = horde.take == TAKE_RIGHT || (horde.take == MIX && arena_state.right);
        tap(right ? KICK : USE);
        arena_state.right = !arena_state.right;
        arena_state.offer = t + 60;
        return right ? "right" : "left";
    }
    int since = arena_state.last_fight ? quiet - 25 * 60 : first;
    int hold = plan.role != JOINS && (!arena_state.last_fight || horde.again) && since >= 0 && since % 480 < 78;
    press(USE, hold);
    return hold ? "start" : NULL;
}

static int arena_pause(int t)
{
    if (!horde.clumsy)
        return 0;
    if (t < arena_state.pause_until)
        return 1;
    float interval = 180.0f * 100 / (float)horde.clumsy;
    if (arena_random() * (interval - 24) >= 1)
        return 0;
    arena_state.pause_until = t + 24;
    return 1;
}

static const char *arena_play(int t, const arena_view *v, arena_gun gun)
{
    int hurt = run.health < arena_state.health;
    arena_state.health = run.health;
    if (run.health <= 0) {
        if (!arena_state.respawn) {
            release();
            for (int i = 0; i < EXTRA_KEYS; ++i)
                arena_key(i, 0);
            arena_state.target = (nx_game_ent){0};
            arena_state.turn = arena_state.pause_until = 0;
            arena_state.respawn = t + 120;
        }
        if (t >= arena_state.respawn) {
            tap(FIRE);
            arena_state.respawn = t + 60;
        }
        return "dead";
    }
    if (arena_state.respawn) {
        press(FIRE, 0);
        tapped[FIRE] = arena_state.respawn = 0;
    }
    if (v->target.gen)
        arena_state.turn = 0;
    else if (hurt && !horde.idle && !arena_state.turn)
        arena_state.turn = 90;
    vec goal = sub(v->down ? v->friend_at : v->live ? v->closest : arena_state.centre, run.at);
    int aim = arena_look(t, v, goal);
    int turning = arena_state.turn > 0;
    arena_state.turn -= turning;
    if (horde.idle)
        return "idle";
    int moving = held[FORWARD] || held[BACK] || arena_state.down[LEFT_STEP] || arena_state.down[RIGHT_STEP];
    arena_state.stuck = moving && flat(run.speed) < 1 ? arena_state.stuck + 1 : 0;
    const char *wave = arena_wave(t, v->live);
    const char *attack = arena_attack(t, gun, aim, v);
    const char *doing;
    if (coop.down) {
        arena_walk(0, 0, 0);
        doing = "down";
    } else if (v->down) {
        arena_path(t, goal, 58, 1);
        return flat(goal) <= 80 ? "revive" : "rescue";
    } else if (arena_leaves(t, v->live && !horde.idle)) {
        arena_walk(arena_state.way_out, 1, 1);
        doing = "leave";
    } else if (turning) {
        float side = (float)arena_state.side * PI / 2;
        if (!walkable(robot.yaw + side, 130))
            side = -side;
        arena_walk(robot.yaw + side, walkable(robot.yaw + side, 130), 0);
        return "scan";
    } else if (v->target.gen) {
        arena_state.detour = 0;
        if (arena_pause(t)) {
            arena_walk(0, 0, 0);
            return "aim";
        }
        arena_dodge(v);
        doing = held[RUN] ? "flee" : "strafe";
    } else {
        arena_path(t, goal, v->live ? 24 : 160, 0);
        doing = v->live ? "hunt" : flat(goal) > 160 ? "return" : "wait";
    }
    return wave ? wave : attack ? attack : doing;
}

static int arena(int t)
{
    if (!arena_state.last || t < arena_state.last)
        arena_begin();
    arena_state.last = t;
    arena_view sight = arena_scan(t);
    arena_gun gun = arena_weapon();
    if (sight.live) {
        arena_state.centre.x += (run.at.x - arena_state.centre.x) / 600;
        arena_state.centre.z += (run.at.z - arena_state.centre.z) / 600;
    }
    const char *doing = arena_play(t, &sight, gun);
    if (t / 60 != arena_state.second) {
        char line[256];
        int n = snprintf(line, sizeof line,
                         "t=%d hp=%.0f x=%.0f y=%.0f z=%.0f gun=%d clip=%d spare=%d live=%d nearest=%.0f seen=%d down=%d act=%s\n",
                         t / 60, (double)run.health, (double)run.at.x, (double)run.at.y, (double)run.at.z, gun.id,
                         gun.clip, gun.spare, sight.live, (double)sight.nearest, !!sight.target.gen, !!sight.down, doing);
        if (n > 0 && (size_t)n < sizeof line)
            nx_file_write(ARENA_LOG, line, (size_t)n, 1);
        arena_state.second = t / 60;
        coop_record_flush();
    }
    return 1;
}
