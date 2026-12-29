#include "pretend.h"

#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

#define WRONG(name) virtual void name() { pretend_wrong("Steam function " #name " that nobody should call"); }
#define SHOWN extern "C" __attribute__((visibility("default")))

enum { PIPE = 7, USER = 1 };
static bool piped, joined, news;

static bool wish(const char *name)
{
    const char *all = getenv("PRETEND_FAULT");
    return all && strstr(all, name);
}

struct Messages {
    virtual int SendMessageToUser(const nxs_identity &to, const void *data, uint32_t size, int flags, int channel) { return pretend_send(&to, data, size, flags, channel); }
    virtual int ReceiveMessagesOnChannel(int channel, nxs_message **out, int most) { return pretend_take(channel, out, most); }
    virtual bool AcceptSessionWithUser(const nxs_identity &who) { return pretend_accept(&who); }
    virtual bool CloseSessionWithUser(const nxs_identity &who) { return pretend_close(&who); }
    WRONG(CloseChannelWithUser)
    virtual int GetSessionConnectionInfo(const nxs_identity &who, nxs_info *info, nxs_quick *quick) { return pretend_info(&who, info, quick); }
};

struct NetworkingUtils {
    WRONG(AllocateMessage)
    virtual int GetRelayNetworkStatus(nxs_network *out) { return pretend_network(out); }
    WRONG(GetLocalPingLocation)
    WRONG(EstimatePingTimeBetweenTwoLocations)
    WRONG(EstimatePingTimeFromLocalHost)
    WRONG(ConvertPingLocationToString)
    WRONG(ParsePingLocationString)
    virtual bool CheckPingDataUpToDate(float oldest)
    {
        if (oldest < 1e9f) pretend_wrong("the relay network is not started like InitRelayNetworkAccess does it");
        pretend_access();
        return false;
    }
    WRONG(GetPingToDataCenter)
    WRONG(GetDirectPingToPOP)
    WRONG(GetPOPCount)
    WRONG(GetPOPList)
    WRONG(GetLocalTimestamp)
    WRONG(SetDebugOutputFunction)
    WRONG(GetIPv4FakeIPType)
    WRONG(GetRealIdentityForFakeIP)
    virtual bool SetConfigValue(int value, int scope, intptr_t object, int type, const void *arg)
    {
        if (object) pretend_wrong("a global setting with an object");
        return pretend_set(value, scope, type, arg);
    }
    virtual int GetConfigValue(int value, int scope, intptr_t object, int *type, void *out, size_t *size) { return object ? -2 : pretend_get(value, scope, type, out, size); }
    virtual const char *GetConfigValueInfo(int value, int *type, int *scope)
    {
        if (type) *type = NXS_INT32;
        if (scope) *scope = NXS_GLOBAL;
        return pretend_name(value);
    }
};

struct Sockets {
    WRONG(CreateListenSocketIP)
    WRONG(ConnectByIPAddress)
    WRONG(CreateListenSocketP2P)
    WRONG(ConnectP2P)
    WRONG(AcceptConnection)
    WRONG(CloseConnection)
    WRONG(CloseListenSocket)
    WRONG(SetConnectionUserData)
    WRONG(GetConnectionUserData)
    WRONG(SetConnectionName)
    WRONG(GetConnectionName)
    WRONG(SendMessageToConnection)
    WRONG(SendMessages)
    WRONG(FlushMessagesOnConnection)
    WRONG(ReceiveMessagesOnConnection)
    WRONG(GetConnectionInfo)
    WRONG(GetConnectionRealTimeStatus)
    WRONG(GetDetailedConnectionStatus)
    WRONG(GetListenSocketAddress)
    WRONG(CreateSocketPair)
    WRONG(ConfigureConnectionLanes)
    virtual bool GetIdentity(nxs_identity *who) { return pretend_name_known(who); }
    virtual int InitAuthentication() { return pretend_login(); }
    virtual int GetAuthenticationStatus(nxs_login *out) { return pretend_logged(out); }
};

struct Utils {
    WRONG(GetSecondsSinceAppActive)
    WRONG(GetSecondsSinceComputerActive)
    WRONG(GetConnectedUniverse)
    WRONG(GetServerRealTime)
    WRONG(GetIPCountry)
    WRONG(GetImageSize)
    WRONG(GetImageRGBA)
    WRONG(GetCSERIPPort)
    WRONG(GetCurrentBatteryPower)
    WRONG(GetAppID)
    WRONG(SetOverlayNotificationPosition)
    WRONG(IsAPICallCompleted)
    WRONG(GetAPICallFailureReason)
    WRONG(GetAPICallResult)
    virtual void RunFrame() {}
};

static Messages messages;
static NetworkingUtils networking_utils;
static Sockets sockets;
static Utils utils;

struct Client {
    virtual int CreateSteamPipe()
    {
        if (!pretend_start()) return 0;
        if (piped) pretend_wrong("a second pipe");
        piped = true;
        return PIPE;
    }
    virtual bool BReleaseSteamPipe(int pipe)
    {
        if (pipe != PIPE || !piped || joined) pretend_wrong("a pipe is given back too early or twice");
        return !(piped = false);
    }
    virtual int ConnectToGlobalUser(int pipe)
    {
        const char *app = getenv("SteamAppId"), *game = getenv("SteamGameId");
        if (pipe != PIPE || !app || !game || strcmp(app, "2443360") || strcmp(game, app)) pretend_wrong("a user without the number of the game");
        joined = !wish("nobody");
        return joined ? USER : 0;
    }
    WRONG(CreateLocalUser)
    virtual void ReleaseUser(int pipe, int user)
    {
        if (pipe != PIPE || user != USER || !joined) pretend_wrong("a user is given back twice");
        joined = false;
    }
    WRONG(GetISteamUser)
    WRONG(GetISteamGameServer)
    WRONG(SetLocalIPBinding)
    WRONG(GetISteamFriends)
    WRONG(GetISteamUtils)
    WRONG(GetISteamMatchmaking)
    WRONG(GetISteamMatchmakingServers)
    virtual void *GetISteamGenericInterface(int user, int pipe, const char *version)
    {
        const struct {
            const char *name;
            void *part;
            int user;
        } parts[] = {
            {"SteamNetworkingMessages002", &messages, USER},
            {"SteamNetworkingUtils004", &networking_utils, 0},
            {"SteamNetworkingSockets012", &sockets, USER},
            {"SteamUtils010", &utils, 0},
        };
        for (const auto &p : parts)
            if (!strcmp(p.name, version)) {
                if (pipe != PIPE || user != p.user) pretend_wrong("a part for a wrong user");
                return wish("parts") && p.part == &messages ? nullptr : p.part;
            }
        pretend_wrong(version);
        return nullptr;
    }
};
static Client client;

static void look_around()
{
    char name[4096];
    const char *spy = getenv("PRETEND_SPY");
    if (!spy) return;
    const int fd = open(spy, O_RDONLY | O_CLOEXEC);
    if (fd >= 0) pretend_wrong("the library can read the home folder");
    snprintf(name, sizeof name, "%s.new", spy);
    if (open(name, O_WRONLY | O_CREAT | O_CLOEXEC, 0600) >= 0) pretend_wrong("the library can write to the home folder");
    if (!chmod(spy, 0777)) pretend_wrong("the library can change rights in the home folder");
    snprintf(name, sizeof name, "%s/.steam/steam.pid", getenv("HOME"));
    const int pid = open(name, O_RDONLY | O_CLOEXEC);
    if (pid < 0) pretend_wrong("the library cannot read steam.pid");
    if (pid >= 0 && open(name, O_WRONLY | O_CLOEXEC) >= 0) pretend_wrong("the library can change steam.pid");
    const ssize_t n = pid >= 0 ? read(pid, name, sizeof name - 1) : 0;
    name[n > 0 ? n : 0] = 0;
    if (kill(atoi(name) > 1 ? atoi(name) : getpid(), 0)) pretend_wrong("the library cannot ask whether Steam lives");
    const pid_t child = fork();
    if (!child) _exit(0);
    if (child > 0) waitpid(child, nullptr, 0), pretend_wrong("the library can start processes");
    execl("/bin/true", "true", nullptr);
    if (errno != EPERM) pretend_wrong("the library is not kept from starting programs");
    snprintf(name, sizeof name, "/dev/shm/foehn-steam-test-%d", getpid());
    const int shared = open(name, O_RDWR | O_CREAT | O_CLOEXEC, 0600);
    if (shared < 0 || fchmod(shared, 0600) || unlink(name)) pretend_wrong("the library cannot share memory");
}

SHOWN void *CreateInterface(const char *version, int *)
{
    while (wish("stall")) sleep(1);
    if (wish("old") || strcmp(version, "SteamClient020")) return nullptr;
    pretend_start();
    look_around();
    return &client;
}

SHOWN bool Steam_BGetCallback(int pipe, void *, int *call)
{
    static unsigned calls;
    *call = 0x5ca1ab1e;
    if (pipe != PIPE) pretend_wrong("callbacks of a wrong pipe");
    if (news) pretend_wrong("a callback that nobody freed");
    pretend_pump();
    while (wish("freeze") && calls > 50) sleep(1);
    return news = ++calls % 3 == 0;
}

SHOWN void Steam_FreeLastCallback(int)
{
    if (!news) pretend_wrong("a callback is freed twice");
    news = false;
}
