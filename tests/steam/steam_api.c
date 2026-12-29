#include "../../src/net/steam.h"
#include "pretend.h"

#include <stdlib.h>
#include <string.h>
#include <windows.h>

enum { USER, MESSAGES, UTILS, SOCKETS, INTERFACES, TICKET = 64, ANSWERS = 16 };

static int parts[INTERFACES], started;
static nxn_callback *listener;
static uint32_t tickets;
static uint64_t answers[ANSWERS];
static int nanswers;

static int right(const void *self, int part)
{
    if (self == &parts[part])
        return 1;
    pretend_wrong("a call with a wrong interface");
    return 0;
}

static void *part(int which) { return started ? &parts[which] : NULL; }

bool __cdecl SteamAPI_Init(void)
{
    started = pretend_start();
    return started != 0;
}

void __cdecl SteamAPI_Shutdown(void) {}

bool __cdecl SteamAPI_IsSteamRunning(void)
{
    const char *pid = getenv("PRETEND_PID");
    if (!pid || GetFileAttributesA(pid) != INVALID_FILE_ATTRIBUTES)
        return true;
    if (started)
        pretend_end();
    return false;
}

void __cdecl SteamAPI_RunCallbacks(void)
{
    if (!started)
        return;
    pretend_pump();
    while (nanswers && listener) {
        nxn_auth_response got = {0};
        got.steam_id = got.owner = answers[--nanswers];
        listener->vtable->run(listener, &got);
    }
}

void __cdecl SteamAPI_RegisterCallback(nxn_callback *cb, int id)
{
    if (id != NXN_VALIDATE_TICKET)
        pretend_wrong("a callback that nobody expected");
    listener = cb;
}

void __cdecl SteamAPI_UnregisterCallback(nxn_callback *cb)
{
    if (listener == cb)
        listener = NULL;
}

void *__cdecl SteamAPI_SteamUser_v023(void) { return part(USER); }

bool __cdecl SteamAPI_ISteamUser_BLoggedOn(void *self) { return right(self, USER) && !pretend_fault("offline"); }

uint64_t __cdecl SteamAPI_ISteamUser_GetSteamID(void *self) { return right(self, USER) ? pretend_self() : 0; }

uint32_t __cdecl SteamAPI_ISteamUser_GetAuthSessionTicket(void *self, void *out, int room, uint32_t *len,
                                                          const nxn_steam_identity *who)
{
    uint64_t id = pretend_self();
    if (!right(self, USER) || room < TICKET || !who || who->type != NXS_ID_STEAM)
        return 0;
    memset(out, 0x5a, TICKET);
    memcpy(out, &id, sizeof id);
    memcpy((uint8_t *)out + 8, &who->steam_id, 8);
    *len = TICKET;
    return ++tickets;
}

int __cdecl SteamAPI_ISteamUser_BeginAuthSession(void *self, const void *ticket, int len, uint64_t id)
{
    uint64_t who[2];
    if (!right(self, USER) || len != TICKET || nanswers == ANSWERS)
        return 1;
    memcpy(who, ticket, sizeof who);
    if (who[0] != id || who[1] != pretend_self())
        return 1;
    answers[nanswers++] = id;
    return 0;
}

void __cdecl SteamAPI_ISteamUser_EndAuthSession(void *self, uint64_t id)
{
    (void)id;
    right(self, USER);
}

void __cdecl SteamAPI_ISteamUser_CancelAuthTicket(void *self, uint32_t ticket)
{
    if (right(self, USER) && (!ticket || ticket > tickets))
        pretend_wrong("a ticket that does not exist");
}

void *__cdecl SteamAPI_SteamNetworkingMessages_SteamAPI_v002(void) { return part(MESSAGES); }

int __cdecl SteamAPI_ISteamNetworkingMessages_SendMessageToUser(void *self, const nxs_identity *to, const void *data,
                                                                uint32_t size, int flags, int channel)
{
    return right(self, MESSAGES) ? pretend_send(to, data, size, flags, channel) : 8;
}

int __cdecl SteamAPI_ISteamNetworkingMessages_ReceiveMessagesOnChannel(void *self, int channel, nxs_message **out, int most)
{
    return right(self, MESSAGES) ? pretend_take(channel, out, most) : 0;
}

bool __cdecl SteamAPI_ISteamNetworkingMessages_AcceptSessionWithUser(void *self, const nxs_identity *who)
{
    return right(self, MESSAGES) && pretend_accept(who);
}

bool __cdecl SteamAPI_ISteamNetworkingMessages_CloseSessionWithUser(void *self, const nxs_identity *who)
{
    return right(self, MESSAGES) && pretend_close(who);
}

int __cdecl SteamAPI_ISteamNetworkingMessages_GetSessionConnectionInfo(void *self, const nxs_identity *who, nxs_info *info,
                                                                       nxs_quick *quick)
{
    return right(self, MESSAGES) ? pretend_info(who, info, quick) : 0;
}

void *__cdecl SteamAPI_SteamNetworkingUtils_SteamAPI_v004(void) { return part(UTILS); }

void __cdecl SteamAPI_ISteamNetworkingUtils_InitRelayNetworkAccess(void *self)
{
    if (right(self, UTILS))
        pretend_access();
}

int __cdecl SteamAPI_ISteamNetworkingUtils_GetRelayNetworkStatus(void *self, void *details)
{
    return right(self, UTILS) ? pretend_network(details) : 0;
}

bool __cdecl SteamAPI_ISteamNetworkingUtils_SetConfigValue(void *self, int value, int scope, intptr_t object, int type,
                                                           const void *arg)
{
    if (object)
        pretend_wrong("a global setting with an object");
    return right(self, UTILS) && pretend_set(value, scope, type, arg);
}

int __cdecl SteamAPI_ISteamNetworkingUtils_GetConfigValue(void *self, int value, int scope, intptr_t object, int *type,
                                                          void *out, size_t *size)
{
    return object || !right(self, UTILS) ? -2 : pretend_get(value, scope, type, out, size);
}

const char *__cdecl SteamAPI_ISteamNetworkingUtils_GetConfigValueInfo(void *self, int value, int *type, int *scope)
{
    if (type)
        *type = NXS_INT32;
    if (scope)
        *scope = NXS_GLOBAL;
    return right(self, UTILS) ? pretend_name(value) : NULL;
}

void *__cdecl SteamAPI_SteamNetworkingSockets_SteamAPI_v012(void) { return part(SOCKETS); }

bool __cdecl SteamAPI_ISteamNetworkingSockets_GetIdentity(void *self, nxs_identity *who)
{
    return right(self, SOCKETS) && pretend_name_known(who);
}

int __cdecl SteamAPI_ISteamNetworkingSockets_InitAuthentication(void *self)
{
    return right(self, SOCKETS) ? pretend_login() : 0;
}

int __cdecl SteamAPI_ISteamNetworkingSockets_GetAuthenticationStatus(void *self, void *details)
{
    return right(self, SOCKETS) ? pretend_logged(details) : 0;
}
