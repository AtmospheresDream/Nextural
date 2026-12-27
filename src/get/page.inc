enum { GET_ROW = 900, GET_ROWS = 6 };
static size_t got;

static void say_at(int x, int y, const char *text)
{
    char s[NX_MODS_TEXT_MAX + 1], *at = s;
    snprintf(s, sizeof s, "%s", text);
    while (at) {
        char *next = strchr(at, '\n');
        if (next)
            *next++ = 0;
        y += 18 * block(x, y, 620 - x, 2, at);
        at = next;
    }
}

static void say(int y, const char *fmt, ...)
{
    char text[NX_MODS_TEXT_MAX + 1];
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(text, sizeof text, fmt, ap);
    va_end(ap);
    say_at(20, y, text);
}

static const char *size_text(char out[16], uint64_t bytes)
{
    if (bytes < 100000)
        snprintf(out, 16, "%u KB", (unsigned)(bytes + 999) / 1000);
    else
        snprintf(out, 16, "%.1f MB", (double)bytes / 1e6);
    return out;
}

static const char *date_text(char out[32], int64_t when)
{
    time_t t = (time_t)when;
    const struct tm *day = gmtime(&t);
    if (!day || !strftime(out, 32, "%d %B %Y", day))
        strcpy(out, "another time");
    return out[0] == '0' ? out + 1 : out;
}

static int has_slot(const char *folder)
{
    for (int i = 0; nx_slot(i); ++i)
        if (!strcmp(nx_slot(i)->folder, folder))
            return 1;
    return 0;
}

static int say_link(int y, const nx_get_mod *m, const nx_get_local *l)
{
    if (l && l->state == NX_GET_IS_LINK)
        say(y, "mods/%s\nis a link, so it is left alone.", m->id);
    else if (l && l->state == NX_GET_MODS_LINK)
        say(y, "mods is a link.\nNothing can be installed into it.");
    else
        return 0;
    return 1;
}

static int have(const char *id, const char **title, nx_mod_version *version)
{
    const nx_get_list *l = nx_job_list();
    for (size_t i = 0; i < l->count; ++i)
        if (!strcmp(l->mods[i].id, id)) {
            const nx_get_local *local = nx_job_local(i);
            *title = l->mods[i].title;
            if (local && local->state < NX_GET_UNREADABLE) {
                *version = local->version;
                return local->state != NX_GET_ABSENT;
            }
        }
    for (size_t i = 0; i < nx.set.count; ++i)
        if (!strcmp(nx.set.mods[i].folder, id) && nx.set.mods[i].manifest.title[0]) {
            *title = nx.set.mods[i].manifest.title;
            *version = nx.set.mods[i].manifest.version;
            return 1;
        }
    return 0;
}

static void say_needs(int y, const nx_job_view *v, const nx_get_mod *m)
{
    char s[128];
    for (size_t i = 0; v->looked == nx_job_list()->count && i < m->needs_count; ++i) {
        const nx_mod_dependency *need = &m->needs[i];
        const char *title = need->id;
        nx_mod_version is = {0}, to = need->version;
        int more = !have(need->id, &title, &is)  ? -1
                   : need->compare == NX_MOD_ANY ? 0
                   : is.major != to.major        ? is.major - to.major
                   : is.minor != to.minor        ? is.minor - to.minor
                                                 : is.patch - to.patch;
        if (more < 0 || (more && need->compare == NX_MOD_EQUAL)) {
            char number[20] = "";
            if (need->compare != NX_MOD_ANY)
                snprintf(number, sizeof number, " %u.%u.%u", to.major, to.minor, to.patch);
            snprintf(s, sizeof s, "Needs %s%s%s.", title, number, need->compare == NX_MOD_AT_LEAST ? " or newer" : "");
        } else if (!nx_menu_listed(need->id))
            snprintf(s, sizeof s, "Needs %s, which is not enabled yet.", title);
        else
            continue;
        block(20, y, 600, 1, s);
        return;
    }
}

static void get_failure(int y, const nx_job_view *v)
{
    const nx_get_list *l = nx_job_list();
    const nx_get_mod *m = &l->mods[v->mod];
    const nx_get_local *now = nx_job_local(v->mod);
    char text[32];
    switch (v->fetch) {
    case 0:
        break;
    case NX_FETCH_OFFLINE:
        say(y, "No connection to nextural.dev.");
        return;
    case NX_FETCH_UNSAFE:
        say(y, "The connection is not safe.\nNothing was downloaded.");
        return;
    case NX_FETCH_SLOW:
        say(y, "That took too long. Try again.");
        return;
    case NX_FETCH_NO_CURL:
        say(y, "This page needs the program curl.\nInstall it, or get mods at nextural.dev/mods.");
        return;
    case NX_FETCH_TOO_OLD:
        say(y, "This Windows is too old for a safe connection\nto nextural.dev. Open the site in a browser.");
        return;
    case NX_FETCH_BROKEN:
    case NX_FETCH_BUSY:
        say(y, "The download program has stopped.\nStart the game again to use this page.");
        return;
    default:
        say(y, v->installing && v->fetch == NX_FETCH_TOO_BIG
                   ? "The download is damaged or was changed.\nNothing was installed. Try again later."
                   : "nextural.dev has a problem.\nTry again later.");
        return;
    }
    switch (v->error) {
    case NX_GET_NOT_SIGNED:
        say(y, "The mod list is not signed by Nextural.\nNothing can be installed from it.");
        break;
    case NX_GET_OLD_LIST:
        say(y, "The server sent an older list than before.\nTry again later.");
        break;
    case NX_GET_EARLY:
        say(y, "The clock of this computer is wrong.\nSet it and try again.");
        break;
    case NX_GET_STALE:
        say(y, "This list is from %s.\nIt is too old to install from.", date_text(text, l->made));
        break;
    case NX_GET_SIZE:
    case NX_GET_HASH:
        say(y, "The download is damaged or was changed.\nNothing was installed. Try again later.");
        break;
    case NX_GET_ARCHIVE:
    case NX_GET_MANIFEST:
        say(y, "The archive is damaged.\nNothing was changed.");
        break;
    case NX_GET_CHANGED:
        say(y, "The mod folder changed in the meantime.\nLook at the mod again.");
        break;
    case NX_GET_LINKED:
        if (!say_link(y, m, now))
            say(y, "modsget, a folder in it, or mods is a link.\nNothing was installed.");
        break;
    case NX_GET_DISK_FULL:
        say(y, "Not enough room. It needs %s.", size_text(text, (uint64_t)m->unpacked + 16777216));
        break;
    case NX_GET_DISK:
        say(y, "Could not write to the game's folder.\nCheck that it is not read-only.");
        break;
    case NX_GET_MEMORY:
        say(y, "Not enough memory. Close other programs.");
        break;
    case NX_GET_STOPPED:
        say(y, "Stopped. Nothing was changed.");
        break;
    default:
        say(y, "This version cannot read the list.\nLook for a newer Nextural.");
    }
}

static void get_result(int y, const nx_job_view *v)
{
    const nx_get_mod *m = &nx_job_list()->mods[v->mod];
    if (v->state == NX_JOB_FAILED)
        get_failure(y, v);
    else if (v->waiting)
        say(y, "Downloaded and checked.\nIt is installed at the next start.");
    else if (v->before == NX_GET_MINE || v->before == NX_GET_OTHER_MAKER)
        say(y, "%s\nYour old copy is in modsget/kept.",
            nx_menu_listed(m->id) ? "Updated. Start the game again to use it." : "Installed, but not enabled yet.");
    else if (nx_menu_listed(m->id))
        say(y, v->before == NX_GET_ABSENT ? "Start the game again to play it."
                                          : "Updated. Start the game again to use it.");
    else
        say(y, "Installed, but not enabled yet.\nEnable it and start the game again.");
}

static const char *nextural_text(char out[48], nx_get_build v)
{
    char name[NX_UPDATE_NAME_MAX + 1];
    snprintf(out, 48, "Nextural %s", nx_job_name(name, v));
    return out;
}

static int progress(int y, const nx_job_view *v)
{
    const nx_get_list *l = nx_job_list();
    char done[16], total[16], own[48];
    const char *title = !v->busy                   ? NULL
                        : v->installing            ? l->mods[v->mod].title
                        : !v->updating             ? NULL
                        : v->at >= 0               ? l->mods[v->at].title
                        : v->at == NX_JOB_NEXTURAL ? nextural_text(own, v->own)
                                                   : NULL;
    if (!title)
        return 0;
    if (v->state == NX_JOB_FETCHING)
        say(y, "%s\n%s of %s downloaded", title, size_text(done, v->done), size_text(total, v->total));
    else
        say(y, "%s\n%s", title, v->state == NX_JOB_STOPPING ? "Stopping ..."
                                : v->total                  ? "Unpacking ..."
                                                            : "Checking the file ...");
    return 1;
}

static int get_progress(int y, const nx_job_view *v)
{
    if (!progress(y, v))
        return 0;
    if (v->state != NX_JOB_STOPPING && button(63, 20, y + 60, 180, "Stop"))
        nx_job_stop();
    return 1;
}

static const char *get_state(char out[64], const nx_get_mod *m, const nx_get_local *l)
{
    static const char *const names[] = {"not installed", "installed", "update", "yours is newer", "yours is different",
                                        "has another maker", "ready, restart", "cannot be read", "is a link", "mods is a link"};
    if (!m->fits)
        snprintf(out, 64, "needs Nextural %u.%u.%u", m->nextural.major, m->nextural.minor, m->nextural.patch);
    else
        strcpy(out, l ? names[l->state] : "...");
    return out;
}

static void get_list(void)
{
    nx_job_view v = nx_job_look();
    const nx_get_list *l = nx_job_list();
    char s[80], text[64];
    if (v.state == NX_JOB_IDLE) {
        nx_job_open();
        v = nx_job_look();
    }
    snprintf(s, sizeof s, v.listed ? "    %u mod%s" : "", (unsigned)l->count, l->count == 1 ? "" : "s");
    label(12, "Get mods from nextural.dev%s%s", s, nx_job_test() ? "    TEST" : "");
    if (!v.listed) {
        if (v.state == NX_JOB_FAILED) {
            get_failure(60, &v);
            if (button(62, 20, 120, 180, "Try again"))
                nx_job_open();
        } else
            say(60, v.state == NX_JOB_STOPPING ? "Stopping ..." : "Loading the list ...");
        return;
    }
    if (offset >= l->count)
        offset = 0;
    for (size_t i = offset; i < l->count && i < offset + GET_ROWS; ++i) {
        const nx_get_mod *m = &l->mods[i];
        int y = 44 + 42 * (int)(i - offset);
        int go = button(GET_ROW + (unsigned)(i - offset), 20, y, 336, m->title);
        int n = snprintf(s, sizeof s, "%u.%u.%u   ", m->version.major, m->version.minor, m->version.patch);
        size_text(s + n, m->size);
        if (m->open)
            snprintf(s, sizeof s, "by %s", m->author);
        block(366, y, 254, 1, s);
        block(366, y + 15, 254, 1, get_state(text, m, nx_job_local(i)));
        if (go) {
            nx_job_seen();
            got = i;
            set_page(GET_MOD);
            return;
        }
    }
    if (!l->count)
        say(60, "The list has no mods in it.");
    if (!get_progress(306, &v)) {
        if (v.state == NX_JOB_DONE || v.state == NX_JOB_FAILED) {
            const nx_get_mod *m = v.withdrawn ? v.withdrawn : &l->mods[v.mod];
            say(306, "%s", m->title);
            if (v.withdrawn)
                say(322, "Version %u.%u.%u is no longer offered.", m->version.major, m->version.minor,
                    m->version.patch);
            else {
                get_result(322, &v);
                say_needs(358, &v, m);
            }
        } else if (l->stale)
            say(306, "This list is from %s.\nIt is too old to install from.", date_text(text, l->made));
        else if (v.others == NX_JOB_OTHERS_FAILED)
            say(306, "Mods by other makers cannot be loaded now.");
    }
    pager(l->count, GET_ROWS);
}

enum { NEW_MAKER = 2 };

static void install(const nx_get_mod *m, const nx_get_local *l)
{
    nx_job_install(got, (l->state == NX_GET_MINE ? NX_GET_REPLACE : 0) |
                            (l->new_maker || l->state == NX_GET_OTHER_MAKER ? NX_GET_TAKE_MAKER : 0) |
                            (has_slot(m->id) ? NX_GET_LOADED : 0));
}

static void go_on(const nx_get_mod *m, const nx_get_local *l)
{
    asking = l->state == NX_GET_MINE || l->saves_lost;
    if (!asking)
        install(m, l);
}

static void get_mod(void)
{
    nx_job_view v = nx_job_look();
    if (!v.listed) {
        set_page(GET);
        return;
    }
    const nx_get_list *list = nx_job_list();
    const nx_get_mod *m = &list->mods[got];
    const nx_get_local *l = nx_job_local(got);
    char s[64], text[32], disk[16];
    int other, on = nx_menu_listed(m->id), here = v.mod == got && (v.state == NX_JOB_DONE || v.state == NX_JOB_FAILED);
    label(16, "%s  %u.%u.%u%s", m->title, m->version.major, m->version.minor, m->version.patch,
          nx_job_test() ? "    TEST" : "");
    if (m->author[0]) {
        char by[sizeof m->author + 3];
        snprintf(by, sizeof by, "By %s", m->author);
        block(20, 50, 600, 1, by);
    }
    label(74, "Download %s, %s on the disk", size_text(text, m->size), size_text(disk, m->unpacked));
    paragraph(124, 8, m->about);
    if (get_progress(270, &v))
        return;
    if (!l)
        return;
    if (asking == NEW_MAKER) {
        say(270, "Your first mod by %s.\nnextural.dev checks files, it does not play\nthem. It holds maps, scripts, pictures and\n"
                 "sounds, never programs.", m->author);
        if (button(60, 20, 372, 140, "Install"))
            go_on(m, l);
        return;
    }
    say_needs(306, &v, m);
    if ((l->state == NX_GET_UPDATE || l->state == NX_GET_NEWER || l->state == NX_GET_MINE ||
         l->state == NX_GET_OTHER_MAKER) &&
        (l->version.major || l->version.minor || l->version.patch))
        label(94, "You have %u.%u.%u", l->version.major, l->version.minor, l->version.patch);
    if (asking) {
        if (l->state == NX_GET_MINE)
            say(270, "Yours is different. Replace it?\nYour copy is kept in modsget/kept.");
        else
            say(270, "Saves made with %u.%u.%u may not load.\nUpdate anyway?", l->version.major,
                l->version.minor, l->version.patch);
        int yes = button(60, 20, 330, 140, "Yes");
        if (yes || button(61, 180, 330, 140, "No")) {
            asking = 0;
            if (yes)
                install(m, l);
        }
        return;
    }
    const char *act = NULL;
    other = m->fits && !list->stale && l->state == NX_GET_OTHER_MAKER;
    if (m->fits && !list->stale && l->state == NX_GET_UPDATE) {
        snprintf(s, sizeof s, "Update to %u.%u.%u", m->version.major, m->version.minor, m->version.patch);
        act = s;
    } else if (other) {
        snprintf(s, sizeof s, "Take it from %s", m->author[0] ? m->author : "nextural.dev");
        act = s;
    } else if (m->fits && !list->stale)
        act = l->state == NX_GET_ABSENT ? "Install" : l->state == NX_GET_MINE ? "Replace mine" : NULL;
    if (here)
        get_result(270, &v);
    else if (list->stale)
        say(270, "This list is from %s.\nIt is too old to install from.", date_text(text, list->made));
    else if (other)
        say(270, "The maker of this mod is not the one you\ninstalled it from, or has a new key.");
    else if (m->fits && l->state == NX_GET_WAITING)
        say(270, "Downloaded and checked.\nIt is installed at the next start.");
    else if (m->fits && l->state == NX_GET_SAME && !on)
        say(270, "Installed, but not enabled yet.\nEnable it and start the game again.");
    else if (m->fits && l->state == NX_GET_SAME && !has_slot(m->id))
        say(270, "Start the game again to play it.");
    else if (!m->fits || (!say_link(270, m, l) && l->state != NX_GET_ABSENT && l->state != NX_GET_UPDATE)) {
        get_state(s, m, l);
        say(270, "%c%s", s[0] & ~32, s + 1);
    }
    if (v.busy)
        return;
    if (act && button(64, 20, 330, other ? 470 : 260, act)) {
        if (l->new_maker && !other)
            asking = NEW_MAKER;
        else
            go_on(m, l);
    }
    if (!on && (l->state == NX_GET_SAME || l->state == NX_GET_WAITING) &&
        button(65, 20, 330, 260, "Enable") && nx_menu_switch(m->id, 1))
        nx_job_seen();
}
