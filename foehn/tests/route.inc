struct Step {
	char word[8];
	float at[3];
};

static Step steps[600];
static int step_count, step, step_ticks, foe, ignored[4096];
static float closest;
static int closest_tick;

static void push_key(int scancode, bool down)
{
	LOAD(PushEvent);
	LOAD(GetKeyFromScancode);
	static bool held[SDL_NUM_SCANCODES];
	if (held[scancode] == down) return;
	held[scancode] = down;
	SDL_Event e = {};
	e.type = down ? SDL_KEYDOWN : SDL_KEYUP;
	e.key.keysym.scancode = (SDL_Scancode)scancode;
	e.key.keysym.sym = GetKeyFromScancode((SDL_Scancode)scancode);
	PushEvent(&e);
}

static void push_button(int button, bool down)
{
	LOAD(PushEvent);
	static bool held[4];
	if (held[button] == down) return;
	held[button] = down;
	SDL_Event e = {};
	e.type = down ? SDL_MOUSEBUTTONDOWN : SDL_MOUSEBUTTONUP;
	e.button.button = button;
	PushEvent(&e);
}

static float wrap(float a) { return atan2f(sinf(a), cosf(a)); }
static float limit(float v, float top) { return v < -top ? -top : v > top ? top : v; }
static float far(const float *a, const float *b) { return hypotf(a[0] - b[0], a[2] - b[2]); }

static float face(Entity *p, const float *to, bool level)
{
	LOAD(PushEvent);
	float x = to[0] - p->pos[0], y = to[1] - p->pos[1] - 13, z = to[2] - p->pos[2];
	float yaw = wrap(atan2f(-x, -z) - p->view[0]), pitch = (level ? 0 : atan2f(y, hypotf(x, z))) - p->view[1];
	SDL_Event e = {};
	e.type = SDL_MOUSEMOTION;
	e.motion.xrel = -limit(yaw / 0.0032f * 0.5f, 250);
	e.motion.yrel = -limit(pitch / 0.0032f * 0.5f, 250);
	if (e.motion.xrel || e.motion.yrel) PushEvent(&e);
	return hypotf(yaw, pitch);
}

static void steer(Entity *p, const float *to, bool stop)
{
	float x = to[0] - p->pos[0], z = to[2] - p->pos[2], d = hypotf(x, z) + 0.01f, top = stop ? fminf(15, d * 0.08f) : 15;
	x = x / d * top / 0.92f - p->speed[0];
	z = z / d * top / 0.92f - p->speed[2];
	float n = hypotf(x, z), s = sinf(p->view[0]), c = cosf(p->view[0]);
	float ahead = n < 0.6f ? 0 : -(x * s + z * c) / n, right = n < 0.6f ? 0 : (x * c - z * s) / n;
	push_key(SDL_SCANCODE_W, ahead > 0.38f);
	push_key(SDL_SCANCODE_S, ahead < -0.38f);
	push_key(SDL_SCANCODE_D, right > 0.38f);
	push_key(SDL_SCANCODE_A, right < -0.38f);
}

static void let_go()
{
	static const int keys[] = {SDL_SCANCODE_W, SDL_SCANCODE_A, SDL_SCANCODE_S, SDL_SCANCODE_D, SDL_SCANCODE_SPACE, SDL_SCANCODE_E, SDL_SCANCODE_C};
	for (int k : keys) push_key(k, false);
	push_button(1, false);
	push_button(3, false);
}

static Entity *threat(Entity *p, float range, int tick, int patience)
{
	static int since;
	static float health, own;
	if (p->health < own) memset(ignored, 0, sizeof ignored);
	own = p->health;
	Entity *found = nullptr;
	for (Entity **e = *(Entity ***)0xD5E320; e < *(Entity ***)0xD5E324; e++) {
		if (!*e || *e == p || (*e)->removed || (*e)->asleep || !(*e)->monster || (*e)->health <= 0 || ignored[(*e)->id & 4095] > tick) continue;
		float d = far((*e)->pos, p->pos);
		if (d < range && fabsf((*e)->pos[1] - p->pos[1]) < 900) range = d, found = *e;
	}
	if (!found) return nullptr;
	if (found->id != foe || found->health < health || tick < since) foe = found->id, health = found->health, since = tick;
	if (tick - since > patience) ignored[foe & 4095] = tick + 3000;
	return found;
}

static void start_route(const char *line)
{
	char path[480];
	int from = 0;
	if (sscanf(line, "%479s %d", path, &from) < 1) die("test: bad route");
	FILE *f = fopen(path, "r");
	if (!f) die("test: no route %s", path);
	char text[200];
	for (step_count = 0; step_count < 600 && fgets(text, sizeof text, f);) {
		Step &s = steps[step_count];
		s = {};
		if (sscanf(text, "%7s %f %f %f", s.word, s.at, s.at + 1, s.at + 2) >= 1 && s.word[0] != '#') step_count++;
	}
	fclose(f);
	memset(ignored, 0, sizeof ignored);
	foe = 0;
	step = from;
	step_ticks = 0;
	fprintf(stderr, "\nroute: %d steps from %d\n", step_count, from);
	if (step >= step_count) fprintf(stderr, "\ndone: %d\n", step);
}

static void end_step(const char *how, Entity *p)
{
	fprintf(stderr, "\n%s: %d %s %.0f %.0f %.0f at %.0f %.0f %.0f health %.0f after %d\n", how, step, steps[step].word, steps[step].at[0],
		steps[step].at[1], steps[step].at[2], p->pos[0], p->pos[1], p->pos[2], p->health, step_ticks);
	step++;
	step_ticks = -1;
	push_key(SDL_SCANCODE_SPACE, false);
	push_key(SDL_SCANCODE_E, false);
	push_button(1, false);
	push_button(3, false);
	bool on = !strcmp(how, "step") || !strcmp(how, "skip");
	if (!on || step >= step_count) {
		let_go();
		if (on) fprintf(stderr, "\ndone: %d\n", step);
		step_count = 0;
	}
}

static void walk(Entity *p, const Step &s, int tick)
{
	bool stop = !strcmp(s.word, "at"), hop = !strcmp(s.word, "hop"), leap = !strcmp(s.word, "leap");
	float d = far(s.at, p->pos), rise = s.at[1] + 128 - p->pos[1];
	if (step_ticks == 0 || d < closest - 4) closest = d, closest_tick = step_ticks;
	int stuck = step_ticks - closest_tick;
	Entity *e = threat(p, 1800, tick, 40);
	push_button(1, e && face(p, e->pos, false) < 0.05f + 40 / (far(e->pos, p->pos) + 1));
	if (!e && d > 20) face(p, s.at, true);
	float to[3] = {s.at[0], s.at[1], s.at[2]};
	if (rise < -100 && !stop && step) {
		const float *was = steps[step - 1].at;
		float long_way = far(was, to) + 0.01f;
		for (int i = 0; i < 3; i += 2) to[i] += (s.at[i] - was[i]) / long_way * 70;
	}
	steer(p, to, stop);
	push_key(SDL_SCANCODE_SPACE, (hop && d < 190 && step_ticks % 50 < 5) || (leap && step_ticks < 6) || (stuck > 90 && stuck % 60 < 5));
	push_key(SDL_SCANCODE_E, !stop && stuck > 30 && stuck % 60 >= 30 && stuck % 60 < 36);
	if (d < (stop ? 14 : 56) && fabsf(rise) < 100 && (!stop || hypotf(p->speed[0], p->speed[2]) < 1)) end_step("step", p);
	else if (step_ticks > 1500) end_step("stuck", p);
}

static void follow_route()
{
	static int last;
	int tick = *(int *)0x7EF298;
	if (step >= step_count || tick == last) return;
	last = tick;
	Entity *p = find_player();
	if (!p || *(int *)0x7F7C84 || *(int *)0x7EF29C || tick < 30) return let_go();
	const Step &s = steps[step];
	const char *w = s.word;
	bool low = !strcmp(w, "low");
	push_key(SDL_SCANCODE_C, low);
	static int aid;
	if (tick < aid || tick > aid + 120) aid = p->health < 80 ? tick : -200;
	push_key(SDL_SCANCODE_TAB, tick - aid < 4);
	if (low || !strcmp(w, "go") || !strcmp(w, "at") || !strcmp(w, "hop") || !strcmp(w, "leap")) walk(p, s, tick);
	else if (!strcmp(w, "use")) {
		static int aimed;
		if (step_ticks == 0) aimed = 0, let_go();
		aimed = face(p, s.at, false) < 0.04f ? aimed + 1 : aimed;
		push_key(SDL_SCANCODE_E, aimed > 10 && aimed < 18);
		if (aimed > 40) end_step("step", p);
		else if (step_ticks > 600) end_step("stuck", p);
	} else if (!strcmp(w, "shoot") || !strcmp(w, "throw")) {
		if (step_ticks == 0) let_go();
		push_button(*w == 't' ? 3 : 1, face(p, s.at, false) < 0.04f);
		if (step_ticks > 150) end_step("step", p);
	} else if (!strcmp(w, "clear")) {
		static int quiet;
		if (step_ticks == 0) quiet = 0, let_go();
		Entity *e = threat(p, s.at[0], tick, 150);
		quiet = e ? 0 : quiet + 1;
		push_button(1, e && face(p, e->pos, false) < 0.05f + 40 / (far(e->pos, p->pos) + 1));
		if (s.at[1]) {
			push_key(SDL_SCANCODE_A, e && step_ticks % 60 < 25);
			push_key(SDL_SCANCODE_D, e && step_ticks % 60 >= 30 && step_ticks % 60 < 55);
		}
		if (quiet > 60 || step_ticks > 2400) end_step("step", p);
	} else if (!strcmp(w, "rise")) {
		if (step_ticks == 0) let_go();
		Entity *e = threat(p, 1800, tick, 40);
		push_button(1, e && face(p, e->pos, false) < 0.05f + 40 / (far(e->pos, p->pos) + 1));
		if (fabsf(p->pos[1] - 128 - s.at[0]) < 40 && fabsf(p->speed[1]) < 1) end_step("step", p);
		else if (step_ticks > 1200) end_step("stuck", p);
	} else if (!strcmp(w, "wait")) {
		let_go();
		if (step_ticks >= s.at[0]) end_step("step", p);
	} else if (!strcmp(w, "key")) {
		let_go();
		push_key((int)s.at[0], step_ticks > 5 && step_ticks < 10);
		if (step_ticks > 50) end_step("step", p);
	} else if (!strcmp(w, "save") && step_ticks == 0 && p->health < 100) end_step("skip", p);
	else if (!strcmp(w, "save")) {
		let_go();
		push_key(SDL_SCANCODE_F6, step_ticks > 5 && step_ticks < 10);
		if (step_ticks > 90) end_step("step", p);
	} else if (!strcmp(w, "pause")) end_step("pause", p);
	else die("test: unknown step %s", w);
	step_ticks++;
}
