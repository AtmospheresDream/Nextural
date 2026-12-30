#include "../../src/loader/mod_online.c"

#include <assert.h>
#include <stdio.h>

nx_runtime nx;
static nx_ctx run;
static nx_net_peer here[NX_NET_PEERS_MAX];
static size_t people;
static uint64_t now = 1000;
static char file[4096], said[100];
static size_t file_len;

void nx_log(const char *fmt, ...) { (void)fmt; }
void nx_session_say(const char *text) { snprintf(said, sizeof said, "%s", text); }
size_t nx_session_people(nx_net_peer *out, size_t cap)
{
    assert(people <= cap);
    memcpy(out, here, people * sizeof *here);
    return people;
}
int nx_session_state(void) { return 1; }
uint64_t nx_net_now_ms(void) { return now; }
uint32_t nx_addr_of(const char *id) { return id == NULL; }
void nx_link_poll(void) {}
void nx_record_floor(uint32_t floor) { (void)floor; }
void nx_record_campaign(const char *id) { (void)id; }
void nx_record_together(void) {}
const char *nx_registry_active_mod(const nx_registry *r) { return r ? "" : NULL; }
const char *nx_registry_floor(const nx_registry *r, const char *map, uint32_t *seed, uint32_t *floor)
{
    return r && map && seed && floor ? "" : NULL;
}
static int gone(void *ctx, const char *path)
{
    (void)ctx, (void)path;
    file_len = 0;
    return 1;
}
const nx_save_io nx_file_io = {.remove_file = gone};
int nx_file_missing(const char *path) { return !path; }
int nx_file_read(const char *path, size_t cap, unsigned char **data, size_t *len)
{
    assert(!strcmp(path, PLAYERS) && file_len <= cap);
    *data = malloc(sizeof file);
    memcpy(*data, file, *len = file_len);
    return 1;
}
int nx_file_private(const char *path, const void *data, size_t len)
{
    assert(!strcmp(path, PLAYERS) && len <= sizeof file);
    memcpy(file, data, file_len = len);
    return 1;
}

static void visit(int id, const char *name, int account, int numbered)
{
    nx_net_peer *p = &here[people++];
    *p = (nx_net_peer){.id = id, .known = account != 0, .numbered = numbered};
    snprintf(p->name, sizeof p->name, "%s", name);
    snprintf(p->original, sizeof p->original, "%s", name + (numbered ? NX_NET_NUMBER_LEN : 0));
    memset(p->account, account, sizeof p->account);
}

static const char *after(int looks)
{
    said[0] = 0;
    for (; looks; --looks, now += EVERY)
        nx_mod_online.frame(&run, 0);
    return said;
}

static void leave(void)
{
    people = 0;
    after(1);
}

int main(void)
{
    static const char warned[] = "This is not the Olive The Dog you met before.";
    size_t n;
    nx.ctx = &run;
    visit(2, "Olive The Dog", 5, 0);
    assert(!*after(9));
    leave();
    visit(2, "Olive The Dog", 0, 0);
    visit(3, "Kim", 6, 0);
    assert(!*after(9));
    leave();
    visit(4, "Olive The Dog", 5, 0);
    assert(!*after(9));
    leave();
    visit(2, "Olive The Dog", 7, 0);
    assert(!*after(2));
    assert(!strcmp(after(1), warned));
    assert(!*after(9));
    leave();
    visit(2, "0505 Olive The Dog", 5, 1);
    visit(3, "0707 Olive The Dog", 7, 1);
    assert(!*after(9));
    leave();
    met_read = 0;
    met_count = 0;
    visit(2, "Kim", 7, 0);
    assert(!strcmp(after(3), "This is not the Kim you met before."));
    const nx_met *list = nx_players_met(&n);
    assert(n == 4 && !strcmp(list[2].who.name, "Olive The Dog") && list[2].who.id[0] == 5 && !strcmp(list[3].who.name, "Kim"));
    leave();
    visit(2, "0505 Olive The Dog", 5, 1);
    visit(3, "0808 Olive The Dog", 8, 1);
    assert(!strcmp(after(3), "0808 Olive The Dog is not the Olive The Dog you met before."));
    leave();
    visit(2, "OIive The Dog", 9, 0);
    assert(!strcmp(after(3), "This is not the OIive The Dog you met before."));
    leave();
    visit(2, "0live The Dog", 10, 0);
    assert(!strcmp(after(3), "This is not the 0live The Dog you met before."));
    leave();
    visit(2, "0live The Dog", 9, 0);
    visit(3, "Olive The Dot", 11, 0);
    visit(4, "OIive The Dog", 0, 0);
    assert(!*after(9));
    leave();
    for (int i = 0; i < 40; ++i) {
        char made_up[20];
        snprintf(made_up, sizeof made_up, "Nobody %d", i);
        visit(2, made_up, 0, 0);
        assert(!*after(3));
        leave();
    }
    nx_players_met(&n);
    assert(n == NX_MET_MAX && !strcmp(list[n - 1].who.name, "Nobody 39"));
    visit(2, "Kim", 9, 0);
    assert(!strcmp(after(3), "This is not the Kim you met before."));
    leave();
    for (int i = 0; i < 40; ++i) {
        visit(2, "Tom", 100 + i, 0);
        after(3);
        leave();
    }
    visit(2, "Sis", 0, 0);
    after(3);
    nx_players_met(&n);
    assert(n == NX_MET_MAX && list[0].who.id[0] == 111 && list[n - 2].who.id[0] == 139 && !strcmp(list[n - 1].who.name, "Sis"));
    leave();
    for (int i = 0; i < 3; ++i) {
        visit(2, i < 2 ? "Player" : "Renamed", 0, 0);
        here[0].person = 76561198000000001u + (uint64_t)(i == 1);
        assert(!*after(3));
        here[0].person = 0;
        leave();
        met_read = 0;
        met_count = 0;
    }
    list = nx_players_met(&n);
    assert(!strcmp(list[n - 1].who.name, "Renamed") && !strcmp(list[n - 2].who.name, "Player"));
    assert(list[n - 1].person + 1 == list[n - 2].person && !list[n - 1].known && !strcmp(list[n - 3].who.name, "Tom"));
    visit(2, "Rae", 201, 0);
    assert(!*after(5));
    people = 0;
    visit(2, "Rae", 202, 0);
    assert(!*after(2));
    assert(!strcmp(after(1), "This is not the Rae you met before."));
    assert(!*after(4));
    list = nx_players_met(&n);
    assert(list[n - 1].who.id[0] == 202 && list[n - 2].who.id[0] == 201);
    leave();
    visit(2, "ABCDEFGHIJKLMNOPQRSTUVWX", 203, 0);
    assert(!*after(3));
    visit(3, "CCCC ABCDEFGHIJKLMNOPQRS", 204, 1);
    strcpy(here[1].original, "ABCDEFGHIJKLMNOPQRSTUVWX");
    assert(!strcmp(after(3), "CCCC ABCDEFGHIJKLMNOPQRS is not the ABCDEFGHIJKLMNOPQRSTUVWX you met before."));
    puts("a Steam player without an account stays one line under a new name");
    puts("whoever has the name of somebody else from the list is told apart");
    return 0;
}
