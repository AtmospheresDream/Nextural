enum beast_row {
    THINK,
    TEAM,
    RACE,
    OWNER,
    STATE,
    STATE_TIME,
    TURN,
    AIM_PITCH,
    AIM_ROLL,
    ROW,
    ROW_LAST,
    ROW_SPEED,
    ROW_DONE,
    BLEND_FRAME,
    BLEND_LEFT,
    ROTATION,
    SCALE,
    TINT,
    LIT_SHOT,
    LIT_HIT,
    SHOWN,
    GUN_GONE,
    HEAD_GONE,
    HEAD_BONE,
    PULSE,
    AIM_PLACE,
    AIM_VALID,
    SPEED,
    GIB_HP,
    DAMAGE,
    FN_UPDATE,
    FN_HURT,
    FN_PUSH,
    FN_LINK,
    FN_STEP,
    FN_FIRE,
    FN_SET_STATE,
    FN_KILL,
    FN_PLACE,
    KILL_HOOK,
    HURT_HOOK,
    FISH_HOOK,
    BEAST_ROWS
};

static const char *const beast_ids[BEAST_ROWS] = {
    "ent.think",      "ent.team",      "ent.race",       "ent.owner",      "ent.state",      "ent.state_time",
    "ent.turn",       "ent.aim_pitch", "ent.aim_roll",   "ent.anim_first", "ent.anim_last",  "ent.anim_speed",
    "ent.anim_done",  "ent.blend_frame", "ent.blend_left", "ent.rotation", "ent.scale",      "ent.tint",
    "ent.lit_shot",   "ent.lit_hit",   "ent.shown",      "ent.gun_gone",   "ent.head_gone",  "ent.head_bone",
    "ent.pulse",      "ent.aim_place", "ent.aim_valid",  "ent.speed",      "ent.gib_hp",     "ent.base_damage",
    "vt.update",      "vt.hurt",       "vt.push",        "vt.link",        "vt.step_anim",   "vt.fire",
    "vt.set_state",   "vt.kill",       "vt.place",       "beast.kill",     "beast.hurt",     "beast.hurt_fish"};

enum { ARMOUR = 0x34, SHOT_POWER = 0x70, SHOT_FLOW = 0x88, SHOT_PELLET = 0x1cc, BLOCK = 0x358, BLOCK_PARTS = 0x3e8 };
enum { DYING = -1, LYING = -3, BLOWN_UP = -500, DORMANT = 3500, NAMES_HEARD = 192 };

typedef struct {
    uint32_t w[NX_GSTR_SIZE / 4];
} by_value;
typedef uint32_t(ENGINE_THISCALL *hurt_fn)(uint32_t, float, int32_t, int32_t);
typedef uint32_t(ENGINE_THISCALL *bone_fn)(uint32_t, int32_t, float);
typedef uint32_t(ENGINE_THISCALL *kill_fn)(uint32_t);
typedef uint32_t (*sound_fn)(by_value, float, float, float, float);

static uint32_t row[BEAST_ROWS];
static int beasts_on, own_call, quiet;
static nx_beast_watch watch;
static nx_fn orig_hurt, orig_fish, orig_bone, orig_beast_kill, orig_sound;
static nx_game_ent struck;
static nx_game_ent head_attacker;
static uint32_t muted;
static int want_damage, want_death;

typedef struct running_hit {
    uint32_t ptr;
    nx_game_ent target, attacker;
    struct running_hit *prev;
    uint8_t removed;
} running_hit;

static running_hit *running;
static uint32_t original_hurt(uint32_t table);
static nx_game_ent attacker_id(uint32_t id);
static void look(live_ent *e, nx_game_ent killer);
static void died(live_ent *e, nx_game_ent killer);
static void killed(live_ent *e);
static int begin_hit(running_hit *hit, live_ent *e, nx_game_ent attacker, const char *kind, float *amount);
static void end_hit(running_hit *hit);
static int adding(uint32_t ptr);
static const nx_shot *dressing;
static uint32_t shooter, dressed;
static struct {
    char name[33];
    int known;
} heard_names[NAMES_HEARD];
static size_t nheard;

static void beasts_init(void)
{
    beasts_on = 1;
    for (int i = 0; i < BEAST_ROWS; ++i)
        if (!(row[i] = nx_addr_of(beast_ids[i])))
            beasts_on = 0;
    for (int i = KILL_HOOK; i <= FISH_HOOK; ++i)
        beasts_on &= nx_hook_ok(beast_ids[i]);
    beasts_on &= nx_hook_ok("beast.hurt_bone") && nx_hook_ok("sound.play_at");
}

static int beasts_ready(void)
{
    return beasts_on && orig_hurt && orig_fish && orig_bone && orig_beast_kill && orig_sound;
}

void nx_engine_beast_watch(const nx_beast_watch *w) { watch = w ? *w : (nx_beast_watch){0}; }

static class_name *beast_class(live_ent *e)
{
    static const struct {
        const char *kind;
        uint16_t at[3];
    } parts[] = {{"xLargeBloop", {0x3dc, 0x3e4, 0}},
                 {"xBrainPrime", {0x3d8, 0x3dc, 0x3e0}},
                 {"xFloater", {0x3d8, 0x3dc, 0x3e0}},
                 {"xBruteMini", {0x3dc, 0, 0}}};
    uint32_t kill;
    class_name *c = e->class;
    if (c)
        return c->beast > 0 ? c : NULL;
    if (!row[FN_KILL] || !row[KILL_HOOK] || !(c = entity_class(e)))
        return NULL;
    if (!c->beast) {
        const char *kind = runtime_class(e, c);
        if (!kind)
            return NULL;
        c->beast = read_at(c->vtable, row[FN_KILL], &kill, 4) && kill == row[KILL_HOOK] ? 1 : -1;
        c->monster = c->beast > 0 && strcmp(kind, "xRandEn") && strcmp(kind, "xSpLaser");
        c->fish = !strcmp(kind, "xFish");
        c->spider = !strcmp(kind, "xSpiderBomb");
        c->burst = !strcmp(kind, "xDeepMine") || !strcmp(kind, "xZombieCow");
        for (size_t i = 0; i < sizeof parts / sizeof *parts; ++i)
            if (!strcmp(kind, parts[i].kind))
                memcpy(c->parts, parts[i].at, sizeof c->parts);
    }
    e->class = c;
    return c->beast > 0 ? c : NULL;
}

int nx_engine_is_beast(const char *kind)
{
    static const char *const ordinary[] = {
        "xBrute",        "xBruteMini",      "xBruteGreen",     "xBruteShot",       "xBruteLaunch",
        "xBruteFlame",   "xFemBrute",       "xFemMach",        "xFemRocket",       "xFemHoming",
        "xFemFlame",     "xFemInvis",       "xFemShot",        "xFemLaunch",       "xJumpBrute",
        "xJumpBruteInvis", "xJumpBruteMach", "xJumpBruteLaunch", "xJumpBruteShot", "xJumpBruteFlame",
        "xSawBot",       "xGunBot",         "xFlameBot",       "xRocketBot",       "xLaunchBot",
        "xPlasmBot",     "xOrbBot",         "xSkullBot",       "xWasp",            "xWaspNest",
        "xInvader",      "xDinoJump",       "xDinoSmall",      "xDinoBlue",        "xDinoShade",
        "xBloop",        "xMiniBloop",      "xRocketSlug",     "xRocketSlugSmall", "xFloater",
        "xBigEye",       "xSmallEye",       "xLizard",         "xLizardRed",       "xInsect",
        "xBigInsect",    "xMonstHand",      "xMonstHandLeft",  "xSuperCreep",      "xSpLaser",
        "xBrainSucker",  "xUndead",         "xHollow",         "xSpiderBomb",      "xTurret",
        "xCeilTurret",   "xShark",          "xJelly",          "xDeepMine",        "xGlobule",
        "xDevilBat",     "xWaspBrute",      "xZombieCow"};
    static const char *const rare[] = {
        "xHunter",       "xFrogBoss",       "xBrainPrime",     "xBrainSuckerBoss", "xLargeBloop",
        "xFish",         "xSnowMan",        "xRandEn",         "xMonster",         "xMonstMesh",
        "xMonstSkel"};
    for (size_t i = 0; i < sizeof ordinary / sizeof *ordinary; ++i)
        if (!strcmp(kind, ordinary[i]))
            return 1;
    for (size_t i = 0; i < sizeof rare / sizeof *rare; ++i)
        if (!strcmp(kind, rare[i]))
            return 2;
    return 0;
}

static int32_t whole(const uint8_t *b, uint32_t at)
{
    int32_t v;
    memcpy(&v, b + at, 4);
    return v;
}

static float real(const uint8_t *b, uint32_t at)
{
    float v;
    memcpy(&v, b + at, 4);
    return v;
}

static void set_whole(uint8_t *b, uint32_t at, int32_t v) { memcpy(b + at, &v, 4); }
static void set_real(uint8_t *b, uint32_t at, float v) { memcpy(b + at, &v, 4); }

static live_ent *beast_block(nx_game_ent ent, uint8_t **b, int write)
{
    live_ent *e = beasts_ready() && ent.gen && handles_ready() ? *record(ent.index) : NULL;
    class_name *c;
    if (!e || e->handle.gen != ent.gen || !(c = beast_class(e)) ||
        !(*b = span(e->ptr, 0, c->parts[0] ? BLOCK_PARTS : BLOCK, write)) ||
        (uint32_t)whole(*b, entry[ID]->addr) != ent.index || (*b)[entry[DEAD]->addr])
        return NULL;
    return e;
}

static live_ent *known_at(uint32_t ptr)
{
    uint32_t id;
    live_ent *e;
    if (!handles_ready() || !read_field(ptr, ID, &id, 4) || !id || id > INT32_MAX)
        return NULL;
    e = *record(id);
    return e && e->ptr == ptr ? e : from_ptr(ptr);
}

static live_ent *beast_at(uint32_t ptr)
{
    live_ent *e = known_at(ptr);
    return e && beast_class(e) ? e : NULL;
}

static int beast_method(live_ent *e, enum beast_row which, const uint32_t args[3])
{
    static const uint32_t none[3];
    uint32_t *fn = &e->class->fn[which - FN_UPDATE];
    if (!*fn && (!read_at(e->class->vtable, row[which], fn, 4) || !engine_executable(*fn)))
        *fn = 1;
    if (*fn == 1)
        return 0;
    engine_method(*fn, e->ptr, args ? args : none);
    return 1;
}

static int32_t steps_now(void)
{
    int32_t t;
    return data(MAP_TIME, &t, 4) ? t : 0;
}

size_t nx_engine_beasts(nx_game_ent *out, size_t cap)
{
    const uint8_t *slots;
    size_t n, found = 0;
    if (!beasts_ready() || !handles_ready() || !list_view(&slots, &n))
        return 0;
    for (size_t i = 0; i < n && found < cap; ++i) {
        live_ent probe = {0}, *e;
        memcpy(&probe.ptr, slots + i * 4, 4);
        if (probe.ptr && beast_class(&probe) && (e = from_slot(probe.ptr, i)))
            out[found++] = e->handle;
    }
    return found;
}

int nx_engine_pose(nx_game_ent ent, nx_pose *p)
{
    uint8_t *b;
    live_ent *e = beast_block(ent, &b, 0);
    int32_t now;
    if (!e)
        return 0;
    now = steps_now();
    memcpy(p->pos, b + 0x104, sizeof p->pos);
    memcpy(p->place, b + entry[POS]->addr, sizeof p->place);
    memcpy(p->aim, b + row[AIM_PLACE], sizeof p->aim);
    p->rise = p->place[1] - p->pos[1];
    p->turn = real(b, row[TURN]);
    p->pitch = real(b, row[AIM_PITCH]);
    p->roll = real(b, row[AIM_ROLL]);
    p->frame = real(b, entry[FRAME]->addr);
    memcpy(p->row, b + row[ROW], sizeof p->row);
    p->pulse = real(b, row[PULSE]);
    memcpy(p->rotation, b + row[ROTATION], sizeof p->rotation);
    for (int i = 0; i < 3; ++i)
        p->parts[i] = e->class->parts[i] ? real(b, e->class->parts[i]) : 0;
    p->hp = real(b, entry[HP]->addr);
    p->state = whole(b, row[STATE]);
    p->shot_rest = whole(b, row[LIT_SHOT]) - now;
    p->hit_rest = whole(b, row[LIT_HIT]) - now;
    p->target = (uint32_t)whole(b, entry[TARGET]->addr);
    p->done = b[row[ROW_DONE]] != 0;
    p->shown = b[row[SHOWN]] != 0;
    p->gun_gone = b[row[GUN_GONE]] != 0;
    p->head_gone = whole(b, row[HEAD_GONE]) > 0;
    p->aims = b[row[AIM_VALID]] != 0;
    p->asleep = b[entry[ASLEEP]->addr] != 0;
    return isfinite(p->pos[0]) && isfinite(p->pos[1]) && isfinite(p->pos[2]) && isfinite(p->rise) &&
           isfinite(p->turn) && isfinite(p->frame) && isfinite(p->hp);
}

static void hold(live_ent *e, uint8_t *b)
{
    int32_t think = whole(b, row[THINK]);
    if (!e->held)
        e->slept = b[entry[ASLEEP]->addr] != 0;
    if (think)
        e->think = think;
    e->held = 1;
    b[entry[ASLEEP]->addr] = 1;
    set_whole(b, row[THINK], 0);
}

static void rest(live_ent *e, uint8_t *b)
{
    b[entry[ASLEEP]->addr] = (uint8_t)e->slept;
    if (e->think)
        set_whole(b, row[THINK], e->think);
}

int nx_engine_hold(nx_game_ent ent, int hide)
{
    uint8_t *b;
    live_ent *e = beast_block(ent, &b, 1);
    if (!e)
        return 0;
    hold(e, b);
    set_real(b, row[BLEND_LEFT], 0);
    if (hide)
        b[row[SHOWN]] = hide < 0;
    return 1;
}

static int put(live_ent *e, uint8_t *b, const float to[3], float rise)
{
    float was[3];
    uint32_t args[3];
    if (!isfinite(to[0]) || !isfinite(to[1]) || !isfinite(to[2]))
        return 0;
    memcpy(was, b + 0x104, sizeof was);
    if (fabsf(was[0] - to[0]) + fabsf(was[1] - to[1]) + fabsf(was[2] - to[2]) <= 0.01f &&
        fabsf(real(b, entry[POS]->addr + 4) - to[1] - rise) <= 0.01f)
        return 1;
    memcpy(args, to, sizeof args);
    if (!beast_method(e, FN_PLACE, args))
        return 0;
    set_real(b, entry[POS]->addr + 4, to[1] + rise);
    beast_method(e, FN_LINK, NULL);
    return 1;
}

int nx_engine_move(nx_game_ent ent, const float pos[3], float rise)
{
    uint8_t *b;
    live_ent *e = beast_block(ent, &b, 1);
    return e && put(e, b, pos, rise);
}

int nx_engine_let_go(nx_game_ent ent, int asleep)
{
    uint8_t *b;
    live_ent *e = beast_block(ent, &b, 1);
    if (!e || !e->held)
        return 0;
    if (asleep >= 0)
        e->slept = asleep;
    rest(e, b);
    e->held = 0;
    return 1;
}

void nx_engine_beasts_rest(int resting)
{
    for (size_t i = 0; beasts_ready() && handles_ready() && i < BUCKETS; ++i)
        for (live_ent *e = entities[i]; e; e = e->next) {
            uint8_t *b;
            if (!e->held || beast_block(e->handle, &b, 1) != e)
                continue;
            if (resting)
                rest(e, b);
            else
                hold(e, b);
        }
}

int nx_engine_pose_set(nx_game_ent ent, const nx_pose *p)
{
    uint8_t *b;
    live_ent *e = beast_block(ent, &b, 1);
    float old;
    int32_t now;
    if (!e)
        return 0;
    hold(e, b);
    e->slept = p->asleep;
    if (memcmp(b + row[ROW], p->row, sizeof p->row)) {
        old = real(b, entry[FRAME]->addr);
        set_real(b, row[BLEND_FRAME], isfinite(old) ? old : 0);
        set_real(b, row[BLEND_LEFT], 1);
    }
    if (!put(e, b, p->pos, p->rise))
        return 0;
    memcpy(b + row[ROW], p->row, sizeof p->row);
    set_real(b, entry[FRAME]->addr, p->frame);
    beast_method(e, FN_STEP, NULL);
    now = steps_now();
    memcpy(b + row[ROW], p->row, sizeof p->row);
    b[row[ROW_DONE]] = p->done;
    set_real(b, entry[FRAME]->addr, p->frame);
    set_real(b, row[TURN], p->turn);
    set_real(b, entry[ORI]->addr, p->turn);
    set_real(b, row[AIM_PITCH], p->pitch);
    set_real(b, row[AIM_ROLL], p->roll);
    set_real(b, row[PULSE], p->pulse);
    memcpy(b + row[ROTATION], p->rotation, sizeof p->rotation);
    for (int i = 0; i < 3; ++i)
        if (e->class->parts[i])
            set_real(b, e->class->parts[i], p->parts[i]);
    set_real(b, entry[HP]->addr, p->hp);
    set_whole(b, row[STATE], p->state);
    set_whole(b, row[LIT_SHOT], now + p->shot_rest);
    if (p->hit_rest > 0)
        set_whole(b, row[LIT_HIT], now + p->hit_rest);
    set_whole(b, entry[TARGET]->addr, (int32_t)p->target);
    b[row[SHOWN]] = p->shown;
    b[row[GUN_GONE]] = p->gun_gone;
    if (p->head_gone != (whole(b, row[HEAD_GONE]) > 0))
        set_whole(b, row[HEAD_GONE], p->head_gone ? 1 : -1);
    b[row[AIM_VALID]] = p->aims;
    if (p->aims)
        memcpy(b + row[AIM_PLACE], p->aim, sizeof p->aim);
    return 1;
}

int nx_engine_look(nx_game_ent ent, nx_look *l, int write)
{
    uint8_t *b;
    if (!beast_block(ent, &b, write))
        return 0;
    if (write) {
        set_real(b, entry[HP_MAX]->addr, l->hp_max);
        set_real(b, row[SCALE], l->scale);
        memcpy(b + row[TINT], l->tint, sizeof l->tint);
        return 1;
    }
    l->hp_max = real(b, entry[HP_MAX]->addr);
    l->scale = real(b, row[SCALE]);
    memcpy(l->tint, b + row[TINT], sizeof l->tint);
    return isfinite(l->hp_max) && isfinite(l->scale) && isfinite(l->tint[0]) && isfinite(l->tint[1]) &&
           isfinite(l->tint[2]);
}

int nx_engine_retarget(nx_game_ent ent, uint32_t target)
{
    uint8_t *b;
    if (!beast_block(ent, &b, 1))
        return 0;
    set_whole(b, entry[TARGET]->addr, (int32_t)target);
    return 1;
}

static void strike(live_ent *e, float damage, uint32_t who, int part)
{
    nx_fn fn = original_hurt(e->class->vtable) == row[FISH_HOOK] ? orig_fish : orig_hurt;
    ((hurt_fn)fn)(e->ptr, damage, who ? (int32_t)who : -1, part);
}

int nx_engine_beast_hurt(nx_game_ent ent, float damage, uint32_t who, int part)
{
    uint8_t *b;
    nx_game_ent outer = struck, previous = head_attacker;
    running_hit hit;
    live_ent *e = beast_block(ent, &b, 1);
    if (!e)
        return 0;
    nx_game_ent guest = want_damage || want_death ? attacker_id(who) : (nx_game_ent){0};
    struck = ent;
    if (part >= 0 && part == whole(b, row[HEAD_BONE])) {
        head_attacker = guest;
        ((bone_fn)orig_bone)(e->ptr, part, damage);
        head_attacker = previous;
    }
    if (beast_block(ent, &b, 1) == e) {
        look(e, (nx_game_ent){0});
        if (begin_hit(&hit, e, guest, "other", &damage)) {
            strike(e, damage, who, part);
            end_hit(&hit);
        }
    }
    struck = outer;
    return 1;
}

int nx_engine_beast_bleed(nx_game_ent ent, float damage, uint32_t who, int silent)
{
    uint8_t *b, picture[0x10 + 1];
    live_ent *e = beast_block(ent, &b, 1);
    float hp, gib, turn, blend[2];
    int32_t state, time, target;
    if (!e)
        return 0;
    hp = real(b, entry[HP]->addr);
    gib = real(b, row[GIB_HP]);
    turn = real(b, row[TURN]);
    state = whole(b, row[STATE]);
    time = whole(b, row[STATE_TIME]);
    target = whole(b, entry[TARGET]->addr);
    memcpy(blend, b + row[BLEND_FRAME], sizeof blend);
    memcpy(picture, b + entry[FRAME]->addr, sizeof picture);
    set_real(b, entry[HP]->addr, 1e6f);
    set_real(b, row[GIB_HP], -1e30f);
    if (state >= DORMANT)
        set_whole(b, row[STATE], 0);
    ++own_call;
    quiet += silent;
    uint32_t previous = muted;
    muted = e->ptr;
    strike(e, damage, who, -1);
    muted = previous;
    quiet -= silent;
    --own_call;
    if (beast_block(ent, &b, 1) != e)
        return 0;
    set_real(b, entry[HP]->addr, hp);
    set_real(b, row[GIB_HP], gib);
    set_real(b, row[TURN], turn);
    set_whole(b, row[STATE], state);
    set_whole(b, row[STATE_TIME], time);
    set_whole(b, entry[TARGET]->addr, target);
    memcpy(b + row[BLEND_FRAME], blend, sizeof blend);
    memcpy(b + entry[FRAME]->addr, picture, sizeof picture);
    return 1;
}

int nx_engine_beast_end(nx_game_ent ent, int how, uint32_t who)
{
    uint8_t *b;
    live_ent *e = beast_block(ent, &b, 1);
    float gib, armour;
    int32_t state;
    if (!e)
        return 0;
    if (entry[SENDS] && entry[SENDS]->addr <= BLOCK - 4)
        set_whole(b, entry[SENDS]->addr, 0);
    if (how == NX_BEAST_LOST) {
        ++quiet;
        nx_engine_beast_end(ent, NX_BEAST_FALL, 0);
        --quiet;
        if (beast_block(ent, &b, 1) != e)
            return 1;
        how = NX_BEAST_GONE;
    }
    if (how == NX_BEAST_GONE) {
        if (e->life)
            e->life = 2;
        b[entry[DEAD]->addr] = 1;
        return 1;
    }
    if (e->life) {
        if (quiet)
            e->life = 2;
        else if (how == NX_BEAST_FALL || how == NX_BEAST_BURST || how == NX_BEAST_BLOWN) {
            look(e, (nx_game_ent){0});
            died(e, attacker_id(who));
        }
    }
    uint32_t previous = muted;
    muted = e->ptr;
    state = whole(b, row[STATE]);
    gib = real(b, row[GIB_HP]);
    armour = real(b, ARMOUR);
    if (!isfinite(armour) || armour < 0)
        armour = 0;
    nx_engine_let_go(ent, 0);
    b[row[SHOWN]] = 1;
    ++own_call;
    if (state > DYING || state <= -100) {
        if (state >= DORMANT || state < 0)
            set_whole(b, row[STATE], 0);
        set_real(b, entry[HP]->addr, 1);
        if (how == NX_BEAST_FALL)
            set_real(b, row[GIB_HP], -1e30f);
        strike(e, armour + (how == NX_BEAST_FALL ? 1.5f : how == NX_BEAST_BLOWN ? fmaxf(31, 2 - gib) : 2 - gib), who, -1);
        if (how == NX_BEAST_FALL && beast_block(ent, &b, 1) == e)
            set_real(b, row[GIB_HP], gib);
    }
    if (how != NX_BEAST_FALL && beast_block(ent, &b, 1) == e) {
        if (how == NX_BEAST_BLOWN)
            set_whole(b, row[STATE], BLOWN_UP);
        ((kill_fn)orig_beast_kill)(e->ptr);
    }
    muted = previous;
    --own_call;
    return 1;
}

int nx_engine_beast_lay(nx_game_ent ent)
{
    uint8_t *b, kept = 0, *drop = nx_engine_gd_global(nx_addr_of("skill.no_item_drop"), 1, 1);
    live_ent *e;
    int down;
    if (!(e = beast_block(ent, &b, 1)))
        return 0;
    if (drop) {
        kept = *drop;
        *drop = 1;
    }
    ++quiet;
    down = nx_engine_beast_end(ent, NX_BEAST_FALL, 0);
    ++own_call;
    for (int i = 0; i < 240 && down; ++i) {
        if (beast_block(ent, &b, 1) != e || whole(b, row[STATE]) == LYING)
            break;
        down = beast_method(e, FN_UPDATE, NULL);
    }
    --own_call;
    --quiet;
    if (drop)
        *drop = kept;
    return down;
}

int nx_engine_beast_make(const char *kind, const nx_pose *p, nx_game_ent *out)
{
    float ori[3] = {(float)(p->turn * rad_to_deg), 0, 0};
    uint8_t *b;
    int made;
    if (!beasts_ready() || !nx_engine_is_beast(kind))
        return 0;
    ++own_call;
    made = spawn_named(NULL, kind, NULL, p->pos, ori, out);
    --own_call;
    if (!made)
        return 0;
    if (!beast_block(*out, &b, 1)) {
        live_ent *e = resolve(out->index);
        uint8_t *dead = e ? field(e->ptr, DEAD, 1, 1) : NULL;
        if (dead)
            *dead = 1;
        out->gen = 0;
        return 0;
    }
    return nx_engine_pose_set(*out, p);
}

static int shot_kind(const char *kind)
{
    static const char *const ends[] = {"Bull", "Bomb", "Ball", "Grenade", "Rocket", "Home"};
    size_t n = strlen(kind);
    for (size_t i = 0; i < sizeof ends / sizeof *ends; ++i)
        if (n > strlen(ends[i]) && !strcmp(kind + n - strlen(ends[i]), ends[i]))
            return *kind == 'x' && n < sizeof ((nx_shot *)0)->kind;
    return 0;
}

static uint32_t special_at(const char *kind)
{
    return !strcmp(kind, "xBloopFlowBull") ? SHOT_FLOW
           : !strcmp(kind, "xGrenade") || !strcmp(kind, "xBruteRocket") ? SHOT_POWER : 0;
}

static void dress(uint32_t ptr, uint8_t *b, const nx_shot *s, live_ent *from)
{
    uint32_t special = special_at(s->kind);
    uint8_t *f;
    memcpy(b + entry[POS]->addr, s->pos, 12);
    memcpy(b + 0x104, s->pos, 12);
    memcpy(b + row[SPEED], s->speed, 12);
    memcpy(b + row[ROTATION], s->rotation, 16);
    set_real(b, row[DAMAGE], s->damage);
    set_real(b, entry[HP]->addr, s->life);
    set_whole(b, entry[TARGET]->addr, (int32_t)s->target);
    if (special)
        set_real(b, special, s->special);
    if (from) {
        uint32_t team, race;
        set_whole(b, row[OWNER], (int32_t)from->handle.index);
        if (read_at(from->ptr, row[TEAM], &team, 4) && read_at(from->ptr, row[RACE], &race, 4)) {
            set_whole(b, row[TEAM], (int32_t)team);
            set_whole(b, row[RACE], (int32_t)race);
        }
    }
    if (s->pellet && (f = span(ptr, SHOT_PELLET, 4, 1)))
        set_whole(f, 0, s->pellet);
}

static int beast_adding(uint32_t ptr)
{
    live_ent probe = {.ptr = ptr}, *from;
    const char *kind;
    uint32_t owner, special;
    uint8_t *b;
    nx_shot s = {0};
    if (!beasts_ready() || !(kind = runtime_class(&probe, entity_class(&probe))))
        return 0;
    if (!strcmp(kind, "xRespawner"))
        return watch.rise && watch.rise();
    if (!shot_kind(kind) || !(b = span(ptr, 0, 0x154, 1)))
        return 0;
    if (dressing && !strcmp(kind, dressing->kind)) {
        const nx_shot *as = dressing;
        dressing = NULL;
        dressed = ptr;
        dress(ptr, b, as, *record(shooter));
        return 0;
    }
    owner = (uint32_t)whole(b, row[OWNER]);
    if (own_call && owner == shooter && owner) {
        set_real(b, row[DAMAGE], 0);
        return 1;
    }
    from = owner && owner <= INT32_MAX ? *record(owner) : NULL;
    if (own_call || !watch.shot || !from || !beast_class(from))
        return 0;
    strcpy(s.kind, kind);
    memcpy(s.pos, b + entry[POS]->addr, 12);
    memcpy(s.speed, b + row[SPEED], 12);
    memcpy(s.rotation, b + row[ROTATION], 16);
    s.damage = real(b, row[DAMAGE]);
    s.life = real(b, entry[HP]->addr);
    s.owner = owner;
    s.target = (uint32_t)whole(b, entry[TARGET]->addr);
    if ((special = special_at(kind)))
        s.special = real(b, special);
    if (!strcmp(kind, "xMiniBull"))
        read_at(ptr, SHOT_PELLET, &s.pellet, 4);
    if (!watch.shot(&s))
        return 0;
    set_real(b, row[DAMAGE], 0);
    return 1;
}

static void beast_added(live_ent *e)
{
    if (watch.born && beast_class(e))
        watch.born(e->handle);
}

int nx_engine_shot(nx_game_ent from, const nx_shot *s, nx_game_ent *made)
{
    live_ent *shot;
    int done;
    if (!beasts_ready() || !handles_ready() || !shot_kind(s->kind))
        return 0;
    dressing = s;
    shooter = from.index;
    ++own_call;
    done = spawn_named(NULL, s->kind, NULL, s->pos, NULL, made);
    for (int i = 0; done && i < 4 && (shot = *record(made->index)) && shot->handle.gen == made->gen; ++i)
        method(shot->ptr, VT_UPDATE, (const uint32_t[3]){0});
    --own_call;
    dressing = NULL;
    shooter = 0;
    return done;
}

int nx_engine_fire(nx_game_ent ent, const nx_shot *s, nx_game_ent *made)
{
    uint8_t *b;
    live_ent *e = beast_block(ent, &b, 1), *shot;
    int done = 0;
    *made = (nx_game_ent){0};
    if (!e || !shot_kind(s->kind))
        return 0;
    if (e->class->fires >= 0) {
        dressing = s;
        shooter = ent.index;
        ++own_call;
        ++quiet;
        beast_method(e, FN_FIRE, NULL);
        --quiet;
        --own_call;
        done = !dressing;
        dressing = NULL;
        shooter = 0;
        if (!e->class->fires)
            e->class->fires = done ? 1 : -1;
        if (done && (shot = from_ptr(dressed)))
            *made = shot->handle;
    }
    return done || nx_engine_shot(ent, s, made);
}

static int name_known(const char *name)
{
    uint32_t args[NX_GSTR_SIZE / 4];
    uint64_t slot = 0;
    size_t i = 0;
    while (i < nheard && strcmp(heard_names[i].name, name))
        ++i;
    if (i < nheard)
        return heard_names[i].known;
    if (nheard == NAMES_HEARD || strlen(name) >= sizeof heard_names[0].name ||
        nx_gstr_make(args, name, (uint32_t)strlen(name)) != 0)
        return 0;
    if (nx_game_call("sound.slot", args, NX_GSTR_SIZE / 4, &slot) != 0) {
        nx_gstr_free(args);
        slot = 0;
    }
    strcpy(heard_names[nheard].name, name);
    return heard_names[nheard++].known = (uint32_t)slot != 0;
}

int nx_engine_play(nx_game_ent ent, const char *name, float volume)
{
    uint8_t *b;
    float at[3];
    by_value str;
    if (!beast_block(ent, &b, 0) || !name_known(name) || nx_gstr_make(str.w, name, (uint32_t)strlen(name)) != 0)
        return 0;
    memcpy(at, b + entry[POS]->addr, sizeof at);
    ((sound_fn)orig_sound)(str, at[0], at[1], at[2], volume);
    return 1;
}

int nx_engine_player_hurt(float damage, uint32_t who, const float push[3])
{
    uint32_t id, args[3];
    live_ent *e = handles_ready() && data(PLAYER, &id, 4) ? from_id(id) : NULL;
    if (!e || fallen(e))
        return 0;
    if (push && (push[0] != 0 || push[1] != 0 || push[2] != 0)) {
        memcpy(args, push, sizeof args);
        method(e->ptr, VT_PUSH, args);
    }
    if (damage > 0) {
        memcpy(args, &damage, 4);
        args[1] = who ? who : UINT32_MAX;
        args[2] = UINT32_MAX;
        method(e->ptr, VT_HURT, args);
    }
    return 1;
}

static uint32_t hurt_by(nx_fn orig, uint32_t ptr, float damage, int32_t who, int32_t part)
{
    live_ent *e = nx_main_thread() && beasts_ready() && watch.hurt ? beast_at(ptr) : NULL;
    nx_game_ent outer = struck;
    uint32_t ret;
    if (e) {
        if (watch.hurt(e->handle, damage, who > 0 ? (uint32_t)who : 0, part))
            return 0;
        if (watch.strength && who > 0)
            damage = watch.strength(damage, (uint32_t)who);
        struck = e->handle;
    }
    ret = ((hurt_fn)orig)(ptr, damage, who, part);
    struck = outer;
    return ret;
}

static uint32_t ENGINE_THISCALL beast_hurt(uint32_t ptr, float damage, int32_t who, int32_t part)
{
    return hurt_by(orig_hurt, ptr, damage, who, part);
}

static uint32_t ENGINE_THISCALL fish_hurt(uint32_t ptr, float damage, int32_t who, int32_t part)
{
    return hurt_by(orig_fish, ptr, damage, who, part);
}

#ifdef _WIN32
static volatile uint32_t bone_shot __attribute__((used));
#else
uint32_t bone_shot;
#endif

uint32_t ENGINE_THISCALL nx_engine_bone_hurt(uint32_t ptr, int32_t bone, float damage)
{
    uint32_t shot = bone_shot;
    if (!nx_main_thread())
        return ((bone_fn)orig_bone)(ptr, bone, damage);
    live_ent *e = beasts_ready() && watch.hurt ? beast_at(ptr) : NULL;
    nx_game_ent outer = struck, previous = head_attacker;
    uint32_t ret;
    if (e && e->held)
        return (uint32_t)bone;
    if (e)
        struck = e->handle;
    if ((want_damage || want_death) && handles_ready()) {
        live_ent *bullet = from_ptr(shot);
        uint32_t id = 0;
        if (bullet && row[OWNER])
            read_at(bullet->ptr, row[OWNER], &id, 4);
        head_attacker = attacker_id(id);
    }
    ret = ((bone_fn)orig_bone)(ptr, bone, damage);
    head_attacker = previous;
    struck = outer;
    return ret;
}

#ifdef _WIN32
__attribute__((naked)) static void bone_hurt(void)
{
    __asm__("movl %edi, _bone_shot\n\tjmp _nx_engine_bone_hurt");
}
#else
#define bone_hurt nx_engine_bone_hurt
#endif

static uint32_t ENGINE_THISCALL beast_kill(uint32_t ptr)
{
    if (!nx_main_thread())
        return ((kill_fn)orig_beast_kill)(ptr);
    int watching = beasts_ready() && watch.kill;
    live_ent *e = watching || want_damage || want_death ? beast_at(ptr) : NULL;
    int32_t state = 0;
    if (e && watching && read_at(ptr, row[STATE], &state, 4) && watch.kill(e->handle, state == BLOWN_UP))
        return 0;
    if (e && e->life && muted != ptr && !adding(ptr))
        killed(e);
    return ((kill_fn)orig_beast_kill)(ptr);
}

static uint32_t sound_at(by_value name, float x, float y, float z, float volume)
{
    char text[33];
    float at[3] = {x, y, z};
    if (nx_main_thread() && quiet) {
        nx_gstr_free(name.w);
        return 0;
    }
    if (nx_main_thread() && watch.sound && !own_call && isfinite(volume) && nx_gstr_read(name.w, text, sizeof text) > 0)
        watch.sound(struck, text, at, volume);
    return ((sound_fn)orig_sound)(name, x, y, z, volume);
}
