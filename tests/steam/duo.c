#define NX_LUAU_NET_NAMESPACED
#include "../../src/loader/nx_state.h"
#include "../../src/online/nx_online.h"
#include "nx_net.h"

#include <stdlib.h>
#include <string.h>
#include <windows.h>

const char *duo_host(const char *listen, const char *share, unsigned port);
int duo_code(char out[65]);
int duo_join(const char *code, int direct);

static const uint8_t key[16] = "two real games", nonce[16] = "one real guest";
static uint32_t ip;
static uint16_t port;

static DWORD WINAPI knock(LPVOID net)
{
    static const uint8_t data[60] = "NXOP";
    for (int i = 0; i < 240; ++i, Sleep(250))
        nx_net_send_small(net, ip, port, data, sizeof data);
    return 0;
}

static const nx_steam *steam_of_the_game(void)
{
    HMODULE orig = LoadLibraryA("wsteam_orig.dll");
    FARPROC init = orig ? GetProcAddress(orig, "steamStart") : NULL;
    if (init)
        ((int(__cdecl *)(void))(void (*)(void))init)();
    return nx_steam_get();
}

static nx_net *start(void)
{
    const nx_steam *steam = steam_of_the_game();
    nx_net *net = nx_session_net();
    uint64_t self = 0;
    for (int i = 0; steam && steam->look(&self) != NX_STEAM_READY && i < 1000; ++i, Sleep(10))
        nx_steam_tick();
    nx_log("steam duo: %s", nx_steam_why());
    if (!self || !net)
        return NULL;
    nx_online_warm();
    nx_net_direct(net, 0);
    nx_net_steam(net, steam);
    return net;
}

static int line(nx_net *net)
{
    nx_net_line l = {.way = NX_NET_STEAM, .number = 1, .steam = _strtoui64(getenv("DUO_OTHER"), NULL, 10)};
    memcpy(l.nonce, nonce, sizeof nonce);
    return nx_net_line_add(net, &l, nx_net_now_ms(), &ip, &port) && CloseHandle(CreateThread(NULL, 0, knock, net, 0, NULL));
}

const char *duo_host(const char *listen, const char *share, unsigned at)
{
    nx_net *net = start();
    (void)listen;
    (void)share;
    (void)at;
    return !net ? nx_steam_why() : !nx_session_open(key, 0, 0, 0) ? "no session" : !line(net) ? "no line" : NULL;
}

int duo_code(char out[65])
{
    strcpy(out, "steam");
    return 1;
}

int duo_join(const char *code, int direct)
{
    nx_net *net = start();
    (void)code;
    (void)direct;
    return net && !nx_net_prepare(net, 0, 0, key, nonce, nx_net_now_ms()) && line(net) &&
           nx_session_enter((nx_place){ip, port}, key);
}
