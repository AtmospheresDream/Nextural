#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>
#include <drm_fourcc.h>
#include <linux/dma-buf.h>
#include <wayland-server.h>
#include <xkbcommon/xkbcommon.h>
#include "constraints.h"
#include "decoration.h"
#include "dmabuf.h"
#include "relative.h"
#include "xdg.h"

struct picture {
	struct wl_resource *self;
	int fd, width, height;
	uint32_t offset, stride;
};

struct surface {
	struct wl_resource *self, *buffer, *shell, *top;
	struct wl_list frames;
	int attached, shown, full;
};

static struct wl_display *display;
static struct wl_event_source *tick;
static struct wl_list waiting, pointers, keyboards, relatives;
static struct surface *window;
static struct picture *front;
static struct wl_resource *lock;
static dev_t card;
static int width = 1280, height = 960, table = -1, keymap_fd = -1, focused = 1, held;
static uint32_t keymap_size;
static double at_x = 100, at_y = 100;
static const uint32_t colours[] = {DRM_FORMAT_XRGB8888, DRM_FORMAT_ARGB8888};
enum { ROWS = 2 };

static int left(void) { return window && !window->full ? 128 : 0; }
static int top(void) { return window && !window->full ? 96 : 0; }

static void say(const char *format, ...)
{
	va_list list;
	va_start(list, format);
	vprintf(format, list);
	va_end(list);
	putchar('\n');
	fflush(stdout);
}

static uint32_t now(void)
{
	struct timespec t;
	clock_gettime(CLOCK_MONOTONIC, &t);
	return t.tv_sec * 1000 + t.tv_nsec / 1000000;
}

static uint32_t serial(void) { return wl_display_next_serial(display); }
static void destroy(struct wl_client *c, struct wl_resource *r) { wl_resource_destroy(r); }
static void unlink_self(struct wl_resource *r) { wl_list_remove(wl_resource_get_link(r)); }

static struct wl_resource *make(struct wl_client *c, const struct wl_interface *kind, int version, uint32_t id, const void *does, void *data, wl_resource_destroy_func_t end)
{
	struct wl_resource *r = wl_resource_create(c, kind, version, id);
	if (!r) {
		wl_client_post_no_memory(c);
		return NULL;
	}
	wl_resource_set_implementation(r, does, data, end);
	return r;
}

static void listed(struct wl_list *list, struct wl_resource *r) { if (r) wl_list_insert(list, wl_resource_get_link(r)); }

static int on_tick(void *data)
{
	struct wl_resource *r, *next;
	wl_resource_for_each_safe(r, next, &waiting) {
		wl_callback_send_done(r, now());
		wl_resource_destroy(r);
	}
	wl_event_source_timer_update(tick, 16);
	return 0;
}

static void configure(struct surface *s)
{
	struct wl_array states;
	int w = s->full ? width : 0, h = s->full ? height : 0;
	if (!s->top || !s->shell) return;
	wl_array_init(&states);
	if (focused) *(uint32_t *)wl_array_add(&states, 4) = XDG_TOPLEVEL_STATE_ACTIVATED;
	if (s->full) *(uint32_t *)wl_array_add(&states, 4) = XDG_TOPLEVEL_STATE_FULLSCREEN;
	xdg_toplevel_send_configure(s->top, w, h, &states);
	xdg_surface_send_configure(s->shell, serial());
	wl_array_release(&states);
}

static void frame_end(struct wl_resource *p) { if (wl_resource_get_version(p) >= 5) wl_pointer_send_frame(p); }

static void enter(int in)
{
	struct wl_resource *r;
	struct wl_array none;
	if (!window) return;
	wl_array_init(&none);
	wl_resource_for_each(r, &keyboards) {
		if (in) {
			wl_keyboard_send_enter(r, serial(), window->self, &none);
			wl_keyboard_send_modifiers(r, serial(), 0, 0, 0, 0);
		} else wl_keyboard_send_leave(r, serial(), window->self);
	}
	wl_resource_for_each(r, &pointers) {
		if (in) wl_pointer_send_enter(r, serial(), window->self, wl_fixed_from_double(at_x), wl_fixed_from_double(at_y));
		else wl_pointer_send_leave(r, serial(), window->self);
		frame_end(r);
	}
	if (lock && held != in) {
		held = in;
		if (in) zwp_locked_pointer_v1_send_locked(lock);
		else zwp_locked_pointer_v1_send_unlocked(lock);
		say("pointer %s", in ? "locked" : "unlocked");
	}
}

static void attach(struct wl_client *c, struct wl_resource *r, struct wl_resource *buffer, int32_t x, int32_t y)
{
	struct surface *s = wl_resource_get_user_data(r);
	s->buffer = buffer;
	s->attached = 1;
}

static void frame(struct wl_client *c, struct wl_resource *r, uint32_t id)
{
	struct surface *s = wl_resource_get_user_data(r);
	struct wl_resource *f = make(c, &wl_callback_interface, 1, id, NULL, NULL, unlink_self);
	if (f) wl_list_insert(s->frames.prev, wl_resource_get_link(f));
}

static const struct wl_buffer_interface buffer_does = {destroy};

static void commit(struct wl_client *c, struct wl_resource *r)
{
	struct surface *s = wl_resource_get_user_data(r);
	if (s->shell && s->top && !s->shown) configure(s), s->shown = 1;
	if (s->attached && s->buffer) {
		if (s->top && wl_resource_instance_of(s->buffer, &wl_buffer_interface, &buffer_does)) {
			struct picture *was = front;
			front = wl_resource_get_user_data(s->buffer);
			if (was && was != front) wl_buffer_send_release(was->self);
			if (!was || was->width != front->width || was->height != front->height) say("picture %dx%d", front->width, front->height);
			if (window != s) window = s, enter(focused);
		} else wl_buffer_send_release(s->buffer);
	}
	s->attached = 0;
	wl_list_insert_list(waiting.prev, &s->frames);
	wl_list_init(&s->frames);
}

static void four(struct wl_client *c, struct wl_resource *r, int32_t x, int32_t y, int32_t w, int32_t h) {}
static void object(struct wl_client *c, struct wl_resource *r, struct wl_resource *o) {}
static void number(struct wl_client *c, struct wl_resource *r, int32_t n) {}
static void unsigned_number(struct wl_client *c, struct wl_resource *r, uint32_t n) {}
static void two(struct wl_client *c, struct wl_resource *r, int32_t x, int32_t y) {}
static void text(struct wl_client *c, struct wl_resource *r, const char *t) {}
static void plain(struct wl_client *c, struct wl_resource *r) {}
static void menu(struct wl_client *c, struct wl_resource *r, struct wl_resource *seat, uint32_t n, int32_t x, int32_t y) {}
static void move(struct wl_client *c, struct wl_resource *r, struct wl_resource *seat, uint32_t n) {}
static void resize(struct wl_client *c, struct wl_resource *r, struct wl_resource *seat, uint32_t n, uint32_t edges) {}

static const struct wl_surface_interface surface_does = {destroy, attach, four, frame, object, object, commit, number, number, four, two};

static void surface_end(struct wl_resource *r)
{
	struct surface *s = wl_resource_get_user_data(r);
	struct wl_resource *f, *next;
	if (window == s) window = NULL;
	if (s->shell) wl_resource_set_user_data(s->shell, NULL);
	if (s->top) wl_resource_set_user_data(s->top, NULL);
	wl_resource_for_each_safe(f, next, &s->frames) wl_resource_destroy(f);
	free(s);
}

static void new_surface(struct wl_client *c, struct wl_resource *r, uint32_t id)
{
	struct surface *s = calloc(1, sizeof *s);
	if (!s) return wl_client_post_no_memory(c);
	wl_list_init(&s->frames);
	s->self = make(c, &wl_surface_interface, wl_resource_get_version(r), id, &surface_does, s, surface_end);
	if (!s->self) free(s);
}

static const struct wl_region_interface region_does = {destroy, four, four};
static void new_region(struct wl_client *c, struct wl_resource *r, uint32_t id) { make(c, &wl_region_interface, 1, id, &region_does, NULL, NULL); }
static const struct wl_compositor_interface compositor_does = {new_surface, new_region};

static void shell_end(struct wl_resource *r)
{
	struct surface *s = wl_resource_get_user_data(r);
	if (s) s->shell = NULL;
}

static void top_end(struct wl_resource *r)
{
	struct surface *s = wl_resource_get_user_data(r);
	if (s) s->top = NULL, s->shown = 0;
}

static void fullscreen(struct wl_client *c, struct wl_resource *r, struct wl_resource *output)
{
	struct surface *s = wl_resource_get_user_data(r);
	say("fullscreen on");
	if (s) s->full = 1, configure(s);
}

static void windowed(struct wl_client *c, struct wl_resource *r)
{
	struct surface *s = wl_resource_get_user_data(r);
	say("fullscreen off");
	if (s) s->full = 0, configure(s);
}

static void title(struct wl_client *c, struct wl_resource *r, const char *t) { say("title %s", t); }
static const struct xdg_toplevel_interface top_does = {destroy, object, title, text, menu, move, resize, two, two, plain, plain, fullscreen, windowed, plain};

static void get_top(struct wl_client *c, struct wl_resource *r, uint32_t id)
{
	struct surface *s = wl_resource_get_user_data(r);
	struct wl_resource *t = make(c, &xdg_toplevel_interface, wl_resource_get_version(r), id, &top_does, s, top_end);
	if (s) s->top = t;
}

static void get_popup(struct wl_client *c, struct wl_resource *r, uint32_t id, struct wl_resource *parent, struct wl_resource *place)
{
	wl_client_post_implementation_error(c, "no popups");
}

static const struct xdg_surface_interface shell_does = {destroy, get_top, get_popup, four, unsigned_number};

static void get_shell(struct wl_client *c, struct wl_resource *r, uint32_t id, struct wl_resource *surface)
{
	struct surface *s = wl_resource_get_user_data(surface);
	s->shell = make(c, &xdg_surface_interface, wl_resource_get_version(r), id, &shell_does, s, shell_end);
}

static void get_place(struct wl_client *c, struct wl_resource *r, uint32_t id) { wl_client_post_implementation_error(c, "no popups"); }
static const struct xdg_wm_base_interface base_does = {destroy, get_place, get_shell, unsigned_number};

static void picture_end(struct wl_resource *r)
{
	struct picture *p = wl_resource_get_user_data(r);
	if (front == p) front = NULL;
	if (p->fd >= 0) close(p->fd);
	free(p);
}

static void params_end(struct wl_resource *r)
{
	struct picture *p = wl_resource_get_user_data(r);
	if (p->fd >= 0) close(p->fd);
	free(p);
}

static void add(struct wl_client *c, struct wl_resource *r, int32_t fd, uint32_t plane, uint32_t offset, uint32_t stride, uint32_t hi, uint32_t lo)
{
	struct picture *p = wl_resource_get_user_data(r);
	if (plane || p->fd >= 0) {
		close(fd);
		return;
	}
	p->fd = fd;
	p->offset = offset;
	p->stride = stride;
}

static struct wl_resource *make_picture(struct wl_client *c, struct wl_resource *r, uint32_t id, int32_t w, int32_t h)
{
	struct picture *from = wl_resource_get_user_data(r), *p = malloc(sizeof *p);
	if (!p) return NULL;
	*p = *from;
	from->fd = -1;
	p->width = w;
	p->height = h;
	return p->self = make(c, &wl_buffer_interface, 1, id, &buffer_does, p, picture_end);
}

static void create(struct wl_client *c, struct wl_resource *r, int32_t w, int32_t h, uint32_t format, uint32_t flags)
{
	struct wl_resource *b = make_picture(c, r, 0, w, h);
	if (b) zwp_linux_buffer_params_v1_send_created(r, b);
}

static void create_now(struct wl_client *c, struct wl_resource *r, uint32_t id, int32_t w, int32_t h, uint32_t format, uint32_t flags) { make_picture(c, r, id, w, h); }
static const struct zwp_linux_buffer_params_v1_interface params_does = {destroy, add, create, create_now};

static void new_params(struct wl_client *c, struct wl_resource *r, uint32_t id)
{
	struct picture *p = calloc(1, sizeof *p);
	if (!p) return wl_client_post_no_memory(c);
	p->fd = -1;
	make(c, &zwp_linux_buffer_params_v1_interface, wl_resource_get_version(r), id, &params_does, p, params_end);
}

static const struct zwp_linux_dmabuf_feedback_v1_interface feedback_does = {destroy};

static void feedback(struct wl_client *c, struct wl_resource *r, uint32_t id)
{
	struct wl_resource *f = make(c, &zwp_linux_dmabuf_feedback_v1_interface, wl_resource_get_version(r), id, &feedback_does, NULL, NULL);
	struct wl_array device, rows;
	uint16_t row, *at;
	if (!f) return;
	wl_array_init(&device);
	wl_array_init(&rows);
	memcpy(wl_array_add(&device, sizeof card), &card, sizeof card);
	at = wl_array_add(&rows, ROWS * sizeof row);
	for (row = 0; row < ROWS; row++) at[row] = row;
	zwp_linux_dmabuf_feedback_v1_send_format_table(f, table, ROWS * 16);
	zwp_linux_dmabuf_feedback_v1_send_main_device(f, &device);
	zwp_linux_dmabuf_feedback_v1_send_tranche_target_device(f, &device);
	zwp_linux_dmabuf_feedback_v1_send_tranche_flags(f, 0);
	zwp_linux_dmabuf_feedback_v1_send_tranche_formats(f, &rows);
	zwp_linux_dmabuf_feedback_v1_send_tranche_done(f);
	zwp_linux_dmabuf_feedback_v1_send_done(f);
	wl_array_release(&device);
	wl_array_release(&rows);
}

static void surface_feedback(struct wl_client *c, struct wl_resource *r, uint32_t id, struct wl_resource *surface) { feedback(c, r, id); }
static const struct zwp_linux_dmabuf_v1_interface dmabuf_does = {destroy, new_params, feedback, surface_feedback};

static void set_cursor(struct wl_client *c, struct wl_resource *r, uint32_t n, struct wl_resource *surface, int32_t x, int32_t y)
{
	static int last = -1;
	if (last != !!surface) say("cursor %s", surface ? "shown" : "hidden");
	last = !!surface;
}

static const struct wl_pointer_interface pointer_does = {set_cursor, destroy};
static const struct wl_keyboard_interface keyboard_does = {destroy};
static void get_pointer(struct wl_client *c, struct wl_resource *r, uint32_t id) { listed(&pointers, make(c, &wl_pointer_interface, wl_resource_get_version(r), id, &pointer_does, NULL, unlink_self)); }

static void get_keyboard(struct wl_client *c, struct wl_resource *r, uint32_t id)
{
	struct wl_resource *k = make(c, &wl_keyboard_interface, wl_resource_get_version(r), id, &keyboard_does, NULL, unlink_self);
	if (!k) return;
	listed(&keyboards, k);
	wl_keyboard_send_keymap(k, WL_KEYBOARD_KEYMAP_FORMAT_XKB_V1, keymap_fd, keymap_size);
	if (wl_resource_get_version(k) >= 4) wl_keyboard_send_repeat_info(k, 0, 0);
}

static void no_touch(struct wl_client *c, struct wl_resource *r, uint32_t id) { wl_client_post_implementation_error(c, "no touch"); }
static const struct wl_seat_interface seat_does = {get_pointer, get_keyboard, no_touch, destroy};
static const struct wl_output_interface output_does = {destroy};

static const struct zwp_relative_pointer_v1_interface relative_does = {destroy};
static void get_relative(struct wl_client *c, struct wl_resource *r, uint32_t id, struct wl_resource *pointer) { listed(&relatives, make(c, &zwp_relative_pointer_v1_interface, 1, id, &relative_does, NULL, unlink_self)); }
static const struct zwp_relative_pointer_manager_v1_interface relatives_does = {destroy, get_relative};

static void lock_end(struct wl_resource *r)
{
	if (lock != r) return;
	lock = NULL;
	held = 0;
	say("pointer released");
}

static const struct zwp_locked_pointer_v1_interface locked_does = {destroy, two, object};
static const struct zwp_confined_pointer_v1_interface confined_does = {destroy, object};

static void lock_pointer(struct wl_client *c, struct wl_resource *r, uint32_t id, struct wl_resource *surface, struct wl_resource *pointer, struct wl_resource *region, uint32_t lifetime)
{
	lock = make(c, &zwp_locked_pointer_v1_interface, 1, id, &locked_does, NULL, lock_end);
	if (!lock || !focused) return;
	held = 1;
	zwp_locked_pointer_v1_send_locked(lock);
	say("pointer locked");
}

static void confine_pointer(struct wl_client *c, struct wl_resource *r, uint32_t id, struct wl_resource *surface, struct wl_resource *pointer, struct wl_resource *region, uint32_t lifetime)
{
	make(c, &zwp_confined_pointer_v1_interface, 1, id, &confined_does, NULL, NULL);
}

static const struct zwp_pointer_constraints_v1_interface constraints_does = {destroy, lock_pointer, confine_pointer};

static const struct zxdg_toplevel_decoration_v1_interface frame_does = {destroy, unsigned_number, plain};

static void get_frame(struct wl_client *c, struct wl_resource *r, uint32_t id, struct wl_resource *top)
{
	struct wl_resource *f = make(c, &zxdg_toplevel_decoration_v1_interface, 1, id, &frame_does, NULL, NULL);
	if (f) zxdg_toplevel_decoration_v1_send_configure(f, ZXDG_TOPLEVEL_DECORATION_V1_MODE_SERVER_SIDE);
}

static const struct zxdg_decoration_manager_v1_interface frames_does = {destroy, get_frame};

#define BIND(name, kind, does) static void bind_##name(struct wl_client *c, void *d, uint32_t v, uint32_t id) { make(c, &kind##_interface, v, id, &does, NULL, NULL); }
BIND(compositor, wl_compositor, compositor_does)
BIND(base, xdg_wm_base, base_does)
BIND(dmabuf, zwp_linux_dmabuf_v1, dmabuf_does)
BIND(relative, zwp_relative_pointer_manager_v1, relatives_does)
BIND(constraints, zwp_pointer_constraints_v1, constraints_does)
BIND(decoration, zxdg_decoration_manager_v1, frames_does)

static void bind_seat(struct wl_client *c, void *d, uint32_t v, uint32_t id)
{
	struct wl_resource *r = make(c, &wl_seat_interface, v, id, &seat_does, NULL, NULL);
	if (r) wl_seat_send_capabilities(r, WL_SEAT_CAPABILITY_POINTER | WL_SEAT_CAPABILITY_KEYBOARD);
}

static void bind_output(struct wl_client *c, void *d, uint32_t v, uint32_t id)
{
	struct wl_resource *r = make(c, &wl_output_interface, v, id, &output_does, NULL, NULL);
	if (!r) return;
	wl_output_send_geometry(r, 0, 0, 0, 0, 0, "none", "test", 0);
	wl_output_send_mode(r, WL_OUTPUT_MODE_CURRENT, width, height, 60000);
	if (v >= 2) wl_output_send_done(r);
}

static void save_picture(const char *path)
{
	static const unsigned char nothing[4];
	struct dma_buf_sync sync = {DMA_BUF_SYNC_START | DMA_BUF_SYNC_READ};
	size_t size = front ? front->offset + (size_t)front->stride * front->height : 0;
	unsigned char *from = front ? mmap(NULL, size, PROT_READ, MAP_SHARED, front->fd, 0) : MAP_FAILED;
	FILE *f = fopen(path, "wb");
	int x, y;
	if (from == MAP_FAILED || !f) {
		say("no picture: %s", strerror(errno));
		if (f) fclose(f);
		return;
	}
	ioctl(front->fd, DMA_BUF_IOCTL_SYNC, &sync);
	fprintf(f, "P6\n%d %d\n255\n", width, height);
	for (y = -top(); y < height - top(); y++)
		for (x = -left(); x < width - left(); x++) {
			const unsigned char *p = nothing;
			if (x >= 0 && y >= 0 && x < front->width && y < front->height) p = from + front->offset + (size_t)y * front->stride + x * 4;
			putc(p[2], f), putc(p[1], f), putc(p[0], f);
		}
	sync.flags = DMA_BUF_SYNC_END | DMA_BUF_SYNC_READ;
	ioctl(front->fd, DMA_BUF_IOCTL_SYNC, &sync);
	munmap(from, size);
	fclose(f);
	say("saved %s", path);
}

static void move_to(double x, double y)
{
	struct wl_resource *r;
	at_x = x, at_y = y;
	if (held) return;
	wl_resource_for_each(r, &pointers) {
		wl_pointer_send_motion(r, now(), wl_fixed_from_double(x), wl_fixed_from_double(y));
		frame_end(r);
	}
}

static void order(const char *line)
{
	struct wl_resource *r;
	char path[400];
	int a, b;
	if (sscanf(line, "key %d %d", &a, &b) == 2) {
		wl_resource_for_each(r, &keyboards) wl_keyboard_send_key(r, serial(), now(), a, b);
	} else if (sscanf(line, "button %d %d", &a, &b) == 2) {
		wl_resource_for_each(r, &pointers) wl_pointer_send_button(r, serial(), now(), a, b), frame_end(r);
	} else if (sscanf(line, "to %d %d", &a, &b) == 2) {
		move_to(a - left(), b - top());
	} else if (sscanf(line, "turn %d %d", &a, &b) == 2) {
		wl_fixed_t x = wl_fixed_from_int(a), y = wl_fixed_from_int(b);
		wl_resource_for_each(r, &relatives) zwp_relative_pointer_v1_send_relative_motion(r, 0, now(), x, y, x, y);
		wl_resource_for_each(r, &pointers) frame_end(r);
		if (!held) move_to(at_x + a, at_y + b);
	} else if (sscanf(line, "wheel %d", &a) == 1) {
		wl_resource_for_each(r, &pointers) {
			wl_pointer_send_axis_discrete(r, WL_POINTER_AXIS_VERTICAL_SCROLL, a);
			wl_pointer_send_axis(r, now(), WL_POINTER_AXIS_VERTICAL_SCROLL, wl_fixed_from_int(a * 10));
			frame_end(r);
		}
	} else if (sscanf(line, "focus %d", &a) == 1) {
		focused = a;
		enter(a);
		if (window) configure(window);
	} else if (sscanf(line, "shot %399s", path) == 1) save_picture(path);
	else if (!strcmp(line, "close")) {
		if (window && window->top) xdg_toplevel_send_close(window->top);
	} else say("unknown order %s", line);
}

static int on_order(int fd, uint32_t mask, void *data)
{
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
		order(line);
	}
	return 0;
}

static int on_signal(int number, void *data)
{
	wl_display_terminate(display);
	return 0;
}

static int in_memory(const void *data, size_t size)
{
	int fd = memfd_create("shared", MFD_CLOEXEC);
	return fd >= 0 && write(fd, data, size) == (ssize_t)size ? fd : -1;
}

static int make_tables(void)
{
	unsigned char rows[ROWS * 16] = {0};
	uint64_t layout = DRM_FORMAT_MOD_LINEAR;
	struct xkb_context *context = xkb_context_new(XKB_CONTEXT_NO_FLAGS);
	struct xkb_rule_names us = {.layout = "us"};
	struct xkb_keymap *map = context ? xkb_keymap_new_from_names(context, &us, XKB_KEYMAP_COMPILE_NO_FLAGS) : NULL;
	char *words = map ? xkb_keymap_get_as_string(map, XKB_KEYMAP_FORMAT_TEXT_V1) : NULL;
	int i;
	for (i = 0; i < ROWS; i++) {
		memcpy(rows + i * 16, &colours[i], 4);
		memcpy(rows + i * 16 + 8, &layout, 8);
	}
	table = in_memory(rows, sizeof rows);
	if (words) keymap_size = strlen(words) + 1, keymap_fd = in_memory(words, keymap_size);
	return table >= 0 && keymap_fd >= 0 ? 0 : -1;
}

int main(int argc, char **argv)
{
	const char *node = getenv("SHADE_GPU");
	struct wl_event_loop *loop;
	struct stat st;
	if (argc != 3 || sscanf(argv[2], "%dx%d", &width, &height) != 2) {
		fprintf(stderr, "usage: wayland SOCKET_NAME WIDTHxHEIGHT, orders on standard input\n");
		return 2;
	}
	if (!node) node = "/dev/dri/by-path/pci-0000:00:02.0-render";
	if (stat(node, &st) || make_tables() || !(display = wl_display_create()) || wl_display_add_socket(display, argv[1])) {
		perror("wayland");
		return 1;
	}
	card = st.st_rdev;
	wl_list_init(&waiting);
	wl_list_init(&pointers);
	wl_list_init(&keyboards);
	wl_list_init(&relatives);
	loop = wl_display_get_event_loop(display);
	wl_event_loop_add_signal(loop, 15, on_signal, NULL);
	wl_event_loop_add_signal(loop, 2, on_signal, NULL);
	fcntl(0, F_SETFL, fcntl(0, F_GETFL) | O_NONBLOCK);
	wl_event_loop_add_fd(loop, 0, WL_EVENT_READABLE, on_order, NULL);
	tick = wl_event_loop_add_timer(loop, on_tick, NULL);
	wl_event_source_timer_update(tick, 16);
	wl_display_init_shm(display);
	wl_global_create(display, &wl_compositor_interface, 4, NULL, bind_compositor);
	wl_global_create(display, &xdg_wm_base_interface, 1, NULL, bind_base);
	wl_global_create(display, &zwp_linux_dmabuf_v1_interface, 4, NULL, bind_dmabuf);
	wl_global_create(display, &wl_seat_interface, 5, NULL, bind_seat);
	wl_global_create(display, &wl_output_interface, 3, NULL, bind_output);
	wl_global_create(display, &zwp_relative_pointer_manager_v1_interface, 1, NULL, bind_relative);
	wl_global_create(display, &zwp_pointer_constraints_v1_interface, 1, NULL, bind_constraints);
	wl_global_create(display, &zxdg_decoration_manager_v1_interface, 1, NULL, bind_decoration);
	say("ready");
	wl_display_run(display);
	wl_display_destroy_clients(display);
	wl_display_destroy(display);
	return 0;
}
