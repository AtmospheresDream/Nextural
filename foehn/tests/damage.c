#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static uint8_t good[1 << 20], b[1 << 20];
static size_t size;
static const char *folder;

static uint32_t *header(uint32_t off) { return (uint32_t *)(b + *(uint32_t *)(b + 0x3C) + off); }
static uint16_t *half(uint32_t off) { return (uint16_t *)header(off); }
static uint32_t *section(void) { return header(24 + *half(20) + 8); }
static uint32_t image(void) { return (*header(0x50) + 0xFFF) & ~0xFFFu; }

static uint32_t *at(uint32_t rva)
{
	const uint32_t *s = section();
	for (int i = 0; i < *half(6); i++, s += 10)
		if (rva - s[1] < s[2]) return (uint32_t *)(b + s[3] + rva - s[1]);
	fprintf(stderr, "damage: no section holds %x\n", rva);
	exit(1);
}

static uint32_t *directory(int i) { return at(*header(0x78 + 8 * i)); }

static void save(int answer, const char *name)
{
	char path[4096];
	snprintf(path, sizeof path, "%s/%d-%s.dll", folder, answer, name);
	FILE *f = fopen(path, "wb");
	if (!f || fwrite(b, 1, size, f) != size || fclose(f)) exit(1);
	memcpy(b, good, sizeof b);
}

#define BAD(name, ...) do { __VA_ARGS__; save(193, name); } while (0)
#define LOADS(name, ...) do { __VA_ARGS__; save(42, name); } while (0)

int main(int argc, char **argv)
{
	FILE *f = argc == 3 ? fopen(argv[1], "rb") : NULL;
	if (!f || !(size = fread(good, 1, sizeof good, f)) || size == sizeof good) return 1;
	folder = argv[2];
	memcpy(b, good, sizeof b);
	const uint32_t whole = image(), base = *header(0x34);
	enum { EXPORTS, IMPORTS, RELOCATIONS = 5, THREADS = 9 };

	LOADS("unchanged", (void)0);
	BAD("base-all-ones", *header(0x34) = 0xFFFFFFFF);
	BAD("image-4g", *header(0x50) = 0xFFFFFFFF);
	BAD("image-empty", *header(0x50) = 0);
	BAD("entry-far", *header(0x28) = whole);
	BAD("header-far", *(uint32_t *)(b + 0x3C) = 0xFFFFFFF0);
	BAD("sections-65535", *half(6) = 0xFFFF);
	BAD("sections-behind-header", *half(20) = 0xFFFF);
	BAD("section-on-header", section()[1] = 0);
	BAD("section-far", section()[1] = 0xFFFFF000);
	BAD("section-cut", section()[0] = section()[2] = whole);

	BAD("relocations-size-wraps", *header(0xA4) = 0x1000 - *header(0xA0));
	BAD("relocations-far", *header(0xA0) = 0xFFFFFFF8);
	BAD("relocation-past-end", directory(RELOCATIONS)[0] = whole - 0x1000; ((uint16_t *)directory(RELOCATIONS))[4] = 0x3FFF);
	BAD("relocation-page-far", directory(RELOCATIONS)[0] = 0xFFFFF000);
	BAD("relocation-of-header", directory(RELOCATIONS)[0] = 0);
	BAD("relocation-block-far", directory(RELOCATIONS)[1] = 0xFFFFFFF0);

	BAD("imports-far", *header(0x80) = 0x70000000);
	BAD("imports-at-end", *header(0x80) = whole - 8);
	BAD("import-library-far", directory(IMPORTS)[3] = 0xFFFFFFF0);
	BAD("import-names-far", directory(IMPORTS)[0] = 0xFFFFFFFC);
	BAD("import-name-far", *at(directory(IMPORTS)[0]) = 0x7FFFFFFF);
	BAD("import-slots-far", directory(IMPORTS)[4] = 0x23C20FF8);
	BAD("import-slots-on-header", directory(IMPORTS)[4] = 0x3C);

	BAD("threads-far", *header(0xC0) = 0x60000000);
	BAD("threads-template-far", directory(THREADS)[0] = 0; directory(THREADS)[1] = 0xFFFFFFF0);
	BAD("threads-template-backwards", directory(THREADS)[1] = base);
	BAD("threads-index-far", directory(THREADS)[2] = base + whole);
	BAD("threads-index-on-header", directory(THREADS)[2] = base + 0x3C);
	BAD("threads-callbacks-far", directory(THREADS)[3] = base - 4);
	BAD("threads-zeros-4g", directory(THREADS)[4] = 0xFFFFFFF0);

	LOADS("exports-far", *header(0x78) = 0xFFFFFFF0);
	LOADS("exports-count-4g", directory(EXPORTS)[6] = 0xFFFFFFFF);
	LOADS("exports-ordinals-4g", directory(EXPORTS)[5] = 0xFFFFFFFF);
	LOADS("exports-names-far", directory(EXPORTS)[8] = 0x7FFFFFFC);
	LOADS("exports-numbers-far", directory(EXPORTS)[9] = 0x7FFFFFFC);
	LOADS("export-name-far", *at(directory(EXPORTS)[8]) = 0xFFFFFFFF);
	LOADS("export-far", *at(directory(EXPORTS)[7]) = 0xFFFFFFF0);
	for (char *s = (char *)b; s < (char *)b + size; s++)
		if (!memcmp(s, "KERNEL32.GetTickCount", 22)) strcpy(s, "42-loops.forwarded");
	save(42, "loops");
	size = 700;
	BAD("cut-short", (void)0);
	return 0;
}
