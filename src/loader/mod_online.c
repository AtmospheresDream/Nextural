#define NX_LUAU_NET_NAMESPACED
#include "nx_engine.h"
#include "nx_state.h"
#include "mod_online.h"
#include "mod_coop_name.h"
#include <stdlib.h>
#include <string.h>
#include <time.h>

enum { EVERY = 1000, STAYED = 3, TOGETHER = 300, LINE = 96 };

static const char TOKEN[] = "online/token", PLAYERS[] = "online/players.txt";

static nx_met met[NX_MET_MAX];
static size_t met_count;
static int met_read, was_over;
static unsigned level, together;
static uint64_t looked;
static unsigned seconds[NX_NET_PEERS_MAX + 1];

int nx_link_load(uint8_t file[NX_LINK_FILE])
{
    unsigned char *data;
    size_t len;
    int ok = nx_file_read(TOKEN, NX_LINK_FILE, &data, &len) && len == NX_LINK_FILE;
    if (ok)
        memcpy(file, data, len);
    free(data);
    return ok;
}

int nx_link_save(const uint8_t *file)
{
    int ok = file ? nx_file_private(TOKEN, file, NX_LINK_FILE)
                  : nx_file_missing(TOKEN) || nx_file_io.remove_file(NULL, TOKEN);
    if (!ok)
        nx_log("online/token: could not %s", file ? "write" : "delete");
    return ok;
}

static int number(const char *hex, uint8_t out[NX_PLAYER_LEN])
{
    static const char digits[] = "0123456789abcdef";
    for (int i = 0; i < 2 * NX_PLAYER_LEN; ++i) {
        const char *d = hex[i] ? strchr(digits, hex[i]) : NULL;
        if (!d)
            return 0;
        out[i / 2] = (uint8_t)(out[i / 2] << 4 | (d - digits));
    }
    return hex[2 * NX_PLAYER_LEN] == ' ';
}

static int entry(char *line, nx_met *m)
{
    char *at;
    size_t n;
    memset(m, 0, sizeof *m);
    m->when = strtoul(line, &at, 10);
    if (*line == '-' || m->when <= 0 || *at++ != ' ')
        return 0;
    if (number(at, m->who.id)) {
        m->known = 1;
        at += 2 * NX_PLAYER_LEN + 1;
    } else {
        memset(m->who.id, 0, sizeof m->who.id);
        if (*at == '-')
            ++at;
        else if (*at < '1' || *at > '9' || (m->person = strtoull(at, &at, 10)) >> 32 != 0x01100001)
            return 0;
        if (*at++ != ' ')
            return 0;
    }
    n = strlen(at);
    if (!n || n >= sizeof m->who.name)
        return 0;
    for (size_t i = 0; i < n; ++i)
        if (at[i] < 32 || at[i] > 126)
            return 0;
    memcpy(m->who.name, at, n);
    return 1;
}

static void read_players(void)
{
    unsigned char *data;
    size_t len;
    if (met_read)
        return;
    met_read = 1;
    if (!nx_file_read(PLAYERS, NX_MET_MAX * LINE, &data, &len))
        return;
    for (size_t at = 0, end; at < len && met_count < NX_MET_MAX; at = end + 1) {
        char line[LINE] = "";
        for (end = at; end < len && data[end] != '\n'; ++end)
            if (end - at + 1 < sizeof line)
                line[end - at] = (char)data[end];
        met_count += (size_t)entry(line, &met[met_count]);
    }
    free(data);
}

static void write_players(void)
{
    char text[NX_MET_MAX * LINE];
    int n = 0;
    for (size_t i = 0; i < met_count; ++i) {
        n += snprintf(text + n, sizeof text - (size_t)n, "%lld ", (long long)met[i].when);
        for (int j = 0; met[i].known && j < NX_PLAYER_LEN; ++j)
            n += snprintf(text + n, sizeof text - (size_t)n, "%02x", met[i].who.id[j]);
        if (!met[i].known && met[i].person)
            n += snprintf(text + n, sizeof text - (size_t)n, "%llu", (unsigned long long)met[i].person);
        n += snprintf(text + n, sizeof text - (size_t)n, "%s %s\n", met[i].known || met[i].person ? "" : "-", met[i].who.name);
    }
    if (!nx_file_private(PLAYERS, text, (size_t)n))
        nx_log("online/players.txt: could not write");
}

const nx_met *nx_players_met(size_t *count)
{
    read_players();
    *count = met_count;
    return met;
}

void nx_players_forget(void)
{
    met_read = 1;
    met_count = 0;
    nx_file_io.remove_file(NULL, PLAYERS);
}

static int another(const nx_met *now)
{
    int other = 0;
    for (size_t i = 0; now->known && i < met_count; ++i)
        if (met[i].known && nx_net_alike(met[i].who.name, now->who.name)) {
            if (!memcmp(met[i].who.id, now->who.id, sizeof now->who.id))
                return 0;
            other = 1;
        }
    return other;
}

static int same_player(const nx_met *a, const nx_met *b)
{
    if (a->known != b->known || (!a->known && !a->person != !b->person))
        return 0;
    return a->known    ? !memcmp(a->who.id, b->who.id, sizeof a->who.id)
           : a->person ? a->person == b->person
                       : !strcmp(a->who.name, b->who.name);
}

static nx_met player(const nx_net_peer *p)
{
    nx_met now = {.person = p->known ? 0 : p->person, .known = p->known};
    if (p->known)
        memcpy(now.who.id, p->account, sizeof now.who.id);
    snprintf(now.who.name, sizeof now.who.name, "%s", p->original);
    return now;
}

static void meet(const nx_net_peer *p, nx_met now)
{
    char line[2 * NX_NET_PEER_NAME_MAX + 48];
    size_t kept = 0;
    now.when = (int64_t)time(NULL);
    read_players();
    if (another(&now)) {
        coop_line_name shown, original;
        snprintf(line, sizeof line, "%s is not the %s you met before.",
                 p->numbered ? coop_sentence_name(shown, p->name, 0) : "This",
                 coop_sentence_name(original, now.who.name, 0));
        nx_session_say(line);
    }
    for (size_t i = 0; i < met_count; ++i)
        if (!same_player(&met[i], &now))
            met[kept++] = met[i];
    if (kept == NX_MET_MAX) {
        size_t out = 0;
        while (out < kept && (met[out].known || met[out].person))
            ++out;
        out %= kept;
        --kept;
        memmove(met + out, met + out + 1, (kept - out) * sizeof *met);
    }
    met[kept] = now;
    met_count = kept + 1;
    write_players();
}

static void look_around(void)
{
    static nx_met previous[NX_NET_PEERS_MAX + 1];
    nx_net_peer peers[NX_NET_PEERS_MAX];
    size_t n = nx_session_people(peers, NX_COUNT(peers));
    unsigned here[NX_NET_PEERS_MAX + 1] = {0};
    for (size_t i = 0; i < n; ++i) {
        int id = peers[i].id;
        nx_met now = player(&peers[i]);
        here[id] = same_player(&previous[id], &now) ? seconds[id] + 1 : 1;
        previous[id] = now;
        if (here[id] == STAYED)
            meet(&peers[i], now);
    }
    memcpy(seconds, here, sizeof seconds);
    if (!nx_session_state())
        together = 0;
    else if (n && nx.ctx->in_level && ++together == TOGETHER)
        nx_record_together();
}

static void frame(nx_ctx *ctx, int in_map)
{
    const int *state = (const int *)(uintptr_t)nx_addr_of("game.state");
    int over = state && (*state == -25 || *state == -50);
    const char *mod;
    uint64_t now = nx_net_now_ms();
    uint32_t seed, floor;
    (void)ctx;
    (void)in_map;
    nx_link_poll();
    if (nx_author())
        return;
    if (level != nx.map_generation) {
        level = nx.map_generation;
        mod = nx_registry_floor(nx.registry, nx.map, &seed, &floor);
        if (!nx.practice && mod && !strcmp(mod, "bottomless"))
            nx_record_floor(floor);
    }
    if (!nx.practice && over && !was_over && (mod = nx_registry_active_mod(nx.registry)))
        nx_record_campaign(mod);
    was_over = over;
    if (now - looked >= EVERY) {
        looked = now;
        look_around();
    }
}

const nx_module nx_mod_online = {"online", NULL, 0, NULL, frame, NULL};
