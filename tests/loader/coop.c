#define NX_LUAU_NET_NAMESPACED
#include "nx_state.h"
#include "engine_gamedata.h"
#include "mod_coop.h"
#include "mod_coop_time.h"
#include "mod_coop_state.h"
#include "mod_body.h"

#include <assert.h>
#include <math.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { WORLD = 640, MAIL = 8192, HOST = 1, JOINER = 2, THIRD = 3, FOURTH = 4 };

typedef struct {
    nx_actor a;
    int live, monster;
    const char *param;
    nx_wire wire;
} thing;

typedef struct {
    int msg, n, to;
    nx_net_value v[NX_NET_FIELDS_MAX];
    char text[NX_NET_FIELDS_MAX][NX_NET_KIND_MAX + 1], blob[NX_NET_BLOB_MAX];
} letter;

nx_runtime nx;
static nx_ctx ctx;
static thing world[WORLD];
static letter mail[MAIL];
static int nmail, side, state, messages, labels, flushes;
static char lines[2048];
static int32_t end_flag, game_state, menu_open, window[2] = {1920, 1080};
static int went_on;
static nx_body worn[NX_BODIES];
static uint64_t now = 100000;
static nx_net *session = (nx_net *)&now;
static char logged[512];
static const char *second = "Player";

nx_net_state nx_net_state_get(const nx_net *n) { return n ? (nx_net_state)state : NX_NET_NONE; }
int nx_net_is_host(const nx_net *n) { return n && side == HOST; }
int nx_net_self(const nx_net *n) { return n && (state == NX_NET_HOSTING || state == NX_NET_JOINED) ? side : 0; }
uint64_t nx_net_now_ms(void) { return now; }
static int present = 3;
unsigned nx_net_members(const nx_net *n) { return n ? (2u << present) - 2u : 0; }
int nx_net_ping(const nx_net *n, int id)
{
    (void)n;
    (void)id;
    return 0;
}
static unsigned budget_limit, sights;
unsigned nx_net_budget(const nx_net *n, int to)
{
    assert(n && to > 1 && to <= present);
    if (budget_limit)
        return budget_limit;
    return present <= 4 ? 73728u : 360000u / (unsigned)(present - 1);
}
unsigned nx_net_payload(nx_net *n, int to)
{
    assert(n && present > 4 && to > 1 && to <= present);
    return present == NX_NET_PEERS_MAX ? 176u : NX_NET_BLOB_MAX;
}
int nx_net_peers(const nx_net *n, nx_net_peer *out, int max)
{
    static const char *const names[] = {"Host", "Player", "Third", "Fourth", "Fifth", "Sixth", "Seventh", "Eighth"};
    assert(n && max >= present && present <= NX_NET_PEERS_MAX);
    for (int i = 0; i < present; ++i) {
        out[i] = (nx_net_peer){.id = i + 1};
        if ((size_t)i < NX_COUNT(names))
            strcpy(out[i].name, i == 1 ? second : names[i]);
        else
            snprintf(out[i].name, sizeof out[i].name, "Guest %d", i + 1);
    }
    return present;
}
int nx_net_define(nx_net *n, int mod, const char *name, const nx_net_field *f, int count, int reliable, int rpc)
{
    assert(n && mod == 3 && name && count <= NX_NET_FIELDS_MAX && reliable >= 0 && !rpc);
    for (int i = 1; i < count; ++i)
        assert(strcmp(f[i - 1].name, f[i].name) < 0);
    return messages++;
}
static unsigned left = 100;
static int held_end, congested, blocked_peer;
int nx_net_spare(nx_net *n, int mod, int to, unsigned percent)
{
    assert(n && mod == 3 && side == HOST && to != NX_NET_HOST_ID && percent >= 50 && percent < 100);
    return percent <= (to == congested ? 50 : left);
}

int nx_net_send(nx_net *n, int mod, int to, int msg, const nx_net_value *v, int count)
{
    if (!left || (blocked_peer && to == blocked_peer) || (held_end && to == held_end && msg == ENDED))
        return 0;
    letter *l = &mail[nmail++];
    assert(n && mod == 3 && nmail <= MAIL && (side == HOST ? to != NX_NET_HOST_ID : to == NX_NET_HOST_ID));
    l->msg = msg;
    l->to = to;
    l->n = count;
    memcpy(l->v, v, (size_t)count * sizeof *v);
    for (int i = 0; i < count; ++i)
        if (v[i].str) {
            assert(!i && v[i].len <= NX_NET_BLOB_MAX);
            memcpy(l->blob, v[i].str, v[i].len);
            l->v[i].str = l->blob;
            if (msg == USE) {
                uint16_t index;
                memcpy(&index, l->blob + 8, 2);
                assert(index < placements.count);
                l->v[0].vec[0] = placements.at[index].start[0];
                l->v[2].num = coop.round;
            }
        }
    return 1;
}

void nx_net_flush(nx_net *n) { assert(n), ++flushes; }

void nx_campaign_next(const char *map) { assert(!map), ++went_on; }
int nx_session_waits(void) { return side != HOST && state == NX_NET_JOINED; }
int nx_file_read(const char *path, size_t cap, unsigned char **data, size_t *len)
{
    assert((!strcmp(path, "mods/exit_wait.txt") || !strcmp(path, "mods/chat.txt")) && cap && data && len);
    return 0;
}
const char *nx_registry_active_mod(const nx_registry *r)
{
    (void)r;
    return NULL;
}

static const char *next_map;
const char *nx_registry_next(const nx_registry *r)
{
    (void)r;
    return next_map;
}

static char kept[8];
static char chat_setting[8], chat_temp[8];
static int short_write, fail_replace;
static int remove_kept(void *user, const char *path)
{
    (void)user;
    if (!strcmp(path, "mods/chat.txt.tmp")) {
        chat_temp[0] = 0;
        return 1;
    }
    assert(!strcmp(path, "mods/exit_wait.txt"));
    kept[0] = 0;
    return 1;
}
static int write_chat(void *user, const char *path, const void *data, size_t len)
{
    (void)user;
    assert(!strcmp(path, "mods/chat.txt.tmp") && data && len && len < sizeof chat_temp);
    if (*chat_temp)
        return 0;
    snprintf(chat_temp, sizeof chat_temp, "%.*s", (int)(short_write ? len / 2 : len), (const char *)data);
    return !short_write;
}
static int replace_chat(void *user, const char *from, const char *to)
{
    (void)user;
    assert(!strcmp(from, "mods/chat.txt.tmp") && !strcmp(to, "mods/chat.txt") && *chat_temp);
    if (fail_replace)
        return 0;
    strcpy(chat_setting, chat_temp);
    chat_temp[0] = 0;
    return 1;
}
const nx_save_io nx_file_io = {NULL, remove_kept, write_chat, replace_chat};
int nx_file_write(const char *path, const void *data, size_t len, int append)
{
    assert(!strcmp(path, "mods/exit_wait.txt") && data && len && len < 4 && !append);
    if (kept[0])
        return 0;
    snprintf(kept, sizeof kept, "%.*s", (int)len, (const char *)data);
    return 1;
}

static uint8_t no_drops, respawn;
static int32_t difficulty = 2;
static int32_t map_time;
static double shell_ratio = 1, drain_ratio = 1, floor_ratio = 1;
double nx_gamedata_ratio(const char *name)
{
    if (!strcmp(name, "gun_subgun.aim_speed"))
        return shell_ratio;
    if (!strcmp(name, "player.drain"))
        return drain_ratio;
    return !strcmp(name, "player.drain_above") ? floor_ratio : 1;
}

static uint32_t pad_buttons, raw_buttons;
static double pad_sticks[4], raw_sticks[4];

static void read_pad(void)
{
    pad_buttons = raw_buttons;
    memcpy(pad_sticks, raw_sticks, sizeof pad_sticks);
}

uint32_t nx_addr_of(const char *id)
{
    static float eye[3];
    return !strcmp(id, "level.end")    ? (uint32_t)(uintptr_t)&end_flag
           : !strcmp(id, "view.place") ? (uint32_t)(uintptr_t)eye
           : !strcmp(id, "input.pad_buttons") ? (uint32_t)(uintptr_t)&pad_buttons
           : !strcmp(id, "input.pad_sticks") ? (uint32_t)(uintptr_t)pad_sticks
           : !strcmp(id, "game.map_time") ? (uint32_t)(uintptr_t)&map_time
           : !strcmp(id, "game.state") ? (uint32_t)(uintptr_t)&game_state
           : !strcmp(id, "menu.open")  ? (uint32_t)(uintptr_t)&menu_open
           : !strcmp(id, "ui.screen")  ? (uint32_t)(uintptr_t)window
           : !strcmp(id, "skill.no_item_drop") ? (uint32_t)(uintptr_t)&no_drops
           : !strcmp(id, "skill.auto_respawn") ? (uint32_t)(uintptr_t)&respawn
           : !strcmp(id, "game.skill") ? (uint32_t)(uintptr_t)&difficulty
                                       : 0;
}
void *nx_engine_gd_global(uint32_t p, uint32_t n, int write)
{
    (void)n, (void)write;
    return (void *)(uintptr_t)p;
}
static int room_test, pane;
int nx_game_call(const char *id, const uint32_t *a, unsigned n, uint64_t *ret)
{
    if (!strcmp(id, "world.sight")) {
        float ray[6];
        assert(n == 6);
        memcpy(ray, a, sizeof ray);
        if (ray[3] == 1900 || ray[3] == 2100)
            sights |= ray[3] == 1900 ? 1u : 2u;
        *ret = (!room_test || ray[3] < 5050) && ((room_test && ray[3] > 4700 && ray[5] < -40) || ray[4] > -128);
        if (room_test == 2)
            *ret = ray[3] >= 4960 && ray[3] <= 5040 && ray[5] >= -40 && ray[5] <= 140 && ray[4] > -128;
        if (pane && *ret && (ray[2] >= 48) != (ray[5] >= 48))
            *ret = (unsigned)pane;
        return 0;
    }
    return -1;
}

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

int nx_body_read(nx_game_ent e, nx_body *b)
{
    *b = (nx_body){.feet = {at(e)->a.pos[0], at(e)->a.pos[1] - 2 * at(e)->a.half_height, at(e)->a.pos[2]}, .gun = 3};
    return 1;
}
int nx_body_wear(int who, nx_game_ent e, const nx_body *b)
{
    assert(who > 0 && who < NX_BODIES && at(e) && isfinite(b->yaw) && isfinite(b->speed) && b->lying >= 0 && b->lying <= 1);
    worn[who] = *b;
    at(e)->a.hp = BODY_HP;
    at(e)->a.target = UINT32_MAX;
    at(e)->monster = at(e)->a.asleep = 1;
    memcpy(at(e)->a.pos, b->feet, sizeof b->feet);
    at(e)->a.pos[1] += 128;
    return 1;
}
void nx_body_touched(nx_body_hurt hurt, nx_body_push push) { assert(hurt && push); }
static nx_body_fired pull;
static nx_body_shot flown[26 * NX_NET_PEERS_MAX];
static int nflown, sounded, flies;
#define SHOWN "xShownBull"
int nx_body_watch_shots(nx_body_fired fired)
{
    pull = fired;
    return 1;
}
static uint32_t put(const char *kind, float x, float hp);
int nx_body_shoot(int who, const nx_body_shot *shot, nx_game_ent *made)
{
    assert(who > 0 && who <= NX_NET_PEERS_MAX && nflown < (int)NX_COUNT(flown) && shot->kind >= 0 && shot->kind < NX_SHOTS);
    flown[nflown++] = *shot;
    assert(shot->kind != NX_SHOT_CHARGE);
    *made = flies ? world[put(SHOWN, shot->pos[0], 20)].a.ent : (nx_game_ent){0};
    return 1;
}
void nx_body_untouched(int on) { (void)on; }
static uint32_t showing;
uint32_t nx_body_showing(void) { return showing; }
void nx_body_sound(const char *name, const float at[3], float volume)
{
    assert(name && *name && isfinite(at[0]) && volume > 0);
    ++sounded;
}

static nx_use_sink use_sink;
static nx_lift lift;
static uint32_t pressed, ridden;
static int sent_tag, hands_full;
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
    nx_used u = {.ent = e, .kind = t->a.kind, .sends = t->wire.sends, .who = who};
    memcpy(u.start, t->a.start, sizeof u.start);
    nx_engine_param(e, u.param);
    t->live = strcmp(t->a.kind, "xItem") || hands_full;
    if (use_sink)
        use_sink(&u);
    return 1;
}
static int refuses_keys, granted;
int nx_engine_take(nx_game_ent e)
{
    thing *t = at(e);
    if (!t || refuses_keys)
        return 0;
    assert(!memcmp(t->a.pos, world[1].a.pos, sizeof t->a.pos));
    ++granted;
    nx_engine_use(e, 1);
    t->live = 0;
    return 1;
}
int nx_engine_param(nx_game_ent e, char out[65])
{
    if (!at(e))
        return 0;
    strcpy(out, at(e)->param ? at(e)->param : "");
    return 1;
}
int nx_engine_wire(nx_game_ent e, nx_wire *w, int write)
{
    if (!at(e))
        return 0;
    if (write) {
        at(e)->wire.tag = w->tag;
        at(e)->wire.sends = w->sends;
    } else
        *w = at(e)->wire;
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

static int frames = 100;
int nx_engine_frames(nx_game_ent e) { return at(e) ? frames : 0; }

static uint16_t fixture_row(nx_game_ent ent)
{
    for (uint16_t i = 0; i < placements.count; ++i)
        if (coop_same_ent(placements.at[i].ent, ent))
            return i;
    return COOP_NONE;
}

static void place_at(unsigned i, uint32_t id)
{
    assert(i < COOP_ROWS);
    nx_actor *a = &world[id].a;
    placements.at[i] = (coop_row){.ent = a->ent, .roots = 1, .seen = 1};
    strcpy(placements.at[i].name, a->kind);
    memcpy(placements.at[i].start, a->start, 12);
}

static uint32_t put(const char *kind, float x, float hp)
{
    static uint32_t gen;
    for (uint32_t i = 1; i < WORLD; ++i)
        if (!world[i].live) {
            world[i] = (thing){.live = 1};
            world[i].a = (nx_actor){.ent = {i, ++gen}, .kind = kind, .pos = {x, 0, 0}, .start = {x, 0, 0},
                                    .hp = hp, .hp_max = hp, .target = 1, .half_height = 64};
            world[i].wire.ready = coop_usable(kind);
            if (coop_usable(kind) || coop_monster(kind))
                place_at(i, i);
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
static int send_tag(void *user, const char *tag)
{
    (void)user;
    sent_tag = sent_tag ? -1 : atoi(tag);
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
static int alive(void *user, uint32_t i)
{
    return generation(user, i) && world[i].a.hp > 0;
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
    strcat(lines, s);
    assert(strlen(lines) < sizeof lines - 300);
}
static void rect(void *user, float x, float y, float w, float h, uint32_t color)
{
    (void)user, (void)color;
    assert(isfinite(x) && isfinite(y) && w > 0 && h > 0);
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
    lift = (nx_lift){0, 0, 1, 0};
    end_flag = 0;
    memset(&placements, 0, sizeof placements);
    placements.find = fixture_row;
    placements.valid = 1;
    placements.count = COOP_ROWS;
    coop.loads = coop.round = 0;
    nx_coop_round();
    people[HOST].proof = 2;
    assert(put("Player", 0, 200) == 1);
}
static void run(int ticks)
{
    while (ticks--) {
        now += 16;
        nx_coop_frame(session, 1, 1);
    }
}
static int told_of(const letter *l, int id, coop_told *t, size_t *at)
{
    size_t took;
    *at = 3;
    for (int i = 0; i < l->blob[2] && (took = coop_told_person((const uint8_t *)l->blob + *at, l->v[0].len - *at, t)); ++i, *at += took)
        if (t->id == id)
            return 1;
    return 0;
}
static coop_told told_by(const letter *l, int id)
{
    coop_told t;
    size_t where;
    int found = told_of(l, id, &t, &where);
    assert(found);
    return t;
}
static letter telling(const letter *l, coop_told t)
{
    letter out = {.msg = PEOPLE, .n = 1, .to = l->to};
    size_t len = 3, at = 3, took;
    coop_told old;
    memcpy(out.blob, l->blob, 3);
    for (int i = 0; i < l->blob[2]; ++i, at += took) {
        took = coop_told_person((const uint8_t *)l->blob + at, l->v[0].len - at, &old);
        assert(took);
        if (!t.load && old.id == t.id)
            t.load = old.load;
        len += coop_tell_person((uint8_t *)out.blob + len, old.id == t.id ? &t : &old);
    }
    memcpy(out.blob + len, l->blob + at, l->v[0].len - at);
    out.v[0].len = len + l->v[0].len - at;
    return out;
}
static void fixture_message(int id, int msg, const nx_net_value *v, int n)
{
    if (msg == USE && n == 4) {
        uint32_t round = (uint32_t)v[2].num, load = side == HOST ? people[id].load : coop.loads;
        uint16_t index = COOP_NONE, turn = (uint16_t)v[3].num;
        uint8_t b[13];
        for (uint16_t i = 0; i < placements.count; ++i)
            if (placements.at[i].seen && v[1].str && !strcmp(placements.at[i].name, v[1].str) &&
                placements.at[i].start[0] == v[0].vec[0]) {
                index = i;
                break;
            }
        memcpy(b, &round, 4);
        memcpy(b + 4, &load, 4);
        memcpy(b + 8, &index, 2);
        b[10] = !v[1].str ? 0 : !strncmp(v[1].str, "xTrig", 5) ? 2 : strstr(v[1].str, "Item") ? 3 : 1;
        memcpy(b + 11, &turn, 2);
        nx_coop_message(id, USE, &(nx_net_value){.str = (const char *)b, .len = sizeof b}, 1);
        return;
    }
    nx_coop_message(id, msg, v, n);
    if (msg == PEOPLE && side == HOST)
        people[id].proof = 2;
}

static void say(int id, const letter *l)
{
    letter sent = *l;
    uint16_t stamp = coop_stamp((double)now);
    if (l->msg != PEOPLE) {
        fixture_message(id, l->msg, l->v, l->n);
        return;
    }
    memcpy(sent.blob, &stamp, 2);
    sent.v[0].str = sent.blob;
    fixture_message(id, PEOPLE, sent.v, 1);
}
static void deliver(const letter *from, int n)
{
    for (int i = 0; i < n; ++i)
        say(side == HOST ? JOINER : HOST, &from[i]);
}
static void keep_saying(const letter *l, int ticks)
{
    for (int i = 0; i < ticks; ++i) {
        if (i % 2 == 0)
            deliver(l, 1);
        run(1);
    }
}
static const letter *last(int msg)
{
    for (int i = nmail; i--;)
        if (mail[i].msg == msg)
            return &mail[i];
    return NULL;
}
static int count_of(int msg)
{
    int n = 0;
    for (int i = 0; i < nmail; ++i)
        n += mail[i].msg == msg;
    return n;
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
        fixture_message(JOINER, shot->msg, shot->v, shot->n);
    for (int i = 0; i < nmail; ++i)
        n += mail[i].msg == shot->msg && mail[i].to == id;
    return n;
}

static void press(int from, letter *shot, int times)
{
    shot->v[3].num = 0;
    for (int i = 0; i < times; ++i, shot->v[3].num = i) {
        people[from].heard = now;
        fixture_message(from, shot->msg, shot->v, shot->n);
        if (i % 20 == 19) {
            nmail = 0;
            run(60);
        }
    }
}

#include "coop_beasts.inc"

static int told(int id, const letter *hello, int msg, float x, int *all)
{
    int same = 0;
    *all = 0;
    for (int turn = 0; turn < 60; ++turn) {
        nmail = 0;
        say(id, hello);
        run(20);
        for (int i = 0; i < nmail; ++i)
            if (mail[i].msg == msg && mail[i].to == id) {
                ++*all;
                same += mail[i].v[0].vec[0] == x;
            }
    }
    return same;
}

static void walked_on(const letter *hello)
{
    static const char *const kinds[] = {"xSwitch", "xWalkItem"};
    begin(HOST);
    now += 100000;
    uint32_t lever = put("xSwitch", 40, 10), key = put("xWalkItem", 50, 10);
    world[key].param = "red key";
    world[key].a.pos[0] = 9000;
    say(JOINER, hello);
    run(60);
    pressed = 0;
    granted = 0;
    coop_told t = told_by(hello, JOINER);
    for (int i = 0; i < 2; ++i)
        fixture_message(JOINER, USE, (nx_net_value[4]){{.vec = {40 + 10.0 * i}}, {.str = kinds[i], .len = strlen(kinds[i])}, {.num = coop.round}, {.num = 0}}, 4);
    t.pos[0] = 5000;
    letter far = telling(hello, t);
    say(JOINER, &far);
    assert(!pressed && !granted);
    run(1);
    assert(pressed == lever);
    run(1);
    assert(granted == 1);
    fixture_message(JOINER, USE, (nx_net_value[4]){{.vec = {40}}, {.str = "xSwitch", .len = 7}, {.num = coop.round}, {.num = 1}}, 4);
    pressed = 0;
    run(2);
    assert(pressed == lever);
}

static void uses(const letter *hello, int ready, int use)
{
    int all;
    letter shot = {.msg = use, .n = 4};
    begin(HOST);
    now += 100000;
    pressed = 0;
    uint32_t lever = put("xSwitch", 40, 10), other = put("xSwitch", 400, 10);
    say(JOINER, hello);
    run(60);
    shot.v[1].str = "xSwitch";
    shot.v[1].len = 7;
    shot.v[2].num = last(ready)->v[1].num;
    shot.v[0].vec[0] = -5000;
    press(JOINER, &shot, 1200);
    assert(!pressed);
    shot.v[0].vec[0] = 40;
    press(JOINER, &shot, 1200);
    if (!(people[JOINER].flags & ALIVE)) {
        assert(!pressed);
        return;
    }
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
    people[JOINER].heard = people[THIRD].heard = now;
    for (int i = 0; i < 24; ++i) {
        shot.v[3].num = 1200 + i;
        fixture_message(JOINER, shot.msg, shot.v, shot.n);
    }
    shot.v[0].vec[0] = 400;
    shot.v[3].num = 2;
    fixture_message(THIRD, shot.msg, shot.v, shot.n);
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
    static unsigned sent;
    letter push = *shot;
    nmail = 0;
    for (int i = 0; i < ticks; ++i) {
        for (int id = JOINER; id <= FOURTH; ++id)
            say(id, hello);
        if (from && (other || i % 2)) {
            push.v[3].num = sent++ & 127;
            push.v[0].vec[0] = shot->v[0].vec[0] + (float)(other ? 0 : 5 * (i / 2 % 60));
            fixture_message(other && i % 2 ? other : from, push.msg, push.v, push.n);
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
    enum { DOOR = 40, FAR = 300 };
    letter shot = {.msg = use, .n = 4}, honest, begun;
    int times, all;
    present = 5;
    begin(HOST);
    now += 100000;
    put("xSwitch", DOOR, 10);
    put("xSwitch", FAR, 10);
    for (int i = 0; i < 60; ++i)
        put("xSwitch", (float)(100 + 5 * i), 10);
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
    fixture_message(THIRD, honest.msg, honest.v, honest.n);
    stay(hello, &shot, 0, 0, 30);
    assert(first_told(FOURTH, use, FAR, &times) == 1 && times == 1);
    assert(first_told(5, use, FAR, &times) == 1 && times == 1);

    honest.v[3].num = 1;
    shot.v[0].vec[0] = 100;
    for (int i = 0; i < 12; ++i)
        stay(hello, &shot, JOINER, 0, 60);
    fixture_message(THIRD, honest.msg, honest.v, honest.n);
    stay(hello, &shot, JOINER, 0, 60);
    int first = first_told(FOURTH, use, FAR, &times);
    assert(first >= 1 && first <= 3 && times == 1);
    nx_engine_use(world[3].a.ent, 1);
    stay(hello, &shot, JOINER, 0, 60);
    first = first_told(FOURTH, use, FAR, &times);
    assert(first >= 1 && first <= 3 && times == 1);
    present = THIRD;
    return begun;
}

static void burst_from_host(letter go, int use)
{
    letter shot = {.msg = use, .n = 4};
    int seen = 0;
    begin(JOINER);
    for (int i = 0; i < 60; ++i)
        put("xSwitch", (float)(1000 + 20 * i), 10);
    nmail = 0;
    run(120);
    go.v[0].num = told_by(last(PEOPLE), JOINER).load;
    fixture_message(HOST, go.msg, go.v, go.n);
    shot.v[1].str = "xSwitch";
    shot.v[1].len = 7;
    shot.v[2].num = go.v[1].num;
    for (int i = 0; i < 60; ++i) {
        shot.v[0].vec[0] = 1000 + 20 * i;
        fixture_message(HOST, shot.msg, shot.v, shot.n);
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
        say(id, hello);
    nmail = 0;
    run(60);
}

#include "coop_lifts.inc"
#include "coop_exit.inc"

static void leaves_room(const letter *hello, int ready, int use, int ride)
{
    letter press_it = {.msg = use, .n = 4}, lifted = {.msg = ride, .n = 4};
    begin(HOST);
    now += 100000;
    put("xTrigMulti", 40, 10);
    put("xSwitch", 400, 10);
    put("xDoorUse", 60, 10);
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
    fixture_message(JOINER, press_it.msg, press_it.v, press_it.n);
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
    assert(!passed(&press_it, THIRD, 20) && passed(&lifted, THIRD, 1) == 1);
    nmail = 0;
    fixture_message(THIRD, lifted.msg, lifted.v, lifted.n);
    assert(last(ride) && last(ride)->to == JOINER);
    left = 100;
}

static uint32_t wire(const char *kind, float x, int tag, int sends, int off)
{
    uint32_t i = put(kind, x, 10);
    world[i].wire = (nx_wire){.tag = tag, .sends = sends, .off = off, .ready = coop_usable(kind)};
    return i;
}

static void shut_behind(const letter *hello, int ready, int use)
{
    letter theirs = {.msg = use, .n = 4};
    begin(HOST);
    now += 100000;
    uint32_t box = wire("xTrig", 40, 0, 31, 0), late = wire("xTrig", 400, 0, 30, 0), mine = wire("xTrig", 800, 0, 33, 0);
    uint32_t behind = wire("xEnergyDoor", 50, 31, 0, 1), ahead = wire("xEnergyDoor", 60, 31, 0, 0);
    uint32_t after = wire("xEnergyDoor", 70, 32, 0, 1), own = wire("xEnergyDoor", 80, 33, 0, 1), dark = wire("xEnergyDoor", 90, 0, 0, 1);
    wire("xTimeTrig", 100, 30, 34, 0);
    wire("xTimeTrig", 110, 34, 32, 0);
    wire("xTimeTrig", 120, 32, 30, 0);
    greet(hello);
    theirs.v[0].vec[0] = 40;
    theirs.v[1].str = "xTrig";
    theirs.v[1].len = 5;
    theirs.v[2].num = last(ready)->v[1].num;
    deliver(&theirs, 1);
    greet(hello);
    assert(pressed == box && world[behind].wire.tag == INT32_MAX && world[ahead].wire.tag == 31 && world[after].wire.tag == 32);
    theirs.v[0].vec[0] = 400;
    deliver(&theirs, 1);
    greet(hello);
    assert(pressed == late && world[after].wire.tag == INT32_MAX && !world[dark].wire.tag);
    nmail = 0;
    nx_engine_use(world[mine].a.ent, 1);
    greet(hello);
    assert(world[own].wire.tag == 33 && last(use) && last(use)->v[0].vec[0] == 800);
    uint32_t button = wire("xSwitch", 220, 0, 41, 0), own_press = wire("xTimeTrig", 1210, 41, 40, 0);
    uint32_t any_press = wire("xTimeTrig", 1220, 41, 40, 0);
    strcpy(world[own_press].wire.name, "own");
    theirs.v[0].vec[0] = 220;
    theirs.v[1].str = "xSwitch";
    theirs.v[1].len = 7;
    greet(hello);
    deliver(&theirs, 1);
    run(20);
    assert(pressed == button && world[own_press].wire.tag != 41 && world[any_press].wire.tag == 41);
    run(70);
    assert(world[own_press].wire.tag == 41);
    people[JOINER].heard = now;
    theirs.v[3].num = 1;
    deliver(&theirs, 1);
    run(20);
    assert(world[own_press].wire.tag != 41);
    nx_engine_use(world[button].a.ent, 1);
    assert(world[own_press].wire.tag == 41);
    people[JOINER].heard = now;
    pressed = 0;
}

static void gun_opens(const letter *hello, int ready, int use)
{
    letter theirs = {.msg = use, .n = 4};
    begin(HOST);
    now += 100000;
    uint32_t gun = put("xItem", 40, 10), field = wire("xEnergyDoor", 50, 25, 0, 1), own = wire("xTimeTrig", 60, 25, 40, 0);
    uint32_t mine = put("xItem", 400, 10), plain = put("xItem", 800, 10);
    world[gun].param = world[mine].param = world[plain].param = "gun_subgun";
    world[gun].wire.sends = world[mine].wire.sends = 25;
    strcpy(world[own].wire.name, "own");
    greet(hello);
    theirs.v[0].vec[0] = 800;
    theirs.v[1].str = "xItem";
    theirs.v[1].len = 5;
    theirs.v[2].num = last(ready)->v[1].num;
    nmail = pressed = sent_tag = 0;
    deliver(&theirs, 1);
    run(3);
    assert(!sent_tag && !last(use));
    theirs.v[0].vec[0] = 40;
    deliver(&theirs, 1);
    run(3);
    assert(last(use) && last(use)->to == THIRD && sent_tag == 25 && !pressed);
    assert(world[gun].live && world[gun].a.pos[0] == 40 && !world[gun].wire.sends);
    assert(world[field].wire.tag == INT32_MAX && world[own].wire.tag == ~25);
    greet(hello);
    sent_tag = nmail = 0;
    deliver(&theirs, 1);
    nx_engine_use(world[gun].a.ent, 1);
    run(3);
    assert(!sent_tag && !last(use) && !world[gun].live && world[own].wire.tag == 25);
    hands_full = 1;
    nx_engine_use(world[mine].a.ent, 1);
    hands_full = 0;
    nx_engine_use(world[plain].a.ent, 1);
    run(3);
    assert(!last(use) && !world[plain].live && world[mine].live);
    nx_engine_use(world[mine].a.ent, 1);
    run(3);
    assert(last(use) && last(use)->v[0].vec[0] == 400 && !sent_tag);
    pressed = 0;
}

static void code_opens(const letter *hello, int use)
{
    letter theirs = {.msg = use, .n = 4};
    begin(HOST);
    now += 100000;
    uint32_t mine = wire("xNumPad", 40, 0, 25, 0), other = wire("xNumPad", 400, 0, 26, 0), solved = wire("xNumPad", 800, 0, 27, 0);
    world[solved].wire.ready = 0;
    greet(hello);
    nmail = pressed = sent_tag = 0;
    run(20);
    assert(!last(use));
    world[mine].wire.ready = 0;
    run(20);
    assert(last(use) && last(use)->v[0].vec[0] == 40 && !world[mine].wire.sends && !sent_tag);
    theirs.v[1].str = "xNumPad";
    theirs.v[1].len = 7;
    theirs.v[2].num = coop.round;
    theirs.v[3].num = 1;
    theirs.v[0].vec[0] = 40;
    deliver(&theirs, 1);
    run(3);
    assert(!sent_tag);
    theirs.v[3].num = 0;
    theirs.v[0].vec[0] = 800;
    deliver(&theirs, 1);
    run(3);
    assert(!sent_tag && world[solved].wire.sends == 27);
    theirs.v[0].vec[0] = 400;
    greet(hello);
    nmail = 0;
    deliver(&theirs, 1);
    run(3);
    assert(last(use) && last(use)->to == THIRD && sent_tag == 26 && !pressed && !world[other].wire.sends);
    nmail = sent_tag = 0;
    world[other].wire.ready = 0;
    run(20);
    assert(!last(use) && !sent_tag);
}

static void rides(const letter *hello, int ready, int ride)
{
    letter shot = {.msg = ride, .n = 4};
    begin(HOST);
    now += 100000;
    put("xDoorUse", 60, 10);
    for (int id = JOINER; id <= THIRD; ++id)
        say(id, hello);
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

static void bad_people(const letter *hello)
{
    coop_told t = told_by(hello, JOINER), back;
    uint8_t good[COOP_PERSON_BYTES], bad[COOP_PERSON_BYTES];
    float wrong[] = {NAN, INFINITY, 2e6f};
    t.yaw = -3.0f;
    t.pitch = 1.2f;
    assert(coop_tell_person(good, &t) == sizeof good && coop_told_person(good, sizeof good, &back) == sizeof good);
    assert(fabsf(back.yaw - t.yaw) < 1e-4f && fabsf(back.pitch - t.pitch) < 0.0063f && back.hp == t.hp && back.gun == t.gun);
    for (size_t n = 0; n < sizeof good; ++n)
        assert(!coop_told_person(good, n, &back));
    for (int i = 0; i < 3; ++i) {
        memcpy(bad, good, sizeof bad);
        memcpy(bad + 8 + 4 * i, &wrong[i], 4);
        assert(!coop_told_person(bad, sizeof bad, &back));
    }
    memcpy(bad, good, sizeof bad);
    bad[0] = 0;
    assert(!coop_told_person(bad, sizeof bad, &back));
    bad[0] = NX_NET_PEERS_MAX + 1;
    assert(!coop_told_person(bad, sizeof bad, &back));
    letter noise = {.msg = PEOPLE, .n = 1};
    begin(HOST);
    srand(7);
    for (int i = 0; i < 20000; ++i) {
        noise.v[0].len = (size_t)(rand() % 60);
        for (size_t j = 0; j < noise.v[0].len; ++j)
            noise.blob[j] = (char)rand();
        noise.v[0].str = noise.blob;
        fixture_message(JOINER, PEOPLE, noise.v, 1);
        if (i % 16 == 0)
            run(1);
    }
    nx_coop_left(JOINER);
}

static int shots_in(const letter *l)
{
    coop_told t;
    size_t at;
    told_of(l, 0, &t, &at);
    return l->msg == PEOPLE && at < l->v[0].len ? l->blob[at] : 0;
}

static void fired(void)
{
    static letter told[64], hello;
    int n = 0, with = 0;
    nx_body_shot s = {.kind = NX_SHOT_SHELL, .pos = {5, 13, 0}};
    begin(JOINER);
    run(10);
    hello = *last(PEOPLE);
    nmail = nflown = sounded = 0;
    for (int i = 0; i < 13; ++i) {
        memcpy(s.speed, (float[3]){(float)i, (float)-i, 300}, sizeof s.speed);
        pull(&s);
    }
    s.kind = NX_SHOT_PLASMA;
    memcpy(s.speed, (float[3]){-50, 0, -50}, sizeof s.speed);
    pull(&s);
    run(20);
    for (int i = 0; i < nmail; ++i)
        if (mail[i].msg == PEOPLE)
            told[n++] = mail[i];
    begin(HOST);
    keep_saying(&hello, 30);
    nmail = 0;
    for (int i = 0; i < n; ++i) {
        assert(shots_in(&told[i]) == 0 || shots_in(&told[i]) == 2);
        if (shots_in(&told[i]) && ++with == 1)
            continue;
        say(JOINER, &told[i]);
        assert(with > 2 || !nflown || !shots_in(&told[i]));
        run(2);
    }
    assert(with == 2);
    run(12);
    assert(nflown == 14 && sounded == 2);
    assert(flown[3].kind == NX_SHOT_SHELL && fabsf(flown[3].speed[0] - 3) < 0.1f && fabsf(flown[3].speed[1] + 3) < 0.1f &&
           fabsf(flown[3].speed[2] - 300) < 0.5f && flown[3].pos[0] == 5);
    assert(flown[13].kind == NX_SHOT_PLASMA && fabsf(flown[13].speed[0] + 50) < 0.1f);
    with = 0;
    for (int i = 0; i < nmail; ++i)
        with += shots_in(&mail[i]) == 2;
    assert(with == 2);
    coop_fired f = {.id = JOINER, .n = 2, .speed = 10}, back;
    uint8_t good[COOP_FIRED_BYTES + 8], bad[sizeof good];
    float wrong[] = {NAN, INFINITY, -1, 0, 1e9f};
    assert(coop_tell_fired(good, &f) == sizeof good && coop_told_fired(good, sizeof good, &back) == sizeof good);
    for (size_t i = 0; i < sizeof good; ++i)
        assert(!coop_told_fired(good, i, &back));
    for (size_t i = 0; i < NX_COUNT(wrong); ++i) {
        memcpy(bad, good, sizeof bad);
        memcpy(bad + 16, &wrong[i], 4);
        assert(!coop_told_fired(bad, sizeof bad, &back));
    }
    memcpy(bad, good, sizeof bad);
    bad[20] = COOP_PELLETS + 1;
    assert(!coop_told_fired(bad, sizeof bad, &back));
}

static letter firing(const letter *hello, coop_fired f, int times)
{
    letter l = *hello;
    size_t len = 3, took;
    coop_told t;
    static unsigned seq;
    while ((took = len < l.v[0].len - 1 ? coop_told_person((const uint8_t *)l.blob + len, l.v[0].len - len, &t) : 0))
        len += took;
    l.blob[len++] = (char)times;
    for (int i = 0; i < times; ++i) {
        f.seq = ++seq & 255;
        len += coop_tell_fired((uint8_t *)l.blob + len, &f);
    }
    l.v[0].len = len;
    return l;
}

static void changed_numbers(const letter *hello)
{
    coop_fired shot = {.id = JOINER, .kind = NX_SHOT_SHELL, .n = 1, .speed = 80, .pos = {5, 13, 0}};
    begin(HOST);
    now += 100000;
    keep_saying(hello, 30);
    nflown = 0;
    letter slow = firing(hello, shot, 1);
    say(JOINER, &slow);
    run(12);
    assert(!nflown);
    shell_ratio = 0.5;
    slow = firing(hello, shot, 1);
    say(JOINER, &slow);
    run(12);
    assert(nflown == 1 && flown[0].kind == NX_SHOT_SHELL);
    shell_ratio = 1;

    floor_ratio = 0.5;
    drain_ratio = 2;
    world[1].a.hp = 180;
    run(6);
    unsigned before = told_by(last(PEOPLE), HOST).hits;
    map_time += 50;
    world[1].a.hp = 178.4f;
    run(6);
    assert(told_by(last(PEOPLE), HOST).hp == 178);
    assert(told_by(last(PEOPLE), HOST).hits == before);
    drain_ratio = 0;
    map_time += 50;
    world[1].a.hp = 177;
    run(6);
    assert(told_by(last(PEOPLE), HOST).hits == ((before + 1) & 15));
    drain_ratio = floor_ratio = 1;
    world[1].a.hp = 0.4f;
    run(6);
    coop_told alive = told_by(last(PEOPLE), HOST);
    assert(alive.hp == 1 && (alive.flags & ALIVE));
}

static void lights_up(const letter *hello)
{
    for (int kind = 0; kind < NX_SHOTS; ++kind) {
        letter l = firing(hello, (coop_fired){.id = JOINER, .kind = kind, .n = 1, .speed = 200, .pos = {5, 13, 0}}, 1);
        int muzzle = kind <= NX_SHOT_BOLT, lit = 0, strokes = 0;
        begin(HOST);
        now += 100000;
        nflown = 0;
        keep_saying(hello, 30);
        float red = worn[JOINER].colour[0];
        say(JOINER, &l);
        for (int step = 0; step < 40; ++step) {
            keep_saying(hello, 1);
            assert((worn[JOINER].flash > 0) == (worn[JOINER].colour[0] > red));
            lit += worn[JOINER].flash > 0;
            strokes += worn[JOINER].stroke > 0.01f;
        }
        assert(lit == (muzzle ? 3 : 0) && strokes == (kind == NX_SHOT_TOOL || kind == NX_SHOT_SWING ? STROKE - 1 : 0));
        assert(worn[JOINER].stroke == 0 && worn[JOINER].colour[0] == red);
    }
}

static struct {
    int made, most, relayed;
} seen;

static void fires(const letter *hello, coop_fired f, int times, int every, int lasts)
{
    static int ends[WORLD];
    begin(HOST);
    now += 100000;
    memset(ends, 0, sizeof ends);
    memset(&seen, 0, sizeof seen);
    keep_saying(hello, 30);
    flies = 1;
    for (int step = 0; step < 600; ++step) {
        letter l = firing(hello, f, step % every ? 0 : times);
        say(JOINER, &l);
        nflown = nmail = 0;
        run(1);
        seen.made += nflown;
        for (int i = 0; i < nmail; ++i)
            seen.relayed += shots_in(&mail[i]);
        for (int i = 1; i < WORLD; ++i) {
            if (!world[i].live || strcmp(world[i].a.kind, SHOWN))
                ends[i] = 0;
            else if (!ends[i])
                ends[i] = step + lasts;
            else if (step >= ends[i])
                world[i].live = 0;
        }
        seen.most = count(SHOWN) > seen.most ? count(SHOWN) : seen.most;
    }
    flies = 0;
}

static void floods(const letter *hello)
{
    static const struct {
        coop_fired f;
        int every, lasts, made;
    } honest[] = {{{.kind = NX_SHOT_FLAME, .n = 1, .speed = 38}, 1, 100, 590},
                  {{.kind = NX_SHOT_FLOW, .n = 1, .speed = 80}, 1, 50, 590},
                  {{.kind = NX_SHOT_SHELL, .n = COOP_PELLETS, .speed = 300}, 35, 50, 17 * COOP_PELLETS},
                  {{.kind = NX_SHOT_PLASMA, .n = 1, .speed = 37}, 9, 480, 65},
                  {{.kind = NX_SHOT_GRENADE, .n = 1, .speed = 20}, 39, 240, 15},
                  {{.kind = NX_SHOT_BOLT, .n = 1, .speed = 128}, 56, 5, 11},
                  {{.kind = NX_SHOT_FIRE, .n = 1, .speed = 400}, 130, 400, 5}};
    static const struct {
        coop_fired f;
        int most, made;
    } hostile[] = {{{.kind = NX_SHOT_FIRE, .n = COOP_PELLETS, .speed = 1000}, 0, 0},
                   {{.kind = NX_SHOT_FIRE, .n = 1, .speed = 1000}, 13, 120},
                   {{.kind = NX_SHOT_SHELL, .n = COOP_PELLETS, .speed = 0.01f}, 0, 0},
                   {{.kind = NX_SHOT_SHELL, .n = COOP_PELLETS, .speed = 160}, 201 + COOP_PELLETS, 1900},
                   {{.kind = NX_SHOT_PLASMA, .n = 1, .speed = 20}, 68, 640},
                   {{.kind = NX_SHOT_ROCKET, .n = 1, .speed = 30}, 26, 240}};
    for (size_t i = 0; i < NX_COUNT(honest); ++i) {
        coop_fired f = honest[i].f;
        f.id = JOINER;
        fires(hello, f, 1, honest[i].every, honest[i].lasts);
        assert(seen.made >= honest[i].made && !tally.shed);
    }
    for (size_t i = 0; i < NX_COUNT(hostile); ++i) {
        coop_fired f = hostile[i].f;
        f.id = JOINER;
        fires(hello, f, 5, 1, 100000);
        assert(seen.most <= hostile[i].most && seen.made <= hostile[i].made && tally.shed > 500);
        assert(seen.relayed * f.n <= 2 * hostile[i].made + 4 * COOP_PELLETS);
    }
}

static void exit_from_afar(const letter *hello, int ready, int use, int ended)
{
    letter shot = {.msg = use, .n = 4};
    begin(HOST);
    present = 2;
    world[put("xSwitch", 4000, 10)].param = "exit";
    nmail = 0;
    deliver(hello, 1);
    run(30);
    shot.v[0].vec[0] = 4000;
    shot.v[1].str = "xSwitch";
    shot.v[1].len = 7;
    shot.v[2].num = last(ready)->v[1].num;
    nmail = 0;
    people[JOINER].pos[0] = 4000;
    deliver(&shot, 1);
    run(4);
    assert(!end_flag && last(ended) && last(ended)->v[3].num == JOINER);
    assert(!strcmp(logged, "Player 2 is at the exit.") && drew("Player is at the exit. The level ends in 10 s."));
    end_flag = 3;
    run(1);
    assert(end_flag == 3 && !strcmp(logged, "Player 2 ended the level."));
    present = 3;
    end_flag = 0;
}

static void marked_players(const letter *host_says)
{
    nx_game_ent found[2];
    double hp;
    nmail = 0;
    begin(JOINER);
    assert(nx_coop_peer(NULL, world[1].a.ent) == JOINER);
    nx_coop_set_down(NULL, 0, 1);
    run(4);
    letter down = *last(PEOPLE);
    coop_told t = told_by(&down, JOINER);
    assert((t.flags & PRESENT) && !(t.flags & ALIVE) && t.hp == 200);
    nx_net_value ready[3] = {{.num = t.load}, {.num = coop.round}};
    fixture_message(HOST, READY, ready, 3);
    keep_saying(host_says, 40);
    assert(world[1].a.pos[0] == 0 && world[1].a.hp == 200);
    nx_coop_set_down(NULL, 0, 0);
    keep_saying(host_says, 10);
    assert(world[1].a.pos[0] == 0);
    letter up = *last(PEOPLE);
    assert(told_by(&up, JOINER).flags & ALIVE);
    letter menu = telling(host_says, (coop_told){.id = HOST, .flags = AWAY});
    for (int turn = 0; turn < 2; ++turn) {
        keep_saying(host_says, 10);
        assert(!drew("is in the main menu."));
        keep_saying(&menu, 10);
        assert(drew("Host is in the main menu."));
        nx_coop_say("");
        keep_saying(&menu, 10);
        assert(!drew("is in the main menu.") && drew("Host in the menu"));
    }

    begin(HOST);
    uint32_t brute = beast("xBrute", 100, 60);
    keep_saying(&up, 12);
    assert(nx_coop_peer(NULL, world[1].a.ent) == HOST && !nx_coop_peer(NULL, world[brute].a.ent));
    assert(nx_coop_people(found, 2) == 1 && nx_coop_peer(NULL, found[0]) == JOINER);
    assert(world[brute].a.target == 1);
    nx_coop_set_down(NULL, 0, 1);
    nx_coop_set_down(NULL, 1, 1);
    nx_coop_set_down(NULL, 1, 1);
    nx_coop_set_down(NULL, 0, 0);
    keep_saying(&up, 12);
    assert(!(told_by(last(PEOPLE), HOST).flags & ALIVE) && world[brute].a.target == found[0].index);
    keep_saying(&down, 40);
    assert(worn[JOINER].lying == 1 && drew("down") && !nx_coop_people(found, 2));
    assert(nx_coop_peer(NULL, found[0]) == JOINER && nx_coop_person(found[0].index, &hp) == JOINER && hp == 0);
    assert(world[brute].a.target == found[0].index && !nx_coop_down(JOINER));
    nx_coop_set_down(NULL, 1, 0);
    keep_saying(&down, 12);
    assert((told_by(last(PEOPLE), HOST).flags & ALIVE) && world[brute].a.target == 1);
    say(JOINER, &up);
    coop_track *track = &people[JOINER].track;
    assert(!track->known[track->n - 1].jump);
    run(12);
    assert(!worn[JOINER].lying && nx_coop_people(found, 2) == 1);

    nx_coop_set_down(NULL, 0, 1);
    world[1].a.hp = 0;
    run(1);
    world[1].a.hp = 200;
    run(4);
    assert(told_by(last(PEOPLE), HOST).flags & ALIVE);
    nx_coop_set_down(NULL, 0, 1);
    nmail = flushes = 0;
    nx_coop_round();
    assert(count_of(PEOPLE) == 3 && flushes == 3 && !told_by(last(PEOPLE), HOST).flags);
    run(4);
    assert(told_by(last(PEOPLE), HOST).flags & ALIVE);
    nx_coop_set_down(NULL, 0, 1);
    state = NX_NET_NONE;
    run(1);
    assert(!coop.down && !nx_coop_peer(NULL, world[1].a.ent));

    meets(&down, HOST);
    press_button();
    assert(end_flag == 3);
    meets(&up, HOST);
    nx_coop_set_down(NULL, 0, 1);
    letter exit = end_letter(5, 0, JOINER);
    say(JOINER, &exit);
    run(1);
    assert(end_flag == 5);

    begin(HOST);
    ridden = 0;
    lift = (nx_lift){0, 0, 1, 0};
    put("xVator", LIFT_X, 10);
    t.flags |= RIDING;
    t.lift = coop_mark("xVator", (float[3]){LIFT_X, 0, 0}) & 0xffff;
    letter riding = telling(&down, t);
    carries(&riding, 40);
    assert(lift.up && !lift.still);
    guests_may_only_hit(&down);
    a_guest_gets_his_kill(&down);
    uses(&down, READY, USE);
}

#include "coop_group.inc"
#include "coop_breakables.inc"
#include "coop_rows.inc"
#include "coop_charges.inc"
#include "coop_chat.inc"

int main(void)
{
    static letter hello, host_says, box[MAIL], shot, begun;
    int n;
    nx.ctx = &ctx;
    ctx.in_level = 1;
    nx.api = (nx_game_api){.player_get = player, .ent_gen = generation, .ent_ori = look, .spawn = spawn, .ui_text = text,
                           .ui_rect = rect, .trigger = send_tag, .ent_alive = alive};
    assert(nx_coop_define(session, 3) && messages == CHAT + 1);
    state = NX_NET_JOINED;
    assert(!drew("Step aside"));
    ctx.in_level = 0;
    assert(!drew("Step aside"));
    ctx.in_level = 1;

    begin(JOINER);
    run(10);
    assert(last(PEOPLE) && !last(HIT));
    hello = *last(PEOPLE);

    nmail = 0;
    begin(HOST);
    uint32_t brute = beast("xBrute", 500, 60), wasp = beast("xWasp", 900, 20);
    put("xCrate", 40, 10);
    beast("xJelly", 300, 30);
    deliver(&hello, 1);
    run(40);
    assert(last(MEET) && last(READY) && last(BEASTS) && last(PEOPLE));
    assert(count("xFemBrute") == 1);
    double hp;
    nx_game_ent friends[4];
    assert(nx_coop_people(friends, 4) == 1 && nx_coop_person(friends[0].index, &hp) == JOINER && hp == 200);
    assert(!nx_coop_person(1, NULL) && !nx_coop_person(brute, NULL));
    nx_coop_people_out();
    assert(!count("xFemBrute") && !nx_coop_people(friends, 4));
    uint32_t enemy = beast("xFemBrute", 1200, 150), remains = beast("xFemBrute", 1300, 100000),
             giant = beast("xFemBrute", 1400, 100000);
    world[remains].a.hp_max = 150;
    nx_coop_clean_map();
    assert(count("xFemBrute") == 2 && world[enemy].live && world[giant].live && !world[remains].live);
    world[enemy].live = world[giant].live = 0;
    deliver(&hello, 1);
    run(5);
    assert(nx_coop_people(friends, 4) == 1 && count("xFemBrute") == 1);
    coop_touched(JOINER, 40, 1);
    coop_pushed(JOINER, 9, 0, 0);
    run(2);
    assert(!last(TOUCH));
    coop_touched(JOINER, 12, brute);
    coop_pushed(JOINER, 9, 0, 0);
    run(2);
    assert(last(TOUCH));
    float mine = world[1].a.pos[2], stands = world[friends[0].index].a.pos[2];
    assert(stands - mine > 40);
    assert(drew("Player 200") && strstr(lines, "Press T to chat.") && labels == 3);
    nx_coop_say("Player joined. A long line goes on in the next row, so that nothing of it is lost at the edge.");
    assert(drew("Player joined.") && labels == 5);
    now += 13000;
    assert(!drew("Player joined.") && drew("Player no answer"));
    deliver(&hello, 1);
    letter away = telling(&hello, (coop_told){.id = JOINER, .flags = AWAY});
    deliver(&away, 1);
    assert(drew("Player in the menu"));
    away = telling(&hello, (coop_told){.id = JOINER});
    deliver(&away, 1);
    now += 3000;
    assert(drew("Player loading"));
    nx_coop_left(JOINER);
    present = HOST;
    deliver(&hello, 1);
    now += 3000;
    assert(!drew("Player "));
    present = THIRD;
    deliver(&hello, 1);
    nmail = 0;
    ctx.in_level = 0;
    world[wasp].live = 0;
    deliver(&hello, 1);
    run(30);
    assert(!last(GONE) && !last(BEASTS));
    assert(told_by(last(PEOPLE), HOST).flags == AWAY);
    for (game_state = -9; game_state < 0; ++game_state) {
        int map_comes = game_state != -9 && game_state != -6 && game_state != -4 && game_state != -1;
        run(30);
        assert(told_by(last(PEOPLE), HOST).flags == (map_comes ? 0 : AWAY));
    }
    game_state = 0;
    world[wasp].live = 1;
    ctx.in_level = 1;
    world[brute].a.pos[0] = 700;
    deliver(&hello, 1);
    run(20);
    world[wasp].live = 0;
    run(10);
    assert(last(GONE));
    n = nmail;
    memcpy(box, mail, sizeof box);
    for (int i = 0; i < n; ++i)
        aim_text(&box[i]);

    begin(JOINER);
    beast("xBrute", 500, 60);
    nmail = 0;
    run(4);
    unsigned load = told_by(last(PEOPLE), JOINER).load;
    for (int i = 0; i < n; ++i)
        if (box[i].msg == READY)
            box[i].v[0].num = load;
        else if (box[i].msg == PEOPLE) {
            coop_told t = told_by(&box[i], HOST);
            t.pos[0] = 5000;
            box[i] = host_says = telling(&box[i], t);
        }
    deliver(box, n);
    run(80);
    assert(world[1].a.pos[0] == 5000 && count("xFemBrute") == 1);
    world[1].a.pos[0] = 0;
    deliver(box, n);
    begin(HOST);
    deliver(&hello, 1);
    run(30);

    nx_actor alive = world[1].a;
    world[1].a.hp = -1;
    world[1].a.pos[1] = -64;
    world[1].a.half_height = 32;
    run(4);
    coop_told dead = told_by(last(PEOPLE), HOST);
    assert(dead.pos[1] == 0 && !(dead.flags & ALIVE) && !dead.hp && dead.gun == 3 && dead.hits == 1);
    world[1].a = alive;

    coop_told t = told_by(&hello, JOINER);
    keep_saying(&hello, 20);
    assert(!worn[JOINER].lying && worn[JOINER].gun == 3);
    t.flags &= ~(unsigned)ALIVE;
    letter fallen = telling(&hello, t);
    keep_saying(&fallen, 4);
    assert(!worn[JOINER].lying);
    keep_saying(&fallen, 40);
    assert(worn[JOINER].lying == 1);
    keep_saying(&hello, 12);
    assert(!worn[JOINER].lying);
    for (int i = 0; i < 60; ++i) {
        t = told_by(&hello, JOINER);
        t.pos[0] = 300 + 10 * (float)i;
        t.yaw = 3.1f + 0.02f * (float)i;
        t.hits = i > 30;
        letter walks = telling(&hello, t);
        float before = worn[JOINER].feet[0], turned = worn[JOINER].yaw;
        deliver(&walks, 1);
        run(1);
        if (i > 12)
            assert(fabsf(worn[JOINER].feet[0] - before - 10) < 1 && fabsf(remainderf(worn[JOINER].yaw - turned, 6.2831853f) - 0.02f) < 0.004f);
        if (i == 59)
            assert(worn[JOINER].feet[0] < t.pos[0] - 50 && worn[JOINER].feet[0] > t.pos[0] - 80);
    }
    t.pos[0] = 9000;
    letter leaps = telling(&hello, t);
    for (int i = 0; i < 20; ++i) {
        keep_saying(&leaps, 1);
        assert(worn[JOINER].feet[0] < 901 || worn[JOINER].feet[0] == 9000);
    }
    assert(worn[JOINER].feet[0] == 9000);
    keep_saying(&hello, 20);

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
    shot.n = 4;
    shot.v[1].str = "xSwitch";
    shot.v[3].num = 1;
    pressed = 0;
    nmail = 0;
    deliver(&shot, 1);
    run(1);
    assert(pressed == lever && count_of(USE) == 1 && last(USE)->to == JOINER && last(USE)->blob[11] == 1);
    shot.v[3].num = 0;
    shot.v[1].str = "xWalkItem";
    shot.v[1].len = 9;
    shot.v[0].vec[0] = 50;
    pressed = 0;
    int others = passed(&shot, 3, 1);
    run(1);
    assert(world[item].a.pos[0] == 50 && !others);
    world[item].param = "red key";
    refuses_keys = 1;
    deliver(&shot, 1);
    run(1);
    assert(world[item].a.pos[0] == world[1].a.pos[0] && !pressed && !granted);
    world[item].a.pos[0] = 50;
    nmail = 0;
    run(15);
    assert(world[item].a.pos[0] == world[1].a.pos[0] && !granted);
    refuses_keys = 0;
    run(15);
    assert(granted == 1 && !world[item].live && !last(USE));
    run(30);
    assert(granted == 1);
    shot.v[1].str = "xBrute";
    shot.v[1].len = 6;
    pressed = 0;
    deliver(&shot, 1);
    run(1);
    assert(!pressed);
    nmail = 0;
    t = told_by(&hello, JOINER);
    ++t.load;
    letter again = telling(&hello, t);
    deliver(&again, 1);
    run(60);
    int told = 0;
    for (int i = 0; i < nmail; ++i)
        told += mail[i].msg == USE;
    assert(told == 3);
    uint32_t door = put("xDoorUseStay", 60, 10);
    lift = (nx_lift){10, 60, 0, 1};
    run(15);
    assert(last(RIDE) && last(RIDE)->v[1].num == 10);
    shot = *last(RIDE);
    lift = (nx_lift){0, 0, 1, 0};
    deliver(&shot, 1);
    assert(lift.frame == 6 && !lift.still && lift.up);
    deliver(&shot, 1);
    assert(lift.frame == 6);
    shot.v[1].num = 40;
    deliver(&shot, 1);
    assert(lift.frame == 40);
    shot.v[1].num = -1;
    deliver(&shot, 1);
    assert(lift.frame == 40);
    world[door].live = 0;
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
    world[first_of("xDoorUse")].live = 0;
    put("xDoorClose", 90, 10);
    lift = (nx_lift){0, 70, 1, 0};
    shot.v[0].vec[0] = 90;
    shot.v[1].num = 20;
    shot.v[3].num = 0;
    deliver(&shot, 1);
    assert(!lift.up && lift.still);
    shot.v[3].num = UP;
    deliver(&shot, 1);
    assert(lift.up && !lift.still && lift.frame == 1);
    lift = (nx_lift){50, 70, 1, 1};
    shot.v[3].num = STILL | UP;
    deliver(&shot, 1);
    assert(lift.up && lift.still && lift.frame == 50 && !lift.wait);
    lift.wait = 70;
    shot.v[3].num = 0;
    deliver(&shot, 1);
    assert(lift.up && lift.wait == 70);
    nmail = 0;
    run(15);
    assert(last(RIDE) && last(RIDE)->v[0].vec[0] == 90);
    lift = (nx_lift){20, 70, 0, 0};
    nmail = 0;
    run(15);
    assert(!last(RIDE));
    nx_coop_left(JOINER);
    run(1);
    assert(!count("xFemBrute"));

    beasts_agree(&hello);
    flood_of_beasts();
    fired();
    check_charges(&hello);
    delayed_owner(0);
    delayed_owner(1);
    delayed_owner(2);
    down_host();
    guest_stick(&hello, CHARGE_RETURN);
    guest_stick(&hello, CHARGE_BLAST);
    lights_up(&hello);
    changed_numbers(&hello);
    floods(&hello);
    bad_people(&hello);
    walked_on(&hello);
    uses(&hello, READY, USE);
    burst_from_host(many_uses(&hello, READY, USE), USE);
    shut_behind(&hello, READY, USE);
    gun_opens(&hello, READY, USE);
    code_opens(&hello, USE);
    rides(&hello, READY, RIDE);
    lift_of_host(&hello, READY, RIDE);
    begun = lift_begins(&hello, READY);
    lift_of_guest(&begun, RIDE, 0);
    lift_of_guest(&begun, RIDE, 1);
    pressed_before(&hello);
    pressed_by_two(&hello, READY, USE);
    on_a_lift(&hello);
    leaves_room(&hello, READY, USE, RIDE);
    exit_from_afar(&hello, READY, USE, ENDED);
    loads_at_the_exit(&hello);
    exit_of_host(&hello);
    next_map_of_host(&hello);
    exit_of_guest(&host_says);
    marked_players(&host_says);
    groups(&hello, &host_says);
    breakables();
    shared_breaks();
    shared_exit();
    check_rows(&hello);
    a_rock_falls(&hello);
    loaded_after_presses(&hello);
    unmatched_wave(&hello, 0);
    unmatched_wave(&hello, 1);
    waiting_for_proof();
    missing_guard(0);
    missing_guard(NX_BEAST_FALL);
    missing_guard(NX_BEAST_BURST);
    missing_guard(NX_BEAST_GONE);
    for (int shown = 0; shown < 2; ++shown) {
        a_death_calls(0, shown);
        a_death_calls(END_CALLS, shown);
    }
    saved_pane(0);
    saved_pane(1);
    guard_counters();
    guest_rules(0);
    guest_rules(1);
    retry_button(&hello, 0);
    retry_button(&hello, 1);
    blocked_button(&hello, 2, 0);
    blocked_button(&hello, 5, 0);
    blocked_button(&hello, 5, 1);
    check_chat();
    puts("co-op: people, monsters, hits and level ends passed");
    return 0;
}
