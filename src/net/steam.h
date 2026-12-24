#ifndef NX_NET_STEAM_H
#define NX_NET_STEAM_H

#include <stdbool.h>
#include <stdint.h>

#ifdef _WIN32
#define NXN_CDECL __cdecl
#else
#define NXN_CDECL
#endif

#if defined(_WIN32) && defined(__i386__)
#define NXN_THISCALL __attribute__((thiscall))
#else
#define NXN_THISCALL
#endif

struct nx_net;
typedef struct nxn_callback nxn_callback;

__extension__ typedef struct nxn_callback_vtable {
    void (NXN_THISCALL *run_result)(nxn_callback *, void *, bool, uint64_t);
    void (NXN_THISCALL *run)(nxn_callback *, void *);
    int (NXN_THISCALL *size)(nxn_callback *);
} nxn_callback_vtable;

struct nxn_callback {
    const nxn_callback_vtable *vtable;
    uint8_t flags;
    int32_t id;
    struct nx_net *session;
};

#pragma pack(push, 4)
typedef struct nxn_auth_response {
    uint64_t steam_id;
    int32_t result;
    uint64_t owner;
} nxn_auth_response;
#pragma pack(pop)

enum { NXN_VALIDATE_TICKET = 143, NXN_STEAM_IDENTITY_STEAM_ID = 16, NXN_STEAM_BEGIN_OK = 0 };

typedef struct nxn_steam_identity {
    int32_t type;
    int32_t size;
    uint64_t steam_id;
    uint8_t reserved[120];
} nxn_steam_identity;

typedef struct nxn_steam {
    void *user;
    bool (NXN_CDECL *logged_on)(void *);
    uint64_t (NXN_CDECL *get_id)(void *);
    uint32_t (NXN_CDECL *get_ticket)(void *, void *, int, uint32_t *, const nxn_steam_identity *);
    int (NXN_CDECL *begin)(void *, const void *, int, uint64_t);
    void (NXN_CDECL *end)(void *, uint64_t);
    void (NXN_CDECL *cancel)(void *, uint32_t);
    void (NXN_CDECL *register_callback)(nxn_callback *, int);
    void (NXN_CDECL *unregister_callback)(nxn_callback *);
    void (NXN_CDECL *run_callbacks)(void);
} nxn_steam;

void nxn_steam_listen(struct nx_net *n);
void nxn_steam_unlisten(struct nx_net *n);
void nxn_auth_response_received(struct nx_net *n, uint64_t id, int valid);
void nxn_steam_resolve(nxn_steam *steam);
uint64_t nxn_steam_id(const nxn_steam *steam);

#endif
