#include "net_int.h"

#include <stdio.h>

static const char *const type_names[] = {"bool", "u8", "u16", "u32", "i32", "f32", "str", "vec3", "blob"};

static size_t name_len(const char *s)
{
    size_t i = 0;
    if (!s)
        return 0;
    while (i <= NX_NET_NAME_MAX && s[i])
        i++;
    return i;
}

int nx_net_define(nx_net *n, int mod, const char *name, const nx_net_field *fields, int nfields, int reliable,
                  int rpc)
{
    nxn_mod *md;
    nxn_msg *m;
    size_t nl = name_len(name);
    int i, j;
    if (!n)
        return NX_NET_E_ARG;
    if (n->frozen)
        return NX_NET_E_STATE;
    if (mod < 0 || mod >= n->nmods || !n->mods[mod].net)
        return NX_NET_E_MOD;
    md = &n->mods[mod];
    if (!nxn_ident_ok(name, nl, 0))
        return NX_NET_E_NAME;
    for (i = 0; i < md->nmsgs; i++)
        if (!strcmp(md->msgs[i].name, name))
            return NX_NET_E_DUP;
    if (md->nmsgs >= nxn_message_limit(md))
        return NX_NET_E_FULL;
    if (nfields < 0 || nfields > NX_NET_FIELDS_MAX || (nfields && !fields))
        return NX_NET_E_FIELD;
    for (i = 0; i < nfields; i++) {
        size_t fl = name_len(fields[i].name);
        if (!nxn_ident_ok(fields[i].name, fl, 1) || (unsigned)fields[i].type > NX_NET_BLOB)
            return NX_NET_E_FIELD;
        for (j = 0; j < i; j++)
            if (!strcmp(fields[i].name, fields[j].name))
                return NX_NET_E_FIELD;
    }
    m = &md->msgs[md->nmsgs];
    memset(m, 0, sizeof *m);
    memcpy(m->name, name, nl);
    m->nfields = (uint8_t)nfields;
    m->reliable = reliable != 0;
    m->rpc = rpc != 0;
    for (i = 0; i < nfields; i++) {
        nx_net_type t = fields[i].type;
        for (j = i; j > 0 && strcmp(m->fname[j - 1], fields[i].name) > 0; j--) {
            memcpy(m->fname[j], m->fname[j - 1], sizeof m->fname[j]);
            m->pub[j].type = m->pub[j - 1].type;
        }
        memset(m->fname[j], 0, sizeof m->fname[j]);
        memcpy(m->fname[j], fields[i].name, name_len(fields[i].name));
        m->pub[j].type = t;
    }
    for (i = 0; i < nfields; i++)
        m->pub[i].name = m->fname[i];
    return md->nmsgs++;
}

int nx_net_find(const nx_net *n, int mod, const char *name)
{
    int i;
    if (!n || !name || mod < 0 || mod >= n->nmods || !n->mods[mod].net)
        return -1;
    for (i = 0; i < n->mods[mod].nmsgs; i++)
        if (!strcmp(n->mods[mod].msgs[i].name, name))
            return i;
    return -1;
}

int nx_net_msg_info_get(const nx_net *n, int mod, int msg, nx_net_msg_info *out)
{
    const nxn_msg *m;
    if (!n || !out || mod < 0 || mod >= n->nmods || !n->mods[mod].net || msg < 0 || msg >= n->mods[mod].nmsgs)
        return NX_NET_E_ARG;
    m = &n->mods[mod].msgs[msg];
    out->name = m->name;
    out->nfields = m->nfields;
    out->fields = m->pub;
    out->reliable = m->reliable;
    out->rpc = m->rpc;
    return NX_NET_OK;
}

static void hash_line(nx_sha256_ctx *c, const char *s)
{
    nx_sha256_update(c, s, strlen(s));
}

static void schema_hash(const nx_net *n, uint8_t out[NX_NET_HASH_LEN])
{
    nx_sha256_ctx c;
    char line[160];
    int i, k, f;
    nx_sha256_init(&c);
    hash_line(&c, "nextural-net-schema 2\n");
    for (i = 0; i < n->nmods; i++) {
        const nxn_mod *m = &n->mods[i];
        snprintf(line, sizeof line, "mod %d %s %d\n", i, m->id, m->net);
        hash_line(&c, line);
        for (k = 0; k < m->nmsgs; k++) {
            const nxn_msg *g = &m->msgs[k];
            snprintf(line, sizeof line, "%s %d %s %d\n", g->rpc ? "rpc" : "msg", k, g->name, g->reliable);
            hash_line(&c, line);
            for (f = 0; f < g->nfields; f++) {
                snprintf(line, sizeof line, "field %s %s\n", g->fname[f], type_names[g->pub[f].type]);
                hash_line(&c, line);
            }
        }
    }
    nx_sha256_final(&c, out);
}

void nxn_schema_compute(nx_net *n)
{
    schema_hash(n, n->schema);
}

static int write_rows(const nx_net_about *about, int count, int titles, nxn_wr *w)
{
    nxn_w16(w, (uint32_t)count);
    for (int i = 0; i < count; i++) {
        size_t before = w->n, id = name_len(about[i].id), title = titles ? strlen(about[i].title) : 0;
        nxn_w8(w, (uint32_t)id);
        nxn_wbytes(w, about[i].id, id);
        for (int k = 0; k < 3; k++)
            nxn_w16(w, about[i].version[k]);
        nxn_wbytes(w, about[i].mark, sizeof about[i].mark);
        nxn_w8(w, about[i].stopped != 0);
        nxn_w8(w, (uint32_t)title);
        nxn_wbytes(w, about[i].title, title);
        if (w->bad) {
            w->n = before;
            return 0;
        }
    }
    return 1;
}

size_t nxn_write_rows(const nx_net_about *about, int count, uint8_t out[NX_NET_DETAIL_MAX])
{
    nxn_wr full = {out, NX_NET_DETAIL_MAX, 0, 0}, bare = full;
    if (count < 0 || count > NX_NET_MODS_MAX || (count && !about))
        return 0;
    if (write_rows(about, count, 1, &full))
        return full.n;
    write_rows(about, count, 0, &bare);
    return bare.n;
}

void nxn_prepare_rows(nx_net *n, const nx_net_about *about, int count)
{
    if (about && count >= 2 && count <= NX_NET_MODS_MAX) {
        nxn_wr full = {n->rows, NX_NET_DETAIL_MAX - (size_t)count, 0, 0}, bare = full;
        if (write_rows(about, count, 1, &full) || write_rows(about, count, 0, &bare)) {
            n->nrows = full.bad ? bare.n : full.n;
            n->row_order = count;
            return;
        }
    }
    n->nrows = nxn_write_rows(about, count, n->rows);
}

int nx_net_host_mods(const nx_net *n, nx_net_about *out, int max, int *total)
{
    nxn_rd r;
    int count = 0;
    *total = 0;
    if (!n || n->host_code != NXN_REJ_MODS || !n->nhost_detail)
        return -1;
    nxn_rd_init(&r, n->host_detail, n->nhost_detail);
    *total = nxn_r16(&r);
    while (r.i < r.n && count < max) {
        nx_net_about a = {0};
        size_t len = nxn_r8(&r);
        const uint8_t *id = nxn_rbytes(&r, len);
        if (r.bad || len > NX_NET_NAME_MAX)
            return -1;
        memcpy(a.id, id, len);
        for (int k = 0; k < 3; k++)
            a.version[k] = nxn_r16(&r);
        const uint8_t *mark = nxn_rbytes(&r, sizeof a.mark);
        a.stopped = nxn_r8(&r);
        len = nxn_r8(&r);
        const uint8_t *title = nxn_rbytes(&r, len);
        if (r.bad || len > NX_NET_TITLE_MAX)
            return -1;
        memcpy(a.mark, mark, sizeof a.mark);
        memcpy(a.title, title, len);
        out[count++] = a;
    }
    return count;
}

int nx_net_host_order(const nx_net *n, uint8_t out[NX_NET_MODS_MAX])
{
    if (n && n->host_code == NXN_REJ_MODS && n->host_order) {
        memcpy(out, n->host_detail + n->nhost_detail, (size_t)n->host_order);
        return n->host_order;
    }
    if (!n || n->host_code != NXN_REJ_ORDER || n->nhost_detail != (size_t)n->norder)
        return 0;
    memcpy(out, n->host_detail, n->nhost_detail);
    return n->norder;
}

int nx_net_unproven(const nx_net *n) { return n && n->unproven; }

int nx_net_host_version(const nx_net *n, uint16_t out[4])
{
    nxn_rd r;
    if (!n || n->host_code != NXN_REJ_VERSION || !n->nhost_detail)
        return 0;
    nxn_rd_init(&r, n->host_detail, n->nhost_detail);
    for (int k = 0; k < 4; k++)
        out[k] = nxn_r16(&r);
    return !r.bad;
}

void nx_net_order_set(nx_net *n, const uint8_t *order, int count, const uint8_t clash[NX_NET_TAG_LEN])
{
    uint8_t hash[NX_NET_HASH_LEN];
    if (!n || count < 0 || count > NX_NET_MODS_MAX)
        return;
    n->offering = 0;
    n->norder = count;
    memcpy(n->order, order, (size_t)count);
    nx_sha256(n->order, (size_t)count, hash);
    memcpy(n->tags, hash, NX_NET_TAG_LEN);
    memcpy(n->tags + NX_NET_TAG_LEN, clash, NX_NET_TAG_LEN);
}

void nx_net_schema_hash(const nx_net *n, uint8_t out[NX_NET_HASH_LEN])
{
    if (!n || !out)
        return;
    if (n->frozen)
        memcpy(out, n->schema, NX_NET_HASH_LEN);
    else
        schema_hash(n, out);
}
