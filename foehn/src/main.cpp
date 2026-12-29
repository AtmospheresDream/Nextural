#include "modules.h"
#include <asm/ldt.h>
#include <errno.h>
#include <fcntl.h>
#include <libgen.h>
#include <limits.h>
#include <malloc.h>
#include <pthread.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/mman.h>
#include <sys/syscall.h>
#include <unistd.h>

uint8_t *image_base;
char image_path[4096];
char command_line[4096];

struct Import {
	const char *dll, *name;
	void *fn;
};

static const Export *const tables[] = {
	kernel_exports, file_exports, locale_exports, seh_exports, user_exports, input_exports, gl_exports, al_exports,
};

bool tracing(const char *what)
{
	static const char *spec = getenv("FOEHN_TRACE");
	return spec && (!strcmp(spec, "all") || strcasestr(spec, what));
}

void note(const char *what, const char *fmt, ...)
{
	if (!tracing(what)) return;
	char line[1024];
	va_list ap;
	va_start(ap, fmt);
	vsnprintf(line, sizeof line, fmt, ap);
	va_end(ap);
	fprintf(stderr, "[%u] %s: %s\n", now_ms(), what, line);
}

void die(const char *fmt, ...)
{
	va_list ap;
	va_start(ap, fmt);
	fputs("foehn: ", stderr);
	vfprintf(stderr, fmt, ap);
	fputc('\n', stderr);
	va_end(ap);
	leave(1);
}

static const Export *const dll_tables[] = {module_dll_exports, kernel_dll_exports, msvcrt_exports, winsock_exports, fetch_exports, signin_exports, steam_exports};

static const Export *search(const Export *t, const char *name)
{
	for (; t->name; t++)
		if (!strcmp(t->name, name)) return t;
	return nullptr;
}

const Export *lookup(const char *name, bool for_dll)
{
	const Export *e = search(module_exports, name);
	if (for_dll)
		for (const Export *t : dll_tables)
			if (!e) e = search(t, name);
	for (const Export *t : tables)
		if (!e) e = search(t, name);
	return e;
}

void *find_export(const char *name)
{
	const Export *e = lookup(name, false);
	return e ? e->fn : nullptr;
}

static void trace_call(Import *im, uint32_t *s)
{
	fprintf(stderr, "[%u] %u %s!%s(%x, %x, %x, %x) from %x\n", now_ms(), teb()->tid, im->dll, im->name,
		s[10], s[11], s[12], s[13], s[9]);
}

static void missing_call(Import *im, uint32_t *s)
{
	die("unimplemented import %s!%s called from %x", im->dll, im->name, s[0]);
}

static uint8_t *stub_page, *stub_end;

static void emit(const void *p, size_t n)
{
	memcpy(stub_page, p, n);
	stub_page += n;
}

static void emit_push(const void *v)
{
	emit("\x68", 1);
	emit(&v, 4);
}

static void emit_call(void *fn)
{
	emit("\xB8", 1);
	emit(&fn, 4);
	emit("\xFF\xD0", 2);
}

static void *make_stub(Import *im)
{
	if (stub_page + 32 > stub_end) {
		stub_page = (uint8_t *)mmap(nullptr, 65536, PROT_READ | PROT_WRITE | PROT_EXEC, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
		if (stub_page == MAP_FAILED) die("no memory for import stubs");
		stub_end = stub_page + 65536;
	}
	uint8_t *start = stub_page;
	if (!im->fn) {
		emit("\x54", 1);
		emit_push(im);
		emit_call((void *)missing_call);
		return start;
	}
	emit("\x60\x9C\x54", 3);
	emit_push(im);
	emit_call((void *)trace_call);
	emit("\x83\xC4\x08\x9D\x61", 5);
	emit_push(im->fn);
	emit("\xC3", 1);
	return start;
}

void *low_map(size_t size, int prot)
{
	for (uintptr_t at = 0x10000000; at + size < 0x7FFF0000; at += 0x10000) {
		void *p = mmap((void *)at, size, prot, MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED_NOREPLACE, -1, 0);
		if (p == (void *)at) return p;
	}
	return nullptr;
}

static bool relocate(uint8_t *base, uint32_t size, uint32_t delta)
{
	uint32_t at = pe_dir(base, 5), left = pe32(base, 0x78 + 8 * 5 + 4);
	if (!at || !left || !within(size, at, left)) return false;
	while (left >= 8) {
		uint32_t page = *(uint32_t *)(base + at), n = *(uint32_t *)(base + at + 4);
		if (n < 8 || n > left) return false;
		for (uint32_t i = 8; i + 2 <= n; i += 2) {
			WORD r = *(WORD *)(base + at + i);
			uint32_t to = page + (r & 0xFFF);
			if (!(r >> 12)) continue;
			if (r >> 12 != 3 || to < HEADER || !within(size, to, 4)) return false;
			*(uint32_t *)(base + to) += delta;
		}
		at += n;
		left -= n;
	}
	return true;
}

void refuse_image(const char *path, const char *why)
{
	fprintf(stderr, "foehn: cannot load %s: %s\n", path, why);
}

static const char *read_image(int fd, uint8_t **image, uint32_t *size)
{
	uint8_t head[HEADER] = {};
	if (pread(fd, head, sizeof head, 0) < 512) return "the file is damaged, it is too short";
	uint32_t pe = *(uint32_t *)(head + 0x3C);
	if (memcmp(head, "MZ", 2) || pe > 0x800 || memcmp(head + pe, "PE\0\0", 4) || *(WORD *)(head + pe + 4) != 0x14C)
		return "it is not a 32-bit Windows program";
	uint8_t *want = (uint8_t *)pe32(head, 0x34);
	uint32_t all = pe32(head, 0x50);
	if (all < HEADER || all > 0x40000000 || (uintptr_t)want & 0xFFFF || pe32(head, 0x28) >= all) return "the file is damaged, its header makes no sense";
	*size = (all + 0xFFF) & ~0xFFF;
	const int prot = PROT_READ | PROT_WRITE | PROT_EXEC;
	uint8_t *base = (uint8_t *)mmap(want, *size, prot, MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED_NOREPLACE, -1, 0);
	if (base != want) base = (uint8_t *)low_map(*size, prot);
	if (!base) return "no free address range";
	*image = base;
	memcpy(base, head, sizeof head);
	uint32_t at = pe + 24 + *(WORD *)(head + pe + 20);
	for (int i = 0; i < *(WORD *)(head + pe + 6); i++, at += 40) {
		if (!within(sizeof head, at, 40)) return "the file is damaged, its section table is too long";
		const uint32_t *sec = (uint32_t *)(head + at + 8);
		uint32_t vsize = sec[0], rva = sec[1], raw = sec[2], off = sec[3], n = raw < vsize ? raw : vsize;
		if (rva < HEADER || rva & 0xFFF || !within(*size, rva, n) || pread(fd, base + rva, n, off) != (ssize_t)n)
			return "the file is damaged, a section does not fit or is missing";
	}
	return base == want || relocate(base, *size, base - want) ? nullptr : "its address range is taken and its relocation table is missing or damaged";
}

uint8_t *map_image(int fd, const char *path, uint32_t *size)
{
	uint8_t *base = nullptr;
	const char *why = read_image(fd, &base, size);
	close(fd);
	if (why) {
		if (base) munmap(base, *size);
		refuse_image(path, why);
		return nullptr;
	}
	uint8_t *want = (uint8_t *)pe32(base, 0x34);
	note("modules", "mapped %s at %p%s", path, (void *)base, base == want ? "" : ", moved");
	return base;
}

static bool is_data(const char *name) { return !strcmp(name, "_iob") || !strcmp(name, "__mb_cur_max"); }

const char *image_text(const Module *m, uint32_t rva)
{
	uint32_t room = rva < m->size ? m->size - rva : 0;
	return room && memchr(m->base + rva, 0, room < 4096 ? room : 4096) ? (char *)m->base + rva : nullptr;
}

DWORD bind_imports(const Module *m, bool for_dll)
{
	uint8_t *base = m->base;
	if (!pe_dir(base, 1)) return 0;
	for (uint32_t at = pe_dir(base, 1);; at += 20) {
		if (!within(m->size, at, 20)) return BAD_EXE_FORMAT;
		const uint32_t *d = (uint32_t *)(base + at);
		uint32_t names = d[0] ? d[0] : d[4], slots = d[4];
		if (!d[3]) return 0;
		const char *text = image_text(m, d[3]), *dll = text ? strdup(text) : nullptr;
		if (!dll) return BAD_EXE_FORMAT;
		if (!strcasecmp(dll, "OpenAL32.dll")) load_al();
		int done = 0, stubbed = 0, missing = 0;
		Module *from = for_dll && !is_native(dll) ? load_module(dll) : nullptr;
		if (!from && for_dll && !is_native(dll)) return MOD_NOT_FOUND;
		for (;; names += 4, slots += 4) {
			if (!within(m->size, names, 4)) return BAD_EXE_FORMAT;
			uint32_t name = *(uint32_t *)(base + names);
			if (!name) break;
			bool numbered = name >> 31;
			text = numbered ? "" : image_text(m, name + 2);
			if (!text || slots < HEADER || !within(m->size, slots, 4)) return BAD_EXE_FORMAT;
			uint32_t *iat = (uint32_t *)(base + slots);
			Import *im = (Import *)malloc(sizeof(Import));
			im->dll = dll;
			im->name = text;
			if (numbered) {
				char *number = (char *)malloc(8);
				snprintf(number, 8, "#%u", name & 0xFFFF);
				im->name = number;
			}
			const Export *e = from ? nullptr : lookup(im->name, for_dll);
			im->fn = e ? e->fn : from ? module_export(from, numbered ? (char *)(name & 0xFFFF) : im->name) : nullptr;
			(im->fn ? e && e->stub ? stubbed : done : missing)++;
			if (!im->fn) note("imports", "%s!%s is not implemented", dll, im->name);
			*iat = (uint32_t)(!im->fn || (tracing(dll) && !is_data(im->name)) ? make_stub(im) : im->fn);
		}
		note("imports", "%s: %d implemented, %d stubbed, %d unimplemented", dll, done, stubbed, missing);
	}
}

void protect_image(uint8_t *base, uint32_t size)
{
	uint8_t *nt = base + *(uint32_t *)(base + 0x3C), *sec = nt + 24 + *(WORD *)(nt + 20);
	int count = *(WORD *)(nt + 6);
	mprotect(base, 0x1000, PROT_READ);
	for (int i = 0; i < count; i++, sec += 40) {
		uint32_t rva = *(uint32_t *)(sec + 12), flags = *(uint32_t *)(sec + 36), n = *(uint32_t *)(sec + 8);
		int prot = PROT_READ | (flags >> 31 ? PROT_WRITE : 0) | (flags >> 29 & 1 ? PROT_EXEC : 0);
		if (n > size - rva) n = size - rva;
		mprotect(base + rva, n, prot);
	}
}

static int fs_entry = -1;

void enter_thread()
{
	Teb *t = (Teb *)calloc(1, sizeof(Teb));
	static uint8_t peb[0x1000];
	pthread_attr_t attr;
	void *lo;
	size_t size;
	pthread_getattr_np(pthread_self(), &attr);
	pthread_attr_getstack(&attr, &lo, &size);
	pthread_attr_destroy(&attr);
	t->seh = (SehFrame *)-1;
	t->stack_limit = lo;
	t->stack_base = (uint8_t *)lo + size;
	t->self = t;
	t->pid = getpid();
	t->tid = syscall(SYS_gettid);
	t->peb = peb;
	struct user_desc d = {};
	d.entry_number = fs_entry;
	d.base_addr = (uint32_t)t;
	d.limit = 0xFFFFF;
	d.seg_32bit = 1;
	d.limit_in_pages = 1;
	d.useable = 1;
	if (syscall(SYS_set_thread_area, &d)) die("set_thread_area: %s", strerror(errno));
	fs_entry = d.entry_number;
	guard_stack(t);
	WORD cw = 0x027F;
	asm volatile("movw %w0, %%fs\n\tfldcw %1" : : "r"(d.entry_number * 8 + 3), "m"(cw));
	thread_started(t);
}

void leave_thread()
{
	Teb *t = teb();
	thread_ended(t);
	release_stack(t);
	asm volatile("movw %w0, %%fs" : : "r"(0));
	free(t);
}

static bool lies_in(const char *path, const char *folder)
{
	size_t n = strlen(folder);
	return !strncmp(path, folder, n) && (!path[n] || path[n] == '/');
}

static void use_safe_library_folders(char **argv)
{
	const char *list = getenv("LD_LIBRARY_PATH");
	char game[PATH_MAX], real[PATH_MAX], *rest = list ? strdup(list) : nullptr;
	if (!rest || !getcwd(game, sizeof game)) return;
	size_t room = 1, n = 0;
	for (const char *c = list; *c; c++) room += *c == ':' || *c == ';' ? PATH_MAX : 0;
	char *safe = (char *)calloc(room + PATH_MAX, 1);
	while (char *folder = strsep(&rest, ":;")) {
		if (*folder != '/' || !realpath(folder, real) || lies_in(real, game) || lies_in(real, "/tmp") || strpbrk(real, ":;")) continue;
		n += sprintf(safe + n, "%s%s", n ? ":" : "", real);
	}
	if (!strcmp(safe, list)) return;
	setenv("LD_LIBRARY_PATH", safe, 1);
	argv[1] = image_path;
	execv("/proc/self/exe", argv);
	die("cannot start again without the unsafe folders in LD_LIBRARY_PATH: %s", strerror(errno));
}

int main(int argc, char **argv)
{
	if (argc < 2) die("usage: foehn PATH/TO/GAME.exe [arguments]");
	if (argc == 2 && !strcmp(argv[1], "--steam-check")) return check_steam();
	close_inherited_files();
	start_helper();
	start_signin_helper();
	start_steam_helper();
	clean_output();
	mallopt(M_MMAP_MAX, 0);
	mallopt(M_ARENA_MAX, 1);
	catch_faults();
	if (!realpath(argv[1], image_path)) die("cannot find %s", argv[1]);
	int fd = open(image_path, O_RDONLY | O_CLOEXEC);
	if (fd < 0) die("cannot open %s: %s", image_path, strerror(errno));
	image_base = modules[0].base = map_image(fd, image_path, &modules[0].size);
	if (!image_base) return 1;
	modules[0].path = image_path;
	char *copy = strdup(image_path);
	if (chdir(dirname(copy))) die("cannot enter the game folder");
	free(copy);
	use_safe_library_folders(argv);
	size_t n = snprintf(command_line, sizeof command_line, "\"%s\"", basename(image_path));
	for (int i = 2; i < argc && n < sizeof command_line; i++)
		n += snprintf(command_line + n, sizeof command_line - n, " %s", argv[i]);
	if (bind_imports(&modules[0], false) || !pe32(image_base, 0x28)) {
		refuse_image(image_path, "the file is damaged");
		return 1;
	}
	fix_game();
	protect_image(image_base, modules[0].size);
	keep_output_outside();
	raise_fence();
	run_program(image_base + pe32(image_base, 0x28));
}
