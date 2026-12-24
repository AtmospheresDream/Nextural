#include "check.h"

static int on_continue(EXCEPTION_RECORD *r, Frame *f, void *c, void *d)
{
	(void)f, (void)c, (void)d;
	CHECK(r->ExceptionCode == 0xE0000001 && r->NumberParameters == 1 && r->ExceptionInformation[0] == 77);
	return 0;
}

static void continue_case(void)
{
	Frame f = {.next = chain(), .handler = on_continue};
	Frame *volatile me = &f;
	ULONG_PTR arg = 77;
	set_chain(&f);
	RaiseException(0xE0000001, 0, 1, &arg);
	CHECK(chain() == me);
	set_chain(f.next);
}

static int count_unwinds(EXCEPTION_RECORD *r, Frame *f, void *c, void *d)
{
	(void)c, (void)d;
	if (r->ExceptionFlags & 2) InterlockedIncrement(f->count);
	return 1;
}

static void unwind_case(void)
{
	Frame a;
	volatile LONG unwound = 0;
	Frame b = {.handler = count_unwinds, .count = &unwound}, c = b;
	CATCH(a, b.next = &a; set_chain(&b); c.next = &b; set_chain(&c); RaiseException(0xE0000002, EXCEPTION_NONCONTINUABLE, 0, 0); CHECK(0));
	CHECK(unwound == 2 && a.seen.ExceptionCode == 0xE0000002 && a.seen.ExceptionFlags == EXCEPTION_NONCONTINUABLE);
}

static int value = 1234;

static int on_read(EXCEPTION_RECORD *r, Frame *f, CONTEXT *c, void *d)
{
	extern char read_label[];
	(void)f, (void)d;
	CHECK(r->ExceptionCode == EXCEPTION_ACCESS_VIOLATION && r->ExceptionAddress == read_label && !r->ExceptionFlags);
	CHECK(r->NumberParameters == 2 && r->ExceptionInformation[0] == 0 && r->ExceptionInformation[1] == 0x1234);
	CHECK((c->ContextFlags & CONTEXT_FULL) == CONTEXT_FULL && c->Eip == (DWORD)read_label);
	CHECK(c->Eax == 0x1200 && c->Ebx == 0xB0B0B0B0 && c->Ecx == 0xC0C0C0C0 && c->Edx == 0xD0D0D0D0 && c->Esi == 0x51515151 && c->Edi == 0xD1D1D1D1);
	CHECK(c->Esp < c->Ebp && c->Ebp - c->Esp < 4096 && (c->EFlags & 0x401) == 0x401);
	CHECK((c->FloatSave.ControlWord & 0xFFFF) == 0x27F && *(DWORD *)&c->ExtendedRegisters[160 + 16 * 3] == 0x33333333);
	__asm__ volatile("fninit\n\tfldz\n\txorps %%xmm3, %%xmm3" : : : "st");
	DWORD flags;
	__asm__ volatile("pushfl\n\tpopl %0" : "=r"(flags));
	CHECK(!(flags & 0x400));
	c->Eax = (DWORD)&value - 0x34;
	return 0;
}

static void __attribute__((noinline)) registers_case(void)
{
	Frame f = {.next = chain(), .handler = on_read};
	static const DWORD pattern[4] __attribute__((aligned(16))) = {0x33333333, 0x44444444, 0x55555555, 0x66666666};
	DWORD out[8];
	double pi = 0;
	WORD cw = 0;
	set_chain(&f);
	__asm__ volatile(
		"pushal\n\tmovl %0, %%esi\n\tpushl %%esi\n\tfninit\n\tfldcw %4\n\tfldpi\n\tmovaps %3, %%xmm3\n\t"
		"movl $0x1200, %%eax\n\tmovl $0xB0B0B0B0, %%ebx\n\tmovl $0xC0C0C0C0, %%ecx\n\tmovl $0xD0D0D0D0, %%edx\n\t"
		"movl $0x51515151, %%esi\n\tmovl $0xD1D1D1D1, %%edi\n\tstd\n\tstc\n"
		"_read_label:\n\tmovl 0x34(%%eax), %%eax\n\t"
		"pushfl\n\tcld\n\tpushl %%esi\n\tmovl 8(%%esp), %%esi\n\t"
		"movl %%eax, (%%esi)\n\tmovl %%ebx, 4(%%esi)\n\tmovl %%ecx, 8(%%esi)\n\tmovl %%edx, 12(%%esi)\n\t"
		"popl 16(%%esi)\n\tmovl %%edi, 20(%%esi)\n\tpopl 24(%%esi)\n\tmovd %%xmm3, 28(%%esi)\n\tpopl %%esi\n\tpopal\n\t"
		"fstpl %1\n\tfnstcw %2"
		: : "r"(out), "m"(pi), "m"(cw), "m"(pattern), "m"(*(WORD[1]){0x27F}) : "memory", "xmm3", "st", "cc");
	set_chain(f.next);
	CHECK(out[0] == 1234 && out[1] == 0xB0B0B0B0 && out[2] == 0xC0C0C0C0 && out[3] == 0xD0D0D0D0 && out[4] == 0x51515151 && out[5] == 0xD1D1D1D1);
	CHECK((out[6] & 0x401) == 0x401 && out[7] == 0x33333333 && pi > 3.14159 && pi < 3.1416 && cw == 0x27F);
}

static int fix(EXCEPTION_RECORD *r, Frame *f, CONTEXT *c, void *d)
{
	(void)d;
	f->seen = *r;
	switch (r->ExceptionCode) {
	case EXCEPTION_INT_DIVIDE_BY_ZERO: c->Ecx = 7; break;
	case EXCEPTION_ILLEGAL_INSTRUCTION: c->Eip += 2; break;
	case EXCEPTION_BREAKPOINT:
		CHECK(*(BYTE *)c->Eip == 0xCC && r->ExceptionAddress == (void *)c->Eip);
		c->Eip++;
		break;
	case EXCEPTION_FLT_DIVIDE_BY_ZERO:
		c->FloatSave.ControlWord |= 0x3F;
		c->FloatSave.StatusWord &= ~0x80FF;
		break;
	case EXCEPTION_ACCESS_VIOLATION:
		if (!c->Eip) {
			c->Eip = *(DWORD *)c->Esp;
			c->Esp += 4;
		} else {
			c->Edx = (DWORD)&value;
		}
		break;
	default: CHECK(0);
	}
	return 0;
}

static void processor_case(void)
{
	Frame f = {.next = chain(), .handler = fix};
	int quotient = 700, rest = 0, zero = 0;
	WORD trap_divide = 0x27B, normal = 0x27F;
	double d;
	set_chain(&f);
	__asm__ volatile("idivl %%ecx" : "+a"(quotient), "+d"(rest) : "c"(zero) : "cc");
	CHECK(quotient == 100 && f.seen.ExceptionCode == EXCEPTION_INT_DIVIDE_BY_ZERO && !f.seen.NumberParameters);
	__asm__ volatile("ud2");
	CHECK(f.seen.ExceptionCode == EXCEPTION_ILLEGAL_INSTRUCTION);
	__asm__ volatile("int3");
	CHECK(f.seen.ExceptionCode == EXCEPTION_BREAKPOINT);
	__asm__ volatile("movl $16, %%edx\n\tmovl $4321, (%%edx)" : : : "edx", "memory");
	CHECK(f.seen.ExceptionCode == EXCEPTION_ACCESS_VIOLATION && f.seen.ExceptionInformation[0] == 1 && f.seen.ExceptionInformation[1] == 16 && value == 4321);
	value = 1234;
	__asm__ volatile("call *%%eax" : : "a"(0) : "ecx", "edx", "memory", "cc");
	CHECK(f.seen.ExceptionCode == EXCEPTION_ACCESS_VIOLATION && !f.seen.ExceptionAddress && !f.seen.ExceptionInformation[1]);
	__asm__ volatile("fninit\n\tfldcw %1\n\tfld1\n\tfldz\n\tfdivrp\n\tfwait\n\tfstpl %0\n\tfninit\n\tfldcw %2" : "=m"(d) : "m"(trap_divide), "m"(normal) : "st");
	CHECK(f.seen.ExceptionCode == EXCEPTION_FLT_DIVIDE_BY_ZERO);
	set_chain(f.next);
}

static volatile int depth;

static int __attribute__((noinline)) recurse(volatile char *above)
{
	volatile char room[600];
	room[0] = *above;
	return depth++ < 0 ? 0 : recurse(room) + room[0];
}

static void overflow_case(void)
{
	Frame f;
	char c = 0;
	CATCH(f, recurse(&c); CHECK(0));
	CHECK(f.seen.ExceptionCode == EXCEPTION_STACK_OVERFLOW);
}

static int raise_inside(EXCEPTION_RECORD *r, Frame *f, void *c, void *d)
{
	(void)c, (void)d;
	Frame inner;
	if (r->ExceptionFlags & 6) return 1;
	if (r->ExceptionCode == 0xE0000003) {
		CATCH(inner, RaiseException(0xE0000004, 0, 0, 0); CHECK(0));
		CHECK(inner.seen.ExceptionCode == 0xE0000004);
		RaiseException(0xE0000005, 0, 0, 0);
		CHECK(0);
	}
	CHECK(r->ExceptionCode == 0xE0000004 || (r->ExceptionCode == 0xE0000005 && r->ExceptionFlags & 16));
	InterlockedIncrement(f->count);
	return 1;
}

static void nested_case(void)
{
	Frame a, b = {.handler = raise_inside};
	volatile LONG seen = 0;
	b.count = &seen;
	CATCH(a, b.next = &a; set_chain(&b); RaiseException(0xE0000003, 0, 0, 0); CHECK(0));
	CHECK(a.seen.ExceptionCode == 0xE0000005);
}

static int fault_in_unwind(EXCEPTION_RECORD *r, Frame *f, void *c, void *d)
{
	(void)c, (void)d;
	if (r->ExceptionFlags & 6 && !InterlockedExchange(f->count, 1)) *(volatile int *)32 = 1;
	return 1;
}

static void collided_case(void)
{
	Frame a, b = {.handler = fault_in_unwind};
	volatile LONG once = 0;
	b.count = &once;
	CATCH(a, b.next = &a; set_chain(&b); RaiseException(0xE0000006, 0, 0, 0); CHECK(0));
	CHECK(once == 1 && a.seen.ExceptionCode == EXCEPTION_ACCESS_VIOLATION && a.seen.ExceptionInformation[1] == 32);
}

static void inside_import_case(void)
{
	Frame f;
	CATCH(f, MultiByteToWideChar(CP_ACP, 0, "a", 1, (WCHAR *)64, 1); CHECK(0));
	CHECK(f.seen.ExceptionCode == EXCEPTION_ACCESS_VIOLATION && f.seen.ExceptionInformation[0] == 1);
	CHECK(f.seen.ExceptionInformation[1] == 64);
}

static LONG WINAPI last_filter(EXCEPTION_POINTERS *p)
{
	CHECK(p->ExceptionRecord->ExceptionCode == EXCEPTION_ACCESS_VIOLATION && p->ContextRecord->Edx == 48);
	p->ContextRecord->Edx = (DWORD)&value;
	return EXCEPTION_CONTINUE_EXECUTION;
}

static void filter_case(void)
{
	SetUnhandledExceptionFilter(last_filter);
	__asm__ volatile("movl $48, %%edx\n\tmovl $1234, (%%edx)" : : : "edx", "memory");
	CHECK(value == 1234 && SetUnhandledExceptionFilter(0) == last_filter);
}

static DWORD slot;

static DWORD WINAPI worker(void *arg)
{
	unsigned short cw;
	__asm__ volatile("fnstcw %0" : "=m"(cw));
	CHECK(cw == 0x27F && !TlsGetValue(slot));
	TlsSetValue(slot, arg);
	overflow_case();
	for (int i = 0; i < 300; i++) {
		unwind_case();
		continue_case();
		registers_case();
		nested_case();
		collided_case();
		inside_import_case();
	}
	CHECK(TlsGetValue(slot) == arg);
	return 0;
}

void start(void)
{
	if (GetCommandLineA()[length(GetCommandLineA()) - 1] == '!') *(volatile int *)80 = 1;
	slot = TlsAlloc();
	filter_case();
	processor_case();
	HANDLE t[2] = {CreateThread(0, 0, worker, (void *)5, 0, 0), CreateThread(0, 0, worker, (void *)6, 0, 0)};
	worker((void *)7);
	CHECK(WaitForMultipleObjects(2, t, TRUE, INFINITE) == WAIT_OBJECT_0);
	say("exceptions: pass\n");
	ExitProcess(42);
}
