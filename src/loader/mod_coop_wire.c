#include "mod_coop_wire.h"
#include "mod_coop.h"

static void label(char out[4], char part, int i)
{
    out[0] = part;
    out[1] = (char)('0' + i);
    out[2] = 0;
}

int nx_coop_messages(nx_net *session, int slot)
{
    static const nx_net_type batch[] = {NX_NET_U16, NX_NET_VEC3, NX_NET_U32};
    char names[NX_NET_FIELDS_MAX][4];
    nx_net_field f[NX_NET_FIELDS_MAX];
    int n = 0;
    f[n++] = (nx_net_field){"count", NX_NET_U8};
    for (int part = 1; part < 3; ++part)
        for (int i = 0; i < NX_NET_PEERS_MAX; ++i, ++n) {
            label(names[n], "ips"[part], i);
            f[n] = (nx_net_field){names[n], batch[part]};
        }
    if (nx_net_define(session, slot, "people", f, n, 0, 0) != PEOPLE)
        return 0;
    n = 0;
    f[n++] = (nx_net_field){"count", NX_NET_U16};
    for (int part = 0; part < 3; ++part)
        for (int i = 0; i < BATCH; ++i, ++n) {
            label(names[n], "ips"[part], i);
            f[n] = (nx_net_field){names[n], batch[part]};
        }
    if (nx_net_define(session, slot, "beasts", f, n, 0, 0) != BEASTS)
        return 0;
    static const nx_net_type intro[] = {NX_NET_F32, NX_NET_U16, NX_NET_STR, NX_NET_VEC3};
    n = 0;
    f[n++] = (nx_net_field){"count", NX_NET_U16};
    for (int part = 0; part < 4; ++part)
        for (int i = 0; i < MEETING; ++i, ++n) {
            label(names[n], "hikp"[part], i);
            f[n] = (nx_net_field){names[n], intro[part]};
        }
    static const nx_net_field ready[] = {{"load", NX_NET_U8}, {"round", NX_NET_U8}};
    static const nx_net_field gone[] = {{"id", NX_NET_U16}, {"round", NX_NET_U8}};
    static const nx_net_field hit[] = {{"damage", NX_NET_F32}, {"id", NX_NET_U16}, {"round", NX_NET_U8}};
    static const nx_net_field ended[] = {{"how", NX_NET_U8}, {"round", NX_NET_U8}};
    static const nx_net_field used[] = {{"at", NX_NET_VEC3}, {"kind", NX_NET_STR}, {"round", NX_NET_U8}};
    static const nx_net_field ride[] = {{"at", NX_NET_VEC3}, {"frame", NX_NET_F32}, {"round", NX_NET_U8}, {"state", NX_NET_U8}};
    return nx_net_define(session, slot, "meet", f, n, 1, 0) == MEET &&
           nx_net_define(session, slot, "ready", ready, 2, 1, 0) == READY &&
           nx_net_define(session, slot, "gone", gone, 2, 1, 0) == GONE &&
           nx_net_define(session, slot, "hit", hit, 3, 1, 0) == HIT &&
           nx_net_define(session, slot, "ended", ended, 2, 1, 0) == ENDED &&
           nx_net_define(session, slot, "use", used, 3, 1, 0) == USE &&
           nx_net_define(session, slot, "ride", ride, 4, 0, 0) == RIDE;
}
