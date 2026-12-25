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
    if (md->nmsgs >= NX_NET_NAMES_PER_MOD)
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
    hash_line(&c, "nextural-net-schema 1\n");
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

void nx_net_schema_hash(const nx_net *n, uint8_t out[NX_NET_HASH_LEN])
{
    if (!n || !out)
        return;
    if (n->frozen)
        memcpy(out, n->schema, NX_NET_HASH_LEN);
    else
        schema_hash(n, out);
}
