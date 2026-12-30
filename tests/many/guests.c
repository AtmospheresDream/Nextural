#include "mod_coop_beasts.h"
#include <stdlib.h>
#include <time.h>

typedef struct {
    nx_net *net;
    int seat, joined, ready, left, failed, load, seen;
    unsigned shots, chats, lines, monsters, doors, ends, peers, variables, rows, waves;
    uint64_t move_at, fire_at, chat_at, next_join;
    uint32_t round;
    uint16_t last;
    uint64_t heard;
    int dirty, pending, called, reply;
    uint8_t page[COOP_HEADER + 34];
    coop_told origin;
} guest;

static int slot, follow, roll = -1, horde = -1;
static uint64_t start;
static uint8_t layout[34], key[NX_NET_KEY_LEN];
static uint16_t port;

static int hex(uint8_t *to, const char *s)
{
    if (strlen(s) != 64)
        return 0;
    for (int i = 0; i < 32; ++i)
        if (sscanf(s + 2 * i, "%2hhx", to + i) != 1)
            return 0;
    return 1;
}

static int allowed(void *ctx, const char *map)
{
    (void)ctx;
    return map != NULL;
}

static void change(void *ctx, const char *map, int epoch, uint64_t seed)
{
    guest *g = ctx;
    (void)seed;
    printf("%llu seat %d map %s epoch %d\n", (unsigned long long)(nx_net_now_ms() - start), g->seat, map, epoch);
    g->load++;
    g->seen = g->ready = g->pending = g->dirty = 0;
    g->heard = 0;
}

static void ended(void *ctx, const char *reason)
{
    guest *g = ctx;
    printf("%llu seat %d ended %s\n", (unsigned long long)(nx_net_now_ms() - start), g->seat, reason);
    g->joined = g->ready = 0;
    if (!g->next_join)
        g->failed = 1;
}

static void variable(void *ctx, int mod, const char *name, const nx_net_var *v)
{
    guest *g = ctx;
    char expected[16];
    if (mod == horde && v->type == NX_NET_VAR_STR) {
        int id;
        if (sscanf(name, "row%d", &id) == 1 && id >= 1 && id <= NX_NET_PEERS_MAX)
            g->rows |= 1u << id;
        if (!strcmp(name, "state") && strstr(v->str, ",wave,"))
            ++g->waves;
    }
    if (mod == roll && v->type == NX_NET_VAR_NUM && v->num >= 2 && v->num <= NX_NET_PEERS_MAX) {
        snprintf(expected, sizeof expected, "seat%d", (int)v->num);
        if (!strcmp(name, expected))
            g->variables |= 1u << (unsigned)v->num;
    }
}

static void beat(guest *g, const uint8_t *data, size_t len)
{
    coop_beat_state states[128];
    coop_head h;
    int n = nxc_take_beats(data, len, &h, states, NX_COUNT(states));
    if (n <= 0 || h.round != g->round || h.load != (unsigned)g->load)
        return;
    g->monsters += (unsigned)n;
    int d = (int16_t)(h.number - g->last);
    if (!g->heard || d > 0) {
        g->heard = !g->heard || d >= 64 ? 1 : (g->heard << d) | 1;
        g->last = h.number;
    } else if (d > -64)
        g->heard |= UINT64_C(1) << -d;
    g->dirty = 1;
}

static void message(void *ctx, int mod, int msg, int from, const nx_net_value *v, int n)
{
    guest *g = ctx;
    if (mod == roll && from == NX_NET_HOST_ID && msg == 0 && n == 1 && v[0].num == nx_net_self(g->net))
        ++g->reply;
    if (from != NX_NET_HOST_ID || mod != slot || n < 1)
        return;
    if (msg == READY && n == 3 && v[0].num == g->load && v[1].num == g->round) {
        g->ready = 1;
        printf("%llu seat %d ready id %d\n", (unsigned long long)(nx_net_now_ms() - start), g->seat, nx_net_self(g->net));
    }
    if (msg == ENDED)
        ++g->ends;
    if (msg == USE || msg == RIDE)
        ++g->doors;
    if (n != 1 || !v->str)
        return;
    const uint8_t *data = (const uint8_t *)v->str;
    size_t len = v->len;
    if (msg == WORLD_PAGE && len == sizeof g->page && data[0] == MAP_PROOF) {
        memcpy(g->page, data, COOP_HEADER);
        memcpy(g->page + COOP_HEADER, layout, sizeof layout);
        memcpy(&g->round, data + 1, 4);
        g->pending = 1;
    } else if (msg == BEASTS)
        beat(g, data, len);
    else if (msg == CHAT && coop_told_chat(data, len, 0, from, ~0u))
        ++g->lines;
    else if (msg == PEOPLE && len >= 3) {
        size_t at = 3;
        for (int i = 0; i < data[2]; ++i) {
            coop_told t;
            size_t size = coop_told_person(data + at, len - at, &t);
            if (!size)
                break;
            at += size;
            if (!(t.flags & PRESENT))
                continue;
            g->peers |= 1u << t.id;
            if (t.id == NX_NET_HOST_ID && (!g->seen || follow)) {
                g->origin = t;
                g->seen = 1;
            }
        }
    }
}

static int send_blob(guest *g, int msg, const uint8_t *data, size_t len)
{
    nx_net_value v = {.str = (const char *)data, .len = len};
    return nx_net_send(g->net, slot, NX_NET_HOST_ID, msg, &v, 1);
}

static void move(guest *g, uint64_t now)
{
    uint8_t data[NX_NET_BLOB_MAX] = {(uint8_t)now, (uint8_t)(now >> 8), 1};
    int index = g->seat - 1;
    float side = 92 * ((float)(index % 6) - 2.5f) + 10 * sinf((float)(now - start) * .005f + (float)index);
    float ahead = 120 + (float)(index / 6) * 100 + 12 * cosf((float)(now - start) * .004f);
    coop_told t = {.id = nx_net_self(g->net), .load = (unsigned)g->load, .flags = g->seen ? PRESENT | ALIVE : AWAY,
                   .hp = 200, .gun = 4, .yaw = g->origin.yaw};
    float s = sinf(t.yaw), c = cosf(t.yaw);
    t.pos[0] = g->origin.pos[0] - ahead * s + side * c;
    t.pos[1] = g->origin.pos[1];
    t.pos[2] = g->origin.pos[2] - ahead * c - side * s;
    size_t used = 3 + coop_tell_person(data + 3, &t);
    data[used++] = 0;
    if (g->seen && g->ready && now >= g->fire_at) {
        coop_fired f = {.id = t.id, .kind = NX_SHOT_SHELL, .n = 1, .seq = ++g->shots & 255, .speed = 300};
        memcpy(f.pos, t.pos, sizeof f.pos);
        f.pos[1] += 13;
        f.way[0][0] = t.yaw + 3.14159265f;
        data[used - 1] = 1;
        used += coop_tell_fired(data + used, &f);
        g->fire_at = now + 166;
    }
    if (!send_blob(g, PEOPLE, data, used))
        ++g->failed;
    if (g->pending && send_blob(g, IMPACT, g->page, sizeof g->page))
        g->pending = 0;
    if (g->dirty) {
        nx_net_value ack[4] = {{.num = (uint32_t)(g->heard >> 1)}, {.num = g->load}, {.num = g->last}, {.num = g->round}};
        if (nx_net_send(g->net, slot, NX_NET_HOST_ID, HEARD, ack, 4))
            g->dirty = 0;
    }
    if (roll >= 0 && g->ready && !g->called) {
        nx_net_value value = {.num = t.id};
        g->called = nx_net_send(g->net, roll, NX_NET_HOST_ID, 0, &value, 1);
    }
    if (g->ready && now >= g->chat_at) {
        char line[48];
        int n = snprintf(line, sizeof line, "Ready %02d, wave %u", g->seat, g->chats + 1);
        size_t len = coop_tell_chat(data, 0, line, (size_t)n);
        if (send_blob(g, CHAT, data, len))
            ++g->chats;
        g->chat_at = now + 12000;
    }
    g->move_at = now + 33;
}

static int enter(guest *g, uint64_t now)
{
    char name[25];
    snprintf(name, sizeof name, "Scout %02d", g->seat);
    g->next_join = 0;
    g->load = g->seen = g->ready = 0;
    g->called = g->reply = 0;
    g->variables = 0;
    g->chat_at = now + 1400 + (unsigned)g->seat * 275;
    return nx_net_join(g->net, 0x7f000001, 0x7f000001, (uint16_t)(port + g->seat), key, name, now);
}

static int horde_schema(nx_net *net)
{
    const nx_net_field side[] = {{"run", NX_NET_U32}, {"side", NX_NET_U8}, {"wave", NX_NET_U8}};
    const nx_net_field down[] = {{"at", NX_NET_VEC3}, {"run", NX_NET_U32}, {"seat", NX_NET_U32},
                                 {"serial", NX_NET_U16}, {"wave", NX_NET_U8}};
    const nx_net_field up[] = {{"run", NX_NET_U32}, {"serial", NX_NET_U16}, {"wave", NX_NET_U8}};
    const nx_net_field kill[] = {{"points", NX_NET_F32}, {"pos", NX_NET_VEC3}, {"run", NX_NET_U32}};
    const nx_net_field marker[] = {{"pos", NX_NET_VEC3}, {"slot", NX_NET_U8}};
    return nx_net_define(net, horde, "choose", side, 3, 1, 0) == 0 &&
           nx_net_define(net, horde, "down", down, 5, 1, 0) == 1 &&
           nx_net_define(net, horde, "up", up, 3, 1, 0) == 2 &&
           nx_net_define(net, horde, "gift", side, 3, 1, 0) == 3 &&
           nx_net_define(net, horde, "kill", kill, 3, 0, 0) == 4 &&
           nx_net_define(net, horde, "marker", marker, 2, 0, 0) == 5;
}

int main(int argc, char **argv)
{
    static guest guests[NX_NET_PEERS_MAX];
    static nx_mod_set set;
    nx_vfs_index *index = NULL;
    nx_net_config cfg = {.bans_path = ""};
    const char *ids[NX_NET_MODS_MAX];
    uint8_t net[NX_NET_MODS_MAX], order[NX_NET_MODS_MAX];
    uint32_t ip;
    char hash[65], ticket[66], digest[65];
    uint16_t rows;
    if (argc != 9 || scanf("%65s %hu %64s", ticket, &rows, digest) != 3 || !hex(layout + 2, digest) ||
        nx_net_join_code_parse(ticket, strlen(ticket), &ip, &port, key) || ip != 0x7f000001 || port != 38410 ||
        !hex(cfg.game_build, argv[1]) || nx_mod_discover(&set, argv[2], 0, NULL, NULL) ||
        nx_mod_build_index(&set, &index, NULL, NULL) || nx_mod_set_hash(&set, index, hash) || !hex(cfg.mod_set_hash, hash))
        return 64;
    memcpy(layout, &rows, 2);
    int first = atoi(argv[3]), total = atoi(argv[4]), seconds = atoi(argv[5]), gap = atoi(argv[6]), churn = atoi(argv[7]);
    follow = atoi(argv[8]);
    if (first < 1 || first >= total || total > NX_NET_PEERS_MAX || seconds < 1 || gap < 0)
        return 64;
    for (size_t i = 0; i < set.count; ++i) {
        const nx_mod_record *m = &set.mods[i];
        if (!m->enabled)
            continue;
        if (m->slot < 0 || m->slot >= NX_NET_MODS_MAX || slot >= NX_NET_MODS_MAX - 1)
            return 64;
        order[m->slot] = (uint8_t)slot;
        ids[slot] = m->folder;
        if (!strcmp(m->folder, "roll_call"))
            roll = slot;
        if (!strcmp(m->folder, "horde_coop"))
            horde = slot;
        net[slot++] = m->manifest.net == NX_MOD_NET_HOST_AUTHORITY;
    }
    ids[slot] = "_coop";
    net[slot] = NX_NET_WIDE;
    cfg.mod_ids = ids;
    cfg.mod_net = net;
    cfg.nmods = slot + 1;
    setvbuf(stdout, NULL, _IOLBF, 0);
    start = nx_net_now_ms();
    for (int i = first; i < total; ++i) {
        guest *g = &guests[i];
        g->seat = i;
        cfg.cb = (nx_net_callbacks){.user = g, .message = message, .map_allowed = allowed, .map_change = change,
                                     .session_end = ended, .var_changed = variable};
        g->net = nx_net_create(&cfg);
        if (!g->net || !nx_coop_messages(g->net, slot))
            return 1;
        if (horde >= 0 && !horde_schema(g->net))
            return 1;
        const nx_net_field count = {"number", NX_NET_U8};
        if (roll >= 0 && nx_net_define(g->net, roll, "count", &count, 1, 1, 0) != 0)
            return 1;
        const nx_net_field here[] = {{"at", NX_NET_U8}, {"by", NX_NET_U8}, {"open", NX_NET_BOOL},
                                     {"orange", NX_NET_U8}, {"presses", NX_NET_U8}, {"ready", NX_NET_BOOL}};
        for (int k = 0; k < slot; ++k)
            if (!strcmp(ids[k], "outposts") && nx_net_define(g->net, k, "here", here, NX_COUNT(here), 0, 0) != 0)
                return 1;
        nx_net_direct(g->net, 1);
        nx_net_order_set(g->net, order, slot, (const uint8_t[NX_NET_TAG_LEN]){0});
        g->next_join = start + (unsigned)(i - first) * (unsigned)gap;
    }
    int rc = 0, all = 0;
    for (;;) {
        uint64_t now = nx_net_now_ms();
        if (now - start >= 1000u * (unsigned)seconds)
            break;
        int ready = 0;
        for (int i = first; i < total; ++i) {
            guest *g = &guests[i];
            if (g->next_join && now >= g->next_join && enter(g, now))
                return 1;
            if (g->next_join)
                continue;
            nx_net_poll(g->net, now);
            if (nx_net_state_get(g->net) != NX_NET_JOINED)
                continue;
            if (!g->joined) {
                printf("%llu seat %d joined id %d\n", (unsigned long long)(now - start), i, nx_net_self(g->net));
                g->joined = 1;
            }
            ready += g->ready;
            if (now >= g->move_at)
                move(g, now);
            nx_net_flush(g->net);
            if (i == total - 1 && churn > 0 && !g->left && now - start >= (unsigned)churn * 1000u) {
                g->left = 1;
                g->next_join = now + 3500;
                nx_net_leave(g->net);
            }
        }
        if (!all && ready == total - first) {
            printf("%llu all %d ready\n", (unsigned long long)(now - start), ready);
            all = 1;
        }
        nanosleep(&(struct timespec){0, 2000000}, NULL);
    }
    unsigned required = 0;
    for (int i = first; i < total; ++i) {
        int id = nx_net_self(guests[i].net);
        if (id > 1 && id <= NX_NET_PEERS_MAX)
            required |= 1u << id;
    }
    for (int i = first; i < total; ++i) {
        guest *g = &guests[i];
        printf("seat %d ready %d shots %u chats %u lines %u beasts %u doors %u exits %u vars %x reply %d peers %x errors %d\n",
               i, g->ready, g->shots, g->chats, g->lines, g->monsters, g->doors, g->ends, g->variables, g->reply, g->peers, g->failed);
        rc |= roll >= 0 && (g->reply != 1 || (g->variables & required) != required);
        if (horde >= 0) {
            printf("horde %d rows %x wave updates %u\n", i, g->rows, g->waves);
            rc |= g->rows != (2u << total) - 2 || !g->waves;
        }
        rc |= !g->ready || g->failed || !g->shots || !g->chats || !g->lines;
        nx_net_leave(g->net);
        nx_net_destroy(g->net);
    }
    nx_vfs_index_free(index);
    nx_mod_set_free(&set);
    return rc || !all;
}
