#include "../../src/get/nx_update.h"
static nx_job_view job_view;
static nx_get_list job_list;
static nx_get_local job_local[NX_GET_MODS_MAX];
static const char *pretended_note;
static int pretended, pretended_behind;
static uint64_t skipped_ms;
static int job_ready, job_opened, job_stopped, job_added, job_installed = -1;
static unsigned job_flags;

int nx_job_ready(void) { return job_ready; }
const char *nx_job_test(void) { return NULL; }
static int job_begun;
void nx_job_begin(const char *game, int modded) { job_begun += game && modded == 1; }
void nx_job_end(void) { --job_begun; }
nx_job_view nx_job_look(void) { return job_view; }
const nx_get_list *nx_job_list(void) { return &job_list; }
const nx_get_local *nx_job_local(size_t i) { return i < job_view.looked ? &job_local[i] : NULL; }
void nx_job_open(void) { ++job_opened; }
void nx_job_stop(void) { ++job_stopped; }
int nx_job_added(void) { return job_added; }
void nx_job_seen(void)
{
    if (job_view.state == NX_JOB_DONE || job_view.state == NX_JOB_FAILED)
        job_view.state = job_view.listed ? NX_JOB_LIST : NX_JOB_IDLE;
}
void nx_job_install(size_t mod, unsigned flags)
{
    job_installed = (int)mod;
    job_flags = flags;
}

static nx_update_view update_view, asked_view, beta_view;
static nx_get_build said_yes, said_no;
static int yes_loads;
static int update_there, update_nows, update_refused, update_asks, update_backs, again_can, agains;
int nx_update_there(void) { return update_there; }
nx_update_view nx_update_look(void) { return update_view; }
int nx_update_asks(nx_update_view *offered)
{
    *offered = asked_view;
    return update_asks;
}
int nx_update_choose(nx_update_choice choice, int betas)
{
    update_view.choice = update_refused ? NX_UPDATE_NO : choice;
    update_view.betas = betas;
    return !update_refused;
}
int nx_update_beta(nx_update_view *v)
{
    if (!nx_job_any(beta_view.version))
        return 0;
    *v = beta_view;
    return 1;
}
void nx_update_now(void) { ++update_nows; }
void nx_update_yes(nx_get_build version)
{
    said_yes = version;
    if (yes_loads)
        update_view.state = NX_UPDATE_LOADING;
}
void nx_update_pass(nx_get_build version) { said_no = version; }
void nx_update_later(void) { update_asks = 0; }
void nx_update_back(void)
{
    ++update_backs;
    update_view.state = NX_UPDATE_LOADING;
}
int nx_again_can(void) { return again_can; }
int nx_again(void) { return ++agains > 1; }
nx_get_build nx_job_base(const char *text)
{
    unsigned v[4] = {0};
    int n = sscanf(text, "%u.%u.%u-beta.%u", v, v + 1, v + 2, v + 3);
    assert(n == 3 || n == 4);
    return (nx_get_build){{(uint16_t)v[0], (uint16_t)v[1], (uint16_t)v[2]}, (uint16_t)v[3]};
}
int nx_job_rank(nx_get_build a, nx_get_build b) { return memcmp(&a, &b, sizeof a); }

enum { TRY_AGAIN = 62, STOP = 63, ACT = 64, TURN_ON = 65, GET_MODS = 55, FIRST_GET = 900 };

static void shows(const char *text)
{
    press(-1);
    for (unsigned i = 0; i < box_count; ++i)
        if (boxes[i].x + boxes[i].w > 640 || boxes[i].y + boxes[i].h > 480) {
            fprintf(stderr, "\"%s\" leaves the picture\n", boxes[i].text);
            abort();
        }
    assert(drew(text));
}

static void offers(int id, const char *text, int flags)
{
    shows(text);
    job_installed = -1;
    press(id);
    assert(job_installed == (flags < 0 ? -1 : 0) && (flags < 0 || job_flags == (unsigned)flags));
}

static void needs_test(nx_get_mod *m, nx_get_local *l)
{
    static const struct {
        nx_mod_compare compare;
        nx_get_state state;
        nx_get_version has;
        const char *text;
    } needs[] = {{NX_MOD_ANY, NX_GET_ABSENT, {0, 0, 0}, "Needs Three."},
                 {NX_MOD_ANY, NX_GET_MINE, {0, 0, 0}, "Needs Three, which is not enabled yet."},
                 {NX_MOD_EQUAL, NX_GET_ABSENT, {0, 0, 0}, "Needs Three 1.2.3."},
                 {NX_MOD_EQUAL, NX_GET_SAME, {1, 2, 4}, "Needs Three 1.2.3."},
                 {NX_MOD_EQUAL, NX_GET_SAME, {1, 2, 3}, "Needs Three, which is not enabled yet."},
                 {NX_MOD_AT_LEAST, NX_GET_ABSENT, {0, 0, 0}, "Needs Three 1.2.3 or newer."},
                 {NX_MOD_AT_LEAST, NX_GET_UPDATE, {1, 2, 2}, "Needs Three 1.2.3 or newer."},
                 {NX_MOD_AT_LEAST, NX_GET_UPDATE, {1, 1, 9}, "Needs Three 1.2.3 or newer."},
                 {NX_MOD_AT_LEAST, NX_GET_NEWER, {2, 0, 0}, "Needs Three, which is not enabled yet."},
                 {NX_MOD_AT_LEAST, NX_GET_WAITING, {1, 2, 3}, "Needs Three, which is not enabled yet."},
                 {NX_MOD_ANY, NX_GET_IS_LINK, {0, 0, 0}, "Needs Three."}};
    nx_mod_record *own = nx.set.mods;
    strcpy(m[3].title, "Three");
    strcpy(m->needs[0].id, "fetched_3");
    m->needs[0].version = (nx_mod_version){1, 2, 3};
    m->needs_count = 1;
    l->state = NX_GET_ABSENT;
    for (size_t i = 0; i < NX_COUNT(needs); ++i) {
        m->needs[0].compare = needs[i].compare;
        l[3].state = needs[i].state;
        l[3].version = needs[i].has;
        shows(needs[i].text);
        assert(drew("Install"));
    }
    m->needs[0] = (nx_mod_dependency){"fetched_4", NX_MOD_AT_LEAST, {65535, 65535, 65535}};
    l[4].state = NX_GET_ABSENT;
    shows("Needs WW");
    m->needs[0] = (nx_mod_dependency){.id = "fetched_3"};
    job_view.looked = 3;
    shows("Install");
    assert(!drew("Needs"));
    job_view.looked = job_list.count;
    l[3].state = NX_GET_SAME;
    assert(nx_menu_switch("fetched_3", 1));
    shows("Install");
    assert(!drew("Needs"));
    m->needs_count = 2;
    strcpy(m->needs[1].id, "not_in_the_list");
    m->needs[1].compare = NX_MOD_AT_LEAST;
    m->needs[1].version = (nx_mod_version){4, 0, 0};
    shows("Needs not_in_the_list 4.0.0 or newer.");
    while (!own->manifest.title[0])
        ++own;
    strcpy(m->needs[1].id, own->folder);
    m->needs[1].version = own->manifest.version;
    press(-1);
    assert(!drew("or newer"));
    ++m->needs[1].version.patch;
    shows("or newer.");
    assert(drew(own->manifest.title));
    assert(nx_menu_switch("fetched_3", 0));
    m->needs_count = 0;
    shows("Install");
    assert(!drew("Needs"));
}

static void makers_test(nx_get_mod *m, nx_get_local *l)
{
    static const char other[] = "The maker of this mod is not the one you", first[] = "Your first mod by WWW";
    m->open = l->new_maker = 1;
    memset(m->author, 'W', 24);
    m->author[24] = 0;
    l->saves_lost = 0;
    l->state = NX_GET_ABSENT;
    offers(ACT, "Install", -1);
    shows(first);
    assert(drew("sounds, never programs.") && drew("Install"));
    press(BACK);
    shows("by WWW");
    press(FIRST_GET);
    assert(!drew(first));
    press(ACT);
    offers(YES, first, NX_GET_TAKE_MAKER);
    l->state = NX_GET_MINE;
    press(ACT);
    offers(YES, first, -1);
    offers(YES, "Yours is different. Replace it?", NX_GET_REPLACE | NX_GET_TAKE_MAKER);
    l->state = NX_GET_OTHER_MAKER;
    l->version = (nx_get_version){1, 0, 0};
    for (l->new_maker = 0; l->new_maker < 2; ++l->new_maker) {
        offers(ACT, other, NX_GET_TAKE_MAKER);
        assert(drew("You have 1.0.0") && drew("Take it from WWWWWWWWWWWWWWWWWWWWWWWW"));
    }
    l->saves_lost = 1;
    offers(ACT, other, -1);
    offers(YES, "Saves made with 1.0.0 may not load.", NX_GET_TAKE_MAKER);
    m->fits = 0;
    shows("Needs Nextural");
    assert(!drew(other) && !drew("Take it from"));
    m->fits = 1;
    m->author[0] = 0;
    shows("Take it from nextural.dev");
    job_view.state = NX_JOB_DONE;
    job_view.before = NX_GET_OTHER_MAKER;
    shows("Your old copy is in modsget/kept.");
    job_view.state = NX_JOB_LIST;
    job_view.others = NX_JOB_OTHERS_FAILED;
    press(BACK);
    shows("Mods by other makers cannot be loaded now.");
    job_view.others = NX_JOB_OTHERS;
    shows("Outposts");
    assert(!drew("Mods by other makers"));
    press(FIRST_GET);
    m->open = l->new_maker = l->saves_lost = 0;
}

static void get_test(void)
{
    static const struct {
        int fetch;
        nx_get_error error;
        const char *text;
    } failures[] = {{NX_FETCH_OFFLINE, 0, "No connection to nextural.dev."},
                    {NX_FETCH_UNSAFE, 0, "not safe"},
                    {NX_FETCH_STATUS, 0, "has a problem"},
                    {NX_FETCH_TOO_BIG, 0, "has a problem"},
                    {NX_FETCH_SLOW, 0, "took too long"},
                    {NX_FETCH_NO_CURL, 0, "needs the program curl"},
                    {NX_FETCH_BROKEN, 0, "download program has stopped"},
                    {NX_FETCH_TOO_OLD, 0, "This Windows is too old"},
                    {0, NX_GET_DAMAGED, "cannot read the list"},
                    {0, NX_GET_NOT_SIGNED, "mod list is not signed by Nextural"},
                    {0, NX_GET_OLD_LIST, "older list than before"},
                    {0, NX_GET_EARLY, "clock of this computer is wrong"},
                    {0, NX_GET_MEMORY, "Not enough memory"}},
      later[] = {{NX_FETCH_OFFLINE, 0, "No connection"},
                 {NX_FETCH_TOO_BIG, 0, "download is damaged or was changed"},
                 {0, NX_GET_STALE, "This list is from 24 December 2026."},
                 {0, NX_GET_SIZE, "download is damaged or was changed"},
                 {0, NX_GET_HASH, "download is damaged or was changed"},
                 {0, NX_GET_ARCHIVE, "archive is damaged"},
                 {0, NX_GET_MANIFEST, "archive is damaged"},
                 {0, NX_GET_CHANGED, "changed in the meantime"},
                 {0, NX_GET_LINKED, "modsget, a folder in it, or mods is a link."},
                 {0, NX_GET_DISK_FULL, "Not enough room. It needs 31.1 MB."},
                 {0, NX_GET_DISK, "Could not write to the game's folder"},
                 {0, NX_GET_STOPPED, "Stopped. Nothing was changed."}};
    nx_get_mod *m = job_list.mods;
    nx_get_local *l = job_local;
    assert(job_begun);
    press(0);
    assert(!drew("Get mods"));
    job_ready = 1;
    nx.skipped_count = 1;
    shows("Get mods");
    nx.skipped_count = 0;
    assert(!job_opened);
    press_and_stay(GET_MODS, "Get mods", "Loading the list");
    assert(job_opened);
    for (size_t i = 0; i < NX_COUNT(failures); ++i) {
        job_view.state = NX_JOB_FAILED;
        job_view.fetch = failures[i].fetch;
        job_view.error = failures[i].error;
        shows(failures[i].text);
        int n = job_opened;
        press(TRY_AGAIN);
        assert(job_opened == n + 1);
    }
    job_view.state = NX_JOB_LISTING;
    shows("Loading the list");
    press(BACK);
    assert(job_stopped == 1 && drew("Mods ("));
    job_view.state = NX_JOB_STOPPING;
    press(GET_MODS);
    shows("Stopping");

    memset(&job_view, 0, sizeof job_view);
    job_view.state = NX_JOB_LIST;
    job_view.listed = 1;
    shows("The list has no mods in it.");
    job_list.made = 1798146894;
    job_list.count = NX_GET_MODS_MAX;
    for (size_t i = 0; i < job_list.count; ++i) {
        snprintf(m[i].id, sizeof m[i].id, "fetched_%u", (unsigned)i);
        memset(m[i].title, 'W', sizeof m[i].title - 1);
        memset(m[i].author, i % 2 ? 'W' : 'a', sizeof m[i].author - 1);
        memset(m[i].about, 'W', sizeof m[i].about - 1);
        m[i].fits = 1;
        m[i].size = 67108864;
        m[i].unpacked = 14272797;
        m[i].version = (nx_get_version){65535, 65535, 65535};
        m[i].nextural = (nx_get_version){10, 10, 10};
    }
    snprintf(m[0].title, sizeof m[0].title, "Outposts");
    m[0].version = (nx_get_version){1, 0, 1};
    shows("Outposts");
    assert(drew("320 mods") && drew("1.0.1   67.1 MB") && drew("...") && drew("Next") && !drew("installed"));
    job_view.looked = job_list.count;
    static const char *const states[] = {"not installed", "installed", "update", "yours is newer", "yours is different",
                                         "has another maker", "ready, restart", "cannot be read", "is a link", "mods is a link"};
    for (int s = NX_GET_ABSENT; s <= NX_GET_MODS_LINK; ++s) {
        for (size_t i = 0; i < job_list.count; ++i)
            l[i].state = (nx_get_state)s;
        shows(states[s]);
    }
    m[1].fits = 0;
    shows("needs Nextural 10.10.10");
    for (int i = 0; i < 53; ++i)
        press(NEXT);
    shows("Previous");
    assert(!drew("Next") && !drew("Outposts"));
    press(FIRST_GET + 1);
    shows("Download 67.1 MB, 14.3 MB on the disk");
    press(BACK);
    assert(drew("Previous") && !drew("Next"));
    press(BACK);
    int before = job_opened;
    press(GET_MODS);
    assert(job_opened == before + 1);
    press(FIRST_GET + 1);
    shows("Needs Nextural 10.10.10");
    assert(!drew("Install") && !drew("Update to"));
    press(BACK);
    assert(drew("Outposts") && job_opened == before + 1);
    press(FIRST_GET);

    job_view.looked = 0;
    shows("Outposts  1.0.1");
    assert(!drew("Install"));
    job_view.looked = job_list.count;
    l->state = NX_GET_ABSENT;
    offers(ACT, "Install", 0);
    l->state = NX_GET_UPDATE;
    l->version = (nx_get_version){1, 0, 0};
    offers(ACT, "Update to 1.0.1", 0);
    assert(drew("You have 1.0.0"));
    l->saves_lost = 1;
    offers(ACT, "Update to 1.0.1", -1);
    assert(drew("Saves made with 1.0.0 may not load.") && drew("Update anyway?"));
    press(NO);
    assert(!drew("Update anyway?") && job_installed == -1);
    press(ACT);
    offers(YES, "Update anyway?", 0);
    l->saves_lost = 0;
    l->state = NX_GET_MINE;
    job_installed = -1;
    press(ACT);
    shows("Yours is different. Replace it?");
    assert(job_installed == -1 && drew("kept in modsget/kept"));
    press(BACK);
    press(FIRST_GET);
    shows("Yours is different");
    assert(!drew("Replace it?"));
    press(ACT);
    offers(YES, "Replace it?", NX_GET_REPLACE);
    shows("You have 1.0.0");
    l->version = (nx_get_version){0, 0, 0};
    shows("Yours is different");
    assert(!drew("You have"));
    job_list.stale = 1;
    shows("too old to install from");
    assert(!drew("Replace mine"));
    job_list.stale = 0;
    l->state = NX_GET_NEWER;
    shows("Yours is newer");
    l->state = NX_GET_UNREADABLE;
    shows("Cannot be read");
    l->state = NX_GET_IS_LINK;
    shows("mods/fetched_0");
    assert(drew("is a link, so it is left alone.") && !drew("Install") && !drew("Replace mine"));
    l->state = NX_GET_MODS_LINK;
    shows("mods is a link.");
    assert(drew("Nothing can be installed into it.") && !drew("mods/fetched_0") && !drew("Install"));
    needs_test(m, l);
    makers_test(m, l);

    job_view.busy = job_view.installing = 1;
    job_view.state = NX_JOB_FETCHING;
    job_view.done = 1234567;
    job_view.total = 9567986;
    shows("1.2 MB of 9.6 MB downloaded");
    press_and_stay(STOP, "Stop", "Back");
    assert(job_stopped == 2);
    job_view.state = NX_JOB_CHECKING;
    shows("Unpacking");
    job_view.total = 0;
    shows("Checking the file");
    job_view.state = NX_JOB_STOPPING;
    shows("Stopping");
    press(BACK);
    shows("Stopping");
    press(FIRST_GET);
    job_view.busy = 0;
    l->state = NX_GET_ABSENT;
    for (size_t i = 0; i < NX_COUNT(later); ++i) {
        job_view.state = NX_JOB_FAILED;
        job_view.fetch = later[i].fetch;
        job_view.error = later[i].error;
        shows(later[i].text);
        assert(drew("Install"));
    }
    job_view.error = NX_GET_LINKED;
    l->state = NX_GET_IS_LINK;
    shows("is a link, so it is left alone.");
    assert(drew("mods/fetched_0"));
    l->state = NX_GET_MODS_LINK;
    shows("mods is a link.");
    l->state = NX_GET_ABSENT;
    nx_get_mod gone = {.title = "Bottomless", .version = {1, 0, 2}};
    job_view.listed = 0;
    job_view.state = NX_JOB_LISTING;
    press(-1);
    shows("Loading the list");
    job_view.listed = 1;
    job_view.state = NX_JOB_FAILED;
    job_view.fetch = NX_FETCH_STATUS;
    job_view.mod = job_list.count;
    job_view.withdrawn = &gone;
    shows("Version 1.0.2 is no longer offered.");
    assert(drew("Bottomless"));
    job_view.withdrawn = NULL;
    job_view.mod = 0;
    press(FIRST_GET);
    job_view.fetch = 0;
    job_view.error = NX_GET_OK;
    job_view.state = NX_JOB_DONE;
    job_view.before = NX_GET_MINE;
    l->state = NX_GET_SAME;
    shows("Your old copy is in modsget/kept.");
    assert(drew("Installed, but not enabled yet."));
    job_view.before = NX_GET_ABSENT;
    shows("Installed, but not enabled yet.");
    strcpy(m->needs[0].id, "fetched_3");
    m->needs_count = 1;
    shows("which is not enabled yet.");
    assert(drew("Installed, but not enabled yet."));
    l[3].state = NX_GET_ABSENT;
    press(BACK);
    job_view.state = NX_JOB_DONE;
    shows("Installed, but not enabled yet.");
    assert(drew("Needs Three."));
    press(FIRST_GET);
    job_view.state = NX_JOB_DONE;
    m->needs_count = 0;
    size_t on = nx.set.active.enabled_count;
    press(TURN_ON);
    assert(nx.set.active.enabled_count == on + 1 && nx_menu_listed("fetched_0") && nx.restart);
    assert(nx_menu_missing(on));
    make_dir("mods/fetched_0");
    put("mods/fetched_0/mod.txt", "x");
    assert(!nx_menu_missing(on));
    shows("Start the game again to play it.");
    assert(!drew("Enable"));
    job_view.state = NX_JOB_DONE;
    job_view.waiting = 1;
    press(BACK);
    shows("Outposts");
    job_view.state = NX_JOB_DONE;
    shows("It is installed at the next start.");
    job_view.waiting = 0;
    job_view.before = NX_GET_UPDATE;
    shows("Updated. Start the game again");
    job_view.before = NX_GET_MINE;
    shows("Your old copy is in modsget/kept.");
    assert(drew("Updated. Start the game again"));
    press(BACK);
    assert(nx_menu_switch("fetched_0", 0) && !remove("mods/fetched_0/mod.txt") && !rmdir("mods/fetched_0"));
    static const char restart[] = "Start the game again to see the new mods.", empty[] = "No mods here yet.";
    size_t count = nx.set.count, enabled = nx.set.enabled_count;
    shows("Mods (");
    assert(!drew(restart) && !drew(empty));
    job_added = 1;
    shows(restart);
    nx.set.count = nx.set.enabled_count = 0;
    shows(restart);
    assert(!drew(empty) && !drew("Or choose Get mods"));
    press(CAMPAIGNS);
    shows(restart);
    job_added = 0;
    shows("No mod with a campaign is installed.");
    press(BACK);
    shows(empty);
    nx.set.count = count;
    nx.set.enabled_count = enabled;
    job_ready = 0;
    press(BACK);
}

enum { UPDATES_BUTTON = 56, BY_ITSELF = 67, NOTHING, LOOK_NOW, FIRST_ANSWER = 970, SECOND_ANSWER, THIRD_ANSWER, BETAS_BUTTON,
       GO_BACK_BUTTON, AGAIN_BUTTON, CLOSE_BUTTON, OTHER_BETA_BUTTON, NOT_THIS_BUTTON };
static const nx_get_build next_one = {{1, 1, 11}, 0}, a_beta = {{1, 2, 0}, 10};

static void pop(nx_update_view v)
{
    asked_view = v;
    update_asks = 1;
    shows(" out");
    skipped_ms += 600;
}

static void playing(const char *map)
{
    nx_gstr_free(map_name);
    assert(!nx_gstr_make(map_name, map, (uint32_t)strlen(map)));
}

static void question_test(void)
{
    nx_update_view v = {.version = next_one, .finished = 1, .state = NX_UPDATE_OUT};
    strcpy(v.news, "Doors and lifts work for both players. The host may");
    asked_view = v;
    update_asks = 1;
    nx.ctx->safe_mode = 1;
    press(-1);
    assert(!drew("Update now?"));
    nx.ctx->safe_mode = 0;
    pretended = 1;
    press(-1);
    assert(!drew("Update now?"));
    pretended = 0;
    nx.ctx->in_level = 1;
    press(-1);
    assert(!drew("Update now?"));
    nx.ctx->in_level = 0;
    playing("e1m1");
    press(-1);
    assert(!drew("Update now?"));
    playing("menu1");
    shows("Nextural 1.1.11 is out. Update now?");
    assert(drew("Doors and lifts") && drew("Later") && !drew("beta") && !drew("Back"));
    press(FIRST_ANSWER);
    assert(!nx_job_any(said_yes) && drew("Update now?"));
    skipped_ms += 600;
    press(SECOND_ANSWER);
    assert(!nx_job_any(said_yes) && !drew("Update now?") && !nx_job_any(said_no));
    v.mods = 2;
    pop(v);
    assert(drew("2 mods are updated with it."));
    update_view.state = NX_UPDATE_ASKING;
    press_and_stay(FIRST_ANSWER, "Update", "Go on");
    assert(!memcmp(&said_yes, &next_one, sizeof next_one) && drew("Looking for new versions"));
    skipped_ms += 600;
    update_view.state = NX_UPDATE_READY;
    again_can = 1;
    press(AGAIN_BUTTON);
    assert(!agains && drew("Start again"));
    update_view.state = NX_UPDATE_ASKING;
    again_can = 0;
    update_asks = 0;
    press(CLOSE_BUTTON);
    shows("The update is loading.");
    update_view = v;
    update_view.state = NX_UPDATE_READY;
    again_can = 1;
    playing("e1m1");
    press(-1);
    assert(!drew("Start again"));
    playing("menu1");
    shows("Nextural 1.1.11 is ready.");
    press(AGAIN_BUTTON);
    assert(!agains);
    skipped_ms += 600;
    press(AGAIN_BUTTON);
    shows("That did not work.");
    assert(agains == 1 && drew("Later"));
    press(CLOSE_BUTTON);
    assert(drew("is ready. Start the game again") && !drew("Later"));
    again_can = 0;

    strcpy(v.names, "Outposts, Outskirts");
    v.version = (nx_get_build){0};
    pop(v);
    assert(drew("New versions of 2 mods are out. Update now?") && drew("Outposts, Outskirts"));
    update_view = v;
    update_view.state = NX_UPDATE_FAILED;
    update_view.fetch = NX_FETCH_OFFLINE;
    update_view.at = NX_JOB_THE_LIST;
    press(FIRST_ANSWER);
    assert(!nx_job_any(said_yes));
    update_asks = 0;
    shows("No connection to nextural.dev.");
    assert(drew("Try again"));
    update_view.state = NX_UPDATE_NEWEST;
    update_view.fetch = 0;
    shows("There is nothing to load for you now.");
    update_view = (nx_update_view){.state = NX_UPDATE_RESTING, .others_fetch = NX_FETCH_UNSAFE};
    shows("Could not check mods by other makers, so look again later.");
    assert(!drew("nothing to load") && !drew("newest versions"));
    press(CLOSE_BUTTON);
    assert(!drew("nothing to load"));

    v.version = a_beta;
    v.version.version = (nx_get_version){65535, 65535, 65535};
    v.version.beta = 65535;
    pop(v);
    v.version = a_beta;
    asked_view = v;
    press(SECOND_ANSWER);
    pop(v);
    assert(drew("Nextural 1.2.0-beta.10 is out. It is a beta.") && drew("less tested") && drew("the same") &&
           drew("brings back the finished version") && drew("Do you want to update to the beta?") && drew("Get the beta") && drew("Never ask about betas"));
    memset(&said_no, 0, sizeof said_no);
    press(SECOND_ANSWER);
    assert(!nx_job_any(said_no) && !drew("Do you want to update to the beta?"));
    pop(v);
    press(NOT_THIS_BUTTON);
    assert(!memcmp(&said_no, &a_beta, sizeof a_beta) && !drew("Do you want to update to the beta?"));
    v.finished = 0;
    pop(v);
    assert(!drew("brings back") && drew("run its installer") && drew("Do you want to update to the beta?"));
    press(SECOND_ANSWER);
    v.stuck = 1;
    pop(v);
    assert(!drew("brings back") && !drew("installer") && drew("less tested") && drew("Do you want to update to the beta?"));
    v.stuck = 0;
    update_view.choice = NX_UPDATE_ITSELF;
    update_view.betas = 1;
    press(THIRD_ANSWER);
    assert(!update_view.betas && update_view.choice == NX_UPDATE_ITSELF && !drew("Do you want to update to the beta?"));
    update_refused = 1;
    pop(v);
    press(FIRST_ANSWER);
    assert(!memcmp(&said_yes, &a_beta, sizeof a_beta));
    update_refused = update_asks = 0;
    update_view = v;
    update_view.version = next_one;
    shows("Nextural 1.1.11 is out. Update now?");
    assert(!drew("nothing to load"));
    press(FIRST_ANSWER);
    assert(!memcmp(&said_yes, &a_beta, sizeof a_beta));
    skipped_ms += 600;
    press(FIRST_ANSWER);
    assert(!memcmp(&said_yes, &next_one, sizeof next_one));
    memset(&update_view, 0, sizeof update_view);
    skipped_ms += 600;
    press(CLOSE_BUTTON);
}

static void friend_test(void)
{
    enum { UPDATE_BOTH = 59 };
    static const nx_get_build widest = {{65535, 65535, 65535}, 65535};
    const nx_update_view beta = {.state = NX_UPDATE_OUT, .version = a_beta, .finished = 1, .self = 1, .told = 1, .news = "A first try."};
    int nows = update_nows;
    pretended_note = "Refused.";
    pretended_behind = 1;
    press(BACK);
    press(MULTIPLAYER);
    update_view = (nx_update_view){.state = NX_UPDATE_ASKING, .self = 1};
    press(UPDATE_BOTH);
    shows("Looking for new versions ...");
    assert(update_nows == nows + 1 && !drew("friend"));

    update_view = (nx_update_view){.state = NX_UPDATE_NEWEST, .self = 1, .told = 1};
    shows("You have the newest versions. Your friend");
    beta_view = beta;
    shows("Your friend may have the beta 1.2.0-beta.10, or has to update.");
    assert(!drew("newest versions") && !drew("Look now"));
    memset(&said_yes, 0, sizeof said_yes);
    press(LOOK_NOW);
    assert(drew("is out. It is a beta.") && drew("A first try.") && drew("brings back the finished version"));
    skipped_ms += 600;
    press(FIRST_ANSWER);
    assert(!memcmp(&said_yes, &a_beta, sizeof a_beta));
    update_view = beta;
    update_view.state = NX_UPDATE_READY;
    again_can = pretended = 1;
    shows("Leave the session first.");
    assert(drew("is ready.") && !drew("Start again"));
    again_can = pretended = 0;
    press(CLOSE_BUTTON);

    press(0);
    press(MULTIPLAYER);
    update_view = (nx_update_view){.state = NX_UPDATE_OUT, .version = next_one, .self = 1, .told = 1, .asks = 2};
    press(UPDATE_BOTH);
    shows("Nextural 1.1.11 is out. Your friend may have the beta 1.2.0-beta.10.");
    press(OTHER_BETA_BUTTON);
    assert(drew("Nextural 1.2.0-beta.10 is out. It is a beta."));
    skipped_ms += 600;
    press(SECOND_ANSWER);
    press(0);
    press(MULTIPLAYER);
    press(UPDATE_BOTH);
    beta_view.version = update_view.version = widest;
    update_view.version.beta = 0;
    shows("Your friend may have the beta 65535.65535.65535-beta.65535.");
    memset(&beta_view, 0, sizeof beta_view);
    shows("is out.");
    assert(!drew("friend") && !drew("Get the beta"));

    update_view = (nx_update_view){.state = NX_UPDATE_NEWEST, .self = 1, .told = 1, .beta = 1};
    shows("You have a beta. Your friend needs it too.");
    assert(!drew("newest versions"));
    update_view.back = next_one;
    update_view.finished = 1;
    shows("You have a beta. Your friend needs it too, or you go back to 1.1.11.");
    assert(drew("Back to 1.1.11"));
    strcpy(update_view.failed, "1.2.0-beta.11");
    shows("did not start twice.");
    update_view.failed[0] = 0;
    press(BACK);
    pretended_behind = 2;
    press(UPDATE_BOTH);
    beta_view = beta;
    shows("You have the newest versions. Your friend");
    memset(&beta_view, 0, sizeof beta_view);
    pretended_behind = 0;
    pretended_note = "";
    press(BACK);
    press(BACK);
    press(UPDATES_BUTTON);
    puts("the page for two players with different versions passed");
}

static void update_test(void)
{
    static const struct {
        nx_update_view view;
        const char *text, *line;
        int button;
    } states[] = {
        {{.state = NX_UPDATE_RESTING}, "You have Nextural", "", 1},
        {{.state = NX_UPDATE_RESTING, .others_fetch = NX_FETCH_UNSAFE}, "Could not check mods by other makers, so look again later.", "", 1},
        {{.state = NX_UPDATE_OUT, .mods = 1, .others_fetch = NX_FETCH_UNSAFE}, "Could not check mods by other makers", "New versions of mods", 1},
        {{.state = NX_UPDATE_READY, .mods = 1, .others_fetch = NX_FETCH_UNSAFE}, "look again later.", "use the updated mods.", 0},
        {{.state = NX_UPDATE_ASKING}, "Looking for new versions ...", "", 0},
        {{.state = NX_UPDATE_OUT, .version = {{1, 1, 11}, 0}}, "Nextural 1.1.11 is out.", "is out, see MODS, Updates.", 1},
        {{.state = NX_UPDATE_OUT, .version = {{1, 2, 0}, 10}, .news = "New."}, "1.2.0-beta.10 is out. It is a beta.", "is out, see MODS, Updates.", 1},
        {{.state = NX_UPDATE_OUT, .version = {{1, 2, 0}, 10}, .passed = 1}, "It is a beta.", "", 1},
        {{.state = NX_UPDATE_READY, .version = {{1, 1, 11}, 0}}, "Start the game again to use it.", "is ready. Start the game", 0},
        {{.state = NX_UPDATE_OUT, .mods = 1}, "A new version of 1 mod is out.", "New versions of mods", 1},
        {{.state = NX_UPDATE_OUT, .mods = 12}, "New versions of 12 mods are out.", "New versions of mods", 1},
        {{.state = NX_UPDATE_READY, .mods = 1}, "1 mod is ready.", "Mods are updated.", 0},
        {{.state = NX_UPDATE_READY, .mods = 12}, "12 mods are ready.", "Mods are updated.", 0},
        {{.state = NX_UPDATE_NEWEST, .asks = 1}, "Get mods has 1 update that asks first.", "are out, see MODS, Get mods.", 1},
        {{.state = NX_UPDATE_NEWEST, .fresh = 1}, "You have the newest versions.", "is new. See Changes on", 1},
        {{.state = NX_UPDATE_OUT, .version = {{1, 1, 11}, 0}, .failed = "1.1.11"}, "did not start twice.", "so ", 1},
        {{.state = NX_UPDATE_FAILED, .fetch = NX_FETCH_OFFLINE, .at = NX_JOB_THE_LIST}, "No connection to", "", 1},
        {{.state = NX_UPDATE_FAILED, .error = NX_GET_DISK_FULL, .at = NX_JOB_NEXTURAL}, "Not enough room for", "", 1},
        {{.state = NX_UPDATE_FAILED, .error = NX_GET_LINKED, .at = NX_JOB_NEXTURAL}, "folder is a link", "", 1},
        {{.state = NX_UPDATE_FAILED, .error = NX_GET_CHANGED, .at = NX_JOB_NEXTURAL}, "Run the installer again.", "", 1},
        {{.state = NX_UPDATE_FAILED, .error = NX_GET_HASH, .at = 0}, "download is damaged", "", 1}};
    int asked_for[NX_MODS_DISCOVERY_MAX];
    for (size_t i = 0; i < nx.set.count; ++i) {
        asked_for[i] = nx.set.mods[i].requested;
        nx.set.mods[i].requested = 0;
    }
    size_t running = nx.set.enabled_count;
    nx.set.enabled_count = 0;
    pretended_note = "";
    job_ready = 1;
    memset(&job_view, 0, sizeof job_view);
    job_view.state = NX_JOB_LIST;
    job_view.listed = 1;
    for (int i = 0; i < 4; ++i)
        press(BACK);
    press(0);
    assert(!drew("Updates"));
    press(BACK);
    update_there = 1;
    question_test();
    press(0);
    nx.skipped_count = 1;
    shows("Updates");
    nx.skipped_count = 0;
    update_view.self = 1;
    press_and_stay(UPDATES_BUTTON, "Updates", "Back");
    shows("[on]  Ask me");
    press(BY_ITSELF);
    assert(update_view.choice == NX_UPDATE_ITSELF && drew("[on]  By itself") && drew("[off]  Betas"));
    press(BETAS_BUTTON);
    assert(update_view.betas && drew("[on]  Betas") && !drew("Back to"));
    update_view.beta = update_view.told = 1;
    update_view.state = NX_UPDATE_NEWEST;
    shows("run its installer");
    update_view.stuck = 1;
    shows("needs Windows 8 or newer.");
    assert(!drew("installer") && !drew("Back to"));
    update_view.stuck = 0;
    update_view.back = next_one;
    update_view.finished = 1;
    shows("Back to 1.1.11");
    press(GO_BACK_BUTTON);
    assert(update_backs == 1);
    memset(&said_yes, 0, sizeof said_yes);
    press(BACK);
    press(BACK);
    assert(!drew("Try again"));
    update_view.state = NX_UPDATE_FAILED;
    update_view.fetch = NX_FETCH_OFFLINE;
    shows("Try again");
    skipped_ms += 600;
    press(FIRST_ANSWER);
    assert(!memcmp(&said_yes, &next_one, sizeof next_one));
    skipped_ms += 600;
    press(CLOSE_BUTTON);
    update_view.fetch = 0;
    press(0);
    press(UPDATES_BUTTON);
    update_view.version = a_beta;
    update_view.state = NX_UPDATE_OUT;
    memset(&said_yes, 0, sizeof said_yes);
    press(LOOK_NOW);
    assert(!nx_job_any(said_yes) && drew("Betas are less tested"));
    skipped_ms += 600;
    press(SECOND_ANSWER);
    press(0);
    press(UPDATES_BUTTON);
    update_view.version = next_one;
    yes_loads = 1;
    press(LOOK_NOW);
    yes_loads = 0;
    assert(!memcmp(&said_yes, &next_one, sizeof next_one));
    update_view.state = NX_UPDATE_READY;
    again_can = 1;
    playing("e1m1");
    shows("End the level first.");
    assert(!drew("Start again"));
    press(BACK);
    press(BACK);
    assert(!drew("Start again"));
    playing("menu1");
    shows("Start again");
    press(CLOSE_BUTTON);
    assert(!drew("Start again"));
    press(0);
    press(UPDATES_BUTTON);
    shows("Start again");
    again_can = 0;
    press(BACK);
    press(BACK);
    press(0);
    press(UPDATES_BUTTON);
    for (size_t i = 0; i < NX_COUNT(states); ++i) {
        update_view = states[i].view;
        update_view.self = i % 2 == 0;
        update_view.choice = NX_UPDATE_ITSELF;
        shows(states[i].text);
        assert((drew("Look now") || drew("Update ") || drew("Get the beta")) == states[i].button);
        assert(drew("not installed in the") == !update_view.self);
        if (update_view.state != NX_UPDATE_OUT) {
            int n = update_nows;
            press(LOOK_NOW);
            assert(update_nows == n + states[i].button);
        }
        press(BACK);
        press(BACK);
        if (states[i].line[0])
            shows(states[i].line);
        press(0);
        press(UPDATES_BUTTON);
    }
    update_view.state = NX_UPDATE_LOADING;
    job_view.busy = job_view.updating = 1;
    job_view.at = NX_JOB_NEXTURAL;
    job_view.state = NX_JOB_FETCHING;
    job_view.done = 1200000;
    job_view.total = 1800000;
    job_view.own = next_one;
    shows("Nextural 1.1.11");
    assert(drew("1.2 MB of 1.8 MB downloaded") && !drew("Look now"));
    press(BACK);
    press(GET_MODS);
    shows("1.2 MB of 1.8 MB downloaded");
    int stops = job_stopped;
    job_view.at = NX_JOB_THE_LIST;
    job_view.state = NX_JOB_LISTING;
    press(BACK);
    assert(job_stopped == stops);
    press(UPDATES_BUTTON);
    memset(&job_view, 0, sizeof job_view);
    update_view.state = NX_UPDATE_NEWEST;
    update_refused = 1;
    press(NOTHING);
    shows("Could not write nextural/update.txt.");
    friend_test();
    press(BACK);
    press(BACK);
    update_there = job_ready = 0;
    nx.set.enabled_count = running;
    pretended_note = NULL;
    for (size_t i = 0; i < nx.set.count; ++i)
        nx.set.mods[i].requested = asked_for[i];
    puts("the pages for updates passed");
}
