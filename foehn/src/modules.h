#pragma once
#include "foehn.h"
#include <stdarg.h>

struct TlsDirectory {
	uint32_t start, end, index, callbacks, zeros, flags;
};

struct Module {
	uint8_t *base;
	uint32_t size;
	char *path;
	bool attached, quiet;
	TlsDirectory tls;
};

static const int MAX_MODULES = 32;
static const uint32_t HEADER = 0x1000;
enum { MOD_NOT_FOUND = 126, BAD_EXE_FORMAT = 193 };
static const uintptr_t FILE_HANDLES = 0x30000;

extern Module modules[MAX_MODULES];
extern const Export module_exports[], module_dll_exports[], kernel_dll_exports[], msvcrt_exports[], winsock_exports[], fetch_exports[], signin_exports[], steam_exports[];

static inline uint32_t pe32(const uint8_t *base, uint32_t off) { return *(uint32_t *)(base + *(uint32_t *)(base + 0x3C) + off); }
static inline uint32_t pe_dir(const uint8_t *base, int i) { return pe32(base, 0x78 + 8 * i); }

static inline bool within(uint32_t size, uint32_t rva, uint64_t n) { return rva <= size && n <= size - rva; }
const char *image_text(const Module *m, uint32_t rva);

const Export *lookup(const char *name, bool for_dll);
uint8_t *map_image(int fd, const char *path, uint32_t *size);
DWORD bind_imports(const Module *m, bool for_dll);
void refuse_image(const char *path, const char *why);
void protect_image(uint8_t *base, uint32_t size);
void *low_map(size_t size, int prot);

Module *module_at(const void *p);
Module *load_module(const char *name);
void *module_export(Module *m, const char *name, int depth = 0);
bool is_native(const char *dll);
void thread_started(Teb *t);
void thread_ended(Teb *t);

bool resolve(const char *in, char *out);
bool resolve_name(const char *in, char *out);
int open_beneath(const char *path, int flags, int mode = 0);
bool stat_beneath(const char *path, int flags, struct stat64 *st);
HANDLE find_first(const char *spec, void *out, bool links);
int open_parent(const char *path, const char **base);
int open_shared(const char *path, int flags, int mode, bool writes, DWORD shared);
bool in_use(const char *path);
void fail();
size_t to_utf8(const uint16_t *in, char *out, size_t room);
size_t to_utf16(const char *in, uint16_t *out, size_t room);
void dos_path(const char *path, char *out, size_t room);
int format(char *out, size_t room, const char *fmt, va_list ap);
