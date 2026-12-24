#include "modules.h"
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/syscall.h>
#include <ucontext.h>
#include <unistd.h>

struct Record {
	DWORD code, flags;
	Record *nested;
	void *address;
	DWORD nparams;
	uintptr_t info[15];
};

struct Context {
	DWORD flags, debug[6];
	DWORD x87[28];
	DWORD gs, fs, es, ds, edi, esi, ebx, edx, ecx, eax, ebp, eip, cs, eflags, esp, ss;
	uint8_t fx[512];
};
static_assert(sizeof(Context) == 716 && offsetof(Context, edi) == 0x9C && offsetof(Context, esp) == 0xC4, "CONTEXT layout");

struct Pointers {
	Record *record;
	Context *context;
};

typedef int (*Handler)(Record *, SehFrame *, Context *, void *);
typedef int(API *Filter)(Pointers *);

enum { NONCONTINUABLE = 1, UNWINDING = 2, EXIT_UNWIND = 4, NESTED_CALL = 16 };
enum { CONTINUE_EXECUTION = 0, CONTINUE_SEARCH = 1, NESTED = 2, COLLIDED = 3 };
enum : DWORD {
	ACCESS_VIOLATION = 0xC0000005, ILLEGAL_INSTRUCTION = 0xC000001D, NOT_CONTINUABLE = 0xC0000025, BAD_DISPOSITION = 0xC0000026,
	UNWIND = 0xC0000027, BAD_STACK = 0xC0000028, BAD_UNWIND_TARGET = 0xC0000029, STACK_OVERFLOW = 0xC00000FD,
	WITH_REGISTERS = 0x10007, WITH_EVERYTHING = 0x1003F,
};
enum { TRAP_FLAG = 0x100, DIRECTION_FLAG = 0x400, ALIGNMENT_CHECK = 0x40000 };

static SehFrame *const chain_end = (SehFrame *)-1;
static const size_t GUARD = 65536, ALT_STACK = 32768, FX_OFFSET = 112;
static Filter top_filter;

static uint8_t *&stack_bottom(Teb *t) { return *(uint8_t **)((uint8_t *)t + 0xE0C); }

extern "C" {
void API RaiseException(DWORD code, DWORD flags, DWORD n, const uintptr_t *args);
uintptr_t API RtlUnwind(SehFrame *target, void *, Record *rec, uintptr_t value);
extern const uint8_t raise_site[], unwind_site[], resume_site[];
int call_handler(Record *, SehFrame *, Context *, void *, void *handler, Handler guard);
}

asm(R"(
	.globl RaiseException, RtlUnwind
RaiseException:
raise_site:
	ud2
RtlUnwind:
unwind_site:
	ud2
resume_site:
	ud2
call_handler:
	pushl %ebp
	movl %esp, %ebp
	pushl %ebx
	pushl %esi
	pushl %edi
	pushl 12(%ebp)
	pushl 28(%ebp)
	pushl %fs:0
	movl %esp, %fs:0
	pushl 20(%ebp)
	pushl 16(%ebp)
	pushl 12(%ebp)
	pushl 8(%ebp)
	call *24(%ebp)
	movl %fs:0, %esp
	popl %fs:0
	leal 8(%esp), %esp
	popl %edi
	popl %esi
	popl %ebx
	popl %ebp
	ret
)");

struct GuardFrame : SehFrame {
	SehFrame *busy;
};

static int nested_guard(Record *rec, SehFrame *f, Context *, void *dispatcher)
{
	if (rec->flags & (UNWINDING | EXIT_UNWIND)) return CONTINUE_SEARCH;
	*(SehFrame **)dispatcher = ((GuardFrame *)f)->busy;
	return NESTED;
}

static int unwind_guard(Record *rec, SehFrame *f, Context *, void *dispatcher)
{
	if (!(rec->flags & (UNWINDING | EXIT_UNWIND))) return CONTINUE_SEARCH;
	*(SehFrame **)dispatcher = ((GuardFrame *)f)->busy;
	return COLLIDED;
}

static bool valid(SehFrame *f)
{
	Teb *t = teb();
	return !((uintptr_t)f & 3) && (void *)f >= t->stack_limit && (void *)(f + 1) <= t->stack_base;
}

[[noreturn]] static void resume(Context *c)
{
	asm volatile("jmp resume_site" : : "a"(c));
	__builtin_unreachable();
}

[[noreturn]] static void raise_again(DWORD code)
{
	RaiseException(code, NONCONTINUABLE, 0, nullptr);
	__builtin_unreachable();
}

static void report(const Record *rec, const Context *c)
{
	fprintf(stderr, "foehn: unhandled exception %08x at eip %08x", rec->code, (DWORD)rec->address);
	for (DWORD i = 0; i < rec->nparams && i < 15; i++) fprintf(stderr, "%s%x", i ? ", " : " with ", rec->info[i]);
	fprintf(stderr, "\neax %08x ebx %08x ecx %08x edx %08x\nesi %08x edi %08x ebp %08x esp %08x\n",
		c->eax, c->ebx, c->ecx, c->edx, c->esi, c->edi, c->ebp, c->esp);
	if (Module *m = module_at(rec->address)) fprintf(stderr, "in %s+%x\n", strrchr(m->path, '/') + 1, (uint32_t)rec->address - (uint32_t)m->base);
	Teb *t = teb();
	uint32_t *sp = (uint32_t *)(c->esp & ~3);
	uint32_t text = (uint32_t)image_base + 0x1000, end = text + pe32(image_base, 0x1C);
	if ((void *)sp < t->stack_limit || (void *)sp > t->stack_base) return;
	fputs("code addresses on the stack:", stderr);
	for (int i = 0, n = 0; i < 1024 && n < 24 && (void *)(sp + i) < t->stack_base; i++)
		if (sp[i] >= text && sp[i] < end) fprintf(stderr, " %x", sp[i]), n++;
	fputc('\n', stderr);
}

static Filter API SetUnhandledExceptionFilter(Filter f)
{
	Filter old = top_filter;
	top_filter = f;
	return old;
}

static int API UnhandledExceptionFilter(Pointers *p)
{
	int answer = top_filter ? top_filter(p) : 0;
	if (!answer) report(p->record, p->context);
	return answer ? answer : 1;
}

struct Trap {
	void *no_return;
	Trap *self;
	Record rec;
	Context ctx;
};

[[noreturn]] static void dispatch(Trap *t)
{
	Record *rec = &t->rec;
	SehFrame *nested = nullptr;
	note("seh", "exception %x at %p", rec->code, rec->address);
	for (SehFrame *f = teb()->seh; f != chain_end; f = f->next) {
		if (!valid(f)) {
			rec->flags |= 8;
			break;
		}
		SehFrame *busy = nullptr;
		int d = call_handler(rec, f, &t->ctx, &busy, f->handler, nested_guard);
		if (f == nested) {
			nested = nullptr;
			rec->flags &= ~NESTED_CALL;
		}
		if (d == CONTINUE_EXECUTION) {
			if (rec->flags & NONCONTINUABLE) raise_again(NOT_CONTINUABLE);
			resume(&t->ctx);
		}
		if (d == NESTED) {
			if (busy > nested) nested = busy;
			rec->flags |= NESTED_CALL;
		} else if (d != CONTINUE_SEARCH) {
			raise_again(BAD_DISPOSITION);
		}
	}
	Pointers p = {rec, &t->ctx};
	if (outlived_window()) {
		note("seh", "a thread that outlived the window stops here");
		sleep(3);
		_exit(0);
	}
	if (UnhandledExceptionFilter(&p) == -1) resume(&t->ctx);
	fflush(nullptr);
	_exit(rec->code & 0xFF ? rec->code : 1);
}

static uint32_t *leave_import(Trap *t, int args)
{
	uint32_t *a = (uint32_t *)t->ctx.esp;
	t->ctx.eip = a[0];
	t->ctx.esp += 4 + 4 * args;
	t->rec.address = (void *)a[0];
	return a + 1;
}

[[noreturn]] static void raised(Trap *t)
{
	uint32_t *a = leave_import(t, 4);
	t->rec.code = a[0];
	t->rec.flags = a[1] & NONCONTINUABLE;
	t->rec.nparams = a[3] ? a[2] < 15 ? a[2] : 15 : 0;
	if (a[3]) memcpy(t->rec.info, (void *)a[3], t->rec.nparams * 4);
	dispatch(t);
}

[[noreturn]] static void unwinding(Trap *t)
{
	uint32_t *a = leave_import(t, 4);
	SehFrame *target = (SehFrame *)a[0];
	Record *rec = a[2] ? (Record *)a[2] : &t->rec;
	t->ctx.eax = a[3];
	if (!a[2]) rec->code = UNWIND;
	rec->flags |= UNWINDING | (target ? 0 : EXIT_UNWIND);
	for (SehFrame *f = teb()->seh; f != chain_end && f != target; teb()->seh = f = f->next) {
		if (target && f > target) raise_again(BAD_UNWIND_TARGET);
		if (!valid(f)) raise_again(BAD_STACK);
		SehFrame *busy = nullptr;
		int d = call_handler(rec, f, &t->ctx, &busy, f->handler, unwind_guard);
		if (d == COLLIDED) f = busy;
		else if (d != CONTINUE_SEARCH) raise_again(BAD_DISPOSITION);
	}
	resume(&t->ctx);
}

static DWORD x87_code(const Context &c)
{
	static const DWORD codes[] = {0xC0000090, 0xC000008D, 0xC000008E, 0xC0000091, 0xC0000093, 0xC000008F};
	DWORD raised = c.x87[1] & ~c.x87[0] & 0x3F;
	if (raised & 1 && c.x87[1] & 0x40) return 0xC0000092;
	return raised ? codes[__builtin_ctz(raised)] : codes[0];
}

static void describe(Record &rec, Context &c, const greg_t *g, const siginfo_t *si)
{
	rec.address = (void *)c.eip;
	rec.code = ACCESS_VIOLATION;
	switch (g[REG_TRAPNO]) {
	case 0: rec.code = 0xC0000094; break;
	case 1: rec.code = 0x80000004; break;
	case 3:
		rec.code = 0x80000003;
		rec.address = (void *)--c.eip;
		rec.nparams = 1;
		break;
	case 4: rec.code = 0xC0000095; break;
	case 5: rec.code = 0xC000008C; break;
	case 6: rec.code = ILLEGAL_INSTRUCTION; break;
	case 12: rec.code = STACK_OVERFLOW; break;
	case 14:
		rec.nparams = 2;
		rec.info[0] = g[REG_ERR] >> 1 & 9;
		rec.info[1] = (uintptr_t)si->si_addr;
		break;
	case 16: rec.code = x87_code(c); break;
	case 17: rec.code = 0x80000002; break;
	case 19:
		rec.code = 0xC00002B5;
		rec.nparams = 1;
		break;
	default:
		rec.nparams = 2;
		rec.info[1] = 0xFFFFFFFF;
	}
}

#define REGISTERS(X) \
	X(gs, GS) X(fs, FS) X(es, ES) X(ds, DS) X(edi, EDI) X(esi, ESI) X(ebx, EBX) X(edx, EDX) X(ecx, ECX) X(eax, EAX) \
	X(ebp, EBP) X(eip, EIP) X(cs, CS) X(eflags, EFL) X(esp, ESP) X(ss, SS)

static void to_context(Context &c, const mcontext_t &m, DWORD flags)
{
	c.flags = flags;
#define X(field, reg) c.field = m.gregs[REG_##reg];
	REGISTERS(X)
#undef X
	if (!m.fpregs || flags != WITH_EVERYTHING) return;
	memcpy(c.x87, m.fpregs, sizeof c.x87);
	memcpy(c.fx, (uint8_t *)m.fpregs + FX_OFFSET, sizeof c.fx);
}

static void from_context(mcontext_t &m, const Context &c)
{
	greg_t gs = m.gregs[REG_GS], fs = m.gregs[REG_FS], cs = m.gregs[REG_CS], ss = m.gregs[REG_SS];
#define X(field, reg) m.gregs[REG_##reg] = c.field;
	REGISTERS(X)
#undef X
	m.gregs[REG_GS] = gs;
	m.gregs[REG_FS] = fs;
	m.gregs[REG_CS] = cs;
	m.gregs[REG_SS] = ss;
	uint8_t *fx = (uint8_t *)m.fpregs + FX_OFFSET;
	if (!m.fpregs) return;
	if ((c.flags & 0x10008) == 0x10008) memcpy(m.fpregs, c.x87, sizeof c.x87 - 4);
	if ((c.flags & 0x10020) == 0x10020) {
		*(DWORD *)(fx + 24) = *(DWORD *)(c.fx + 24) & 0xFFFF;
		memcpy(fx + 160, c.fx + 160, 128);
	}
}

static void on_signal(int sig, siginfo_t *si, void *uc)
{
	mcontext_t &m = ((ucontext_t *)uc)->uc_mcontext;
	const uint8_t *eip = (uint8_t *)m.gregs[REG_EIP];
	if (si->si_code <= 0) {
		signal(sig, SIG_DFL);
		raise(sig);
		return;
	}
	if (eip == resume_site) return from_context(m, *(Context *)m.gregs[REG_EAX]);
	Trap local = {};
	bool imported = eip == raise_site || eip == unwind_site;
	to_context(local.ctx, m, imported ? WITH_REGISTERS : WITH_EVERYTHING);
	if (!imported) describe(local.rec, local.ctx, m.gregs, si);
	Teb *t = m.gregs[REG_FS] & 0xFFFF ? teb() : nullptr;
	if (!t || t->tid != (DWORD)syscall(SYS_gettid))
		die("exception %x at eip %08x touching %x in a thread the game does not know", local.rec.code, local.ctx.eip, local.rec.info[1]);
	uint8_t *limit = (uint8_t *)t->stack_limit, *addr = (uint8_t *)local.rec.info[1];
	if (local.rec.code == ACCESS_VIOLATION && addr >= stack_bottom(t) && addr < limit) {
		t->stack_limit = limit = stack_bottom(t);
		mprotect(limit, GUARD, PROT_READ | PROT_WRITE);
		local.rec.code = STACK_OVERFLOW;
		local.rec.nparams = 0;
	}
	Trap *at = (Trap *)((local.ctx.esp & ~15) - 64 - sizeof(Trap));
	if ((uint8_t *)at < limit + 4096 || (void *)local.ctx.esp > t->stack_base)
		die("exception %x at eip %08x touching %p with a bad stack pointer %08x", local.rec.code, local.ctx.eip, addr, local.ctx.esp);
	local.self = at;
	memcpy(at, &local, sizeof local);
	m.gregs[REG_ESP] = (greg_t)at;
	m.gregs[REG_EIP] = (greg_t)(eip == raise_site ? raised : eip == unwind_site ? unwinding : dispatch);
	m.gregs[REG_EFL] &= ~(TRAP_FLAG | DIRECTION_FLAG | ALIGNMENT_CHECK);
	if (m.fpregs && m.gregs[REG_TRAPNO] == 16) ((DWORD *)m.fpregs)[1] &= ~0x80FF;
}

void catch_faults()
{
	struct sigaction sa = {};
	sa.sa_sigaction = on_signal;
	sa.sa_flags = SA_SIGINFO | SA_ONSTACK;
	const int faults[] = {SIGSEGV, SIGBUS, SIGILL, SIGFPE, SIGTRAP};
	for (int s : faults) sigaction(s, &sa, nullptr);
	signal(SIGPIPE, SIG_IGN);
}

void guard_stack(Teb *t)
{
	stack_t ss = {};
	ss.ss_sp = malloc(ALT_STACK);
	ss.ss_size = ALT_STACK;
	if (!ss.ss_sp || sigaltstack(&ss, nullptr) || mprotect(t->stack_limit, GUARD, PROT_NONE)) die("cannot guard a stack");
	stack_bottom(t) = (uint8_t *)t->stack_limit;
	t->stack_limit = stack_bottom(t) + GUARD;
}

void release_stack(Teb *t)
{
	stack_t off = {}, old;
	off.ss_flags = SS_DISABLE;
	sigaltstack(&off, &old);
	free(old.ss_sp);
	mprotect(stack_bottom(t), GUARD, PROT_READ | PROT_WRITE);
}

const Export seh_exports[] = {
	FN(SetUnhandledExceptionFilter),
	FN(UnhandledExceptionFilter),
	FN(RaiseException),
	FN(RtlUnwind),
	{},
};
