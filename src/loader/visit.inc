static enum { NO_VISIT, OFFER, CHECKING, READY, GETTING, MANUAL, STARTING, FAILED } visit_page;
static nx_job_view visit_error;

void nx_menu_offer(void)
{
    if (!nx.ctx->visiting && invitation[0]) {
        visit_page = OFFER;
        offset = 0;
    }
}

static void leave_offer(void)
{
    if (visit_page == GETTING || visit_page == CHECKING)
        nx_job_stop();
    if (visit_page == MANUAL)
        nx_visit_cancel();
    nx_net_cancel_visit(nx_session_net());
    nx_session_leave();
    nx_visit_hold(0);
    visit_page = NO_VISIT;
    offset = 0;
    nx_session_say("Join cancelled.");
}

int nx_menu_visit_escape(void)
{
    if (!visit_page || visit_page == STARTING)
        return 0;
    leave_offer();
    return 1;
}

static int extra_mod(size_t i)
{
    const nx_mod_record *m = nx_slot((int)i);
    for (int j = 0; j < nx_trip.offer.count; ++j)
        if (!strcmp(nx_trip.offer.mods[j].id, m->folder))
            return 0;
    return 1;
}

static void visit_rows(void)
{
    nx_visit_plan *p = &nx_trip;
    char s[200], name[48], amount[16];
    int first = 0;
    size_t rows = 5, n = 0;
    snprintf(s, sizeof s, "%.24s plays with %d mod%s.", p->offer.host, p->offer.count, p->offer.count == 1 ? "" : "s");
    fitted(20, 46, 600, s);
    for (int j = 0; j < p->offer.count; ++j) {
        const nx_get_mod *m = &p->mods[j];
        first |= p->first[j];
        size_t i = n++;
        if (i < offset || i >= offset + rows)
            continue;
        int y = 76 + 44 * (int)(i - offset);
        nx_match_name(name, m->author);
        snprintf(s, sizeof s, "%.32s  %u.%u.%u", m->title[0] ? m->title : m->id, m->version.major, m->version.minor, m->version.patch);
        fitted(20, y, 380, s);
        snprintf(s, sizeof s, "%s%s", p->first[j] ? "New maker  " : *name ? "by " : "", *name ? name : "Maker not listed");
        fitted(20, y + 17, 380, s);
        snprintf(s, sizeof s, "%s", p->local[j] ? "Have it" : p->other[j] ? "Other version" : "Get it");
        fitted(410, y, 210, s);
        size_text(amount, p->local[j] ? m->unpacked : m->size);
        fitted(410, y + 17, 210, amount);
    }
    for (size_t j = 0; j < nx.set.enabled_count; ++j) {
        if (!extra_mod(j))
            continue;
        size_t i = n++;
        if (i < offset || i >= offset + rows)
            continue;
        int y = 76 + 44 * (int)(i - offset);
        nx_mod_record *m = nx_slot((int)j);
        snprintf(s, sizeof s, "%.32s  %u.%u.%u", mod_name(m), m->manifest.version.major, m->manifest.version.minor, m->manifest.version.patch);
        fitted(20, y, 380, s);
        nx_match_name(name, m->manifest.author);
        snprintf(s, sizeof s, *name ? "by %s" : "Maker not listed", name);
        fitted(20, y + 17, 380, s);
        block(410, y, 210, 2, "Off for this game");
    }
    snprintf(s, sizeof s, "%s to get. Your own mods stay as they are.", size_text(amount, p->total));
    fitted(20, 302, 600, s);
    if (first)
        block(20, 324, 600, 2, "New maker. The site checks files, but nobody tests the mod for you. Mods can run scripts.");
    if (button(990, 20, 370, 330, "Join with these mods") && nx_visit_get())
        visit_page = GETTING;
    pager(n, rows);
}

static void visit_screen(void)
{
    char s[200], amount[16], total[16];
    nx_job_view v = nx_job_look();
    if (visit_page == OFFER && !v.busy) {
        visit_page = nx_visit_check() ? CHECKING : FAILED;
        visit_error = (nx_job_view){.error = NX_GET_MISSING};
        return;
    }
    if ((visit_page == CHECKING || visit_page == GETTING) && !v.busy) {
        visit_error = v;
        if (v.state != NX_JOB_DONE)
            visit_page = FAILED;
        else if (visit_page == CHECKING)
            visit_page = READY;
        else {
            int restart = nx_visit_restart(invitation, join_direct);
            visit_page = restart > 0 ? STARTING : restart == 0 ? MANUAL : FAILED;
            visit_error.error = NX_GET_DISK;
        }
    }
    if (visit_page == OFFER || visit_page == CHECKING)
        label(94, "Checking the host's mods ...");
    else if (visit_page == GETTING) {
        label(94, "Getting the host's mods ...");
        snprintf(s, sizeof s, "%s of %s", size_text(amount, v.done), size_text(total, v.total));
        if (v.total)
            label(134, "%s", s);
        label(190, "The game will restart and join for you.");
        label(232, "Press Escape to stop.");
    } else if (visit_page == FAILED) {
        if (visit_error.error == NX_GET_SIZE)
            label(94, "These mods are too large for one game. Ask the host to switch some off.");
        else if (visit_error.error == NX_GET_MISSING)
            label(94, "Could not check the host's mods. Join again.");
        else if (visit_error.error == NX_GET_DISK_FULL)
            label(94, "Not enough room for the host's mods. Free some space and join again.");
        else if (visit_error.error == NX_GET_LINKED)
            label(94, "A mod folder is a link. Check mods and modsget, then join again.");
        else if (visit_error.error == NX_GET_CHANGED)
            label(94, "A mod changed while the game was copying it. Join again.");
        else if (visit_error.fetch == NX_FETCH_STATUS)
            label(94, "A mod is no longer available. Ask the host to update.");
        else
            get_failure(94, &visit_error, NULL);
    } else if (visit_page == MANUAL)
        label(94, "Start the game again within ten minutes to join. Back cancels.");
    else if (visit_page == STARTING)
        label(94, "Starting the game again ...");
    else if (nx_trip.unknown && visit_error.others == NX_JOB_OTHERS_FAILED)
        label(94, "Could not check the open list. Try again later.");
    else if (nx_trip.unknown) {
        const char *id = nx_trip.offer.mods[nx_trip.unknown - 1].id;
        label(94, "%s is not on the list.", id);
        paragraph(146, 3, "Ask the host to upload it or send you the ZIP. Install it with From disk, then join again.");
    } else if (nx_trip.newer) {
        const nx_visit_mod *m = &nx_trip.offer.mods[nx_trip.newer - 1];
        snprintf(s, sizeof s, "%s %u.%u.%u is unavailable. Ask the host to update or send you the ZIP.", m->id, m->version[0], m->version[1], m->version[2]);
        paragraph(94, 4, s);
    } else
        visit_rows();
}

static void own_mods(void)
{
    paragraph(64, 5, *nx_session_note() ? nx_session_note() : nx_online_line());
    label(180, "Your own mods will be back next time you start.");
    last_session(210);
    if (nx_again_can() && button(991, 20, 250, 320, "Back to my mods") && !nx_again())
        nx_notice("Start the game again.");
    block(20, 320, 600, 3, nx.notice);
}
