#include "net_int.h"
#include "net_decode.h"

#include <stdio.h>
#include <string.h>
#include <wchar.h>
#include <direct.h>

static void quiet(void *user, const char *line)
{
    (void)user;
    puts(line);
}

static int listed(nx_net *net)
{
    nx_net_ban row[4];
    int count;
    nx_net_leave(net);
    count = nx_net_host(net, 0x7f000001, 0, "host", "map_a", 1) ? -1 : nx_net_bans(net, row, 4);
    return count == 1 && (row[0].kind != NX_NET_BAN_STEAM || strcmp(row[0].name, "guest")) ? -1 : count;
}

static int bans_in_any_folder(void)
{
    static const wchar_t folder[] = L"\x418\x433\x440\x44b \x30b2", file[] = L"\x418\x433\x440\x44b \x30b2/bans.txt";
    nx_net_config cfg = {0};
    nxn_peer guest;
    int ok;
    cfg.bans_path = "\xd0\x98\xd0\xb3\xd1\x80\xd1\x8b \xe3\x82\xb2/bans.txt";
    cfg.cb.host_log = quiet;
    _wremove(file);
    _wrmdir(folder);
    nx_net *net = nx_net_create(&cfg);
    memset(&guest, 0, sizeof guest);
    guest.steam_id = 777;
    strcpy(guest.name, "guest");
    ok = net && !_wmkdir(folder) && listed(net) == 0;
    if (ok)
        nxn_ban_peer(net, &guest, "test");
    ok = ok && listed(net) == 1 && nx_net_remove_ban(net, 0) && listed(net) == 0;
    nx_net_destroy(net);
    return !_wremove(file) && !_wrmdir(folder) && ok;
}

int main(void)
{
    nx_net_config cfg = {0};
    nx_net *net = nx_net_create(&cfg);
    uint8_t key[NX_NET_KEY_LEN] = {0};
    uint8_t packet[NXN_MIN] = {0x5A, 0x54, NXN_VERSION, NXN_T_ACK};
    nxn_hdr hdr;
    int result;
    nxn_tag(key, packet, NXN_HDR, packet + NXN_HDR);
    result = nxn_parse(key, packet, sizeof packet, &hdr);
    nx_net_destroy(net);
    if (!bans_in_any_folder()) {
        puts("net: bans were not kept in a folder with other letters");
        return 1;
    }
    puts("net: bans are kept in a folder with other letters");
    return result;
}
