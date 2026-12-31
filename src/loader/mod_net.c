#define NX_LUAU_NET_NAMESPACED
#include "nx_state.h"
#include "engine_gamedata.h"
#include "mod_coop.h"
#include "mod_coop_name.h"
#include "mod_coop_breakables.h"
#include "mod_match.h"
#include "mod_visit.h"
#include "mod_online.h"
#include "mod_replica.h"
#include "nx_menu.h"
#include "../get/nx_job.h"
#include "../net/nx_steam.h"
#include "../online/nx_online.h"
#include <stdlib.h>
#include <string.h>
#include <time.h>

static nx_net *session;
static int to_wire[NX_MODS_DISCOVERY_MAX], from_wire[NX_MODS_DISCOVERY_MAX];
typedef struct {
    char name[NX_NET_NAME_MAX + 1];
    int pending;
} watched_var;
static watched_var local_vars[NX_MODS_DISCOVERY_MAX][NX_NET_VARS_PER_MOD];
static int vars_pending;
static uint32_t advertised;
static char pending_map[NX_NET_MAP_MAX + 1], next_map[NX_NET_MAP_MAX + 1];
static int followed;
static uint64_t pending_seed, next_seed;

enum { SKILL_BITS = 7, NO_SKILL = 6, NEW_GAME = 8, PROOF_MS = 1000, REFUSALS = 50, SAY_AGAIN_MS = 10000 };

static int skill_now(void)
{
    const int *skill = nx_engine_gd_global(nx_addr_of("game.skill"), sizeof *skill, 0);
    return skill && *skill >= 0 && *skill <= SKILL_BITS ? *skill : NO_SKILL;
}

static uint64_t with_skill(uint64_t seed, int fresh)
{
    return (seed & ~(uint64_t)(SKILL_BITS | NEW_GAME)) | (unsigned)skill_now() | (fresh ? NEW_GAME : 0);
}
static int waiting_for_map, seen_menu_tick, coop_wire = -1;
static uint64_t framed_at, idled_at;
static unsigned kicks, refusals[2];
static uint16_t joining_port;
static char remote_map[NX_NET_MAP_MAX + 1];
static const char FLOOR_MARK[] = "." NX_VERSION;
static int other_floors;
static nx_net_var var_result;
static struct {
    nx_game_ent ent;
    unsigned fields;
    int mod;
} tracked[NX_NET_ENTITIES_MAX + 1];

int nx_session_state(void) { return nx_net_state_get(session); }
static int state(void *ctx)
{
    (void)ctx;
    return nx_session_state();
}
static int is_host(void *ctx)
{
    (void)ctx;
    return nx_net_is_host(session);
}
static int self(void *ctx, uint32_t *id)
{
    int n = nx_net_self(session);
    (void)ctx;
    if (n <= 0)
        return 0;
    *id = (uint32_t)n;
    return 1;
}

static size_t peers(void *ctx, nx_luau_net_peer *out, size_t cap)
{
    nx_net_peer p[NX_NET_PEERS_MAX];
    int n = nx_net_peers(session, p, (int)(cap < NX_COUNT(p) ? cap : NX_COUNT(p)));
    (void)ctx;
    for (int i = 0; i < n; ++i) {
        out[i].id = (uint32_t)p[i].id;
        strcpy(out[i].name, p[i].name);
        out[i].ping = p[i].ping;
    }
    return (size_t)n;
}

static void request(void *ctx, int mod)
{
    (void)ctx;
    if (nx_slot(mod) && nx_slot(mod)->enabled)
        nx.host_prompt = mod + 1;
}

static int define(void *ctx, int mod, int slot, const nx_luau_message_schema *s)
{
    nx_net_field fields[NX_NET_FIELDS_MAX];
    (void)ctx;
    if (!session)
        return 1;
    for (size_t i = 0; i < s->nfields; ++i) {
        fields[i].name = s->fields[i].name;
        fields[i].type = (nx_net_type)(s->fields[i].type - 1);
    }
    return nx_net_define(session, to_wire[mod], s->name, fields, (int)s->nfields, s->reliable,
                         s->rpc) == slot;
}

static int send_msg(void *ctx, int mod, int slot, int to, uint32_t peer, const nx_luau_net_value *v,
                    size_t n)
{
    nx_net_value values[NX_NET_FIELDS_MAX] = {{0}};
    int dest = to == NX_LNET_TO_ALL    ? NX_NET_TO_ALL
               : to == NX_LNET_TO_HOST ? NX_NET_HOST_ID
                                       : (int)peer;
    (void)ctx;
    if (n > NX_COUNT(values) || (!is_host(NULL) && to != NX_LNET_TO_HOST))
        return 0;
    for (size_t i = 0; i < n; ++i) {
        switch (v[i].type) {
        case NX_LNET_STR:
            values[i].str = v[i].as.s.p;
            values[i].len = v[i].as.s.len;
            break;
        case NX_LNET_VEC3:
            for (int j = 0; j < 3; ++j)
                values[i].vec[j] = v[i].as.v[j];
            break;
        case NX_LNET_F32:
            values[i].num = v[i].as.f;
            break;
        case NX_LNET_I32:
            values[i].num = v[i].as.i;
            break;
        default:
            values[i].num = v[i].as.u;
        }
    }
    return nx_net_send(session, to_wire[mod], dest, slot, values, (int)n);
}

static void message(void *ctx, int mod, int slot, int from, const nx_net_value *v, int n)
{
    if (mod == coop_wire) {
        nx_luau_net_remote(nx.host, 1);
        nx_coop_message(from, slot, v, n);
        nx_luau_net_remote(nx.host, 0);
        return;
    }
    mod = from_wire[mod];
    const nx_luau_message_schema *s = nx_luau_net_schema(nx.host, mod, slot);
    nx_luau_net_value values[NX_NET_FIELDS_MAX];
    (void)ctx;
    if (!s || !nx_slot(mod)->enabled || n != (int)s->nfields)
        return;
    for (int i = 0; i < n; ++i) {
        values[i].type = s->fields[i].type;
        switch (values[i].type) {
        case NX_LNET_STR:
            values[i].as.s.p = v[i].str;
            values[i].as.s.len = v[i].len;
            break;
        case NX_LNET_VEC3:
            for (int j = 0; j < 3; ++j)
                values[i].as.v[j] = (float)v[i].vec[j];
            break;
        case NX_LNET_F32:
            values[i].as.f = (float)v[i].num;
            break;
        case NX_LNET_I32:
            values[i].as.i = (int32_t)v[i].num;
            break;
        default:
            values[i].as.u = (uint32_t)v[i].num;
        }
    }
    nx_luau_net_deliver(nx.host, mod, slot, (uint32_t)from, values, (size_t)n);
}

static int ready(void *ctx, int mod)
{
    (void)ctx;
    return mod == coop_wire || nx_luau_net_ready(nx.host, from_wire[mod]);
}

static nx_net_about about(int slot)
{
    const nx_mod_record *m = nx_slot(slot);
    nx_mod_version v = m->manifest.version;
    nx_net_about a = {.version = {v.major, v.minor, v.patch}, .stopped = (uint8_t)nx_script_stopped(slot)};
    char title[NX_MODS_TEXT_MAX + 1];
    nx_mod_text_ascii(title, m->manifest.title);
    snprintf(a.id, sizeof a.id, "%s", m->folder);
    snprintf(a.title, sizeof a.title, "%.*s", NX_NET_TITLE_MAX, title);
    memcpy(a.mark, m->mark, sizeof a.mark);
    return a;
}

static void set_order(void)
{
    uint8_t order[NX_MODS_DISCOVERY_MAX], clash[NX_NET_TAG_LEN];
    int slots[NX_MODS_DISCOVERY_MAX], n = 0;
    for (size_t i = 0; i < nx.set.enabled_count; ++i)
        if (to_wire[i] >= 0) {
            slots[n] = (int)i;
            order[n++] = (uint8_t)to_wire[i];
        }
    nx_match_clear();
    nx_match_tag(slots, n, clash);
    nx_net_order_set(session, order, n, clash);
}

static int kick(void *ctx, uint32_t peer)
{
    nx_net_peer p[NX_NET_PEERS_MAX];
    int n = is_host(ctx) ? nx_net_peers(session, p, NX_NET_PEERS_MAX) : 0;
    for (int i = 0; i < n; ++i)
        if (peer != NX_NET_HOST_ID && (uint32_t)p[i].id == peer && !(kicks >> peer & 1)) {
            kicks |= 1u << peer;
            return 1;
        }
    return 0;
}

static const char COMES_BACK[] = "Connection lost. Reconnecting automatically...";
static uint64_t comes_at;
static char note[320], my_name[NX_NET_PEER_NAME_MAX + 1];
static char known[NX_NET_PEERS_MAX + 1][NX_NET_PEER_NAME_MAX + 1];
static int was_joined, name_read, first_list;
static uint64_t greet_by[NX_NET_PEERS_MAX + 1];

static int behind;
const char *nx_session_note(void) { return note; }
int nx_session_behind(void) { return note[0] ? behind : 0; }

char *nx_session_name(void)
{
    unsigned char *data;
    size_t len;
    if (!name_read && nx_file_read("mods/player.txt", 64, &data, &len)) {
        size_t n = 0;
        while (n < len && n < NX_NET_PEER_NAME_MAX && data[n] >= 32 && data[n] < 127) {
            my_name[n] = (char)data[n];
            ++n;
        }
        free(data);
    }
    name_read = 1;
    return my_name;
}

static const char *own_name(const char *otherwise)
{
    const char *name = nx_session_name();
    const nx_player *me = nx_link_player();
    if (nx_file_io.remove_file(NULL, "mods/player.txt") && *name)
        nx_file_write("mods/player.txt", name, strlen(name), 0);
    return me ? me->name : *name ? name : otherwise;
}

static void show(const char *s)
{
    behind = 0;
    snprintf(note, sizeof note, "%s", s);
    nx_coop_say(s);
}

void nx_session_say(const char *text) { show(text); }

static void tell(const char *s)
{
    nx_log("%s", s);
    show(s);
}

static void their_mods(void)
{
    static nx_net_about host[NX_NET_MODS_MAX];
    int total, listed = nx_net_host_mods(session, host, NX_NET_MODS_MAX, &total);
    uint8_t order[NX_NET_MODS_MAX];
    nx_match_mods(host, listed, total);
    nx_match_sequence(order, nx_net_host_order(session, order));
}

static void their_order(void)
{
    uint8_t wires[NX_NET_MODS_MAX];
    int slots[NX_NET_MODS_MAX], n = nx_net_host_order(session, wires);
    for (int i = 0; i < n; ++i)
        slots[i] = from_wire[wires[i]];
    nx_match_order(slots, n);
}

static nx_get_build build_of(const uint16_t v[4]) { return (nx_get_build){{v[0], v[1], v[2]}, v[3]}; }

static int newer_than_mine(nx_get_build v) { return nx_job_any(v) && nx_job_rank(v, nx_job_base(NX_VERSION)) > 0; }

static void explain(const char *reason)
{
    static const char *const text[][2] = {
        {"visit", "Checking the host's mods."},
        {"full", "The session is full. Try again when somebody has left."},
        {"build", "Refused: you and the host have different versions of Zortch itself. Let Steam update the game on both "
                  "computers, then try again."},
        {"mods", "Refused: you and the host do not have the same mods. MODS, Multiplayer shows what is different."},
        {"order", "Refused: the host has the same mods in another order, and with these mods that makes a difference. "
                  "MODS, Multiplayer has a button for it."},
        {"schema", "Refused: one of the mods started differently at the host. Both of you start the game again, then try "
                   "once more."},
        {"version", "Refused: the host has an older Nextural and has to update. You both need the same version. Yours is " NX_VERSION "."},
        {"banned", "Refused: the host has banned you. To let you in again, the host opens Banned players on the "
                   "Multiplayer page."},
        {"busy", "The host is busy. Try again in a moment."},
        {"timeout", "Connection lost: the host does not answer any more."},
        {"kicked", "The host kicked you."},
        {"flood", "You were kicked for sending too much data."},
        {"bad_packets", "You were kicked for sending invalid data."},
        {"host_flood", "Session ended: the host's game sent far too much data, so yours hung up."},
        {"host_bad_packets", "Session ended: the host's game sent invalid data, so yours hung up."},
        {"elsewhere", "Your account joined this game from another computer."},
        {"host_left", "The host ended the session. The next one has a new code."},
        {"signed", "The host lets in signed-in players only. Open Account on the Multiplayer page to sign in."},
        {"map", "Session ended: you do not have the host's map."}};
    char line[sizeof note] = "", name[NX_UPDATE_NAME_MAX + 1];
    uint16_t theirs[4] = {0};
    int floors = !strcmp(reason, "map") && other_floors;
    for (size_t i = 0; i < NX_COUNT(text); ++i)
        if (!strcmp(reason, text[i][0]))
            snprintf(line, sizeof line, "%s", text[i][1]);
    if (!strcmp(reason, "full") && nx_net_limit(session)) {
        int limit = nx_net_limit(session);
        snprintf(line, sizeof line, "This game is full (%d of %d).", limit, limit);
    }
    if (!was_joined && !strcmp(reason, "timeout"))
        snprintf(line, sizeof line,
                 "No answer. Is the host still playing? Each new session has a new join code, so ask for the "
                 "latest. If that is the one you used, the host has to bring the game's window to the front, or "
                 "UDP port %u is blocked at the host.",
                 (unsigned)joining_port);
    if (!strcmp(reason, "version") && nx_net_host_version(session, theirs)) {
        if (!nx_job_rank(build_of(theirs), nx_job_base(NX_VERSION)))
            snprintf(line, sizeof line, "Refused: your copies of Nextural " NX_VERSION " use different network versions. Install the same build on both computers.");
        else
            snprintf(line, sizeof line, "Refused: the host has Nextural %s and you have " NX_VERSION ". You both need the same version. %s",
                     nx_job_name(name, build_of(theirs)), newer_than_mine(build_of(theirs)) ? "Update yours." : "The host has to update.");
    }
    if (!strcmp(reason, "banned") && nx_net_unproven(session))
        snprintf(line, sizeof line, "Refused: the host has banned you or somebody else in your home. The host can let you in. "
                                    "If it was not you, start Steam and then the game again, or sign in under Account.");
    if (!strcmp(reason, "visit")) {
        nx_visit visit;
        if (nx_net_visit(session, &visit))
            nx_visit_hold(visit.place);
        nx_menu_offer();
    }
    if (nx.ctx->visiting && (!strcmp(reason, "mods") || !strcmp(reason, "order")))
        snprintf(line, sizeof line, "The mods still differ. Check with the host before you try again.");
    else if (!strcmp(reason, "mods"))
        their_mods();
    else if (!strcmp(reason, "order"))
        their_order();
    if (floors)
        snprintf(line, sizeof line,
                 "Session ended: you and the host have different versions of Nextural, and each builds its own "
                 "floors here. You both need the same version. Yours is " NX_VERSION ".");
    if (strcmp(reason, "kicked") && strstr(line, "kicked"))
        snprintf(line + strlen(line), sizeof line - strlen(line),
                 " To let you in again, the host opens Banned players on the Multiplayer page.%s",
                 nx.ctx->in_level ? " You play alone now." : "");
    else if (was_joined && *line && nx.ctx->in_level && !nx.ctx->visiting)
        snprintf(line + strlen(line), sizeof line - strlen(line),
                 " You play alone now. To join again, open MODS, Multiplayer.");
    if (was_joined && nx.ctx->visiting && nx.ctx->in_level)
        snprintf(line + strlen(line), sizeof line - strlen(line), " Open MODS to go back to your own mods.");
    other_floors = 0;
    note[0] = 0;
    if (*line)
        tell(line);
    behind = floors || newer_than_mine(build_of(theirs)) ? 1 : nx_match_todo() & NX_MATCH_UPDATE ? 2 : 0;
}

static void started(void *ctx, int host)
{
    (void)ctx;
    was_joined = first_list = !host;
    if (!host) {
        nx_visit_hold(0);
        nx_menu_joined();
    }
    nx_event(NX_EV_NET_SESSION_START, NULL, 0, host);
}
static int host_ended;
int nx_session_over(void) { return host_ended; }

static void ended(void *ctx, const char *reason)
{
    (void)ctx;
    nx_chat_reset();
    memset(local_vars, 0, sizeof local_vars);
    vars_pending = 0;
    pending_map[0] = remote_map[0] = 0;
    waiting_for_map = 0;
    kicks = 0;
    first_list = 0;
    host_ended = !strcmp(reason, "host_left");
    memset(greet_by, 0, sizeof greet_by);
    nx_replica_reset();
    memset(tracked, 0, sizeof tracked);
    if (!nx_online_ended(reason))
        explain(reason);
    else if (was_joined) {
        tell(COMES_BACK);
        comes_at = nx_net_now_ms();
    }
    was_joined = 0;
    nx_event(NX_EV_NET_SESSION_END, reason, 0, 0);
}
static const char NO_LINK[] = " The site has unlinked this game. You're now playing without an account.";

static const char *const ways[] = {"", " directly", " through Steam", " through the relay"};

static void greet(int id)
{
    char line[NX_NET_PEER_NAME_MAX + 48 + sizeof NO_LINK];
    nx_online_view v;
    int signed_in;
    const char *name = nx_name_of(id, &signed_in), *mark;
    if (signed_in)
        snprintf(known[id], sizeof known[0], "%s", name);
    if (!greet_by[id] || (!signed_in && nx_net_now_ms() < greet_by[id]))
        return;
    greet_by[id] = 0;
    snprintf(known[id], sizeof known[0], "%s", name);
    coop_line_name shown;
    coop_sentence_name(shown, known[id], 0);
    mark = signed_in || !nx_online_there() ? "" : " (not signed in)";
    if (id == NX_NET_HOST_ID) {
        nx_online_look(&v);
        snprintf(line, sizeof line, "You joined the game of %s%s.%s", shown, mark, v.unlinked ? NO_LINK : "");
    } else {
        snprintf(line, sizeof line, "%s%s joined.", shown, mark);
        nx_log("Player %d joined%s%s.", id, is_host(NULL) ? ways[nx_net_way(session, id) + 1] : "", *mark ? ", not signed in" : "");
    }
    show(line);
}
static uint32_t generation[NX_NET_PEERS_MAX + 1];

uint32_t nx_session_generation(int id) { return generation[id]; }

static void joined(void *ctx, int id, const char *name)
{
    ++generation[id];
    int signed_in;
    (void)ctx;
    snprintf(known[id], sizeof known[0], "%s", nx_name_of(id, &signed_in));
    if (id == NX_NET_HOST_ID)
        nx_log("Joined a game%s.", ways[nx_net_way(session, id) + 1]);
    if (id == NX_NET_HOST_ID || !first_list) {
        greet_by[id] = nx_net_now_ms() + (is_host(NULL) || !nx_online_there() ? 0 : PROOF_MS);
        greet(id);
    }
    nx_event(NX_EV_NET_JOIN, name, id, 0);
}
static void left(void *ctx, int id, const char *why)
{
    (void)ctx;
    char line[NX_NET_PEER_NAME_MAX + 192];
    uint32_t seed, number;
    int on_floor = nx_registry_floor(nx.registry, nx.map, &seed, &number) != NULL;
    nx_coop_left(id);
    kicks &= ~(1u << id);
    greet_by[id] = 0;
    coop_line_name shown;
    snprintf(line, sizeof line, "%s %s", coop_sentence_name(shown, known[id], 0),
             !strcmp(why, "timeout") ? "lost the connection."
             : !strcmp(why, "left")  ? "left."
             : !strcmp(why, "map")   ? on_floor ? "cannot follow you: you have different versions of Nextural, and each "
                                                  "builds its own floors here. You both need the same version. Yours is "
                                                  NX_VERSION "."
                                                : "does not have your map."
                                     : "was kicked.");
    nx_log("Player %d%s", id, line + strlen(shown));
    show(line);
    behind = on_floor && !strcmp(why, "map");
    nx_event(NX_EV_NET_LEAVE, why, id, 0);
}

static void refused(void *ctx, const char *name, const char *why, const uint16_t version[4])
{
    static const char LAST[] = "More players could not join. This session writes no more of them down.";
    static const char *const text[][2] = {
        {"full", "the session is full"},
        {"build", "you have different versions of Zortch itself. Let Steam update the game on both computers"},
        {"mods", "you do not both have the same mods. The other game says who has to change what"},
        {"order", "you have the same mods in another order. The other game has a button for it"},
        {"schema", "one of the mods started differently there. Both of you start the game again"},
        {"banned", "you banned this player or somebody in that home. Look under Banned players"},
        {"busy", "too many players asked at the same moment"},
        {"signed", "only signed-in players may join"}};
    char line[sizeof note], who[NX_NET_PEER_NAME_MAX + 3] = "Somebody", theirs[NX_UPDATE_NAME_MAX + 1];
    nx_get_build v = build_of(version);
    (void)ctx;
    if (*name)
        snprintf(who, sizeof who, "\"%s\"", name);
    for (char *c = who + 1; *name && c[1]; ++c)
        *c = *c == '"' ? '\'' : *c;
    snprintf(line, sizeof line, "%s could not join: you have Nextural " NX_VERSION ", the other one has %s.",
             who, nx_job_any(v) ? nx_job_name(theirs, v) : "an older one");
    if (!strcmp(why, "version") && nx_job_any(v))
        snprintf(line + strlen(line), sizeof line - strlen(line), " %s",
                 !nx_job_rank(v, nx_job_base(NX_VERSION)) ? "Different network versions. Install the same build on both computers." :
                 newer_than_mine(v) ? "Update yours." : "Ask them to update.");
    for (size_t i = 0; i < NX_COUNT(text); ++i)
        if (!strcmp(why, text[i][0]))
            snprintf(line, sizeof line, "%s could not join: %s.", who, text[i][1]);
    unsigned *written = &refusals[!strcmp(why, "version") || !strcmp(why, "banned")];
    if (*written <= REFUSALS)
        nx_log("%s", *written < REFUSALS ? line : LAST);
    *written += *written <= REFUSALS;
    show(line);
    behind = !strcmp(why, "version") && newer_than_mine(v);
}

static int proven(void *ctx, const uint8_t secret[NX_NET_KEY_LEN], int role, const uint8_t nonce[16],
                  const uint8_t pub[NX_NET_PUBLIC_LEN], const uint8_t proof[NX_NET_PROOF_LEN],
                  uint8_t player[NX_NET_ACCOUNT_LEN], char name[NX_NET_PEER_NAME_MAX + 1])
{
    uint8_t bind[NX_BIND_LEN];
    nx_player who;
    (void)ctx;
    nx_proof_bind(secret, role, nonce, pub, bind);
    if (!nx_proof_check(proof, bind, (uint64_t)time(NULL), &who))
        return 0;
    memcpy(player, who.id, NX_NET_ACCOUNT_LEN);
    memcpy(name, who.name, sizeof who.name);
    return 1;
}

void nx_session_kick(uint32_t id) { kick(NULL, id); }

size_t nx_session_players(nx_luau_net_peer *out, size_t cap)
{
    size_t n = peers(NULL, out, cap), kept = 0;
    for (size_t i = 0; i < n; ++i)
        if (out[i].id != (uint32_t)nx_net_self(session))
            out[kept++] = out[i];
    return kept;
}

size_t nx_session_people(nx_net_peer *out, size_t cap)
{
    int n = nx_net_peers(session, out, (int)cap), kept = 0;
    for (int i = 0; i < n; ++i)
        if (out[i].id != nx_net_self(session))
            out[kept++] = out[i];
    return (size_t)kept;
}

const char *nx_name_of(int id, int *signed_in)
{
    static nx_net_peer list[NX_NET_PEERS_MAX];
    int n = nx_net_peers(session, list, NX_NET_PEERS_MAX);
    for (int i = 0; i < n; ++i)
        if (list[i].id == id) {
            *signed_in = list[i].known;
            return list[i].name;
        }
    *signed_in = 0;
    return "Player";
}

int nx_map_allowed(const char *name)
{
    const char *split = strstr(name = nx_registry_listed(nx.registry, name), "__");
    uint32_t s[7];
    uint64_t ret = 0;
    if (!strcmp(name, "_lobby"))
        return 1;
    if (split) {
        for (size_t i = 0; i < nx.set.enabled_count; ++i) {
            nx_mod_record *m = nx_slot((int)i);
            if (!m->enabled || strlen(m->folder) != (size_t)(split - name) ||
                strncmp(m->folder, name, (size_t)(split - name)))
                continue;
            for (size_t j = 0; j < m->manifest.map_count; ++j)
                if (!strcmp(m->manifest.maps[j].id, split + 2))
                    return 1;
        }
        return 0;
    }
    if (strchr(name, '/') || strchr(name, '.') || !strcmp(name, "ending") ||
        !strcmp(name, "skiprow") || !nx_hook_ok("episode.find_level") ||
        nx_gstr_make(s, name, (uint32_t)strlen(name)))
        return 0;
    if (nx_game_call("episode.find_level", s, 7, &ret)) {
        nx_gstr_free(s);
        return 0;
    }
    return (int32_t)ret > 0 || !strcmp(name, NX_FIRST_MAP);
}

static const char *on_wire(const char *map)
{
    static char name[sizeof nx.map + sizeof FLOOR_MARK];
    uint32_t seed, number;
    snprintf(name, sizeof name, "%s%s", map, nx_registry_floor(nx.registry, map, &seed, &number) ? FLOOR_MARK : "");
    return name;
}

static void off_wire(const char *name, char out[NX_NET_MAP_MAX + 1])
{
    snprintf(out, NX_NET_MAP_MAX + 1, "%.*s", (int)strcspn(name, "."), name);
}

static int allowed(void *ctx, const char *name)
{
    char map[NX_NET_MAP_MAX + 1];
    uint32_t seed, number;
    (void)ctx;
    off_wire(name, map);
    if (!nx_registry_floor(nx.registry, map, &seed, &number))
        return nx_map_allowed(name) || !strcmp(name, "ending");
    other_floors = strcmp(name + strlen(map), FLOOR_MARK) != 0;
    return number && !other_floors;
}

static int no_map(const char *name) { return !strcmp(name, "_lobby") || !strcmp(name, "ending"); }
static int in_lobby(void) { return no_map(remote_map); }

static void change(void *ctx, const char *wire, int epoch, uint64_t seed)
{
    char name[NX_NET_MAP_MAX + 1];
    (void)ctx;
    (void)epoch;
    first_list = 0;
    off_wire(wire, name);
    nx_replica_reset();
    if (waiting_for_map && !in_lobby() && nx.ctx->in_level && !pending_map[0] && !strcmp(name, nx.map)) {
        snprintf(remote_map, sizeof remote_map, "%s", name);
        nx_luau_set_session_seed(nx.host, seed);
        waiting_for_map = 0;
        nx_coop_moves(0);
        return;
    }
    if (nx.ctx->in_level && !strcmp(name, nx.map) && nx_coop_down(NX_NET_HOST_ID))
        nx_coop_say("The host died, so the map starts again for everybody.");
    snprintf(pending_map, sizeof pending_map, "%s", name);
    pending_seed = seed;
    waiting_for_map = 1;
    nx_coop_moves(nx.ctx->in_level);
    snprintf(remote_map, sizeof remote_map, "%s", name);
}

static void follow_map(void)
{
    uint32_t replacement[7];
    void *map = (void *)(uintptr_t)nx_addr_of("map.name");
    int *game = (int *)(uintptr_t)nx_addr_of("game.state");
    int *open = (int *)(uintptr_t)nx_addr_of("menu.open");
    int *page = (int *)(uintptr_t)nx_addr_of("menu.page");
    int *skill = (int *)(uintptr_t)nx_addr_of("menu.skill"), theirs = (int)(pending_seed & SKILL_BITS);
    const int *over = nx_engine_gd_global(nx_addr_of("level.end"), sizeof *over, 0);
    int in_game = nx.ctx->in_level && nx_map_allowed(nx.map) && (theirs == NO_SKILL || theirs == skill_now()) &&
                  !(pending_seed & NEW_GAME);
    nx_luau_set_session_seed(nx.host, pending_seed);
    if (skill && theirs != NO_SKILL)
        *skill = theirs;
    pending_seed &= ~(uint64_t)NEW_GAME;
    if (in_game && strcmp(pending_map, "_lobby") && ((over && *over) || no_map(pending_map)))
        nx_campaign_next(pending_map);
    else if (!no_map(pending_map) && (in_game || !skill || !nx_menu_start(pending_map, *skill))) {
        if (!map || !game || !open || !page ||
            nx_gstr_make(replacement, pending_map, (uint32_t)strlen(pending_map))) {
            nx_net_leave(session);
            return;
        }
        nx_gstr_free(map);
        memcpy(map, replacement, sizeof replacement);
        *open = 0;
        *page = 0;
        *game = -3;
    }
    followed = !no_map(pending_map);
    pending_map[0] = 0;
}

int nx_session_waits(void) { return nx_session_state() == NX_NET_JOINED && nx_coop_follows(); }

int nx_session_lobby(void) { return nx_session_state() == NX_NET_JOINED && in_lobby(); }

int nx_session_followed(void)
{
    int was = followed;
    followed = 0;
    return was;
}

static void announce(const char *map, uint64_t seed)
{
    nx_net_map_change(session, on_wire(map), seed);
    memset(tracked, 0, sizeof tracked);
}

void nx_session_next(const char *map)
{
    if (!nx_net_is_host(session) || nx_net_random(&next_seed, sizeof next_seed) || (!nx_map_allowed(map) && !no_map(map)))
        return;
    next_seed = with_skill(next_seed, 0);
    snprintf(next_map, sizeof next_map, "%s", map);
    announce(map, next_seed);
}

void nx_session_map(int fresh)
{
    uint64_t seed = next_seed;
    int told = !strcmp(next_map, nx.map);
    nx_online_alone();
    nx_coop_round();
    next_map[0] = 0;
    if (nx_session_state() == NX_NET_JOINED)
        waiting_for_map = strcmp(nx.map, remote_map) != 0;
    if (!nx_net_is_host(session) || !nx_map_allowed(nx.map) || (!told && nx_net_random(&seed, sizeof seed)))
        return;
    if (!told)
        announce(nx.map, seed = with_skill(seed, fresh));
    nx_luau_set_session_seed(nx.host, seed);
}

static int var_value(const nx_net_var *v, nx_luau_net_value *out)
{
    switch (v->type) {
    case NX_NET_VAR_BOOL:
        out->type = NX_LNET_BOOL;
        out->as.u = v->num != 0;
        break;
    case NX_NET_VAR_NUM:
        out->type = NX_LNET_NUMBER;
        out->as.number = v->num;
        break;
    case NX_NET_VAR_STR:
        out->type = NX_LNET_STR;
        out->as.s.p = v->str;
        out->as.s.len = v->len;
        break;
    default:
        return 0;
    }
    return 1;
}

static int variable(int mod, const char *name, const nx_luau_net_value *in, nx_luau_net_value *out)
{
    nx_net_var v = {0};
    if (in) {
        if (in->type == NX_LNET_STR) {
            if (in->as.s.len > NX_NET_STR_MAX)
                return 0;
            v.type = NX_NET_VAR_STR;
            v.len = in->as.s.len;
            memcpy(v.str, in->as.s.p, v.len);
        } else if (in->type == NX_LNET_NUMBER) {
            v.type = NX_NET_VAR_NUM;
            v.num = in->as.number;
        } else {
            v.type = NX_NET_VAR_BOOL;
            v.num = in->as.u != 0;
        }
        nx_net_var old = {0};
        int same = nx_net_var_get(session, to_wire[mod], name, &old) && old.type == v.type &&
                   old.num == v.num && old.len == v.len && !memcmp(old.str, v.str, v.len);
        if (!nx_net_var_set(session, to_wire[mod], name, &v))
            return 0;
        if (!same)
            for (size_t i = 0; i < NX_NET_VARS_PER_MOD; ++i) {
                watched_var *entry = &local_vars[mod][i];
                if (!entry->name[0] || !strcmp(entry->name, name)) {
                    strcpy(entry->name, name);
                    entry->pending = vars_pending = 1;
                    break;
                }
            }
    }
    return nx_net_var_get(session, to_wire[mod], name, &var_result) && var_value(&var_result, out);
}

static void changed(void *ctx, int mod, const char *name, const nx_net_var *v)
{
    nx_luau_net_value value;
    (void)ctx;
    if (mod != coop_wire && var_value(v, &value))
        nx_luau_var_changed(nx.host, from_wire[mod], name, &value);
}

static void flush_vars(void)
{
    if (!vars_pending)
        return;
    vars_pending = 0;
    for (size_t mod = 0; mod < nx.set.enabled_count; ++mod)
        for (size_t i = 0; i < NX_NET_VARS_PER_MOD && local_vars[mod][i].name[0]; ++i) {
            watched_var *v = &local_vars[mod][i];
            nx_net_var current;
            if (!v->pending)
                continue;
            v->pending = 0;
            if (nx_net_var_get(session, to_wire[mod], v->name, &current))
                changed(NULL, to_wire[mod], v->name, &current);
        }
}

static void replica(void *ctx, int mod, int id, const char *kind, unsigned fields,
                    const nx_net_entity *value)
{
    if (mod != coop_wire)
        nx_replica_spawn(ctx, from_wire[mod], id, kind, fields, value);
}

static int entity_state(nx_game_ent ent, unsigned fields, nx_net_entity *out)
{
    nx_game_api *a = &nx.api;
    double hp = 0;
    if (!ent.gen || !a->ent_gen || a->ent_gen(a->ctx, ent.index) != ent.gen)
        return 0;
    if ((fields & NX_NET_SYNC_POS) && (!a->ent_pos || !a->ent_pos(a->ctx, ent.index, out->pos)))
        return 0;
    if ((fields & NX_NET_SYNC_ORI) && (!a->ent_ori || !a->ent_ori(a->ctx, ent.index, out->ori)))
        return 0;
    if ((fields & NX_NET_SYNC_HP) && (!a->ent_hp || !a->ent_hp(a->ctx, ent.index, &hp)))
        return 0;
    out->hp = (float)hp;
    return 1;
}

static int entity(int mod, uint32_t index, uint32_t gen, unsigned fields, int rate)
{
    nx_net_entity value = {0};
    nx_game_ent ent = {index, gen};
    const char *kind;
    int id;
    if (!nx_net_is_host(session) || !nx.api.ent_kind || !entity_state(ent, fields, &value))
        return 0;
    kind = nx.api.ent_kind(nx.api.ctx, index);
    if (!kind || !nx_coop_ordinary(kind))
        return 0;
    for (id = 1; id <= NX_NET_ENTITIES_MAX; ++id)
        if (tracked[id].ent.gen == gen && gen && tracked[id].ent.index == index && tracked[id].mod == mod)
            return id;
    id = nx_net_entity_add(session, to_wire[mod], kind, fields, rate, &value);
    if (id > 0) {
        tracked[id].ent = ent;
        tracked[id].fields = fields;
        tracked[id].mod = mod;
    }
    return id;
}

const nx_luau_net_api *nx_session_api(void)
{
    static const nx_luau_net_api api = {NULL,    state,  is_host,  self, peers,
                                        request, define, send_msg, kick};
    return &api;
}

#ifdef NX_NET_BANS_PATH
static void session_log(void *ctx, const char *line)
{
    (void)ctx;
    nx_log("%s", line);
}
#endif

int nx_session_bans(char names[][96], int indices[], int start, int cap)
{
#ifdef NX_NET_BANS_PATH
    if (!cap)
        return 0;
    nx_net_ban list[NXN_BANS];
    int n = nx_net_bans(session, list, NXN_BANS);
    for (int i = start; i < n && i - start < cap; ++i) {
        snprintf(names[i - start], 96, "%s (%s)", list[i].name,
                 list[i].kind == NX_NET_BAN_STEAM     ? "Steam"
                 : list[i].kind == NX_NET_BAN_ACCOUNT ? "nextural.dev"
                                                      : "one day");
        indices[i - start] = list[i].index;
    }
    return n;
#else
    (void)names;
    (void)indices;
    (void)start;
    (void)cap;
    return -1;
#endif
}

int nx_session_unban(int index)
{
#ifdef NX_NET_BANS_PATH
    return nx_net_remove_ban(session, index);
#else
    (void)index;
    return 0;
#endif
}

static int create_session(nx_ctx *ctx)
{
    const char *ids[NX_MODS_DISCOVERY_MAX];
    unsigned char net[NX_MODS_DISCOVERY_MAX];
    uint8_t stopped[NX_NET_HASH_LEN] = {0};
    static nx_net_about abouts[NX_NET_MODS_MAX];
    const nx_get_build own = nx_job_base(NX_VERSION);
    nx_net_config cfg = {.max_peers = NX_NET_PEERS_MAX, .about = abouts, .version = {own.version.major, own.version.minor, own.version.patch, own.beta}};
    nx_luau_sync_api sync = {variable, entity};
    const nx_net_callbacks cb = {.session_start = started,
                                 .session_end = ended,
                                 .peer_join = joined,
                                 .peer_leave = left,
                                 .message = message,
                                 .ready = ready,
                                 .refused = refused,
                                 .proven = proven,
                                 .map_allowed = allowed,
                                 .map_change = change,
                                 .var_changed = changed,
                                 .entity_spawn = replica,
                                 .entity_update = nx_replica_update,
                                 .entity_remove = nx_replica_remove};
    if (strlen(nx.hash) != 64)
        return -1;
    memset(to_wire, -1, sizeof to_wire);
    for (size_t i = 0; i < nx.set.count; ++i) {
        const nx_mod_record *m = &nx.set.mods[i];
        if (!m->enabled || m->slot < 0)
            continue;
        int wire = cfg.nmods++;
        to_wire[m->slot] = wire;
        from_wire[wire] = m->slot;
        ids[wire] = m->folder;
        net[wire] = m->manifest.net == NX_MOD_NET_HOST_AUTHORITY;
        abouts[wire] = about(m->slot);
        if (abouts[wire].stopped)
            stopped[wire / 8] ^= (uint8_t)(1u << wire % 8);
    }
    int scripts = cfg.nabout = cfg.nmods;
    coop_wire = -1;
    if (scripts < NX_NET_MODS_MAX) {
        coop_wire = cfg.nmods++;
        ids[coop_wire] = "_coop";
        net[coop_wire] = NX_NET_WIDE;
    }
    cfg.mod_ids = ids;
    cfg.mod_net = net;
    cfg.cb = cb;
#ifdef NX_NET_BANS_PATH
    char ban_file[sizeof nx.directory + 16];
    snprintf(ban_file, sizeof ban_file, "%s/bans.txt", nx.directory);
    cfg.cb.host_log = session_log;
    cfg.bans_path = ban_file;
    if (!nx_file_unlinked("mods/bans.txt")) {
        cfg.bans_path = "";
        nx_log("mods/bans.txt is a link: bans are kept for this session only");
    }
#endif
    memcpy(cfg.game_build, ctx->table->exe_sha256, 32);
    for (size_t i = 0; i < 32; ++i) {
        char byte[] = {nx.hash[i * 2], nx.hash[i * 2 + 1], 0};
        cfg.mod_set_hash[i] = (uint8_t)strtoul(byte, NULL, 16) ^ stopped[i];
    }
    nx_match_clear();
    session = nx_net_create(&cfg);
    if (!session)
        return -1;
    nx_luau_set_sync(nx.host, &sync);
    if (coop_wire >= 0 && !nx_coop_define(session, coop_wire))
        return -1;
    for (int i = 0; i < scripts; ++i)
        if (net[i])
            for (int j = 0; j < (int)nx_luau_net_schema_count(nx.host, from_wire[i]); ++j)
                if (!define(NULL, from_wire[i], j, nx_luau_net_schema(nx.host, from_wire[i], j)) && !nx_author()) {
                    nx_stop_mod(nx_slot(from_wire[i]), "network schema refused by the transport");
                    nx_net_destroy(session);
                    session = NULL;
                    return 1;
                }
    return 0;
}

static int init(nx_ctx *ctx)
{
    int result;
    while ((result = create_session(ctx)) == 1) {
        if (!nx.map_generation)
            nx_campaign_script();
        if (!nx_refresh_hash())
            return -1;
        nx_conflicts();
    }
    return result;
}

int nx_session_limit(int change)
{
    static int chosen;
    static const char path[] = "mods/players.txt";
    char text[8] = {0};
    unsigned char *data;
    size_t len;
    if (!chosen) {
        if (nx_file_read(path, sizeof text - 1, &data, &len)) {
            memcpy(text, data, len);
            free(data);
            chosen = atoi(text);
        }
        if (chosen < 2 || chosen > NX_NET_PEERS_MAX)
            chosen = NX_NET_PEERS_MAX;
    }
    int cap = NX_NET_PEERS_MAX;
    for (size_t i = 0; i < nx.set.count; ++i) {
        const nx_mod_record *m = &nx.set.mods[i];
        unsigned limit = m->manifest.players;
        if (m->enabled && limit >= 2 && limit < (unsigned)cap)
            cap = (int)limit;
    }
    int current = chosen < cap ? chosen : cap;
    if (change && current + change >= 2 && current + change <= cap) {
        current = chosen = current + change;
        len = (size_t)snprintf(text, sizeof text, "%d\n", chosen);
        if (!nx_file_publish(path, text, len))
            nx_notice("Could not save the player limit. It lasts until you close the game.");
    }
    return current;
}

static int open_session(uint32_t local, uint16_t port)
{
    const char *map = nx.ctx->in_level && nx_map_allowed(nx.map) ? on_wire(nx.map) : "_lobby";
    uint64_t seed;
    int error;
    if (nx_net_random(&seed, sizeof seed))
        return NX_NET_E_STATE;
    seed = with_skill(seed, 0);
    note[0] = 0;
    memset(refusals, 0, sizeof refusals);
    set_order();
    nx_steps_background();
    nx_visit_host(session);
    error = nx_net_host(session, local, port, own_name("Host"), map, nx_net_now_ms());
    if (error)
        return error;
    if (!nx_net_map_change(session, map, seed)) {
        nx_net_leave(session);
        return NX_NET_E_STATE;
    }
    nx_luau_set_session_seed(nx.host, seed);
    return NX_NET_OK;
}

void nx_session_scripts(int open)
{
    nx_net_destroy(session);
    session = NULL;
    memset(tracked, 0, sizeof tracked);
    if (open && create_session(nx.ctx) < 0)
        nx_log("network: no session after the scripts were read again");
}

const char *nx_session_host(const char *bind_ip, const char *public_ip, unsigned port)
{
    uint8_t key[16];
    uint16_t parsed_port;
    char code[65];
    uint32_t local = 0;
    static const char unavailable[] = "Multiplayer is not available, look at mods/loader.log.";
    if (nx_author())
        return NX_MSG_ALONE;
    if (!port || port > 65535)
        return "The port must be a number from 1 to 65535.";
    if (!public_ip[0])
        return "Fill in the address to share first.";
    if (strlen(bind_ip) > 15 || strlen(public_ip) > 15)
        return "Those are not IPv4 addresses.";
    snprintf(code, sizeof code, "ZT-%s:%u-00000000000000000000000000", public_ip, port);
    if (nx_net_join_code_parse(code, strlen(code), &advertised, &parsed_port, key) || !advertised)
        return "The address to share is not an IPv4 address such as 192.168.1.20.";
    snprintf(code, sizeof code, "ZT-%s:%u-00000000000000000000000000", bind_ip, port);
    if (strcmp(bind_ip, "0.0.0.0") &&
        nx_net_join_code_parse(code, strlen(code), &local, &parsed_port, key))
        return "Enter an IPv4 address to listen on, or use 0.0.0.0.";
    nx_online_leave();
    nx_net_direct(session, 1);
    nx_net_set_limit(session, nx_session_limit(0));
    int error = open_session(local, parsed_port);
    if (error)
        return error == NX_NET_E_SOCKET ? local ? "That port is in use or the address doesn't belong to this computer. "
                                                  "Try 0.0.0.0."
                                                : "The port is in use by another program. Choose another one."
                                        : unavailable;
    return NULL;
}

nx_net *nx_session_net(void) { return session; }
void nx_session_reached(uint32_t ip) { advertised = ip; }

void nx_session_mark(uint8_t mark[16])
{
    static const char MARK[] = "online/mark";
    unsigned char *kept = NULL;
    size_t len = 0;
    if (nx_net_marked(session) && nx_file_read(MARK, 16, &kept, &len) && len == 16)
        memcpy(mark, kept, len);
    else if (nx_net_random(mark, 16) || !nx_file_private(MARK, mark, 16))
        nx_log("online/mark: could not write, so a ban of one day lasts for this session only");
    free(kept);
}

int nx_session_open(const uint8_t secret[16], uint16_t port, int signed_only, int direct)
{
    advertised = direct ? nx_net_own_ip() : 0;
    nx_net_set_limit(session, nx_session_limit(0));
    if (nx_net_prepare(session, 0, port, secret, NULL, nx_net_now_ms()))
        return 0;
    nx_net_signed_only(session, signed_only);
    return !open_session(0, 0);
}

int nx_session_enter(nx_place at, const uint8_t secret[16])
{
    note[0] = 0;
    joining_port = at.port;
    nx_net_set_limit(session, NX_NET_PEERS_MAX);
    set_order();
    nx_steps_background();
    return !nx_net_join(session, 0, at.ip, at.port, secret, own_name("Player"), nx_net_now_ms());
}

int nx_session_code(char out[65])
{
    uint8_t key[16];
    return nx_net_is_host(session) && advertised && !nx_net_session_key(session, key) &&
           !nx_net_join_code_format(advertised, (uint16_t)nx_net_local_port(session), key, out);
}

int nx_session_join(const char *code, int direct)
{
    uint32_t ip;
    uint16_t port;
    uint8_t key[16];
    if (nx_author())
        return 0;
    host_ended = 0;
    if (session && nx_job_ready())
        nx_net_request(session, nx.ctx->visiting ? nx_trip.offer.place : nx_visit_place(code), nx.ctx->visiting);
    if (nx_online_join(code, direct))
        return 1;
    if (nx_net_join_code_parse(code, strlen(code), &ip, &port, key))
        return 0;
    nx_online_leave();
    nx_net_direct(session, 1);
    return nx_session_enter((nx_place){ip, port}, key);
}

void nx_session_leave(void) { nx_online_leave(); }

void nx_session_quit(void)
{
    if (nx_session_state() != NX_NET_JOINED)
        return;
    nx_net_leave(session);
    coop_line_name shown;
    snprintf(note, sizeof note, "You left the game of %s. To join again, open MODS, Multiplayer.",
             coop_sentence_name(shown, known[NX_NET_HOST_ID], 0));
}

static void coop_frame(int tick)
{
    nx_coop_frame(session, tick, nx_net_is_host(session) || (!waiting_for_map && !strcmp(remote_map, nx.map)));
    if (!waiting_for_map && !in_lobby() && nx_session_state() == NX_NET_JOINED && coop_break_reload()) {
        snprintf(pending_map, sizeof pending_map, "%s", remote_map);
        waiting_for_map = 1;
        nx_coop_moves(1);
        nx_coop_say("The map differs from the host's. Rejoining the map.");
    }
}

static void failed(const nx_online_view *v)
{
    char line[200];
    snprintf(line, sizeof line, "%s%s%s", nx_online_line(), v->why == NX_WHY_USED_UP ? " " : "", v->why == NX_WHY_USED_UP ? nx_online_way_out() : "");
    for (char *c = line; (c = strchr(c, '\n'));)
        *c = ' ';
    tell(line);
}

static void follow_online(void)
{
    static nx_online_view before;
    nx_online_view v;
    nx_online_look(&v);
    if (v.returns && comes_at && nx_net_now_ms() - comes_at >= SAY_AGAIN_MS) {
        comes_at = nx_net_now_ms();
        nx_coop_say(COMES_BACK);
    }
    if (v.host && v.unlinked && !before.unlinked)
        tell(NO_LINK + 1);
    if (v.older > before.older)
        tell("A player with an older Nextural tried to join. Ask them to update.");
    if (v.step == before.step && v.why == before.why && v.host == before.host && v.returns == before.returns) {
        before = v;
        return;
    }
    int comes_back = !strcmp(note, COMES_BACK);
    if (v.step && (!before.step || before.step == NX_ONLINE_FAILED))
        note[0] = 0;
    if (*nx_online_line())
        nx_log("online: %s", nx_online_line());
    if (v.step == NX_ONLINE_FAILED && !v.returns && (before.step != v.step || before.returns) && !v.host && (nx.ctx->in_level || comes_back))
        failed(&v);
    else if (!v.step && comes_back)
        tell("You left the session. To join again, open MODS, Multiplayer.");
    before = v;
}

static void follow_steam(void)
{
    static const char *before;
    const char *now = nx_steam_why();
    if (before && now != before)
        nx_log("%s", now);
    before = now;
    for (char line[100]; nx_steam_news(line, sizeof line);)
        nx_log("%s", line);
}

static int probing;

static void probe_ended(void *ctx, const char *reason)
{
    (void)ctx;
    if (!nx_online_ended(reason))
        explain(reason);
}

int nx_probe_open(void)
{
    if (session)
        return probing;
    if (!nx_job_ready() || !nx.ctx->table || nx.ctx->enabled_mods || nx.ctx->safe_mode || nx.ctx->unsupported)
        return 0;
    nx_get_build own = nx_job_base(NX_VERSION);
    nx_net_config cfg = {.max_peers = NX_NET_PEERS_MAX,
                         .version = {own.version.major, own.version.minor, own.version.patch, own.beta},
                         .cb = {.session_end = probe_ended, .proven = proven}};
    memcpy(cfg.game_build, nx.ctx->table->exe_sha256, 32);
    session = nx_net_create(&cfg);
    probing = session != NULL;
    return probing;
}

void nx_probe_poll(void)
{
    if (!probing)
        return;
    nx_online_poll(nx_net_now_ms());
    follow_steam();
    follow_online();
    nx_net_poll(session, nx_net_now_ms());
    if (nx_session_state() == NX_NET_JOINED) {
        nx_session_leave();
        nx_session_say("Switch on a mod before you play.");
    }
}

void nx_probe_end(void)
{
    if (probing) {
        nx_online_end(1500);
        nx_net_destroy(session);
        session = NULL;
        probing = 0;
    }
}

static void serve(void)
{
    nx_online_poll(nx_net_now_ms());
    follow_steam();
    follow_online();
    unsigned kicked = kicks;
    kicks = 0;
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
        if (kicked >> id & 1)
            nx_net_kick(session, id);
    nx_luau_net_frame(nx.host);
    nx_net_poll(session, nx_net_now_ms());
    nx_net_flush(session);
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
        greet(id);
    flush_vars();
    nx_scripts_status();
}

static void frame(nx_ctx *ctx, int tick)
{
    static int astray;
    (void)ctx;
    if (nx.set_changed) {
        nx_online_end(0);
        if (nx_session_state()) {
            nx_net_leave(session);
            tell("The session ended, because one of your mods stopped. The page MODS says why.");
        }
        nx_net_destroy(session);
        session = NULL;
        if (nx_refresh_hash())
            init(ctx);
        nx_conflicts();
    }
    if (tick && is_host(NULL)) {
        for (int i = 1; i <= NX_NET_ENTITIES_MAX; ++i)
            if (tracked[i].ent.gen) {
                nx_net_entity value = {0};
                if (entity_state(tracked[i].ent, tracked[i].fields, &value))
                    nx_net_entity_update(session, i, &value);
                else {
                    nx_net_entity_remove(session, i);
                    tracked[i].ent.gen = 0;
                }
            }
    }
    if (tick)
        astray = waiting_for_map && !pending_map[0] && nx_session_waits() && !in_lobby() ? astray + 1 : 0;
    if (astray == 120) {
        astray = 0;
        snprintf(pending_map, sizeof pending_map, "%s", remote_map);
        nx_coop_say("You are in a session, so you go back to the host's map. To play alone, open MODS, Multiplayer and "
                    "leave the session.");
    }
    if (!tick && pending_map[0])
        follow_map();
    nx_luau_net_remote(nx.host, 1);
    if (tick)
        nx_replica_step(nx_session_state() == NX_NET_JOINED && !waiting_for_map &&
                        !strcmp(remote_map, nx.map));
    framed_at = nx_net_now_ms();
    coop_frame(tick);
    nx_luau_net_remote(nx.host, 0);
    if (tick && seen_menu_tick)
        return;
    if (!tick)
        seen_menu_tick = 1;
    serve();
}

void nx_session_idle(void)
{
    const uint8_t *inactive = nx_engine_gd_global(nx_addr_of("window.inactive"), 1, 0);
    const int *game = nx_engine_gd_global(nx_addr_of("game.state"), sizeof *game, 0);
    uint64_t now = nx_net_now_ms();
    nx_online_view online;
    nx_online_look(&online);
    if (!nx_main_thread() || (!nx_session_state() && !online.step && !online.warm) || !inactive || !*inactive || !game || *game ||
        now - framed_at < 250 || now - idled_at < 16)
        return;
    idled_at = now;
    if (probing) {
        nx_probe_poll();
        return;
    }
    nx_luau_net_remote(nx.host, 1);
    coop_frame(0);
    nx_luau_net_remote(nx.host, 0);
    serve();
}

static void shutdown(nx_ctx *ctx)
{
    (void)ctx;
    nx_online_end(1500);
    nx_coop_log();
    nx_net_leave(session);
    nx_net_destroy(session);
    session = NULL;
}
const nx_module nx_mod_net = {"net", &nx_chat_pad, 1, init, frame, shutdown};
