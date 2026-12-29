#include "../../src/net/nx_steam.h"
#include "../../src/net/steam_types.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>

#define FIRST UINT64_C(76561198000000001)
#define CHECK(what) ((what) ? (void)0 : (printf("%s:%d: %s (%s)\n", __FILE__, __LINE__, #what, nx_steam_why()), exit(1)))
#define SAME(what, number) typedef char same_##number[(what) == (number) ? 1 : -1]
#define AT(type, field, at) (offsetof(type, field) == (at))

typedef char valve_identity[sizeof(nxs_identity) == 136 && AT(nxs_identity, size, 4) && AT(nxs_identity, u, 8) ? 1 : -1];
typedef char valve_address[sizeof(nxs_address) == 18 && AT(nxs_address, port, 16) ? 1 : -1];
typedef char valve_info[sizeof(nxs_info) == 696 && AT(nxs_info, user, 136) && AT(nxs_info, listen, 144) &&
                                AT(nxs_info, address, 148) && AT(nxs_info, place, 168) && AT(nxs_info, relay, 172) &&
                                AT(nxs_info, state, 176) && AT(nxs_info, end, 180) && AT(nxs_info, end_text, 184) &&
                                AT(nxs_info, text, 312) && AT(nxs_info, flags, 440) ? 1 : -1];
typedef char valve_quick[sizeof(nxs_quick) == 120 && AT(nxs_quick, ping, 4) && AT(nxs_quick, rates, 8) &&
                                 AT(nxs_quick, numbers, 32) && AT(nxs_quick, queue, 48) && AT(nxs_quick, jitter, 56) ? 1 : -1];
typedef char valve_message[sizeof(nxs_message) == 208 && AT(nxs_message, size, 4) && AT(nxs_message, connection, 8) &&
                                   AT(nxs_message, who, 12) && AT(nxs_message, user, 152) && AT(nxs_message, received, 160) &&
                                   AT(nxs_message, number, 168) && AT(nxs_message, free_data, 176) &&
                                   AT(nxs_message, release, 180) && AT(nxs_message, box, 184) && AT(nxs_message, flags, 188) &&
                                   AT(nxs_message, mine, 192) && AT(nxs_message, lane, 200) ? 1 : -1];
SAME(NXS_ID_STEAM, 16);
SAME(NXS_ICE, 104);
SAME(NXS_RECEIVE_BYTES, 47);
SAME(NXS_RECEIVE_MESSAGES, 48);
SAME(NXS_RECEIVE_LONGEST, 49);
SAME(NXS_SEND_FLAGS, 37);
SAME(NXS_CONNECTED, 3);
SAME(NXS_NETWORK_READY, 100);
typedef char valve_small[NXS_GLOBAL == 1 && NXS_INT32 == 1 && NXS_CONNECTING == 1 && NXS_FINDING_ROUTE == 2 &&
                                 NXS_NETWORK_FAILED == -101 && NXS_NETWORK_CANNOT == -102 ? 1 : -1];

static const nx_steam *steam;

static int look_for(int state, int ms)
{
    uint64_t self = 0;
    int is = -1;
    for (; ms > 0; ms -= 10, Sleep(10)) {
        nx_steam_tick();
        is = steam->look(&self);
        if (is == state)
            return is != NX_STEAM_READY || self >> 32 == 0x01100001;
    }
    return 0;
}

static int told(const char *what)
{
    char line[100];
    int found = 0;
    while (nx_steam_news(line, sizeof line)) {
        printf("%s\n", line);
        CHECK(!strstr(line, "7656119") && !strstr(line, "203.0."));
        found |= !strcmp(line, what);
    }
    return found;
}

static int play(int host, uint64_t other)
{
    uint8_t data[NX_STEAM_LONGEST], got[NX_STEAM_LONGEST];
    uint64_t from;
    int count = 0, big = 0, opens = 0, ping, sent = 0;
    memset(data, 7, sizeof data);
    CHECK(look_for(NX_STEAM_READY, 5000));
    if (steam->about(other, &ping) == NX_STEAM_NOBODY)
        CHECK(ping == -1);
    CHECK(!steam->send(other, NX_STEAM_PLAY, data, 0) && !steam->send(other, NX_STEAM_PLAY, data, NX_STEAM_LONGEST + 1));
    CHECK(!steam->send(other & 0xffffffff, NX_STEAM_PLAY, data, 5));
    CHECK(steam->take(NX_STEAM_PLAY, &from, got, sizeof got) == -1);
    for (int i = 0; i < 100; i++)
        sent += steam->send(other, NX_STEAM_OPEN, data, 60);
    CHECK(sent <= 1);
    CHECK(told("Steam: relays 100, settings 100, any relay 100"));
    for (int i = 0; steam->about(other, &ping) != NX_STEAM_HIDDEN; i++, Sleep(10)) {
        CHECK(i < 1000);
        nx_steam_tick();
        steam->send(other, NX_STEAM_OPEN, data, 60);
    }
    CHECK(told("Steam: session 3, end 0, flags 16"));
    for (int i = 0; i < 600; i++) {
        long len;
        nx_steam_tick();
        if (i % 20 == 0)
            steam->send(other, NX_STEAM_OPEN, data, 60);
        if (steam->about(other, &ping) == NX_STEAM_HIDDEN)
            steam->send(other, NX_STEAM_PLAY, data, i % 2 ? NX_STEAM_LONGEST : 3);
        while ((len = steam->take(NX_STEAM_PLAY, &from, got, sizeof got)) >= 0) {
            CHECK(from == other && (len == 3 || len == NX_STEAM_LONGEST) && !memcmp(got, data, (size_t)len));
            count++;
            big += len != 3;
        }
        while ((len = steam->take(NX_STEAM_OPEN, &from, got, sizeof got)) >= 0) {
            CHECK(len == 60 && from == other);
            opens++;
        }
        Sleep(5);
    }
    printf("%s: %d datagrams, %d of the longest, %d on the other box\n", host ? "host" : "guest", count, big, opens);
    CHECK(count > 200 && big > 100 && opens > 5);
    CHECK(steam->about(other, &ping) == NX_STEAM_HIDDEN && ping == 41);
    if (host) {
        Sleep(500);
        steam->drop(other);
        CHECK(steam->about(other, &ping) == NX_STEAM_NOBODY);
    }
    Sleep(1000);
    return 0;
}

static DWORD WINAPI elsewhere(LPVOID arg)
{
    uint64_t self;
    *(int *)arg = steam->look(&self);
    return 0;
}

int main(int argc, char **argv)
{
    uint64_t self = 0;
    const char *how = argc > 1 ? argv[1] : "";
    setvbuf(stdout, NULL, _IONBF, 0);
    CHECK(!nx_steam_get() && !strcmp(nx_steam_why(), "There is no Steam in this game."));
    HMODULE orig = LoadLibraryA("steam_orig.dll");
    FARPROC start = orig ? GetProcAddress(orig, "steamStart") : NULL;
    CHECK(start);
    int up = ((int(__cdecl *)(void))(void (*)(void))start)();
    steam = nx_steam_get();
    CHECK(steam && steam == nx_steam_get());
    if (!strcmp(how, "none")) {
        CHECK(!up && steam->look(&self) == NX_STEAM_OFF && !self && !strcmp(nx_steam_why(), "Steam is not running."));
        CHECK(!steam->send(FIRST, 0, "abc", 3));
        nx_steam_tick();
        steam->drop(FIRST);
        return 0;
    }
    CHECK(up);
    if (!strcmp(how, "refused")) {
        CHECK(look_for(NX_STEAM_OFF, 20));
        CHECK(!strcmp(nx_steam_why(), "Steam does not let us hide addresses, so it is not used."));
        CHECK(!steam->send(FIRST, 0, "abc", 3) && steam->take(0, &self, &self, sizeof self) == -1);
        Sleep(300);
        CHECK(steam->look(&self) == NX_STEAM_OFF);
        return 0;
    }
    if (!strcmp(how, "never")) {
        CHECK(!look_for(NX_STEAM_READY, 1500) && steam->look(&self) == NX_STEAM_WARMING && !self);
        return 0;
    }
    if (!strcmp(how, "ends")) {
        const char *pid = getenv("PRETEND_PID");
        CHECK(pid && look_for(NX_STEAM_READY, 4000));
        CHECK(MoveFileA(pid, "gone.pid") && look_for(NX_STEAM_OFF, 100) && !strcmp(nx_steam_why(), NX_STEAM_CLOSED));
        CHECK(MoveFileA("gone.pid", pid) && !look_for(NX_STEAM_READY, 500));
        return 0;
    }
    if (!strcmp(how, "cannot")) {
        CHECK(!look_for(NX_STEAM_OFF, 3000) && !strcmp(nx_steam_why(), "Steam does not reach its relays."));
        CHECK(look_for(NX_STEAM_OFF, 4000) && told("Steam: relays -102, settings 3, any relay -10"));
        return 0;
    }
    if (!strcmp(how, "late")) {
        int is = -1;
        CHECK(!look_for(NX_STEAM_READY, 1000) && look_for(NX_STEAM_READY, 4000) && !strcmp(nx_steam_why(), "Steam is ready."));
        HANDLE t = CreateThread(NULL, 0, elsewhere, &is, 0, NULL);
        CHECK(t && !WaitForSingleObject(t, 5000) && is == NX_STEAM_READY);
        return 0;
    }
    if (!strcmp(how, "seen")) {
        int ping, is = 0;
        CHECK(look_for(NX_STEAM_READY, 5000));
        for (int i = 0; i < 300 && is != NX_STEAM_SEEN; i++, Sleep(10)) {
            steam->send(FIRST + (argc > 2), NX_STEAM_OPEN, "abc", 3);
            is = steam->about(FIRST + (argc > 2), &ping);
        }
        CHECK(is == NX_STEAM_SEEN && steam->look(&self) == NX_STEAM_OFF && !steam->send(FIRST, 0, "abc", 3));
        Sleep(500);
        return 0;
    }
    return play(!strcmp(how, "host"), !strcmp(how, "host") ? FIRST + 1 : FIRST);
}
