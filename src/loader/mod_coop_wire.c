#include "mod_coop_wire.h"
#include "mod_coop.h"
#include <math.h>
#include <string.h>

#define WORLD_END 1e6f
static const float TURN_STEP = 6.2831853f / 65536, TILT_STEP = 0.0125f, ON_STEP = 0.125f;

size_t coop_tell_person(uint8_t *out, const coop_told *t)
{
    uint16_t turn = (uint16_t)lroundf(remainderf(t->yaw, 6.2831853f) / TURN_STEP);
    int8_t tilt = (int8_t)lroundf(fmaxf(-127, fminf(127, t->pitch / TILT_STEP)));
    uint16_t hp = (uint16_t)(t->hp > 9999 ? 9999 : t->hp), flags = (uint16_t)t->flags;
    out[0] = (uint8_t)t->id;
    out[1] = (uint8_t)(t->age / COOP_AGE_MS > 255 ? 255 : t->age / COOP_AGE_MS);
    memcpy(out + 2, &flags, 2);
    memcpy(out + 4, &t->load, 4);
    if (!(t->flags & PRESENT))
        return COOP_AWAY_BYTES;
    memcpy(out + 8, t->pos, 12);
    memcpy(out + 20, &turn, 2);
    memcpy(out + 22, &tilt, 1);
    out[23] = (uint8_t)((t->gun & 15) | (t->hits & 15) << 4);
    memcpy(out + 24, &hp, 2);
    if (!(t->flags & RIDING))
        return COOP_PERSON_BYTES;
    uint16_t lift = (uint16_t)t->lift;
    memcpy(out + COOP_PERSON_BYTES, &lift, 2);
    for (int i = 0; i < 3; ++i) {
        int16_t on = (int16_t)lroundf(fmaxf(INT16_MIN, fminf(INT16_MAX, t->on[i] / ON_STEP)));
        memcpy(out + COOP_PERSON_BYTES + 2 + 2 * i, &on, 2);
    }
    return COOP_PERSON_BYTES + COOP_RIDING_BYTES;
}

size_t coop_told_person(const uint8_t *in, size_t len, coop_told *t)
{
    uint16_t flags, turn, hp;
    int8_t tilt;
    if (len < COOP_AWAY_BYTES)
        return 0;
    memcpy(&flags, in + 2, 2);
    *t = (coop_told){.id = in[0], .age = in[1] * COOP_AGE_MS, .flags = flags};
    memcpy(&t->load, in + 4, 4);
    if (t->id < 1 || t->id > NX_NET_PEERS_MAX || flags & ~8191u ||
        ((flags & QUEUED) && (flags != (PRESENT | QUEUED) || t->id == NX_NET_HOST_ID)))
        return 0;
    if (!(t->flags & PRESENT))
        return COOP_AWAY_BYTES;
    if (len < COOP_PERSON_BYTES)
        return 0;
    memcpy(t->pos, in + 8, 12);
    memcpy(&turn, in + 20, 2);
    memcpy(&tilt, in + 22, 1);
    memcpy(&hp, in + 24, 2);
    t->yaw = remainderf((float)turn * TURN_STEP, 6.2831853f);
    t->pitch = (float)tilt * TILT_STEP;
    t->gun = in[23] & 15;
    t->hits = in[23] >> 4;
    t->hp = hp;
    for (int i = 0; i < 3; ++i)
        if (!(fabsf(t->pos[i]) < WORLD_END))
            return 0;
    if (hp > 9999 || !(t->flags & RIDING))
        return hp <= 9999 ? COOP_PERSON_BYTES : 0;
    if (len < COOP_PERSON_BYTES + COOP_RIDING_BYTES)
        return 0;
    uint16_t lift;
    memcpy(&lift, in + COOP_PERSON_BYTES, 2);
    t->lift = lift;
    for (int i = 0; i < 3; ++i) {
        int16_t on;
        memcpy(&on, in + COOP_PERSON_BYTES + 2 + 2 * i, 2);
        t->on[i] = (float)on * ON_STEP;
    }
    return COOP_PERSON_BYTES + COOP_RIDING_BYTES;
}

size_t coop_tell_fired(uint8_t *out, const coop_fired *f)
{
    unsigned age = f->age / COOP_AGE_MS;
    out[0] = (uint8_t)f->id;
    out[1] = (uint8_t)f->kind;
    out[2] = (uint8_t)f->seq;
    out[3] = (uint8_t)(age > 255 ? 255 : age);
    memcpy(out + 4, f->pos, 12);
    memcpy(out + 16, &f->speed, 4);
    out[20] = (uint8_t)f->n;
    for (int i = 0; i < f->n; ++i) {
        uint16_t turn = (uint16_t)lroundf(remainderf(f->way[i][0], 6.2831853f) / TURN_STEP);
        int16_t tilt = (int16_t)lroundf(f->way[i][1] / TURN_STEP);
        memcpy(out + COOP_FIRED_BYTES + 4 * i, &turn, 2);
        memcpy(out + COOP_FIRED_BYTES + 4 * i + 2, &tilt, 2);
    }
    return COOP_FIRED_BYTES + 4 * (size_t)f->n;
}

size_t coop_told_fired(const uint8_t *in, size_t len, coop_fired *f)
{
    if (len < COOP_FIRED_BYTES)
        return 0;
    *f = (coop_fired){.id = in[0], .kind = in[1], .seq = in[2], .age = in[3] * COOP_AGE_MS, .n = in[20]};
    memcpy(f->pos, in + 4, 12);
    memcpy(&f->speed, in + 16, 4);
    if (f->kind >= NX_SHOTS || f->kind == NX_SHOT_CHARGE || f->id < 1 || f->id > NX_NET_PEERS_MAX || f->n < 1 || f->n > COOP_PELLETS ||
        len < COOP_FIRED_BYTES + 4 * (size_t)f->n || !(f->speed > 0 && f->speed <= 1000))
        return 0;
    for (int i = 0; i < 3; ++i)
        if (!(fabsf(f->pos[i]) < WORLD_END))
            return 0;
    for (int i = 0; i < f->n; ++i) {
        uint16_t turn;
        int16_t tilt;
        memcpy(&turn, in + COOP_FIRED_BYTES + 4 * i, 2);
        memcpy(&tilt, in + COOP_FIRED_BYTES + 4 * i + 2, 2);
        f->way[i][0] = (float)turn * TURN_STEP;
        f->way[i][1] = (float)tilt * TURN_STEP;
    }
    return COOP_FIRED_BYTES + 4 * (size_t)f->n;
}

static int chat_text(const char *text, size_t len)
{
    int visible = 0;
    if (!text || !len || len > COOP_CHAT_MAX)
        return 0;
    for (size_t i = 0; i < len; ++i) {
        if (text[i] < ' ' || text[i] > '~')
            return 0;
        visible |= text[i] != ' ';
    }
    return visible;
}

size_t coop_tell_chat(uint8_t *out, int id, const char *text, size_t len)
{
    if (!out || id < 0 || id > NX_NET_PEERS_MAX || !chat_text(text, len))
        return 0;
    out[0] = (uint8_t)id;
    out[1] = (uint8_t)len;
    memcpy(out + 2, text, len);
    return len + 2;
}

int coop_told_chat(const uint8_t *in, size_t len, int host, int from, unsigned ready)
{
    if (!in || len < 3 || len > COOP_CHAT_BYTES || in[1] != len - 2)
        return 0;
    if (host ? (from <= NX_NET_HOST_ID || in[0]) : from != NX_NET_HOST_ID)
        return 0;
    int id = host ? from : in[0];
    if (id < 1 || id > NX_NET_PEERS_MAX || !(ready & (1u << id)) || !(ready & (1u << NX_NET_HOST_ID)))
        return 0;
    return chat_text((const char *)in + 2, len - 2) ? id : 0;
}

int coop_chat_allow(coop_chat_rate *rate, uint64_t now)
{
    if (rate->count == COOP_CHAT_BURST && now - rate->sent[rate->next] < COOP_CHAT_MS)
        return 0;
    rate->sent[rate->next] = now;
    rate->next = (rate->next + 1) % COOP_CHAT_BURST;
    if (rate->count < COOP_CHAT_BURST)
        ++rate->count;
    return 1;
}

int nx_coop_messages(nx_net *session, int slot)
{
    static const nx_net_field all[] = {{"all", NX_NET_BLOB}};
    static const nx_net_field ready[] = {{"load", NX_NET_U32}, {"round", NX_NET_U32}, {"sequence", NX_NET_U32}};
    static const nx_net_field ended[] = {{"how", NX_NET_U8}, {"round", NX_NET_U32}, {"seconds", NX_NET_U8}, {"who", NX_NET_U8}};
    static const nx_net_field ride[] = {{"at", NX_NET_VEC3}, {"frame", NX_NET_F32}, {"round", NX_NET_U32}, {"state", NX_NET_U8}};
    static const nx_net_field heard[] = {{"bits", NX_NET_U32}, {"load", NX_NET_U32}, {"number", NX_NET_U16}, {"round", NX_NET_U32}};
    return nx_net_define(session, slot, "people", all, 1, 0, 0) == PEOPLE &&
           nx_net_define(session, slot, "beasts", all, 1, 0, 0) == BEASTS &&
           nx_net_define(session, slot, "meet", all, 1, 1, 0) == MEET &&
           nx_net_define(session, slot, "ready", ready, 3, 1, 0) == READY &&
           nx_net_define(session, slot, "gone", all, 1, 1, 0) == GONE &&
           nx_net_define(session, slot, "hit", all, 1, 1, 0) == HIT &&
           nx_net_define(session, slot, "ended", ended, 4, 1, 0) == ENDED &&
           nx_net_define(session, slot, "use", all, 1, 1, 0) == USE &&
           nx_net_define(session, slot, "ride", ride, 4, 0, 0) == RIDE &&
           nx_net_define(session, slot, "acts", all, 1, 0, 0) == ACTS_NOW &&
           nx_net_define(session, slot, "touch", all, 1, 1, 0) == TOUCH &&
           nx_net_define(session, slot, "heard", heard, 4, 0, 0) == HEARD &&
           nx_net_define(session, slot, "impact", all, 1, 1, 0) == IMPACT &&
           nx_net_define(session, slot, "world", all, 1, 1, 0) == WORLD_PAGE &&
           nx_net_define(session, slot, "phase", all, 1, 0, 0) == PHASE &&
           nx_net_define(session, slot, "gear", all, 1, 1, 0) == GEAR &&
           nx_net_define(session, slot, "chat", all, 1, 1, 0) == CHAT;
}
