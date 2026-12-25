enum { CHOICE = 66, RENEW = 69, FRIENDS = 59 };
static int for_friend;

static int choices(int y, nx_update_choice now)
{
    static const char *const all[][2] = {
        {"By itself", "New versions load while you play\nand run from the next start on."},
        {"Only tell me", "The main menu says when\nsomething is out."},
        {"No", "The game asks nobody."}};
    char s[32];
    for (unsigned i = 0; i < NX_COUNT(all); ++i, y += 44) {
        snprintf(s, sizeof s, "%s%s", now == i + 1 ? "[on]  " : "", all[i][0]);
        if (button(CHOICE + i, 20, y, 244, s))
            return (int)i + 1;
        say_at(280, y + (strchr(all[i][1], '\n') ? 0 : 8), all[i][1]);
    }
    return 0;
}

static void choose_updates(int choice)
{
    if (!choice)
        return;
    int kept = nx_update_choose((nx_update_choice)choice);
    if (page == ASK)
        set_page(kept ? MAIN : UPDATES);
    nx.notice[0] = 0;
    if (!kept)
        nx_notice("Could not write nextural/update.txt.");
}

static int wants_choice(void)
{
    return nx_update_there() && !nx.ctx->safe_mode && !nx.ctx->in_level && nx_update_look().choice == NX_UPDATE_UNASKED;
}

static void ask_updates(void)
{
    label(40, "Keep Nextural and your mods up to date?");
    choose_updates(choices(84, NX_UPDATE_UNASKED));
    say(232, "The game asks nextural.dev for the list, at\nmost once an hour. Change it under\nMODS, Updates.");
}

static void update_failure(int y, const nx_update_view *v)
{
    nx_job_view j = {.fetch = v->fetch, .error = v->error, .mod = v->at > 0 ? (size_t)v->at : 0};
    int own = v->at == NX_JOB_NEXTURAL && !v->fetch;
    if (own && v->error == NX_GET_LINKED)
        say(y, "nextural in the game's folder is a link.\nNothing was installed.");
    else if (own && v->error == NX_GET_CHANGED)
        say(y, "nextural/current.txt was changed.\nRun the installer again.");
    else if (own && v->error == NX_GET_DISK_FULL)
        say(y, "Not enough room for the new version.");
    else {
        if (v->at >= 0)
            y += 18 * block(20, y, 600, 1, nx_job_list()->mods[v->at].title);
        get_failure(y, &j);
    }
}

static void update_state(int y, const nx_update_view *v)
{
    char own[32];
    int one = v->mods == 1;
    nextural_text(own, v->version);
    int failed = v->failed[0] && (v->state == NX_UPDATE_RESTING || v->state == NX_UPDATE_NEWEST ||
                                  (v->state == NX_UPDATE_OUT && !strcmp(own + 9, v->failed)));
    nx_job_view j = nx_job_look();
    if (failed)
        say(y, "Nextural %s did not start twice.\nYour old version runs.", v->failed);
    else if (v->state == NX_UPDATE_ASKING || (v->state == NX_UPDATE_LOADING && !progress(y, &j)))
        say(y, "Looking for new versions ...");
    else if (v->state == NX_UPDATE_FAILED)
        update_failure(y, v);
    else if (v->state == NX_UPDATE_OUT && v->mods)
        say(y, one ? "A new version of 1 mod is out." : "New versions of %u mods are out.", (unsigned)v->mods);
    else if (v->state == NX_UPDATE_OUT)
        say(y, "%s is out.", own);
    else if (v->state == NX_UPDATE_READY && v->mods)
        say(y, one ? "1 mod is ready.\nStart the game again to use it."
                   : "%u mods are ready.\nStart the game again to use them.", (unsigned)v->mods);
    else if (v->state == NX_UPDATE_READY)
        say(y, "%s is ready.\nStart the game again to use it.", own);
    else if (v->state == NX_UPDATE_NEWEST)
        say(y, for_friend ? "You have the newest versions. Your friend\nmay have to update." : "You have the newest versions.");
}

static void updates(void)
{
    nx_update_view v = nx_update_look();
    int busy = v.state == NX_UPDATE_ASKING || v.state == NX_UPDATE_LOADING;
    label(12, "Updates");
    label(40, "You have Nextural %s.%s", NX_VERSION, nx_job_test() ? "    TEST" : "");
    choose_updates(choices(76, v.choice));
    update_state(222, &v);
    if (v.asks && !busy)
        say(262, v.asks == 1 ? "Get mods has 1 update that asks first." : "Get mods has %u updates that ask first.", (unsigned)v.asks);
    if (!busy && v.state != NX_UPDATE_READY &&
        button(RENEW, 20, 290, 180, v.state == NX_UPDATE_OUT || (v.failed[0] && v.version.major) ? "Update" : "Look now"))
        nx_update_now();
    if (!v.self)
        say(334, "This Nextural was not installed in the\nnew way. Only mods are updated.");
    label(388, "%s", nx.notice);
}

static void open_updates(int friend)
{
    set_page(UPDATES);
    for_friend = friend;
    if (friend)
        nx_update_now();
}

static const char *update_line(void)
{
    static char s[96];
    nx_update_view v = nx_update_look();
    char own[32];
    nextural_text(own, v.version);
    s[0] = 0;
    if (!nx_update_there())
        return s;
    if (v.state == NX_UPDATE_READY && !v.mods)
        snprintf(s, sizeof s, "%s is ready. Start the game again to use it.", own);
    else if (v.failed[0])
        snprintf(s, sizeof s, "Nextural %s did not start twice, so %s runs.", v.failed, NX_VERSION);
    else if (v.fresh)
        snprintf(s, sizeof s, "Nextural %s is new. See Changes on nextural.dev.", NX_VERSION);
    else if (v.version.major)
        snprintf(s, sizeof s, "%s is out, see MODS, Updates.", own);
    else if (v.mods)
        snprintf(s, sizeof s, v.state == NX_UPDATE_READY ? "Mods are updated. Start the game again to use them."
                                                         : "New versions of mods are out, see MODS, Updates.");
    return s;
}
