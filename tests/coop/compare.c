#include "record.h"
#include "../../src/net/nx_net.h"
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { NUMBERS = 1024, LAGS = 61, LAG_STEP = 10000 };
#define PI 3.14159265358979
#define SAME_MOVE_US 50000
#define TOGETHER_US 1000000
#define BEFORE_US 2000000
#define BUSY_US 1000000
#define YOUNG_US 1500000
#define JUMP 32.0
#define UNEVEN 6.0

typedef struct {
    record_frame f;
    const record_monster *m;
    const record_player *p;
    short at[NUMBERS];
    unsigned char busy[NUMBERS], young[NUMBERS];
} frame;
typedef struct {
    unsigned char *data;
    frame *frames;
    size_t n;
} game;
typedef struct {
    double *v;
    size_t n, cap;
} pile;
typedef struct {
    float pos[3], yaw, pitch, frame;
    int state, first, last, alive, hidden, ent, gen;
} look;
typedef struct {
    pile place, turn, tilt;
    size_t looks, other_move, other_frame, unseen, ghosts;
    size_t steps, uneven, jumps, spins;
    double biggest;
} result;
typedef struct {
    size_t died, both, only_truth, only_shown, up_again;
    pile delay;
} deaths;

static uint64_t from_us, to_us;

static void add(pile *p, double v)
{
    if (p->n == p->cap && !(p->v = realloc(p->v, (p->cap = p->cap ? p->cap * 2 : 4096) * sizeof *p->v)))
        exit(1);
    p->v[p->n++] = v;
}

static int order(const void *a, const void *b)
{
    double x = *(const double *)a, y = *(const double *)b;
    return (x > y) - (x < y);
}

static double part(pile *p, double share)
{
    if (!p->n)
        return NAN;
    qsort(p->v, p->n, sizeof *p->v, order);
    return p->v[(size_t)(share * (double)(p->n - 1))];
}

static void find_busy(game *g)
{
    static float was[NUMBERS][4];
    static uint64_t since[NUMBERS], born[NUMBERS];
    static int ent[NUMBERS], gen[NUMBERS];
    memset(was, 0, sizeof was);
    for (int way = 0; way < 2; ++way) {
        memset(since, 0, sizeof since);
        memset(born, 0, sizeof born);
        memset(gen, 0, sizeof gen);
        for (size_t n = 0; n < g->n; ++n) {
            frame *k = &g->frames[way ? g->n - 1 - n : n];
            uint64_t us = way ? UINT64_MAX - k->f.us : k->f.us;
            for (int number = 0; number < NUMBERS; ++number) {
                if (k->at[number] < 0)
                    continue;
                const record_monster *m = &k->m[k->at[number]];
                float now[4] = {m->pos[0], m->pos[1], m->pos[2], m->yaw};
                float moved = 0;
                for (int i = 0; i < 4; ++i)
                    moved = fmaxf(moved, fabsf(now[i] - was[number][i]) * (i == 3 ? 40 : 1));
                memcpy(was[number], now, sizeof now);
                if (gen[number] && (m->ent != ent[number] || m->gen != gen[number]))
                    born[number] = us;
                ent[number] = m->ent;
                gen[number] = m->gen;
                k->young[number] |= born[number] && us - born[number] < YOUNG_US;
                if (moved > 0.5f)
                    since[number] = us;
                k->busy[number] |= since[number] && us - since[number] < BUSY_US;
            }
        }
    }
}

static int open_game(const char *path, game *g)
{
    FILE *f = fopen(path, "rb");
    long size = 0, at = 0;
    size_t cap = 0;
    memset(g, 0, sizeof *g);
    if (!f || fseek(f, 0, SEEK_END) || (size = ftell(f)) <= 0 || fseek(f, 0, SEEK_SET) ||
        !(g->data = malloc((size_t)size)) || fread(g->data, 1, (size_t)size, f) != (size_t)size) {
        fprintf(stderr, "compare: cannot read %s\n", path);
        return 0;
    }
    fclose(f);
    while (at + (long)sizeof(record_frame) <= size) {
        record_frame header;
        memcpy(&header, g->data + at, sizeof header);
        const record_frame *r = &header;
        long len = (long)(sizeof *r + r->monsters * sizeof(record_monster) + r->players * sizeof(record_player));
        if (r->magic != RECORD_MAGIC || at + len > size)
            break;
        if (g->n == cap && !(g->frames = realloc(g->frames, (cap = cap ? cap * 2 : 1024) * sizeof *g->frames)))
            return 0;
        frame *k = &g->frames[g->n++];
        k->f = *r;
        k->m = (const record_monster *)(void *)(g->data + at + sizeof header);
        k->p = (const record_player *)(k->m + r->monsters);
        memset(k->at, -1, sizeof k->at);
        memset(k->busy, 0, sizeof k->busy);
        memset(k->young, 0, sizeof k->young);
        for (int i = 0; i < r->monsters; ++i)
            if (k->m[i].number >= 0 && k->m[i].number < NUMBERS &&
                (k->at[k->m[i].number] < 0 || k->m[i].hp > 0))
                k->at[k->m[i].number] = (short)i;
        at += len;
    }
    find_busy(g);
    return g->n > 0;
}

static size_t before(const game *g, uint64_t us)
{
    size_t low = 0, high = g->n;
    while (high - low > 1) {
        size_t middle = (low + high) / 2;
        if (g->frames[middle].f.us <= us)
            low = middle;
        else
            high = middle;
    }
    return low;
}

static double around(double a)
{
    return remainder(a, 2 * PI);
}

static int monster_at(const frame *k, int number, look *out)
{
    if (number >= NUMBERS || k->at[number] < 0)
        return 0;
    const record_monster *m = &k->m[k->at[number]];
    memcpy(out->pos, m->pos, sizeof out->pos);
    out->yaw = m->yaw;
    out->frame = m->frame;
    out->state = m->state;
    out->first = (int)m->first;
    out->last = (int)m->last;
    out->alive = m->hp > 0 && !m->dead && m->state != -3;
    out->hidden = m->hidden;
    out->ent = m->ent;
    out->gen = m->gen;
    return 1;
}

static int player_at(const frame *k, int id, int own, look *out)
{
    for (int i = 0; i < k->f.players; ++i)
        if (k->p[i].id == id && k->p[i].own == own) {
            const record_player *p = &k->p[i];
            memset(out, 0, sizeof *out);
            memcpy(out->pos, p->pos, sizeof out->pos);
            out->yaw = p->yaw;
            out->pitch = p->pitch;
            out->first = p->move;
            out->alive = p->alive;
            return 1;
        }
    return 0;
}

static int one_at(const frame *k, int players, int id, int own, look *out)
{
    return players ? player_at(k, id, own, out) : monster_at(k, id, out) && !out->hidden;
}

static double far(const float a[3], const float b[3])
{
    return sqrt((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]) + (a[2] - b[2]) * (a[2] - b[2]));
}

static int truth_at(const game *g, uint64_t us, int players, int id, look *out)
{
    size_t i = before(g, us);
    look next;
    if (g->frames[i].f.us > us || !one_at(&g->frames[i], players, id, 1, out))
        return 0;
    if (!players && g->frames[i].young[id])
        return 0;
    if (i + 1 < g->n && one_at(&g->frames[i + 1], players, id, 1, &next) && far(out->pos, next.pos) < 200) {
        double span = (double)(g->frames[i + 1].f.us - g->frames[i].f.us);
        double t = span > 0 ? (double)(us - g->frames[i].f.us) / span : 0;
        for (int k = 0; k < 3; ++k)
            out->pos[k] += (float)(t * (next.pos[k] - out->pos[k]));
        out->yaw += (float)(t * around(next.yaw - out->yaw));
    }
    return 1;
}

static int same_move(const game *g, uint64_t us, int players, int id, const look *shown, int *frame_near)
{
    look t;
    int same = 0;
    for (size_t i = before(g, us - SAME_MOVE_US); i < g->n && g->frames[i].f.us <= us + SAME_MOVE_US; ++i) {
        if (!one_at(&g->frames[i], players, id, 1, &t) || t.first != shown->first || t.last != shown->last)
            continue;
        same = 1;
        *frame_near |= fabs(t.frame - shown->frame) <= 3;
    }
    return same;
}

static double biggest_step(const game *g, uint64_t us, int players, int id)
{
    look a, b;
    double most = 0;
    for (size_t i = before(g, us - 800000); i + 1 < g->n && g->frames[i].f.us <= us + 200000; ++i)
        if (one_at(&g->frames[i], players, id, 1, &a) && one_at(&g->frames[i + 1], players, id, 1, &b))
            most = fmax(most, far(a.pos, b.pos));
    return most;
}

static double turned_most(const game *g, uint64_t us, int players, int id)
{
    look a, b;
    double most = 0;
    for (size_t i = before(g, us - 800000); i + 1 < g->n && g->frames[i].f.us <= us + 200000; ++i)
        if (one_at(&g->frames[i], players, id, 1, &a) && one_at(&g->frames[i + 1], players, id, 1, &b))
            most = fmax(most, fabs(around(a.yaw - b.yaw)));
    return most;
}

static int just_put(const game *g, uint64_t us, int id)
{
    look a, b;
    for (size_t i = before(g, us - 700000); i + 1 < g->n && g->frames[i].f.us <= us + 400000; ++i)
        if (player_at(&g->frames[i], id, 1, &a) && player_at(&g->frames[i + 1], id, 1, &b) && far(a.pos, b.pos) > 90)
            return 1;
    return 0;
}

static void measure(const game *truth, const game *shown, int players, int id, uint64_t lag, int coarse, result *r)
{
    int one = players || id >= 0;
    for (size_t i = 1; i < shown->n; i += coarse ? 7 : 1) {
        const frame *k = &shown->frames[i], *last = &shown->frames[i - 1];
        uint64_t us = k->f.us;
        if (us < from_us || us > to_us)
            continue;
        for (int number = one ? id : 0; number < (one ? id + 1 : NUMBERS); ++number) {
            look a, b, t, before_t;
            int here = one_at(k, players, number, 0, &a), there = truth_at(truth, us - lag, players, number, &t);
            if (!coarse && there && t.alive && (!here || !a.alive))
                ++r->unseen;
            if (!coarse && here && a.alive && (!there || !t.alive) &&
                (players || !truth->frames[before(truth, us - lag)].young[number]))
                ++r->ghosts;
            if (!here || !there || !a.alive || !t.alive || (players && just_put(truth, us - lag, number)) ||
                (!players && !k->busy[number] && !truth->frames[before(truth, us - lag)].busy[number]))
                continue;
            ++r->looks;
            add(&r->place, far(a.pos, t.pos));
            if (coarse)
                continue;
            add(&r->turn, fabs(around(a.yaw - t.yaw)) * 180 / PI);
            add(&r->tilt, fabs((double)a.pitch - (double)t.pitch) * 180 / PI);
            int frame_near = 0;
            if (!same_move(truth, us - lag, players, number, &a, &frame_near))
                ++r->other_move;
            if (!players && !frame_near)
                ++r->other_frame;
            if (!one_at(last, players, number, 0, &b) || !b.alive || a.ent != b.ent || a.gen != b.gen)
                continue;
            double step = far(a.pos, b.pos) / fmax(1, k->f.step - last->f.step);
            double spin = fabs(around(a.yaw - b.yaw)) / fmax(1, k->f.step - last->f.step);
            ++r->steps;
            if (truth_at(truth, last->f.us - lag, players, number, &before_t)) {
                float want[3], got[3];
                for (int c = 0; c < 3; ++c) {
                    want[c] = t.pos[c] - before_t.pos[c];
                    got[c] = a.pos[c] - b.pos[c];
                }
                r->uneven += far(want, got) / fmax(1, k->f.step - last->f.step) > UNEVEN;
            }
            if (step > JUMP && step > 1.5 * biggest_step(truth, us - lag, players, number)) {
                ++r->jumps;
                r->biggest = fmax(r->biggest, step);
            }
            if (spin > 0.35 && spin > 1.5 * turned_most(truth, us - lag, players, number))
                ++r->spins;
        }
    }
}

static uint64_t best_lag(const game *truth, const game *shown, int players, int id)
{
    uint64_t best = 0;
    double least = INFINITY;
    for (int i = 0; i < LAGS; ++i) {
        result r = {0};
        double sum = 0;
        measure(truth, shown, players, id, (uint64_t)i * LAG_STEP, 1, &r);
        for (size_t k = 0; k < r.place.n; ++k)
            sum += fmin(r.place.v[k], 200);
        if (r.place.n && sum / (double)r.place.n < least - 0.01) {
            least = sum / (double)r.place.n;
            best = (uint64_t)i * LAG_STEP;
        }
        free(r.place.v);
    }
    return best;
}

typedef struct {
    uint64_t us[64];
    int up[64], n;
} history;

static void follow(const game *g, int number, history *h)
{
    int alive = -1, ent = -1, gen = -1;
    h->n = 0;
    for (size_t i = 0; i < g->n && h->n < 64; ++i) {
        look l = {0};
        const frame *k = &g->frames[i];
        int here = monster_at(k, number, &l), now = here && l.alive;
        if (i && k->f.load != g->frames[i - 1].f.load)
            alive = -1;
        if (alive < 0 && (!here || l.hidden))
            continue;
        int other = here && now && alive == 1 && (k->m[k->at[number]].ent != ent || k->m[k->at[number]].gen != gen);
        if (alive >= 0 && now != alive && k->f.us >= from_us && k->f.us <= to_us) {
            h->us[h->n] = k->f.us;
            h->up[h->n++] = now;
        }
        if (other && h->n < 64 && k->f.us >= from_us && k->f.us <= to_us) {
            h->us[h->n] = k->f.us;
            h->up[h->n++] = 2;
        }
        if (here && now) {
            ent = k->m[k->at[number]].ent;
            gen = k->m[k->at[number]].gen;
        }
        alive = now;
    }
}

static void count_deaths(const game *truth, const game *shown, deaths *d)
{
    for (int number = 0; number < NUMBERS; ++number) {
        history t, s;
        int used[64] = {0};
        uint64_t open = from_us;
        from_us = open > BEFORE_US ? open - BEFORE_US : 0;
        follow(truth, number, &t);
        from_us = open;
        follow(shown, number, &s);
        for (int i = 0; i < t.n; ++i) {
            if (t.up[i])
                continue;
            int counts = t.us[i] >= open;
            d->died += (size_t)counts;
            uint64_t until = i + 1 < t.n ? t.us[i + 1] : UINT64_MAX;
            if (!counts && until > open + BEFORE_US)
                until = open + BEFORE_US;
            int found = -1;
            for (int k = 0; k < s.n && found < 0; ++k)
                if (!s.up[k] && !used[k] && s.us[k] + 4 * TOGETHER_US > t.us[i] && s.us[k] < until)
                    found = k;
            if (found >= 0) {
                used[found] = 1;
                if (!counts)
                    continue;
                ++d->both;
                add(&d->delay, ((double)s.us[found] - (double)t.us[i]) / 1000);
            } else if (counts && t.us[i] + 2 * TOGETHER_US < to_us)
                ++d->only_truth;
        }
        for (int k = 0; k < s.n; ++k) {
            if (!s.up[k] && !used[k])
                ++d->only_shown;
            int real = 0;
            for (int i = 0; s.up[k] && i < t.n; ++i)
                real |= t.up[i] && t.us[i] < s.us[k] + TOGETHER_US && t.us[i] + 3 * TOGETHER_US > s.us[k];
            d->up_again += s.up[k] && !real;
        }
    }
}

static double rate(const game *g)
{
    size_t a = before(g, from_us), b = before(g, to_us);
    return b > a ? (double)(b - a) * 1e6 / (double)(g->frames[b].f.us - g->frames[a].f.us) : 0;
}

static void wire(const char *path, double out[4])
{
    char line[256];
    unsigned long long v[7], first[7] = {0}, last[7] = {0};
    int n = 0;
    FILE *f = fopen(path, "r");
    memset(out, 0, 4 * sizeof *out);
    while (f && fgets(line, sizeof line, f)) {
        if (sscanf(line, "%llu %llu %llu %llu %llu %llu %llu", v, v + 1, v + 2, v + 3, v + 4, v + 5, v + 6) != 7 ||
            v[0] < from_us || v[0] > to_us)
            continue;
        memcpy(n++ ? last : first, v, sizeof v);
    }
    if (f)
        fclose(f);
    double seconds = n > 1 ? (double)(last[0] - first[0]) / 1e6 : 0;
    if (seconds <= 0)
        return;
    out[0] = (double)(last[4] - first[4]) / seconds / 1000;
    out[1] = (double)(last[1] - first[1]) / seconds / 1000;
    out[2] = (double)(last[5] - first[5]) / seconds;
    out[3] = (double)(last[2] - first[2]) / seconds;
}

static double share(size_t a, size_t b)
{
    return b ? 100.0 * (double)a / (double)b : 0;
}

static void print(const char *title, uint64_t lag, result *r, int players)
{
    double minutes = (double)(to_us - from_us) / 6e7;
    printf("%s, compared with the truth %llu ms earlier\n", title, (unsigned long long)lag / 1000);
    printf("  place (units)      median %.1f  95%% %.1f  worst %.0f\n", part(&r->place, 0.5), part(&r->place, 0.95),
           part(&r->place, 1));
    printf("  direction (deg)    median %.1f  95%% %.1f  worst %.0f\n", part(&r->turn, 0.5), part(&r->turn, 0.95),
           part(&r->turn, 1));
    printf("  other move         %.1f %% of the time", share(r->other_move, r->looks));
    if (players)
        printf("; looking up and down (deg) median %.1f  95%% %.1f\n", part(&r->tilt, 0.5), part(&r->tilt, 0.95));
    else
        printf(", other picture of the move %.1f %%\n", share(r->other_frame, r->looks));
    printf("  uneven steps       %.1f %% of the steps\n", share(r->uneven, r->steps));
    printf("  jumps              %.1f a minute, largest %.0f units; sudden turns %.1f a minute\n",
           (double)r->jumps / minutes, r->biggest, (double)r->spins / minutes);
    printf("  alive there only   %.1f %% of the time, alive here only %.1f %%\n",
           share(r->unseen, r->unseen + r->looks), share(r->ghosts, r->ghosts + r->looks));
}

static void row(const char *name, const char *who, uint64_t lag, result *raw, result *r, int players)
{
    double minutes = (double)(to_us - from_us) / 6e7;
    printf("%c| %s | ", players ? 'P' : 'M', name);
    if (players)
        printf("%s | ", who);
    printf("%.0f / %.0f / %.0f | %llu | %.1f / %.0f / %.0f | %.0f / %.0f | ", part(&raw->place, 0.5), part(&raw->place, 0.95),
           part(&raw->place, 1), (unsigned long long)lag / 1000, part(&r->place, 0.5), part(&r->place, 0.95), part(&r->place, 1),
           part(&r->turn, 0.5), part(&r->turn, 0.95));
    if (players)
        printf("%.0f / %.0f | ", part(&r->tilt, 0.5), part(&r->tilt, 0.95));
    printf("%.0f %% | ", share(r->other_move, r->looks));
    if (!players)
        printf("%.0f %% | ", share(r->other_frame, r->looks));
    printf("%.0f %% | %.0f | %.0f | %.0f |\n", share(r->uneven, r->steps), (double)r->jumps / minutes, r->biggest,
           (double)r->spins / minutes);
}

static void row_of_deaths(const char *name, deaths *d, const double rates[4], const game *g)
{
    printf("D| %s | %zu | %zu | %zu | %zu | %.0f / %.0f / %.0f | %.0f | %.1f | %.1f | %.0f / %.0f |\n", name, d->died,
           d->only_truth, d->only_shown, d->up_again, part(&d->delay, 0.5), part(&d->delay, 0.95), part(&d->delay, 1),
           part(&d->delay, 0), rates[0], rates[1], rate(&g[0]), rate(&g[1]));
}

static void put_monster(unsigned char *data, size_t *used, uint64_t us, int step, int number, double x, double yaw,
                                   int first, double hp)
{
    record_frame f = {.magic = RECORD_MAGIC, .step = (uint32_t)step, .us = us, .monsters = 2, .players = 3};
    record_monster *m = (record_monster *)(void *)(data + *used + sizeof f);
    memcpy(data + *used, &f, sizeof f);
    memset(m, 0, sizeof *m);
    m->number = number;
    m->pos[0] = (float)x;
    m->yaw = (float)yaw;
    m->first = (float)first;
    m->last = (float)(first + 10);
    m->hp = (float)hp;
    m[1] = (record_monster){.number = 4, .pos = {1700}, .hp = 100};
    *used += sizeof f + 2 * sizeof *m;
    for (int i = 1; i <= f.players; ++i) {
        record_player p = {.id = i, .alive = 1, .pos = {(float)(step + i)}};
        memcpy(data + *used, &p, sizeof p);
        *used += sizeof p;
    }
}

static int self_check(void)
{
    _Alignas(record_monster) static unsigned char a[1 << 20], b[1 << 20];
    size_t na = 0, nb = 0;
    const char *const names[2] = {"compare-check-a.bin", "compare-check-b.bin"};
    char path[2][512];
    const char *tmp = getenv("TMPDIR") ? getenv("TMPDIR") : "/tmp";
    game g[2];
    for (int i = 0; i < 1200; ++i) {
        uint64_t us = 1000000000000ull + (uint64_t)i * 16667;
        double t = i - 6, wave = 300 * sin(i / 40.0), late = 300 * sin(t / 40.0);
        put_monster(a, &na, us, i, 3, wave, 0, i % 200 < 100 ? 10 : 50, i < 900 ? 100 : 0);
        put_monster(b, &nb, us, i, 3, late + (i == 600 ? 90 : 0), 0.5, i < 6 || (i - 6) % 200 < 100 ? 10 : 10,
                    i < 912 ? 100 : i > 1000 && i < 1010 ? 100 : 0);
    }
    for (int i = 0; i < 2; ++i) {
        snprintf(path[i], sizeof path[i], "%s/%s", tmp, names[i]);
        FILE *f = fopen(path[i], "wb");
        if (!f || fwrite(i ? b : a, 1, i ? nb : na, f) != (i ? nb : na) || fclose(f) || !open_game(path[i], &g[i]))
            return 0;
        remove(path[i]);
    }
    from_us = g[0].frames[0].f.us + 700000;
    to_us = g[0].frames[g[0].n - 1].f.us;
    uint64_t lag = best_lag(&g[0], &g[1], 0, -1);
    result raw = {0}, right = {0};
    deaths d = {0};
    measure(&g[0], &g[1], 0, -1, 0, 0, &raw);
    measure(&g[0], &g[1], 0, -1, lag, 0, &right);
    count_deaths(&g[0], &g[1], &d);
    int ok = g[0].n == 1200 && g[1].frames[1].p[2].pos[0] == 4 && lag == 100000 && part(&raw.place, 0.5) > 20 && part(&right.place, 0.5) < 0.5 && fabs(part(&right.turn, 0.5) - 28.65) < 0.1 &&
             fabs(share(right.other_move, right.looks) - 47) < 6 && right.jumps == 2 && d.died == 1 && d.both == 1 && d.only_shown == 1 &&
             d.up_again == 1 && fabs(part(&d.delay, 0.5) - 200) < 20;
    for (int i = 0; i < 2; ++i)
        ok = ok && !g[i].frames[g[i].n - 1].busy[4];
    printf("compare: self-check %s (lag %llu, place %.2f to %.2f, turn %.2f, move %.1f, jumps %zu, deaths %zu %zu %zu, up %zu, delay %.0f)\n",
           ok ? "passed" : "FAILED", (unsigned long long)lag, part(&raw.place, 0.5), part(&right.place, 0.5), part(&right.turn, 0.5),
           share(right.other_move, right.looks), right.jumps, d.died, d.both, d.only_shown, d.up_again, part(&d.delay, 0.5));
    return ok;
}

static int compare(const game g[2], const char *path, const char *name, double fixed)
{
    double rates[4];
    uint64_t end[2] = {g[0].frames[g[0].n - 1].f.us, g[1].frames[g[1].n - 1].f.us};
    from_us = (g[0].frames[0].f.us > g[1].frames[0].f.us ? g[0].frames[0].f.us : g[1].frames[0].f.us) + 3000000;
    to_us = end[0] < end[1] ? end[0] : end[1];
    if (to_us < from_us + 5000000) {
        fprintf(stderr, "compare: less than five seconds together\n");
        return 1;
    }
    wire(path, rates);
    if (!name) {
        printf("%.1f seconds together, host %.1f and guest %.1f pictures a second\n", (double)(to_us - from_us) / 1e6, rate(&g[0]),
               rate(&g[1]));
        printf("network: host to guest %.1f kB/s in %.0f packets/s, guest to host %.1f kB/s in %.0f packets/s\n", rates[0], rates[2],
               rates[1], rates[3]);
    }
    int self[2] = {g[0].frames[g[0].n - 1].f.self, g[1].frames[g[1].n - 1].f.self};
    for (int view = 0; view < 3; ++view) {
        static const char *const titles[] = {"monsters on the guest's screen", "the host on the guest's screen",
                                             "the guest on the host's screen"};
        static const char *const shorts[] = {"", "host on guest's screen", "guest on host's screen"};
        const game *truth = &g[view == 2], *shown = &g[view != 2];
        int id = view ? self[view == 2] : -1;
        uint64_t lag = fixed >= 0 ? (uint64_t)(fixed * 1000) : best_lag(truth, shown, view > 0, id);
        deaths d = {0};
        if (!view)
            count_deaths(truth, shown, &d);
        result r[2] = {0};
        for (int corrected = 0; corrected < 2; ++corrected) {
            measure(truth, shown, view > 0, id, corrected ? lag : 0, 0, &r[corrected]);
            if (!name)
                print(titles[view], corrected ? lag : 0, &r[corrected], view > 0);
        }
        if (name)
            row(name, shorts[view], lag, &r[0], &r[1], view > 0);
        if (name && !view)
            row_of_deaths(name, &d, rates, g);
        for (int i = 0; i < 2; ++i) {
            free(r[i].place.v);
            free(r[i].turn.v);
            free(r[i].tilt.v);
        }
        if (!view && !name) {
            printf("deaths: %zu at the host, %zu of them never seen by the guest, %zu only on the guest's screen, %zu stood up again\n",
                   d.died, d.only_truth, d.only_shown, d.up_again);
            printf("  delay of a death (ms) median %.0f  95%% %.0f  worst %.0f  earliest %.0f\n", part(&d.delay, 0.5),
                   part(&d.delay, 0.95), part(&d.delay, 1), part(&d.delay, 0));
        }
        free(d.delay.v);
    }
    return 0;
}

int main(int argc, char **argv)
{
    game g[2];
    const char *files[2 * NX_NET_PEERS_MAX - 1], *name = NULL;
    double fixed = -1;
    int n = 0, players = 2, failed = 0;
    for (int i = 1; i < argc; ++i) {
        if (!strcmp(argv[i], "--check"))
            return !self_check();
        else if (!strcmp(argv[i], "--lag") && i + 1 < argc)
            fixed = atof(argv[++i]);
        else if (!strcmp(argv[i], "--row") && i + 1 < argc)
            name = argv[++i];
        else if (!strcmp(argv[i], "--players") && i + 1 < argc) {
            const char *arg = argv[++i];
            if (*arg < '1' || *arg > '9' || strlen(arg) > 2 || arg[strspn(arg, "0123456789")])
                return 2;
            players = atoi(arg);
        } else if (n < 2 * NX_NET_PEERS_MAX - 1 && strncmp(argv[i], "--", 2))
            files[n++] = argv[i];
        else
            return 2;
    }
    if (players < 2 || players > NX_NET_PEERS_MAX || (n != players && n != 2 * players - 1)) {
        fprintf(stderr, "usage: compare [--players N] HOST.bin GUEST.bin [wire.txt] ... [--lag MS] [--row NAME]\n       compare --check\n");
        return 2;
    }
    if (!open_game(files[0], &g[0]))
        return 1;
    int stride = n == players ? 1 : 2;
    for (int seat = 1, i = 1; seat < players; ++seat, i += stride) {
        char label[512];
        const char *title = name;
        if (!open_game(files[i], &g[1])) {
            failed = 1;
            continue;
        }
        if (players > 2) {
            if (name) {
                if (seat == 1)
                    snprintf(label, sizeof label, "%s join", name);
                else
                    snprintf(label, sizeof label, "%s join%d", name, seat);
                title = label;
            } else
                printf("%s (player %d)\n", files[i], g[1].frames[g[1].n - 1].f.self);
        }
        failed |= compare(g, stride == 2 ? files[i + 1] : "", title, fixed);
        free(g[1].frames);
        free(g[1].data);
    }
    free(g[0].frames);
    free(g[0].data);
    return failed;
}
