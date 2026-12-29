#pragma once
#include <stddef.h>
#include <stdint.h>

#define API __attribute__((stdcall))

typedef uint32_t DWORD;
typedef uint16_t WORD;
typedef void *HANDLE;

#define INVALID_HANDLE ((HANDLE)-1)
#define ASK_MEMORY_MAP 0xC0686611

struct Export {
	const char *name;
	void *fn;
	bool stub;
};

#define FN(n) {#n, (void *)n, false}
#define STUB(n, ...) {#n, (void *)ret<__VA_ARGS__>, true}

template <int V, class... A> int API ret(A...) { return V; }

struct SehFrame {
	SehFrame *next;
	void *handler;
};

struct Teb {
	SehFrame *seh;
	void *stack_base;
	void *stack_limit;
	void *pad0[3];
	Teb *self;
	void *pad1;
	DWORD pid, tid;
	void *pad2;
	void **thread_data;
	void *peb;
	DWORD last_error;
	uint8_t pad3[0xE10 - 0x38];
	void *tls[64];
	uint8_t pad4[0x1000 - 0xE10 - 64 * 4];
};
static_assert(offsetof(Teb, self) == 0x18 && offsetof(Teb, tid) == 0x24 && offsetof(Teb, thread_data) == 0x2C && offsetof(Teb, peb) == 0x30 &&
	offsetof(Teb, last_error) == 0x34 && offsetof(Teb, tls) == 0xE10 && sizeof(Teb) == 0x1000, "TEB layout");

static inline Teb *teb()
{
	Teb *t;
	asm("movl %%fs:0x18, %0" : "=r"(t));
	return t;
}

void enter_thread();
bool outlived_game();
void leave_thread();
void guard_stack(Teb *t);
void release_stack(Teb *t);
void catch_faults();
void fix_game();
void raise_fence();
bool fence_helper(unsigned port, const char *curl);
bool fence_curl(const char *curl, const char *loader);
bool fence_steam_helper();
bool fence_steam(const char *library);
enum { HELPER_LINE = 3 };
void start_helper();
int settle_helper(int line, int game, const char *name);
void start_signin_helper();
void start_steam_helper();
int check_steam();
void clean_output();
void close_inherited_files();
void keep_output_outside();
[[noreturn]] void leave(int code);
enum { START_AGAIN = 75 };
int end_status(int code);
[[noreturn]] void run_program(void *entry);
bool close_object(HANDLE h);
bool watch_arrivals(int fd, HANDLE event);
bool tracing(const char *what);
void note(const char *what, const char *fmt, ...) __attribute__((format(printf, 2, 3)));
[[noreturn]] void die(const char *fmt, ...) __attribute__((format(printf, 1, 2)));

extern uint8_t *image_base;
extern bool closing;
extern char image_path[4096];
extern char command_line[4096];

extern const Export kernel_exports[], file_exports[], locale_exports[], seh_exports[], user_exports[], input_exports[], gl_exports[];
extern Export al_exports[];

void *find_export(const char *name);
void load_al();
void load_gl();
void *gl_extension(const char *name);
DWORD now_ms();
