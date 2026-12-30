#include "mod_coop_beasts.h"

enum { KNOWN = 16, STRAYS = 1024, WAITING = 256, OWED = 96, STRAY_STEPS = 180 };
enum { SHOT_LIFE = 600, BLAST_WEIGHT = 16 };
enum { ITEMS = 512, ITEMS_EVERY = 30 };
enum { LEAP = 128, LEAP_PACE = 12, OLD_MS = 700, STOP_MS = 300, STOOD_MS = 120 };
#define STEP_MS (1000.0 / 60)

typedef struct {
    nx_game_ent ent;
    coop_meeting who;
    coop_beat_state last, seen[KNOWN];
    double at[KNOWN], over_at, met_at;
    coop_track track;
    int used, n, over, coming, by, laid, made, tries, settled, calls, sends;
    unsigned missing, resting;
} puppet;

typedef struct {
    nx_game_ent ent;
    unsigned since;
    int born, hidden;
} stray;

typedef struct {
    coop_act a;
    double at;
    int used;
} waiting;

static puppet herd[HERD];
static stray strays[STRAYS];
static waiting queue[WAITING];
static coop_hit owed[OWED];
static uint16_t source[OWED];
static size_t nstrays, nowed;
static int scanned, beats_number, littered, heard_more, difficulty = -1;
static struct {
    const char *name;
    int was;
} skills[] = {{"skill.auto_respawn", -1}, {"skill.no_item_drop", -1}};

typedef struct {
    uint64_t seen;
    uint16_t last;
} window;
static window acts_seen, beats_seen;

static const nx_beast_watch *guest_watch(void);

static void keep_skill(int i, int value)
{
    if (value < 0 && skills[i].was < 0)
        return;
    uint8_t *skill = nx_engine_gd_global(nx_addr_of(skills[i].name), 1, 1);
    if (skill && value >= 0 && skills[i].was < 0)
        skills[i].was = *skill;
    if (skill && skills[i].was >= 0)
        *skill = (uint8_t)(value >= 0 ? value : skills[i].was);
    if (value < 0)
        skills[i].was = -1;
}

void nx_coop_rules(int playing)
{
    int suppress = playing && scanned && coop_prop_guest() && coop_exact(NX_NET_HOST_ID);
    const int32_t *id = nx_engine_gd_global(nx_addr_of("game.skill"), sizeof *id, 0);
    if (id && *id != difficulty) {
        skills[0].was = skills[1].was = -1;
        difficulty = *id;
    }
    keep_skill(0, suppress ? 0 : -1);
    keep_skill(1, suppress && littered ? 1 : -1);
}

static void numbers_reset(void)
{
    acts_seen = beats_seen = (window){0};
    beats_number = -1;
    heard_more = 0;
}

void puppets_reset(void)
{
    nx_coop_rules(0);
    littered = 0;
    memset(herd, 0, sizeof herd);
    memset(queue, 0, sizeof queue);
    nstrays = nowed = 0;
    scanned = 0;
    numbers_reset();
}

void puppets_release(void)
{
    for (int i = 0; i < HERD && nx.ctx->in_level; ++i)
        if (herd[i].used && herd[i].ent.gen) {
            nx_engine_hold(herd[i].ent, herd[i].n && !(herd[i].last.flags & FLAG_SHOWN) ? 1 : -1);
            nx_engine_let_go(herd[i].ent, (herd[i].last.flags & FLAG_ASLEEP) != 0);
        }
    for (size_t i = 0; i < nstrays && nx.ctx->in_level; ++i) {
        nx_engine_hold(strays[i].ent, strays[i].hidden ? -1 : 0);
        nx_engine_let_go(strays[i].ent, -1);
    }
    nx_coop_rules(0);
}

static int puppet_of(nx_game_ent ent)
{
    for (int i = 0; i < HERD; ++i)
        if (herd[i].used && coop_same_ent(herd[i].ent, ent))
            return i;
    return -1;
}

int puppet_number(nx_game_ent ent) { return puppet_of(ent); }

static void drop_stray(size_t i) { strays[i] = strays[--nstrays]; }

static void note_stray(nx_game_ent ent, int born)
{
    nx_actor a;
    nx_pose o;
    stray *s = &strays[nstrays];
    if (nstrays == STRAYS || !nx_engine_pose(ent, &o) || !nx_engine_actor(ent, &a) || !a.kind || strlen(a.kind) > NX_NET_KIND_MAX)
        return;
    *s = (stray){.ent = ent, .since = coop.ticks, .born = born, .hidden = o.shown};
    ++nstrays;
}

static void on_born(nx_game_ent ent)
{
    if (!coop_exact(NX_NET_HOST_ID) || coop_is_body(ent))
        return;
    nx_engine_hold(ent, 0);
    note_stray(ent, 1);
}

static int on_hurt(nx_game_ent ent, float damage, uint32_t who, int part)
{
    int i = puppet_of(ent);
    puppet *p = &herd[i < 0 ? 0 : i];
    if (i < 0)
        return coop_exact(NX_NET_HOST_ID) && !coop_is_body(ent);
    uint16_t cause = (uint16_t)coop_prop_blast(-1);
    if (coop_replaying() || !(damage > 0) ||
        (cause ? !coop_prop_shared() : !who || who != coop_person_ent(coop_me())))
        return 1;
    if (cause)
        who = coop_person_ent(coop_me());
    coop_hit h = {(uint16_t)i, p->who.turnover, (int16_t)part, fminf(damage, 10000)};
    for (size_t k = 0; k < nowed; ++k)
        if (source[k] == cause && owed[k].id == h.id && owed[k].turnover == h.turnover && owed[k].part == h.part && owed[k].damage + h.damage <= 10000) {
            owed[k].damage += h.damage;
            h.damage = 0;
        }
    if (h.damage > 0 && nowed < OWED) {
        source[nowed] = cause;
        owed[nowed++] = h;
    }
    nx_engine_beast_bleed(ent, damage, who, p->over);
    return 1;
}

static int on_kill(nx_game_ent ent, int blown)
{
    int i = puppet_of(ent);
    (void)blown;
    return i >= 0 ? !herd[i].over : coop_exact(NX_NET_HOST_ID) && !coop_is_body(ent);
}

static int on_shot(const nx_shot *s)
{
    for (int i = 0; i < HERD; ++i)
        if (herd[i].used && herd[i].ent.gen && herd[i].ent.index == s->owner)
            return !herd[i].over;
    return 0;
}

static int on_rise(void) { return coop_exact(NX_NET_HOST_ID); }

static const nx_beast_watch *guest_watch(void)
{
    static const nx_beast_watch w = {
        .born = on_born, .hurt = on_hurt, .kill = on_kill, .shot = on_shot, .rise = on_rise};
    return &w;
}

void coop_enter_round(unsigned round)
{
    if (round == coop.round)
        return;
    for (int i = 0; i < HERD; ++i)
        if (herd[i].used && herd[i].ent.gen && (herd[i].over || herd[i].made))
            nx_engine_beast_end(herd[i].ent, NX_BEAST_GONE, 0);
        else if (herd[i].used && herd[i].ent.gen)
            note_stray(herd[i].ent, 0);
    memset(herd, 0, sizeof herd);
    memset(queue, 0, sizeof queue);
    numbers_reset();
    nowed = 0;
    coop.round = round;
    coop.ready_at = 0;
}

static int current(const coop_head *h)
{
    return h->round == coop.round && h->load == coop.loads;
}

static int take_row(puppet *p)
{
    nx_actor a;
    p->over = p->who.over;
    p->laid = p->over == NX_BEAST_FALL;
    if (!coop_actor_at(p->who.reference, &a))
        return p->over != 0;
    if (strcmp(a.kind, p->who.kind) || !nx_engine_hold(a.ent, 1))
        return 0;
    p->ent = a.ent;
    for (size_t i = 0; i < nstrays; ++i)
        if (coop_same_ent(strays[i].ent, a.ent)) {
            drop_stray(i);
            break;
        }
    nx_look look = {p->who.hp_max, p->who.scale, {p->who.tint[0], p->who.tint[1], p->who.tint[2]}};
    nx_engine_look(p->ent, &look, 1);
    if (p->laid)
        return nx_engine_beast_lay(p->ent);
    if (p->over) {
        if (!nx_engine_beast_end(p->ent, p->over == NX_BEAST_GONE ? NX_BEAST_GONE : NX_BEAST_LOST, 0))
            return 0;
        p->ent.gen = 0;
    }
    return 1;
}

void coop_meet(const uint8_t *data, size_t len)
{
    static coop_meeting list[32];
    coop_head head;
    int n = nxc_take_meets(data, len, &head, list, NX_COUNT(list));
    if (n <= 0 || !current(&head))
        return;
    for (int k = 0; k < n; ++k) {
        coop_meeting *m = &list[k];
        if (!coop_monster(m->kind) || (m->reference < COOP_ROWS &&
            (!coop_exact(NX_NET_HOST_ID) || m->reference >= placements.count || strcmp(placements.at[m->reference].name, m->kind))))
            return;
        for (int j = 0; j < k; ++j)
            if (list[j].id == m->id || list[j].reference == m->reference)
                return;
        for (int j = 0; j < HERD; ++j)
            if (j != m->id && herd[j].used && herd[j].who.reference == m->reference)
                return;
    }
    for (int k = 0; k < n; ++k) {
        puppet *p = &herd[list[k].id];
        if (p->used && p->who.turnover >= list[k].turnover)
            continue;
        if (p->used && p->ent.gen)
            nx_engine_beast_end(p->ent, NX_BEAST_GONE, 0);
        memset(p, 0, sizeof *p);
        p->who = list[k];
        p->used = 1;
        p->met_at = coop.now;
        if (p->who.reference < COOP_ROWS && !take_row(p)) {
            p->used = 0;
            coop_request_reload();
            return;
        }
        if (coop_row_log)
            coop_row_log("meet", p->who.reference, p->who.turnover, head.number, p->who.over);
        ++tally.known;
    }
}

static void keep(puppet *p, double at, int leap)
{
    static const float nowhere[3];
    const coop_beat_state *s = &p->last;
    float v[COOP_PARTS] = {s->pos[0], s->pos[1], s->pos[2], s->turn, s->pitch, s->rise};
    if (p->n == KNOWN) {
        memmove(p->seen, p->seen + 1, (KNOWN - 1) * sizeof *p->seen);
        memmove(p->at, p->at + 1, (KNOWN - 1) * sizeof *p->at);
        --p->n;
    }
    p->resting = 0;
    p->settled = 0;
    p->seen[p->n] = *s;
    p->at[p->n++] = at;
    coop_track_add(&p->track, at, v, leap);
    tally.worst = fmaxf(tally.worst, sqrtf(coop_apart(p->track.slip, nowhere)));
}

static void push(puppet *p, const coop_beat_state *r, double at)
{
    coop_beat_state *s = &p->last;
    double gap = p->n ? at - p->at[p->n - 1] : 0;
    float spent = (float)(gap / STEP_MS), far = sqrtf(coop_apart(s->pos, r->pos));
    if (p->n && gap <= 0)
        return;
    if (p->n > 1 && gap > STOOD_MS && r->over <= s->over && coop_apart(s->pos, p->seen[p->n - 2].pos) < 1)
        keep(p, at - 2 * STEP_MS, 0);
    s->has = r->has;
    memcpy(s->pos, r->pos, sizeof s->pos);
    s->turn = r->turn;
    s->frame = r->frame;
    if (r->has & 1 << BEAT_ROW) {
        s->state = r->state;
        s->done = r->done;
        memcpy(s->row, r->row, sizeof s->row);
    }
    if (r->has & 1 << BEAT_AIM)
        s->pitch = r->pitch;
    if (r->has & 1 << BEAT_ROTATION)
        memcpy(s->rotation, r->rotation, sizeof s->rotation);
    if (r->has & 1 << BEAT_PARTS) {
        s->roll = r->roll;
        s->pulse = r->pulse;
        memcpy(s->parts, r->parts, sizeof s->parts);
    }
    if (r->has & 1 << BEAT_VITAL) {
        s->hp = r->hp;
        s->rise = r->rise;
        s->flags = r->flags;
        s->target = r->target;
        s->shot = r->shot;
        s->hit = r->hit;
        s->over = r->over;
    } else {
        s->shot = (uint8_t)fmaxf(0, (float)s->shot - spent);
        s->hit = (uint8_t)fmaxf(0, (float)s->hit - spent);
    }
    keep(p, at, far > LEAP && far > LEAP_PACE * gap);
}

static void will_end(puppet *p, int how, double at, int by)
{
    if (how <= p->coming || how <= p->over)
        return;
    p->coming = how;
    p->over_at = at;
    p->by = by;
}

static int new_number(window *w, uint16_t number)
{
    int16_t ahead = (int16_t)(uint16_t)(number - w->last);
    if (!w->seen || ahead > 0) {
        w->seen = !w->seen || ahead > 63 ? 1 : w->seen << ahead | 1;
        w->last = number;
        return 1;
    }
    if (ahead <= -64 || w->seen >> -ahead & 1)
        return 0;
    w->seen |= 1ull << -ahead;
    return 1;
}

void coop_hear_beasts(const uint8_t *data, size_t len)
{
    static coop_beat_state list[80];
    coop_head head;
    int n = nxc_take_beats(data, len, &head, list, NX_COUNT(list)), whole = 1;
    double at;
    if (n < 0 || !current(&head))
        return;
    at = coop_clock_hear(&coop.host, head.stamp, (double)nx_net_now_ms());
    int ahead = beats_number < 0 ? 1 : (int16_t)(uint16_t)(head.number - beats_number);
    if (ahead > 0) {
        tally.lost += (unsigned)ahead - 1;
        beats_number = head.number;
    }
    ++tally.beats;
    for (int k = 0; k < n; ++k) {
        puppet *p = &herd[list[k].id];
        if (!p->used || p->who.turnover != list[k].turnover) {
            ++tally.unknown;
            whole = 0;
            continue;
        }
        push(p, &list[k], at);
        if (list[k].over)
            will_end(p, list[k].over, at, 0);
    }
    if (whole)
        heard_more |= new_number(&beats_seen, head.number);
}

void coop_hear_ends(const uint8_t *data, size_t len)
{
    static coop_end list[256];
    coop_head head;
    int n = nxc_take_ends(data, len, &head, list, NX_COUNT(list));
    if (n < 0 || !current(&head))
        return;
    for (int k = 0; k < n; ++k) {
        puppet *p = &herd[list[k].id];
        if (p->used && p->who.turnover == list[k].turnover) {
            if (coop_row_log)
                coop_row_log("end", p->who.reference, p->who.turnover, head.number, list[k].how);
            p->calls |= list[k].how & END_CALLS;
            will_end(p, list[k].how & END_HOW, coop_clock_hear(&coop.host, list[k].stamp, (double)nx_net_now_ms()), list[k].by);
            if (list[k].by)
                p->by = list[k].by;
        }
    }
}

void coop_hear_acts(const uint8_t *data, size_t len)
{
    static coop_act list[128];
    coop_head head;
    double now = (double)nx_net_now_ms();
    int n = nxc_take_acts(data, len, &head, list, NX_COUNT(list));
    if (n < 0 || !current(&head))
        return;
    coop_clock_hear(&coop.host, head.stamp, now);
    for (int k = 0; k < n; ++k) {
        waiting *free = NULL;
        if (!herd[list[k].id].used || herd[list[k].id].who.turnover != list[k].turnover || !new_number(&acts_seen, list[k].number))
            continue;
        for (int i = 0; i < WAITING && !free; ++i)
            if (!queue[i].used)
                free = &queue[i];
        if (free)
            *free = (waiting){list[k], coop.host.sent + (int16_t)(uint16_t)(list[k].stamp - head.stamp), 1};
    }
}

void coop_hear_touches(const uint8_t *data, size_t len)
{
    static coop_touch list[32];
    coop_head head;
    int n = nxc_take_touches(data, len, &head, list, NX_COUNT(list));
    for (int k = 0; n >= 0 && k < n && current(&head); ++k)
        nx_engine_player_hurt(list[k].damage, list[k].id < HERD ? herd[list[k].id].ent.index : 0, list[k].push);
}

static float mix(float a, float b, float share) { return a + (b - a) * share; }

static float roll_on(float frame, const float row[3], float steps)
{
    float span = row[1] - row[0], f = frame + row[2] * steps;
    if (row[2] > 0 && f > row[1])
        return span >= 1 ? row[0] + fmodf(f - row[1], span + row[2]) : row[0] > 0 || row[1] > 0 ? row[0] : f;
    return row[2] < 0 ? fmaxf(f, fminf(row[0], row[1])) : f;
}

static int newest(const puppet *p, double t)
{
    int i = p->n;
    while (i > 1 && p->at[i - 1] > t)
        --i;
    return i;
}

static int risen(const puppet *p, double t)
{
    int i = newest(p, t);
    const coop_beat_state *s = &p->seen[i > 0 ? i - 1 : 0];
    return i && p->at[i - 1] <= t && p->at[i - 1] > p->over_at && !s->over && (s->hp > 0 || s->state == STATE_RISING);
}

static void settle(puppet *p, const nx_pose *o, double t)
{
    nx_pose here;
    if (p->settled || !nx_engine_pose(p->ent, &here))
        return;
    if (p->last.over && p->at[p->n - 1] > p->over_at && coop_apart(here.pos, o->pos) > 1)
        nx_engine_move(p->ent, o->pos, here.rise);
    if (here.state <= STATE_LYING || here.state >= 0) {
        nx_engine_hold(p->ent, 0);
        p->settled = t > p->at[p->n - 1] + OLD_MS;
    }
}

static int pose_at(puppet *p, double t, nx_pose *o, const nx_actor *me)
{
    const coop_beat_state *a, *b = NULL;
    float v[COOP_PARTS], share = 0, steps;
    uint32_t target;
    int i = newest(p, t);
    if (!p->n || p->at[i - 1] > t + 1 || !coop_track_look(&p->track, t, v))
        return 0;
    a = &p->seen[i - 1];
    if (i < p->n && p->at[i] - p->at[i - 1] < 300) {
        b = &p->seen[i];
        share = (float)((t - p->at[i - 1]) / (p->at[i] - p->at[i - 1]));
    }
    steps = (float)(fmin(t, coop.host.sent + STOP_MS) - p->at[i - 1]);
    steps = fmaxf(0, steps / (float)STEP_MS);
    memset(o, 0, sizeof *o);
    memcpy(o->pos, v, sizeof o->pos);
    o->rise = v[5];
    o->turn = coop_turned(v[COOP_TURN]);
    o->pitch = v[COOP_PITCH];
    memcpy(o->row, a->row, sizeof o->row);
    o->frame = roll_on(a->frame, a->row, steps);
    if (b && !memcmp(a->row, b->row, sizeof a->row)) {
        float gap = (float)((p->at[i] - p->at[i - 1]) / STEP_MS), guess = roll_on(a->frame, a->row, gap);
        float off = b->frame - guess;
        if (fabsf(off) < 6)
            o->frame = roll_on(a->frame + off * share, a->row, steps);
    }
    o->roll = a->roll;
    o->pulse = a->pulse;
    memcpy(o->rotation, a->rotation, sizeof o->rotation);
    memcpy(o->parts, a->parts, sizeof o->parts);
    if (b) {
        float dot = 0, len = 0;
        for (int k = 0; k < 4; ++k)
            dot += a->rotation[k] * b->rotation[k];
        for (int k = 0; k < 4; ++k) {
            o->rotation[k] = mix(a->rotation[k], dot < 0 ? -b->rotation[k] : b->rotation[k], share);
            len += o->rotation[k] * o->rotation[k];
        }
        for (int k = 0; k < 4 && len > 0.01f; ++k)
            o->rotation[k] /= sqrtf(len);
        o->roll = mix(a->roll, b->roll, share);
        o->pulse = mix(a->pulse, b->pulse, share);
        for (int k = 0; k < 3; ++k)
            o->parts[k] = mix(a->parts[k], b->parts[k], share);
    }
    o->state = a->state;
    o->done = a->done;
    o->hp = a->hp;
    o->shot_rest = a->shot ? (int)((float)a->shot - steps) : -1;
    o->hit_rest = a->hit ? (int)((float)a->hit - steps) : -1;
    o->shown = (a->flags & FLAG_SHOWN) != 0;
    o->gun_gone = (a->flags & FLAG_GUN_GONE) != 0;
    o->head_gone = (a->flags & FLAG_HEAD_GONE) != 0;
    o->asleep = (a->flags & FLAG_ASLEEP) != 0;
    target = a->target == coop_me() ? me->ent.index : coop_person_ent(a->target);
    o->target = target ? target : UINT32_MAX;
    if ((a->flags & FLAG_AIMS) && target) {
        memcpy(o->aim, a->target == coop_me() ? me->pos : people[a->target].pos, sizeof o->aim);
        o->aims = 1;
    }
    return 1;
}

static void end_puppet(puppet *p)
{
    int how = p->coming, was = p->over;
    uint32_t who = p->by == coop_me() ? coop_person_ent(p->by) : 0;
    p->over = how;
    p->coming = 0;
    if (!p->ent.gen) {
        tally.split += was == 0;
        return;
    }
    if (!was) {
        nx_wire w;
        ++tally.deaths;
        tally.late += coop.then - p->over_at > 150;
        if (nx_engine_wire(p->ent, &w, 0))
            p->sends = w.sends;
    }
    if (how == NX_BEAST_FALL) {
        if (p->who.over && !p->laid)
            nx_engine_beast_lay(p->ent);
        else
            nx_engine_beast_end(p->ent, how, who);
        return;
    }
    nx_engine_beast_end(p->ent, how, who);
    p->ent.gen = 0;
}

static void make_puppet(puppet *p, const nx_pose *o)
{
    nx_look look = {p->who.hp_max, p->who.scale, {p->who.tint[0], p->who.tint[1], p->who.tint[2]}};
    if (p->tries >= 3 || (p->tries && ++p->missing % 60))
        return;
    ++p->tries;
    if (!nx_engine_beast_make(p->who.kind, o, &p->ent)) {
        p->ent.gen = 0;
        p->tries = 3;
        ++tally.unmade;
        nx_log("co-op: a monster of the host (%s) cannot be made here", p->who.kind);
        return;
    }
    nx_engine_look(p->ent, &look, 1);
    p->made = 1;
    ++tally.made;
}

static void follow(puppet *p, int *laid, int *made, const nx_actor *me)
{
    nx_pose o;
    double t = coop.then;
    if (p->who.over > NX_BEAST_FALL)
        return;
    if (p->coming && t >= p->over_at) {
        if (p->who.over && !p->laid) {
            if (*laid || (!p->ent.gen && !p->n))
                return;
            if (!p->ent.gen && p->tries < 3 && pose_at(p, fmax(t, p->at[0]), &o, me)) {
                o.hp = fmaxf(1, p->who.hp_max);
                o.state = 0;
                o.shown = 1;
                make_puppet(p, &o);
            } else if (p->ent.gen && p->n && pose_at(p, fmax(t, p->at[0]), &o, me)) {
                o.hp = fmaxf(1, p->who.hp_max);
                o.state = 0;
                o.shown = 1;
                nx_engine_pose_set(p->ent, &o);
            }
            *laid = 1;
            end_puppet(p);
            p->laid = 1;
            return;
        }
        if (!p->ent.gen && !p->tries && p->who.reference >= COOP_BIRTH && p->coming < NX_BEAST_GONE) {
            if (*made >= 4)
                return;
            if (!p->n || !pose_at(p, fmax(t, p->at[0]), &o, me)) {
                o = (nx_pose){.turn = p->who.turn, .rotation = {0, 0, 0, 1}};
                memcpy(o.pos, p->who.pos, sizeof o.pos);
            }
            o.hp = fmaxf(1, p->who.hp_max);
            o.state = 0;
            o.shown = 1;
            ++*made;
            make_puppet(p, &o);
        }
        end_puppet(p);
    }
    if (p->calls && p->sends > 0) {
        int sends = p->sends;
        p->sends = 0;
        coop_call(sends);
    }
    if (p->over > NX_BEAST_FALL || (p->who.over && !p->laid))
        return;
    if (coop.count > 4 && ((p->over && p->settled) || (p->resting && (coop.ticks + (unsigned)(p - herd)) % 6)))
        return;
    if (!pose_at(p, t, &o, me)) {
        if (p->ent.gen && !p->over)
            nx_engine_hold(p->ent, 1);
        return;
    }
    if (p->over) {
        if (!risen(p, t)) {
            settle(p, &o, t);
            return;
        }
        if (!p->ent.gen && p->who.reference < COOP_ROWS) {
            coop_request_reload();
            return;
        }
        p->over = 0;
    }
    if (!p->ent.gen && p->who.reference >= COOP_BIRTH && *made < 4) {
        ++*made;
        make_puppet(p, &o);
        return;
    }
    p->resting = p->ent.gen && o.asleep && !p->over && t >= p->at[p->n - 1];
    if (p->ent.gen && !nx_engine_pose_set(p->ent, &o)) {
        p->ent.gen = 0;
        p->missing = 1;
        ++tally.split;
    }
}

static int bursts(const char *kind)
{
    return strstr(kind, "Rocket") || strstr(kind, "Grenade") || strstr(kind, "Bomb");
}

static void do_acts(void)
{
    for (int i = 0; i < WAITING; ++i) {
        waiting *w = &queue[i];
        puppet *p = &herd[w->a.id];
        double late = coop.then - w->at;
        if (!w->used || late < 0)
            continue;
        w->used = 0;
        if (late > OLD_MS || !p->ent.gen || p->who.turnover != w->a.turnover)
            continue;
        if (w->a.what == ACT_SOUND)
            nx_engine_play(p->ent, w->a.name, w->a.special);
        else if (w->a.what == ACT_BLOOD)
            nx_engine_beast_bleed(p->ent, w->a.damage, 0, 1);
        else {
            uint32_t target = coop_person_ent(w->a.target);
            nx_shot s = {.damage = w->a.damage, .life = fminf(w->a.life, SHOT_LIFE), .special = w->a.special,
                         .owner = p->ent.index, .target = target ? target : UINT32_MAX, .pellet = w->a.pellet};
            memcpy(s.kind, w->a.name, sizeof s.kind);
            memcpy(s.pos, w->a.pos, sizeof s.pos);
            memcpy(s.speed, w->a.speed, sizeof s.speed);
            memcpy(s.rotation, w->a.rotation, sizeof s.rotation);
            ++tally.shots;
            nx_game_ent made;
            if (!coop_shot_paid(0, bursts(s.kind) ? BLAST_WEIGHT : 1) || !nx_engine_fire(p->ent, &s, &made))
                continue;
            ++tally.fired;
            coop_shot_lives(0, 1, made);
        }
    }
}

static void send_hits(void)
{
    uint8_t room[NX_NET_BLOB_MAX];
    coop_head head = {.round = coop.round, .load = coop.loads, .stamp = coop_stamp(coop.now)};
    size_t kept = 0;
    for (size_t i = 0; i < nowed; ++i) {
        if (owed[i].turnover != herd[owed[i].id].who.turnover)
            continue;
        int status = source[i] ? coop_blast_ok(coop_me(), source[i]) : 1;
        if (status < 0)
            continue;
        if (status && !head.number)
            head.number = source[i];
        source[kept] = source[i];
        owed[kept++] = owed[i];
    }
    nowed = kept;
    if (!nowed)
        return;
    size_t used = nxc_put_head(room, sizeof room, &head), sent = 0;
    for (size_t i = 0; i < nowed; ++i)
        if (source[i] == head.number) {
            used = nxc_put_hit(room, sizeof room, used, &owed[i]);
            ++sent;
        }
    if (sent && coop_mail(NX_NET_HOST_ID, HIT, room, used)) {
        tally.hits += (unsigned)sent;
        kept = 0;
        for (size_t i = 0; i < nowed; ++i)
            if (source[i] != head.number) {
                source[kept] = source[i];
                owed[kept++] = owed[i];
            }
        nowed = kept;
    }
}

static void send_heard(void)
{
    nx_net_value v[4] = {
        {.num = (uint32_t)(beats_seen.seen >> 1)}, {.num = coop.loads}, {.num = beats_seen.last}, {.num = coop.round}};
    if (heard_more && coop.ticks % 2 == 0)
        heard_more = !nx_net_send(coop.net, coop.wire, NX_NET_HOST_ID, HEARD, v, 4);
}

static int thrown(const char *kind) { return !strcmp(kind, "xWalkItem"); }

void coop_follow_beasts(void)
{
    static nx_game_ent all[STRAYS];
    static nx_actor lying[ITEMS];
    int laid = 0, made = 0, ready = coop.ready_at && coop.ticks - coop.ready_at > 30;
    int exact = coop_exact(NX_NET_HOST_ID);
    if (people[NX_NET_HOST_ID].proof < 2 || coop_break_reload())
        return;
    if (!scanned) {
        size_t n = exact ? nx_engine_beasts(all, NX_COUNT(all)) : 0;
        scanned = 1;
        tally = (coop_tally){.since = coop.now};
        nx_engine_beast_watch(guest_watch());
        for (size_t i = 0; i < n; ++i)
            if (!coop_is_body(all[i]) && puppet_of(all[i]) < 0)
                note_stray(all[i], 0);
    }
    coop_watch_line();
    if (exact) {
        if (coop.ticks % ITEMS_EVERY == 0)
            littered = nx_engine_actors(thrown, 0, 1, lying, ITEMS) == ITEMS;
        nx_coop_rules(1);
    }
    nx_actor me = {0};
    if (coop.then > 0 && !coop_local_player(&me))
        me = (nx_actor){0};
    for (int i = 0; i < HERD && coop.then > 0; ++i)
        if (herd[i].used)
            follow(&herd[i], &laid, &made, &me);
    if (coop.then > 0)
        do_acts();
    send_hits();
    send_heard();
    for (size_t i = nstrays; i-- > 0;) {
        stray *s = &strays[i];
        if (coop_is_body(s->ent) || !nx_engine_hold(s->ent, s->born || coop_here(NX_NET_HOST_ID) ? 1 : s->hidden ? -1 : 0))
            drop_stray(i);
        else if (s->born ? coop.ticks - s->since > STRAY_STEPS : ready) {
            nx_engine_beast_end(s->ent, s->born ? NX_BEAST_GONE : NX_BEAST_LOST, 0);
            ++tally.strays;
            drop_stray(i);
        }
    }
}
