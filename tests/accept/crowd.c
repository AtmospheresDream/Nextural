#include "mod_coop.h"
#include "mod_coop_wire.h"
#include "nx_mods.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

enum { GUESTS = NX_NET_PEERS_MAX - 1 };

enum { UP = PRESENT | ALIVE, SCENES = 8, SCENE_SECONDS = 4 };
typedef struct {
    float turn, far, rise, face, pitch;
    unsigned flags, hp, gun;
    float round;
} place;

static const place standing[GUESTS] = {
    {0.70f, 400, 0, 3.1f, 0, UP, 1023, 3, 0},      {-0.70f, 400, 0, 3.1f, 0, UP | PAUSED, 100, 2, 0},
    {0.05f, 150, 60, 3.1f, 0, UP, 100, 4, 0},      {1.60f, 3000, 0, 0, 0, UP, 100, 4, 0},
    {-1.60f, 3000, 0, 0, 0, PRESENT | FINISHED, 0, 4, 0}, {0.20f, 900, 0, 2.5f, 0, PRESENT, 0, 4, 0},
    {3.10f, 30000, 0, 0, 0, UP, 100, 4, 0}};
static const place scenes[SCENES][GUESTS] = {
    {{0.35f, 260, 0, 3.1f, 0, UP, 200, 3, 0}, {0.12f, 260, 0, 2.2f, 0.5f, UP, 140, 2, 0}, {-0.12f, 260, 0, 4.0f, -0.5f, UP, 40, 4, 0},
     {-0.35f, 260, 0, 1.6f, 0, UP | CROUCHED, 200, 6, 0}, {0.55f, 300, 0, 0, 0, UP | KICKING, 90, 7, 0},
     {-0.55f, 300, 0, 3.1f, 0, UP | AIMING, 10, 9, 0}, {0, 420, 0, 3.1f, 0, PRESENT, 0, 3, 0}},
    {{0, 200, 0, 3.1f, 0, UP, 200, 3, 0}, {0, 300, 0, 3.1f, 0, UP, 200, 3, 0}, {0.02f, 420, 0, 3.1f, 0, UP, 150, 3, 0},
     {0, 560, 0, 3.1f, 0, UP, 30, 3, 0}, {-0.02f, 800, 0, 3.1f, 0, UP, 200, 3, 0}, {0, 1100, 0, 3.1f, 0, UP | PAUSED, 200, 3, 0},
     {0.01f, 1500, 0, 3.1f, 0, UP, 200, 3, 0}},
    {{0.3f, 70, 0, 3.1f, 0, UP, 200, 3, 0}, {-0.3f, 110, 0, 3.1f, 0, UP, 70, 1, 0}, {0.75f, 300, 0, 3.1f, 0, UP, 200, 5, 0},
     {-0.75f, 300, 0, 3.1f, 0, UP, 200, 2, 0}, {0.8f, 700, 0, 3.1f, 0, UP, 200, 2, 0}, {-0.83f, 700, 0, 3.1f, 0, UP, 200, 2, 0},
     {0, 2600, 0, 3.1f, 0, UP, 200, 2, 0}},
    {{0.2f, 300, 260, 3.1f, -0.6f, UP, 200, 3, 0}, {-0.2f, 300, -200, 3.1f, 0.6f, UP, 200, 3, 0},
     {0.5f, 400, 420, 3.1f, 0, UP, 200, 3, 0}, {-0.5f, 400, -380, 3.1f, 0, UP, 200, 3, 0}, {0.1f, 200, 700, 3.1f, 0, UP, 200, 3, 0},
     {-0.1f, 200, -700, 3.1f, 0, UP, 200, 3, 0}, {0, 900, 0, 3.1f, 0, UP, 200, 3, 0}},
    {{1.6f, 400, 0, 0, 0, UP, 200, 3, 0}, {-1.6f, 400, 0, 0, 0, UP, 200, 3, 0}, {2.6f, 700, 0, 0, 0, UP, 200, 3, 0},
     {-2.6f, 700, 0, 0, 0, UP, 30, 3, 0}, {3.14f, 300, 0, 0, 0, UP, 200, 3, 0}, {1.2f, 2000, 300, 0, 0, UP, 200, 3, 0},
     {-1.2f, 5000, -300, 0, 0, PRESENT, 0, 3, 0}},
    {{0.3f, 420, 0, 0, 0, UP, 200, 3, 90}, {-0.3f, 420, 0, 0, 0, UP, 200, 4, -90}, {0, 600, 0, 0, 0, UP, 200, 2, 200},
     {0, 330, 0, 0, 0, UP, 200, 6, 60}, {0.4f, 700, 0, 0, 0, UP | IN_AIR, 200, 7, 0}, {-0.4f, 700, 0, 0, 0, UP | IN_AIR, 200, 9, 0},
     {0, 900, 0, 0, 0, UP, 200, 1, 260}},
    {{0.25f, 300, 0, 2.6f, 0, PRESENT, 0, 3, 0}, {-0.25f, 300, 0, 3.6f, 0, PRESENT, 0, 4, 0}, {0, 450, 0, 1.2f, 0, PRESENT, 0, 2, 0},
     {0.5f, 420, 0, 0, 0, PRESENT, 0, 6, 0}, {-0.5f, 420, 0, 5, 0, PRESENT, 0, 7, 0}, {0.1f, 700, 0, 3.1f, 0, UP, 200, 3, 0},
     {-0.1f, 700, 0, 3.1f, 0, UP, 200, 3, 0}},
    {{0.30f, 350, 0, 3.1f, 0, UP, 200, 1, 0}, {0.20f, 350, 0, 3.1f, 0, UP, 200, 2, 0}, {0.10f, 350, 0, 3.1f, 0, UP, 200, 3, 0},
     {0, 350, 0, 3.1f, 0, UP, 200, 4, 0}, {-0.10f, 350, 0, 3.1f, 0, UP, 200, 5, 0}, {-0.20f, 350, 0, 3.1f, 0, UP, 200, 6, 0},
     {-0.30f, 350, 0, 3.1f, 0, UP, 200, 7, 0}}};

static const char *const names[GUESTS] = {"Anna", "Bert the Builder", "Chris", "xX_Dragonslayer_Xx", "Eve", "Fritz", "Rosamunde"};
static nx_net *guests[GUESTS];
static float host[3], look;
static int seen, coop, moving, load;
static struct {
    uint32_t bits;
    uint16_t newest;
    uint8_t round;
    int any;
} beats[GUESTS];

static void confirm(int i, const uint8_t *in)
{
    uint16_t number = (uint16_t)(in[1] | in[2] << 8);
    int ahead = (int16_t)(uint16_t)(number - beats[i].newest);
    if (!beats[i].any || beats[i].round != in[0] || ahead > 32) {
        beats[i].bits = 0;
        beats[i].newest = number;
    } else if (ahead > 0) {
        beats[i].bits = (uint32_t)((uint64_t)beats[i].bits << ahead) | 1u << (ahead - 1);
        beats[i].newest = number;
    } else if (ahead < 0 && ahead >= -32)
        beats[i].bits |= 1u << (-ahead - 1);
    beats[i].round = in[0];
    beats[i].any = 1;
}

static void heard(void *user, int mod, int msg, int from, const nx_net_value *v, int n)
{
    coop_told t;
    (void)mod;
    if (msg == BEASTS && v[0].len > 2)
        confirm((int)(intptr_t)user, (const uint8_t *)v[0].str);
    if (user || msg != PEOPLE || from != NX_NET_HOST_ID || n != 1 || v[0].len < 3 ||
        !coop_told_person((const uint8_t *)v[0].str + 3, v[0].len - 3, &t) || !(t.flags & PRESENT))
        return;
    memcpy(host, t.pos, sizeof host);
    look = t.yaw;
    load = (int)t.load;
    seen = 1;
}

static int any_map(void *user, const char *map)
{
    (void)user;
    return map != NULL;
}

static void ended(void *user, const char *why)
{
    printf("guest %d ended: %s\n", (int)(intptr_t)user, why);
}

static size_t fire(uint8_t *out, int i, const coop_told *t, uint64_t now)
{
    static const struct {
        int kind, n;
        float speed;
        unsigned rest;
    } guns[10] = {[1] = {NX_SHOT_TOOL, 1, 64, 1500},   [2] = {NX_SHOT_PLASMA, 1, 70, 400}, [3] = {NX_SHOT_SHELL, 13, 300, 900},
                  [4] = {NX_SHOT_SHELL, 1, 300, 70},   [5] = {NX_SHOT_CHARGE, 1, 28, 1500}, [6] = {NX_SHOT_GRENADE, 1, 20, 1200},
                  [7] = {NX_SHOT_FLAME, 1, 38, 70},    [9] = {NX_SHOT_FLOW, 1, 80, 70}};
    static uint64_t last[GUESTS];
    static unsigned count[GUESTS];
    coop_fired f = {.id = t->id, .kind = guns[t->gun].kind, .n = guns[t->gun].n, .speed = guns[t->gun].speed};
    float ahead = 0;
    out[0] = 0;
    if (!f.n || now - last[i] < guns[t->gun].rest)
        return 1;
    last[i] = now;
    f.seq = ++count[i] & 255;
    if (f.kind == NX_SHOT_CHARGE && !(f.seq & 1))
        f.kind = NX_SHOT_BLAST, ahead = 900;
    memcpy(f.pos, t->pos, sizeof f.pos);
    f.pos[0] -= ahead * sinf(t->yaw);
    f.pos[1] += ahead > 0 ? -112 : 13;
    f.pos[2] -= ahead * cosf(t->yaw);
    for (int k = 0; k < f.n; ++k) {
        f.way[k][0] = t->yaw + 3.14159265f + (f.n > 1 ? 0.012f * (float)(k % 5 - 2) : 0);
        f.way[k][1] = t->pitch + (f.n > 1 ? 0.012f * (float)(k / 5 - 1) : 0);
    }
    out[0] = 1;
    return 1 + coop_tell_fired(out + 1, &f);
}

static void share(int i, uint64_t now)
{
    int scene = (int)(time(NULL) / SCENE_SECONDS % SCENES);
    const place *p = moving ? &scenes[scene][i] : &standing[i];
    float turn = look - p->turn, at = (float)(now % 100000) / 1000;
    uint8_t out[3 + COOP_PERSON_BYTES + 1 + COOP_FIRED_BYTES + 4 * COOP_PELLETS] = {(uint8_t)now, (uint8_t)(now >> 8), 1};
    coop_told t = {.id = i + 2, .load = (unsigned)load, .flags = seen ? p->flags : AWAY, .hp = p->hp, .gun = p->gun,
                   .yaw = look + p->face, .pitch = p->pitch};
    if (nx_net_state_get(guests[i]) != NX_NET_JOINED)
        return;
    t.pos[0] = host[0] - sinf(turn) * p->far;
    t.pos[1] = host[1] + p->rise;
    t.pos[2] = host[2] - cosf(turn) * p->far;
    if (p->round != 0) {
        float spin = at * 600 / p->round;
        t.pos[0] += fabsf(p->round) * cosf(spin);
        t.pos[2] += fabsf(p->round) * sinf(spin);
        t.yaw = p->round > 0 ? 3.14159265f - spin : -spin;
    }
    if (p->flags & IN_AIR)
        t.pos[1] += 60 * fabsf(sinf(3 * at));
    size_t len = 3 + coop_tell_person(out + 3, &t);
    if (moving && (scene == 0 || scene == 7) && t.flags & ALIVE)
        len += fire(out + len, i, &t, now);
    nx_net_value v = {.str = (const char *)out, .len = len};
    nx_net_send(guests[i], coop, NX_NET_HOST_ID, PEOPLE, &v, 1);
    nx_net_value got[3] = {{.num = beats[i].bits}, {.num = beats[i].newest}, {.num = beats[i].round}};
    if (beats[i].any)
        nx_net_send(guests[i], coop, NX_NET_HOST_ID, HEARD, got, 3);
}

static int bytes(uint8_t out[32], const char *hex)
{
    for (int i = 0; i < 32; ++i)
        if (sscanf(hex + 2 * i, "%2hhx", &out[i]) != 1)
            return 0;
    return 1;
}

int main(int argc, char **argv)
{
    nx_mod_set set;
    nx_vfs_index *index = NULL;
    nx_net_config cfg = {.bans_path = ""};
    const char *ids[NX_NET_MODS_MAX];
    unsigned char net[NX_NET_MODS_MAX];
    uint8_t key[NX_NET_KEY_LEN], order[NX_NET_MODS_MAX];
    uint32_t ip;
    uint16_t port;
    char hash[65];
    size_t slot = 0;
    int count = GUESTS;
    if (argc == 7) {
        if (strlen(argv[6]) != 1 || argv[6][0] < '1' || argv[6][0] > '0' + GUESTS)
            return 64;
        count = argv[6][0] - '0';
    }
    moving = (argc == 6 || argc == 7) && !strcmp(argv[5], "scenes");
    if ((argc != 5 && !moving) || nx_net_join_code_parse(argv[1], strlen(argv[1]), &ip, &port, key) || !bytes(cfg.game_build, argv[2]) ||
        nx_mod_discover(&set, argv[3], 0, NULL, NULL) || nx_mod_build_index(&set, &index, NULL, NULL) ||
        nx_mod_set_hash(&set, index, hash) || !bytes(cfg.mod_set_hash, hash)) {
        fprintf(stderr, "usage: crowd JOIN-CODE EXE-SHA256 MODS-FOLDER NAME [scenes [GUESTS]]\n");
        return 64;
    }
    for (size_t i = 0; i < set.count; ++i) {
        if (!set.mods[i].enabled)
            continue;
        order[set.mods[i].slot] = (uint8_t)slot;
        ids[slot] = set.mods[i].folder;
        net[slot++] = 0;
    }
    coop = (int)slot;
    ids[slot] = "_coop";
    net[slot] = NX_NET_WIDE;
    cfg.mod_ids = ids;
    cfg.mod_net = net;
    cfg.nmods = coop + 1;
    setvbuf(stdout, NULL, _IOLBF, 0);
    for (int i = 0; i < count; ++i) {
        cfg.cb = (nx_net_callbacks){.user = (void *)(intptr_t)i, .message = heard, .map_allowed = any_map, .session_end = ended};
        guests[i] = nx_net_create(&cfg);
        nx_net_direct(guests[i], 1);
        nx_net_order_set(guests[i], order, coop, (const uint8_t[NX_NET_TAG_LEN]){0});
        if (!guests[i] || !nx_coop_messages(guests[i], coop) ||
            nx_net_join(guests[i], 0x7F00000Au + (unsigned)i, ip, port, key, moving ? names[i] : argv[4], nx_net_now_ms())) {
            fprintf(stderr, "guest %d cannot join\n", i);
            return 1;
        }
    }
    for (int told = 0;; nanosleep(&(struct timespec){0, 10000000}, NULL)) {
        static uint64_t shared;
        uint64_t now = nx_net_now_ms();
        int joined = 0;
        for (int i = 0; i < count; ++i) {
            nx_net_poll(guests[i], now);
            joined += nx_net_state_get(guests[i]) == NX_NET_JOINED;
        }
        if (joined != told)
            printf("%d guests joined\n", told = joined);
        if (now - shared < 33)
            continue;
        shared = now;
        for (int i = 0; i < count; ++i)
            share(i, now);
    }
}
