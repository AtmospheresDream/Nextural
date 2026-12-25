static int sure(const char *question, unsigned id)
{
    say(60, question);
    int yes = button(id, 20, 112, 140, "Yes");
    if (yes || button(id + 1, 180, 112, 140, "No"))
        asking = 0;
    return yes;
}

static void link_now(void)
{
    if (nx_link_begin(link_code)) {
        link_code[0] = 0;
        focus = NO_FIELD;
        nx.notice[0] = 0;
    } else {
        nx_notice("The code has eight letters and digits.");
    }
}

static void account(void)
{
    const nx_player *me = nx_link_player();
    label(20, "Account");
    if (me && asking) {
        if (sure("End the link?\nThis game then forgets your account.", 74))
            nx_link_end();
    } else if (me) {
        char shown[NX_NET_PEER_NAME_MAX + 1], seen[160];
        label(52, "This game is linked with %s (%s).", me->name, nx_link_mark());
        snprintf(seen, sizeof seen,
                 nx_net_shown_name(shown, me->id, me->name) ? "Players you meet see %02X%02X in front of this\n"
                                                              "name, as it begins with four such characters.\n"
                                                              "Anybody who is not signed in is marked."
                                                            : "Players you meet online see this name.\n"
                                                              "Anybody who is not signed in is marked.\n"
                                                              "If two have this name, you are %02X%02X.",
                 me->id[0], me->id[1]);
        say(82, seen);
        say(142, nx_link_records() ? "Records are on. Your deepest floor, the\n"
                                     "campaigns you finished and how often you\n"
                                     "played with others go to your profile."
                                   : "Records are off. Nothing about your games\n"
                                     "is sent.");
        say(202, "You change that at nextural.dev/account.");
        if (button(70, 20, 240, 210, "End the link"))
            asking = 1;
    } else {
        say(52, "Open nextural.dev/account/link and type the\ncode from there.");
        field(LINK, 71, 20, 96, 240, link_code, "Enter the code");
        if (button(72, 280, 96, 120, "Paste")) {
            focus = LINK;
            paste();
        }
        if (button(73, 420, 96, 120, "Link"))
            link_now();
        say(142, "Then the players you meet online see the\n"
                 "name of your account. Without one you play\n"
                 "the same, marked as not signed in.");
        say(212, "The site gets this code. Later the game\n"
                 "asks it to sign your name when you host or\n"
                 "join online. Records of your games are sent\n"
                 "only if you switch them on at the site.");
    }
    if (me || !*link_code)
        say(300, nx_link_line());
    label(362, "%s", nx.notice);
}

static int namesake(const nx_met *met, size_t n, const nx_met *m)
{
    for (size_t i = 0; i < n; ++i)
        if (met[i].known && m->known && nx_net_alike(met[i].who.name, m->who.name) &&
            memcmp(met[i].who.id, m->who.id, sizeof m->who.id))
            return 1;
    return 0;
}

static void played_with(void)
{
    size_t n;
    const nx_met *met = nx_players_met(&n);
    char day[16], number[5], shown[NX_NET_PEER_NAME_MAX + 1];
    label(20, "Played with");
    if (asking) {
        if (sure("Clear the list?", 74))
            nx_players_forget();
        return;
    }
    for (size_t i = offset; i < n && i < offset + 10; ++i) {
        const nx_met *m = &met[n - 1 - i];
        const time_t when = (time_t)m->when;
        const struct tm *t = localtime(&when);
        int y = 52 + 26 * (int)(i - offset);
        block(20, y, 260, 1, m->who.name);
        if (!m->known)
            block(290, y, 140, 1, "not signed in");
        snprintf(number, sizeof number, "%02X%02X", m->who.id[0], m->who.id[1]);
        if (namesake(met, n, m) || (m->known && nx_net_shown_name(shown, m->who.id, m->who.name)))
            block(290, y, 140, 1, number);
        if (t && strftime(day, sizeof day, "%d %b %Y", t))
            block(440, y, 180, 1, day + (*day == '0'));
    }
    if (!n)
        say(52, "Nobody yet. The last 30 players you meet are\nlisted here. The list stays on this computer.");
    else if (button(76, 20, 336, 160, "Clear list"))
        asking = 1;
    pager(n, 10);
}
