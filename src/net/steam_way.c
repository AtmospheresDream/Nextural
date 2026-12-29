#include "nx_steam.h"
#include "steam_types.h"

#ifdef _WIN32
#include <stdbool.h>
#include <stdio.h>
#include <string.h>
#include <windows.h>

enum { TRIED = 64, TRY_MS = 1000, SINGLE_PERSON = 0x01100001, TEXT = 208, NEWS = 16, NEWS_MOST = 200 };

static struct {
    void *(NXS_CDECL *get_messages)(void), *(NXS_CDECL *get_utils)(void), *(NXS_CDECL *get_sockets)(void);
    int (NXS_CDECL *send)(void *, const nxs_identity *, const void *, uint32_t, int, int);
    int (NXS_CDECL *receive)(void *, int, nxs_message **, int);
    bool (NXS_CDECL *close)(void *, const nxs_identity *);
    int (NXS_CDECL *info)(void *, const nxs_identity *, nxs_info *, nxs_quick *);
    void (NXS_CDECL *start_network)(void *);
    int (NXS_CDECL *network)(void *, void *);
    bool (NXS_CDECL *set)(void *, int, int, intptr_t, int, const void *);
    int (NXS_CDECL *get)(void *, int, int, intptr_t, int *, void *, size_t *);
    const char *(NXS_CDECL *name)(void *, int, int *, int *);
    bool (NXS_CDECL *identity)(void *, nxs_identity *);
    int (NXS_CDECL *start_login)(void *);
    int (NXS_CDECL *login)(void *, void *);
    void (NXS_CDECL *callbacks)(void);
    bool (NXS_CDECL *running)(void);
    void *messages, *utils, *sockets;
} api;

static struct {
    int (__stdcall *look)(uint64_t *);
    int (__stdcall *send)(const uint64_t *, uint32_t, const void *, uint32_t);
    int (__stdcall *take)(uint32_t, uint64_t *, void *, uint32_t);
    void (__stdcall *drop)(const uint64_t *);
    int (__stdcall *about)(const uint64_t *, uint32_t *);
    const char *(__stdcall *why)(void);
    int (__stdcall *news)(int32_t *);
} foehn;

static const char *volatile why = "Nobody asked Steam yet.";
static volatile LONG refused, started, ran, gone;
static DWORD first_thread;
static struct {
    uint64_t who;
    ULONGLONG at;
    int32_t was[3];
} tried[TRIED];
static unsigned ntried;
static ULONGLONG failed_at;
static int32_t network_was[3], login_was[3], sent_was[3];
static struct {
    SRWLOCK lock;
    unsigned head, count;
    int32_t line[NEWS][4];
} news;

static void tell(int topic, int32_t was[3], int32_t a, int32_t b, int32_t c)
{
    const int32_t line[4] = {topic, a, b, c};
    if (!memcmp(was, line + 1, 3 * sizeof *was))
        return;
    memcpy(was, line + 1, 3 * sizeof *was);
    AcquireSRWLockExclusive(&news.lock);
    if (news.count < NEWS)
        memcpy(news.line[(news.head + news.count++) % NEWS], line, sizeof line);
    ReleaseSRWLockExclusive(&news.lock);
}

static int next_line(int32_t line[4])
{
    int found;
    AcquireSRWLockExclusive(&news.lock);
    found = news.count != 0;
    if (found) {
        memcpy(line, news.line[news.head], sizeof news.line[0]);
        news.head = (news.head + 1) % NEWS;
        news.count--;
    }
    ReleaseSRWLockExclusive(&news.lock);
    return found;
}

int nx_steam_news(char *out, size_t room)
{
    static const char *const lines[] = {"Steam: relays %d, settings %d, any relay %d", "Steam: certificate %d",
                                        "Steam: session %d, end %d, flags %d", "Steam: a message was not sent, %d"};
    static unsigned told;
    int32_t line[4] = {0, 0, 0, 0};
    if (!(foehn.look ? foehn.news && foehn.news(line) : next_line(line)) || (uint32_t)line[0] >= NX_STEAM_TOPICS || told >= NEWS_MOST)
        return 0;
    ++told;
    snprintf(out, room, lines[line[0]], (int)line[1], (int)line[2], (int)line[3]);
    return 1;
}

static int find(HMODULE dll, const char *name, void *slot)
{
    FARPROC fn = GetProcAddress(dll, name);
    memcpy(slot, &fn, sizeof fn);
    return fn != NULL;
}

static nxs_identity person(uint64_t who)
{
    nxs_identity id;
    memset(&id, 0, sizeof id);
    id.type = NXS_ID_STEAM;
    id.size = sizeof id.u.steam;
    id.u.steam = who;
    return id;
}

static int single(const nxs_identity *id)
{
    return id->type == NXS_ID_STEAM && id->size == sizeof id->u.steam && id->u.steam >> 32 == SINGLE_PERSON;
}

static int refuse(const char *text)
{
    why = text;
    InterlockedExchange(&refused, 1);
    return 0;
}

static int hide(void)
{
    static const int32_t none = 0;
    static const int32_t limits[][2] = {
        {NXS_RECEIVE_BYTES, 262144}, {NXS_RECEIVE_MESSAGES, 256}, {NXS_RECEIVE_LONGEST, 1300}};
    int32_t now = -1;
    int type = 0, scope = 0;
    const char *name = api.name(api.utils, NXS_ICE, &type, &scope);
    size_t size = sizeof now;
    if (!name || !strstr(name, "ICE_Enable") || !api.set(api.utils, NXS_ICE, NXS_GLOBAL, 0, NXS_INT32, &none) ||
        api.get(api.utils, NXS_ICE, NXS_GLOBAL, 0, &type, &now, &size) <= 0 || type != NXS_INT32 || size != sizeof now || now)
        return refuse("Steam does not let us hide addresses, so it is not used.");
    for (size_t i = 0; i < sizeof limits / sizeof *limits; i++)
        (void)api.set(api.utils, limits[i][0], NXS_GLOBAL, 0, NXS_INT32, &limits[i][1]);
    return 1;
}

static int begin(void)
{
    if (started)
        return 1;
    if (!first_thread)
        first_thread = GetCurrentThreadId();
    if (first_thread != GetCurrentThreadId())
        return 0;
    api.messages = api.get_messages();
    api.utils = api.get_utils();
    api.sockets = api.get_sockets();
    if (!api.messages || !api.utils || !api.sockets) {
        why = NX_STEAM_CLOSED;
        return 0;
    }
    if (!hide())
        return 0;
    api.start_network(api.utils);
    (void)api.start_login(api.sockets);
    InterlockedExchange(&started, 1);
    return 1;
}

static int step(int state)
{
    return state == NXS_NETWORK_READY ? NX_STEAM_READY :
           state == NXS_NETWORK_FAILED || state == NXS_NETWORK_CANNOT ? NX_STEAM_OFF : NX_STEAM_WARMING;
}

static int steam_look(uint64_t *self)
{
    nxs_identity id = person(0);
    nxs_network is;
    int network, login;
    *self = 0;
    if (refused || !begin())
        return NX_STEAM_OFF;
    if (api.running && !gone) {
        if (api.running())
            ran = 1;
        else
            gone = ran;
    }
    if (gone) {
        why = NX_STEAM_CLOSED;
        return NX_STEAM_OFF;
    }
    memset(&is, 0, sizeof is);
    network = api.network(api.utils, &is);
    login = api.login(api.sockets, NULL);
    tell(NX_STEAM_RELAYS, network_was, network, is.config, is.any);
    tell(NX_STEAM_LOGIN, login_was, login, 0, 0);
    network = step(network);
    login = step(login);
    if (network == NX_STEAM_OFF || login == NX_STEAM_OFF) {
        ULONGLONG now = GetTickCount64();
        if (!failed_at)
            failed_at = now;
        why = login == NX_STEAM_OFF ? "Steam is not signed in." : "Steam does not reach its relays.";
        return now - failed_at < NX_STEAM_FAILS_MS ? NX_STEAM_WARMING : NX_STEAM_OFF;
    }
    failed_at = 0;
    if (network != NX_STEAM_READY || login != NX_STEAM_READY || !api.identity(api.sockets, &id) || !single(&id)) {
        why = network != NX_STEAM_READY ? "Steam is looking for its relays." : "Steam is signing in.";
        return NX_STEAM_WARMING;
    }
    *self = id.u.steam;
    why = "Steam is ready.";
    return NX_STEAM_READY;
}

static int may_try(uint64_t who)
{
    ULONGLONG now = GetTickCount64();
    unsigned i = 0;
    while (i < TRIED && tried[i].who != who)
        i++;
    if (i == TRIED)
        i = ntried++ % TRIED;
    else if (now - tried[i].at < TRY_MS)
        return 0;
    if (tried[i].who != who)
        memset(tried[i].was, 0, sizeof tried[i].was);
    tried[i].who = who;
    tried[i].at = now;
    return 1;
}

static int steam_send(uint64_t to, int box, const void *data, size_t len)
{
    nxs_identity id = person(to);
    int result;
    if (!started || refused || !single(&id) || !len || len > NX_STEAM_LONGEST ||
        (api.info(api.messages, &id, NULL, NULL) != NXS_CONNECTED && !may_try(to)))
        return 0;
    result = api.send(api.messages, &id, data, (uint32_t)len, NXS_SEND_FLAGS, box);
    if (result != 1)
        tell(NX_STEAM_SENT, sent_was, result, 0, 0);
    return result == 1;
}

static long steam_take(int box, uint64_t *from, void *data, size_t room)
{
    nxs_message *m = NULL;
    while (started && !refused && api.receive(api.messages, box, &m, 1) == 1 && m) {
        long len = m->size > 0 && (size_t)m->size <= room && m->data && single(&m->who) ? m->size : -1;
        if (len > 0) {
            *from = m->who.u.steam;
            memcpy(data, m->data, (size_t)len);
        }
        m->release(m);
        m = NULL;
        if (len > 0)
            return len;
    }
    return -1;
}

static void steam_drop(uint64_t who)
{
    nxs_identity id = person(who);
    if (started && single(&id))
        (void)api.close(api.messages, &id);
}

static int steam_about(uint64_t who, int *ping)
{
    static const nxs_address nowhere;
    nxs_identity id = person(who);
    nxs_info info;
    nxs_quick quick;
    int state;
    *ping = -1;
    memset(&info, 0, sizeof info);
    memset(&quick, 0, sizeof quick);
    if (!started || !single(&id))
        return NX_STEAM_NOBODY;
    state = api.info(api.messages, &id, &info, &quick);
    for (int i = 0; i < TRIED; i++)
        if (tried[i].who == who)
            tell(NX_STEAM_SESSION, tried[i].was, state, info.end, info.flags);
    if (memcmp(&info.address, &nowhere, sizeof nowhere)) {
        refuse("Steam connected without its relays, so it is not used any more.");
        return NX_STEAM_SEEN;
    }
    if (state != NXS_CONNECTED)
        return state == NXS_CONNECTING || state == NXS_FINDING_ROUTE ? NX_STEAM_CONNECTING : NX_STEAM_NOBODY;
    *ping = quick.ping;
    return NX_STEAM_HIDDEN;
}

static int foehn_look(uint64_t *self)
{
    static char text[2][TEXT];
    static int turn;
    int state;
    *self = 0;
    state = foehn.look(self);
    if (state == NX_STEAM_READY)
        why = "Steam is ready.";
    else {
        const char *now = foehn.why ? foehn.why() : "";
        char full[sizeof text[0]];
        if (!now || !*now)
            now = state == NX_STEAM_WARMING ? "Steam is getting ready" : "Steam is not running";
        snprintf(full, sizeof full, "%.200s.", now);
        if (*full >= 'a' && *full <= 'z')
            *full -= 'a' - 'A';
        if (strcmp(full, why)) {
            turn = !turn;
            memcpy(text[turn], full, sizeof full);
            why = text[turn];
        }
    }
    return state;
}

static int foehn_send(uint64_t to, int box, const void *data, size_t len)
{
    uint32_t ping;
    if (!len || len > NX_STEAM_LONGEST || (foehn.about(&to, &ping) < NX_STEAM_HIDDEN && !may_try(to)))
        return 0;
    return foehn.send(&to, (uint32_t)box, data, (uint32_t)len);
}

static long foehn_take(int box, uint64_t *from, void *data, size_t room)
{
    return foehn.take((uint32_t)box, from, data, (uint32_t)room);
}

static void foehn_drop(uint64_t who) { foehn.drop(&who); }

static int foehn_about(uint64_t who, int *ping)
{
    uint32_t ms = 0;
    int is = foehn.about(&who, &ms);
    *ping = is == NX_STEAM_HIDDEN ? (int)ms : -1;
    return is;
}

const nx_steam *nx_steam_get(void)
{
    static const nx_steam steam_table = {steam_look, steam_send, steam_take, steam_drop, steam_about};
    static const nx_steam foehn_table = {foehn_look, foehn_send, foehn_take, foehn_drop, foehn_about};
    static const nx_steam *found;
    HMODULE dll = GetModuleHandleA("kernel32.dll");
    if (found)
        return found;
    if (dll && find(dll, "FoehnSteamLook", &foehn.look)) {
        (void)find(dll, "FoehnSteamWhy", &foehn.why);
        (void)find(dll, "FoehnSteamNews", &foehn.news);
        if (find(dll, "FoehnSteamSend", &foehn.send) && find(dll, "FoehnSteamTake", &foehn.take) &&
            find(dll, "FoehnSteamDrop", &foehn.drop) && find(dll, "FoehnSteamAbout", &foehn.about))
            found = &foehn_table;
        return found;
    }
    dll = GetModuleHandleA("steam_api.dll");
    if (!dll) {
        why = "There is no Steam in this game.";
        return NULL;
    }
    if (find(dll, "SteamAPI_SteamNetworkingMessages_SteamAPI_v002", &api.get_messages) &&
        find(dll, "SteamAPI_SteamNetworkingUtils_SteamAPI_v004", &api.get_utils) &&
        find(dll, "SteamAPI_SteamNetworkingSockets_SteamAPI_v012", &api.get_sockets) &&
        find(dll, "SteamAPI_ISteamNetworkingMessages_SendMessageToUser", &api.send) &&
        find(dll, "SteamAPI_ISteamNetworkingMessages_ReceiveMessagesOnChannel", &api.receive) &&
        find(dll, "SteamAPI_ISteamNetworkingMessages_CloseSessionWithUser", &api.close) &&
        find(dll, "SteamAPI_ISteamNetworkingMessages_GetSessionConnectionInfo", &api.info) &&
        find(dll, "SteamAPI_ISteamNetworkingUtils_InitRelayNetworkAccess", &api.start_network) &&
        find(dll, "SteamAPI_ISteamNetworkingUtils_GetRelayNetworkStatus", &api.network) &&
        find(dll, "SteamAPI_ISteamNetworkingUtils_SetConfigValue", &api.set) &&
        find(dll, "SteamAPI_ISteamNetworkingUtils_GetConfigValue", &api.get) &&
        find(dll, "SteamAPI_ISteamNetworkingUtils_GetConfigValueInfo", &api.name) &&
        find(dll, "SteamAPI_ISteamNetworkingSockets_GetIdentity", &api.identity) &&
        find(dll, "SteamAPI_ISteamNetworkingSockets_InitAuthentication", &api.start_login) &&
        find(dll, "SteamAPI_ISteamNetworkingSockets_GetAuthenticationStatus", &api.login) &&
        find(dll, "SteamAPI_RunCallbacks", &api.callbacks)) {
        (void)find(dll, "SteamAPI_IsSteamRunning", &api.running);
        found = &steam_table;
    } else
        why = "The steam_api.dll of this game is too old.";
    return found;
}

void nx_steam_tick(void)
{
    if (started)
        api.callbacks();
}

const char *nx_steam_why(void) { return why; }
#else
const nx_steam *nx_steam_get(void) { return NULL; }

void nx_steam_tick(void) {}

const char *nx_steam_why(void) { return "There is no Steam in this program."; }

int nx_steam_news(char *out, size_t room) { return (void)out, (void)room, 0; }
#endif
