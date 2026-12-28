#include "modules.h"
#include <alloca.h>
#include <ctype.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <locale.h>
#include <math.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <time.h>
#include <unistd.h>

#pragma GCC diagnostic ignored "-Wignored-attributes"

template <class F> struct Libc;
template <class R, class... A> struct Libc<R(A...)> {
	template <R (*F)(A...)> static R call(A... a) { return F(a...); }
};
template <class R, class... A> struct Libc<R(A...) noexcept> : Libc<R(A...)> {};

#define LIBC(n) {#n, (void *)Libc<decltype(n)>::call<n>, false}
#define LIBC_AS(name, n, R, ...) {name, (void *)Libc<R(__VA_ARGS__)>::call<n>, false}
#define OWN(n) {#n, (void *)crt_##n, false}

struct CrtFile {
	uint8_t raw[32];
};

struct OpenFile {
	CrtFile seen;
	pthread_mutex_t lock;
	FILE *file;
};

static CrtFile iob[3];
static int mb_cur_max = 1;

static bool is_standard(void *f) { return (uintptr_t)f - (uintptr_t)iob < sizeof iob; }

static FILE *stream(void *f)
{
	FILE *const standard[] = {stdin, stdout, stderr};
	return is_standard(f) ? standard[(CrtFile *)f - iob] : ((OpenFile *)f)->file;
}

static int crt_fclose(void *f)
{
	int bad = fclose(stream(f));
	if (!is_standard(f)) {
		pthread_mutex_destroy(&((OpenFile *)f)->lock);
		free(f);
	}
	return bad;
}

static int crt_ferror(void *f) { return ferror(stream(f)); }
static int crt_fflush(void *f) { return fflush(f ? stream(f) : nullptr); }
static int crt_fgetc(void *f) { return fgetc(stream(f)); }
static int crt_fputc(int c, void *f) { return fputc(c, stream(f)); }
static int crt_fputs(const char *s, void *f) { return fputs(s, stream(f)); }
static size_t crt_fread(void *p, size_t size, size_t n, void *f) { return fread(p, size, n, stream(f)); }
static size_t crt_fwrite(const void *p, size_t size, size_t n, void *f) { return fwrite(p, size, n, stream(f)); }
static int crt__fileno(void *f)
{
	FILE *s = stream(f);
	return s == stdout ? STDOUT_FILENO : s == stderr ? STDERR_FILENO : fileno(s);
}

static void init_recursive(pthread_mutex_t *m)
{
	pthread_mutexattr_t a;
	pthread_mutexattr_init(&a);
	pthread_mutexattr_settype(&a, PTHREAD_MUTEX_RECURSIVE);
	pthread_mutex_init(m, &a);
}

static const char *plain_mode(const char *in, char *out)
{
	int n = 0;
	for (; *in && n < 7; in++)
		if (*in != 't') out[n++] = *in;
	out[n] = 0;
	return out;
}

static void *crt__fdopen(int fd, const char *mode)
{
	char m[8];
	OpenFile *f = (OpenFile *)calloc(1, sizeof *f);
	if (!f || !(f->file = fdopen(fd, plain_mode(mode, m)))) return free(f), nullptr;
	init_recursive(&f->lock);
	return f;
}

static int refused()
{
	DWORD error = teb()->last_error;
	errno = error == 2 || error == 3 ? ENOENT : EACCES;
	return -1;
}

static int crt__open(const char *name, int flags, int mode)
{
	char path[PATH_MAX];
	if (!resolve_name(name, path)) return refused();
	int f = (flags & 3) | (flags & 8 ? O_APPEND : 0) | (flags & 0x100 ? O_CREAT : 0) | (flags & 0x200 ? O_TRUNC : 0) | (flags & 0x400 ? O_EXCL : 0);
	return open_beneath(path, f, !(flags & 0x100) ? 0 : mode & 0200 ? 0644 : 0444);
}

static int crt_remove(const char *name) { return ((int(API *)(const char *))find_export("DeleteFileA"))(name) ? 0 : refused(); }

static int crt__open_osfhandle(uintptr_t h, int) { return h - FILE_HANDLES < 0x10000 ? (int)(h - FILE_HANDLES) : -1; }

static char *linux_format(const char *in, char *out)
{
	char *o = out;
	while (*in) {
		if (*in != '%') {
			*o++ = *in++;
			continue;
		}
		*o++ = *in++;
		if (*in == '%') {
			*o++ = *in++;
			continue;
		}
		while (*in && strchr("-+ #0123456789.*", *in)) *o++ = *in++;
		if (!strncmp(in, "I64", 3)) *o++ = 'l', *o++ = 'l', in += 3;
		else if (!strncmp(in, "I32", 3)) in += 3;
		else if (*in == 'I') in++;
	}
	*o = 0;
	return out;
}

int format(char *out, size_t room, const char *fmt, va_list ap)
{
	return vsnprintf(out, room, linux_format(fmt, (char *)alloca(strlen(fmt) + 1)), ap);
}

static int crt__vsnprintf(char *out, size_t room, const char *fmt, va_list ap)
{
	va_list again;
	va_copy(again, ap);
	int n = format(out, room, fmt, ap);
	if (n >= 0 && (size_t)n >= room && room) {
		char *all = (char *)malloc(n + 1);
		format(all, n + 1, fmt, again);
		memcpy(out, all, room);
		free(all);
	}
	va_end(again);
	return n >= 0 && (size_t)n > room ? -1 : n;
}

static int crt__snprintf(char *out, size_t room, const char *fmt, ...)
{
	va_list ap;
	va_start(ap, fmt);
	int n = crt__vsnprintf(out, room, fmt, ap);
	va_end(ap);
	return n;
}

static int crt_vfprintf(void *f, const char *fmt, va_list ap)
{
	return vfprintf(stream(f), linux_format(fmt, (char *)alloca(strlen(fmt) + 1)), ap);
}

static size_t crt_wcslen(const uint16_t *s)
{
	size_t n = 0;
	while (s[n]) n++;
	return n;
}

static uint16_t *crt_wcscpy(uint16_t *to, const uint16_t *from) { return (uint16_t *)memcpy(to, from, (crt_wcslen(from) + 1) * 2); }
static uint16_t *crt_wcscat(uint16_t *to, const uint16_t *from) { return crt_wcscpy(to + crt_wcslen(to), from), to; }

static int fold(int c) { return c >= 'A' && c <= 'Z' ? c + 32 : c; }

static int compare(const uint16_t *a, const uint16_t *b, size_t n, bool any_case)
{
	for (; n; n--, a++, b++) {
		int x = any_case ? fold(*a) : *a, y = any_case ? fold(*b) : *b;
		if (x != y) return x < y ? -1 : 1;
		if (!x) break;
	}
	return 0;
}

static int crt_wcscmp(const uint16_t *a, const uint16_t *b) { return compare(a, b, SIZE_MAX, false); }
static int crt_wcsncmp(const uint16_t *a, const uint16_t *b, size_t n) { return compare(a, b, n, false); }
static int crt__wcsicmp(const uint16_t *a, const uint16_t *b) { return compare(a, b, SIZE_MAX, true); }

static const uint16_t *crt_wcsrchr(const uint16_t *s, uint16_t c)
{
	for (size_t n = crt_wcslen(s) + 1; n--;)
		if (s[n] == c) return s + n;
	return nullptr;
}

static unsigned long crt_wcstoul(const uint16_t *s, const uint16_t **end, int base)
{
	char text[80], *stop;
	int n = 0;
	while (n < 79 && s[n] && s[n] < 128) text[n] = s[n], n++;
	text[n] = 0;
	unsigned long v = strtoul(text, &stop, base);
	if (end) *end = s + (stop - text);
	return v;
}

static int crt_clock()
{
	static const DWORD start = now_ms();
	return now_ms() - start;
}

static int64_t crt__time64(int64_t *out)
{
	int64_t t = time(nullptr);
	if (out) *out = t;
	return t;
}

static size_t crt_strftime(char *out, size_t room, const char *fmt, const int *when)
{
	struct tm t = {};
	memcpy(&t, when, 9 * sizeof(int));
	return strftime(out, room, fmt, &t);
}

static const char *crt_setlocale(int, const char *) { return "C"; }

static void crt__initterm(void (**f)(), void (**end)())
{
	for (; f < end; f++)
		if (*f) (*f)();
}

static pthread_mutex_t locks[48];

static void crt__lock(int i)
{
	static pthread_once_t once = PTHREAD_ONCE_INIT;
	pthread_once(&once, [] {
		for (pthread_mutex_t &m : locks) init_recursive(&m);
	});
	pthread_mutex_lock(&locks[i % 48]);
}

static void crt__unlock(int i) { pthread_mutex_unlock(&locks[i % 48]); }

static void crt_abort() { die("a DLL called abort"); }
static void crt__amsg_exit(int n) { die("a DLL's C runtime failed to start (%d)", n); }
static void crt___setusermatherr(void *) {}

extern "C" int crt_setjmp3(void *, int, ...);
extern "C" void crt_longjmp(void *, int);
asm(R"(
.text
crt_setjmp3:
	movl 4(%esp), %eax
	movl %ebp, 0(%eax)
	movl %ebx, 4(%eax)
	movl %edi, 8(%eax)
	movl %esi, 12(%eax)
	movl %esp, 16(%eax)
	movl (%esp), %edx
	movl %edx, 20(%eax)
	movl %fs:0, %edx
	movl %edx, 24(%eax)
	movl $-1, 28(%eax)
	xorl %eax, %eax
	ret
crt_longjmp:
	movl 4(%esp), %edx
	movl 8(%esp), %eax
	testl %eax, %eax
	jnz 1f
	incl %eax
1:	movl 24(%edx), %ecx
	movl %ecx, %fs:0
	movl 0(%edx), %ebp
	movl 4(%edx), %ebx
	movl 8(%edx), %edi
	movl 12(%edx), %esi
	movl 16(%edx), %esp
	movl 20(%edx), %ecx
	movl %ecx, (%esp)
	ret
)");

const Export msvcrt_exports[] = {
	{"_iob", iob, false}, {"__mb_cur_max", &mb_cur_max, false},
	{"_setjmp3", (void *)crt_setjmp3, false}, {"longjmp", (void *)crt_longjmp, false},
	LIBC(malloc), LIBC(calloc), LIBC(realloc), LIBC(free), LIBC(memcmp), LIBC(memcpy), LIBC(memmove), LIBC(memset),
	LIBC(strcmp), LIBC(strcpy), LIBC(strcspn), LIBC(strerror), LIBC(strlen), LIBC(strncat), LIBC(strncmp), LIBC(strncpy), LIBC(strspn),
	LIBC(strtok),
	LIBC_AS("memchr", memchr, const void *, const void *, int, size_t), LIBC_AS("strchr", strchr, const char *, const char *, int),
	LIBC_AS("strrchr", strrchr, const char *, const char *, int), LIBC_AS("strstr", strstr, const char *, const char *, const char *),
	LIBC_AS("strpbrk", strpbrk, const char *, const char *, const char *),
	LIBC_AS("_stricmp", strcasecmp, int, const char *, const char *), LIBC_AS("_strnicmp", strncasecmp, int, const char *, const char *, size_t),
	LIBC(strtoul), LIBC_AS("_strtoui64", strtoull, unsigned long long, const char *, char **, int), LIBC(atoi), LIBC(getenv), LIBC(qsort),
	LIBC_AS("_hypot", hypot, double, double, double), LIBC(acos), LIBC(asin), LIBC(atan), LIBC(cosh), LIBC(sinh), LIBC(tan), LIBC(tanh), LIBC(log10),
	LIBC(isalnum), LIBC(isalpha), LIBC(iscntrl), LIBC(isgraph), LIBC(islower), LIBC(ispunct), LIBC(isspace), LIBC(isupper), LIBC(isxdigit),
	LIBC(tolower), LIBC(toupper), LIBC(localeconv), LIBC(time), LIBC(difftime), LIBC(gmtime), LIBC(localtime),
	LIBC_AS("_errno", __errno_location, int *), LIBC_AS("_close", close, int, int), LIBC_AS("_commit", fsync, int, int),
	LIBC_AS("_read", read, ssize_t, int, void *, size_t),
	OWN(fclose), OWN(ferror), OWN(fflush), OWN(fgetc), OWN(fputc), OWN(fputs), OWN(fread), OWN(fwrite), OWN(_fileno), OWN(_fdopen),
	OWN(_open), OWN(remove), OWN(_open_osfhandle), OWN(_vsnprintf), OWN(_snprintf), OWN(vfprintf),
	OWN(wcslen), OWN(wcscpy), OWN(wcscat), OWN(wcscmp), OWN(wcsncmp), OWN(_wcsicmp), OWN(wcsrchr), OWN(wcstoul),
	OWN(clock), OWN(_time64), OWN(strftime), OWN(setlocale), OWN(_initterm), OWN(_lock), OWN(_unlock),
	OWN(abort), OWN(_amsg_exit), OWN(__setusermatherr),
	{},
};
