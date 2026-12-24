#include "net_int.h"

#ifdef _WIN32
#include <string.h>
#include <windows.h>

static void resolve(HMODULE dll, const char *name, void *slot)
{
    FARPROC fn = GetProcAddress(dll, name);
    memcpy(slot, &fn, sizeof fn);
}
#endif

void nxn_steam_resolve(nxn_steam *steam)
{
#ifdef _WIN32
    nxn_steam api = {0};
    void *(NXN_CDECL *steam_user)(void);
    HMODULE dll = GetModuleHandleA("steam_api.dll");
    if (!dll)
        return;
    resolve(dll, "SteamAPI_SteamUser_v023", &steam_user);
    resolve(dll, "SteamAPI_ISteamUser_BLoggedOn", &api.logged_on);
    resolve(dll, "SteamAPI_ISteamUser_GetSteamID", &api.get_id);
    resolve(dll, "SteamAPI_ISteamUser_GetAuthSessionTicket", &api.get_ticket);
    resolve(dll, "SteamAPI_ISteamUser_BeginAuthSession", &api.begin);
    resolve(dll, "SteamAPI_ISteamUser_EndAuthSession", &api.end);
    resolve(dll, "SteamAPI_ISteamUser_CancelAuthTicket", &api.cancel);
    resolve(dll, "SteamAPI_RegisterCallback", &api.register_callback);
    resolve(dll, "SteamAPI_UnregisterCallback", &api.unregister_callback);
    resolve(dll, "SteamAPI_RunCallbacks", &api.run_callbacks);
    if (api.register_callback && api.unregister_callback && api.run_callbacks &&
        steam_user && api.logged_on && api.get_id && api.get_ticket && api.begin && api.end && api.cancel) {
        api.user = steam_user();
        *steam = api;
    }
#else
    (void)steam;
#endif
}

uint64_t nxn_steam_id(const nxn_steam *steam)
{
    return steam->user && steam->logged_on(steam->user) ? steam->get_id(steam->user) : 0;
}

typedef char auth_layout[(sizeof(nxn_auth_response) == 20 && offsetof(nxn_auth_response, result) == 8 &&
                          offsetof(nxn_auth_response, owner) == 12) ? 1 : -1];
#ifdef _WIN32
typedef char callback_layout[(offsetof(nxn_callback, flags) == 4 && offsetof(nxn_callback, id) == 8 &&
                              offsetof(nxn_callback, session) == 12) ? 1 : -1];
#endif

__extension__ static void NXN_THISCALL run_result(nxn_callback *cb, void *data, bool failed, uint64_t call)
{
    nxn_auth_response response;
    (void)call;
    if (!data)
        return;
    memcpy(&response, data, sizeof response);
    nxn_auth_response_received(cb->session, response.steam_id, !failed && response.result == 0 && response.owner != 0);
}

__extension__ static void NXN_THISCALL run(nxn_callback *cb, void *data)
{
    run_result(cb, data, false, 0);
}

__extension__ static int NXN_THISCALL callback_size(nxn_callback *cb)
{
    (void)cb;
    return sizeof(nxn_auth_response);
}

void nxn_steam_listen(nx_net *n)
{
    static const nxn_callback_vtable table = {run_result, run, callback_size};
    if (n->steam.user && n->steam.register_callback && n->steam.unregister_callback && n->steam.run_callbacks) {
        n->callback = (nxn_callback){&table, 0, NXN_VALIDATE_TICKET, n};
        n->steam.register_callback(&n->callback, NXN_VALIDATE_TICKET);
    }
}

void nxn_steam_unlisten(nx_net *n)
{
    if (n->callback.session) {
        n->steam.unregister_callback(&n->callback);
        memset(&n->callback, 0, sizeof n->callback);
    }
}
