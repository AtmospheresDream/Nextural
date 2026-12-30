typedef struct {
    int32_t *ammo, *guns, *keys, *hand, *change, *clip[11];
    float *hp, *armour;
    int32_t *queued, *reload;
    float *shotgun_frame;
} pack;

static int read_pack(live_ent *e, pack *p, int write)
{
    static const enum entry clips[] = {0, 0, PISTOL_CLIP, SHELLS, SMG_CLIP, 0, LAUNCHER_CLIP, FLAME_CLIP};
    if (build_id != 17658549 || !e || !entry[HAND] || !entry[BARREL] || !entry[AMMO] || !entry[GUNS] || !entry[KEYS])
        return 0;
    p->hp = field(e->ptr, HP, 4, write);
    p->armour = field(e->ptr, ARMOUR_FIELD, 4, write);
    p->ammo = span(entry[AMMO]->addr, 0, 44, write);
    p->guns = span(entry[GUNS]->addr, 0, 44, write);
    p->keys = span(entry[KEYS]->addr, 0, 12, write);
    p->hand = span(entry[HAND]->addr, 0, 12, write);
    p->reload = span(entry[BARREL]->addr, 0, 40, write);
    p->shotgun_frame = span(entry[BARREL]->addr, 12, 4, write);
    p->queued = span(0x65b2b4, 0, 8, write);
    p->change = span(entry[HAND]->addr, 0x290, 4, write);
    for (int i = 2; i <= 7; ++i)
        if (clips[i] && (!entry[clips[i]] || !(p->clip[i] = span(entry[clips[i]]->addr, 0, 4, write))))
            return 0;
    return p->hp && *p->hp > 0 && *p->hp < 1000000 && p->armour &&
           *p->armour >= 0 && *p->armour < 1000000 && p->ammo && p->guns && p->keys && p->hand && p->change &&
           p->queued && p->reload && p->shotgun_frame;
}

static int adjusted(int before, int operation, int n)
{
    return operation == NX_STOCK_SET ? n : before > n ? before - n : 0;
}

static void discard(pack *p, int gun)
{
    p->guns[gun] = p->ammo[gun] = 0;
    if (p->clip[gun])
        *p->clip[gun] = 0;
    for (int i = 0; i < 2; ++i)
        if (p->queued[i] == gun)
            p->queued[i] = -1;
    if (gun == 3) {
        p->reload[0] = p->reload[2] = 0;
        *p->shotgun_frame = 120;
    }
    if (gun == 7)
        p->reload[9] = 0;
    if (p->hand[0] != gun && p->hand[1] != gun && p->hand[2] != gun)
        return;
    if (p->hand[0] < -1)
        return;
    p->reload[4] = 0;
    int next = -1;
    for (int i = 1; i <= 9; ++i)
        if (p->guns[i] > 0 && (i == 1 || p->ammo[i] > 0 || (p->clip[i] && *p->clip[i] > 0))) {
            next = i;
            break;
        }
    p->hand[0] = p->hand[1] = p->hand[2] = next;
    *p->change = 11;
}

static int inventory(void *ctx, const char *kind, int operation, int n, int *result)
{
    static const char *const weapons[] = {"", "gun_tool", "gun_pistol", "gun_shotgun", "gun_subgun",
        "gun_remote", "gun_launcher", "gun_flame", "gun_tripmine", "gun_bloop", "item_healthkit"};
    static const char *const ammo[] = {"", "", "ammo_pistol", "ammo_shell", "ammo_mach", "ammo_remote",
        "ammo_grenade", "ammo_flame", "ammo_tripmine", "ammo_bloop"};
    static const char *const keys[] = {"item_redkey", "item_bluekey", "item_greenkey"};
    nx_game_ent me;
    pack p = {0};
    int write = operation != NX_STOCK_READ;
    if (!kind || !result || n < 0 || n > 9999 || !player_get(ctx, &me) || !read_pack(resolve(me.index), &p, write))
        return 0;
    if (!strcmp(kind, "everything") && operation == NX_STOCK_TAKE && n > 0) {
        for (int i = 1; i <= 10; ++i)
            discard(&p, i);
        memset(p.keys, 0, 12);
        *p.armour = 0;
        return 1;
    }
    if (!strcmp(kind, "health") || !strcmp(kind, "armour")) {
        float *value = !strcmp(kind, "health") ? p.hp : p.armour;
        *result = (int)*value;
        if (!write)
            return 1;
        float after = operation == NX_STOCK_SET ? (float)n : *value - (float)n;
        if (operation == NX_STOCK_SET && (value == p.hp ? n < 1 || n > PLAYER_HP : n > 600))
            return 0;
        *value = fmaxf(value == p.hp ? 1 : 0, after);
        return 1;
    }
    for (int i = 0; i < 3; ++i)
        if (!strcmp(kind, keys[i])) {
            *result = p.keys[i];
            if (write)
                p.keys[i] = adjusted(*result, operation, n);
            return 1;
        }
    if (!strcmp(kind, "item_healthkit")) {
        *result = p.ammo[10];
        if (operation == NX_STOCK_SET && n > 999)
            return 0;
        if (write) {
            p.ammo[10] = adjusted(*result, operation, n);
            if (p.ammo[10] > 0)
                p.guns[10] = 1;
            else
                discard(&p, 10);
        }
        return 1;
    }
    for (int i = 1; i <= 9; ++i)
        if (!strcmp(kind, weapons[i])) {
            *result = p.guns[i] > 0;
            if (operation == NX_STOCK_SET && n > 1)
                return 0;
            if (write && adjusted(*result, operation, n))
                p.guns[i] = 1;
            else if (write && (operation == NX_STOCK_SET || n))
                discard(&p, i);
            return 1;
        }
    for (int i = 2; i <= 9; ++i)
        if (!strcmp(kind, ammo[i])) {
            int loaded = p.clip[i] ? *p.clip[i] : 0;
            if (loaded < 0 || loaded > 99999 || p.ammo[i] < 0 || p.ammo[i] > 99999)
                return 0;
            *result = p.ammo[i] + loaded;
            if (write) {
                int after = adjusted(*result, operation, n);
                if (operation == NX_STOCK_SET && after > 999)
                    return 0;
                if (loaded > after)
                    *p.clip[i] = loaded = after;
                p.ammo[i] = after - loaded;
                if (i == 5 || i == 8) {
                    if (after > 0)
                        p.guns[i] = 1;
                    else
                        discard(&p, i);
                }
            }
            return 1;
        }
    return 0;
}

enum motion { RELEASE, GO_UP, GO_DOWN, PAUSE, LATCH, STAY };
enum device { DOOR, GATE, LIFT };
typedef struct {
    nx_game_ent ent;
    enum device device;
    enum motion mode;
    float stopped;
    unsigned ticks;
} controller;

enum { MAX_CONTROLS = 128 };
static controller controls[MAX_CONTROLS];
static size_t ncontrols;

typedef struct {
    nx_game_ent ent;
    uint32_t mask;
    uint8_t visible;
} hidden_thing;

static hidden_thing hidden[MAX_CONTROLS];
static size_t nhidden;
typedef struct {
    nx_game_ent ent;
    nx_pose pose;
} frozen_beast;

static frozen_beast frozen[MAX_CONTROLS];
static size_t nfrozen;

static void reset_controls(void) { ncontrols = nhidden = nfrozen = 0; }

static int freeze_beast(nx_game_ent ent, int freeze)
{
    uint8_t *b;
    if (!beast_block(ent, &b, 1))
        return 0;
    size_t i = 0;
    while (i < nfrozen && frozen[i].ent.gen != ent.gen)
        ++i;
    if (!freeze) {
        if (i < nfrozen)
            frozen[i] = frozen[--nfrozen];
        if (!nx_engine_let_go(ent, 0))
            b[entry[ASLEEP]->addr] = 0;
        return 1;
    }
    if (i == nfrozen) {
        if (i == MAX_CONTROLS || !nx_engine_pose(ent, &frozen[i].pose) || !nx_engine_hold(ent, 0))
            return 0;
        frozen[i].ent = ent;
        frozen[i].pose.shot_rest = frozen[i].pose.hit_rest = 0;
        ++nfrozen;
    }
    return 1;
}

static int visibility(live_ent *e, hidden_thing *h, int show, int remember)
{
    uint8_t *shown = span(e->ptr, 0x51, 1, 1);
    uint32_t *flags = field(e->ptr, FLAGS, 4, 1);
    const uint32_t mask = 0x41a0891u;
    if (!shown || !flags)
        return 0;
    if (remember)
        *h = (hidden_thing){e->handle, *flags & mask, *shown};
    *shown = show ? h->visible : 0;
    *flags = (*flags & ~mask) | (show ? h->mask : 0);
    return 1;
}

void nx_engine_scenery_rest(int rest)
{
    for (size_t i = nhidden; i-- > 0;) {
        hidden_thing *h = hidden + i;
        live_ent *e = resolve(h->ent.index);
        if (!e || e->handle.gen != h->ent.gen || !visibility(e, h, rest, 0))
            *h = hidden[--nhidden];
    }
}

static int intersects(live_ent *who, const float at[3], const float half[3], int rider)
{
    float centre[3], size[3];
    if (!who || !read_field(who->ptr, POS, centre, 12) || !read_at(who->ptr, 0x24, size, 12))
        return 0;
    for (int i = 0; i < 3; ++i)
        if (fabsf(centre[i] - at[i]) > half[i] + fmaxf(size[i], i == 1 ? 80 : 32) + 16)
            return 0;
    return !rider || centre[1] < at[1] + half[1] + size[1] - 8;
}

static int blocked(live_ent *e, int lift, float margin)
{
    float at[3], half[3], bias;
    nx_game_ent players[NX_NET_PEERS_MAX];
    size_t count = 0;
    bias = 0;
    if (!read_field(e->ptr, POS, at, 12) || !read_at(e->ptr, 0x24, half, 12) ||
        (lift >= 0 && (!read_at(e->ptr, 0x2bc, &bias, 4) || !isfinite(bias))))
        return 1;
    for (int i = 0; i < 3; ++i) {
        float gap = e->start[i] - at[i];
        half[i] = fmaxf(1, half[i] - fmaxf(0, bias)) + margin;
        if (lift == 0) {
            half[i] += fabsf(gap) / 2;
            at[i] += gap / 2;
        }
    }
    if (player_get(NULL, players))
        ++count;
#ifdef NX_MAP_PLACEMENTS
    count += nx_coop_people(players + count, NX_NET_PEERS_MAX - count);
#endif
    for (size_t i = 0; i < count; ++i)
        if (intersects(resolve(players[i].index), at, half, lift > 0))
            return 1;
    return 0;
}

static int advance_mover(controller *c, live_ent *e)
{
    int frames = nx_engine_frames(c->ent);
    float *frame = field(e->ptr, FRAME, 4, 1), speed;
    int32_t *timer = field(e->ptr, LIFT_WAIT, 4, 1);
    if (!frame || !timer || frames < 2 || frames > 100000 || !isfinite(*frame) ||
        !read_at(e->ptr, 0x2f4, &speed, 4) || !(speed > 0 && speed <= 1024))
        return 0;
    int lift = c->device == LIFT;
    int down = c->mode == GO_DOWN || c->mode == LATCH;
    int stop = c->mode == PAUSE;
    if ((stop || c->mode == LATCH) && ++c->ticks > 600 && (lift || blocked(e, 0, 128))) {
        c->mode = GO_UP;
        stop = down = 0;
    }
    if (down && *frame > 0 && blocked(e, lift, 0)) {
        c->mode = GO_UP;
        down = 0;
    }
    if (c->device == GATE) {
        int32_t *command = span(e->ptr, 0x128, 4, 1);
        uint8_t *sleeping = field(e->ptr, ASLEEP, 1, 1);
        if (!command || !sleeping)
            return 0;
        if (!stop && !down && *frame >= (float)(frames - 1))
            return 0;
        *command = !down && !stop;
        *sleeping = 0;
        *timer = 0;
        if (stop)
            *frame = c->stopped;
        else if (down)
            *frame = fmaxf(0, *frame - speed);
        return stop || !down || *frame > 0 || c->mode == LATCH;
    }
    int32_t *direction = field(e->ptr, LIFT_UP, 4, 1);
    int32_t *last = span(e->ptr, 0x380, 4, 1);
    int32_t *wait = span(e->ptr, 0x12c, 4, 1);
    uint8_t *settled = field(e->ptr, LIFT_STILL, 1, 1);
    int32_t delay;
    if (!direction || !last || !settled || !wait || !read_at(e->ptr, 0x37c, &delay, 4))
        return 0;
    if (stop || (down && *frame <= 0)) {
        *frame = stop ? c->stopped : 0;
        *settled = 1;
        *last = *direction = 0;
        *wait = 0;
        if (lift)
            *timer = 0;
        return stop || c->mode == LATCH;
    }
    if (!down && *settled && *frame >= (float)(frames - 1)) {
        *direction = *last = 1;
        *wait = 0;
        if (lift)
            *timer = 100;
        return c->mode == STAY;
    }
    if (!lift && down && *settled && *direction && delay > 0) {
        *wait = delay - 1;
        return 1;
    }
    *wait = 0;
    if (lift)
        *timer = down ? 0 : 100;
    *direction = !down;
    if (!*settled || *last == *direction || (*frame > 0 && *frame < (float)(frames - 1))) {
        *last = *direction;
        *settled = 0;
    }
    return 1;
}

static void advance_controls(void)
{
    for (size_t i = nfrozen; i-- > 0;) {
        frozen_beast *f = frozen + i;
        nx_pose now;
        if (nx_engine_pose(f->ent, &now) && now.hp > 0) {
            f->pose.hp = now.hp;
            if (nx_engine_pose_set(f->ent, &f->pose))
                continue;
        }
        nx_engine_let_go(f->ent, 0);
        *f = frozen[--nfrozen];
    }
    for (size_t i = ncontrols; i-- > 0;) {
        controller *c = controls + i;
        live_ent *e = resolve(c->ent.index);
        if (!e || e->handle.gen != c->ent.gen || !advance_mover(c, e))
            *c = controls[--ncontrols];
    }
}

static int control(void *ctx, nx_game_ent ent, const char *action)
{
    static const char *const words[] = {"unlock", "open", "close", "stop", "lock", "keep_open"};
    live_ent *e = resolve(ent.index);
    const char *kind;
    if (!active_map(ctx) || build_id != 17658549 || !e || e->handle.gen != ent.gen ||
        !(kind = runtime_class(e, entity_class(e))))
        return 0;
    if (!strcmp(action, "freeze") || !strcmp(action, "wake"))
        return freeze_beast(ent, !strcmp(action, "freeze"));
    if (!strcmp(action, "hide") || !strcmp(action, "show")) {
        if (strcmp(kind, "xDeco") && strcmp(kind, "xHardDeco") && strcmp(kind, "xMaskDeco") &&
            strcmp(kind, "xCrate") && strcmp(kind, "xOfficeChair") && strcmp(kind, "xChair"))
            return 0;
        size_t i = 0;
        while (i < nhidden && hidden[i].ent.gen != ent.gen)
            ++i;
        if (!strcmp(action, "show")) {
            if (i == nhidden)
                return 1;
            int block = !strcmp(kind, "xHardDeco") || !strcmp(kind, "xDeco") || !strcmp(kind, "xMaskDeco");
            if (blocked(e, block ? 0 : -1, 0) || !visibility(e, hidden + i, 1, 0))
                return 0;
            hidden[i] = hidden[--nhidden];
            return 1;
        }
        if (i == MAX_CONTROLS || !visibility(e, hidden + i, 0, i == nhidden))
            return 0;
        if (i == nhidden)
            ++nhidden;
        return 1;
    }
    enum device device;
    if (!strcmp(kind, "xVator"))
        device = LIFT;
    else if (!strcmp(kind, "xPathDest"))
        device = GATE;
    else if (!strcmp(kind, "xDoorClose") || !strcmp(kind, "xDoorFast") || !strcmp(kind, "xDoorKeep") ||
             !strcmp(kind, "xDoorUse") || !strcmp(kind, "xDoorUseStay") || !strncmp(kind, "xDoorKey", 8))
        device = DOOR;
    else
        return 0;
    unsigned mode = 0;
    while (mode <= STAY && strcmp(words[mode], action))
        ++mode;
    size_t i = 0;
    while (i < ncontrols && controls[i].ent.gen != ent.gen)
        ++i;
    if (mode == RELEASE) {
        if (i < ncontrols)
            controls[i] = controls[--ncontrols];
        return 1;
    }
    float frame, speed;
    uint32_t flags;
    if (!read_field(e->ptr, FLAGS, &flags, 4) || (flags & 0x10000u))
        return 0;
    if (mode > STAY || i == MAX_CONTROLS || nx_engine_frames(ent) < 2 ||
        !read_field(e->ptr, FRAME, &frame, 4) || !isfinite(frame) ||
        !read_at(e->ptr, 0x2f4, &speed, 4) || !(speed > 0 && speed <= 1024))
        return 0;
    controls[i] = (controller){ent, device, (enum motion)mode, frame, 0};
    if (i == ncontrols)
        ++ncontrols;
    return 1;
}
