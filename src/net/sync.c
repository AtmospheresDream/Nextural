#include "net_int.h"

static size_t str_len(const char *s, size_t max)
{
    size_t i = 0;
    if (!s)
        return 0;
    while (i <= max && s[i])
        i++;
    return i;
}

void nxn_sync_reset(nx_net *n, int vars)
{
    int i;
    if (!n->ents || !n->mods)
        return;
    memset(n->ents, 0, (NX_NET_ENTITIES_MAX + 1) * sizeof *n->ents);
    n->ent_cursor = n->ent_high = 0;
    if (!vars)
        return;
    for (i = 0; i < n->nmods; i++)
        if (n->mods[i].vars) {
            memset(n->mods[i].vars, 0, NX_NET_VARS_PER_MOD * sizeof *n->mods[i].vars);
            n->mods[i].nvars = 0;
        }
}

static nxn_var *var_find(nxn_mod *m, const char *name, size_t len)
{
    int i;
    for (i = 0; i < m->nvars; i++)
        if (strlen(m->vars[i].name) == len && !memcmp(m->vars[i].name, name, len))
            return &m->vars[i];
    return NULL;
}

static int var_same(const nx_net_var *a, const nx_net_var *b)
{
    return a->type == b->type && a->num == b->num && a->len == b->len && !memcmp(a->str, b->str, a->len);
}

static nxn_var *var_slot(nxn_mod *m, const char *name, size_t len)
{
    nxn_var *v = var_find(m, name, len);
    if (v || m->nvars >= NX_NET_VARS_PER_MOD)
        return v;
    v = &m->vars[m->nvars++];
    memset(v, 0, sizeof *v);
    memcpy(v->name, name, len);
    return v;
}

static size_t var_body(const nxn_var *v, uint8_t *buf, size_t cap)
{
    nxn_wr w;
    size_t nl = strlen(v->name);
    w.p = buf;
    w.cap = cap;
    w.n = 0;
    w.bad = 0;
    nxn_w8(&w, (uint32_t)nl);
    nxn_wbytes(&w, v->name, nl);
    nxn_encode_var(&w, &v->v);
    return w.bad ? 0 : w.n;
}

int nx_net_var_set(nx_net *n, int mod, const char *name, const nx_net_var *value)
{
    size_t nl = str_len(name, NX_NET_NAME_MAX);
    nx_net_var v;
    nxn_var *slot;
    if (!n || !value || n->state != NX_NET_HOSTING || mod < 0 || mod >= n->nmods || !n->mods[mod].net ||
        !nxn_ident_ok(name, nl, 0) || !nxn_var_ok(value))
        return 0;
    v = *value;
    if (v.type != NX_NET_VAR_STR)
        v.len = 0;
    if (v.type != NX_NET_VAR_NUM && v.type != NX_NET_VAR_BOOL)
        v.num = 0;
    memset(v.str + v.len, 0, sizeof v.str - v.len);
    slot = var_slot(&n->mods[mod], name, nl);
    if (!slot)
        return 0;
    if (slot->v.type != NX_NET_VAR_NONE && var_same(&slot->v, &v))
        return 1;
    slot->v = v;
    slot->dirty = 1;
    return 1;
}

int nx_net_var_get(const nx_net *n, int mod, const char *name, nx_net_var *out)
{
    size_t nl = str_len(name, NX_NET_NAME_MAX);
    nxn_var *v;
    if (!n || !out || mod < 0 || mod >= n->nmods || !n->mods[mod].net || !nxn_ident_ok(name, nl, 0))
        return 0;
    v = var_find(&n->mods[mod], name, nl);
    if (!v)
        return 0;
    *out = v->v;
    return 1;
}

static int state_ok(unsigned fields, const nx_net_entity *s)
{
    int i;
    for (i = 0; i < 3; i++)
        if (((fields & NX_NET_SYNC_POS) && !nxn_finf(s->pos[i])) || ((fields & NX_NET_SYNC_ORI) && !nxn_finf(s->ori[i])))
            return 0;
    return !(fields & NX_NET_SYNC_HP) || nxn_finf(s->hp);
}

static uint32_t q_pos(float f)
{
    double d = (double)f * 16.0;
    int32_t v;
    if (d >= 2147483647.0)
        v = INT32_MAX;
    else if (d <= -2147483648.0)
        v = INT32_MIN;
    else
        v = (int32_t)(d < 0 ? d - 0.5 : d + 0.5);
    return (uint32_t)v;
}

static uint32_t q_ang(float f)
{
    double t = (double)f / 360.0, frac;
    if (!(t > -1e9 && t < 1e9))
        return 0;
    frac = t - (double)(int64_t)t;
    if (frac < 0)
        frac += 1.0;
    return (uint32_t)(int64_t)(frac * 65536.0 + 0.5) & 0xFFFFu;
}

static void put_state(nxn_wr *w, unsigned fields, const nx_net_entity *s)
{
    uint32_t u;
    int i;
    if (fields & NX_NET_SYNC_POS)
        for (i = 0; i < 3; i++)
            nxn_w32(w, q_pos(s->pos[i]));
    if (fields & NX_NET_SYNC_ORI)
        for (i = 0; i < 3; i++)
            nxn_w16(w, q_ang(s->ori[i]));
    if (fields & NX_NET_SYNC_HP) {
        memcpy(&u, &s->hp, 4);
        nxn_w32(w, u);
    }
}

static size_t snap_body(int id, const nxn_ent *e, uint8_t *buf, size_t cap)
{
    nxn_wr w;
    size_t kl = strlen(e->kind);
    w.p = buf;
    w.cap = cap;
    w.n = 0;
    w.bad = 0;
    nxn_w16(&w, (uint32_t)id);
    nxn_w8(&w, (uint32_t)kl);
    nxn_wbytes(&w, e->kind, kl);
    nxn_w8(&w, e->fields);
    put_state(&w, e->fields, &e->st);
    return w.bad ? 0 : w.n;
}

static size_t delta_body(int id, unsigned mask, const nx_net_entity *s, uint8_t *buf, size_t cap)
{
    nxn_wr w;
    w.p = buf;
    w.cap = cap;
    w.n = 0;
    w.bad = 0;
    nxn_w16(&w, (uint32_t)id);
    nxn_w8(&w, mask);
    if (s)
        put_state(&w, mask, s);
    return w.bad ? 0 : w.n;
}

int nx_net_entity_add(nx_net *n, int mod, const char *kind, unsigned fields, int rate, const nx_net_entity *state)
{
    size_t kl = str_len(kind, NX_NET_KIND_MAX);
    int id, i, own = 0, spare = 0;
    nxn_ent *e;
    if (!n || !state || n->state != NX_NET_HOSTING || mod < 0 || mod >= n->nmods || !n->mods[mod].net ||
        !nxn_kind_ok(kind, kl))
        return 0;
    if (fields == 0)
        fields = NX_NET_SYNC_ALL;
    if (rate == 0)
        rate = 15;
    if ((fields & ~NX_NET_SYNC_ALL) || rate < 1 || rate > 30 || !state_ok(fields, state))
        return 0;
    for (id = 0, i = NX_NET_ENTITIES_MAX; i; i--) {
        if (n->ents[i].used) {
            own += n->ents[i].mod == mod;
            continue;
        }
        spare++;
        id = i;
    }
    if (own >= spare)
        return 0;
    if (id > n->ent_high)
        n->ent_high = id;
    e = &n->ents[id];
    memset(e, 0, sizeof *e);
    e->used = 1;
    e->mod = (uint8_t)mod;
    e->fields = (uint8_t)fields;
    e->rate = (uint8_t)rate;
    e->pending = NXN_PEND_SPAWN;
    memcpy(e->kind, kind, kl);
    e->st = *state;
    return id;
}

static int changed(const nxn_ent *e, const nx_net_entity *state)
{
    if ((e->fields & NX_NET_SYNC_HP) && e->st.hp != state->hp)
        return 1;
    for (int i = 0; i < 3; i++) {
        if ((e->fields & NX_NET_SYNC_POS) && q_pos(e->st.pos[i]) != q_pos(state->pos[i]))
            return 1;
        if ((e->fields & NX_NET_SYNC_ORI) && q_ang(e->st.ori[i]) != q_ang(state->ori[i]))
            return 1;
    }
    return 0;
}

int nx_net_entity_update(nx_net *n, int netid, const nx_net_entity *state)
{
    nxn_ent *e;
    if (!n || !state || n->state != NX_NET_HOSTING || netid < 1 || netid > NX_NET_ENTITIES_MAX)
        return 0;
    e = &n->ents[netid];
    if (!e->used || e->pending == NXN_PEND_REMOVE || !state_ok(e->fields, state))
        return 0;
    if (n->guests > 3 && !e->dirty && !changed(e, state))
        return 1;
    e->st = *state;
    e->dirty = 1;
    return 1;
}

int nx_net_entity_remove(nx_net *n, int netid)
{
    nxn_ent *e;
    if (!n || n->state != NX_NET_HOSTING || netid < 1 || netid > NX_NET_ENTITIES_MAX)
        return 0;
    e = &n->ents[netid];
    if (!e->used || e->pending == NXN_PEND_REMOVE)
        return 0;
    if (e->pending == NXN_PEND_SPAWN)
        memset(e, 0, sizeof *e);
    else
        e->pending = NXN_PEND_REMOVE;
    return 1;
}

void nxn_sync_snapshot_begin(nx_net *n, nxn_peer *p)
{
    (void)n;
    p->snap = 1;
    p->snap_mod = 0;
    p->snap_var = 0;
    p->snap_ent = 1;
}

static void snapshot_step(nx_net *n, nxn_peer *p)
{
    uint8_t body[256];
    size_t len;
    while (p->snap) {
        if (nxn_rel_inflight(p) >= NXN_SNAP_INFLIGHT)
            return;
        if (p->snap_mod < n->nmods) {
            nxn_mod *m = &n->mods[p->snap_mod];
            if (!m->net || p->snap_var >= m->nvars) {
                p->snap_mod++;
                p->snap_var = 0;
                continue;
            }
            len = var_body(&m->vars[p->snap_var], body, sizeof body);
            if (!nxn_queue(n, p, NXN_R_VAR, p->snap_mod, 0, body, len, NXN_Q_REL | NXN_Q_MODB))
                return;
            p->snap_var++;
            continue;
        }
        if (p->snap_ent <= n->ent_high) {
            nxn_ent *e = &n->ents[p->snap_ent];
            if (e->used && !e->pending) {
                len = snap_body(p->snap_ent, e, body, sizeof body);
                if (!nxn_queue(n, p, NXN_R_SNAP, e->mod, 0, body, len, NXN_Q_REL | NXN_Q_MODB))
                    return;
            }
            p->snap_ent++;
            continue;
        }
        p->snap = 0;
    }
}

void nxn_sync_flush(nx_net *n)
{
    uint8_t body[256];
    size_t len;
    int i, k, id;
    if (n->state != NX_NET_HOSTING)
        return;
    for (i = 0; i < n->nmods; i++) {
        nxn_mod *m = &n->mods[i];
        if (!m->net)
            continue;
        for (k = 0; k < m->nvars; k++) {
            if (!m->vars[k].dirty)
                continue;
            len = var_body(&m->vars[k], body, sizeof body);
            if (!nxn_queue_all(n, NXN_R_VAR, i, 0, body, len, NXN_Q_REL | NXN_Q_MODB))
                break;
            m->vars[k].dirty = 0;
        }
    }
    int start = n->ent_cursor < n->ent_high ? n->ent_cursor : 0;
    for (k = 0; k < n->ent_high; k++) {
        nxn_ent *e;
        uint64_t interval;
        id = 1 + start + k;
        if (id > n->ent_high)
            id -= n->ent_high;
        e = &n->ents[id];
        if (!e->used)
            continue;
        if (e->pending == NXN_PEND_REMOVE) {
            len = delta_body(id, 0x80u, NULL, body, sizeof body);
            if (nxn_queue_all(n, NXN_R_DELTA, e->mod, 0, body, len, NXN_Q_REL | NXN_Q_MODB))
                memset(e, 0, sizeof *e);
            continue;
        }
        if (e->pending == NXN_PEND_SPAWN) {
            len = snap_body(id, e, body, sizeof body);
            if (nxn_queue_all(n, NXN_R_SNAP, e->mod, 0, body, len, NXN_Q_REL | NXN_Q_MODB)) {
                e->pending = 0;
                e->dirty = 0;
                e->last_sent = n->now;
            }
            continue;
        }
        interval = 1000u / e->rate;
        if (n->now - e->last_sent < interval || (!e->dirty && n->now - e->last_sent < NXN_KEYFRAME_MS))
            continue;
        len = delta_body(id, e->fields, &e->st, body, sizeof body);
        for (i = 0; i < NX_NET_PEERS_MAX; i++)
            if (n->peers[i].used && n->peers[i].linked)
                (void)nxn_queue(n, &n->peers[i], NXN_R_DELTA, e->mod, 0, body, len, NXN_Q_MODB);
        e->dirty = 0;
        e->last_sent = n->now;
    }
    if (n->guests > 3)
        n->ent_cursor = start + 1 < n->ent_high ? start + 1 : 0;
    else
        n->ent_cursor = (n->ent_cursor + 1) % NX_NET_ENTITIES_MAX;
    for (i = 0; i < NX_NET_PEERS_MAX; i++)
        if (n->peers[i].used && n->peers[i].linked && !n->peers[i].kick_pending && n->peers[i].snap)
            snapshot_step(n, &n->peers[i]);
}

static int on_snap(nx_net *n, int mod, const uint8_t *body, size_t len, int cur)
{
    nxn_snap_p sp;
    nxn_ent *e;
    size_t kl;
    if (!nxn_dec_snap(body, len, &sp))
        return -1;
    if (!cur)
        return 0;
    kl = strlen(sp.kind);
    e = &n->ents[sp.id];
    if (e->used && (e->mod != mod || strcmp(e->kind, sp.kind))) {
        memset(e, 0, sizeof *e);
        if (n->cb.entity_remove)
            n->cb.entity_remove(n->cb.user, sp.id);
    }
    if (e->used) {
        e->fields = sp.fields;
        e->st = sp.st;
        if (n->cb.entity_update)
            n->cb.entity_update(n->cb.user, sp.id, sp.fields, &e->st);
        return 0;
    }
    e->used = 1;
    e->mod = (uint8_t)mod;
    e->fields = sp.fields;
    memcpy(e->kind, sp.kind, kl + 1);
    e->st = sp.st;
    if (n->cb.entity_spawn)
        n->cb.entity_spawn(n->cb.user, mod, sp.id, e->kind, sp.fields, &e->st);
    return 0;
}

static int on_delta(nx_net *n, int mod, const uint8_t *body, size_t len, int cur)
{
    nxn_delta_p dp;
    nxn_ent *e;
    int i;
    if (!nxn_dec_delta(body, len, &dp))
        return -1;
    e = &n->ents[dp.id];
    if (!cur || !e->used || e->mod != mod)
        return 0;
    if (dp.removed) {
        memset(e, 0, sizeof *e);
        if (n->cb.entity_remove)
            n->cb.entity_remove(n->cb.user, dp.id);
        return 0;
    }
    for (i = 0; i < 3; i++) {
        if (dp.mask & NX_NET_SYNC_POS)
            e->st.pos[i] = dp.st.pos[i];
        if (dp.mask & NX_NET_SYNC_ORI)
            e->st.ori[i] = dp.st.ori[i];
    }
    if (dp.mask & NX_NET_SYNC_HP)
        e->st.hp = dp.st.hp;
    if (n->cb.entity_update)
        n->cb.entity_update(n->cb.user, dp.id, dp.mask, &e->st);
    return 0;
}

static int on_var(nx_net *n, int mod, const uint8_t *body, size_t len)
{
    nxn_var_p vp;
    nxn_var *slot;
    if (!nxn_dec_var(body, len, &vp))
        return -1;
    slot = var_slot(&n->mods[mod], vp.name, vp.name_len);
    if (!slot)
        return -1;
    if (slot->v.type != NX_NET_VAR_NONE && var_same(&slot->v, &vp.v))
        return 0;
    slot->v = vp.v;
    if (n->cb.var_changed)
        n->cb.var_changed(n->cb.user, mod, slot->name, &slot->v);
    return 0;
}

int nxn_sync_record(nx_net *n, const nxn_record *rec, int cur)
{
    if (rec->kind == NXN_R_SNAP)
        return on_snap(n, rec->mod, rec->body, rec->len, cur);
    if (rec->kind == NXN_R_DELTA)
        return on_delta(n, rec->mod, rec->body, rec->len, cur);
    if (rec->kind == NXN_R_VAR)
        return on_var(n, rec->mod, rec->body, rec->len);
    return -1;
}
