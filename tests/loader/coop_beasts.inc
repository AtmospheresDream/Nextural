#include "mod_coop_beasts.h"

enum { STEPS = 700, LETTERS = 6000, CAST = 8 };

typedef struct {
    nx_pose pose;
    nx_look look;
    int held, ended, laid, hidden;
} creature;

static creature creatures[WORLD];
static nx_beast_watch eyes;
static struct {
    int end[NX_BEAST_LOST + 1], fired, played, bled, struck, hurt_me, made, laid, logged;
    int asked, cancel, deaths;
    float damage, my_damage, push;
    uint32_t who;
    char sound[33], shot[33];
} did;

void nx_log(const char *fmt, ...)
{
    va_list ap;
    va_start(ap, fmt);
    int n = vsnprintf(logged, sizeof logged, fmt, ap);
    va_end(ap);
    assert(n > 0 && (size_t)n < sizeof logged && !strstr(logged, "Host") && !strstr(logged, "nan"));
    ++did.logged;
}

static int beastly(const char *kind)
{
    static const char *const kinds[] = {"xBrute", "xWasp", "xJelly", "xSkullBot", "xFemBrute", "xUnheardOf"};
    for (size_t i = 0; i < NX_COUNT(kinds); ++i)
        if (!strcmp(kind, kinds[i]))
            return 1;
    return 0;
}
int nx_engine_is_beast(const char *kind) { return beastly(kind); }
void nx_engine_beast_watch(const nx_beast_watch *w) { eyes = w ? *w : (nx_beast_watch){0}; }
size_t nx_engine_beasts(nx_game_ent *out, size_t cap)
{
    size_t n = 0;
    for (int i = 1; i < WORLD; ++i)
        if (world[i].live && beastly(world[i].a.kind) && n < cap)
            out[n++] = world[i].a.ent;
    return n;
}
static creature *creature_at(nx_game_ent e) { return at(e) && beastly(at(e)->a.kind) ? &creatures[e.index] : NULL; }
int nx_engine_pose(nx_game_ent e, nx_pose *p)
{
    creature *c = creature_at(e);
    if (!c)
        return 0;
    memcpy(p, &c->pose, sizeof *p);
    memcpy(p->pos, world[e.index].a.pos, sizeof p->pos);
    memcpy(p->place, p->pos, sizeof p->place);
    p->hp = world[e.index].a.hp;
    p->target = world[e.index].a.target;
    p->shown = !c->hidden;
    return 1;
}
int nx_engine_pose_set(nx_game_ent e, const nx_pose *p)
{
    creature *c = creature_at(e);
    if (!c)
        return 0;
    for (int i = 0; i < 3; ++i)
        assert(isfinite(p->pos[i]) && isfinite(p->aim[i]) && isfinite(p->parts[i]) && isfinite(p->row[i]));
    assert(isfinite(p->turn) && isfinite(p->pitch) && isfinite(p->frame) && isfinite(p->hp) && p->hp <= 1e7f);
    memcpy(&c->pose, p, sizeof *p);
    memcpy(world[e.index].a.pos, p->pos, sizeof p->pos);
    world[e.index].a.hp = p->hp;
    world[e.index].a.target = p->target;
    c->hidden = !p->shown;
    c->held = 1;
    c->ended = 0;
    return 1;
}
int nx_engine_look(nx_game_ent e, nx_look *l, int write)
{
    creature *c = creature_at(e);
    if (!c)
        return 0;
    memcpy(write ? &c->look : l, write ? l : &c->look, sizeof *l);
    return 1;
}
int nx_engine_hold(nx_game_ent e, int hide)
{
    creature *c = creature_at(e);
    if (!c)
        return 0;
    c->held = 1;
    c->hidden = hide ? hide > 0 : c->hidden;
    return 1;
}
int nx_engine_move(nx_game_ent e, const float pos[3], float rise)
{
    creature *c = creature_at(e);
    if (!c || !isfinite(rise))
        return 0;
    memcpy(world[e.index].a.pos, pos, 3 * sizeof *pos);
    return 1;
}
int nx_engine_let_go(nx_game_ent e, int asleep)
{
    creature *c = creature_at(e);
    (void)asleep;
    if (!c)
        return 0;
    c->held = 0;
    return 1;
}
static int end_beast(nx_game_ent e, int how, uint32_t who, int quiet)
{
    creature *c = creature_at(e);
    (void)who;
    assert(how >= NX_BEAST_FALL && how <= NX_BEAST_LOST);
    if (!c)
        return 0;
    assert(!c->ended || how != NX_BEAST_FALL);
    if (!quiet && how <= NX_BEAST_BLOWN)
        ++did.deaths;
    ++did.end[how];
    c->ended = how;
    c->held = 0;
    c->pose.state = STATE_LYING;
    world[e.index].a.hp = 0;
    world[e.index].live = how == NX_BEAST_FALL;
    return 1;
}
int nx_engine_beast_end(nx_game_ent e, int how, uint32_t who)
{
    return end_beast(e, how, who, 0);
}
int nx_engine_beast_lay(nx_game_ent e)
{
    ++did.laid;
    return end_beast(e, NX_BEAST_FALL, 0, 1);
}
int nx_engine_beast_hurt(nx_game_ent e, float damage, uint32_t who, int part)
{
    if (!creature_at(e))
        return 0;
    assert(damage > 0 && damage <= 10000 && part >= -1 && part <= 1000);
    ++did.asked;
    if (did.cancel)
        return 0;
    ++did.struck;
    did.damage = damage;
    did.who = who;
    if (eyes.hurt)
        eyes.hurt(e, damage, who, part);
    world[e.index].a.hp -= damage;
    if (world[e.index].a.hp <= 0)
        creatures[e.index].pose.state = STATE_DYING;
    return 1;
}
int nx_engine_beast_bleed(nx_game_ent e, float damage, uint32_t who, int silent)
{
    (void)who, (void)silent;
    assert(creature_at(e) && damage > 0);
    ++did.bled;
    return 1;
}
int nx_engine_beast_make(const char *kind, const nx_pose *p, nx_game_ent *out)
{
    float ori[3] = {0};
    if (!beastly(kind) || !strcmp(kind, "xUnheardOf"))
        return 0;
    assert(spawn(NULL, kind, p->pos, ori, out));
    creatures[out->index] = (creature){0};
    ++did.made;
    return nx_engine_pose_set(*out, p);
}
int nx_engine_fire(nx_game_ent e, const nx_shot *s, nx_game_ent *made)
{
    assert(creature_at(e) && s->owner == e.index && isfinite(s->speed[0]) && isfinite(s->damage) && s->life <= 600);
    *made = flies ? world[put(SHOWN, s->pos[0], s->life)].a.ent : (nx_game_ent){0};
    strcpy(did.shot, s->kind);
    ++did.fired;
    return 1;
}
int nx_engine_play(nx_game_ent e, const char *name, float volume)
{
    assert(creature_at(e) && isfinite(volume));
    strcpy(did.sound, name);
    ++did.played;
    return 1;
}
int nx_engine_player_hurt(float damage, uint32_t who, const float push[3])
{
    ++did.hurt_me;
    did.my_damage += damage;
    did.push += push[0];
    did.who = who;
    return 1;
}
int nx_engine_retarget(nx_game_ent e, uint32_t target)
{
    if (!creature_at(e))
        return 0;
    world[e.index].a.target = target;
    return 1;
}

typedef struct {
    int after, lost;
    letter l;
} sent_letter;
typedef struct {
    float pos[3], turn, hp, row;
    int live;
} moment;
typedef struct {
    int late, lose, gap;
} line;
static sent_letter *route;
static int nroute;
static line way;
static moment truth[STEPS][CAST];

static uint32_t beast(const char *kind, float x, float hp)
{
    uint32_t i = put(kind, x, hp);
    if (!strcmp(kind, "xBrute") && x >= 500 && x <= 1700 && fmodf(x - 500, 300) == 0) {
        placements.at[i].seen = 0;
        placements.at[i].ent.gen = 0;
        place_at(2000 + (unsigned)(x - 500) / 300, i);
    } else if (!strcmp(kind, "xJelly")) {
        placements.at[i].ent.gen = 0;
        place_at(2020, i);
    }
    creatures[i] = (creature){.pose = {.row = {30, 50, 0.15f}, .frame = 30, .shown = 1}, .look = {hp, 1, {1, 1, 1}}};
    return i;
}

static void aim_text(letter *l)
{
    for (int i = 0; i < l->n; ++i)
        if (l->v[i].str)
            l->v[i].str = l->blob;
}

static int broken(int step)
{
    static const int from[] = {219, 299, 349, 499, 620};
    for (size_t i = 0; i < NX_COUNT(from); ++i)
        if (step >= from[i] && step < from[i] + way.gap)
            return from[i] + way.gap - step;
    return 0;
}

static int drops(void)
{
    static uint32_t rolls = 7;
    rolls = rolls * 1103515245 + 12345;
    return (rolls >> 16 & 1023) < (unsigned)way.lose * 10;
}

static int arrived(int step, uint16_t number)
{
    uint16_t is;
    for (int i = nroute; i--;) {
        const sent_letter *r = &route[i];
        memcpy(&is, r->l.blob + 8, 2);
        if (r->l.msg == BEASTS && is == number)
            return !r->lost && r->after + way.late / 16 <= step;
    }
    return 0;
}

static void confirm(int step)
{
    uint16_t newest;
    uint32_t bits = 0;
    int i = nroute;
    while (i-- && (route[i].l.msg != BEASTS || route[i].lost || route[i].after + way.late / 16 > step))
        ;
    if (i < 0 || step % 2 || broken(step) || drops())
        return;
    memcpy(&newest, route[i].l.blob + 8, 2);
    for (int k = 0; k < 32; ++k)
        bits |= (uint32_t)arrived(step, (uint16_t)(newest - 1 - k)) << k;
    nx_net_value v[4] = {{.num = bits}, {.num = people[JOINER].load}, {.num = newest}, {.num = coop.round}};
    nx_coop_message(JOINER, HEARD, v, 4);
}

static int confirmed(int step)
{
    int n = 0;
    for (int i = 0; i < nmail; ++i) {
        if (mail[i].msg != HEARD)
            continue;
        uint32_t bits = (uint32_t)mail[i].v[0].num;
        uint16_t newest = (uint16_t)mail[i].v[2].num;
        assert(arrived(step, newest) && mail[i].v[3].num == coop.round);
        for (int k = 0; k < 32; ++k)
            assert(!(bits >> k & 1) || arrived(step, (uint16_t)(newest - 1 - k)));
        ++n;
    }
    nmail = 0;
    return n;
}

static void collect(int step)
{
    for (int i = 0; i < nmail; ++i) {
        const letter *l = &mail[i];
        if (l->to != JOINER && l->to != NX_NET_TO_ALL)
            continue;
        assert(nroute < LETTERS);
        int reliable = l->msg == MEET || l->msg == READY || l->msg == GONE || l->msg == TOUCH;
        route[nroute] = (sent_letter){step + (reliable ? broken(step) : 0), !reliable && (broken(step) || drops()), *l};
        aim_text(&route[nroute++].l);
    }
    nmail = 0;
}

static float circle(int step, int part) { return part ? 300 * sinf((float)step * 0.02f) : 800 + 300 * cosf((float)step * 0.02f); }

static void play_host(const letter *hello, line on)
{
    static const nx_shot shot = {.kind = "xBruteBull", .speed = {28, 0, 1}, .rotation = {0, 0, 0, 1}, .damage = 31,
                                 .life = 300, .target = 1};
    uint32_t cast[CAST];
    int n = 6;
    way = on;
    begin(HOST);
    for (int i = 0; i < 5; ++i)
        cast[i] = beast("xBrute", 500 + 300 * (float)i, 60);
    cast[5] = beast("xJelly", 2500, 60);
    creatures[cast[5]].pose.state = STATE_DORMANT;
    creatures[cast[5]].pose.asleep = 1;
    nmail = nroute = 0;
    for (int step = 0; step < STEPS; ++step) {
        nx_shot s = shot;
        thing *walks = &world[cast[0]];
        walks->a.pos[0] = circle(step, 0);
        walks->a.pos[2] = circle(step, 1);
        creatures[cast[0]].pose.turn = remainderf((float)step * 0.02f, 6.2831853f);
        if (step == 150) {
            cast[n] = beast("xWasp", 700, 20);
            placements.at[cast[n]].ent.gen = 0;
            eyes.born(world[cast[n]].a.ent);
            cast[n + 1] = beast("xUnheardOf", 900, 20);
            placements.at[cast[n + 1]].ent.gen = 0;
            eyes.born(world[cast[n + 1]].a.ent);
            n += 2;
        }
        if (step >= 100 && step < 200 && step % 10 == 0) {
            s.owner = cast[1];
            memcpy(s.pos, world[cast[1]].a.pos, sizeof s.pos);
            assert(!eyes.shot(&s));
            eyes.sound((nx_game_ent){0}, "brute_fire", s.pos, 1);
        }
        if (step > 400 && step <= 420)
            world[cast[6]].a.pos[0] += 88;
        if (step == 225) {
            walks->a.hp = 35;
            creatures[cast[0]].pose.row[0] = 40;
        }
        if (step == 220) {
            eyes.hurt(world[cast[2]].a.ent, 70, 1, -1);
            world[cast[2]].a.hp = -10;
            creatures[cast[2]].pose.state = STATE_DYING;
        }
        if (step == 260)
            creatures[cast[2]].pose.state = STATE_LYING;
        if (step > 220 && step < 280)
            world[cast[2]].a.pos[2] += 1;
        if (step == 450)
            creatures[cast[2]].pose.state = STATE_RISING;
        if (step == 500) {
            creatures[cast[2]].pose.state = 0;
            world[cast[2]].a.hp = 60;
        }
        if (step == 300) {
            eyes.kill(world[cast[3]].a.ent, 1);
            world[cast[3]].live = 0;
        }
        if (step == 350)
            world[cast[4]].live = 0;
        if (step == 400) {
            coop_touched(JOINER, 12, cast[0]);
            coop_pushed(JOINER, 3, 0, 0);
        }
        if (step % 2 == 0)
            deliver(hello, 1);
        confirm(step);
        for (int i = 0; i < n; ++i) {
            const thing *t = &world[cast[i]];
            truth[step][i] = (moment){{t->a.pos[0], t->a.pos[1], t->a.pos[2]}, creatures[cast[i]].pose.turn, t->a.hp,
                                      creatures[cast[i]].pose.row[0], t->live};
        }
        run(1);
        collect(step);
    }
    assert(nroute > 300);
}

static int first_of(const char *kind)
{
    int i = 1;
    while (i < WORLD - 1 && !(world[i].live && !strcmp(world[i].a.kind, kind)))
        ++i;
    return i;
}

static void see_it(int swap)
{
    int late = way.late, lose = way.lose, told = 0;
    static uint8_t gone_by[LETTERS];
    uint32_t cast[5], unborn = 0, others = 0;
    int lost = 0, unsure = 0;
    unsigned load;
    double worst = 0;
    begin(JOINER);
    memset(&did, 0, sizeof did);
    memset(gone_by, 0, sizeof gone_by);
    if (swap)
        beast("xSkullBot", 1200, 20);
    for (int i = 0; i < 5; ++i)
        cast[i] = beast("xBrute", 500 + 300 * (float)i, 60);
    creatures[cast[0]].look.hp_max = 13;
    if (!swap)
        beast("xSkullBot", 1200, 20);
    beast("xJelly", 2500, 60);
    nmail = 0;
    run(4);
    load = told_by(last(PEOPLE), JOINER).load;
    double shift = 0;
    for (int step = 0; step < STEPS + 40; ++step) {
        for (int i = 0; i < nroute; ++i) {
            sent_letter *r = &route[i];
            if (gone_by[i] || r->after + late / 16 > step)
                continue;
            gone_by[i] = 1;
            if (r->after == step - late / 16 && r->l.msg == BEASTS && !shift) {
                uint16_t stamp;
                memcpy(&stamp, r->l.blob + 10, 2);
                shift = stamp - (r->after + 1) * 16;
            }
            if (r->lost) {
                ++lost;
                continue;
            }
            if (r->l.msg == READY)
                r->l.v[0].num = load;
            nx_coop_message(HOST, r->l.msg, r->l.v, r->l.n);
        }
        if (step == 100 && !swap) {
            unborn = beast("xWasp", 720, 20);
            eyes.born(world[unborn].a.ent);
            assert(creatures[unborn].held);
        }
        if (step == 60) {
            assert(eyes.hurt(world[cast[1]].a.ent, 25, 1, 3) && eyes.hurt(world[cast[1]].a.ent, 25, 1, 3));
            assert(eyes.hurt(world[cast[1]].a.ent, 500, cast[0], -1) && did.bled == 2);
            assert(eyes.kill(world[cast[1]].a.ent, 0) && eyes.rise());
            nx_shot own = {.kind = "xBruteBull", .owner = cast[1]};
            assert(eyes.shot(&own));
            nmail = 0;
        }
        told += confirmed(step - 1);
        float wasp = count("xWasp") ? world[first_of("xWasp")].a.pos[0] : 0;
        run(1);
        if (step > 380 && !lose && count("xWasp"))
            assert(fabsf(world[first_of("xWasp")].a.pos[0] - wasp) < 100);
        if (step == 60) {
            static coop_hit hits[4];
            coop_head head;
            const letter *l = last(HIT);
            assert(l && nxc_take_hits((const uint8_t *)l->blob, l->v[0].len, &head, hits, 4) == 1);
            assert(hits[0].damage == 50 && hits[0].part == 3);
        }
        if (step > 60 && step < STEPS && world[cast[0]].live) {
            double then = coop.then - shift, at_step = then / 16 - 1;
            uint64_t whole = (uint64_t)(at_step > 0 ? at_step : 0);
            int sure = at_step > 30 && whole + 1 < STEPS;
            for (int k = 0; k < 14; ++k)
                sure = sure && !broken(step - late / 16 - k);
            if (sure && way.gap) {
                assert(creatures[cast[0]].look.hp_max == 60);
                assert(world[cast[0]].a.hp == truth[whole][0].hp && creatures[cast[0]].pose.row[0] == truth[whole][0].row);
                assert(whole < 260 || whole > 440 || creatures[cast[2]].ended == NX_BEAST_FALL);
            }
            if (sure) {
                const float *is = world[cast[0]].a.pos;
                float part = (float)(at_step - (double)whole), want[3];
                for (int k = 0; k < 3; ++k)
                    want[k] = truth[whole][0].pos[k] * (1 - part) + truth[whole + 1][0].pos[k] * part;
                worst = fmax(worst, sqrt((double)coop_apart(is, want)));
                unsure += fabsf(remainderf(creatures[cast[0]].pose.turn - truth[whole][0].turn, 6.2831853f)) > 0.06f;
            }
        }
    }
    assert(worst < (lose || way.gap ? 14 : 4) && unsure <= (lose ? 40 : 0));
    assert(!count("xSkullBot") && (!unborn || !world[unborn].live));
    assert(did.end[NX_BEAST_FALL] == 1 && did.end[NX_BEAST_BLOWN] == 1 && !did.end[NX_BEAST_BURST]);
    assert(did.deaths == 2);
    for (int i = 0; i < 5; ++i)
        assert(world[cast[i]].live == truth[STEPS - 1][i].live);
    assert(world[cast[2]].a.hp == 60 && world[cast[2]].a.pos[2] == truth[STEPS - 1][2].pos[2]);
    assert(told > 250);
    assert(did.fired == 10 && !strcmp(did.shot, "xBruteBull") && did.played >= (lose ? 8 : 10) && !strcmp(did.sound, "brute_fire"));
    assert(did.hurt_me == 2 && did.my_damage == 12 && did.push == 3);
    assert(did.made == 1 && (lose || way.gap ? lost > 20 : !lost));
    for (int i = 1; i < WORLD; ++i)
        others += world[i].live && !strcmp(world[i].a.kind, "xWasp");
    assert(others == 1);
    state = NX_NET_NONE;
    run(1);
    for (int i = 0; i < 5; ++i)
        assert(!world[cast[i]].live || !creatures[cast[i]].held);
    assert(!eyes.hurt);
}

static void comes_late(void)
{
    uint32_t cast[5];
    unsigned load;
    begin(JOINER);
    memset(&did, 0, sizeof did);
    for (int i = 0; i < 5; ++i)
        cast[i] = beast("xBrute", 500 + 300 * (float)i, 60);
    beast("xJelly", 2500, 60);
    nmail = 0;
    run(4);
    load = told_by(last(PEOPLE), JOINER).load;
    for (int i = 0; i < nroute; ++i) {
        if (route[i].l.msg == READY)
            route[i].l.v[0].num = load;
        nx_coop_message(HOST, route[i].l.msg, route[i].l.v, route[i].l.n);
        if (i % 10 == 9)
            run(1);
    }
    run(120);
    assert(did.laid == 1 && did.end[NX_BEAST_FALL] == 1 && !did.fired);
    assert(!did.deaths);
    assert(did.end[NX_BEAST_LOST] == 1 && did.end[NX_BEAST_GONE] == 1);
    assert(world[cast[2]].live && creatures[cast[2]].held && fabsf(world[cast[2]].a.pos[2] - 59) < 1);
    assert(!world[cast[3]].live && !world[cast[4]].live && world[cast[0]].live);
    unsigned round = coop.round;
    nx_coop_moves(1);
    for (int i = 0; i < nroute; ++i)
        if (route[i].l.msg == READY || route[i].l.msg == MEET || route[i].l.msg == BEASTS) {
            route[i].l.blob[0] ^= route[i].l.msg == READY ? 0 : 9;
            route[i].l.v[1].num += 9;
            nx_coop_message(HOST, route[i].l.msg, route[i].l.v, route[i].l.n);
        }
    run(30);
    assert(coop.round == round && world[cast[0]].live && did.end[NX_BEAST_GONE] == 1);
    nx_coop_round();
    assert(!coop.moves);
}

static void late_host(const letter *hello)
{
    uint32_t cast[5];
    begin(HOST);
    for (int i = 0; i < 3; ++i)
        cast[i] = beast("xBrute", 500 + 300 * (float)i, 60);
    beast("xJelly", 2500, 60);
    for (int i = 3; i < 5; ++i)
        cast[i] = beast("xBrute", 500 + 300 * (float)i, 60);
    run(5);
    eyes.kill(world[cast[3]].a.ent, 1);
    world[cast[3]].live = world[cast[4]].live = 0;
    run(300);
    nmail = nroute = 0;
    world[cast[2]].a.hp = 0;
    world[cast[2]].a.pos[2] = 59;
    creatures[cast[2]].pose.state = STATE_LYING;
    for (int step = 0; step < 90; ++step) {
        if (step % 2 == 0)
            deliver(hello, 1);
        run(1);
        collect(step);
    }
}

static letter blob(int msg, const uint8_t *data, size_t len)
{
    letter l = {.msg = msg, .n = 1};
    memcpy(l.blob, data, len);
    l.v[0].len = len;
    return l;
}

static void guests_may_only_hit(const letter *hello)
{
    uint8_t room[NX_NET_BLOB_MAX];
    begin(HOST);
    uint32_t brute = beast("xBrute", 500, 60);
    nmail = 0;
    deliver(hello, 1);
    run(30);
    memset(&did, 0, sizeof did);
    coop_head head;
    coop_meeting met;
    assert(nxc_take_meets((const uint8_t *)last(MEET)->blob, last(MEET)->v[0].len, &head, &met, 1) == 1);
    assert(head.round == last(READY)->v[1].num && met.reference == coop_row_of(world[brute].a.ent));
    size_t used = nxc_put_head(room, sizeof room, &head);
    uint16_t other = (uint16_t)((met.id + 1) % HERD);
    coop_hit hits[] = {{met.id, (uint16_t)(met.turnover + 2), 3, 25}, {met.id, met.turnover, 3, 25}, {other, 1, 3, 25}, {other, 2, -1, 10000}};
    for (size_t i = 0; i < NX_COUNT(hits); ++i)
        used = nxc_put_hit(room, sizeof room, used, &hits[i]);
    letter l = blob(HIT, room, used);
    l.v[0].str = l.blob;
    nx_coop_message(JOINER, HIT, l.v, 1);
    assert(did.struck == 1 && did.damage == 25 && world[brute].a.hp == 35 && coop_person_of(did.who) == JOINER);
    showing = 77;
    assert(eyes.hurt(world[brute].a.ent, 1000, 77, -1) && !eyes.hurt(world[brute].a.ent, 1000, 78, -1) && !eyes.hurt(world[brute].a.ent, 0, 77, -1));
    showing = 0;
    unsigned refused = tally.refused;
    nx_coop_message(5, HIT, l.v, 1);
    assert(did.struck == 1 && refused == 3 && tally.refused == refused);
    did.cancel = 1;
    nx_coop_message(JOINER, HIT, l.v, 1);
    assert(did.asked == 2 && did.struck == 1 && world[brute].a.hp == 35);
    did.cancel = 0;
    now += 5000;
    run(1);
    nx_coop_message(JOINER, HIT, l.v, 1);
    assert(!coop_here(JOINER) && did.struck == 2 && world[brute].a.hp == 10);
    l.blob[0] = (char)(l.blob[0] + 1);
    nx_coop_message(JOINER, HIT, l.v, 1);
    assert(did.struck == 2);
    for (int msg = PEOPLE + 1; msg <= HEARD; ++msg)
        if (msg != HIT && msg != USE && msg != RIDE && msg != ENDED && msg != READY)
            nx_coop_message(JOINER, msg, l.v, 1);
    nmail = 0;
    run(20);
    assert(did.struck == 2 && !did.hurt_me && world[brute].live);
}

static void a_guest_gets_his_kill(const letter *hello)
{
    uint8_t room[NX_NET_BLOB_MAX];
    begin(HOST);
    world[beast("xBrute", 500, 20)].wire.sends = 78;
    nmail = 0;
    deliver(hello, 1);
    run(30);
    coop_head head;
    coop_meeting met;
    coop_end end = {0};
    assert(nxc_take_meets((const uint8_t *)last(MEET)->blob, last(MEET)->v[0].len, &head, &met, 1) == 1);
    size_t used = nxc_put_hit(room, sizeof room, nxc_put_head(room, sizeof room, &head),
                              &(coop_hit){met.id, met.turnover, 3, 25});
    letter l = blob(HIT, room, used);
    l.v[0].str = l.blob;
    nmail = 0;
    nx_coop_message(JOINER, HIT, l.v, 1);
    run(4);
    assert(nxc_take_ends((const uint8_t *)last(GONE)->blob, last(GONE)->v[0].len, &head, &end, 1) == 1);
    assert(end.id == met.id && end.how == (NX_BEAST_FALL | END_CALLS) && end.by == JOINER);
}

static void meets_first(void)
{
    letter list[3] = {{0}};
    int n = 0;
    for (int i = 0; i < nroute && n < 3; ++i)
        if (route[i].l.msg == (n == 0 ? READY : BEASTS) && !route[i].lost)
            list[n++] = route[i].l;
    begin(JOINER);
    run(4);
    for (int i = 0; i < 5; ++i)
        beast("xBrute", 500 + 300 * (float)i, 60);
    beast("xJelly", 2500, 60);
    list[0].v[0].num = told_by(last(PEOPLE), JOINER).load;
    for (int i = 0; i < 3; ++i)
        aim_text(&list[i]);
    nmail = 0;
    nx_coop_message(HOST, READY, list[0].v, 3);
    nx_coop_message(HOST, BEASTS, list[1].v, 1);
    run(4);
    assert(!last(HEARD));
    for (int i = 0; i < nroute; ++i)
        if (route[i].l.msg == MEET)
            nx_coop_message(HOST, MEET, route[i].l.v, 1);
    nx_coop_message(HOST, BEASTS, list[2].v, 1);
    run(4);
    assert(count_of(HEARD) == 1 && !last(HEARD)->v[0].num && last(HEARD)->v[2].num == (uint8_t)list[2].blob[8] + 256 * (uint8_t)list[2].blob[9]);
}

static void noise(int who)
{
    static const int kinds[] = {BEASTS, MEET, GONE, HIT, ACTS_NOW, TOUCH};
    uint32_t seed = 99;
    begin(who);
    for (int i = 0; i < 4; ++i)
        beast("xBrute", 500 + 300 * (float)i, 60);
    run(4);
    for (int turn = 0; turn < 40000; ++turn) {
        static sent_letter r;
        int own = turn % 3 && nroute;
        if (own)
            r = route[turn % nroute];
        else
            r.l = (letter){.msg = kinds[turn % 6], .n = 1, .v[0].len = (size_t)(turn % 200)};
        if (r.l.msg == READY || r.l.msg == USE || r.l.msg == RIDE || r.l.msg == ENDED || r.l.msg == PEOPLE)
            continue;
        for (int k = 0; k < (own ? 3 : 200); ++k) {
            seed = seed * 1664525 + 1013904223;
            size_t where = own ? 5 + (seed >> 8) % (r.l.v[0].len + 1) : (size_t)k;
            if (where < sizeof r.l.blob)
                r.l.blob[where] = (char)(seed >> 24);
        }
        if (!own)
            r.l.blob[0] = (char)coop.round;
        r.l.v[0].str = r.l.blob;
        nx_coop_message(who == HOST ? JOINER : HOST, r.l.msg, r.l.v, 1);
        if (turn % 20 == 0) {
            nmail = 0;
            run(1);
            for (int i = 100; i < WORLD; ++i)
                world[i].live = 0;
        }
    }
}

static void crowd_of(const letter *hello, int many, int late)
{
    uint32_t first = 0;
    size_t bytes = 0;
    way = (line){late, 0, 0};
    nroute = 0;
    begin(HOST);
    for (int i = 0; i < many; ++i) {
        uint32_t b = beast("xBrute", 100 * (float)i, 60);
        first = first ? first : b;
    }
    for (int step = 0; step < 300; ++step) {
        for (int i = 0; i < many; ++i) {
            world[first + (uint32_t)i].a.pos[0] += 3;
            creatures[first + (uint32_t)i].pose.turn += 0.01f;
        }
        if (step % 2 == 0)
            deliver(hello, 1);
        confirm(step);
        nmail = 0;
        run(1);
        for (int i = 0; step >= 100 && i < nmail; ++i)
            bytes += mail[i].to == JOINER && mail[i].v[0].str ? mail[i].v[0].len : 0;
        collect(step);
    }
    printf("co-op: %d walking monsters cost %.1f kB a second for a guest, %d ms away\n", many, (double)bytes / 3.2 / 1000, late);
    assert((double)bytes / 3.2 < 45000);
}

static void hears(int msg, const uint8_t *data, size_t len)
{
    nx_net_value v = {.str = (const char *)data, .len = len};
    nx_coop_message(HOST, msg, &v, 1);
}

static void flood_of_beasts(void)
{
    static coop_act a = {.turnover = 1, .what = ACT_SHOT, .name = "xBruteBull", .rotation = {0, 0, 0, 1}, .speed = {0.02f}, .life = 900000};
    uint8_t room[NX_NET_BLOB_MAX];
    coop_head head = {0};
    coop_meeting m = {.turnover = 1, .reference = COOP_BIRTH, .kind = "xBrute", .pos = {500, 0, 0}, .hp_max = 60, .scale = 1};
    begin(JOINER);
    memset(&did, 0, sizeof did);
    flies = 1;
    for (int step = 0; step < 900; ++step) {
        head = (coop_head){.round = coop.round, .load = coop.loads, .number = (uint16_t)step, .stamp = coop_stamp((double)now)};
        size_t len = nxc_put_head(room, sizeof room, &head);
        if (step == 4)
            hears(MEET, room, nxc_put_meet(room, sizeof room, len, &m));
        coop_beat_state b = {.turnover = 1, .has = 1 << BEAT_VITAL, .pos = {500, 0, 0}, .rotation = {0, 0, 0, 1}, .hp = 60, .flags = FLAG_SHOWN};
        hears(BEASTS, room, nxc_put_beat(room, sizeof room, len, &b));
        len = nxc_put_head(room, sizeof room, &head);
        for (int i = 0; i < 6; ++i, ++a.number) {
            a.stamp = head.stamp;
            strcpy(a.name, step < 700 ? "xBruteBull" : "xBruteRocket");
            len = nxc_put_act(room, sizeof room, len, &a);
        }
        hears(ACTS_NOW, room, len);
        run(1);
        assert(count(SHOWN) <= 256 * 5 / 4 + 6);
        if (step == 690)
            assert(did.fired > 6 * 650);
        if (step == 699)
            did.fired = 0;
    }
    assert(did.fired > 200 && did.fired < 64 + 200 * 16 * 64 / 1000 + 60);
    flies = 0;
}

static void death_before_first_pose(void)
{
    int was = present;
    present = NX_NET_PEERS_MAX;
    begin(JOINER);
    run(2);
    memset(&did, 0, sizeof did);
    uint8_t room[256];
    coop_head head = {.round = coop.round, .load = coop.loads, .stamp = coop_stamp((double)now)};
    coop_meeting m = {.turnover = 1, .reference = COOP_BIRTH, .kind = "xBrute", .pos = {500}, .hp_max = 60, .scale = 1};
    coop_end e = {.turnover = 1, .how = NX_BEAST_FALL, .stamp = head.stamp};
    size_t len = nxc_put_head(room, sizeof room, &head);
    hears(MEET, room, nxc_put_meet(room, sizeof room, len, &m));
    hears(GONE, room, nxc_put_end(room, sizeof room, len, &e));
    run(30);
    assert(did.made == 1 && did.deaths == 1 && !tally.split);
    head.stamp = coop_stamp((double)now);
    coop_beat_state b = {.turnover = 1, .has = 1 << BEAT_VITAL, .pos = {510}, .over = NX_BEAST_FALL};
    len = nxc_put_head(room, sizeof room, &head);
    hears(BEASTS, room, nxc_put_beat(room, sizeof room, len, &b));
    run(30);
    assert(did.made == 1 && did.deaths == 1 && !tally.split);
    present = was;
}

static void the_dead_make_room(void)
{
    enum { NUMBERS = 100 };
    uint8_t met[NX_NET_BLOB_MAX], told[NX_NET_BLOB_MAX], over[NX_NET_BLOB_MAX];
    coop_head head = {0};
    begin(JOINER);
    memset(&did, 0, sizeof did);
    for (int step = 0; step < 900; ++step) {
        head = (coop_head){.round = coop.round, .load = coop.loads, .number = (uint16_t)step, .stamp = coop_stamp((double)now)};
        size_t m = nxc_put_head(met, sizeof met, &head), t = nxc_put_head(told, sizeof told, &head), o = nxc_put_head(over, sizeof over, &head);
        for (int i = 0; i < 4; ++i) {
            int n = step * 4 + i;
            uint16_t turnover = (uint16_t)(1 + n / NUMBERS);
            coop_meeting who = {.id = (uint16_t)(n % NUMBERS), .turnover = turnover, .reference = 60000u + (unsigned)n, .kind = "xBrute", .pos = {500, 0, 0}, .hp_max = 60, .scale = 1};
            coop_beat_state b = {.id = who.id, .turnover = turnover, .has = 1 << BEAT_VITAL, .pos = {500, 0, 0}, .rotation = {0, 0, 0, 1}, .hp = 60, .flags = FLAG_SHOWN};
            coop_end e = {who.id, turnover, NX_BEAST_FALL, 0, (uint16_t)(head.stamp + 60)};
            m = nxc_put_meet(met, sizeof met, m, &who);
            t = nxc_put_beat(told, sizeof told, t, &b);
            o = nxc_put_end(over, sizeof over, o, &e);
        }
        hears(MEET, met, m);
        hears(BEASTS, told, t);
        hears(GONE, over, o);
        run(1);
        assert(count("xBrute") <= NUMBERS);
    }
    assert(did.made > 3000 && did.end[NX_BEAST_FALL] > 3000 && count("xBrute") > NUMBERS / 2);
    head.round = (uint8_t)(head.round + 1);
    hears(MEET, met, nxc_put_head(met, sizeof met, &head));
    run(1);
    assert(coop.round != head.round && count("xBrute"));
    coop_enter_round(head.round);
    assert(!count("xBrute"));
    for (int i = 0; i < 511; ++i)
        put("xWalkItem", 500, 1);
    run(31);
    assert(!no_drops);
    put("xWalkItem", 500, 1);
    run(31);
    assert(no_drops == 1);
    world[first_of("xWalkItem")].live = 0;
    run(31);
    assert(!no_drops);
    put("xWalkItem", 500, 1);
    run(31);
    assert(no_drops == 1);
    state = NX_NET_NONE;
    run(1);
    assert(!no_drops);
}

static void beasts_agree(const letter *hello)
{
    static const size_t sizes[] = {sizeof(coop_head), sizeof(coop_beat_state), sizeof(coop_meeting), sizeof(coop_end),
                                   sizeof(coop_hit), sizeof(coop_touch), sizeof(coop_act)};
    for (size_t i = 0; i < NX_COUNT(sizes); ++i)
        assert(nxc_sizes(i) == sizes[i]);
    route = calloc(LETTERS, sizeof *route);
    assert(route);
    play_host(hello, (line){32, 0, 0});
    see_it(0);
    see_it(1);
    play_host(hello, (line){128, 5, 0});
    see_it(0);
    play_host(hello, (line){64, 0, 25});
    see_it(0);
    meets_first();
    noise(JOINER);
    noise(HOST);
    guests_may_only_hit(hello);
    a_guest_gets_his_kill(hello);
    death_before_first_pose();
    the_dead_make_room();
    crowd_of(hello, 60, 32);
    crowd_of(hello, 140, 32);
    crowd_of(hello, 140, 256);
    late_host(hello);
    comes_late();
    free(route);
}
