#pragma once
#include <windows.h>

typedef struct Frame {
	struct Frame *next;
	void *handler;
	void *jump[5];
	volatile LONG *count;
	EXCEPTION_RECORD seen;
} Frame;

void *memset(void *p, int c, size_t n)
{
	volatile char *b = p;
	while (n--) *b++ = c;
	return p;
}

void *memcpy(void *to, const void *from, size_t n)
{
	volatile char *t = to;
	const char *f = from;
	while (n--) *t++ = *f++;
	return to;
}

static int length(const char *s)
{
	int n = 0;
	while (s[n]) n++;
	return n;
}

static void say(const char *s)
{
	DWORD done;
	WriteFile(GetStdHandle(STD_ERROR_HANDLE), s, length(s), &done, 0);
}

static void say_number(DWORD v)
{
	char s[12], *c = s + 11;
	for (*c = 0; !c[0] || v; v /= 10) *--c = '0' + v % 10;
	say(c);
}

static void check(int ok, const char *file, int line, const char *what)
{
	if (ok) return;
	DWORD error = GetLastError();
	say(file), say(":"), say_number(line), say(": "), say(what), say(" (last error "), say_number(error), say(")\n");
	ExitProcess(1);
}

#define CHECK(x) check(!!(x), __FILE__, __LINE__, #x)

static Frame *chain(void)
{
	Frame *f;
	__asm__ volatile("movl %%fs:0, %0" : "=r"(f));
	return f;
}

static void __attribute__((unused)) set_chain(Frame *f) { __asm__ volatile("movl %0, %%fs:0" : : "r"(f) : "memory"); }

static int __attribute__((unused)) catch_all(EXCEPTION_RECORD *r, Frame *f, void *c, void *d)
{
	(void)c, (void)d;
	if (r->ExceptionFlags & 6) return 1;
	f->seen = *r;
	RtlUnwind(f, 0, r, 0);
	CHECK(chain() == f);
	__builtin_longjmp(f->jump, 1);
}

#define CATCH(f, ...) do { \
	(f).next = chain(), (f).handler = catch_all; \
	(f).seen.ExceptionCode = 0; \
	set_chain(&(f)); \
	if (!__builtin_setjmp((f).jump)) { __VA_ARGS__; } \
	set_chain((f).next); \
} while (0)
