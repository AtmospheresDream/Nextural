#define NX_LUAU_NET_NAMESPACED
#include "nx_state.h"
#include "../common/nx_sha256.h"
#include "../online/nx_online.h"
#include "mod_visit.h"
#include "../get/nx_update.h"

#include <stdlib.h>
#include <string.h>
#include <time.h>

static const char note[] = "mods/visit.txt";
static const char receipt[] = "online/visit";
static uint8_t room[32];
static struct {
    int64_t since;
    uint64_t place;
    uint8_t room[32];
} held;

static int current(int64_t since)
{
    int64_t now = (int64_t)time(NULL);
    return since <= now && since > now - 600;
}

uint64_t nx_visit_place(const char *code)
{
    char short_code[NX_CODE_LEN + 1];
    if (nx_code_read(code, short_code))
        code = short_code;
    nx_sha256(code, strlen(code), room);
    return current(held.since) && !memcmp(room, held.room, sizeof room) ? held.place : 0;
}

void nx_visit_hold(uint64_t place)
{
    if (!place) {
        if (held.place)
            nx_file_io.remove_file(NULL, receipt);
        held.place = 0;
        return;
    }
    held.since = (int64_t)time(NULL);
    held.place = place;
    memcpy(held.room, room, sizeof room);
    nx_file_private(receipt, &held, sizeof held);
}

static void read_place(void)
{
    unsigned char *data = NULL;
    size_t len = 0;
    held.place = 0;
    if (!nx_file_read(receipt, sizeof held, &data, &len))
        return;
    if (len == sizeof held)
        memcpy(&held, data, sizeof held);
    free(data);
    if (!held.place || held.place >= (1ULL << 46) || !current(held.since)) {
        held.place = 0;
        nx_file_io.remove_file(NULL, receipt);
    }
}

static struct {
    int64_t created;
    char code[65];
    uint8_t direct, manual;
    uint32_t number;
    nx_visit offer;
    uint8_t digest[32];
} pass;

nx_visit_plan nx_trip;

static nx_get_version version(const nx_visit_mod *m)
{
    return (nx_get_version){m->version[0], m->version[1], m->version[2]};
}

static int matches(const nx_get_mod *m, const nx_visit_mod *wanted)
{
    return !nx_job_compare(m->version, version(wanted)) && !memcmp(m->tree, wanted->tree, 32);
}

void nx_visit_host(nx_net *net)
{
    nx_visit_mod mods[NX_VISIT_MAX] = {0};
    nx_net_offer(net, NULL, 0);
    if (nx.set.enabled_count > NX_VISIT_MAX || !nx_job_ready() || nx.ctx->visiting)
        return;
    for (size_t i = 0; i < nx.set.enabled_count; i++) {
        const nx_mod_record *record = nx_slot((int)i);
        nx_get_mod local = {0};
        strcpy(local.id, record->folder);
        if (nx_visit_local(nx_game_folder(), &local, 0) || nx_job_compare(local.version, record->manifest.version))
            return;
        strcpy(mods[i].id, local.id);
        mods[i].version[0] = local.version.major;
        mods[i].version[1] = local.version.minor;
        mods[i].version[2] = local.version.patch;
        memcpy(mods[i].tree, local.tree, 32);
    }
    nx_net_offer(net, mods, (int)nx.set.enabled_count);
}

static nx_get_error check(const char *game, const nx_get_source *source)
{
    nx_visit_plan *p = &nx_trip;
    uint64_t size = 0, unpacked = 0;
    size_t len = 0;
    uint8_t *owner = NULL;
    for (int i = 0; i < p->offer.count; i++) {
        const nx_visit_mod *wanted = &p->offer.mods[i];
        nx_get_mod *m = &p->mods[i];
        strcpy(m->id, wanted->id);
        nx_get_error found = nx_visit_local(game, m, 0);
        if (nx_job_cancelled())
            return NX_GET_STOPPED;
        p->local[i] = !found && matches(m, wanted);
        p->other[i] = !found && !p->local[i];
        if (!p->local[i])
            ++p->missing;
    }
    if (p->missing) {
        owner = nx_job_catalogue(&len);
        if (!owner)
            return NX_GET_DAMAGED;
        p->until = nx_job_list()->until;
    }
    for (int i = 0; i < p->offer.count; i++) {
        const nx_visit_mod *wanted = &p->offer.mods[i];
        nx_get_mod *m = &p->mods[i];
        if (!p->local[i]) {
            const nx_get_list *list = nx_job_list();
            size_t j = 0;
            while (j < list->count && strcmp(list->mods[j].id, wanted->id))
                ++j;
            *m = (nx_get_mod){.version = version(wanted)};
            strcpy(m->id, wanted->id);
            memcpy(m->tree, wanted->tree, 32);
            if (j == list->count) {
                p->unknown = i + 1;
                break;
            }
            if (matches(&list->mods[j], wanted))
                *m = list->mods[j];
            else if (list->mods[j].open || nx_visit_exact(m, owner, len, source)) {
                p->newer = i + 1;
                break;
            }
            if (!m->fits || m->stale || !m->releases) {
                p->newer = i + 1;
                break;
            }
            if (m->open) {
                nx_get_local local = {0};
                p->first[i] = nx_get_look(&local, game, m) || local.new_maker || local.state == NX_GET_OTHER_MAKER;
            }
            size += m->size;
        }
        unpacked += m->unpacked;
    }
    free(owner);
    if (p->missing && (int64_t)time(NULL) >= p->until)
        return NX_GET_STALE;
    if (unpacked > (512u << 20) || size > (256u << 20))
        return NX_GET_SIZE;
    p->total = (uint32_t)size;
    return nx_job_cancelled() ? NX_GET_STOPPED : NX_GET_OK;
}

static int stopped(void *ctx, uint32_t done, uint32_t total)
{
    (void)ctx;
    (void)done;
    (void)total;
    return nx_job_cancelled() || (nx_trip.missing && (int64_t)time(NULL) >= nx_trip.until);
}

static nx_get_error get(const char *game, const nx_get_source *source)
{
    nx_visit_plan *p = &nx_trip;
    uint32_t before = 0;
    (void)source;
    if (p->unknown || p->newer || !p->number)
        return NX_GET_MISSING;
    nx_get_error err = nx_visit_folder(game, p->number, p->mods, (size_t)p->offer.count, 1);
    for (int i = 0; !err && i < p->offer.count; i++) {
        nx_get_mod *m = &p->mods[i];
        if (stopped(NULL, 0, 0))
            return nx_job_cancelled() ? NX_GET_STOPPED : NX_GET_STALE;
        uint8_t *data = NULL;
        if (!p->local[i]) {
            data = nx_job_archive(m, before, p->total);
            if (!data)
                return NX_GET_DAMAGED;
            before += m->size;
        }
        err = nx_visit_put(game, p->number, m, data, data ? m->size : 0, stopped);
        free(data);
    }
    return nx_job_cancelled() ? NX_GET_STOPPED : err;
}

int nx_visit_check(void)
{
    if (nx_job_look().busy)
        return 0;
    memset(&nx_trip, 0, sizeof nx_trip);
    return nx_net_visit(nx_session_net(), &nx_trip.offer) && nx_job_visit(check);
}

int nx_visit_get(void)
{
    if (nx_job_look().busy)
        return 0;
    if (nx_net_random(&nx_trip.number, sizeof nx_trip.number))
        nx_trip.number = 0;
    return nx_job_visit(get);
}

void nx_visit_cancel(void)
{
    nx_file_io.remove_file(NULL, note);
}

static int save_pass(int manual)
{
    pass.manual = (uint8_t)manual;
    nx_sha256(&pass, offsetof(__typeof__(pass), digest), pass.digest);
    return nx_file_private(note, &pass, sizeof pass);
}

int nx_visit_restart(const char *code, int direct)
{
    memset(&pass, 0, sizeof pass);
    pass.created = (int64_t)time(NULL);
    snprintf(pass.code, sizeof pass.code, "%s", code);
    pass.direct = (uint8_t)direct;
    pass.number = nx_trip.number;
    pass.offer = nx_trip.offer;
    if (nx_again_can()) {
        if (!save_pass(0))
            return -1;
        if (nx_again())
            return 1;
    }
    return save_pass(1) ? 0 : -1;
}

int nx_visit_begin(const char *game, char *directory, size_t cap, int allowed)
{
    unsigned char *data = NULL;
    size_t len = 0;
    uint8_t digest[32];
    if (allowed)
        read_place();
    if (!nx_file_read(note, sizeof pass, &data, &len))
        return 0;
    int taken = nx_file_io.remove_file(NULL, note);
    if (len == sizeof pass)
        memcpy(&pass, data, sizeof pass);
    free(data);
    if (!allowed || !taken || len != sizeof pass)
        return 0;
    nx_sha256(&pass, offsetof(__typeof__(pass), digest), digest);
    if (memcmp(pass.digest, digest, sizeof digest) || !pass.number || !current(pass.created) ||
        pass.offer.count < 1 || pass.offer.count > NX_VISIT_MAX ||
        !pass.code[0] || !memchr(pass.code, 0, sizeof pass.code) || (!pass.manual && !nx_again_returning()))
        return 0;
    memset(&nx_trip, 0, sizeof nx_trip);
    nx_trip.offer = pass.offer;
    nx_trip.number = pass.number;
    for (int i = 0; i < pass.offer.count; i++) {
        memcpy(nx_trip.mods[i].id, pass.offer.mods[i].id, sizeof nx_trip.mods[i].id);
        memcpy(nx_trip.mods[i].tree, pass.offer.mods[i].tree, 32);
    }
    if (nx_visit_folder(game, pass.number, nx_trip.mods, (size_t)pass.offer.count, 0))
        return 0;
    int n = snprintf(directory, cap, "%smodsget/visit-%08x", game, (unsigned)pass.number);
    return n > 0 && (size_t)n < cap;
}

const char *nx_visit_code(int *direct)
{
    *direct = pass.direct;
    return pass.code;
}
