#include "mod_coop_beasts.h"

coop_layout placements;
void (*coop_row_log)(const char *, unsigned, unsigned, unsigned, int);
static uint8_t sent, reply, removed[COOP_BITS];
static unsigned host_round;

uint16_t coop_row_of(nx_game_ent ent)
{
    unsigned i = placements.find ? placements.find(ent) : COOP_NONE;
    return i < placements.count && coop_same_ent(placements.at[i].ent, ent) ? (uint16_t)i : COOP_NONE;
}

int coop_actor_at(unsigned i, nx_actor *a)
{
    const coop_row *r = i < placements.count ? &placements.at[i] : NULL;
    return r && !r->removed && r->roots == 1 && coop_row_of(r->ent) == i &&
           nx_engine_actor(r->ent, a) && a->kind && !strcmp(r->name, a->kind);
}

int coop_page_start(uint8_t *b, int to, int op)
{
    uint32_t load = to == NX_NET_HOST_ID ? coop.loads : people[to].load;
    uint32_t stamp = coop_stamp(coop.now);
    b[0] = (uint8_t)op;
    memcpy(b + 1, &coop.round, 4);
    memcpy(b + 5, &load, 4);
    memcpy(b + 9, &coop.ticks, 4);
    memcpy(b + 13, &stamp, 4);
    memcpy(b + 17, (uint8_t[]){0, 0, 1, 0}, 4);
    return COOP_HEADER;
}

void coop_rows_left(int id)
{
    people[id].proof = 0;
    sent &= (uint8_t)~(1u << (id - 1));
    if (id == NX_NET_HOST_ID) {
        reply = 0;
        host_round = 0;
    }
}

void coop_rows_reset(void)
{
    for (int id = 1; id <= NX_NET_PEERS_MAX; ++id)
        coop_rows_left(id);
    memset(removed, 0, sizeof removed);
}

int coop_exact(int id) { return people[id].proof == 2; }

static int proof(int id)
{
    uint8_t data[COOP_HEADER + 34] = {0};
    uint16_t count = placements.valid ? placements.count : COOP_NONE;
    coop_page_start(data, id, MAP_PROOF);
    memcpy(data + COOP_HEADER, &count, 2);
    if (placements.valid)
        memcpy(data + COOP_HEADER + 2, placements.digest, 32);
    return coop_mail(id, id == NX_NET_HOST_ID ? IMPACT : WORLD_PAGE, data, sizeof data);
}

static int passes(const char *name)
{
    static const char *const once[] = {"xDeco", "xMarkZone", "xTrigExplo", "xTrigQuake", "xTrigSmoke", "xTrigSound"};
    return coop_monster(name) || coop_listed(name, once, NX_COUNT(once));
}

static int remove_row(unsigned row)
{
    const coop_row *r = &placements.at[row];
    nx_actor a;
    if (r->removed)
        return 1;
    if (!coop_actor_at(row, &a))
        return 0;
    if (coop_monster(r->name))
        return puppet_number(a.ent) < 0 && nx_engine_beast_end(a.ent, NX_BEAST_GONE, 0);
    return !r->kind && coop_props.pass && coop_props.pass(a.ent, coop.ready_at != 0);
}

static void tell_fallen(void)
{
    uint8_t data[COOP_HEADER + COOP_BITS] = {0}, *bits = data + COOP_HEADER;
    int news = 0;
    if (coop.ticks % 20)
        return;
    for (unsigned i = 0; i < placements.count; ++i) {
        const coop_row *r = &placements.at[i];
        if (!r->removed || (placements.gone[i / 8] >> (i % 8) & 1) || coop_monster(r->name) || !passes(r->name))
            continue;
        bits[i / 8] |= (uint8_t)(1u << (i % 8));
        news = 1;
    }
    if (!news)
        return;
    for (int id = 2; id <= NX_NET_PEERS_MAX; ++id) {
        if (!coop_exact(id) || !(sent >> (id - 1) & 1))
            continue;
        coop_page_start(data, id, MAP_GONE);
        if (!nx_net_spare(coop.net, coop.wire, id, 50) || !coop_mail(id, WORLD_PAGE, data, sizeof data))
            return;
    }
    for (unsigned i = 0; i < COOP_BITS; ++i)
        placements.gone[i] |= bits[i];
}

int coop_prove(int id)
{
    person *p = &people[id];
    if (!p->proof && nx_net_spare(coop.net, coop.wire, id, 50) && proof(id))
        p->proof = 1;
    if (p->proof < 2)
        return 0;
    uint8_t bit = (uint8_t)(1u << (id - 1));
    if (p->proof == 2 && !(sent & bit)) {
        uint8_t data[COOP_HEADER + COOP_BITS];
        coop_page_start(data, id, MAP_GONE);
        for (unsigned i = 0; i < placements.count; ++i)
            if (placements.at[i].removed && passes(placements.at[i].name))
                placements.gone[i / 8] |= (uint8_t)(1u << (i % 8));
        memcpy(data + COOP_HEADER, placements.gone, COOP_BITS);
        if (memcmp(placements.gone, (uint8_t[COOP_BITS]){0}, COOP_BITS) &&
            (!nx_net_spare(coop.net, coop.wire, id, 50) || !coop_mail(id, WORLD_PAGE, data, sizeof data)))
            return 0;
        sent |= bit;
    }
    return 1;
}

int coop_rows_hear(int from, const coop_page *page, const uint8_t *data)
{
    int host = nx_net_is_host(coop.net);
    person *p = &people[from];
    if (page->op == MAP_PROOF) {
        if (host ? p->proof != 1 : host_round && (int32_t)(page->round - host_round) < 0)
            return 1;
        uint16_t count;
        memcpy(&count, data, 2);
        int same = placements.valid && count == placements.count && !memcmp(data + 2, placements.digest, 32);
        if (!same)
            nx_log("co-op: %s, %s. Placements stay local.", nx.map,
                   !placements.valid || count == COOP_NONE ? "no map proof" :
                   count != placements.count ? "different row count" : "different map or rules");
        if (!host) {
            if (coop.round != page->round) {
                coop_doors_reset();
                coop_charges_reset();
                memset(removed, 0, sizeof removed);
            }
            coop_enter_round(page->round);
            host_round = page->round;
            reply = 1;
            if (!same) {
                coop_beasts_release();
                coop_break_ready(coop.round);
            }
        }
        p->proof = same ? 2 : 3;
        return 1;
    }
    if (page->op != MAP_GONE)
        return 0;
    if (!coop_exact(from))
        return 1;
    for (unsigned i = 0; i < COOP_ROWS; ++i)
        if ((data[i / 8] >> (i % 8) & 1) && (i >= placements.count || !passes(placements.at[i].name)))
            return 1;
    for (unsigned i = 0; i < COOP_BITS; ++i)
        removed[i] |= data[i];
    return 1;
}

void coop_rows_frame(void)
{
    if (nx_net_is_host(coop.net)) {
        tell_fallen();
        return;
    }
    if (reply && proof(NX_NET_HOST_ID))
        reply = 0;
    if (!coop_exact(NX_NET_HOST_ID))
        return;
    for (unsigned i = 0; i < COOP_BITS; ++i) {
        uint8_t bits = removed[i];
        removed[i] = 0;
        for (unsigned j = 0; bits; ++j, bits >>= 1) {
            unsigned row = 8 * i + j;
            if (!(bits & 1) || !remove_row(row))
                continue;
            if (coop_row_log)
                coop_row_log("removed", row, 0, coop.round, 1);
        }
    }
}
