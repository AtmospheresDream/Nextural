enum { CHOICE = 66, RENEW = 69, FRIENDS = 59, UPDATE = 970, LATER, NEVER_BETAS, BETAS, GO_BACK, START_AGAIN, CLOSE, OTHER_BETA, NOT_THIS };
enum { STEADY_MS = 500 };
enum { OTHER_VERSION = 1 };
static int for_friend, going;
static uint64_t popped;
static nx_update_view offered;
static const char unchecked[] = "Could not check mods by other makers, so look again later.";

static int resume_join(void)
{
    return invitation[0] && !nx_session_state() && (nx_match_lines() || ((page == UPDATES || page == ASK) && for_friend));
}

static int choices(int y, nx_update_choice now)
{
    static const char *const all[][2] = {
        {"Ask me", "The game says what is new and\nloads it when you say yes."},
        {"By itself", "New versions load while you play\nand run from the next start on."},
        {"Never", "The game never looks by itself."}};
    char s[32];
    for (unsigned i = 0; i < NX_COUNT(all); ++i, y += 42) {
        snprintf(s, sizeof s, "%s%s", now == i ? "[on]  " : "", all[i][0]);
        if (button(CHOICE + i, 20, y, 244, s))
            return (int)i;
        say_at(280, y - 4, all[i][1]);
    }
    return -1;
}

static void choose_updates(int choice, int betas)
{
    int kept = nx_update_choose((nx_update_choice)choice, betas);
    nx.notice[0] = 0;
    if (!kept)
        nx_notice("Could not write nextural/update.txt.");
}

static int is_busy(const nx_update_view *v) { return v->state == NX_UPDATE_ASKING || v->state == NX_UPDATE_LOADING; }

static int wants_update_page(void)
{
    if (!nx_update_there() || nx.ctx->safe_mode || nx_level_runs() || nx_session_state())
        return 0;
    if (going) {
        nx_update_view v = nx_update_look();
        if (is_busy(&v))
            return 0;
    } else if (!nx_update_asks(&offered))
        return 0;
    popped = nx_net_now_ms();
    return 1;
}

static void go(nx_get_build version)
{
    nx_update_yes(version);
    going = 1;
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
            y += 18 * block(20, y, 600, 1, v->failed_mod);
        get_failure(y, &j, v);
    }
}

static void update_state(int y, const nx_update_view *v)
{
    char own[48];
    int one = v->mods == 1;
    nextural_text(own, v->version);
    int failed = v->failed[0] && (v->state == NX_UPDATE_RESTING || v->state == NX_UPDATE_NEWEST ||
                                  (v->state == NX_UPDATE_OUT && !v->foehn && !strcmp(own + 9, v->failed)));
    nx_job_view j = nx_job_look();
    if (failed)
        say(y, "Nextural %s did not start twice.\nYour old version runs.", v->failed);
    else if (v->state == NX_UPDATE_ASKING || (v->state == NX_UPDATE_LOADING && !progress(y, &j)))
        say(y, "Looking for new versions ...");
    else if (v->state == NX_UPDATE_FAILED)
        update_failure(y, v);
    else if (v->state == NX_UPDATE_OUT && !nx_job_any(v->version))
        say(y, one ? "A new version of 1 mod is out." : "New versions of %u mods are out.", (unsigned)v->mods);
    else if (v->state == NX_UPDATE_OUT) {
        say(y, v->foehn ? "Update Foehn to match Nextural." : v->version.beta ? "%s is out. It is a beta." : "%s is out.", own);
        block(20, y + 18, 600, 2, v->foehn ? v->names : v->news);
    } else if (v->state == NX_UPDATE_READY && v->failed_mod[0]) {
        char mod[sizeof v->failed_mod];
        memcpy(mod, v->failed_mod, sizeof mod);
        nx_text_cut(mod, 14, 500);
        say(y, "%s is ready.\n%s failed. Retry in Get mods.", own, mod);
    } else if (v->state == NX_UPDATE_READY && check_mods())
        say(y, "Update ready. Check Multiplayer before\nrestarting the game.");
    else if (v->state == NX_UPDATE_READY && resume_join())
        say(y, "Update ready. The game starts again once\nand tries the same code.");
    else if (v->state == NX_UPDATE_READY && !nx_job_any(v->version))
        say(y, one ? "1 mod is ready.\nStart the game again to use it."
                   : "%u mods are ready.\nStart the game again to use them.", (unsigned)v->mods);
    else if (v->state == NX_UPDATE_READY)
        say(y, "%s is ready.\nStart the game again to use it.", own);
    else if (v->state == NX_UPDATE_NEWEST)
        say(y, for_friend ? "You have the newest versions. Your friend\nmay have to update." : "You have the newest versions.");
}

static void friend_state(int y, const nx_update_view *v, nx_get_build beta)
{
    char own[48], name[NX_UPDATE_NAME_MAX + 1];
    if (v->failed[0] || (!nx_job_any(beta) && (!v->beta || v->state == NX_UPDATE_OUT)))
        update_state(y, v);
    else if (nx_job_any(beta) && nx_job_rank(v->version, beta))
        say(y, "%s is out.\nYour friend may have the beta\n%s.", nextural_text(own, v->version), nx_job_name(name, beta));
    else if (nx_job_any(beta))
        say(y, "Your friend may have the beta\n%s, or has to update.", nx_job_name(name, beta));
    else if (nx_job_any(v->back))
        say(y, "You have a beta. Your friend needs it too,\nor you go back to %s.", nx_job_name(name, v->back));
    else
        say(y, "You have a beta. Your friend needs it too.");
}

static int steady(void) { return nx_net_now_ms() - popped > STEADY_MS; }

static const char *not_yet(const nx_update_view *v)
{
    return v->state != NX_UPDATE_READY ? NULL
           : nx_session_state()        ? "Leave the session first."
           : nx_level_runs()           ? "End the level first."
                                       : NULL;
}

static int may_restart(void) { return !nx_level_runs() && !nx_session_state() && nx_again_can(); }

static int start_again(int y)
{
    if (pending || (!may_restart() && !resume_join()))
        return 0;
    const char *action = check_mods() ? "Check mods" : resume_join() ? (may_restart() ? "Start & join" : "Save code") : "Start again";
    if (button(START_AGAIN, 20, y, 180, action) && steady())
        restart_join(0);
    return 1;
}

static void updating(void)
{
    static int was_busy;
    nx_update_view v = nx_update_look();
    int busy = is_busy(&v), left;
    if (busy != was_busy)
        popped = nx_net_now_ms();
    was_busy = busy;
    left = v.state == NX_UPDATE_READY ? start_again(200) : 0;
    update_state(40, &v);
    if (busy)
        say(110, "You can go on.\nThe game says when it is ready.");
    else if (!v.others_fetch && v.state != NX_UPDATE_READY && v.state != NX_UPDATE_FAILED)
        say(110, "There is nothing to load for you now.");
    else if (not_yet(&v))
        say(110, "%s", not_yet(&v));
    if (v.others_fetch)
        label(160, "%s", unchecked);
    if (v.state == NX_UPDATE_FAILED && (left = 1) && button(UPDATE, 20, 200, 180, "Try again") && steady())
        go(offered.version);
    if (button(CLOSE, left ? 214 : 20, 200, 180, busy ? "Go on" : v.state == NX_UPDATE_READY ? "Later" : "Close")) {
        going = busy;
        set_page(MAIN);
    }
    label(260, "%s", nx.notice);
}

static int is_another(const nx_update_view *v)
{
    char name[NX_UPDATE_NAME_MAX + 1];
    return v->state == NX_UPDATE_OUT && nx_job_any(v->version) && nx_job_any(offered.version) &&
           nx_job_rank(v->version, offered.version) && !v->passed && strcmp(nx_job_name(name, v->version), v->failed);
}

static void ask_updates(void)
{
    const nx_update_view *q = &offered;
    nx_update_view v = nx_update_look();
    char own[48];
    if (!going && v.error == NX_GET_STALE) {
        set_page(UPDATES);
        return;
    }
    if (going && is_another(&v)) {
        offered = v;
        going = 0;
        popped = nx_net_now_ms();
    }
    int beta = q->version.beta && !q->foehn, any = nx_job_any(q->version), one = q->mods == 1, y = beta ? 252 : 150;
    if (going) {
        updating();
        return;
    }
    nextural_text(own, q->version);
    if (q->foehn)
        label(40, "Update Foehn to match Nextural?");
    else if (any)
        label(40, beta ? "%s is out. It is a beta." : "%s is out. Update now?", own);
    else
        label(40, one ? "A new version of 1 mod is out. Update now?" : "New versions of %u mods are out. Update now?", (unsigned)q->mods);
    block(20, 74, 600, 2, any && !q->foehn ? q->news : q->names);
    if (any && q->mods)
        label(110, one ? "1 mod is updated with it." : "%u mods are updated with it.", (unsigned)q->mods);
    if (beta) {
        say(134, q->stuck ? "Betas are less tested and can have faults.\nTo play together, both players need the same\nversion."
                 : q->finished ? "Betas are less tested and can have faults.\nTo play together, both players need the same\nversion. MODS, Updates has a button that\nbrings back the finished version."
                             : "Betas are less tested and can have faults.\nTo play together, both players need the same\nversion. To go back to a finished version,\nrun its installer.");
        label(218, "Do you want to update to the beta?");
    }
    int yes = button(UPDATE, 20, y, 160, beta ? "Get the beta" : "Update"),
        later = button(LATER, 188, y, 160, "Later"),
        no = beta && button(NOT_THIS, 20, y + 42, 160, "Not this one"),
        never = beta && button(NEVER_BETAS, 188, y + 42, 272, "Never ask about betas");
    if (!beta)
        label(200, "MODS, Updates can switch this question off.");
    if (!steady())
        return;
    if (yes)
        go(q->version);
    else if (later || no || never) {
        if (no || never)
            nx_update_pass(q->version);
        if (never)
            choose_updates((int)nx_update_look().choice, 0);
        nx_update_later();
        set_page(MAIN);
    }
}

static void ask_about(const nx_update_view *beta)
{
    offered = *beta;
    popped = nx_net_now_ms();
    set_page(ASK);
}

static void updates(void)
{
    nx_update_view v = nx_update_look(), beta = v;
    int settled = v.state == NX_UPDATE_OUT || v.state == NX_UPDATE_NEWEST || v.state == NX_UPDATE_RESTING;
    int friends = for_friend == OTHER_VERSION && settled && v.told, theirs = friends && nx_update_beta(&beta);
    int both = theirs && v.state == NX_UPDATE_OUT && nx_job_any(v.version) && !v.version.beta;
    if (theirs && !both)
        v = beta;
    int busy = is_busy(&v), choice, out = v.state == NX_UPDATE_OUT, y = 330;
    char s[64];
    going &= busy || not_yet(&v) != NULL;
    label(12, "Updates");
    label(36, "You have Nextural %s.%s", NX_VERSION, nx_job_test() ? "    TEST" : "");
    choice = choices(66, v.choice);
    if (choice >= 0)
        choose_updates(choice, v.betas);
    snprintf(s, sizeof s, "%sBetas", v.betas ? "[on]  " : "[off]  ");
    if (v.self) {
        if (button(BETAS, 20, 200, 244, s))
            choose_updates((int)v.choice, !v.betas);
        say_at(280, 196, "The game also asks about betas.\nThey are less tested.");
    }
    if (friends)
        friend_state(244, &v, theirs ? beta.version : (nx_get_build){0});
    else
        update_state(244, &v);
    if (v.asks && !busy)
        say(302, v.asks == 1 ? "Get mods has 1 update that asks first." : "Get mods has %u updates that ask first.", (unsigned)v.asks);
    if (not_yet(&v))
        say(y, "%s", not_yet(&v));
    else if (v.state == NX_UPDATE_READY)
        start_again(y);
    else if (!busy && button(RENEW, 20, y, 180, !out ? "Look now" : v.version.beta && !v.foehn ? "Get the beta" : "Update")) {
        offered = v;
        if (!out)
            nx_update_now(0);
        else if (v.version.beta && !v.foehn) {
            ask_about(&v);
            return;
        } else
            go(v.version);
    }
    if (both && button(OTHER_BETA, 214, y, 180, "Get the beta")) {
        ask_about(&beta);
        return;
    }
    if (nx_job_any(v.back) && !busy && nx_job_rank(v.back, v.version)) {
        char name[NX_UPDATE_NAME_MAX + 1];
        snprintf(s, sizeof s, "Back to %s", nx_job_name(name, v.back));
        if (button(GO_BACK, 214, y, 260, s)) {
            offered = v;
            offered.version = v.back;
            nx_update_back();
            going = 1;
        }
    } else if (v.beta && v.told && (v.stuck || !v.finished) && !busy && !both)
        say_at(214, y - 4, v.stuck ? "The last finished version needs\nWindows 8 or newer." : "To go back to a finished version,\nrun its installer.");
    if (!v.self)
        say(196, "Run the installer to update Nextural.");
    if (v.others_fetch)
        label(368, "%s", unchecked);
    label(v.others_fetch ? 390 : 376, "%s", nx.notice);
}

static void open_updates(int friend)
{
    set_page(UPDATES);
    for_friend = friend;
    if (friend)
        nx_update_now(1);
}

static const char *update_line(void)
{
    static char s[96];
    nx_update_view v = nx_update_look();
    char own[48];
    nextural_text(own, v.version);
    s[0] = 0;
    if (!nx_update_there())
        return s;
    if (going && is_busy(&v))
        strcpy(s, "The update is loading.");
    else if (v.state == NX_UPDATE_READY && nx_job_any(v.version))
        snprintf(s, sizeof s, "%s is ready. Start the game again to use it.", own);
    else if (v.failed[0])
        snprintf(s, sizeof s, "Nextural %s did not start twice, so %s runs.", v.failed, NX_VERSION);
    else if (v.fresh)
        snprintf(s, sizeof s, "Nextural %s is new. See Changes on nextural.dev.", NX_VERSION);
    else if (nx_job_any(v.version) && !v.passed)
        snprintf(s, sizeof s, "%s is out, see MODS, Updates.", own);
    else if (v.others_fetch && v.state == NX_UPDATE_READY)
        strcpy(s, "Start the game again to use the updated mods.");
    else if (v.mods)
        snprintf(s, sizeof s, v.state == NX_UPDATE_READY ? "Mods are updated. Start the game again to use them."
                                                         : "New versions of mods are out, see MODS, Updates.");
    else if (v.asks)
        strcpy(s, "New versions of mods are out, see MODS, Get mods.");
    return s;
}
