#define NX_LUAU_NET_NAMESPACED
#include "nx_state.h"
#include "engine_gamedata.h"
#include "mod_coop.h"

#include <assert.h>
#include <math.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { WORLD = 160, MAIL = 256, HOST = 1, JOINER = 2, THIRD = 3, FOURTH = 4 };

typedef struct {
    nx_actor a;
    int live, monster;
    const char *param;
} thing;

typedef struct {
    int msg, n, to;
    nx_net_value v[NX_NET_FIELDS_MAX];
    char text[NX_NET_FIELDS_MAX][NX_NET_KIND_MAX + 1];
} letter;

nx_runtime nx;
static nx_ctx ctx;
static thing world[WORLD];
static letter mail[MAIL];
static int nmail, side, state, messages, labels, flushes;
static char lines[2048];
static int32_t end_flag, game_state;
static uint64_t now = 100000;
static nx_net *session = (nx_net *)&now;
static char logged[128];
static const char *second = "Player";

void nx_log(const char *fmt, ...)
{
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(logged, sizeof logged, fmt, ap);
    va_end(ap);
}

nx_net_state nx_net_state_get(const nx_net *n) { return n ? (nx_net_state)state : NX_NET_NONE; }
int nx_net_is_host(const nx_net *n) { return n && side == HOST; }
int nx_net_self(const nx_net *n) { return n ? side : 0; }
uint64_t nx_net_now_ms(void) { return now; }
int nx_net_peers(const nx_net *n, nx_net_peer *out, int max)
{
    assert(n && max >= 2);
    out[0] = (nx_net_peer){.id = 1, .name = "Host"};
    out[1] = (nx_net_peer){.id = 2};
    strcpy(out[1].name, second);
    return 2;
}
int nx_net_define(nx_net *n, int mod, const char *name, const nx_net_field *f, int count, int reliable, int rpc)
{
    assert(n && mod == 3 && name && count <= NX_NET_FIELDS_MAX && reliable >= 0 && !rpc);
    for (int i = 1; i < count; ++i)
        assert(strcmp(f[i - 1].name, f[i].name) < 0);
    return messages++;
}
static unsigned left = 100;
int nx_net_spare(nx_net *n, int mod, int to, unsigned percent)
{
    assert(n && mod == 3 && side == HOST && to != NX_NET_HOST_ID && percent >= 50 && percent < 100);
    return percent <= left;
}

int nx_net_send(nx_net *n, int mod, int to, int msg, const nx_net_value *v, int count)
{
    if (!left)
        return 0;
    letter *l = &mail[nmail++];
    assert(n && mod == 3 && nmail <= MAIL && (side == HOST ? to != NX_NET_HOST_ID : to == NX_NET_HOST_ID));
    l->msg = msg;
    l->to = to;
    l->n = count;
    memcpy(l->v, v, (size_t)count * sizeof *v);
    for (int i = 0; i < count; ++i)
        if (v[i].str) {
            assert(v[i].len <= NX_NET_KIND_MAX);
            memcpy(l->text[i], v[i].str, v[i].len);
            l->text[i][v[i].len] = 0;
            l->v[i].str = l->text[i];
        }
    return 1;
}

void nx_net_flush(nx_net *n) { assert(n), ++flushes; }

uint32_t nx_addr_of(const char *id)
{
    return !strcmp(id, "level.end")    ? (uint32_t)(uintptr_t)&end_flag
           : !strcmp(id, "game.state") ? (uint32_t)(uintptr_t)&game_state
                                       : 0;
}
void *nx_engine_gd_global(uint32_t p, uint32_t n, int write) { return n == 4 && write ? (void *)(uintptr_t)p : NULL; }

static thing *at(nx_game_ent e)
{
    thing *t = &world[e.index % WORLD];
    return e.gen && t->live && t->a.ent.gen == e.gen && t->a.ent.index == e.index ? t : NULL;
}
int nx_engine_actor(nx_game_ent e, nx_actor *out)
{
    if (!at(e))
        return 0;
    *out = at(e)->a;
    return 1;
}
size_t nx_engine_actors(int (*want)(const char *kind), unsigned part, unsigned parts, nx_actor *out, size_t cap)
{
    size_t n = 0;
    for (unsigned i = 1; i < WORLD; ++i)
        if (i % parts == part && world[i].live && want(world[i].a.kind) && n < cap)
            out[n++] = world[i].a;
    return n;
}
int nx_engine_actor_set(const nx_actor *a, unsigned what)
{
    thing *t = at(a->ent);
    if (!t)
        return 0;
    if (what & NX_ACTOR_POS)
        memcpy(t->a.pos, a->pos, sizeof a->pos);
    if (what & NX_ACTOR_YAW)
        t->a.yaw = a->yaw;
    if (what & NX_ACTOR_HP)
        t->a.hp = a->hp;
    if (what & NX_ACTOR_TARGET)
        t->a.target = a->target;
    if (what & NX_ACTOR_SLEEP)
        t->a.asleep = a->asleep;
    if (what & NX_ACTOR_MONSTER)
        t->monster = 1;
    if (what & NX_ACTOR_FRAME)
        t->a.frame = a->frame;
    if (what & (NX_ACTOR_REMOVE | NX_ACTOR_KILL))
        t->live = 0;
    return 1;
}

static nx_use_sink use_sink;
static nx_lift lift;
static uint32_t pressed, ridden;
void nx_engine_watch_use(int (*want)(const char *), nx_use_sink sink_fn)
{
    (void)want;
    use_sink = sink_fn;
}
int nx_engine_use(nx_game_ent e, uint32_t who)
{
    thing *t = at(e);
    if (!t)
        return 0;
    pressed = e.index;
    if (t->param && !strcmp(t->param, "exit"))
        end_flag = 3;
    nx_used u = {.ent = e, .kind = t->a.kind, .who = who};
    memcpy(u.start, t->a.start, sizeof u.start);
    nx_engine_param(e, u.param);
    if (use_sink)
        use_sink(&u);
    return 1;
}
int nx_engine_param(nx_game_ent e, char out[65])
{
    if (!at(e))
        return 0;
    strcpy(out, at(e)->param ? at(e)->param : "");
    return 1;
}
int nx_engine_ridden(nx_game_ent rider, nx_actor *out)
{
    return at(rider) && ridden && nx_engine_actor(world[ridden].a.ent, out);
}
int nx_engine_lift(nx_game_ent e, nx_lift *l, int write)
{
    if (!at(e))
        return 0;
    if (write)
        lift = *l;
    else
        *l = lift;
    return 1;
}

static uint32_t put(const char *kind, float x, float hp)
{
    static uint32_t gen;
    for (uint32_t i = 1; i < WORLD; ++i)
        if (!world[i].live) {
            world[i] = (thing){.live = 1};
            world[i].a = (nx_actor){.ent = {i, ++gen}, .kind = kind, .pos = {x, 0, 0}, .start = {x, 0, 0},
                                    .hp = hp, .hp_max = hp, .target = 1};
            return i;
        }
    abort();
}
static int spawn(void *user, const char *kind, const float pos[3], const float ori[3], nx_game_ent *out)
{
    static char kinds[WORLD][NX_NET_KIND_MAX + 1];
    (void)user;
    assert(isfinite(ori[0]));
    uint32_t i = put("", pos[0], 100);
    world[i].a.kind = strcpy(kinds[i], kind);
    *out = world[i].a.ent;
    return 1;
}
static int player(void *user, nx_game_ent *out)
{
    (void)user;
    *out = world[1].a.ent;
    return 1;
}
static uint32_t generation(void *user, uint32_t i)
{
    (void)user;
    return i < WORLD && world[i].live ? world[i].a.ent.gen : 0;
}
static int look(void *user, uint32_t i, float out[3])
{
    (void)user;
    out[0] = world[i].a.yaw * 57.29578f;
    out[1] = out[2] = 0;
    return 1;
}
static void text(void *user, float x, float y, const char *s, size_t len, float size, uint32_t color, int align)
{
    (void)user, (void)size, (void)color, (void)align;
    assert(isfinite(x) && isfinite(y) && strlen(s) == len);
    ++labels;
    strcat(strcat(lines, s), "\n");
    assert(strlen(lines) < sizeof lines - 300);
}
static int drew(const char *want)
{
    lines[0] = 0;
    labels = 0;
    nx_coop_draw();
    return strstr(lines, want) != NULL;
}

static void begin(int who)
{
    state = NX_NET_NONE;
    nx_coop_frame(session, 1, 1);
    side = who;
    state = who == HOST ? NX_NET_HOSTING : NX_NET_JOINED;
    memset(world, 0, sizeof world);
    end_flag = 0;
    nx_coop_round();
    assert(put("Player", 0, 200) == 1);
}
static void run(int ticks)
{
    while (ticks--) {
        now += 16;
        nx_coop_frame(session, 1, 1);
    }
}
static void deliver(const letter *from, int n)
{
    for (int i = 0; i < n; ++i)
        nx_coop_message(side == HOST ? JOINER : HOST, from[i].msg, from[i].v, from[i].n);
}
static const letter *last(int msg)
{
    for (int i = nmail; i--;)
        if (mail[i].msg == msg)
            return &mail[i];
    return NULL;
}
static int count(const char *kind)
{
    int n = 0;
    for (int i = 0; i < WORLD; ++i)
        n += world[i].live && !strcmp(world[i].a.kind, kind);
    return n;
}

static int passed(const letter *shot, int id, int times)
{
    int n = 0;
    nmail = 0;
    for (int i = 0; i < times; ++i)
        nx_coop_message(JOINER, shot->msg, shot->v, shot->n);
    for (int i = 0; i < nmail; ++i)
        n += mail[i].msg == shot->msg && mail[i].to == id;
    return n;
}

static void press(int from, const letter *shot, int times)
{
    for (int i = 0; i < times; ++i) {
        nx_coop_message(from, shot->msg, shot->v, shot->n);
        if (i % 20 == 19) {
            nmail = 0;
            run(60);
        }
    }
}

static void keeps_its_monsters(const letter *hello, int meet, int beasts, int ready, float fallen, float swum)
{
    static letter box[MAIL];
    letter go = {0};
    uint32_t own[5], gen[5];
    int n = 0;
    begin(HOST);
    for (int i = 0; i < 5; ++i)
        put("xBrute", (float)(500 + 300 * i), 60);
    nmail = 0;
    deliver(hello, 1);
    run(40);
    for (int i = 0; i < nmail; ++i)
        if (mail[i].msg == meet || mail[i].msg == beasts) {
            box[n] = mail[i];
            for (int j = 0; j < box[n].n; ++j)
                if (box[n].v[j].str)
                    box[n].v[j].str = box[n].text[j];
            ++n;
        }
    go = *last(ready);

    begin(JOINER);
    for (int i = 0; i < 5; ++i) {
        own[i] = put("xBrute", (float)(500 + 300 * i) + swum, 60);
        world[own[i]].a.start[1] = -fallen;
        gen[i] = world[own[i]].a.ent.gen;
    }
    nmail = 0;
    run(4);
    go.v[0].num = (unsigned)last(0)->v[1 + NX_NET_PEERS_MAX].num >> 4 & 31;
    deliver(box, n);
    run(60);
    deliver(&go, 1);
    run(80);
    assert(count("xBrute") == 5);
    for (int i = 0; i < 5; ++i)
        assert(world[own[i]].live && world[own[i]].a.ent.gen == gen[i]);
}

static int told(int id, const letter *hello, int msg, float x, int *all)
{
    int same = 0;
    *all = 0;
    for (int turn = 0; turn < 60; ++turn) {
        nmail = 0;
        nx_coop_message(id, hello->msg, hello->v, hello->n);
        run(20);
        for (int i = 0; i < nmail; ++i)
            if (mail[i].msg == msg && mail[i].to == id) {
                ++*all;
                same += mail[i].v[0].vec[0] == x;
            }
    }
    return same;
}

static void uses(const letter *hello, int ready, int use)
{
    int all;
    letter shot = {.msg = use, .n = 3};
    begin(HOST);
    now += 100000;
    pressed = 0;
    uint32_t lever = put("xSwitch", 40, 10), other = put("xSwitch", 400, 10);
    nx_coop_message(JOINER, hello->msg, hello->v, hello->n);
    run(60);
    shot.v[1].str = "xSwitch";
    shot.v[1].len = 7;
    shot.v[2].num = last(ready)->v[1].num;
    shot.v[0].vec[0] = -5000;
    press(JOINER, &shot, 1200);
    assert(!pressed);
    shot.v[0].vec[0] = 41;
    press(JOINER, &shot, 1200);
    assert(pressed == lever);
    nmail = 0;
    run(60);
    nx_engine_use(world[other].a.ent, 1);
    assert(told(THIRD, hello, use, 400, &all) == 1 && all == 5);
    nx_engine_use(world[other].a.ent, 1);
    assert(told(THIRD, hello, use, 400, &all) == 1 && all == 1);

    pressed = 0;
    nmail = 0;
    run(60);
    for (int i = 0; i < 24; ++i)
        nx_coop_message(JOINER, shot.msg, shot.v, shot.n);
    shot.v[0].vec[0] = 400;
    nx_coop_message(THIRD, shot.msg, shot.v, shot.n);
    nmail = 0;
    int waits = 0;
    while (pressed != other && ++waits < 26)
        run(1);
    assert(waits <= 2);
    run(26);
    assert(pressed == lever);
    pressed = 0;
}

static void stay(const letter *hello, const letter *shot, int from, int other, int ticks)
{
    letter push = *shot;
    nmail = 0;
    for (int i = 0; i < ticks; ++i) {
        for (int id = JOINER; id <= FOURTH; ++id)
            nx_coop_message(id, hello->msg, hello->v, hello->n);
        if (from && (other || i % 2)) {
            push.v[0].vec[0] = shot->v[0].vec[0] + (float)(other ? 0 : 20 * (i / 2 % 60));
            nx_coop_message(other && i % 2 ? other : from, push.msg, push.v, push.n);
        }
        run(1);
    }
}

static int first_told(int id, int msg, float x, int *times)
{
    int first = -1, before = 0;
    *times = 0;
    for (int i = 0; i < nmail; ++i)
        if (mail[i].msg == msg && mail[i].to == id) {
            ++before;
            if (mail[i].v[0].vec[0] == x && ++*times == 1)
                first = before;
        }
    return first;
}

static letter many_uses(const letter *hello, int ready, int use)
{
    enum { DOOR = 40, FAR = 5000 };
    letter shot = {.msg = use, .n = 3}, honest, begun;
    int times, all;
    begin(HOST);
    now += 100000;
    put("xSwitch", DOOR, 10);
    put("xSwitch", FAR, 10);
    for (int i = 0; i < 60; ++i)
        put("xSwitch", (float)(1000 + 20 * i), 10);
    stay(hello, &shot, 0, 0, 60);
    shot.v[1].str = "xSwitch";
    shot.v[1].len = 7;
    begun = *last(ready);
    shot.v[2].num = begun.v[1].num;
    honest = shot;
    honest.v[0].vec[0] = FAR;

    shot.v[0].vec[0] = DOOR;
    for (int i = 0; i < 60; ++i)
        stay(hello, &shot, JOINER, THIRD, 120);
    stay(hello, &shot, 0, 0, 60);
    assert(told(5, hello, use, DOOR, &all) <= 4 && all <= 4);
    nx_coop_message(THIRD, honest.msg, honest.v, honest.n);
    stay(hello, &shot, 0, 0, 30);
    assert(first_told(FOURTH, use, FAR, &times) == 1 && times == 1);
    assert(first_told(5, use, FAR, &times) == 1 && times == 1);

    shot.v[0].vec[0] = 1000;
    for (int i = 0; i < 12; ++i)
        stay(hello, &shot, JOINER, 0, 60);
    nx_coop_message(THIRD, honest.msg, honest.v, honest.n);
    stay(hello, &shot, JOINER, 0, 60);
    int first = first_told(FOURTH, use, FAR, &times);
    assert(first >= 1 && first <= 3 && times == 1);
    nx_engine_use(world[3].a.ent, 1);
    stay(hello, &shot, JOINER, 0, 60);
    first = first_told(FOURTH, use, FAR, &times);
    assert(first >= 1 && first <= 3 && times == 1);
    return begun;
}

static void burst_from_host(letter go, int use)
{
    letter shot = {.msg = use, .n = 3};
    int seen = 0;
    begin(JOINER);
    for (int i = 0; i < 60; ++i)
        put("xSwitch", (float)(1000 + 20 * i), 10);
    nmail = 0;
    run(120);
    go.v[0].num = (unsigned)last(0)->v[1 + NX_NET_PEERS_MAX].num >> 4 & 31;
    nx_coop_message(HOST, go.msg, go.v, go.n);
    shot.v[1].str = "xSwitch";
    shot.v[1].len = 7;
    shot.v[2].num = go.v[1].num;
    for (int i = 0; i < 60; ++i) {
        shot.v[0].vec[0] = 1000 + 20 * i;
        nx_coop_message(HOST, shot.msg, shot.v, shot.n);
    }
    for (int i = 0; i < 60; ++i) {
        pressed = 0;
        run(1);
        seen += pressed != 0;
    }
    assert(seen == 60);
}

static void greet(const letter *hello)
{
    for (int id = JOINER; id <= THIRD; ++id)
        nx_coop_message(id, hello->msg, hello->v, hello->n);
    nmail = 0;
    run(60);
}

static void leaves_room(const letter *hello, int ready, int use, int ride)
{
    letter press_it = {.msg = use, .n = 3}, lifted = {.msg = ride, .n = 4};
    begin(HOST);
    now += 100000;
    put("xTrigMulti", 40, 10);
    put("xSwitch", 400, 10);
    put("xVator", 60, 10);
    greet(hello);
    lift = (nx_lift){10, 60, 0, 1};
    lifted.v[0].vec[0] = 60;
    lifted.v[1].num = 10;
    lifted.v[3].num = 2;
    press_it.v[0].vec[0] = 40;
    press_it.v[1].str = "xTrigMulti";
    press_it.v[1].len = 10;
    lifted.v[2].num = press_it.v[2].num = last(ready)->v[1].num;

    left = 49;
    assert(!passed(&press_it, THIRD, 1) && !passed(&lifted, THIRD, 1));
    press_it.v[0].vec[0] = 400;
    press_it.v[1].str = "xSwitch";
    press_it.v[1].len = 7;
    nx_coop_message(JOINER, press_it.msg, press_it.v, press_it.n);
    greet(hello);
    assert(!last(use));
    left = 100;
    greet(hello);
    assert(last(use) && last(use)->to == THIRD);

    now += 1000;
    left = 60;
    press_it.v[0].vec[0] = 40;
    press_it.v[1].str = "xTrigMulti";
    press_it.v[1].len = 10;
    greet(hello);
    assert(passed(&press_it, THIRD, 20) == 11 && !passed(&lifted, THIRD, 1));
    nmail = 0;
    nx_coop_message(THIRD, lifted.msg, lifted.v, lifted.n);
    assert(last(ride) && last(ride)->to == JOINER);
    left = 100;
}

static void rides(const letter *hello, int ready, int ride)
{
    letter shot = {.msg = ride, .n = 4};
    begin(HOST);
    now += 100000;
    put("xVator", 60, 10);
    for (int id = JOINER; id <= THIRD; ++id)
        nx_coop_message(id, hello->msg, hello->v, hello->n);
    run(30);
    lift = (nx_lift){10, 60, 0, 1};
    shot.v[1].num = 10;
    shot.v[2].num = last(ready)->v[1].num;
    shot.v[3].num = 2;
    shot.v[0].vec[0] = -50000;
    assert(!passed(&shot, THIRD, 100));
    shot.v[0].vec[0] = 60;
    assert(passed(&shot, THIRD, 1) == 1 && !passed(&shot, JOINER, 1));
    assert(passed(&shot, THIRD, 100) == 10 && !passed(&shot, THIRD, 1));
    now += 1000;
    assert(passed(&shot, THIRD, 1) == 1);
}

static void exit_from_afar(const letter *hello, int ready, int use, int ended)
{
    letter shot = {.msg = use, .n = 3};
    enum { STAYS, LEAVES, HOST_HIMSELF, WAYS };
    for (int way = 0; way < WAYS; ++way) {
        begin(HOST);
        world[put("xSwitch", 4000, 10)].param = "exit";
        nmail = 0;
        deliver(hello, 1);
        run(30);
        shot.v[0].vec[0] = 4000;
        shot.v[1].str = "xSwitch";
        shot.v[1].len = 7;
        shot.v[2].num = last(ready)->v[1].num;
        logged[0] = 0;
        nmail = 0;
        if (way == HOST_HIMSELF)
            end_flag = 3;
        else
            deliver(&shot, 1);
        if (way == LEAVES) {
            nx_coop_left(JOINER);
            second = "Newcomer";
        }
        run(4);
        second = "Player";
        assert(end_flag == 3 && last(ended));
        assert(!strcmp(logged, way == HOST_HIMSELF ? "" : "Player ended the level."));
    }
    end_flag = 0;
}

int main(void)
{
    enum { PEOPLE, BEASTS, MEET, READY, GONE, HIT, ENDED, USE, RIDE };
    static letter hello, box[MAIL], shot, finished;
    int n;
    nx.ctx = &ctx;
    ctx.in_level = 1;
    nx.api = (nx_game_api){.player_get = player, .ent_gen = generation, .ent_ori = look, .spawn = spawn, .ui_text = text};
    assert(nx_coop_define(session, 3) && messages == RIDE + 1);

    begin(JOINER);
    run(10);
    assert(last(PEOPLE) && !last(HIT));
    hello = *last(PEOPLE);

    nmail = 0;
    begin(HOST);
    uint32_t brute = put("xBrute", 500, 60), wasp = put("xWasp", 900, 20);
    put("xCrate", 40, 10);
    put("xJelly", 300, 30);
    deliver(&hello, 1);
    run(40);
    assert(last(MEET) && last(READY) && last(BEASTS) && last(PEOPLE));
    assert(count("xFemBrute") == 1);
    double hp;
    nx_game_ent friends[4];
    assert(nx_coop_people(friends, 4) == 1 && nx_coop_person(friends[0].index, &hp) == JOINER && hp == 200);
    assert(!nx_coop_person(1, NULL) && !nx_coop_person(brute, NULL));
    float mine = world[1].a.pos[2], stands = world[friends[0].index].a.pos[2];
    assert(stands - mine > 40);
    assert(drew("Player: 200 health\n") && labels == 1);
    world[1].a.pos[0] = 300;
    assert(drew("Player: 200 health\n") && labels == 2);
    world[1].a.pos[0] = 0;
    nx_coop_say("Player joined. A long line goes on in the next row, so that nothing of it is lost at the edge.");
    assert(drew("Player joined.") && labels == 3);
    now += 13000;
    assert(!drew("Player joined.") && drew("Player: no answer\n"));
    deliver(&hello, 1);
    letter away = hello;
    away.v[1 + NX_NET_PEERS_MAX].num = 1 << 28;
    deliver(&away, 1);
    assert(drew("Player: in the menu\n"));
    away.v[1 + NX_NET_PEERS_MAX].num = 0;
    deliver(&away, 1);
    now += 3000;
    assert(drew("Player: loading\n"));
    nmail = 0;
    ctx.in_level = 0;
    world[wasp].live = 0;
    deliver(&hello, 1);
    run(30);
    assert(!last(GONE) && !last(BEASTS));
    assert(last(PEOPLE)->v[1 + NX_NET_PEERS_MAX].num == 1 << 28);
    game_state = -8;
    run(30);
    assert(last(PEOPLE)->v[1 + NX_NET_PEERS_MAX].num == 0);
    game_state = 0;
    world[wasp].live = 1;
    ctx.in_level = 1;
    world[brute].a.pos[0] = 700;
    world[wasp].live = 0;
    deliver(&hello, 1);
    run(30);
    assert(last(GONE));
    n = nmail;
    memcpy(box, mail, sizeof box);
    letter over = {.msg = ENDED, .n = 2};
    over.v[0].num = 3;
    over.v[1].num = last(GONE)->v[1].num;
    deliver(&over, 1);
    assert(end_flag == 3 && !strcmp(logged, "Player ended the level.") && drew("Player ended the level."));
    for (int i = 0; i < n; ++i)
        for (int j = 0; j < box[i].n; ++j)
            if (box[i].v[j].str)
                box[i].v[j].str = box[i].text[j];

    begin(JOINER);
    brute = put("xBrute", 500, 60);
    put("xWasp", 900, 20);
    put("xSkullBot", 1200, 20);
    nmail = 0;
    run(4);
    unsigned load = (unsigned)last(PEOPLE)->v[1 + NX_NET_PEERS_MAX].num >> 4 & 31;
    for (int i = 0; i < n; ++i)
        if (box[i].msg == READY)
            box[i].v[0].num = load;
        else if (box[i].msg == PEOPLE)
            box[i].v[1].vec[0] = 5000;
    deliver(box, n);
    run(80);
    assert(world[1].a.pos[0] == 5000);
    world[1].a.pos[0] = 0;
    assert(count("xBrute") == 1 && !count("xWasp") && !count("xSkullBot"));
    assert(count("xJelly") == 1 && count("xFemBrute") == 1);
    assert(fabsf(world[brute].a.pos[0] - 700) < 25);
    nmail = 0;
    world[brute].a.hp -= 25;
    run(10);
    assert(last(HIT) && last(HIT)->v[0].num == 25);
    shot = *last(HIT);
    deliver(box, n);
    end_flag = 3;
    nx_coop_frame(session, 0, 1);
    assert(last(ENDED));
    end_flag = 0;
    nx_coop_frame(session, 0, 1);
    end_flag = 3;
    left = 0;
    nx_coop_frame(session, 0, 1);
    left = 100;
    nmail = 0;
    nx_coop_frame(session, 0, 1);
    assert(last(ENDED));
    finished = *last(ENDED);
    nmail = 0;
    nx_coop_frame(session, 0, 1);
    assert(!last(ENDED));
    nx.ctx->in_level = 0;
    assert(drew("The next map starts when Host presses fire.") && labels == 1);
    nx.ctx->in_level = 1;
    end_flag = 0;
    run(1);
    deliver(&finished, 1);
    assert(end_flag == 3);

    letter bad = {.msg = MEET, .n = 21};
    bad.v[0].num = 255;
    deliver(&bad, 1);
    bad.msg = BEASTS;
    deliver(&bad, 1);
    bad.msg = GONE;
    bad.v[0].num = 65535;
    deliver(&bad, 1);

    begin(HOST);
    brute = put("xBrute", 500, 60);
    deliver(&hello, 1);
    run(30);
    shot.v[2].num = finished.v[1].num = last(READY)->v[1].num;
    finished.v[0].num = 2;
    deliver(&finished, 1);
    assert(!end_flag);
    finished.v[0].num = 3;
    deliver(&finished, 1);
    assert(end_flag == 3);
    shot.v[1].num = 0;
    deliver(&shot, 1);
    assert(world[brute].a.hp == 35);
    shot.v[1].num = 511;
    deliver(&shot, 1);
    shot.v[1].num = 65535;
    deliver(&shot, 1);
    shot.v[1].num = 0;
    shot.v[0].num = -5;
    deliver(&shot, 1);
    assert(world[brute].a.hp == 35);
    shot.v[0].num = 500;
    deliver(&hello, 1);
    deliver(&shot, 1);
    assert(!count("xBrute"));

    nx_actor alive = world[1].a;
    world[1].a.hp = -1;
    world[1].a.pos[1] = 28;
    world[1].a.half_height = 32;
    run(4);
    assert(last(PEOPLE)->v[1].vec[1] == 80);
    world[1].a = alive;

    letter fallen = hello;
    uint32_t body = 1;
    while (!world[body].live || strcmp(world[body].a.kind, "xFemBrute"))
        ++body;
    float standing = world[body].a.pos[1];
    fallen.v[1 + NX_NET_PEERS_MAX].num = (unsigned)fallen.v[1 + NX_NET_PEERS_MAX].num & ~2u;
    deliver(&fallen, 1);
    run(1);
    assert(world[body].a.frame == 100 && fabsf(world[body].a.pos[1] - standing - 40) < 1);
    deliver(&hello, 1);
    run(1);
    assert(fabsf(world[body].a.pos[1] - standing) < 1);

    uint32_t lever = put("xSwitch", 40, 10), item = put("xWalkItem", 50, 10);
    run(61);
    nx_engine_use(world[item].a.ent, 1);
    assert(!last(USE));
    nx_engine_use(world[lever].a.ent, 9);
    assert(!last(USE));
    nx_engine_use(world[lever].a.ent, 1);
    deliver(&hello, 1);
    run(6);
    assert(last(USE) && last(USE)->v[0].vec[0] == 40);
    shot = *last(USE);
    shot.v[1].str = "xSwitch";
    pressed = 0;
    nmail = 0;
    deliver(&shot, 1);
    run(1);
    assert(pressed == lever && !last(USE));
    shot.v[1].str = "xWalkItem";
    shot.v[1].len = 9;
    shot.v[0].vec[0] = 50;
    pressed = 0;
    int others = passed(&shot, 3, 1);
    run(1);
    assert(world[item].a.pos[0] == 50 && !others);
    world[item].param = "red key";
    deliver(&shot, 1);
    run(1);
    assert(world[item].a.pos[0] == world[1].a.pos[0] && !pressed);
    shot.v[1].str = "xBrute";
    shot.v[1].len = 6;
    pressed = 0;
    deliver(&shot, 1);
    run(1);
    assert(!pressed);
    nmail = 0;
    letter again = hello;
    again.v[1 + NX_NET_PEERS_MAX].num = (unsigned)hello.v[1 + NX_NET_PEERS_MAX].num ^ 16;
    deliver(&again, 1);
    run(60);
    int told = 0;
    for (int i = 0; i < nmail; ++i)
        told += mail[i].msg == USE;
    assert(told == 3);
    ridden = put("xVator", 60, 10);
    lift = (nx_lift){10, 60, 0, 1};
    run(6);
    assert(last(RIDE) && last(RIDE)->v[1].num == 10);
    shot = *last(RIDE);
    ridden = 0;
    lift = (nx_lift){0, 0, 1, 0};
    deliver(&shot, 1);
    assert(lift.frame == 10 && !lift.still && lift.up);
    shot.v[1].num = -1;
    deliver(&shot, 1);
    assert(lift.frame == 10);
    uint32_t red = put("xDoorKeyRed", 70, 10);
    shot.v[0].vec[0] = 70;
    shot.v[1].num = 50;
    shot.v[3].num = 3;
    world[red].a.asleep = 0;
    deliver(&shot, 1);
    assert(lift.frame == 50 && lift.still && world[red].a.asleep);
    run(30);
    assert(world[red].a.asleep);
    run(30);
    assert(!world[red].a.asleep);
    world[red].live = 0;
    put("xDoorUse", 80, 10);
    lift = (nx_lift){20, 60, 0, 1};
    nmail = 0;
    run(15);
    assert(last(RIDE) && last(RIDE)->v[0].vec[0] == 80 && last(RIDE)->v[1].num == 20);
    shot.v[0].vec[0] = 80;
    deliver(&shot, 1);
    nmail = 0;
    run(60);
    assert(!last(RIDE));
    shot.v[3].num = 0;
    deliver(&shot, 1);
    run(15);
    assert(!last(RIDE));
    lift.up = 1;
    run(15);
    assert(last(RIDE));
    nx_coop_left(JOINER);
    run(1);
    assert(!count("xFemBrute"));

    keeps_its_monsters(&hello, MEET, BEASTS, READY, 0, 0);
    keeps_its_monsters(&hello, MEET, BEASTS, READY, 56, 0);
    keeps_its_monsters(&hello, MEET, BEASTS, READY, 0, 40);

    begin(HOST);
    for (int i = 0; i < 120; ++i)
        brute = put("xBrute", (float)(500 + 50 * i), 60);
    deliver(&hello, 1);
    for (int i = 0; i < 5; ++i) {
        nmail = 0;
        run(48);
    }
    for (int i = 0; i < 120; ++i) {
        int heard = 0;
        world[brute - (uint32_t)i].a.pos[1] = (float)(70 + i);
        nmail = 0;
        run(48);
        for (int j = 0; j < nmail; ++j)
            for (int k = 0; mail[j].msg == BEASTS && k < 10; ++k)
                heard += mail[j].v[11 + k].vec[1] == 70 + i;
        assert(heard);
    }
    nmail = 0;
    world[brute].a.hp = 0;
    deliver(&hello, 1);
    run(48);
    assert(last(GONE));
    uses(&hello, READY, USE);
    burst_from_host(many_uses(&hello, READY, USE), USE);
    rides(&hello, READY, RIDE);
    leaves_room(&hello, READY, USE, RIDE);
    exit_from_afar(&hello, READY, USE, ENDED);
    puts("co-op: people, monsters, hits and level ends passed");
    return 0;
}
