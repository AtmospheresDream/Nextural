#pragma once
#include <errno.h>
#include <fcntl.h>
#include <linux/audit.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <stddef.h>
#include <stdint.h>
#include <sys/ioctl.h>
#include <sys/socket.h>

struct Calls {
	enum : unsigned { YES = SECCOMP_RET_ALLOW, NO = SECCOMP_RET_ERRNO | EPERM, MISSING = SECCOMP_RET_ERRNO | ENOSYS };
	enum { FIRST_UNKNOWN = 452 };
	sock_filter code[512];
	unsigned short n = 0;

	Calls(unsigned machine, unsigned others)
	{
		load(offsetof(seccomp_data, arch));
		code[n++] = BPF_JUMP(BPF_JMP | BPF_K | BPF_JEQ, machine, 1, 0);
		answer(others);
		load_call();
	}
	void load(size_t at) { code[n++] = BPF_STMT(BPF_LD | BPF_W | BPF_ABS, (unsigned)at); }
	void load_call() { load(offsetof(seccomp_data, nr)); }
	void answer(unsigned what) { code[n++] = BPF_STMT(BPF_RET | BPF_K, what); }
	void skip_unless(unsigned test, unsigned value, uint8_t count) { code[n++] = BPF_JUMP(BPF_JMP | BPF_K | test, value, 0, count); }
	void on(unsigned call, unsigned what, unsigned test = BPF_JEQ)
	{
		skip_unless(test, call, 1);
		answer(what);
	}
	void on_argument(unsigned call, int i, unsigned test, unsigned value, unsigned what)
	{
		skip_unless(BPF_JEQ, call, 4);
		load(offsetof(seccomp_data, args) + 8 * i);
		on(value, what, test);
		load_call();
	}
	void on_arguments(unsigned call, int i, unsigned value, int j, unsigned test, unsigned other, unsigned what)
	{
		skip_unless(BPF_JEQ, call, 6);
		load(offsetof(seccomp_data, args) + 8 * i);
		skip_unless(BPF_JEQ, value, 3);
		load(offsetof(seccomp_data, args) + 8 * j);
		on(other, what, test);
		load_call();
	}
	void on_kind_of_order(unsigned ioctl, const uint8_t *kinds, uint8_t count, unsigned what)
	{
		skip_unless(BPF_JEQ, ioctl, 3 + 2 * count);
		load(offsetof(seccomp_data, args) + 8);
		code[n++] = BPF_STMT(BPF_ALU | BPF_AND | BPF_K, 0xFF00);
		for (int i = 0; i < count; i++) on(kinds[i] << 8, what);
		load_call();
	}
	void on_socket(unsigned call, const uint8_t *families, uint8_t count)
	{
		skip_unless(BPF_JEQ, call, 2 + 2 * count);
		load(offsetof(seccomp_data, args));
		for (int i = 0; i < count; i++) on(families[i], YES);
		answer(NO);
	}
	void on_opening_for_nothing(unsigned call, int i)
	{
		skip_unless(BPF_JEQ, call, 5);
		load(offsetof(seccomp_data, args) + 8 * i);
		code[n++] = BPF_STMT(BPF_ALU | BPF_AND | BPF_K, O_ACCMODE);
		on(O_ACCMODE, NO);
		load_call();
	}
	void refuse_orders(unsigned ioctl)
	{
		static const uint8_t file_systems[] = {'f', 'v', 'X', 'r', 0x94, 0xF5, 0xBC, 0xCF};
		static const unsigned orders[] = {TIOCSTI, TIOCLINUX, FIOSETOWN, SIOCSPGRP, FIOASYNC};
		for (unsigned order : orders) on_argument(ioctl, 1, BPF_JEQ, order, NO);
		on_kind_of_order(ioctl, file_systems, sizeof file_systems, NO);
	}
	void refuse_signals_of_files(unsigned fcntl)
	{
		enum { SET_DELEGATION = F_SETLEASE + 16 };
		static const unsigned orders[] = {F_SETOWN, F_SETOWN_EX, F_SETSIG, F_NOTIFY, F_SETLEASE, SET_DELEGATION};
		for (unsigned order : orders) on_argument(fcntl, 1, BPF_JEQ, order, NO);
		on_arguments(fcntl, 1, F_SETFL, 2, BPF_JSET, O_ASYNC, NO);
	}
	long raise(unsigned otherwise = YES);
};

bool refuse_calls_of_curl();
