#include "../../src/loader/mod_coop_beasts.h"
#include "../../src/loader/mod_coop_state.h"
#include "../../src/loader/mod_body.h"
#include "record.h"
#include "robot.h"
#include <windows.h>

enum { KNOWN = 1024, SEEN = 512 + NX_NET_PEERS_MAX - 1 };
#define FILE_NAME L"\\mods\\coop_record.bin"

static struct {
    nx_game_ent ent;
    int number;
} known[KNOWN];
static unsigned known_round;
static unsigned char buffer[1 << 20] __attribute__((aligned(8)));
static size_t used;
static HANDLE file = INVALID_HANDLE_VALUE;
static int on, mark;

uint64_t coop_clock_us(void)
{
    FILETIME t;
    static void (WINAPI *clock_fn)(LPFILETIME);
    if (!clock_fn) {
        FARPROC fn = GetProcAddress(GetModuleHandleA("kernel32.dll"), "GetSystemTimePreciseAsFileTime");
        memcpy(&clock_fn, &fn, sizeof fn);
        if (!clock_fn)
            clock_fn = GetSystemTimeAsFileTime;
    }
    clock_fn(&t);
    return (((uint64_t)t.dwHighDateTime << 32 | t.dwLowDateTime) - 116444736000000000ull) / 10;
}

double coop_record_silence(void)
{
    double now = (double)nx_net_now_ms(), last = 0;
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
        last = fmax(last, id == coop_me() ? 0 : (double)people[id].heard);
    return last > 0 ? now - last : 0;
}

void coop_record_kill(void)
{
    static nx_game_ent all[SEEN];
    size_t n = nx_engine_beasts(all, SEEN);
    for (size_t i = 0; i < n; ++i) {
        nx_actor a;
        if (coop_beast_number(all[i]) >= 0 && nx_engine_actor(all[i], &a) && a.hp > 0)
            nx_engine_beast_hurt(all[i], a.hp + 5, coop_person_ent(coop_me()), -1);
    }
}

void coop_record_send(int tag, int skip, int slay)
{
    uint32_t me = coop_person_ent(coop_me());
    for (unsigned i = 0; me && i < placements.count; ++i) {
        nx_actor a;
        nx_wire w;
        if (!coop_actor_at(i, &a) || !nx_engine_wire(a.ent, &w, 0) || w.sends != tag || (slay ? !coop_monster(a.kind) || a.hp <= 0 : !coop_usable(a.kind)) || skip--)
            continue;
        nx_log("coop robot: %s row %u, sends %d: %d", a.kind, i, tag,
               slay ? nx_engine_beast_hurt(a.ent, a.hp + 5, me, -1) : nx_engine_use(a.ent, me));
        return;
    }
    nx_log("coop robot: nothing sends %d", tag);
}

void coop_record_flood(int kind, float pace, const float from[3], float yaw)
{
    for (int i = 0; i < 6 * COOP_PELLETS; ++i) {
        float way = yaw + (float)(i % COOP_PELLETS - COOP_PELLETS / 2) * 0.01f;
        nx_body_shot b = {.kind = kind, .pos = {from[0], from[1] + 2 * (float)(i / COOP_PELLETS), from[2]},
                          .speed = {-sinf(way) * pace, 0, -cosf(way) * pace}};
        coop_fired_shot(&b);
    }
}

void coop_record_start(void)
{
    wchar_t path[1024];
    if (on || wcslen(nx.ctx->game_dir) + NX_COUNT(FILE_NAME) > NX_COUNT(path))
        return;
    wcscpy(path, nx.ctx->game_dir);
    wcscat(path, FILE_NAME);
    file = CreateFileW(path, GENERIC_WRITE, FILE_SHARE_READ, NULL, CREATE_ALWAYS, 0, NULL);
    on = file != INVALID_HANDLE_VALUE;
    nx_log("coop record: %s", on ? "mods/coop_record.bin" : "cannot write the file");
}

void coop_record_flush(void)
{
    DWORD done;
    if (on && used)
        WriteFile(file, buffer, (DWORD)used, &done, NULL);
    used = 0;
}

void coop_record_mark(int number) { mark = number; }

static int moves(const char *kind)
{
    return !strncmp(kind, "xDoor", 5) || !strncmp(kind, "xPath", 5) || !strncmp(kind, "xDest", 5) || strstr(kind, "Vator") != NULL;
}

void coop_record_movers(void)
{
    static nx_actor all[64];
    static char text[1 << 16];
    static size_t len;
    static int last = -1, told;
    static unsigned load;
    const int32_t *time = (const int32_t *)(uintptr_t)nx_addr_of("game.map_time"), *ends = (const int32_t *)(uintptr_t)nx_addr_of("level.end");
    const int32_t *kick = (const int32_t *)(uintptr_t)nx_addr_of("player.kick_until");
    float partner[3] = {0};
    nx_actor self, under = {0};
    nx_lift l;
    if (!nx.ctx->in_level || !time || !ends || !kick || *time == last || !coop_local_player(&self))
        return;
    last = *time;
    size_t n = nx_engine_actors(moves, 0, 1, all, NX_COUNT(all));
    if (load != coop.loads || !told) {
        load = coop.loads;
        told = 1;
        for (size_t i = 0; i < n; ++i)
            len += (size_t)snprintf(text + len, 128, "M %d %s %.0f %.0f %.0f\n", (int)i, all[i].kind, (double)all[i].start[0],
                                    (double)all[i].start[1], (double)all[i].start[2]);
    }
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
        if (id != coop_me() && people[id].body.gen)
            memcpy(partner, people[id].shown, sizeof partner);
    int rides = nx_engine_ridden(self.ent, &under);
    len += (size_t)snprintf(text + len, 256, "T %.0f %d %d %d %.0f %.2f %.2f %.2f %s %.2f %.2f %.2f", (double)coop_clock_us() / 1000, last,
                            *ends, *kick > last, (double)self.hp, (double)self.pos[0], (double)self.pos[1], (double)self.pos[2],
                            rides ? under.kind : "-", (double)partner[0], (double)partner[1], (double)partner[2]);
    for (size_t i = 0; i < n; ++i) {
        int runs = nx_engine_lift(all[i].ent, &l, 0);
        len += (size_t)snprintf(text + len, 128, " | %.1f %d %d %.2f %d", runs ? (double)l.frame : -1, runs ? l.still : 0, runs ? l.up : 0,
                                (double)all[i].pos[1], runs ? l.wait + 1000 * all[i].asleep : 0);
    }
    len += (size_t)snprintf(text + len, 4, "\n");
    if (last % 30 == 0 || len > sizeof text - 12000) {
        nx_file_write("mods/coop_movers.txt", text, len, 1);
        len = 0;
    }
}

static int number_of(nx_game_ent ent)
{
    unsigned at = (ent.index * 31 + ent.gen) % KNOWN;
    int now = coop_beast_number(ent);
    if (known_round != coop.loads)
        memset(known, 0, sizeof known);
    known_round = coop.loads;
    if (now >= 0) {
        known[at].ent = ent;
        known[at].number = now;
    }
    return now >= 0 ? now : coop_same_ent(known[at].ent, ent) ? known[at].number : -1;
}

static const uint8_t *body_of(uint32_t id)
{
    uint64_t ptr = 0;
    return nx_game_call("ent.by_id", &id, 1, &ptr) || !nx_mem_readable((void *)(uintptr_t)(uint32_t)ptr, 0x400)
               ? NULL
               : (const uint8_t *)(uintptr_t)(uint32_t)ptr;
}

static void read(const uint8_t *body, const char *field, void *out, size_t len)
{
    uint32_t at = nx_addr_of(field);
    memset(out, 0, len);
    if (body && at)
        memcpy(out, body + at, len);
}

static float turned(float yaw) { return (float)remainder((double)yaw, 2 * 3.14159265358979); }

static int own_move(const uint8_t *body, const float pos[3], int step, int alive)
{
    static float was[3];
    static int then;
    float high, now, speed = hypotf(pos[0] - was[0], pos[2] - was[2]) / (float)(step > then ? step - then : 1);
    int32_t busy, slide;
    uint8_t grounded;
    memcpy(was, pos, sizeof was);
    then = step;
    read(body, "player.grounded", &grounded, 1);
    read(body, "player.slide", &slide, 4);
    read(body, "player.height", &high, 4);
    read(body, "player.height_now", &now, 4);
    read(body, "player.busy_until", &busy, 4);
    return !alive                    ? MOVE_DEAD
           : !grounded               ? MOVE_AIR
           : slide > 0 || now < high ? MOVE_CROUCH
           : speed > 1               ? MOVE_RUN
           : busy > step             ? MOVE_FIRE
                                     : MOVE_STAND;
}

static void drawn(int id, record_player *r)
{
    const nx_body *b = nx_body_worn(id);
    if (!b)
        return;
    r->yaw = turned(b->yaw);
    r->pitch = b->pitch;
    r->move = b->lying > 0   ? MOVE_DEAD
              : b->air       ? MOVE_AIR
              : b->crouched  ? MOVE_CROUCH
              : b->speed > 1 ? MOVE_RUN
              : b->aiming    ? MOVE_FIRE
                             : MOVE_STAND;
}

int coop_together(int count)
{
    int present = 1;
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
        present += id != coop_me() && coop_here(id);
    return present >= count;
}

int coop_friend(float out[3], float *yaw)
{
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
        if (id != coop_me() && coop_here(id) && (people[id].flags & ALIVE)) {
            memcpy(out, people[id].pos, sizeof people[id].pos);
            *yaw = people[id].yaw;
            return 1;
        }
    return 0;
}

void coop_record(void)
{
    static nx_actor seen[SEEN];
    static int last = -1;
    const int32_t *time = (const int32_t *)(uintptr_t)nx_addr_of("game.map_time");
    nx_actor a;
    float look[3] = {0};
    if (!on || !nx.ctx->in_level || !coop.joined || !time || *time == last)
        return;
    last = *time;
    size_t n = nx_engine_actors(coop_monster, 0, 1, seen, SEEN), monsters = 0;
    record_monster *m = (record_monster *)(void *)(buffer + used + sizeof(record_frame));
    record_frame f = {.magic = RECORD_MAGIC, .step = (uint32_t)last, .load = coop.loads, .us = coop_clock_us(),
                        .self = coop_me(), .mark = mark};
    mark = 0;
    for (size_t i = 0; i < n; ++i) {
        const uint8_t *body = body_of(seen[i].ent.index);
        if (coop_is_body(seen[i].ent) || !body)
            continue;
        record_monster *r = &m[monsters++];
        memset(r, 0, sizeof *r);
        r->number = number_of(seen[i].ent);
        r->ent = (int32_t)seen[i].ent.index;
        r->gen = (int32_t)seen[i].ent.gen;
        memcpy(r->pos, seen[i].pos, sizeof r->pos);
        r->look = turned(seen[i].yaw);
        r->hp = seen[i].hp;
        r->asleep = seen[i].asleep != 0;
        read(body, "ent.state", &r->state, 4);
        read(body, "ent.turn", &r->yaw, 4);
        read(body, "ent.frame", &r->frame, 4);
        read(body, "ent.anim_first", &r->first, 4);
        read(body, "ent.anim_last", &r->last, 4);
        read(body, "ent.dead", &r->dead, 1);
        read(body, "ent.shown", &r->hidden, 1);
        r->hidden = !r->hidden;
        r->yaw = turned(r->yaw);
        strncpy(r->kind, seen[i].kind, sizeof r->kind - 1);
    }
    f.monsters = (uint16_t)monsters;
    record_player *p = (record_player *)(void *)(m + monsters);
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id) {
        record_player r = {.id = id, .own = id == coop_me()};
        if (r.own ? !coop_local_player(&a) : !people[id].body.gen || !nx_engine_actor(people[id].body, &a))
            continue;
        nx_body b = {0};
        memcpy(r.pos, a.pos, sizeof r.pos);
        r.hp = r.own ? a.hp : (float)people[id].hp;
        r.alive = r.own ? a.hp > 0 : (people[id].flags & ALIVE) != 0;
        const uint8_t *body = body_of(a.ent.index);
        if (!r.own)
            memcpy(r.pos, people[id].shown, sizeof r.pos);
        else if (nx_body_read(a.ent, &b))
            r.pos[1] = b.feet[1] + 128;
        if (r.own) {
            r.move = own_move(body, r.pos, last, r.alive);
            if (nx.api.ent_ori(nx.api.ctx, a.ent.index, look)) {
                r.yaw = turned(look[0] * 0.0174532925f);
                r.pitch = look[1] * 0.0174532925f;
            }
        } else
            drawn(id, &r);
        p[f.players++] = r;
    }
    memcpy(buffer + used, &f, sizeof f);
    used = (size_t)((unsigned char *)(p + f.players) - buffer);
    if (used > sizeof buffer / 4 || !(last % 60))
        coop_record_flush();
}

static int share_kind(const char *kind)
{
    const char *const kinds[] = {"xGlass", "xCrate", "xWallGen", "xWalkItem", "xEnergyDoor",
                                  "xSwitch", "xSwitchShoot", "xSwitchShootOnce", "xDoorShoot", "xTurret"};
    return coop_listed(kind, kinds, NX_COUNT(kinds));
}

static int any_kind(const char *kind) { return kind[0] == 'x'; }

static int is_barrel(nx_game_ent ent)
{
    coop_change c = {.kind = PROP_BARREL};
    return coop_props.read(ent, &c);
}

static void record_launch(const coop_fired *f)
{
    char line[192];
    int len = snprintf(line, sizeof line, "L %.0f %u %u %d %.1f %.1f %.1f %.3f %.3f\n",
                       (double)coop_clock_us() / 1000, coop.loads, f->seq, f->kind,
                       (double)f->pos[0], (double)f->pos[1], (double)f->pos[2],
                       (double)f->way[0][0], (double)f->way[0][1]);
    if (len > 0 && (size_t)len < sizeof line)
        nx_file_write("mods/coop_share.txt", line, (size_t)len, 1);
}

static void record_impact(const coop_change *c, float damage, int action)
{
    char line[128];
    int len = snprintf(line, sizeof line, "H %.0f %u %u %u %u %.1f %d\n", (double)coop_clock_us() / 1000,
                       coop.loads, c->shot, c->row, c->kind, (double)damage, action);
    if (len > 0 && (size_t)len < sizeof line)
        nx_file_write("mods/coop_share.txt", line, (size_t)len, 1);
}

static void record_signal(const coop_change *c, int tag)
{
    char line[160];
    int len = snprintf(line, sizeof line, "T %.0f %u %u %u %u %u %u %d\n", (double)coop_clock_us() / 1000,
                       coop.loads, c->row, c->turn, c->shot, c->who, c->ticket, tag);
    if (len > 0 && (size_t)len < sizeof line)
        nx_file_write("mods/coop_share.txt", line, (size_t)len, 1);
}

void coop_record_share(void)
{
    coop_switch_log = record_signal;
    coop_launch_log = record_launch;
    coop_impact_log = record_impact;
    static nx_actor actors[512];
    char prize[65] = "-", state[2048], line[2304];
    int glass = 0, crate = 0, barrel = 0, generator = 0;
    size_t pos = 0;
    size_t n = nx_engine_actors(any_kind, 0, 1, actors, NX_COUNT(actors));
    for (size_t i = 0; i < n; ++i) {
        const nx_actor *a = &actors[i];
        const char *k = a->kind;
        nx_wire w = {0};
        nx_lift l = {0};
        const int blast = is_barrel(a->ent);
        if (!blast && !share_kind(k))
            continue;
        if (!strcmp(k, "xGlass"))
            ++glass;
        else if (!strcmp(k, "xCrate") && a->start[0] < 0)
            ++crate;
        else if (blast)
            ++barrel;
        else if (!strcmp(k, "xWallGen"))
            generator = a->hp > 0;
        else if (!strcmp(k, "xWalkItem") && fabsf(a->start[0] + 1320) < 160)
            nx_engine_param(a->ent, prize);
        if (!strncmp(k, "xSwitch", 7) || !strcmp(k, "xDoorShoot") || !strcmp(k, "xEnergyDoor")) {
            nx_engine_wire(a->ent, &w, 0);
            nx_engine_lift(a->ent, &l, 0);
        }
        int len = snprintf(state + pos, sizeof state - pos, " | %s %.0f %.0f %.0f %.0f %d %d %d %.1f", k,
                           (double)a->pos[0], (double)a->pos[1], (double)a->pos[2], (double)a->hp,
                           w.tag, w.off, l.up, (double)l.frame);
        if (len < 0 || (size_t)len >= sizeof state - pos)
            break;
        pos += (size_t)len;
    }
    state[pos] = 0;
    size_t len = (size_t)snprintf(line, sizeof line, "S %.0f %u %d %d %d %d %s%s\n",
                                  (double)coop_clock_us() / 1000, coop.loads, glass, crate, barrel, generator, prize, state);
    if (len < sizeof line)
        nx_file_write("mods/coop_share.txt", line, len, 1);
}

static unsigned pressed_load;

static void record_row(const char *event, unsigned row, unsigned gen, unsigned seq, int result)
{
    char line[128];
    if (!strcmp(event, "use") && result == 11)
        pressed_load = coop.loads;
    int len = snprintf(line, sizeof line, "%u %s %u %u %u %d\n", coop.ticks, event, row, gen, seq, result);
    if (len > 0 && len < (int)sizeof line)
        nx_file_write("mods/coop_rows.txt", line, (size_t)len, 1);
}

void coop_record_rows(int ready, int late)
{
    static unsigned load, shot, direct;
    static int counts[2];
    static uint8_t alive[COOP_ROWS];
    int host = nx_net_is_host(coop.net);
    coop_row_log = record_row;
    if (load != coop.loads) {
        load = coop.loads;
        shot = direct = 0;
        counts[0] = counts[1] = -1;
        memset(alive, 0, sizeof alive);
        record_row("map", placements.count, 0, load, placements.valid);
    }
    if (!placements.valid || (!host && !coop.ready_at))
        return;
    uint32_t me = coop_person_ent(coop_me());
    if (!me)
        return;
    for (unsigned i = 0; i < placements.count; ++i) {
        nx_actor a;
        nx_wire w;
        int found = coop_actor_at(i, &a);
        if (placements.at[i].name[0] && coop_monster(placements.at[i].name)) {
            int live = found && a.hp > 0;
            if (alive[i] != live + 1) {
                alive[i] = (uint8_t)(live + 1);
                record_row("alive", i, placements.at[i].ent.gen, load, live);
            }
        }
        if (!found || !nx_engine_wire(a.ent, &w, 0))
            continue;
        if (placements.at[i].kind == PROP_COUNTER && (w.tag == 31 || w.tag == 32)) {
            coop_change c = {.kind = PROP_COUNTER};
            if (coop_props.read(a.ent, &c) && counts[w.tag - 31] != c.wait) {
                counts[w.tag - 31] = c.wait;
                record_row("counter", i, 0, (unsigned)w.tag, c.wait);
            }
        }
        if (ready && pressed_load != load && w.sends == 11 && coop_usable(a.kind)) {
            pressed_load = load;
            record_row("press", i, 0, load, nx_engine_use(a.ent, me));
        }
        if (!host || !coop_monster(a.kind) || coop_beast_number(a.ent) < 0 || a.hp <= 0)
            continue;
        if (w.sends == 31 && !shot && (late || ready)) {
            shot = 1;
            record_row("lethal", i, 0, load, nx_engine_beast_hurt(a.ent, a.hp + 5, me, -1));
        } else if (w.sends == 32 && !direct && ready && counts[0] == 1) {
            direct = 1;
            record_row("kill", i, 0, load, nx_engine_actor_set(&a, NX_ACTOR_KILL));
        }
    }
}

static int puzzling(const char *name, const uint8_t *b)
{
    static const char *const parts[] = {"Door", "Path", "Vator", "Switch", "Trig", "Elevator", "LiftCall", "NumPad", "Activator", "Toggle", "KeyCard"};
    int32_t tag, sends;
    if (coop_monster(name))
        return 0;
    for (size_t i = 0; i < NX_COUNT(parts); ++i)
        if (strstr(name, parts[i]))
            return 1;
    memcpy(&tag, b + 0x19c, 4);
    memcpy(&sends, b + 0x1a0, 4);
    return tag || sends;
}

void coop_record_puzzle(void)
{
    static uint32_t was[COOP_ROWS][12];
    static char text[65536];
    static unsigned load, armed;
    static int last;
    int step = *(const int32_t *)(uintptr_t)nx_addr_of("game.map_time");
    if (!nx.ctx->in_level || !placements.valid || (step == last && load == coop.loads) || step % 6)
        return;
    last = step;
    unsigned me = coop.ready_at || nx_net_is_host(coop.net);
    nx_actor self = {0};
    coop_local_player(&self);
    size_t at = (size_t)snprintf(text, sizeof text, "S %.0f %u %d %u %s %.0f %.1f %.1f %.1f\n", (double)coop_clock_us() / 1000,
                                 coop.loads, step, me, nx.map, (double)self.hp, (double)self.pos[0], (double)self.pos[1], (double)self.pos[2]);
    if (load != coop.loads || (me && !armed))
        memset(was, 0xff, sizeof was);
    load = coop.loads;
    armed = me;
    for (unsigned i = 0; i < placements.count && at < sizeof text - 400; ++i) {
        const coop_row *r = &placements.at[i];
        const uint8_t *b = r->ent.gen && r->name[0] ? body_of(r->ent.index) : NULL;
        nx_actor a;
        uint32_t now[12] = {0};
        if (!r->ent.gen || !r->name[0] || coop_monster(r->name))
            continue;
        if (b && nx_engine_actor(r->ent, &a) && !b[0x50]) {
            if (!puzzling(r->name, b))
                continue;
            now[0] = 1 | (uint32_t)b[0x52] << 1 | (uint32_t)b[0xf4] << 2;
            static const uint16_t from[] = {0x1ac, 0xe4, 0x5c, 0x12c, 0x19c, 0x1a0, 0x1cc, 0x1d0, 0x40};
            for (size_t j = 0; j < NX_COUNT(from); ++j)
                memcpy(&now[j + 1], b + from[j], 4);
            now[10] = (uint32_t)(int)a.pos[1];
        }
        if (!memcmp(now, was[i], sizeof now))
            continue;
        memcpy(was[i], now, sizeof now);
        float frame;
        memcpy(&frame, &now[2], 4);
        at += (size_t)snprintf(text + at, sizeof text - at, "R %u %s %d %d %d %d %d %.1f %d %d %d %d %d %d %x %.0f %.0f %.0f\n", i, r->name,
                               now[0] & 1, now[0] >> 1 & 1, now[0] >> 2 & 1, (int)now[1], 0, (double)frame, (int)now[3], (int)now[4], (int)now[5],
                               (int)now[6], (int)now[7], (int)now[8], now[9], (double)r->start[0], (double)(int)now[10], (double)r->start[2]);
    }
    nx_file_write("mods/coop_puzzle.txt", text, at, 1);
}
