#include "foehn.h"
#include "address.h"
#include <string.h>

struct Fix {
	const char *what;
	uint32_t address, before;
	uint8_t after[24];
	int size;
};

static const Fix fixes[] = {
	{"music decoder closed twice", GAME_MUSIC_CLOSE_TAIL, 0x85F5103A,
		{0x83, 0xC4, 0x14, 0x5F, 0x5E, 0x31, 0xC0, 0xA3, 0x60, 0x83, 0x11, 0x01, 0x5B, 0xEB, 0x02, 0xCC, 0xC3, 0xA3, 0x34, 0x83, 0x11, 0x01, 0xC3}, 23},
};

static uint32_t digest(const uint8_t *p, int n)
{
	uint32_t h = 2166136261u;
	while (n--) h = (h ^ *p++) * 16777619u;
	return h;
}

void fix_game()
{
	uint32_t end = *(uint32_t *)(image_base + *(uint32_t *)(image_base + 0x3C) + 0x50);
	for (const Fix &f : fixes) {
		uint8_t *at = (uint8_t *)f.address;
		bool fits = at >= image_base && at + f.size <= image_base + end && digest(at, f.size) == f.before;
		if (fits) memcpy(at, f.after, f.size);
		note("fixes", "%s: %s", f.what, fits ? "fixed" : "not this program");
	}
}
