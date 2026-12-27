#include "addr.h"
#include "../src/sdl.h"
#include <dlfcn.h>
#include <fcntl.h>
#include <malloc.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static void *lib;
#define LOAD(n) static auto n = (decltype(&SDL_##n))dlsym(lib, "SDL_" #n)

struct Text {
	int pad;
	union {
		char here[16];
		const char *there;
	};
	uint32_t length, capacity;
	const char *c_str() const { return capacity < 16 ? here : there; }
};

struct Entity {
	uint8_t pad0[0x0C];
	float pos[3], speed[3];
	uint8_t pad1[0x30 - 0x24];
	float health, armour;
	int id;
	uint8_t pad2[0x50 - 0x3C];
	uint8_t removed;
	uint8_t pad3;
	uint8_t asleep;
	uint8_t pad7;
	uint8_t monster;
	uint8_t pad6[0x58 - 0x55];
	float heading;
	uint8_t pad4[0xD0 - 0x5C];
	float view[2];
	uint8_t pad5[0x164 - 0xD8];
	Text kind;
};
static_assert(offsetof(Entity, monster) == 0x54 && offsetof(Entity, view) == 0xD0 && offsetof(Entity, kind) == 0x164, "entity layout");

static Entity *find_player()
{
	int player = *(int *)0x65B908;
	Entity **e = *(Entity ***)0xD5E320, **end = *(Entity ***)0xD5E324;
	while (e < end && (!*e || (*e)->id != player)) e++;
	return e < end ? *e : nullptr;
}

static void print_world()
{
	Entity *p = find_player();
	const int *reserve = (int *)0x85D738, *owned = (int *)0x85D7B8, *clips = (int *)0x662DF0;
	int ammo = clips[0] + clips[4] + clips[5] + clips[6] + clips[7], guns = 0;
	for (int i = 0; i < 32; i++) ammo += i < 16 ? reserve[i] : 0, guns += owned[i] > 0;
	fprintf(stderr, "\nworld: %d %d %d %d %.0f %.0f %d %d %s\n", *(int *)0x7F7C84, *(int *)0x7F24F4, *(int *)0x7EF29C,
		*(int *)0x7EF298, p ? p->health : 0, p ? p->armour : 0, guns, ammo, ((Text *)0x65F318)->c_str());
}

extern uint32_t live_blocks[1 << 23];

static void go_to_map(const char *name)
{
	Text *now = (Text *)0x65F318;
	size_t n = strlen(name);
	if (n > now->capacity) {
		if (now->capacity >= 16) die("test: the name %s is too long", name);
		now->there = ((char *(*)(size_t))GAME_MALLOC)(64);
		now->capacity = 63;
	}
	strcpy((char *)now->c_str(), name);
	now->length = n;
	*(int *)0x7F7C84 = *(int *)0x7F24F4 = 0;
	*(uint8_t *)0x7F13DB = 0;
	*(int *)0x65B6A8 = -1;
	*(int *)0x7EF29C = -3;
	fprintf(stderr, "\nmap: %s\n", name);
}

static void print_heap(const char *file)
{
	FILE *f = *file == ' ' ? fopen(file + 1, "w") : nullptr;
	size_t game = 0;
	for (uint32_t i = 0; i < 1u << 28; i += live_blocks[i / 32] ? 1 : 32) {
		if (!(live_blocks[i / 32] >> i % 32 & 1)) continue;
		void *p = (void *)(i * 16);
		size_t n = malloc_usable_size(p);
		game += n;
		if (f) fprintf(f, "%p %zu %08x %08x %08x %08x\n", p, n, ((uint32_t *)p)[0], ((uint32_t *)p)[1], ((uint32_t *)p)[2], ((uint32_t *)p)[3]);
	}
	if (f) fclose(f);
	struct mallinfo2 m = mallinfo2();
	fprintf(stderr, "\nheap: %zu %zu %zu\n", game >> 10, (m.uordblks + m.hblkhd) >> 10, (m.arena + m.hblkhd) >> 10);
}

static void print_nearest(const char *wanted)
{
	Entity *p = find_player();
	float best = 1e30f;
	fprintf(stderr, "\nnearest:");
	Entity *found = nullptr;
	for (Entity **e = *(Entity ***)0xD5E320; p && e < *(Entity ***)0xD5E324; e++) {
		if (!*e || (*e)->removed || (*e)->kind.length > 64 || strncmp((*e)->kind.c_str(), wanted, strlen(wanted))) continue;
		float x = (*e)->pos[0] - p->pos[0], y = (*e)->pos[1] - p->pos[1], z = (*e)->pos[2] - p->pos[2], far = x * x + y * y + z * z;
		if (far < best) best = far, found = *e;
	}
	if (found) fprintf(stderr, " %s %.0f %.0f %.0f %.4f", found->kind.c_str(), found->pos[0] - p->pos[0], found->pos[1] - p->pos[1],
		found->pos[2] - p->pos[2], p->view[0]);
	fputc('\n', stderr);
}

static void print_monsters()
{
	Entity *p = find_player();
	for (Entity **e = *(Entity ***)0xD5E320; p && e < *(Entity ***)0xD5E324; e++) {
		if (!*e || *e == p || (*e)->removed || !(*e)->monster || (*e)->kind.length > 64) continue;
		fprintf(stderr, "\nmonster: %s at %.0f %.0f %.0f health %.0f asleep %d", (*e)->kind.c_str(), (*e)->pos[0], (*e)->pos[1], (*e)->pos[2], (*e)->health, (*e)->asleep);
	}
	fputc('\n', stderr);
}

static void slay()
{
	Entity *p = find_player();
	for (Entity **e = *(Entity ***)0xD5E320; p && e < *(Entity ***)0xD5E324; e++)
		if (*e && *e != p && !(*e)->removed && (*e)->monster) (*e)->health = 0;
}

static void heal()
{
	if (Entity *p = find_player()) p->health = 200;
}

static void print_state()
{
	int menu = *(int *)0x7F7C84, page = *(int *)0x7F24F4;
	Entity *p = find_player();
	if (!p) fprintf(stderr, "\nstate: %d %d\n", menu, page);
	else fprintf(stderr, "\nstate: %d %d %.3f %.3f %.3f %.4f %.4f %.4f\n", menu, page, p->pos[0], p->pos[1], p->pos[2],
		p->heading, p->view[0], p->view[1]);
}

#include "route.inc"
#include "keys.inc"

static bool watching;

static void watch_load()
{
	int now = *(int *)0x7EF29C;
	if (watching && !*(int *)0x7F7C84 && !now && find_player() && strncmp(((Text *)0x65F318)->c_str(), "menu", 4)) {
		watching = false;
		print_state();
		print_world();
		fprintf(stderr, "\nloaded: %d\n", *(int *)0x7EF298);
	}
}

static void print_quest()
{
	const int *items = (int *)0x85D8B8;
	int owned = 0;
	for (int i = 0; i < 32; i++) owned += items[i] > 0;
	fprintf(stderr, "\nquest: %d %d %d %d %d\n", *(int *)0x7EF240, owned, *(int *)0x65B89C, *(int *)0x7EF2B0, *(int *)0x9F8020);
}

static void print_cursor()
{
	LOAD(GetWindowPosition);
	int at[2] = {}, x = 0, y = 0;
	const Export *e = input_exports;
	while (strcmp(e->name, "GetCursorPos")) e++;
	((int(API *)(int *))e->fn)(at);
	if (main_window) GetWindowPosition(main_window->sdl, &x, &y);
	fprintf(stderr, "\ncursor: %d %d\n", at[0] - x, at[1] - y);
}

static void run(const char *line)
{
	LOAD(JoystickAttachVirtualEx);
	LOAD(JoystickDetachVirtual);
	LOAD(JoystickSetVirtualAxis);
	LOAD(JoystickSetVirtualButton);
	LOAD(JoystickOpen);
	static int device = -1;
	static SDL_Joystick *stick;
	int n, v;
	note("input", "test: %s", line);
	if (!strcmp(line, "state")) print_state();
	else if (!strcmp(line, "world")) print_world();
	else if (!strcmp(line, "screen")) fprintf(stderr, "\nscreen: %d %d %.2f %.2f\n", *(int *)0x65AE50, *(int *)0x65AE54, *(float *)0x7F7C8C, *(float *)0x65B6AC);
	else if (!strcmp(line, "quest")) print_quest();
	else if (!strcmp(line, "watch")) watching = true;
	else if (!strcmp(line, "cursor")) print_cursor();
	else if (!strncmp(line, "nearest ", 8)) print_nearest(line + 8);
	else if (!strcmp(line, "monsters")) print_monsters();
	else if (!strcmp(line, "slay")) slay();
	else if (!strcmp(line, "die") && find_player()) find_player()->health = 0;
	else if (!strcmp(line, "heal")) heal();
	else if (!strncmp(line, "heap", 4)) print_heap(line + 4);
	else if (!strncmp(line, "route ", 6)) start_route(line + 6);
	else if (!strncmp(line, "keys ", 5)) start_keys(line + 5);
	else if (!strncmp(line, "map ", 4)) go_to_map(line + 4);
	else if (!strcmp(line, "attach")) {
		SDL_VirtualJoystickDesc d = {};
		d.version = SDL_VIRTUAL_JOYSTICK_DESC_VERSION;
		d.type = SDL_JOYSTICK_TYPE_GAMECONTROLLER;
		d.naxes = SDL_CONTROLLER_AXIS_MAX;
		d.nbuttons = 15;
		d.vendor_id = 0x1209;
		d.product_id = 0xFEED;
		d.name = "Foehn test pad";
		device = JoystickAttachVirtualEx(&d);
		stick = JoystickOpen(device);
		for (int i = 4; i < 6; i++) JoystickSetVirtualAxis(stick, i, -32768);
	} else if (!strcmp(line, "detach")) JoystickDetachVirtual(device);
	else if (sscanf(line, "axis %d %d", &n, &v) == 2) JoystickSetVirtualAxis(stick, n, v);
	else if (sscanf(line, "button %d %d", &n, &v) == 2) JoystickSetVirtualButton(stick, n, v);
	else die("test: bad line %s", line);
}

void test_hook()
{
	if (!lib) lib = dlopen("libSDL2-2.0.so.0", RTLD_NOW);
	watch_load();
	follow_route();
	play_keys();
	static int fd = open(getenv("FOEHN_TEST") ?: "/dev/null", O_RDWR | O_NONBLOCK);
	static char line[512];
	static size_t used;
	char c;
	while (read(fd, &c, 1) == 1) {
		if (c != '\n') {
			if (used < sizeof line - 1) line[used++] = c;
			continue;
		}
		line[used] = 0;
		used = 0;
		run(line);
	}
}
