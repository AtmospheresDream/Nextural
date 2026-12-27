#include "../../src/loader/mod_coop_state.h"
#include "../../src/loader/mod_body.h"
#include "record.h"
#include "robot.h"
#include <windows.h>

enum { KNOWN = 1024, SEEN = 512 + NX_NET_PEERS_MAX - 1 };
#define FILE_NAME L"\\mods\\coop_record.bin"

__declspec(dllimport) void WINAPI GetSystemTimePreciseAsFileTime(LPFILETIME);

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
    GetSystemTimePreciseAsFileTime(&t);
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
