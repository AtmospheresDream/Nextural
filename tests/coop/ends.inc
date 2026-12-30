enum { LEGS = 8, REACH = 150 };

typedef struct {
    char map[64];
    float after, fire, spot[4];
    int put;
} leg_plan;

static void stand_at(vec to);
static vec along(vec from, float yaw, float reach);
static vec to_press(vec otherwise);
static void say_kinds(void);
static leg_plan legs[LEGS];
static int leg_count, act_count;
enum { ACTS = 160 };
static struct {
    float at;
    char what[16], map[64], only[64];
    int did;
} acts[ACTS];
static char act_map[64];

static void add_act(const char *value)
{
    if (act_count < ACTS && sscanf(value, "%f %15s %63s", &acts[act_count].at, acts[act_count].what, acts[act_count].map) > 1)
        snprintf(acts[act_count++].only, 64, "%s", act_map);
}

static void do_act(const char *what, const char *map)
{
    int *open = (int *)(uintptr_t)nx_addr_of("menu.open");
    float *hp = player_field("ent.hp", 4), yaw = 0;
    vec to = {0};
    nx_log("ends: %7.2f act %s %s at %.0f %.0f %.0f", (double)(coop_clock_us() / 1000 % 100000000) / 1000, what, map, (double)run.at.x, (double)run.at.y, (double)run.at.z);
    if (!strcmp(what, "menu"))
        *open = strcmp(map, "0") != 0;
    else if (!strcmp(what, "keys")) {
        nx_swap_import("DispatchMessageA", (nx_fn)game_dispatch);
        nx_swap_import("GetCursorPos", (nx_fn)game_cursor);
        if (!run.route && !plan.film && !strcmp(map, "live")) {
            nx.ctx->test_run = 0;
            nx_steps_background();
        }
    } else if (!strcmp(what, "end"))
        *(int *)(uintptr_t)nx_addr_of("level.end") = atoi(map);
    else if (!strcmp(what, "leave"))
        nx_session_leave();
    else if (!strcmp(what, "kick"))
        nx_session_kick((uint32_t)atoi(map));
    else if (!strcmp(what, "start"))
        nx_menu_start(map, 2);
    else if (!strcmp(what, "die") && hp)
        *hp = 0;
    else if (!strcmp(what, "keep"))
        run.keep = (float)atoi(map);
    else if (!strcmp(what, "use")) {
        look_at(to_press(along(run.at, 0, 100)));
        tap(USE);
    } else if (!strcmp(what, "go")) {
        float tilt = 0;
        if (sscanf(map, "%f,%f,%f,%f,%f", &to.x, &to.y, &to.z, &yaw, &tilt) >= 4) {
            stand_at(to);
            look(yaw, tilt);
        }
    } else if (!strcmp(what, "look")) {
        float tilt = 0;
        sscanf(map, "%f,%f", &yaw, &tilt);
        look(yaw, tilt);
    } else if (!strcmp(what, "take")) {
        nx_game_ent thing;
        float p[3];
        if (nx.api.find(nx.api.ctx, map, &thing, 1) && nx.api.ent_pos(nx.api.ctx, thing.index, p))
            stand_at((vec){p[0], p[1] + 40, p[2]});
        else
            nx_log("ends: no %s here", map);
    } else if (!strcmp(what, "tap"))
        tap(USE);
    else if (!strcmp(what, "jump"))
        tap(JUMP);
    else if (!strcmp(what, "fire"))
        press(FIRE, atoi(map));
    else if (!strcmp(what, "walk"))
        press(FORWARD, atoi(map));
    else if (!strcmp(what, "kill"))
        coop_record_kill();
    else if (!strcmp(what, "press") || !strcmp(what, "slay"))
        coop_record_send(atoi(map), strchr(map, ',') ? atoi(strchr(map, ',') + 1) : 0, what[0] == 's');
    else if (!strcmp(what, "save"))
        save_slot(atoi(map) & 7);
    else if (!strcmp(what, "load"))
        load_slot(atoi(map) & 7);
    else if (!strcmp(what, "near"))
        say_kinds();
    else if (!strcmp(what, "gift"))
        nx.api.player_give(nx.api.ctx, map, &(nx_game_ent){0});
    while (!strcmp(what, "wait") && nx_coop_patience(0) != atoi(map))
        nx_coop_patience(1);
}

static int together(void)
{
    static int met;
    if (!met && (plan.late || coop_together(plan.players)))
        met = 1;
    return met;
}

static void do_acts(uint64_t now)
{
    static uint64_t since;
    static char in[64];
    if (strcmp(in, nx.map)) {
        snprintf(in, sizeof in, "%s", nx.map);
        since = 0;
        press(FORWARD, 0);
    }
    if (!since && nx.ctx->in_level && !number("game.state", 0) && number("game.map_time", 0) > 0 && together())
        since = now;
    for (int i = 0; since && i < act_count; ++i)
        if (!acts[i].did && (!*acts[i].only || !strcmp(acts[i].only, nx.map)) && now - since > (uint64_t)(acts[i].at * 1000)) {
            acts[i].did = 1;
            do_act(acts[i].what, acts[i].map);
        }
}

static void add_leg(char *value)
{
    leg_plan *l = &legs[leg_count];
    if (leg_count == LEGS)
        return;
    memset(l, 0, sizeof *l);
    size_t n = strcspn(value, " ");
    snprintf(l->map, sizeof l->map, "%.*s", (int)n, value);
    value += n;
    l->after = (float)strtod(value, &value);
    l->fire = (float)strtod(value, &value);
    for (int i = 0; i < 4; ++i)
        l->spot[i] = (float)strtod(value, &value);
    ++leg_count;
}

static vec to_press(vec otherwise)
{
    float best = 400, p[3];
    vec at = otherwise;
    size_t n = nx.api.find(nx.api.ctx, "xSwitch", all, NX_COUNT(all));
    for (size_t i = 0; i < n; ++i)
        if (nx.api.ent_pos(nx.api.ctx, all[i].index, p) && flat(sub((vec){p[0], p[1], p[2]}, run.at)) < best) {
            at = (vec){p[0], p[1], p[2]};
            best = flat(sub(at, run.at));
        }
    return at;
}

static void say_kinds(void)
{
    char line[400] = "";
    size_t n = nx.api.find(nx.api.ctx, "*", all, NX_COUNT(all));
    for (size_t i = 0; i < n; ++i) {
        float p[3];
        const char *kind = nx.api.ent_kind(nx.api.ctx, all[i].index);
        if (!kind || !nx.api.ent_pos(nx.api.ctx, all[i].index, p) || strlen(line) > 340 ||
            (flat(sub((vec){p[0], p[1], p[2]}, run.at)) > 400 && strcmp(kind, "xSwitch")))
            continue;
        snprintf(line + strlen(line), sizeof line - strlen(line), " %s(%.0f %.0f %.0f)", kind, p[0], p[1], p[2]);
    }
    nx_log("ends: near me:%s", line);
}

static void write_down(const leg_plan *l)
{
    static int was_end = -99, was_state = -99, was_open = -99, was_alive = -99, was_keys = -99;
    static char was_map[64];
    static uint64_t said;
    int end = number("level.end", 0), state = number("game.state", 0), open = number("menu.open", 0);
    uint64_t now = coop_clock_us() / 1000;
    float *hp = player_field("ent.hp", 4);
    int *busy = player_field("player.busy_until", 4);
    int alive = hp ? *hp > 0 : -1;
    int keys = 100 * number("player.keys", 0) + 10 * number("player.keys", 1) + number("player.keys", 2);
    if (end == was_end && state == was_state && open == was_open && alive == was_alive && keys == was_keys && !strcmp(nx.map, was_map) &&
        now - said < 10000)
        return;
    said = now;
    was_end = end;
    was_state = state;
    was_open = open;
    was_alive = alive;
    was_keys = keys;
    snprintf(was_map, sizeof was_map, "%s", nx.map);
    nx_log("ends: %7.2f map=%s end=%d state=%d menu=%d/%d step=%d busy=%d hp=%.0f keys=%03d guns=%d%d%d%d at=%.0f %.0f %.0f%s",
           (double)(now % 100000000) / 1000, nx.map, end, state, open, number("menu.page", 0), number("game.map_time", 0),
           busy ? *busy : 0,
           hp ? (double)*hp : -1.0, keys, number("player.guns", 1), number("player.guns", 2), number("player.guns", 3), number("player.guns", 4),
           (double)run.at.x, (double)run.at.y, (double)run.at.z, l ? "" : " (no plan)");
}

static void ends_frame(void)
{
    static uint64_t ended, began, tapped_at;
    static char in[64];
    static int put, said;
    uint64_t now = coop_clock_us() / 1000;
    leg_plan *l = NULL;
    for (int i = 0; i < leg_count; ++i)
        if (!strcmp(legs[i].map, nx.map))
            l = &legs[i];
    write_down(l);
    coop_record_movers();
    do_acts(now);
    watch();
    if (strcmp(in, nx.map)) {
        snprintf(in, sizeof in, "%s", nx.map);
        began = ended = 0;
        put = said = 0;
        press(FIRE, 0);
        press(USE, 0);
    }
    if (!l)
        return;
    if (number("level.end", 0)) {
        if (!ended)
            ended = now;
        if (l->fire > 0 && now - ended > (uint64_t)(l->fire * 1000) && now - tapped_at > 700) {
            tapped_at = now;
            press(USE, 0);
            tap(FIRE);
            nx_log("ends: %7.2f fire", (double)(now % 100000000) / 1000);
        } else if (now - tapped_at > 200)
            press(FIRE, 0);
        return;
    }
    if (nx.ctx->in_level && !number("game.state", 0) && !began && together())
        began = now;
    if (!began || !player() || l->after <= 0 || now - began < (uint64_t)(l->after * 1000))
        return;
    if (!put++)
        stand_at((vec){l->spot[0], l->spot[1], l->spot[2]});
    look_at(to_press(along(run.at, l->spot[3], 100)));
    if (now - began < (uint64_t)(l->after * 1000) + 1500)
        return;
    if (!said++)
        say_kinds();
    press(USE, 0);
    if (now - tapped_at > 1000) {
        tapped_at = now;
        nx_log("ends: %7.2f press", (double)(now % 100000000) / 1000);
        tap(USE);
    }
}
