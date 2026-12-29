#define SEES 0.80f
#define LEASH 260.0f
#define GIVES_UP 260
#define REACHES 520.0f
#define HURTS 75.0f
#define KIT 10

static struct {
    vec goal, from, spot, aside;
    int chosen, runs, turned, seen;
    int foe, noticed, since, alarm, drawn, until, held, next, item, item_since, aside_until, mends, beaten, had;
    int gave[16], gaves, took[16], tooks;
    float hurt, foe_health, foe_most, side, inward, began;
} person;

static int one_of(const int *list, int id)
{
    for (int i = 0; i < 16; ++i)
        if (list[i] == id)
            return 1;
    return 0;
}

static int is_shunned(vec at)
{
    for (int i = 0; i < run.shuns; ++i) {
        const vec *box = run.shunned[i];
        if (at.x > box[0].x && at.x < box[1].x && at.y > box[0].y - 60 && at.y < box[1].y && at.z > box[0].z && at.z < box[1].z)
            return 1;
    }
    return 0;
}

static int safe(vec way)
{
    float gap = flat(way) < 0.1f ? 0.1f : flat(way);
    return firm(way) && !is_shunned((vec){run.at.x + way.x / gap * AHEAD_FIRM, run.at.y, run.at.z + way.z / gap * AHEAD_FIRM});
}

static int gave_up(int id) { return one_of(person.gave, id); }

static vec open_view(vec to)
{
    static const float far_off[] = {220, 350, 600, 900, 1300};
    vec way = sub(to, run.at);
    float yaw = atan2f(-way.x, -way.z), rise = (way.y - EYE) / (flat(way) < 60 ? 60 : flat(way)), best = 0, by = 0, reach = flat(way);
    for (int i = 0; i < 27 && (i < 17 || best <= 0); ++i) {
        float off = (float)((i + 1) / 2) * (i % 2 ? 0.12f : -0.12f), deep = 0;
        for (int k = 0; k < (int)NX_COUNT(far_off); ++k) {
            vec at = sideways(yaw + off, far_off[k]);
            at.y += rise * far_off[k];
            if (!clear_view(at))
                break;
            deep = far_off[k];
        }
        float good = deep - fabsf(off) * (i < 17 ? 500.0f : 200.0f);
        if (good > best) {
            best = good;
            by = off;
            reach = deep;
        }
    }
    vec at = sideways(yaw + by, reach);
    at.y += rise * reach;
    return by != 0 ? at : to;
}

static void looks_ahead(void)
{
    if (run.last - person.chosen > 45 || !visible(person.goal)) {
        person.goal = open_view(sideways(decimal("player.yaw"), 600));
        person.chosen = run.last;
    }
    gaze(person.goal, CALM);
}

static void waits_about(void)
{
    if (!run.elapsed || run.last - person.chosen > 130) {
        float by = run.elapsed ? nx_hand_any(&hand, 0.7f, 1.3f) * (nx_hand_any(&hand, 0, 1) < 0.5f ? -1 : 1) : 0;
        person.goal = open_view(sideways(decimal("player.yaw") + by, 600));
        person.chosen = run.last;
    }
    gaze(person.goal, CALM);
}

static float apart(vec a, vec b)
{
    return flat(a) < 1 || flat(b) < 1 ? 0 : fabsf(wrapped(atan2f(-a.x, -a.z) - atan2f(-b.x, -b.z)));
}

static vec way_on(float done)
{
    vec best = on_track(done + 200, NULL), to = sub(person.goal, run.at), along = sub(on_track(done + 160, NULL), on_track(done, NULL));
    int keep = flat(to) > 260 && apart(to, along) < 0.75f && visible(person.goal);
    if ((keep && run.last % 4) || (run.last - person.chosen < 14 && flat(to) > 60 && apart(to, along) < 1.3f))
        return person.goal;
    for (float reach = 1300; reach > 200; reach -= 100) {
        vec at = on_track(done + reach, NULL);
        if (apart(sub(at, run.at), along) < 0.8f && visible((vec){at.x, at.y + HEAD, at.z})) {
            best = at;
            break;
        }
    }
    best.y += HEAD;
    if (!keep || (apart(sub(best, run.at), to) > 0.3f && run.last - person.chosen > 25)) {
        person.goal = open_view(best);
        person.chosen = run.last;
    }
    return person.goal;
}

static int passes(vec from, vec to)
{
    vec way = sub(to, from);
    float gap = flat(way) < 1 ? 1 : flat(way);
    for (int side = -1; side <= 1; ++side) {
        float x = -way.z / gap * 30 * (float)side, z = way.x / gap * 30 * (float)side;
        if (!(sight_of((vec){from.x + x, from.y + 50, from.z + z}, (vec){to.x + x, to.y + 50, to.z + z}) & 1))
            return 0;
    }
    return 1;
}

static int walks_to(vec to, vec *want)
{
    vec way = sub(to, run.at);
    float gap = flat(way);
    if (gap < 20 || fabsf(way.y) > 60 || !passes(run.at, to) || !firm(way))
        return 0;
    *want = (vec){way.x / gap * STROLLS, 0, way.z / gap * STROLLS};
    return 1;
}

static int rejoins(vec *want, float most, int still)
{
    if (dash_now.off < 60 && still < 20)
        return 0;
    for (float reach = most < 420 ? most : 420; reach > 0; reach -= 60)
        if (walks_to(on_track(dash_now.done + reach, NULL), want))
            return 1;
    if (dash_now.off > 120 && dash_now.off > person.began + 60 && grounded())
        return -1;
    if (run.last < person.aside_until && walks_to(person.aside, want))
        return 1;
    vec home = sub(on_track(dash_now.done + 100, NULL), run.at);
    float yaw = atan2f(-home.x, -home.z);
    for (int i = 0; i < 10; ++i) {
        vec by = sideways(yaw + (float)(i / 2 + 1) * (i % 2 ? 0.5f : -0.5f), 170), way;
        by.y = run.at.y;
        if (!walks_to(by, &way))
            continue;
        for (float reach = 0; reach <= 360 && reach <= most; reach += 90) {
            vec to = on_track(dash_now.done + reach, NULL);
            if (fabsf(to.y - by.y) > 60 || !passes(by, to))
                continue;
            person.aside = by;
            person.aside_until = run.last + 30;
            *want = way;
            return 1;
        }
    }
    return 0;
}

static int runs(float left_to_leap, float leaps_at)
{
    if (leaps_at > WALK_SPEED && left_to_leap < 600)
        return 1;
    vec at;
    float health;
    int open = flat(sub(person.goal, run.at)) > 700;
    if (run.last - person.turned > 50 && person.runs != (open && !danger((vec){0, 0, -1}, PI, 1500, &at, &health))) {
        person.runs = !person.runs;
        person.turned = run.last;
    }
    return person.runs;
}

static void pick_gun(float gap)
{
    static const int near_by[] = {1, 0, 2, 3}, far_off[] = {0, 2, 1, 3};
    int in_hand = number("player.ammo", -4), now = -1, best = -1;
    for (int i = 0; i < KEYS - GUNS; ++i)
        if (guns[i].id == in_hand)
            now = i;
    if (person.foe_most > 700 && gap > (now == LAUNCHER ? 400 : 550) && loaded(LAUNCHER))
        best = LAUNCHER;
    for (int i = 0; i < 4 && best < 0; ++i) {
        int gun = (gap < (now == 1 ? 800 : REACHES) ? near_by : far_off)[i];
        if (loaded(gun))
            best = gun;
    }
    run.gun = best;
    if (best < 0 || best == now || run.last - person.drawn < (now >= 0 && loaded(now) ? 200 : 30))
        return;
    person.drawn = run.last;
    person.next = run.last + 30;
    tap(GUNS + best);
}

static void trigger(float error, float gap, float health)
{
    static const struct {
        int on, more, rests, longer;
    } fires[KEYS - GUNS] = {{16, 26, 8, 16}, {5, 3, 24, 16}, {5, 3, 16, 12}, {20, 30, 6, 14}, {5, 3, 48, 24}};
    int gun = run.gun < 0 ? 0 : run.gun, two = gun == 1 && gap < 380 && health > 70 && number("player.loaded", 0) > 1;
    float wide = atan2f(gun == LAUNCHER ? 90 : 40, gap < 60 ? 60 : gap) + 0.012f;
    if (run.last < person.held && error < wide * 3)
        return;
    press(FIRE, 0);
    press(ALT, 0);
    if (run.last < person.next || error > wide)
        return;
    person.held = run.last + fires[gun].on + (int)nx_hand_any(&hand, 0, (float)fires[gun].more);
    person.next = person.held + fires[gun].rests + (int)nx_hand_any(&hand, 0, (float)fires[gun].longer);
    press(two || gun == LAUNCHER ? ALT : FIRE, 1);
}

static void lower_gun(void)
{
    press(FIRE, 0);
    press(ALT, 0);
    person.held = 0;
}

static void moves_about(vec to, float gap)
{
    float nearer = person.foe_most > 4000 ? 750 : person.foe_most > 700 ? 450 : 230, farther = nearer * 2;
    vec ahead = {to.x / gap, 0, to.z / gap}, home = sub(person.from, run.at);
    if (armed() < 0) {
        if (gap < KICKS_FROM && run.last - dash_now.kicked > 33) {
            dash_now.kicked = run.last;
            tap(KICK);
        }
        steer(gap > KICKS_FROM - 40 && safe(ahead) ? (vec){ahead.x * STROLLS, 0, ahead.z * STROLLS} : (vec){0, 0, 0}, 0);
        return;
    }
    if (run.last >= person.until || (gap < nearer && person.inward >= 0) || (gap > farther && person.inward <= 0)) {
        float side = nx_hand_any(&hand, 0, 1);
        person.until = run.last + (int)nx_hand_any(&hand, 32, 85);
        person.side = side < 0.42f ? 1 : side < 0.84f ? -1 : 0;
        person.inward = gap < nearer ? -1 : gap > farther ? 1 : 0;
    }
    vec want = {ahead.x * person.inward - ahead.z * person.side, 0, ahead.z * person.inward + ahead.x * person.side};
    if (flat(home) > LEASH)
        want = home;
    if (flat(want) > 0.1f && !safe(want)) {
        person.side = -person.side;
        want = (vec){-ahead.z * person.side, 0, ahead.x * person.side};
        if (flat(want) < 0.1f || !safe(want))
            want = (vec){0, 0, 0};
    }
    float size = flat(want) < 0.1f ? 1 : flat(want);
    steer((vec){want.x / size * STROLLS, 0, want.z / size * STROLLS}, 0);
}

enum { NOBODY, AIMS, STAYS };

static int gather(void);

static void mend(void)
{
    if (number("player.ammo", -4) == KIT && run.last - person.drawn > 60)
        pick_gun(REACHES);
    if (run.health >= HURTS || run.last < person.mends || number("player.guns", KIT) <= 0)
        return;
    person.mends = run.last + 120;
    tap(HEAL);
}

static int has_enough(float health)
{
    static const float hurts[KEYS - GUNS] = {28, 110, 15, 28, 150};
    float all_of_it = 0;
    for (int i = 0; i < KEYS - GUNS; ++i)
        if (loaded(i))
            all_of_it += hurts[i] * 0.8f * (float)(number("player.ammo", guns[i].id) + number("player.loaded", guns[i].loaded));
    return all_of_it >= health;
}

static int engage(vec along, float cone)
{
    float yaw = decimal("player.yaw"), health = 0;
    vec at;
    if (run.hurt > person.hurt + 0.5f)
        person.alarm = run.last + 90;
    person.hurt = run.hurt;
    int found = danger((vec){-sinf(yaw), 0, -cosf(yaw)}, run.last < person.alarm ? PI : cone, armed() < 0 ? 450 : loaded(0) || loaded(2) || run.last < person.alarm ? 1500 : 1000, &at, &health);
    if (found)
        person.spot = at, person.seen = run.last;
    else if (run.last - person.seen < 50 && run.last > person.noticed && fabsf(wrapped(atan2f(run.at.x - person.spot.x, run.at.z - person.spot.z) - yaw)) < 1 && visible(person.spot)) {
        lower_gun();
        if (gather())
            return STAYS;
        gaze(person.spot, CALM);
        return AIMS;
    }
    if (found != person.foe) {
        person.foe = dash_now.foe = found;
        person.foe_most = person.foe_health = health;
        person.noticed = person.since = run.last + (int)nx_hand_any(&hand, 12, 23);
        person.from = run.at;
        person.until = 0;
        person.beaten = found && flat(along) > 0 && health > 700 && !has_enough(health);
    }
    if (!found || run.last < person.noticed) {
        lower_gun();
        return NOBODY;
    }
    if (health < person.foe_health - 0.5f)
        person.foe_health = health, person.since = run.last;
    if (run.last - person.since > GIVES_UP || (person.foe_most > 700 && armed() < 0)) {
        person.gave[person.gaves++ % 16] = found;
        return NOBODY;
    }
    vec to = sub(at, run.at);
    float gap = flat(to) < 1 ? 1 : flat(to);
    int ahead = (along.x * to.x + along.z * to.z) / gap > 0.5f;
    if (person.beaten && !ahead) {
        person.gave[person.gaves++ % 16] = found;
        lower_gun();
        return NOBODY;
    }
    pick_gun(gap);
    if (run.gun == LAUNCHER)
        at.y -= ROCKET_LOW;
    float error = aim_at(found, at);
    if (run.gun >= 0)
        trigger(error, gap, health);
    if (person.beaten || (gap > REACHES && ahead))
        return AIMS;
    press(DUCK, 0);
    moves_about(to, gap);
    return STAYS;
}

static int stands_and_fights(void)
{
    vec back = sub(run.from, run.at), want = {0, 0, 0};
    if (grounded() && engage((vec){0, 0, 0}, SEES) == STAYS) {
        run.limit += run.limit < 1500;
        return 1;
    }
    if (grounded() && flat(back) > 25)
        walks_to(run.from, &want);
    steer(want, 0);
    return 0;
}

static int rounds_of(int gun)
{
    return gun < 0 ? 0 : number("player.ammo", guns[gun].id) + number("player.loaded", guns[gun].loaded);
}

static outcome shoot_through(void)
{
    vec to = run.points[0], way = sub(to, run.at);
    if (run.at.y < to.y - 90 || !grounded()) {
        lower_gun();
        looks_ahead();
        return run.at.y < to.y - 90 ? DONE : RUNNING;
    }
    if (stands_and_fights())
        return RUNNING;
    float gap = flat(way) < 1 ? 1 : flat(way);
    if (run.phase) {
        lower_gun();
        steer(gap > 12 ? (vec){way.x / gap * STROLLS, 0, way.z / gap * STROLLS} : (vec){0, 0, 0}, 0);
        turn_by_hand(gap > 25 ? atan2f(-way.x, -way.z) : decimal("player.yaw"), -0.2f, NX_HAND_LOOK, 0.1f);
        if (run.last > person.next + 70)
            run.phase = 0;
        return RUNNING;
    }
    person.foe_most = 0;
    if (!run.settled || run.gun < 0) {
        pick_gun(200);
        person.had = rounds_of(run.gun);
        run.settled = 1;
    }
    turn_by_hand(gap > 25 ? atan2f(-way.x, -way.z) : decimal("player.yaw"), atan2f(way.y - EYE, gap), NX_HAND_AIM, 0.05f);
    press(FIRE, off_by(to) < 0.25f);
    if (rounds_of(run.gun) < person.had) {
        run.phase = 1;
        run.settled = 0;
        person.next = run.last + 20;
    }
    return RUNNING;
}

static float worth(const char *kind)
{
    static const struct {
        const char *gun, *rounds;
        int id, few;
    } kinds[] = {{"gun_pistol", "ammo_pistol", 2, 40}, {"gun_shotgun", "ammo_shell", 1, 24}, {"gun_subgun", "ammo_mach", 0, 90}, {"gun_launcher", "ammo_grenade", LAUNCHER, 6}};
    for (size_t i = 0; i < NX_COUNT(kinds); ++i) {
        int is_gun = !strncmp(kind, kinds[i].gun, strlen(kinds[i].gun)), id = kinds[i].id;
        if (!is_gun && strncmp(kind, kinds[i].rounds, strlen(kinds[i].rounds)))
            continue;
        if (number("player.guns", guns[id].id) <= 0)
            return is_gun ? 1000 : 0;
        return number("player.ammo", guns[id].id) + number("player.loaded", guns[id].loaded) < kinds[i].few ? 500 : 0;
    }
    if (!strcmp(kind, "item_healthkit") && number("player.guns", KIT) <= 0)
        return run.health < HURTS ? 700 : 300;
    if (!strncmp(kind, "item_h", 6) || !strcmp(kind, "item_chocbar"))
        return run.health < HURTS ? 600 : 0;
    return !strncmp(kind, "armor_", 6) && decimal("player.armour") < 50 ? 450 : 0;
}

static int gather(void)
{
    size_t n = nx.api.find(nx.api.ctx, "*", all, NX_COUNT(all));
    float best = 1000, p[3];
    vec to = run.at;
    int found = 0;
    for (size_t i = 0; i < n; ++i) {
        const char *kind = nx.api.ent_kind(nx.api.ctx, all[i].index);
        float most = kind ? worth(kind) : 0;
        nx_pose pose;
        if (!(most > 0) || one_of(person.took, (int)all[i].index) || !nx.api.ent_pos(nx.api.ctx, all[i].index, p) ||
            (nx_engine_pose(all[i], &pose) && !pose.shown))
            continue;
        vec at = {p[0], p[1], p[2]};
        float gap = flat(sub(at, run.at));
        if (gap >= best || gap > most || fabsf(at.y - run.at.y) > 60 || is_shunned(at) || !visible((vec){at.x, at.y + 30, at.z}) || !firm(sub(at, run.at)))
            continue;
        best = gap;
        to = at;
        found = (int)all[i].index;
    }
    if (found != person.item)
        person.item = found, person.item_since = run.last;
    if (!found)
        return 0;
    if (best < 30 || run.last - person.item_since > 180) {
        person.took[person.tooks++ % 16] = found;
        return 0;
    }
    vec way = sub(to, run.at);
    turn_by_hand(atan2f(-way.x, -way.z), atan2f(HEAD / 2 - EYE, best < 200 ? 200 : best), NX_HAND_LOOK, 0.12f);
    steer((vec){way.x / best * STROLLS, 0, way.z / best * STROLLS}, 0);
    return 1;
}
