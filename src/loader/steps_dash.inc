#define TRACK_MAX 6000
#define LEAD 5.0f
#define PULL 0.10f
#define TURN_MAX 0.075f
#define EASES 0.015f
#define STEEP 0.55f
#define KICKS_FROM 140
#define CALM 0.11f
#define KEEN 0.24f
#define HEAD 120.0f
#define DANGER 1300.0f
#define CONE 0.60f
#define FLOWS 1.0f
#define EARSHOT 1800.0f
#define SEEN 1700.0f
#define ROCKET_LOW 70.0f
#define TURNS_TO 0.18f
#define VIEW 450.0f
#define CLOSED 260.0f
#define ASKS 6
#define WAITS_LONG 20
#define TURNS_BACK 40
#define ROUND_SPEED 11.0f
#define BESIDE (PI / 4)
#define SWAYS 0.5f
#define SWAYS_BY 0.02f
#define LOOKS_ON 240
#define LOOKS_ON_BY 1.4f
#define HEARS 330.0f
#define RISES 0.6f
#define STROLLS 15.0f
#define LIFTS 0.21f
#define LOWERS 0.42f

static int value(char **line, float *out);

enum { ALONG, LEAPS, LOW, FALLS, PIN, INTO };

typedef struct {
    vec at;
    float speed, away;
    int act, waits;
} track_point;

static track_point track[TRACK_MAX];
static struct {
    int all, last, seg, jumped, flew, landed;
    float done, best, turn_yaw, turn_pitch, off;
    vec here, around[2];
    int rounds, round_by;
    int foe, fires, shooting, kicked;
    float foe_health, foe_most;
} dash_now;

static float gaze(vec to, float quick)
{
    float *yaws = player_field("player.yaw", 4), *pitches = player_field("player.pitch", 4);
    vec way = sub(to, run.at);
    way.y -= EYE;
    if (!yaws || !pitches)
        return 0;
    float yaw = flat(way) > 1 ? wrapped(atan2f(-way.x, -way.z) - *yaws) : 0;
    float up = atan2f(way.y, flat(way) < 60 ? 60 : flat(way));
    float pitch = (quick < KEEN ? limited(up, STEEP) : up) - *pitches;
    if (run.handed) {
        int calm = quick < 0.2f;
        if (calm)
            up = up > LIFTS ? LIFTS : up < -LOWERS ? -LOWERS : up;
        turn_by_hand(*yaws + yaw, up, NX_HAND_LOOK, calm ? 0.07f : 0.03f);
        up -= *pitches;
        return sqrtf(yaw * yaw + up * up);
    }
    dash_now.turn_yaw += limited(yaw * quick * quick - 2 * quick * dash_now.turn_yaw, EASES);
    dash_now.turn_pitch += limited(pitch * quick * quick - 2 * quick * dash_now.turn_pitch, EASES);
    dash_now.turn_yaw = limited(dash_now.turn_yaw, TURN_MAX);
    dash_now.turn_pitch = limited(dash_now.turn_pitch, TURN_MAX / 2);
    look(*yaws + dash_now.turn_yaw, *pitches + dash_now.turn_pitch);
    return sqrtf(yaw * yaw + pitch * pitch);
}

static int grounded(void)
{
    const uint8_t *at = player_field("player.grounded", 1);
    return !at || *at;
}

static void steer(vec want, int run_key)
{
    static const signed char ways[9][2] = {{1, 0}, {1, 1}, {1, -1}, {0, 0}, {0, 1}, {0, -1}, {-1, 0}, {-1, 1}, {-1, -1}};
    const float *yaws = player_field("player.yaw", 4);
    float yaw = yaws ? *yaws : 0, push_by = run_key ? 2.34f : 1.3f, keep = KEPT, best = 1e30f;
    float change = run.handed && flat(want) > 0.5f ? 2.0f : 0.7f;
    vec ahead = {-sinf(yaw), 0, -cosf(yaw)}, right = {cosf(yaw), 0, -sinf(yaw)};
    int chosen = 3, was = (held[FORWARD] - held[BACK]) * 3 + held[RIGHT] - held[LEFT];
    if (!grounded())
        push_by *= 0.435f, keep = 0.98f;
    for (int i = 0; i < 9; ++i) {
        float f = (float)ways[i][0] * push_by, r = (float)ways[i][1] * push_by;
        float x = (run.speed.x + ahead.x * f + right.x * r) * keep - want.x;
        float z = (run.speed.z + ahead.z * f + right.z * r) * keep - want.z;
        float cost = x * x + z * z + (ways[i][0] * 3 + ways[i][1] != was ? change : 0) + (ways[i][0] < 0 ? 0.6f : 0);
        if (cost < best) {
            best = cost;
            chosen = i;
        }
    }
    press(RUN, run_key);
    press(FORWARD, ways[chosen][0] > 0);
    press(BACK, ways[chosen][0] < 0);
    press(RIGHT, ways[chosen][1] > 0);
    press(LEFT, ways[chosen][1] < 0);
}

static vec on_track(float away, int *at)
{
    int i = dash_now.seg;
    while (i + 2 < dash_now.all && track[i + 1].away < away)
        ++i;
    while (i > 0 && track[i].away > away)
        --i;
    if (at)
        *at = i;
    if (i + 1 >= dash_now.all)
        return track[i].at;
    float part = (away - track[i].away) / (track[i + 1].away - track[i].away + 0.001f);
    vec way = sub(track[i + 1].at, track[i].at);
    part = part < 0 ? 0 : part > 1 ? 1 : part;
    return (vec){track[i].at.x + way.x * part, track[i].at.y + way.y * part, track[i].at.z + way.z * part};
}

static int flies(int i)
{
    return i < dash_now.last && i != dash_now.jumped && (track[i].act == LEAPS || track[i].act == FALLS || track[i].act == INTO);
}

static void follow(void)
{
    float best = 1e30f;
    int pin = dash_now.seg + 1;
    if (pin < dash_now.last && track[pin].act == PIN && track[pin].away - dash_now.done < 40 && flat(sub(track[pin].at, run.at)) < 40)
        dash_now.seg = pin;
    int found = dash_now.seg;
    for (int i = dash_now.seg; i < dash_now.last && i < dash_now.seg + 12; ++i) {
        if (i > dash_now.seg && (flies(i) || (track[i].act == PIN && track[i].away - dash_now.done > 30)))
            break;
        vec way = sub(track[i + 1].at, track[i].at), to = sub(run.at, track[i].at);
        float square = way.x * way.x + way.z * way.z;
        float part = square > 0.01f ? (to.x * way.x + to.z * way.z) / square : 1;
        part = part < 0 ? 0 : part > 1 ? 1 : part;
        vec at = {track[i].at.x + way.x * part, track[i].at.y + way.y * part, track[i].at.z + way.z * part};
        float off = flat(sub(at, run.at)), high = fabsf(at.y - run.at.y);
        float cost = off + (high > 100 ? high : 0) + (float)(i - dash_now.seg) * 2;
        if (cost < best) {
            best = cost;
            found = i;
            dash_now.here = at;
            dash_now.off = off;
            dash_now.done = track[i].away + part * (track[i + 1].away - track[i].away);
        }
    }
    dash_now.seg = found;
}

static int sight_of(vec from, vec to)
{
    uint32_t line[6];
    uint64_t seen = 0;
    float ends[6] = {from.x, from.y, from.z, to.x, to.y, to.z};
    memcpy(line, ends, sizeof line);
    return nx_game_call("world.sight", line, 6, &seen) ? 0 : (int)seen;
}

static int sight(vec from, vec to) { return sight_of(from, to) != 0; }

static int clear_view(vec to)
{
    return sight_of((vec){run.at.x, run.at.y + EYE, run.at.z}, to) & 1;
}

static int visible(vec at)
{
    return sight((vec){run.at.x, run.at.y + EYE, run.at.z}, at);
}

static struct {
    int asked;
    float by, round, first;
} view;

static vec sideways(float yaw, float away)
{
    return (vec){run.at.x - sinf(yaw) * away, run.at.y + EYE, run.at.z - cosf(yaw) * away};
}

static float open_side(float yaw, float side)
{
    static const float gaps[] = {VIEW, CLOSED};
    for (int g = 0; g < (int)NX_COUNT(gaps); ++g)
        for (int i = 1; i <= 3; ++i)
            for (int s = 1; s >= -1; s -= 2)
                if (clear_view(sideways(yaw + side * (float)(s * i) * BESIDE, gaps[g])))
                    return side * (float)(s * i) * BESIDE;
    return 0;
}

static vec outlook(vec eyes)
{
    vec way = sub(eyes, run.at);
    way.y -= EYE;
    float long_by = sqrtf(flat(way) * flat(way) + way.y * way.y), yaw = atan2f(-way.x, -way.z);
    if (long_by < 1)
        return eyes;
    if (run.last - view.asked >= ASKS || run.last < view.asked) {
        float part = long_by > CLOSED ? CLOSED / long_by : 1;
        vec near_by = {run.at.x + way.x * part, run.at.y + EYE + way.y * part, run.at.z + way.z * part};
        float turned = view.by ? view.by : wrapped(decimal("player.yaw") - yaw);
        if (clear_view(near_by))
            view.by = 0;
        else if (!view.by || !clear_view(sideways(yaw + view.by, CLOSED)))
            view.by = open_side(yaw, turned < 0 ? -1.0f : 1.0f);
        view.asked = run.last;
    }
    return view.by ? sideways(yaw + view.by, VIEW) : eyes;
}

static void glance(int since)
{
    if (since % LOOKS_ON == 0)
        view.round = since ? view.round + LOOKS_ON_BY : decimal("player.yaw");
    gaze(outlook(sideways(view.round + SWAYS * sinf((float)since * SWAYS_BY), VIEW)), CALM);
}

#include "steps_firm.inc"

static int gave_up(int id);

static int in_open(vec at, float gap, int known)
{
    float x = (at.z - run.at.z) / (gap + 1) * 40, z = (run.at.x - at.x) / (gap + 1) * 40;
    int sides = sight((vec){run.at.x + x, run.at.y + EYE, run.at.z + z}, at) + sight((vec){run.at.x - x, run.at.y + EYE, run.at.z - z}, at);
    return fabsf(at.y - run.at.y - 60) < gap * RISES + 60 && sides > !known;
}

static int danger(vec ahead, float cone, float away, vec *where, float *health)
{
    size_t n = nx.api.find(nx.api.ctx, "*", all, NX_COUNT(all));
    float best = 1e30f, way = atan2f(-ahead.x, -ahead.z);
    int found = 0;
    for (size_t i = 0; i < n; ++i) {
        double hp;
        vec at;
        if (!living(all[i].index, &at, &hp))
            continue;
        vec to = sub(at, run.at);
        float gap = flat(to), off = fabsf(wrapped(atan2f(-to.x, -to.z) - way));
        int known = (int)all[i].index == dash_now.foe;
        float cost = gap * (1 + off) - (known ? 250 : 0);
        if (gap > away || (off > cone && gap > (run.handed ? HEARS : 160) && !(run.handed && known)) || (run.handed && gave_up((int)all[i].index)) || cost >= best || !visible(at) || (run.handed && !in_open(at, gap, known)))
            continue;
        best = cost;
        found = (int)all[i].index;
        *where = at;
        *health = (float)hp;
    }
    return found;
}

static int nearest_foe(vec *where)
{
    size_t n = nx.api.find(nx.api.ctx, "*", all, NX_COUNT(all));
    float best = EARSHOT;
    for (size_t i = 0; i < n; ++i) {
        double hp;
        vec at;
        if (!living(all[i].index, &at, &hp) || flat(sub(at, run.at)) >= best)
            continue;
        best = flat(sub(at, run.at));
        *where = at;
    }
    return best < EARSHOT;
}

static void draw_gun(int gun)
{
    if (gun != run.gun && gun >= 0)
        tap(GUNS + gun);
    run.gun = gun;
}

static const struct {
    int turn, on;
    float speed;
} shots[KEYS - GUNS] = {{5, 3, 300}, {12, 9, 320}, {10, 4, 70}, {12, 9, 95}, {40, 4, 45}};

static struct {
    int id, step;
    vec at, speed;
} target;

static float off_by(vec to)
{
    vec way = sub(to, run.at);
    float yaw = wrapped(atan2f(-way.x, -way.z) - decimal("player.yaw"));
    float pitch = atan2f(way.y - EYE, flat(way) < 60 ? 60 : flat(way)) - decimal("player.pitch");
    return sqrtf(yaw * yaw + pitch * pitch);
}

static float aim_at(int id, vec at)
{
    int steps = run.last - target.step, gun = run.gun < 0 ? 0 : run.gun;
    if (id != target.id || steps > 20)
        target.speed = (vec){0, 0, 0};
    else if (steps > 0) {
        vec moved = sub(at, target.at);
        target.speed.x += (moved.x / (float)steps - target.speed.x) * 0.3f;
        target.speed.y += (moved.y / (float)steps - target.speed.y) * 0.3f;
        target.speed.z += (moved.z / (float)steps - target.speed.z) * 0.3f;
    }
    if (id != target.id || steps > 0)
        target.id = id, target.step = run.last, target.at = at;
    float late = flat(sub(at, run.at)) / shots[gun].speed + 1, lag = 2 / KEEN;
    vec v = {limited(target.speed.x, 30), limited(target.speed.y, 20), limited(target.speed.z, 30)};
    vec hit = {at.x + v.x * late, at.y + v.y * late, at.z + v.z * late};
    if (run.handed) {
        vec way = sub(hit, run.at);
        float gap = flat(way) < 60 ? 60 : flat(way);
        turn_by_hand(atan2f(-way.x, -way.z), atan2f(way.y - EYE, gap), NX_HAND_AIM, gap < 440 ? 0.05f : 22 / gap);
        return off_by(hit);
    }
    gaze((vec){hit.x + (v.x - run.speed.x) * lag, hit.y + (v.y - run.speed.y) * lag, hit.z + (v.z - run.speed.z) * lag}, KEEN);
    return off_by(hit);
}

static void shoot(vec at, float error)
{
    float gap = flat(sub(at, run.at));
    int gun = run.gun < 0 ? 0 : run.gun, good = error < atan2f(gun == LAUNCHER ? 90 : 45, gap < 60 ? 60 : gap) + 0.02f;
    dash_now.shooting = good ? 12 : dash_now.shooting > 0 ? dash_now.shooting - 1 : 0;
    int now = dash_now.shooting && run.last % shots[gun].turn < shots[gun].on;
    press(FIRE, now && gun != LAUNCHER);
    press(ALT, now && gun == LAUNCHER);
}

static int threat(vec ahead, float cone, vec *at)
{
    float health = 0;
    if (run.gun < 0 || run.last % 30 == 0)
        draw_gun(armed());
    int found = run.gun < 0 ? 0 : danger(ahead, cone, DANGER, at, &health);
    if (found != dash_now.foe || health < dash_now.foe_health - 0.5f) {
        dash_now.foe = found;
        dash_now.foe_health = health;
        dash_now.fires = run.last;
    }
    return run.last - dash_now.fires < 150 ? found : 0;
}

static vec way_on(float done);

static outcome in_the_air(int from)
{
    vec to = track[from + 1].at, way = sub(to, run.at);
    float gap = flat(way), speed = gap / landing_in(way.y);
    if (gap < 1)
        gap = 1;
    speed = speed > AIR_SPEED ? AIR_SPEED : speed;
    if (track[from].act == FALLS && grounded() && run.at.y > track[from].at.y - 40) {
        way = sub(to, track[from].at);
        gap = flat(way) < 1 ? 1 : flat(way);
        speed = track[from].speed > 9 ? track[from].speed : 9;
    }
    steer((vec){way.x / gap * speed, 0, way.z / gap * speed}, track[from].speed > WALK_SPEED);
    gaze(run.handed ? way_on(track[from + 1].away) : on_track(track[from + 1].away + 260, NULL), CALM);
    int flying = run.last - dash_now.flew;
    if (track[from].act == INTO && gap < 100)
        return DONE;
    if (track[from].act == FALLS && run.at.y > track[from].at.y - 40 && track[from + 1].at.y < track[from].at.y - 60)
        return flying > 90 ? STUCK : RUNNING;
    if (flying > 8 && grounded()) {
        run.point = dash_now.seg = dash_now.landed = from + 1;
        dash_now.done = dash_now.best = track[from + 1].away;
        run.progress = run.last;
        dash_now.flew = 0;
        if (gap < 130 && fabsf(way.y) < 100)
            return RUNNING;
        return way.y > 100 ? FELL : STUCK;
    }
    return flying > 400 ? STUCK : RUNNING;
}

#include "steps_round.inc"

static int goes_round(int hangs, vec along)
{
    if (!dash_now.rounds && (hangs == 12 || hangs == 66) && way_round(along, dash_now.around)) {
        dash_now.rounds = 1;
        dash_now.round_by = run.last + 60;
    }
    if (dash_now.rounds && flat(sub(dash_now.around[dash_now.rounds - 1], run.at)) < 25)
        dash_now.rounds = dash_now.rounds == 1 ? 2 : 0;
    if (run.last > dash_now.round_by)
        dash_now.rounds = 0;
    return dash_now.rounds;
}

#include "steps_human.inc"

static outcome dash(void)
{
    vec at = run.at;
    if (dash_now.flew)
        return in_the_air(dash_now.seg);
    follow();
    if (!run.elapsed)
        person.began = dash_now.off;
    run.point = dash_now.seg;
    if (run.handed)
        mend();
    int deed = run.handed && grounded() ? engage(sub(track[dash_now.seg + 1].at, track[dash_now.seg].at), SEES) : NOBODY;
    if (deed == STAYS || (run.handed && grounded() && deed == NOBODY && gather())) {
        run.progress = run.last;
        return RUNNING;
    }
    int seg = dash_now.seg, final = dash_now.last;
    float left = track[final].away - dash_now.done, pace = flat(run.speed);
    if (dash_now.here.y > run.at.y + 170 && dash_now.off < 200 && grounded())
        return FELL;
    if (dash_now.done > dash_now.best + 8) {
        dash_now.best = dash_now.done;
        run.progress = run.last;
        run.phase = 0;
    }
    float ends_in = run.handed ? 36 : 26, ends_at = run.handed ? 7 : 3;
    if (left < (track[final].speed > FLOWS ? pace + 4 : ends_in) && (track[final].speed > FLOWS || pace < ends_at))
        return DONE;
    int leaps = flies(seg) ? seg : flies(seg + 1) ? seg + 1 : -1;
    float left_to_leap = leaps < 0 ? 0 : track[leaps].away - dash_now.done;
    int hops_on = leaps >= 0 && dash_now.landed == seg && track[leaps].away - track[seg].away < 40;
    int hangs = run.handed && run.last - run.progress > 12 && left_to_leap < 45;
    if (leaps >= 0 && grounded() && (hops_on || hangs || left_to_leap < pace * 0.9f + 3)) {
        dash_now.seg = dash_now.jumped = leaps;
        dash_now.flew = run.last;
        press(DUCK, 0);
        if (track[leaps].act != FALLS)
            tap(JUMP);
        return in_the_air(leaps);
    }
    int ahead;
    on_track(dash_now.done + pace * LEAD, &ahead);
    if (ahead >= final)
        ahead = final - 1;
    vec tangent = sub(track[ahead + 1].at, track[ahead].at);
    float length = flat(tangent), share, speed;
    if (length < 1)
        tangent = sub(track[ahead + 1].at, run.at), length = flat(tangent) < 1 ? 1 : flat(tangent);
    share = (dash_now.done + pace * LEAD - track[ahead].away) / (track[ahead + 1].away - track[ahead].away + 0.001f);
    share = share < 0 ? 0 : share > 1 ? 1 : share;
    speed = track[ahead].speed + (track[ahead + 1].speed - track[ahead].speed) * share;
    if (run.handed && speed > STROLLS && !runs(leaps < 0 ? 1e6f : left_to_leap, leaps < 0 ? 0 : track[leaps].speed))
        speed = STROLLS;
    if (left < 400 && track[final].speed <= FLOWS && speed > left * BRAKING)
        speed = left * BRAKING;
    vec off = sub(dash_now.here, run.at);
    vec want = {tangent.x / length * speed + off.x * PULL, 0, tangent.z / length * speed + off.z * PULL};
    float wanted = flat(want), most = speed > 6 ? speed : 6;
    if (dash_now.off > 40)
        most = most * 40 / dash_now.off > 6 ? most * 40 / dash_now.off : 6;
    if (wanted > most)
        want.x *= most / wanted, want.z *= most / wanted;
    float reach = pace * 20 < 330 ? 330 : pace * 20;
    vec eyes = on_track(dash_now.done + reach, NULL);
    eyes.y += HEAD;
    if (run.handed)
        eyes = way_on(dash_now.done);
    int fights = run.handed ? 0 : threat(sub(eyes, run.at), CONE, &at), still = run.last - run.progress;
    int waits = track[seg].waits > track[seg + 1].waits ? track[seg].waits : track[seg + 1].waits;
    press(DUCK, track[seg].act == LOW || track[seg + 1].act == LOW);
    int rounds = goes_round(still - waits, (vec){tangent.x / length, 0, tangent.z / length});
    if (run.handed && !rounds && rejoins(&want, leaps < 0 ? 420 : left_to_leap - 80, still - waits) < 0)
        return ASTRAY;
    if (rounds) {
        vec to = sub(dash_now.around[rounds - 1], run.at);
        float gap = flat(to) < 1 ? 1 : flat(to);
        want = (vec){to.x / gap * ROUND_SPEED, 0, to.z / gap * ROUND_SPEED};
        eyes = (vec){dash_now.around[1].x, dash_now.around[1].y + HEAD, dash_now.around[1].z};
    }
    vec bank = sub(track[seg + 1].at, run.at);
    if (run.handed && still - waits > 12 && bank.y > 60 && flat(bank) < 200) {
        float gap = flat(bank) < 1 ? 1 : flat(bank);
        want = (vec){bank.x / gap * WALK_SPEED, 0, bank.z / gap * WALK_SPEED};
        press(JUMP, run.last % 6 < 3);
    }
    steer(want, speed > WALK_SPEED && !(fights && still > 12));
    if (fights)
        shoot(at, aim_at(fights, at));
    else if (run.handed) {
        if (deed != AIMS)
            gaze(eyes, CALM);
    } else {
        int tries = still - waits;
        press(FIRE, 0);
        if (still >= WAITS_LONG && still < waits - TURNS_BACK)
            glance(still - WAITS_LONG);
        else
            gaze(tries >= 90 && (tries < 124 || tries >= 146) ? outlook(eyes) : eyes, tries < 90 ? CALM : TURNS_TO);
    }
    if (still < waits + 24 || fights || rounds)
        return still > waits + 900 ? STUCK : RUNNING;
    still -= waits;
    static const struct {
        int after, control;
    } tries[] = {{24, USE}, {40, JUMP}, {60, KICK}, {84, USE}, {110, JUMP}, {140, KICK}};
    if (run.phase < (int)NX_COUNT(tries) && still >= tries[run.phase].after) {
        press(RUN, 0);
        tap(tries[run.phase++].control);
    }
    return still > 200 ? STUCK : RUNNING;
}

static outcome ride(void)
{
    vec moved = sub(run.at, run.from), eyes = run.points[0];
    eyes.y = run.at.y + EYE;
    gaze(outlook(eyes), CALM);
    press(FIRE, 0);
    steer((vec){-moved.x * PULL, 0, -moved.z * PULL}, 0);
    if (run.handed && run.elapsed > 30 && fabsf(run.at.y - run.level) < 40 && fabsf(run.speed.y) < 0.5f)
        return DONE;
    if (!run.phase) {
        run.phase = fabsf(moved.y) > 4;
        return run.elapsed > 150 ? STUCK : RUNNING;
    }
    return fabsf(run.at.y - run.level) < 40 && fabsf(run.speed.y) < 6 ? DONE : RUNNING;
}

static outcome soar(void)
{
    vec to = run.points[1], way = sub(to, run.at), out = sub(to, run.points[0]), eyes = to;
    float left = flat(way) + fabsf(way.y);
    if (flat(way) < 120 && fabsf(way.y) < 60 && grounded())
        return DONE;
    run.phase = way.y <= (run.handed && run.phase ? 90 : 10);
    if (!run.phase)
        way = sub(run.points[0], run.at);
    else
        eyes = (vec){to.x + out.x * 3, to.y, to.z + out.z * 3};
    eyes.y += HEAD;
    gaze(eyes, CALM);
    float gap = flat(way) < 1 ? 1 : flat(way), speed = gap * PULL > 12 ? 12 : gap * PULL;
    steer((vec){way.x / gap * speed, 0, way.z / gap * speed}, 0);
    if (left < run.nearest - 8) {
        run.nearest = left;
        run.progress = run.last;
    }
    return run.last - run.progress > 240 ? STUCK : RUNNING;
}

static struct {
    vec at;
    int seen;
} button;

static int pressable(const char *kind)
{
    static const char *const parts[] = {"Switch", "Button", "Activator", "NumPad", "LiftCall", "PathUse"};
    for (size_t i = 0; i < NX_COUNT(parts); ++i)
        if (strstr(kind, parts[i]))
            return 1;
    return 0;
}

static void on_pressed(const nx_used *use)
{
    vec off = {use->start[0] - button.at.x, use->start[1] - button.at.y, use->start[2] - button.at.z};
    button.seen |= flat(off) < 200 && fabsf(off.y) < 200;
}

static outcome push_button(void)
{
    vec to = run.points[0], eye = run.at;
    eye.y += EYE;
    vec way = sub(to, eye);
    float gap = flat(way), away = sqrtf(gap * gap + way.y * way.y), error = gaze(to, KEEN);
    press(FIRE, 0);
    if (!run.elapsed) {
        button.at = to;
        button.seen = 0;
        nx_engine_watch_use(pressable, on_pressed);
    }
    if (button.seen)
        return DONE;
    float close = run.settled > 1 ? 50 : 90, speed = gap > close + 30 ? (gap - close) * BRAKING : run.handed && gap < 45 ? -6 : 0;
    if (run.handed && run.at.y > run.from.y + 60)
        speed = -9;
    steer(gap > 1 ? (vec){way.x / gap * speed, 0, way.z / gap * speed} : (vec){0, 0, 0}, 0);
    if (error < 0.09f && away < 172 && run.elapsed >= 4 && run.last - run.phase >= 14) {
        run.phase = run.last;
        ++run.settled;
        tap(USE);
    }
    return RUNNING;
}

static outcome clear_out(void)
{
    vec at, way = {-sinf(decimal("player.yaw")), 0, -cosf(decimal("player.yaw"))};
    float health = 0;
    if (!run.elapsed)
        dash_now.foe = dash_now.kicked = 0;
    if (!run.elapsed && run.handed)
        memset(person.gave, 0, sizeof person.gave);
    int found = danger(way, PI, SEEN, &at, &health);
    if (run.handed) {
        if (found)
            person.alarm = run.last + 30;
        run.settled = engage((vec){0, 0, 0}, PI) == STAYS ? 0 : run.settled + 1;
        if (run.settled)
            steer((vec){0, 0, 0}, 0);
        return run.settled > 40 ? DONE : RUNNING;
    }
    if (!found) {
        int hears = nearest_foe(&at);
        press(FIRE, 0);
        press(ALT, 0);
        draw_gun(armed());
        steer((vec){0, 0, 0}, 0);
        if (hears)
            gaze(outlook(at), CALM);
        return ++run.settled > (hears ? 70 : 12) ? DONE : RUNNING;
    }
    run.settled = 0;
    if (found != dash_now.foe)
        dash_now.foe_most = health;
    if (found != dash_now.foe || health < dash_now.foe_health - 0.5f) {
        dash_now.foe = found;
        dash_now.foe_health = health;
        dash_now.fires = run.last;
    }
    if (run.last - dash_now.fires > 240)
        return STUCK;
    vec to = sub(at, run.at);
    float gap = flat(to) < 1 ? 1 : flat(to), most = dash_now.foe_most;
    int rockets = most > 700 && gap > (run.gun == LAUNCHER ? 400 : 550) && loaded(LAUNCHER);
    draw_gun(rockets ? LAUNCHER : armed());
    if (rockets)
        at.y -= ROCKET_LOW;
    shoot(at, aim_at(found, at));
    float nearer = most > 4000 ? 750 : most > 700 ? 450 : 260, inward = gap > nearer * 1.5f ? 13 : gap < nearer ? -14 : 0;
    float side = (run.last / 50) % 2 ? 7 : -7;
    if (armed() < 0) {
        side = 0;
        inward = gap > KICKS_FROM - 40 ? 14 : 0;
        if (gap < KICKS_FROM && run.last - dash_now.kicked > 33) {
            dash_now.kicked = run.last;
            tap(KICK);
        }
    }
    vec ahead = {to.x / gap, 0, to.z / gap};
    vec want = {ahead.x * inward - ahead.z * side, 0, ahead.z * inward + ahead.x * side};
    vec aside = {-ahead.z * side, 0, ahead.x * side}, other = {-aside.x, 0, -aside.z};
    steer(firm(want) ? want : firm(aside) ? aside : firm(other) ? other : (vec){0, 0, 0}, 0);
    return RUNNING;
}

static void look_round(void)
{
    float yaw = decimal("player.yaw");
    int back = run.elapsed >= run.limit - TURNS_BACK;
    vec at;
    if (run.handed) {
        int deed = engage((vec){0, 0, 0}, PI);
        if (deed != STAYS)
            steer((vec){0, 0, 0}, 0);
        if (deed == NOBODY)
            waits_about();
        return;
    }
    if (!run.elapsed)
        view.first = yaw;
    int foe_now = back ? 0 : threat((vec){-sinf(yaw), 0, -cosf(yaw)}, PI, &at);
    if (foe_now) {
        shoot(at, aim_at(foe_now, at));
        return;
    }
    press(FIRE, 0);
    press(ALT, 0);
    if (back)
        gaze(sideways(view.first, VIEW), TURNS_TO);
    else
        glance(run.elapsed);
}

static int read_track(char **line)
{
    float run_points = 0, speed, act;
    int n = 0;
    vec p;
    if (!value(line, &run_points) || run_points < 2 || run_points > TRACK_MAX)
        return 0;
    while (n < TRACK_MAX && value(line, &p.x) && value(line, &p.y) && value(line, &p.z)) {
        speed = act = 0;
        if (n < (int)run_points && (!value(line, &speed) || !value(line, &act)))
            return 0;
        vec way = n ? sub(p, track[n - 1].at) : (vec){0, 0, 0};
        track[n] = (track_point){p, speed / 10, n ? track[n - 1].away + sqrtf(flat(way) * flat(way) + way.y * way.y) : 0, (int)act, 0};
        if (act >= 10)
            track[n].act = ALONG, track[n].waits = (int)act * 10;
        ++n;
    }
    dash_now.all = n;
    dash_now.last = (int)run_points - 1;
    dash_now.seg = dash_now.flew = dash_now.rounds = 0;
    dash_now.jumped = dash_now.landed = -1;
    dash_now.done = dash_now.best = 0;
    return n >= (int)run_points;
}
