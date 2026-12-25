#define NX_LUAU_NET_NAMESPACED
#include "nx_state.h"
#include "engine_gamedata.h"
#include "mod_coop_wire.h"
#include "mod_coop.h"
#include <math.h>
#include <string.h>

enum { HERD = 512, SLICES = 15, FRESH_MS = 1500, CREATED_MAX = 256 };
enum { IDLE = 7, IDLE_FRAMES = 8, RUN = 30, RUN_FRAMES = 20, LYING = 100, AIM = 17, AIM_FRAMES = 4 };
enum { PRESENT = 1, ALIVE = 2, PAUSED = 4, FINISHED = 8, FIRING = 16 };
enum { STILL = 1, UP = 2, HELD = 59, SETS = 24, SLOTS = 16, AGAIN = 30, STRAY = 1000 };
enum { WAITING = SETS * NX_NET_PEERS_MAX, PAST = 1024, REPEATS = 4 };
enum { FALLEN = 52, LAID = 40 };
enum { RIDES = 12, PASSED_MS = 1000, OWN = 50, MOST = 90 };
enum { AWAY = 1 << 28, SILENT = 1 << 29, SAY_MS = 12000 };
#define LIFT "xVator"
#define BODY "xFemBrute"
#define BODY_HP 100000.0f
#define ELBOW 56.0f

typedef struct {
    float pos[3], shown[3], yaw, stride;
    unsigned flags, load, hp;
    uint64_t heard, spoke, passing;
    uint32_t mood;
    nx_game_ent body;
    int ready, awake, fresh, turn, fell, rides, passed;
} person;

typedef struct {
    char kind[NX_NET_KIND_MAX + 1];
    float start[3], hp_max;
    nx_game_ent ent;
    int used, gone, made;
    float pos[3];
    uint32_t word;
    unsigned visited, sent;
    uint8_t met, lost;
    float applied, owed;
    unsigned hit, missing;
    int heard;
} beast;

typedef struct {
    char kind[NX_NET_KIND_MAX + 1];
    float start[3];
    unsigned at;
    int from;
    uint8_t met;
    char by[NX_NET_PEER_NAME_MAX + 1];
} use;

static use waiting[WAITING], done[SLOTS], past[PAST + 1];
static int npast, arrived, repeated;
static struct {
    nx_game_ent door;
    unsigned until;
    int up;
} followed[SLOTS];
static int nwaiting, relaying;
static char presser[NX_NET_PEER_NAME_MAX + 1];
static unsigned pressed_at;
static unsigned done_at, uses[NX_NET_PEERS_MAX + 1];
static person people[NX_NET_PEERS_MAX + 1];
static beast herd[HERD];
static nx_net *net;
static int wire = -1, joined, level_end;
static int32_t *finish;
static uint64_t fired_at;
static unsigned clock_ticks, loads, round_id, cursor, ready_at;
static uint64_t shared_at, said_at;
static char said[320];
static int idle, created, loading;
static unsigned created_at;

static const char *const bosses[] = {"xHunter", "xFrogBoss", "xBrainPrime", "xBrainSuckerBoss", "xLargeBloop"};
static const char *const monsters[] = {
    "xBrute",        "xBruteMini",      "xBruteGreen",     "xBruteShot",       "xBruteLaunch",
    "xBruteFlame",   "xFemBrute",       "xFemMach",        "xFemRocket",       "xFemHoming",
    "xFemFlame",     "xFemInvis",       "xFemShot",        "xFemLaunch",       "xJumpBrute",
    "xJumpBruteInvis", "xJumpBruteMach", "xJumpBruteLaunch", "xJumpBruteShot", "xJumpBruteFlame",
    "xSawBot",       "xGunBot",         "xFlameBot",       "xRocketBot",       "xLaunchBot",
    "xPlasmBot",     "xOrbBot",         "xSkullBot",       "xWasp",            "xWaspNest",
    "xInvader",      "xDinoJump",       "xDinoSmall",      "xDinoBlue",        "xDinoShade",
    "xBloop",        "xMiniBloop",      "xRocketSlug",     "xRocketSlugSmall", "xFloater",
    "xBigEye",       "xSmallEye",       "xLizard",         "xLizardRed",       "xInsect",
    "xBigInsect",    "xMonstHand",      "xMonstHandLeft",  "xSuperCreep",      "xSpLaser",
    "xBrainSucker",  "xUndead",         "xHollow",         "xSpiderBomb",      "xTurret",
    "xCeilTurret",   "xShark",          "xJelly",          "xDeepMine",        "xGlobule",
    "xDevilBat",     "xWaspBrute",      "xZombieCow"};

static const char *const levers[] = {"xSwitch",   "xSwitchUse",  "xActivator",  "xNumPad",
                                     "xLiftCall", "xTargButton", "xPathButton", "xPathUse",
                                     "xDoorUse",  "xDoorUseStay", "xTrig",      "xTrigMulti"};
static const char *const items[] = {"xItem", "xWalkItem", "xFixedItem", "xKeyCard"};

static int listed(const char *kind, const char *const *list, size_t n)
{
    for (size_t i = 0; i < n; ++i)
        if (!strcmp(kind, list[i]))
            return 1;
    return 0;
}

int nx_coop_ordinary(const char *kind) { return listed(kind, monsters, NX_COUNT(monsters)); }
static int boss(const char *kind) { return listed(kind, bosses, NX_COUNT(bosses)); }
static int monster(const char *kind) { return nx_coop_ordinary(kind) || boss(kind); }

static int lever(const char *kind) { return listed(kind, levers, NX_COUNT(levers)); }
static int item(const char *kind) { return listed(kind, items, NX_COUNT(items)); }
static int usable(const char *kind) { return lever(kind) || item(kind); }
static int door_kind(const char *kind) { return !strncmp(kind, "xDoorKey", 8) || !strncmp(kind, "xDoorUse", 8); }
static int mover(const char *kind) { return !strcmp(kind, LIFT) || door_kind(kind); }
static int known(const char *kind) { return monster(kind) || usable(kind) || mover(kind); }

int nx_coop_define(nx_net *session, int slot)
{
    net = session;
    wire = slot;
    return nx_coop_messages(session, slot);
}

static int same_ent(nx_game_ent a, nx_game_ent b) { return a.gen && a.gen == b.gen && a.index == b.index; }

static float apart(const float a[3], const float b[3])
{
    float x = a[0] - b[0], y = a[1] - b[1], z = a[2] - b[2];
    return x * x + y * y + z * z;
}

static int me(void) { return nx_net_self(net); }

static int local_player(nx_actor *out)
{
    nx_game_ent ent;
    return nx.api.player_get && nx.api.player_get(nx.api.ctx, &ent) && nx_engine_actor(ent, out);
}

static int here(int id)
{
    const person *p = &people[id];
    return (p->flags & PRESENT) && nx_net_now_ms() - p->heard < FRESH_MS;
}

static uint32_t mood(int id)
{
    const person *p = &people[id];
    int quiet = nx_net_now_ms() - p->spoke >= FRESH_MS;
    return !p->spoke || (quiet && (p->mood || (p->flags & PRESENT))) ? SILENT : p->mood;
}

int nx_coop_down(int peer) { return joined && people[peer].fell; }
int nx_coop_follows(void) { return joined && here(NX_NET_HOST_ID); }

int nx_coop_person(uint32_t ent, double *hp)
{
    for (int id = 1; ent && id <= NX_NET_PEERS_MAX; ++id)
        if (people[id].body.gen && people[id].body.index == ent) {
            if (hp)
                *hp = people[id].flags & ALIVE ? people[id].hp : 0;
            return id;
        }
    return 0;
}

size_t nx_coop_people(nx_game_ent *out, size_t cap)
{
    size_t n = 0;
    for (int id = 1; id <= NX_NET_PEERS_MAX && n < cap; ++id)
        if (people[id].body.gen && (people[id].flags & ALIVE))
            out[n++] = people[id].body;
    return n;
}

void nx_coop_say(const char *text)
{
    snprintf(said, sizeof said, "%s", text);
    said_at = nx_net_now_ms();
}

static uint32_t yaw_bits(float yaw)
{
    return (uint32_t)lround(remainder((double)yaw, 2 * 3.14159265358979) * 128 / 3.14159265358979) & 255;
}

static void share_people(int same_map);

static float yaw_of(uint32_t word) { return (float)((int8_t)(word & 255) * 3.14159265358979 / 128); }

static float heading(float yaw) { return -1.5707963f - yaw; }

static void drop_body(person *p)
{
    nx_actor a;
    if (nx_engine_actor(p->body, &a))
        nx_engine_actor_set(&a, NX_ACTOR_REMOVE);
    p->body.gen = 0;
}

void nx_coop_round(void)
{
    for (int i = 1; i <= NX_NET_PEERS_MAX; ++i) {
        people[i].body.gen = 0;
        people[i].ready = people[i].fresh = 0;
    }
    memset(herd, 0, sizeof herd);
    ++loads;
    round_id = (round_id + 1) & 255;
    cursor = ready_at = 0;
    level_end = created = nwaiting = npast = arrived = 0;
    memset(done, 0, sizeof done);
    memset(followed, 0, sizeof followed);
    if (joined) {
        shared_at = 0;
        loading = 1;
        share_people(0);
        loading = 0;
        nx_net_flush(net);
    }
}

void nx_coop_left(int peer)
{
    if (peer < 1 || peer > NX_NET_PEERS_MAX)
        return;
    drop_body(&people[peer]);
    memset(&people[peer], 0, sizeof people[peer]);
    for (int i = 0; i < HERD; ++i) {
        herd[i].met &= (uint8_t)~(1u << (peer - 1));
        herd[i].lost &= (uint8_t)~(1u << (peer - 1));
    }
}

static void hear(int id, const double pos[3], uint32_t word)
{
    person *p = &people[id];
    unsigned load = word >> 4 & 31;
    if (id == me())
        return;
    if (!(word & SILENT))
        p->spoke = nx_net_now_ms();
    p->mood = word & (AWAY | SILENT);
    if (!(word & PRESENT)) {
        p->flags = 0;
        return;
    }
    for (int i = 0; i < 3; ++i)
        p->pos[i] = (float)pos[i];
    if (!here(id) || p->load != load || apart(p->pos, p->shown) > 512 * 512)
        memcpy(p->shown, p->pos, sizeof p->shown);
    if (p->load != load || !(p->flags & PRESENT)) {
        p->ready = 0;
        p->fresh = npast;
        for (int i = 0; i < npast; ++i)
            past[i].met &= (uint8_t)~(1u << (id - 1));
        for (int i = 0; i < HERD; ++i)
            herd[i].met &= (uint8_t)~(1u << (id - 1));
    }
    p->load = load;
    p->flags = (word & 15) | (word >> 23 & FIRING);
    p->fell = !(word & (ALIVE | FINISHED));
    p->yaw = yaw_of(word >> 9);
    p->hp = word >> 17 & 1023;
    p->heard = nx_net_now_ms();
}

static void share_people(int same_map)
{
    nx_net_value v[1 + 2 * NX_NET_PEERS_MAX] = {{0}};
    uint64_t now = nx_net_now_ms();
    int host = nx_net_is_host(net), n = host ? NX_NET_PEERS_MAX : 1, self = me();
    const int32_t *game = (const int32_t *)(uintptr_t)nx_addr_of("game.state");
    int starts_again = game && (*game == -3 || *game == -8);
    nx_actor a;
    if (now - shared_at < 50 || self < 1 || self > NX_NET_PEERS_MAX)
        return;
    shared_at = now;
    for (int i = 0; i < n; ++i) {
        const person *p = &people[i + 1];
        uint32_t word = 0;
        const float *pos = p->pos;
        if (!host || i + 1 == self) {
            float look[3] = {0};
            if (same_map && nx.ctx->in_level && local_player(&a)) {
                nx.api.ent_ori(nx.api.ctx, a.ent.index, look);
                word = PRESENT | (a.hp > 0 ? ALIVE : 0) | (idle > 20 ? PAUSED : 0) | (level_end ? FINISHED : 0) |
                       (loads & 31) << 4 | yaw_bits(look[0] * 0.0174532925f) << 9 |
                       (uint32_t)fmin(1023, fmax(0, floor(a.hp))) << 17 | (now - fired_at < 400 ? FIRING : 0) << 23;
                if (a.hp <= 0 && a.half_height < 64)
                    a.pos[1] += FALLEN;
                pos = a.pos;
            } else if (same_map && nx.ctx->in_level)
                word = PRESENT | (loads & 31) << 4 | (level_end ? FINISHED : 0);
            else if (!nx.ctx->in_level && !loading && !starts_again)
                word = AWAY;
        } else if (here(i + 1))
            word = (p->flags & 15) | (p->flags & FIRING) << 23 | p->load << 4 | yaw_bits(p->yaw) << 9 | p->hp << 17;
        else
            word = mood(i + 1);
        for (int j = 0; (word & PRESENT) && j < 3; ++j)
            v[1 + i].vec[j] = pos[j];
        v[1 + NX_NET_PEERS_MAX + i].num = word;
    }
    v[0].num = n;
    nx_net_send(net, wire, host ? NX_NET_TO_ALL : NX_NET_HOST_ID, PEOPLE, v, NX_COUNT(v));
}

static void stand_clear(float pos[3], const float mine[3], float yaw, int id)
{
    float x = pos[0] - mine[0], z = pos[2] - mine[2], d = sqrtf(x * x + z * z);
    if (d >= ELBOW || fabsf(pos[1] - mine[1]) > 2 * ELBOW)
        return;
    if (d < ELBOW / 2) {
        x = sinf(yaw + 0.7f * (float)(id % 3 - 1));
        z = cosf(yaw + 0.7f * (float)(id % 3 - 1));
        d = 1;
    }
    pos[0] = mine[0] + x * ELBOW / d;
    pos[2] = mine[2] + z * ELBOW / d;
}

static float pose(person *p, float speed)
{
    if (!(p->flags & ALIVE))
        return LYING;
    if (speed < 1 && (p->flags & FIRING)) {
        p->stride = fmodf(p->stride + 0.2f, AIM_FRAMES);
        return AIM + p->stride;
    }
    if (speed < 1) {
        p->stride = fmodf(p->stride + 0.3f, IDLE_FRAMES);
        return IDLE + p->stride;
    }
    p->stride = fmodf(p->stride + speed * 0.039f, RUN_FRAMES);
    return RUN + p->stride;
}

static void show_people(int same_map)
{
    nx_actor self;
    float look[3] = {0};
    int mine = same_map && local_player(&self) && nx.api.ent_ori(nx.api.ctx, self.ent.index, look);
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id) {
        person *p = &people[id];
        nx_actor a;
        if (!same_map || id == me() || !here(id)) {
            if (p->body.gen)
                drop_body(p);
            continue;
        }
        float step[3];
        for (int i = 0; i < 3; ++i) {
            step[i] = (p->pos[i] - p->shown[i]) * 0.3f;
            p->shown[i] += step[i];
        }
        if (!nx_engine_actor(p->body, &a)) {
            float ori[3] = {p->yaw * 57.2957795f, 0, 0};
            if (!nx.api.spawn || !nx.api.spawn(nx.api.ctx, BODY, p->shown, ori, &p->body) ||
                !nx_engine_actor(p->body, &a))
                continue;
            p->awake = 10;
        }
        memcpy(a.pos, p->shown, sizeof a.pos);
        if (mine)
            stand_clear(a.pos, self.pos, look[0] * 0.0174532925f, id);
        if (!(p->flags & ALIVE))
            a.pos[1] += LAID;
        a.yaw = heading(p->yaw);
        a.hp = BODY_HP;
        a.target = UINT32_MAX;
        a.asleep = !p->awake;
        if (p->awake)
            --p->awake;
        a.frame = pose(p, sqrtf(step[0] * step[0] + step[2] * step[2]));
        nx_engine_actor_set(&a, NX_ACTOR_POS | NX_ACTOR_YAW | NX_ACTOR_HP | NX_ACTOR_SLEEP | NX_ACTOR_MONSTER |
                                    NX_ACTOR_FRAME | NX_ACTOR_TARGET);
    }
}

static int is_body(nx_game_ent ent)
{
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
        if (same_ent(people[id].body, ent))
            return id;
    return 0;
}

static uint32_t person_ent(int id)
{
    nx_game_ent ent;
    if (id < 1 || id > NX_NET_PEERS_MAX)
        return 0;
    if (id == me())
        return nx.api.player_get && nx.api.player_get(nx.api.ctx, &ent) ? ent.index : 0;
    return people[id].body.gen ? people[id].body.index : 0;
}

static int person_of(uint32_t ent)
{
    for (int id = 1; ent && id <= NX_NET_PEERS_MAX; ++id)
        if (person_ent(id) == ent)
            return id;
    return 0;
}

static void hunt(nx_actor *a)
{
    nx_actor player;
    int now = person_of(a->target), best = 0;
    float nearest = 0;
    if (a->target && !now && nx.api.ent_gen(nx.api.ctx, a->target))
        return;
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id) {
        float d;
        if (id == me()) {
            if (!local_player(&player) || player.hp <= 0)
                continue;
            d = apart(player.pos, a->pos);
        } else if (people[id].body.gen && (people[id].flags & ALIVE))
            d = apart(people[id].pos, a->pos);
        else
            continue;
        if (id == now)
            d *= 0.5f;
        if (!best || d < nearest) {
            best = id;
            nearest = d;
        }
    }
    if (best && best != now) {
        a->target = person_ent(best);
        nx_engine_actor_set(a, NX_ACTOR_TARGET);
    }
}

static void meet_new(const nx_actor *a)
{
    int slot = -1;
    if (is_body(a->ent) || a->hp <= 0 || strlen(a->kind) > NX_NET_KIND_MAX)
        return;
    for (int i = 0; i < HERD; ++i) {
        if (herd[i].used && same_ent(herd[i].ent, a->ent))
            return;
        if (!herd[i].used && slot < 0)
            slot = i;
    }
    if (slot < 0)
        return;
    beast *b = &herd[slot];
    memset(b, 0, sizeof *b);
    b->used = 1;
    b->ent = a->ent;
    strcpy(b->kind, a->kind);
    memcpy(b->start, a->start, sizeof b->start);
    b->hp_max = a->hp_max;
}

static void share_beasts(void)
{
    nx_net_value v[1 + 3 * BATCH] = {{0}};
    unsigned n = 0, looked = 0;
    if (clock_ticks % 3)
        return;
    unsigned step = 0;
    for (; step < HERD && n < BATCH && looked < 48; ++step) {
        unsigned i = (cursor + step) % HERD;
        beast *b = &herd[i];
        nx_actor a;
        if (b->gone && !b->lost)
            b->used = 0;
        if (!b->used || b->gone || clock_ticks - b->visited < 6)
            continue;
        b->visited = clock_ticks;
        ++looked;
        if (!nx_engine_actor(b->ent, &a) || a.hp <= 0) {
            b->gone = 1;
            b->lost = b->met;
            continue;
        }
        hunt(&a);
        uint32_t word = yaw_bits(a.yaw) | (uint32_t)person_of(a.target) << 8 | (uint32_t)(a.asleep != 0) << 12 |
                        (uint32_t)fmin(262143, fmax(0, ceil(a.hp))) << 14;
        if (clock_ticks - b->sent < 120 && word == b->word && apart(a.pos, b->pos) < 1)
            continue;
        b->word = word;
        b->sent = clock_ticks;
        memcpy(b->pos, a.pos, sizeof b->pos);
        v[1 + n].num = i;
        for (int j = 0; j < 3; ++j)
            v[1 + BATCH + n].vec[j] = a.pos[j];
        v[1 + 2 * BATCH + n].num = word;
        ++n;
    }
    cursor = (cursor + step) % HERD;
    if (n) {
        v[0].num = n | round_id << 8;
        nx_net_send(net, wire, NX_NET_TO_ALL, BEASTS, v, NX_COUNT(v));
    }
}

static int room(int to, int from)
{
    person *p = &people[from];
    uint64_t now = nx_net_now_ms();
    if (now - p->passing >= PASSED_MS) {
        p->passing = now;
        p->rides = p->passed = 0;
    }
    return nx_net_spare(net, wire, to, (unsigned)(OWN + (p->passed < MOST - OWN ? p->passed : MOST - OWN)));
}

static int send_use(int to, const char *kind, const float start[3])
{
    nx_net_value v[3] = {{0}};
    for (int i = 0; i < 3; ++i)
        v[0].vec[i] = start[i];
    v[1].str = kind;
    v[1].len = strlen(kind);
    v[2].num = round_id;
    return nx_net_send(net, wire, to, USE, v, 3);
}

static int turns(int lane, int last) { return (lane - last + NX_NET_PEERS_MAX) % (NX_NET_PEERS_MAX + 1); }

static int lane(int id, int i) { return i < people[id].fresh ? 0 : past[i].from; }

static int next_use(int id)
{
    int best = -1, last = people[id].turn;
    unsigned full = 0;
    for (int i = 0; i < npast; ++i) {
        int from = lane(id, i);
        if (past[i].met >> (id - 1) & 1 || full >> from & 1 ||
            (best >= 0 && turns(from, last) >= turns(lane(id, best), last)))
            continue;
        if (room(id, from ? from : me()))
            best = i;
        else
            full |= 1u << from;
    }
    return best;
}

static void introduce(int id)
{
    nx_net_value v[1 + 4 * MEETING] = {{0}};
    int picked[MEETING], n = 0;
    uint8_t bit = (uint8_t)(1u << (id - 1));
    person *p = &people[id];
    for (int i = 0; i < HERD; ++i) {
        beast *b = &herd[i];
        if (b->used && b->gone && (b->lost & bit)) {
            nx_net_value g[2] = {{.num = i}, {.num = round_id}};
            if (!nx_net_send(net, wire, id, GONE, g, 2))
                return;
            b->lost &= (uint8_t)~bit;
        }
        if (b->used && !b->gone && !(b->met & bit) && n < MEETING) {
            v[1 + n].num = b->hp_max;
            v[1 + MEETING + n].num = i;
            v[1 + 2 * MEETING + n].str = b->kind;
            v[1 + 2 * MEETING + n].len = strlen(b->kind);
            for (int j = 0; j < 3; ++j)
                v[1 + 3 * MEETING + n].vec[j] = b->start[j];
            picked[n++] = i;
        }
    }
    if (n) {
        for (int i = n; i < MEETING; ++i)
            v[1 + 2 * MEETING + i].str = "";
        v[0].num = (unsigned)n | round_id << 8;
        if (nx_net_send(net, wire, id, MEET, v, NX_COUNT(v)))
            while (n)
                --n, herd[picked[n]].met |= bit, herd[picked[n]].sent = clock_ticks - 120;
    } else if (!p->ready) {
        nx_net_value r[2] = {{.num = p->load}, {.num = round_id}};
        p->ready = nx_net_send(net, wire, id, READY, r, 2);
    } else {
        int i = next_use(id);
        if (i >= 0 && send_use(id, past[i].kind, past[i].start)) {
            past[i].met |= bit;
            p->turn = lane(id, i);
        }
    }
}

static void fell(beast *b)
{
    nx_actor a;
    if (nx_engine_actor(b->ent, &a)) {
        a.hp = 0;
        nx_engine_actor_set(&a, NX_ACTOR_HP | NX_ACTOR_KILL);
    }
    b->ent.gen = 0;
}

static void strike(int from, double damage, unsigned id, unsigned round)
{
    nx_actor a;
    if (from < 1 || from > NX_NET_PEERS_MAX || !here(from) || id >= HERD || round != round_id ||
        !(damage > 0) || damage > BODY_HP)
        return;
    beast *b = &herd[id];
    if (!b->used || b->gone || !nx_engine_actor(b->ent, &a) || a.hp <= 0)
        return;
    a.hp -= (float)damage;
    if (a.hp <= 0) {
        fell(b);
        return;
    }
    if (person_ent(from))
        a.target = person_ent(from);
    a.asleep = 0;
    nx_engine_actor_set(&a, NX_ACTOR_HP | NX_ACTOR_TARGET | NX_ACTOR_SLEEP);
}

static void enter_round(unsigned round)
{
    if (round == round_id)
        return;
    memset(herd, 0, sizeof herd);
    round_id = round;
    ready_at = 0;
}

static void meet(const nx_net_value *v)
{
    unsigned head = (unsigned)v[0].num, n = head & 255;
    if (n > MEETING)
        return;
    enter_round(head >> 8);
    for (unsigned i = 0; i < n; ++i) {
        unsigned id = (unsigned)v[1 + MEETING + i].num;
        const nx_net_value *kind = &v[1 + 2 * MEETING + i];
        float start[3];
        if (id >= HERD || !kind->len || kind->len > NX_NET_KIND_MAX || !(v[1 + i].num > 0))
            continue;
        for (int j = 0; j < 3; ++j)
            start[j] = (float)v[1 + 3 * MEETING + i].vec[j];
        beast *b = &herd[id];
        if (b->used && !b->gone && strlen(b->kind) == kind->len && !memcmp(b->kind, kind->str, kind->len) &&
            apart(b->start, start) < 1)
            continue;
        if (b->ent.gen)
            fell(b);
        memset(b, 0, sizeof *b);
        memcpy(b->kind, kind->str, kind->len);
        if (!monster(b->kind))
            continue;
        memcpy(b->start, start, sizeof start);
        b->hp_max = (float)v[1 + i].num;
        b->used = 1;
    }
}

static void hear_beasts(const nx_net_value *v)
{
    unsigned head = (unsigned)v[0].num, n = head & 255;
    if (n > BATCH || head >> 8 != round_id)
        return;
    for (unsigned i = 0; i < n; ++i) {
        unsigned id = (unsigned)v[1 + i].num;
        if (id >= HERD || !herd[id].used)
            continue;
        for (int j = 0; j < 3; ++j)
            herd[id].pos[j] = (float)v[1 + BATCH + i].vec[j];
        herd[id].word = (uint32_t)v[1 + 2 * BATCH + i].num;
        herd[id].heard = 1;
    }
}

static int find_twin(int (*want)(const char *), const char *kind, const float start[3], nx_actor *out)
{
    static nx_actor all[128];
    float best = 64;
    int found = 0;
    for (unsigned part = 0; part < SLICES; ++part) {
        size_t n = nx_engine_actors(want, part, SLICES, all, NX_COUNT(all));
        for (size_t i = 0; i < n; ++i) {
            float off[3], d;
            for (int j = 0; j < 3; ++j)
                off[j] = all[i].start[j] - start[j];
            d = off[0] * off[0] + off[2] * off[2] + off[1] * off[1] * (kind ? 1 : 1e-5f);
            if ((!kind || !strcmp(all[i].kind, kind)) && d < best) {
                best = d;
                *out = all[i];
                found = 1;
            }
        }
    }
    return found;
}

static int lately(const char *kind, const float start[3])
{
    for (int i = 0; i < SLOTS; ++i)
        if (done[i].at && clock_ticks - done[i].at < AGAIN && !strcmp(done[i].kind, kind) &&
            apart(done[i].start, start) < 1)
            return 1;
    return 0;
}

static void note(const char *kind, const float start[3])
{
    use *u = &done[done_at++ % SLOTS];
    strcpy(u->kind, kind);
    memcpy(u->start, start, sizeof u->start);
    u->at = clock_ticks ? clock_ticks : 1;
}

static void forget(int i)
{
    memmove(&past[i], &past[i + 1], (size_t)(--npast - i) * sizeof *past);
    for (int id = 0; id <= NX_NET_PEERS_MAX; ++id)
        people[id].fresh -= people[id].fresh > i;
}

static int remember(int from, const char *kind, const float start[3])
{
    int most = npast < PAST / 2 ? REPEATS : 2;
    use *u = &past[npast++];
    strcpy(u->kind, kind);
    memcpy(u->start, start, sizeof u->start);
    u->from = from;
    u->met = (uint8_t)(1u << (from - 1));
    for (;;) {
        int same[REPEATS + 1], n = 0, first = 0, second = 1, keep;
        for (int i = 0; i < npast && n <= REPEATS; ++i)
            if (!strcmp(past[i].kind, kind) && apart(past[i].start, start) < 1)
                same[n++] = i;
        if (n <= most)
            break;
        for (int i = 0, found = 0; i < n && !found; ++i)
            for (int j = i + 1; j < n && !found; ++j)
                if (past[same[i]].from == past[same[j]].from)
                    first = i, second = j, found = 1;
        for (keep = n - 1; keep == first || keep == second;)
            --keep;
        past[same[keep]].met ^= past[same[first]].met ^ past[same[second]].met;
        forget(same[second]);
        forget(same[first]);
    }
    if (npast <= PAST)
        return 1;
    --npast;
    return 0;
}

static void tell_use(int from, const char *kind, const float start[3])
{
    if (!nx_net_is_host(net))
        send_use(NX_NET_HOST_ID, kind, start);
    else if (!strcmp(kind, "xTrigMulti") || !remember(from, kind, start))
        for (int id = 2; id <= NX_NET_PEERS_MAX; ++id)
            if (id != from && people[id].ready && here(id) && room(id, from))
                send_use(id, kind, start);
    if (nx_net_is_host(net))
        ++people[from].passed;
}

static void on_use(const nx_used *u)
{
    nx_actor self;
    if (relaying || !joined || !local_player(&self) || u->who != self.ent.index || strlen(u->kind) > NX_NET_KIND_MAX ||
        (item(u->kind) && !strstr(u->param, "key")) ||
        (!strncmp(u->kind, "xTrig", 5) && lately(u->kind, u->start)))
        return;
    note(u->kind, u->start);
    tell_use(me(), u->kind, u->start);
}

static int shared(const nx_actor *a)
{
    char param[65];
    return !item(a->kind) || (nx_engine_param(a->ent, param) && strstr(param, "key"));
}

static const char *name_of(int id)
{
    static nx_net_peer list[NX_NET_PEERS_MAX];
    int n = nx_net_peers(net, list, NX_NET_PEERS_MAX);
    for (int i = 0; i < n; ++i)
        if (list[i].id == id)
            return list[i].name;
    return "Player";
}

static void hear_use(int from, const nx_net_value *v)
{
    use *u = &waiting[nwaiting];
    int queued = 0, most = nx_net_is_host(net) ? SETS : WAITING;
    nx_actor twin;
    if ((unsigned)v[2].num != round_id || !v[1].len || v[1].len > NX_NET_KIND_MAX || nwaiting == WAITING ||
        ++uses[from] > (unsigned)most)
        return;
    for (int i = 0; i < nwaiting; ++i)
        queued += waiting[i].from == from;
    if (queued >= most)
        return;
    memcpy(u->kind, v[1].str, v[1].len);
    u->kind[v[1].len] = 0;
    u->from = from;
    u->by[0] = 0;
    for (int i = 0; i < 3; ++i)
        u->start[i] = (float)v[0].vec[i];
    if (!usable(u->kind))
        return;
    if (nx_net_is_host(net)) {
        if (!nx.ctx->in_level || !find_twin(usable, u->kind, u->start, &twin) || !shared(&twin))
            return;
        memcpy(u->start, twin.start, sizeof u->start);
        snprintf(u->by, sizeof u->by, "%s", name_of(from));
        tell_use(from, u->kind, u->start);
    }
    ++nwaiting;
}

static void repeat_uses(void)
{
    nx_actor self, twin;
    if (clock_ticks % 60 == 0)
        memset(uses, 0, sizeof uses);
    if (!nwaiting || !local_player(&self))
        return;
    int next = 0;
    for (int i = 1; i < nwaiting; ++i)
        if (turns(waiting[i].from, repeated) < turns(waiting[next].from, repeated))
            next = i;
    use u = waiting[next];
    repeated = u.from;
    memmove(&waiting[next], &waiting[next + 1], (size_t)(--nwaiting - next) * sizeof *waiting);
    if (!find_twin(usable, u.kind, u.start, &twin) || !shared(&twin))
        return;
    note(u.kind, u.start);
    relaying = 1;
    if (item(u.kind)) {
        memcpy(twin.pos, self.pos, sizeof twin.pos);
        nx_engine_actor_set(&twin, NX_ACTOR_POS);
    } else {
        strcpy(presser, finish && !*finish ? u.by : "");
        pressed_at = clock_ticks;
        nx_engine_use(twin.ent, self.ent.index);
    }
    relaying = 0;
}

static int echoed(nx_game_ent door, int up)
{
    for (int i = 0; i < SLOTS; ++i)
        if (same_ent(followed[i].door, door))
            return !up || followed[i].up;
    return 0;
}

static void tell_ride(const nx_actor *a)
{
    nx_lift l;
    if (!nx_engine_lift(a->ent, &l, 0) || (l.still && !l.up) || echoed(a->ent, l.up))
        return;
    nx_net_value v[4] = {{0}, {.num = l.frame}, {.num = round_id}, {.num = (l.still ? STILL : 0) | (l.up ? UP : 0)}};
    for (int i = 0; i < 3; ++i)
        v[0].vec[i] = a->start[i];
    nx_net_send(net, wire, nx_net_is_host(net) ? NX_NET_TO_ALL : NX_NET_HOST_ID, RIDE, v, 4);
}

static void catch_up(void)
{
    nx_actor self;
    const person *host = &people[NX_NET_HOST_ID];
    if (arrived || !ready_at || clock_ticks - ready_at < 30 || !here(NX_NET_HOST_ID) || !(host->flags & ALIVE) ||
        !local_player(&self) || self.hp <= 0)
        return;
    arrived = 1;
    if (apart(self.pos, host->pos) < STRAY * (float)STRAY)
        return;
    memcpy(self.pos, host->pos, sizeof self.pos);
    nx_engine_actor_set(&self, NX_ACTOR_POS);
}

static void share_ride(void)
{
    nx_actor self, under;
    if (clock_ticks % 6 == 0 && local_player(&self) && nx_engine_ridden(self.ent, &under) && !strcmp(under.kind, LIFT))
        tell_ride(&under);
}

static void follow(nx_actor *door, int still, int up)
{
    int slot = -1;
    for (int i = 0; i < SLOTS; ++i) {
        if (same_ent(followed[i].door, door->ent)) {
            slot = i;
            break;
        }
        if (slot < 0 && !followed[i].door.gen)
            slot = i;
    }
    if (slot < 0)
        return;
    followed[slot].door = door->ent;
    followed[slot].until = clock_ticks + (still ? 40 : 0);
    followed[slot].up = up;
    door->asleep = still;
    nx_engine_actor_set(door, NX_ACTOR_SLEEP);
}

static void let_go(int all)
{
    nx_actor door;
    nx_lift l;
    for (int i = 0; i < SLOTS; ++i) {
        if (!followed[i].door.gen || (!all && (int)(followed[i].until - clock_ticks) > 0))
            continue;
        if (nx_engine_actor(followed[i].door, &door)) {
            door.asleep = 0;
            nx_engine_actor_set(&door, NX_ACTOR_SLEEP);
        }
        if (all || !nx_engine_lift(followed[i].door, &l, 0) || (l.still && !l.up))
            followed[i].door.gen = 0;
    }
}

static void pass_ride(int from, const nx_net_value *v)
{
    person *p = &people[from];
    for (int id = 2; id <= NX_NET_PEERS_MAX; ++id)
        if (id != from && here(id) && room(id, from) && p->rides < RIDES)
            nx_net_send(net, wire, id, RIDE, v, 4);
    ++p->rides;
    ++p->passed;
}

static void hear_ride(int from, const nx_net_value *v)
{
    nx_actor self, under, twin;
    nx_lift l;
    float start[3];
    int state = (int)v[3].num, still = state & STILL, up = (state & UP) != 0;
    if ((unsigned)v[2].num != round_id || !(v[1].num >= 0 && v[1].num < 100000) || !nx.ctx->in_level)
        return;
    for (int i = 0; i < 3; ++i)
        start[i] = (float)v[0].vec[i];
    if (!find_twin(mover, NULL, start, &twin) || !nx_engine_lift(twin.ent, &l, 0))
        return;
    if (nx_net_is_host(net))
        pass_ride(from, v);
    if (idle > 20 ||
        (local_player(&self) && nx_engine_ridden(self.ent, &under) && same_ent(under.ent, twin.ent)))
        return;
    if (still && !up)
        return;
    if (door_kind(twin.kind))
        follow(&twin, still != 0, up);
    if (l.up != up || (l.still && !still) || fabs(l.frame - v[1].num) > 8)
        l = (nx_lift){(float)v[1].num, still ? HELD : HELD + 1, still != 0, up};
    else if (l.still)
        l.wait = HELD;
    else
        return;
    nx_engine_lift(twin.ent, &l, 1);
}

static void ended_by(const char *name)
{
    char line[NX_NET_PEER_NAME_MAX + 32];
    snprintf(line, sizeof line, "%s ended the level.", name);
    presser[0] = 0;
    if (!nx_net_is_host(net))
        return;
    nx_log("%s", line);
    nx_coop_say(line);
}

void nx_coop_message(int from, int msg, const nx_net_value *v, int n)
{
    int host = nx_net_is_host(net);
    (void)n;
    if (!net || from < 1 || from > NX_NET_PEERS_MAX)
        return;
    if (msg == PEOPLE) {
        unsigned count = (unsigned)v[0].num;
        if (host && count == 1)
            hear(from, v[1].vec, (uint32_t)v[1 + NX_NET_PEERS_MAX].num);
        for (unsigned i = 0; !host && count == NX_NET_PEERS_MAX && i < count; ++i)
            hear((int)i + 1, v[1 + i].vec, (uint32_t)v[1 + NX_NET_PEERS_MAX + i].num);
    } else if (msg == HIT && host)
        strike(from, v[0].num, (unsigned)v[1].num, (unsigned)v[2].num);
    else if (msg == MEET && !host)
        meet(v);
    else if (msg == BEASTS && !host)
        hear_beasts(v);
    else if (msg == READY && !host && (unsigned)v[0].num == (loads & 31)) {
        enter_round((unsigned)v[1].num);
        ready_at = clock_ticks ? clock_ticks : 1;
    } else if (msg == ENDED && (unsigned)v[1].num == round_id && finish && !*finish && idle <= 20 &&
               here(from) && (v[0].num == 1 || v[0].num == 3 || v[0].num == 5)) {
        *finish = (int32_t)v[0].num;
        ended_by(name_of(from));
    } else if (msg == USE && (host || from == NX_NET_HOST_ID))
        hear_use(from, v);
    else if (msg == RIDE && (host || from == NX_NET_HOST_ID))
        hear_ride(from, v);
    else if (msg == GONE && !host && (unsigned)v[0].num < HERD && (unsigned)v[1].num == round_id) {
        beast *b = &herd[(unsigned)v[0].num];
        fell(b);
        b->used = 0;
    }
}

static void adopt(const nx_actor *a)
{
    beast *nearest = NULL;
    float best = boss(a->kind) ? INFINITY : 96 * 96;
    if (is_body(a->ent) || a->hp <= 0)
        return;
    for (int i = 0; i < HERD; ++i) {
        beast *b = &herd[i];
        if (!b->used)
            continue;
        if (same_ent(b->ent, a->ent))
            return;
        if (!b->ent.gen && !b->gone && !strcmp(b->kind, a->kind) && apart(b->start, a->start) < best) {
            nearest = b;
            best = apart(b->start, a->start);
        }
    }
    if (nearest) {
        nearest->ent = a->ent;
        nearest->applied = a->hp;
        nearest->missing = 0;
    } else if (ready_at && clock_ticks - ready_at > 30) {
        nx_actor gone = *a;
        nx_engine_actor_set(&gone, NX_ACTOR_REMOVE);
    }
}

static void follow_beast(beast *b, int id, int frozen)
{
    nx_actor a;
    unsigned what = NX_ACTOR_HP | NX_ACTOR_SLEEP;
    float hp = (float)(b->word >> 14);
    if (b->ent.gen && (!nx_engine_actor(b->ent, &a) || a.hp <= 0)) {
        b->ent.gen = 0;
        b->owed += b->applied;
        b->gone = 1;
        b->heard = 0;
    }
    if (b->owed > 0 && clock_ticks - b->hit >= 6) {
        nx_net_value hit[3] = {{.num = b->owed}, {.num = id}, {.num = round_id}};
        if (nx_net_send(net, wire, NX_NET_HOST_ID, HIT, hit, 3))
            b->owed = 0;
        b->hit = clock_ticks;
    }
    if (!b->heard)
        return;
    if (hp <= 0) {
        fell(b);
        return;
    }
    if (b->gone) {
        if (clock_ticks - b->hit < 180)
            return;
        b->gone = b->missing = b->made = 0;
    }
    if (!b->ent.gen) {
        float ori[3] = {yaw_of(b->word) * 57.2957795f, 0, 0};
        if (!ready_at || ++b->missing < 30 || b->made > 2 || !nx_coop_ordinary(b->kind) || created >= CREATED_MAX ||
            created_at == clock_ticks)
            return;
        b->missing = 0;
        ++b->made;
        ++created;
        created_at = clock_ticks;
        if (nx.api.spawn && nx.api.spawn(nx.api.ctx, b->kind, b->pos, ori, &b->ent))
            b->applied = hp;
        return;
    }
    if (a.hp < b->applied)
        b->owed += b->applied - a.hp;
    a.hp = b->applied = fmaxf(1, hp - b->owed);
    a.asleep = frozen || (b->word >> 12 & 1);
    a.target = person_ent(b->word >> 8 & 15);
    if (a.target)
        what |= NX_ACTOR_TARGET;
    float d = apart(a.pos, b->pos);
    if (d > 24 * 24) {
        float pull = d > 192 * 192 ? 1 : 0.15f;
        for (int i = 0; i < 3; ++i)
            a.pos[i] += (b->pos[i] - a.pos[i]) * pull;
        what |= NX_ACTOR_POS;
    }
    if (a.asleep) {
        a.yaw = yaw_of(b->word);
        what |= NX_ACTOR_YAW;
    }
    nx_engine_actor_set(&a, what);
}

void nx_coop_frame(nx_net *session, int tick, int same_map)
{
    static nx_actor seen[64];
    int state = nx_net_state_get(session), host = nx_net_is_host(session);
    net = session;
    same_map = same_map && nx.ctx->in_level;
    finish = nx_engine_gd_global(nx_addr_of("level.end"), sizeof *finish, 1);
    idle = tick ? 0 : idle < 1000 ? idle + 1 : idle;
    if (wire < 0 || (state != NX_NET_HOSTING && state != NX_NET_JOINED)) {
        if (joined) {
            for (int i = 1; i <= NX_NET_PEERS_MAX; ++i)
                nx_coop_left(i);
            for (int i = 0; i < HERD && nx.ctx->in_level; ++i)
                if (herd[i].used && herd[i].ent.gen) {
                    nx_actor a;
                    if (nx_engine_actor(herd[i].ent, &a)) {
                        a.asleep = 0;
                        nx_engine_actor_set(&a, NX_ACTOR_SLEEP);
                    }
                }
            let_go(1);
            memset(herd, 0, sizeof herd);
            joined = nwaiting = 0;
            nx_engine_watch_use(usable, NULL);
        }
        return;
    }
    joined = 1;
    const uint8_t *fire = nx_engine_gd_global(nx_addr_of("input.fire"), 1, 0);
    if (tick && fire && *fire)
        fired_at = nx_net_now_ms();
    if (same_map && finish && *finish != level_end) {
        if (*finish && presser[0] && clock_ticks - pressed_at < 3)
            ended_by(presser);
        nx_net_value ending[2] = {{.num = *finish & 255}, {.num = round_id}};
        if (!*finish || nx_net_send(net, wire, host ? NX_NET_TO_ALL : NX_NET_HOST_ID, ENDED, ending, 2))
            level_end = *finish;
    }
    share_people(same_map);
    if (!tick || !same_map)
        return;
    ++clock_ticks;
    show_people(same_map);
    if (clock_ticks % 60 == 1)
        nx_engine_watch_use(usable, on_use);
    repeat_uses();
    share_ride();
    let_go(0);
    size_t n = nx_engine_actors(known, clock_ticks % SLICES, SLICES, seen, NX_COUNT(seen));
    for (size_t i = 0; i < n; ++i) {
        nx_actor self;
        if (door_kind(seen[i].kind) && local_player(&self) && apart(self.pos, seen[i].start) < 320 * 320)
            tell_ride(&seen[i]);
        if (!monster(seen[i].kind))
            continue;
        if (host)
            meet_new(&seen[i]);
        else if (ready_at)
            adopt(&seen[i]);
    }
    if (host) {
        share_beasts();
        for (int id = 2; id <= NX_NET_PEERS_MAX; ++id)
            if (here(id) && clock_ticks % 3 == 0)
                introduce(id);
    } else {
        catch_up();
        int frozen = !here(NX_NET_HOST_ID) || (people[NX_NET_HOST_ID].flags & PAUSED);
        for (int i = 0; i < HERD; ++i)
            if (herd[i].used)
                follow_beast(&herd[i], i, frozen);
    }
}

static void say(float x, float y, float size, uint32_t color, int align, const char *text)
{
    nx.api.ui_text(nx.api.ctx, x, y, text, strlen(text), size, color, align);
}

static void say_news(void)
{
    const char *at = said;
    if (nx_net_now_ms() - said_at > SAY_MS)
        said[0] = 0;
    for (float y = 0.68f; *at && y < 0.85f; y += 0.034f) {
        char line[128];
        size_t n = nx_text_fit(at, 12, 440);
        snprintf(line, sizeof line, "%.*s", (int)n, at);
        say(0.5f, y, 0.025f, 0xffd070ff, NX_GAME_ALIGN_CENTER, line);
        for (at += n; *at == ' ';)
            ++at;
    }
}

void nx_coop_draw(void)
{
    nx_actor a;
    float look[3], y = 0.17f;
    int state = nx_net_state_get(net);
    char line[96];
    if (nx.api.ui_text && nx.ctx->in_level)
        say_news();
    if (wire >= 0 && nx.api.ui_text && level_end && state == NX_NET_JOINED && nx_coop_follows()) {
        snprintf(line, sizeof line, "The next map starts when %s presses fire.", name_of(NX_NET_HOST_ID));
        say(0.5f, 0.94f, 0.025f, 0xffd070ff, NX_GAME_ALIGN_CENTER, line);
    }
    if (wire < 0 || !nx.api.ui_text || !nx.ctx->in_level || (state != NX_NET_HOSTING && state != NX_NET_JOINED) ||
        !local_player(&a) || !nx.api.ent_ori(nx.api.ctx, a.ent.index, look))
        return;
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id) {
        const person *p = &people[id];
        uint32_t away = mood(id);
        if (id == me() || !p->spoke)
            continue;
        const char *name = name_of(id);
        float d = sqrtf(apart(p->shown, a.pos));
        if (!here(id))
            snprintf(line, sizeof line, "%s: %s", name,
                     away & SILENT ? "no answer" : away & AWAY ? "in the menu" : "loading");
        else if (p->flags & FINISHED)
            snprintf(line, sizeof line, "%s: at the exit", name);
        else if (p->flags & PAUSED)
            snprintf(line, sizeof line, "%s: paused", name);
        else if (!(p->flags & ALIVE))
            snprintf(line, sizeof line, "%s: down", name);
        else
            snprintf(line, sizeof line, "%s: %u health", name, p->hp);
        say(0.98f, y, 0.022f, 0xffffffff, NX_GAME_ALIGN_RIGHT, line);
        y += 0.03f;
        if (!p->body.gen)
            continue;
        double yaw = look[0] * 0.0174532925, pitch = look[1] * 0.0174532925;
        double dx = p->shown[0] - a.pos[0], dz = p->shown[2] - a.pos[2], flat = sqrt(dx * dx + dz * dz);
        double turn = remainder(yaw - atan2(-dx, -dz), 6.28318530717959);
        double rise = atan2(p->shown[1] + 40 - a.pos[1], flat > 1 ? flat : 1) - pitch;
        if (fabs(turn) < 0.75 && fabs(rise) < 0.6)
            say((float)(0.5 + 0.5 * tan(turn)), (float)(0.5 - 0.85 * tan(rise)), 0.018f, 0xffd070ff,
                NX_GAME_ALIGN_CENTER, name);
        else if (d >= 2 * ELBOW) {
            snprintf(line, sizeof line, turn < 0 ? "< %s %.0f" : "%s %.0f >", name, d / 32);
            say(turn < 0 ? 0.02f : 0.98f, 0.5f, 0.022f, 0xffd070ff, turn < 0 ? NX_GAME_ALIGN_LEFT : NX_GAME_ALIGN_RIGHT,
                line);
        }
    }
}
