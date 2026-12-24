#include "net_decode.h"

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
    return result;
}
