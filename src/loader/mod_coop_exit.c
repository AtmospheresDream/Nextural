#include "mod_coop_state.h"
#include "mod_coop_name.h"
#include <stdlib.h>

enum { BY_ITSELF = 1, GLASS = 3, FADE = 5 };
enum { NO_LIMIT = NX_WAIT_FOR_ALL, ONWARD = 10, JUST_NOW = 1000, VOTE_RETRY_MS = 500 };
#define PATIENCE "mods/exit_wait.txt"

static struct {
    int watched, how, first, mine, due, over, seconds;
    unsigned there;
    uint64_t until, pressed;
    float health;
} way;
static unsigned early, announce;
static int early_seconds;
static struct {
    int waits, how, seconds, who;
} letter;
static struct {
    int id;
    unsigned at;
} presser;

int nx_coop_patience(int turn)
{
    static const int choices[] = {0, 10, 20, 30, 60, NO_LIMIT};
    static int now = -1;
    unsigned char *data;
    size_t len, i = 0;
    char text[8] = "10";
    if (now < 0) {
        if (nx_file_read(PATIENCE, sizeof text - 1, &data, &len)) {
            snprintf(text, sizeof text, "%.*s", (int)len, (const char *)data);
            free(data);
        }
        now = atoi(text);
        while (i < NX_COUNT(choices) && choices[i] != now)
            ++i;
        now = i < NX_COUNT(choices) ? now : 10;
    }
    if ((now == NO_LIMIT || (now == 60 && turn)) && coop.net && nx_net_is_host(coop.net)) {
        nx_net_peer list[NX_NET_PEERS_MAX];
        if (nx_net_peers(coop.net, list, NX_NET_PEERS_MAX) > 4) {
            if (!turn)
                return 60;
            now = NO_LIMIT;
            i = 0;
        }
    }
    if (turn) {
        while (choices[i] != now)
            ++i;
        now = choices[(i + 1) % NX_COUNT(choices)];
        if (nx_file_io.remove_file(NULL, PATIENCE))
            nx_file_write(PATIENCE, text, (size_t)snprintf(text, sizeof text, "%d", now), 0);
    }
    return now;
}

static int on_my_feet(void)
{
    nx_actor self;
    return way.over || (!coop.down && coop_local_player(&self) && self.hp > 0);
}

static int awaited(int id)
{
    unsigned flags = people[id].flags;
    return id != coop_me() && !(way.there >> id & 1) &&
           (way.over ? (flags & PRESENT) != 0 : (flags & ALIVE) && !(flags & FINISHED));
}

static int all_there(void)
{
    if (!way.mine && on_my_feet())
        return 0;
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
        if (awaited(id))
            return 0;
    return 1;
}

static int send_end(int to, int how, int seconds, int who)
{
    if (to == NX_NET_HOST_ID && coop.placing)
        return 0;
    nx_net_value v[4] = {{.num = how}, {.num = coop.round}, {.num = seconds}, {.num = who}};
    return nx_net_send(coop.net, coop.wire, to, ENDED, v, 4);
}

static int still_left(void)
{
    uint64_t now = nx_net_now_ms();
    return way.seconds == NO_LIMIT ? NO_LIMIT : now >= way.until ? 1 : (int)((way.until - now + 999) / 1000);
}

static void deliver(void)
{
    int to = nx_net_is_host(coop.net) ? NX_NET_TO_ALL : NX_NET_HOST_ID;
    if (letter.waits && send_end(to, letter.how, letter.seconds, letter.who))
        letter.waits = 0;
    for (int id = 1; !letter.waits && announce && id <= NX_NET_PEERS_MAX; ++id)
        if ((announce >> id & 1) && send_end(to, 0, still_left(), id))
            announce &= ~(1u << id);
}

static void tell(int how, int seconds, int who)
{
    letter.waits = 1;
    letter.how = how;
    letter.seconds = seconds;
    letter.who = who;
    deliver();
}

static void start(int who, int seconds)
{
    way.first = who;
    way.seconds = seconds;
    way.until = nx_net_now_ms() + (uint64_t)seconds * 1000;
}

static int time_is_up(void) { return way.seconds != NO_LIMIT && nx_net_now_ms() >= way.until; }

static void end_here(int how, int who)
{
    way.due = how;
    if (who && who != coop_me() && !way.mine)
        coop_say_ended(coop_name_of(who));
}

static void end_all(int how, int who)
{
    end_here(how, who);
    tell(how, 0, who);
    if (who)
        nx_log("Player %d ended the level.", who);
}

static void go_on(void)
{
    announce = letter.waits = 0;
    memset(&way, 0, sizeof way);
    nx_campaign_next(NULL);
}

static void settle(void)
{
    if (way.first && way.seconds == NO_LIMIT && nx_coop_patience(0) == 60) {
        start(way.first, 60);
        tell(way.how, 60, way.first);
    }
    if (!way.first || way.due || (!all_there() && !time_is_up()))
        return;
    if (way.over)
        go_on();
    else
        end_all(way.how, way.first);
}

void coop_pressed(int id)
{
    presser.id = id;
    presser.at = coop.ticks;
}

void coop_exit(int id, int how)
{
    int host = nx_net_is_host(coop.net);
    if (!coop.finish || way.over || way.due || (!host && id != coop_me()))
        return;
    if (id == coop_me()) {
        way.pressed = nx_net_now_ms();
        if (way.mine)
            return;
        way.mine = 1;
    }
    if (!way.first)
        way.how = how;
    if (host) {
        way.there |= 1u << id;
        if (!way.first) {
            nx_log("Player %d is at the exit.", id);
            start(id, nx_coop_patience(0));
            if (way.seconds && !all_there())
                tell(how, way.seconds, id);
        }
        settle();
    } else
        tell(how, 0, id);
}

static int ready(int id, int seconds)
{
    int host = nx_net_is_host(coop.net);
    if (way.there >> id & 1)
        return 0;
    way.there |= 1u << id;
    if (host && (all_there() || !nx_coop_patience(0)))
        return 1;
    if (!way.first)
        start(id, host ? ONWARD : seconds);
    if (host) {
        announce |= 1u << id;
        deliver();
    }
    return 0;
}

int nx_coop_goes_on(void)
{
    int guest = nx_session_waits();
    if (!coop.joined || !way.over || (!guest && !nx_net_is_host(coop.net)))
        return !guest;
    uint64_t now = nx_net_now_ms();
    if ((way.there >> coop_me() & 1) || (way.mine && now - way.pressed < VOTE_RETRY_MS))
        return 0;
    way.pressed = now;
    way.mine = 1;
    if (guest)
        tell(0, 0, coop_me());
    else if (ready(coop_me(), ONWARD))
        go_on();
    return 0;
}

void coop_hear_end(int from, const nx_net_value *v)
{
    int host = nx_net_is_host(coop.net), how = (int)v[0].num, seconds = (int)v[2].num, who = (int)v[3].num;
    if ((unsigned)v[1].num != coop.round || !coop.finish || who > NX_NET_PEERS_MAX ||
        (host && !(people[from].flags & PRESENT)) || (how && how != BY_ITSELF && how != GLASS && how != FADE))
        return;
    if (!how) {
        int id = host ? from : who;
        if (!id)
            return;
        if (!host && !seconds)
            way.there |= 1u << id;
        else if (way.due) {
            early |= 1u << id;
            early_seconds = seconds;
        } else if (way.over && ready(id, seconds))
            go_on();
    } else if (way.over || way.due)
        return;
    else if (host && who)
        coop_exit(from, how);
    else if (host)
        end_all(how, 0);
    else if (!seconds)
        end_here(how, who);
    else {
        way.how = how;
        way.mine |= who == coop_me();
        start(who, seconds);
    }
}

void coop_exit_ready(void)
{
    if (way.mine && !way.over && !way.due)
        tell(way.how, 0, coop_me());
}

int coop_exit_introduce(int id)
{
    if (way.over || way.due) {
        if (!send_end(id, FADE, 0, 0))
            return 0;
        if (way.over)
            announce |= way.there;
    } else if (way.first)
        return send_end(id, way.how, still_left(), way.first);
    return 1;
}

void coop_exit_left(int id)
{
    way.there &= ~(1u << id);
    early &= ~(1u << id);
    announce &= ~(1u << id);
    if (presser.id == id)
        presser.id = 0;
    if (way.first != id || way.due)
        return;
    if (letter.who == id && letter.seconds)
        letter.waits = 0;
    way.first = 0;
    for (int i = 1; !way.first && i <= NX_NET_PEERS_MAX; ++i)
        way.first = way.there >> i & 1 ? i : 0;
    if (way.first && !way.over && nx_net_is_host(coop.net))
        tell(way.how, still_left(), way.first);
}

void coop_exit_reset(void)
{
    memset(&way, 0, sizeof way);
    early = announce = 0;
    letter.waits = presser.id = coop.level_end = 0;
}

void coop_exit_alone(void)
{
    if (way.mine && !way.over && coop.finish && !*coop.finish)
        *coop.finish = way.how == GLASS ? FADE : way.how;
    coop_exit_reset();
}

static void stay_whole(void)
{
    nx_actor self;
    if (!coop_local_player(&self) || self.hp <= 0)
        return;
    if (self.hp < way.health) {
        self.hp = way.health;
        nx_engine_actor_set(&self, NX_ACTOR_HP);
    }
    way.health = self.hp;
}

int coop_at_exit(void) { return way.mine || way.over; }

int coop_holds_exit(void) { return way.watched && !way.over; }

void coop_exit_frame(int tick)
{
    if (!coop.finish)
        return;
    way.watched = 1;
    if (*coop.finish && !way.over) {
        int how = *coop.finish;
        int who = presser.id && coop.ticks - presser.at < 3 ? presser.id : how == BY_ITSELF ? 0 : coop_me();
        *coop.finish = presser.id = 0;
        if (who)
            coop_exit(who, how);
        else if (!way.due)
            end_all(how, 0);
    }
    if (tick && way.mine && !way.over)
        stay_whole();
    if (nx_net_is_host(coop.net))
        settle();
    if (way.over && *coop.finish)
        *coop.finish = coop.level_end;
    int *menu = nx_engine_gd_global(nx_addr_of("menu.open"), sizeof *menu, 1);
    if (way.due && coop.idle > 20 && menu)
        *menu = 0;
    if (way.due && coop.idle <= 20) {
        int here = way.mine && nx_net_now_ms() - way.pressed < JUST_NOW, how = way.due;
        memset(&way, 0, sizeof way);
        way.over = 1;
        *coop.finish = coop.level_end = how == GLASS && !here ? FADE : how;
        unsigned pressed = early;
        early = 0;
        for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
            if ((pressed >> id & 1) && ready(id, early_seconds)) {
                go_on();
                break;
            }
    }
    deliver();
}

static const char *called(int id, coop_line_name out)
{
    return coop_sentence_name(out, coop_name_of(id), 14);
}

static const char *laggards(coop_line_name out)
{
    int n = 0;
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
        if (id != way.first && awaited(id) && !n++)
            called(id, out);
    if (!n)
        return nx_net_is_host(coop.net) || way.first == NX_NET_HOST_ID ? NULL : called(NX_NET_HOST_ID, out);
    if (n > 1)
        snprintf(out, NX_NET_PEER_NAME_MAX + 1, "%d players", n);
    return out;
}

static const char *what_follows(void)
{
    const char *next = nx_registry_next(nx.registry);
    return !next ? "It goes on" : strcmp(next, "ending") ? "The next map starts" : "The campaign ends";
}

int nx_coop_exit_line(char *out, size_t cap)
{
    coop_line_name who;
    char left[24] = "";
    uint64_t now = nx_net_now_ms();
    out[0] = 0;
    if (!nx.ctx->in_level)
        return 0;
    if (way.first && way.seconds != NO_LIMIT) {
        if (now >= way.until)
            return 0;
        snprintf(left, sizeof left, "%d s", (int)((way.until - now + 999) / 1000));
    }
    if (way.mine) {
        const char *waiting = laggards(who);
        if (!waiting)
            return 0;
        snprintf(out, cap, "%sWaiting for %s%s%s.", way.over ? "" : "You are at the exit. ", waiting, *left ? ": " : "", left);
    } else if (way.first && way.over)
        snprintf(out, cap, "%s is ready. %s in %s.", called(way.first, who), what_follows(), left);
    else if (way.first && *left)
        snprintf(out, cap, "%s is at the exit. The level ends in %s.", called(way.first, who), left);
    else if (way.first)
        snprintf(out, cap, "%s is at the exit and waits for you.", called(way.first, who));
    return way.over;
}
