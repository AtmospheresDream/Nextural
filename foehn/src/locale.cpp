#include "foehn.h"
#include <stdio.h>
#include <string.h>

enum { UPPER = 1, LOWER = 2, DIGIT = 4, SPACE = 8, PUNCT = 16, CONTROL = 32, BLANK = 64, HEX = 128, ALPHA = 256, DEFINED = 512 };
enum { SMALL_BUFFER = 122, BAD_FLAGS = 1004, BAD_PARAMETER = 87 };

static const uint16_t ansi_high[32] = {
	0x20AC, 0x81, 0x201A, 0x192, 0x201E, 0x2026, 0x2020, 0x2021, 0x2C6, 0x2030, 0x160, 0x2039, 0x152, 0x8D, 0x17D, 0x8F,
	0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x2DC, 0x2122, 0x161, 0x203A, 0x153, 0x9D, 0x17E, 0x178,
};

static int refuse(DWORD error)
{
	teb()->last_error = error;
	return 0;
}

static uint16_t widen(uint8_t c) { return c >= 0x80 && c < 0xA0 ? ansi_high[c - 0x80] : c; }

static int narrow(uint16_t c)
{
	if (c < 0x80 || (c >= 0xA0 && c < 0x100)) return c;
	for (int i = 0; i < 32; i++)
		if (ansi_high[i] == c) return 0x80 + i;
	return -1;
}

static size_t length(const char *s) { return strlen(s); }

static size_t length(const uint16_t *s)
{
	size_t n = 0;
	while (s[n]) n++;
	return n;
}

static int API MultiByteToWideChar(DWORD, DWORD, const char *in, int n, uint16_t *out, int room)
{
	if (n < 0) n = length(in) + 1;
	if (!room) return n;
	if (n > room) return refuse(SMALL_BUFFER);
	for (int i = 0; i < n; i++) out[i] = widen(in[i]);
	return n;
}

static int API WideCharToMultiByte(DWORD, DWORD, const uint16_t *in, int n, char *out, int room, const char *spare, int *lost)
{
	if (n < 0) n = length(in) + 1;
	if (lost) *lost = 0;
	if (room && n > room) return refuse(SMALL_BUFFER);
	for (int i = 0; i < n; i++) {
		int c = narrow(in[i]);
		if (c < 0) {
			c = spare ? *spare : '?';
			if (lost) *lost = 1;
		}
		if (room) out[i] = c;
	}
	return n;
}

static uint16_t to_lower(uint16_t c)
{
	if ((c >= 'A' && c <= 'Z') || (c >= 0xC0 && c <= 0xDE && c != 0xD7)) return c + 32;
	return c == 0x178 ? 0xFF : c == 0x152 || c == 0x160 || c == 0x17D ? c + 1 : c;
}

static uint16_t to_upper(uint16_t c)
{
	if ((c >= 'a' && c <= 'z') || (c >= 0xE0 && c <= 0xFE && c != 0xF7)) return c - 32;
	return c == 0xFF ? 0x178 : c == 0x153 || c == 0x161 || c == 0x17E ? c - 1 : c;
}

static WORD kind(uint16_t c)
{
	WORD k = DEFINED;
	if (c < 0x20 || (c >= 0x7F && c < 0xA0)) k |= CONTROL;
	if ((c >= 9 && c <= 13) || c == ' ' || c == 0x85 || c == 0xA0) k |= SPACE;
	if (c == 9 || c == ' ' || c == 0xA0) k |= BLANK;
	if (c >= '0' && c <= '9') k |= DIGIT | HEX;
	if ((c | 32) >= 'a' && (c | 32) <= 'f') k |= HEX;
	if (to_lower(c) != c) k |= UPPER | ALPHA;
	if (to_upper(c) != c || c == 0xDF || c == 0x192 || c == 0xAA || c == 0xBA || c == 0xB5) k |= LOWER | ALPHA;
	if (c == 0x2C6) k |= ALPHA;
	if (c == 0xB2 || c == 0xB3 || c == 0xB9) k |= DIGIT | PUNCT;
	if (c == 0xAA || c == 0xBA || c == 0xB5) k |= PUNCT;
	if (c == 0xAD) k |= CONTROL | PUNCT;
	if (k == DEFINED && c != 0x20AC && c != 0x2DC && c != 0x2122) k |= PUNCT;
	return k;
}

static uint16_t wide(char c) { return widen(c); }
static uint16_t wide(uint16_t c) { return c; }
static void put(char *out, uint16_t c) { *out = narrow(c); }
static void put(uint16_t *out, uint16_t c) { *out = c; }

template <class T> static int kinds(DWORD what, const T *in, int n, WORD *out)
{
	if (what != 1) return refuse(BAD_FLAGS);
	if (n < 0) n = length(in) + 1;
	for (int i = 0; i < n; i++) out[i] = kind(wide(in[i]));
	return 1;
}

static int API GetStringTypeA(DWORD, DWORD what, const char *in, int n, WORD *out) { return kinds(what, in, n, out); }
static int API GetStringTypeW(DWORD what, const uint16_t *in, int n, WORD *out) { return kinds(what, in, n, out); }

template <class T> static int map_case(DWORD flags, const T *in, int n, T *out, int room)
{
	if (!in || !n) return refuse(BAD_PARAMETER);
	if (!(flags & 0x300) || flags & 0x400) return refuse(BAD_FLAGS);
	if (n < 0) n = length(in) + 1;
	if (!room) return n;
	if (n > room) return refuse(SMALL_BUFFER);
	for (int i = 0; i < n; i++) put(out + i, flags & 0x100 ? to_lower(wide(in[i])) : to_upper(wide(in[i])));
	return n;
}

static int API LCMapStringA(DWORD, DWORD flags, const char *in, int n, char *out, int room) { return map_case(flags, in, n, out, room); }
static int API LCMapStringW(DWORD, DWORD flags, const uint16_t *in, int n, uint16_t *out, int room) { return map_case(flags, in, n, out, room); }

static int weight(uint16_t c)
{
	WORD k = kind(c);
	return k & ALPHA ? 0x20000 | to_lower(c) : k & DIGIT ? 0x10000 | c : c;
}

template <class T> static int compare(DWORD flags, const T *a, int na, const T *b, int nb)
{
	if (!a || !b) return refuse(BAD_PARAMETER);
	if (na < 0) na = length(a);
	if (nb < 0) nb = length(b);
	int tie = 0;
	for (int i = 0; i < na && i < nb; i++) {
		uint16_t x = wide(a[i]), y = wide(b[i]);
		int d = weight(x) - weight(y);
		if (d) return d < 0 ? 1 : 3;
		if (!tie && x != y && !(flags & 1)) tie = x == to_lower(x) ? 1 : 3;
	}
	return na != nb ? na < nb ? 1 : 3 : tie ? tie : 2;
}

static int API CompareStringA(DWORD, DWORD flags, const char *a, int na, const char *b, int nb) { return compare(flags, a, na, b, nb); }
static int API CompareStringW(DWORD, DWORD flags, const uint16_t *a, int na, const uint16_t *b, int nb) { return compare(flags, a, na, b, nb); }

static int API GetLocaleInfoA(DWORD, DWORD what, char *out, int room)
{
	static const struct { DWORD what; const char *value; } info[] = {
		{0x01, "0409"}, {0x02, "English (United States)"}, {0x05, "1"}, {0x0B, "437"}, {0x0C, ","}, {0x0E, "."}, {0x0F, ","}, {0x10, "3;0"},
		{0x14, "$"}, {0x16, "."}, {0x17, ","}, {0x18, "3;0"}, {0x50, ""}, {0x51, "-"},
		{0x59, "en"}, {0x5A, "US"}, {0x1001, "English"}, {0x1002, "United States"}, {0x1004, "1252"},
	};
	for (auto &i : info)
		if (i.what == (what & 0xFFFF)) {
			int n = strlen(i.value) + 1;
			if (room && n > room) return refuse(SMALL_BUFFER);
			if (room) memcpy(out, i.value, n);
			return n;
		}
	note("locale", "no answer for locale question %x", what);
	return refuse(BAD_FLAGS);
}

static int API GetCPInfo(DWORD, uint8_t *out)
{
	memset(out, 0, 20);
	out[0] = 1;
	out[4] = '?';
	return 1;
}

const Export locale_exports[] = {
	FN(MultiByteToWideChar), FN(WideCharToMultiByte), FN(GetStringTypeA), FN(GetStringTypeW), FN(LCMapStringA), FN(LCMapStringW),
	FN(CompareStringA), FN(CompareStringW), FN(GetLocaleInfoA), FN(GetCPInfo),
	STUB(GetACP, 1252), STUB(GetOEMCP, 437), STUB(IsValidCodePage, 1, DWORD), STUB(GetConsoleCP, 1252), STUB(GetConsoleOutputCP, 1252),
	{},
};
