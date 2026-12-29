#include "../../src/online/nx_online.h"
#include "nx_net.h"

#include <stdlib.h>
#include <string.h>
#include <windows.h>

const char *play_host(const char *listen, const char *share, unsigned port);
int play_code(char out[65]);
int play_join(const char *code, int direct);

static nx_online_view view;

static void steam_of_the_game(void)
{
    HMODULE orig = getenv("PRETEND_STEAM") ? LoadLibraryA("wsteam_orig.dll") : NULL;
    FARPROC start = orig ? GetProcAddress(orig, "steamStart") : NULL;
    if (start)
        ((int(__cdecl *)(void))(void (*)(void))start)();
}

const char *play_host(const char *listen, const char *share, unsigned port)
{
    (void)listen;
    (void)share;
    (void)port;
    steam_of_the_game();
    if (!nx_online_host(0, 0))
        return "no session";
    for (int i = 0; i < 4500; ++i, Sleep(20)) {
        nx_online_poll(nx_net_now_ms());
        nx_online_look(&view);
        if (view.step == NX_ONLINE_FAILED)
            return nx_online_line();
        if (view.step == NX_ONLINE_WAITING)
            return NULL;
    }
    return "no code after 90 s";
}

int play_code(char out[65])
{
    strcpy(out, view.code);
    return 1;
}

int play_join(const char *code, int direct)
{
    steam_of_the_game();
    return nx_online_join(code, direct);
}
