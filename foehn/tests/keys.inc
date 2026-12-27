struct Until {
	char what[8];
	char way;
	float value;
};

struct Line {
	int steps;
	uint32_t keys;
	bool aims, turns, points, tilts, hangs, hops, kicks;
	float yaw, pitch, point[3];
	Until until[4];
	int untils;
	char order[8], name[48];
	float at[4];
	int number;
};

static Line lines[2000];
static int line_count, line_now, line_ticks, list_missed;
static FILE *trace;
static float line_yaw, hang_at[3];
static const float DEGREES = 57.29578f;

static const struct {
	const char *word;
	int scancode, button;
} key_words[] = {
	{"w", SDL_SCANCODE_W, 0}, {"a", SDL_SCANCODE_A, 0}, {"s", SDL_SCANCODE_S, 0}, {"d", SDL_SCANCODE_D, 0},
	{"jump", SDL_SCANCODE_SPACE, 0}, {"duck", SDL_SCANCODE_C, 0}, {"sprint", SDL_SCANCODE_LSHIFT, 0}, {"use", SDL_SCANCODE_E, 0},
	{"kick", SDL_SCANCODE_Q, 0}, {"fire", 0, 1}, {"alt", 0, 3},
};

enum { JUMP = 1 << 4, KICK = 1 << 8 };

static float &body(Entity *p, int offset) { return *(float *)((char *)p + offset); }
static float feet(Entity *p) { return p->pos[1] - body(p, 0x244) / 2 - 16; }
static float pace(Entity *p) { return hypotf(p->speed[0], p->speed[2]) * 60; }
static bool grounded(Entity *p) { return !p->speed[1]; }

static float measured(Entity *p, const Line &l, const char *what)
{
	if (!strcmp(what, "far")) return far(p->pos, l.point);
	if (!strcmp(what, "x")) return p->pos[0];
	if (!strcmp(what, "y")) return feet(p);
	if (!strcmp(what, "z")) return p->pos[2];
	if (!strcmp(what, "v")) return pace(p);
	if (!strcmp(what, "up")) return p->speed[1] * 60;
	if (!strcmp(what, "hp")) return p->health;
	if (!strcmp(what, "ground")) return grounded(p);
	if (!strcmp(what, "air")) return !grounded(p);
	die("test: cannot measure %s", what);
}

static bool holds(Entity *p, const Line &l)
{
	for (int i = 0; i < l.untils; i++) {
		float v = measured(p, l, l.until[i].what);
		if (l.until[i].way == '<' ? v >= l.until[i].value : v <= l.until[i].value) return false;
	}
	return l.untils > 0;
}

static bool read_word(Line &l, const char *w)
{
	for (unsigned i = 0; i < sizeof key_words / sizeof *key_words; i++)
		if (!strcmp(w, key_words[i].word)) return l.keys |= 1u << i, true;
	if (sscanf(w, "yaw=%f", &l.yaw) == 1) return l.aims = true;
	if (sscanf(w, "turn=%f", &l.yaw) == 1) return l.turns = true;
	if (sscanf(w, "pitch=%f", &l.pitch) == 1) return l.tilts = true;
	if (sscanf(w, "to=%f,%f", l.point, l.point + 2) == 2) return l.points = true;
	if (!strcmp(w, "hang")) return l.hangs = true;
	if (!strcmp(w, "hop")) return l.hops = true;
	if (!strcmp(w, "kicks")) return l.kicks = true;
	if (l.untils == 4) return false;
	Until &u = l.until[l.untils];
	if (!strcmp(w, "ground") || !strcmp(w, "air")) strcpy(u.what, w), u.way = '>', u.value = 0.5f;
	else if (sscanf(w, "%7[a-z]%c%f", u.what, &u.way, &u.value) != 3 || (u.way != '<' && u.way != '>')) return false;
	return ++l.untils;
}

static void start_keys(const char *rest)
{
	char list[240], out[240] = "", text[400];
	if (sscanf(rest, "%239s %239s", list, out) < 1) die("test: bad keys");
	FILE *f = fopen(list, "r");
	if (!f) die("test: no list %s", list);
	line_count = line_now = line_ticks = list_missed = 0;
	for (int number = 1; fgets(text, sizeof text, f); number++) {
		char *w = strtok(text, " \t\r\n");
		if (!w || *w == '#') continue;
		if (line_count == 2000) die("test: %s is longer than 2000 lines", list);
		Line &l = lines[line_count++];
		l = {};
		l.number = number;
		if (*w >= '0' && *w <= '9') {
			l.steps = atoi(w);
			while ((w = strtok(nullptr, " \t\r\n")))
				if (!read_word(l, w)) die("test: line %d of %s: %s", number, list, w);
			continue;
		}
		snprintf(l.order, sizeof l.order, "%s", w);
		int n = 0;
		while ((w = strtok(nullptr, " \t\r\n"))) {
			char *end;
			float v = strtof(w, &end);
			if (!*end && n < 4) l.at[n++] = v;
			else snprintf(l.name, sizeof l.name, "%s", w);
		}
		if (strcmp(l.order, "put") && strcmp(l.order, "mark") && strcmp(l.order, "shot") && strcmp(l.order, "heal") && strcmp(l.order, "slay"))
			die("test: line %d of %s: %s", number, list, l.order);
	}
	fclose(f);
	if (trace) fclose(trace);
	trace = *out ? fopen(out, "w") : nullptr;
	if (trace) fprintf(trace, "step,line,x,y,z,vx,up,vz,speed,yaw,pitch,ground,height,slide,health\n");
	fprintf(stderr, "\nkeys: %d lines\n", line_count);
}

static void put(Entity *p, const float *at, float yaw)
{
	void **table = *(void ***)p;
	((void(__attribute__((thiscall)) *)(Entity *, float, float, float))table[42])(p, at[0], at[1], at[2]);
	static const int pushes[] = {0x18, 0x1C, 0x20, 0xD8, 0xDC, 0xE0};
	for (int o : pushes) body(p, o) = 0;
	p->view[0] = yaw / DEGREES;
	p->view[1] = 0;
}

static void say(const char *word, const Line &l, Entity *p)
{
	fprintf(stderr, "\n%s: %s line %d step %d at %.1f %.1f %.1f speed %.0f up %.0f yaw %.1f health %.0f %s\n", word, *l.name ? l.name : "-", l.number,
		*(int *)0x7EF298, p->pos[0], feet(p), p->pos[2], pace(p), p->speed[1] * 60, p->view[0] * DEGREES, p->health, grounded(p) ? "ground" : "air");
}

static void picture(const char *name)
{
	LOAD(GetWindowSize);
	auto gl = (void *(*)(const char *))dlsym(lib, "SDL_GL_GetProcAddress");
	auto read = (void (*)(int, int, int, int, unsigned, unsigned, void *))gl("glReadPixels");
	auto from = (void (*)(unsigned))gl("glReadBuffer");
	auto store = (void (*)(unsigned, int))gl("glPixelStorei");
	auto bind = (void (*)(unsigned, unsigned))gl("glBindFramebufferEXT");
	auto get = (void (*)(unsigned, int *))gl("glGetIntegerv");
	int bound = 0;
	get(0x8CAA, &bound);
	int w = 0, h = 0;
	GetWindowSize(main_window->sdl, &w, &h);
	uint8_t *rows = (uint8_t *)malloc(w * h * 3);
	bind(0x8CA8, 0);
	from(0x405);
	store(0xD05, 1);
	read(0, 0, w, h, 0x1907, 0x1401, rows);
	store(0xD05, 4);
	from(0x405);
	bind(0x8CA8, bound);
	char path[300];
	snprintf(path, sizeof path, "%s/%s.ppm", getenv("STUNT_PICTURES") ?: ".", name);
	FILE *f = fopen(path, "w");
	if (!f) die("test: cannot write %s", path);
	fprintf(f, "P6\n%d %d\n255\n", w, h);
	for (int y = h - 1; y >= 0; y--) fwrite(rows + y * w * 3, 3, w, f);
	fclose(f);
	free(rows);
}

static void hold_keys(uint32_t keys)
{
	for (unsigned i = 0; i < sizeof key_words / sizeof *key_words; i++) {
		bool down = keys >> i & 1;
		if (key_words[i].scancode) push_key(key_words[i].scancode, down);
		else push_button(key_words[i].button, down);
	}
}

static void turn_to(Entity *p, const Line &l)
{
	LOAD(PushEvent);
	float yaw = l.points ? atan2f(p->pos[0] - l.point[0], p->pos[2] - l.point[2]) : line_yaw;
	float dx = wrap(yaw - p->view[0]) / 0.0032f, dy = l.tilts ? (l.pitch / DEGREES - p->view[1]) / 0.0032f : 0;
	SDL_Event e = {};
	e.type = SDL_MOUSEMOTION;
	e.motion.xrel = -(int)lroundf(dx);
	e.motion.yrel = -(int)lroundf(dy);
	if (e.motion.xrel || e.motion.yrel) PushEvent(&e);
}

static void play_keys()
{
	static int last;
	int tick = *(int *)0x7EF298;
	if (line_now >= line_count || tick == last) return;
	last = tick;
	Entity *p = find_player();
	if (!p || *(int *)0x7F7C84 || *(int *)0x7EF29C || tick < 5) return hold_keys(0);
	if (trace)
		fprintf(trace, "%d,%d,%.2f,%.2f,%.2f,%.1f,%.1f,%.1f,%.1f,%.2f,%.2f,%d,%.0f,%d,%.0f\n", tick, lines[line_now].number, p->pos[0], feet(p), p->pos[2],
			p->speed[0] * 60, p->speed[1] * 60, p->speed[2] * 60, pace(p), p->view[0] * DEGREES, p->view[1] * DEGREES, grounded(p),
			body(p, 0x244), *(int *)((char *)p + 0x260), p->health);
	while (line_now < line_count) {
		Line &l = lines[line_now];
		if (*l.order) {
			if (!strcmp(l.order, "put")) put(p, l.at, l.at[3]);
			else if (!strcmp(l.order, "mark")) say("mark", l, p);
			else if (!strcmp(l.order, "shot")) picture(l.name);
			else if (!strcmp(l.order, "slay")) slay();
			else heal();
			line_now++;
			continue;
		}
		if (!line_ticks) {
			line_yaw = l.aims ? l.yaw / DEGREES : p->view[0] + (l.turns ? l.yaw / DEGREES : 0);
			for (int i = 0; i < 3; i++) hang_at[i] = i == 1 ? feet(p) : p->pos[i];
		}
		bool met = line_ticks && holds(p, l);
		if (met || line_ticks >= l.steps) {
			if (!met && l.untils) say("missed", l, p), list_missed++;
			line_now++;
			line_ticks = 0;
			continue;
		}
		if (l.hangs) put(p, hang_at, p->view[0] * DEGREES), p->view[1] = l.pitch / DEGREES;
		uint32_t keys = l.keys;
		if (l.hops && line_ticks % 4 == 0) keys |= JUMP;
		if (l.kicks && line_ticks % 32 < 2) keys |= KICK;
		hold_keys(keys);
		turn_to(p, l);
		line_ticks++;
		return;
	}
	hold_keys(0);
	if (trace) fclose(trace), trace = nullptr;
	fprintf(stderr, "\nplayed: %d missed\n", list_missed);
}
