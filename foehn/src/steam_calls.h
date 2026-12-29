#pragma once
#include "../../src/net/steam_types.h"

enum : uint64_t { STEAM_PERSON = 0x01100001 };

struct SteamClient {
	virtual int open_pipe() = 0;
	virtual bool close_pipe(int pipe) = 0;
	virtual int join_user(int pipe) = 0;
	virtual void gap3() = 0;
	virtual void leave_user(int pipe, int user) = 0;
	virtual void gap5() = 0;
	virtual void gap6() = 0;
	virtual void gap7() = 0;
	virtual void gap8() = 0;
	virtual void gap9() = 0;
	virtual void gap10() = 0;
	virtual void gap11() = 0;
	virtual void *part(int user, int pipe, const char *version) = 0;
};

struct SteamUtils {
	virtual void gap0() = 0;
	virtual void gap1() = 0;
	virtual void gap2() = 0;
	virtual void gap3() = 0;
	virtual void gap4() = 0;
	virtual void gap5() = 0;
	virtual void gap6() = 0;
	virtual void gap7() = 0;
	virtual void gap8() = 0;
	virtual void gap9() = 0;
	virtual void gap10() = 0;
	virtual void gap11() = 0;
	virtual void gap12() = 0;
	virtual void gap13() = 0;
	virtual void run_frame() = 0;
};

struct SteamNetwork {
	virtual void gap0() = 0;
	virtual int relays(nxs_network *details) = 0;
	virtual void gap2() = 0;
	virtual void gap3() = 0;
	virtual void gap4() = 0;
	virtual void gap5() = 0;
	virtual void gap6() = 0;
	virtual bool measure(float oldest) = 0;
	virtual void gap8() = 0;
	virtual void gap9() = 0;
	virtual void gap10() = 0;
	virtual void gap11() = 0;
	virtual void gap12() = 0;
	virtual void gap13() = 0;
	virtual void gap14() = 0;
	virtual void gap15() = 0;
	virtual bool set(int value, int scope, intptr_t object, int type, const void *what) = 0;
	virtual int get(int value, int scope, intptr_t object, int *type, void *what, size_t *size) = 0;
	virtual const char *describe(int value, int *type, int *scope) = 0;
};

struct SteamMessages {
	virtual int send(const nxs_identity &to, const void *data, uint32_t size, int flags, int box) = 0;
	virtual int take(int box, nxs_message **out, int most) = 0;
	virtual bool accept(const nxs_identity &who) = 0;
	virtual bool close(const nxs_identity &who) = 0;
	virtual bool close_box(const nxs_identity &who, int box) = 0;
	virtual int look(const nxs_identity &who, nxs_info *info, nxs_quick *quick) = 0;
};

struct SteamSockets {
	virtual void gap0() = 0;
	virtual void gap1() = 0;
	virtual void gap2() = 0;
	virtual void gap3() = 0;
	virtual void gap4() = 0;
	virtual void gap5() = 0;
	virtual void gap6() = 0;
	virtual void gap7() = 0;
	virtual void gap8() = 0;
	virtual void gap9() = 0;
	virtual void gap10() = 0;
	virtual void gap11() = 0;
	virtual void gap12() = 0;
	virtual void gap13() = 0;
	virtual void gap14() = 0;
	virtual void gap15() = 0;
	virtual void gap16() = 0;
	virtual void gap17() = 0;
	virtual void gap18() = 0;
	virtual void gap19() = 0;
	virtual void gap20() = 0;
	virtual bool own(nxs_identity *id) = 0;
	virtual int sign_in() = 0;
	virtual int signed_in(nxs_login *details) = 0;
};

struct SteamNews {
	int user, kind;
	void *data;
	int size;
};
