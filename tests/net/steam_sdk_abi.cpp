#include <stddef.h>
#include <isteamuser.h>
#include <steamnetworkingtypes.h>

#include "steam.h"

static_assert(ValidateAuthTicketResponse_t::k_iCallback == int(NXN_VALIDATE_TICKET));
static_assert(sizeof(nxn_auth_response) == sizeof(ValidateAuthTicketResponse_t));
static_assert(alignof(nxn_auth_response) == alignof(ValidateAuthTicketResponse_t));
static_assert(offsetof(nxn_auth_response, steam_id) == offsetof(ValidateAuthTicketResponse_t, m_SteamID));
static_assert(offsetof(nxn_auth_response, result) == offsetof(ValidateAuthTicketResponse_t, m_eAuthSessionResponse));
static_assert(offsetof(nxn_auth_response, owner) == offsetof(ValidateAuthTicketResponse_t, m_OwnerSteamID));
static_assert(sizeof(nxn_steam_identity) == sizeof(SteamNetworkingIdentity));
static_assert(offsetof(nxn_steam_identity, size) == offsetof(SteamNetworkingIdentity, m_cbSize));
static_assert(offsetof(nxn_callback, session) == sizeof(CCallbackBase));

void sdk_dispatch(CCallbackBase *cb, void *data)
{
    cb->Run(data);
    cb->Run(data, false, 0);
    cb->GetCallbackSizeBytes();
}
