#pragma once
#include <stdint.h>

enum Mode {
	WHOLE, NO_LENGTH, CHUNKS, ENCODED, MISSING_FILE, MOVED, MOVED_AWAY, BROKEN_SERVER, PART, NOTHING,
	ONE_MORE, ENDLESS, CUT_OFF, DRIPS, SILENT, ENDLESS_HEAD, GARBAGE, HANGS_UP, LATE, TOO_MANY,
};
enum { LIST_SIZE = 5000, OPEN_SIZE = 524288 };

static inline uint8_t pattern(uint32_t i) { return (uint8_t)(i * 31 + (i >> 8) * 7 + (i >> 16)); }
