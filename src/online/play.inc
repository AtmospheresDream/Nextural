enum { ONLINE = 79, SIGNED_ONLY, FORWARDED, CONTINUE, AGAIN, OTHER_CODE, COPY_LINK, EXIT_WAIT };

#define TRIES_AGAIN "Your game tries again by itself."

static int signed_only, told;

static nx_online_view online_view(void)
{
    nx_online_view v;
    nx_online_look(&v);
    return v;
}

static void exit_button(int y, int w)
{
    char s[32];
    int wait = nx_coop_patience(0);
    snprintf(s, sizeof s, !wait ? "Exit ends at once" : wait == NX_WAIT_FOR_ALL ? "Exit waits for all" : "Exit waits %d s", wait);
    if (button(EXIT_WAIT, 20, y, w, s))
        nx_coop_patience(1);
}

static void open_play(enum screen next)
{
    if (!told)
        told = !nx_file_missing("online/told");
    came_from = next;
    set_page(told || (!coming && !nx_online_there()) ? next : TOLD);
    if (page == JOIN)
        focus = join_parts ? KEY : CODE;
}

static void told_page(void)
{
    say(60, "The other players will see your IP address,\nand you will see theirs. While Steam runs,\n"
            "host and guests see each other's SteamID too.");
    if (button(CONTINUE, 20, 132, 160, "Continue")) {
        told = 1;
        nx_file_write("online/told", "", 0, 0);
        open_play(came_from);
    }
}

static void host_online(void)
{
    if (nx_author())
        nx_notice(NX_MSG_ALONE);
    else if (nx_online_host(signed_only))
        set_page(NETWORK);
    else
        nx_notice("The game could not open a session. Try again.");
}

static void host_page(void)
{
    say(52, "The game shows you a short code. Your friends\ntype it and their games find yours.");
    if (button(ONLINE, 20, 100, 240, "Host online"))
        host_online();
    if (button(SIGNED_ONLY, 20, 140, 360, signed_only ? "Only signed-in players: on" : "Only signed-in players: off"))
        signed_only = !signed_only;
    say(174, signed_only ? "Only players whose game is linked with\nnextural.dev can join."
                         : "Everybody who has the code can join.");
    if (page == HOST && button(FORWARDED, 20, 236, 360, "Host with a forwarded port")) {
        set_page(PORTS);
        suggest_address();
    }
    say(270, "The old way needs no service: your router\nforwards a UDP port to this computer, and\n"
             "your friends get a longer code.");
    exit_button(340, 360);
    if (!nx.notice[0])
        say(374, "When one of you reaches the exit, the others\nhave this long to come too. Then the level ends.");
}

static void online_code(const nx_online_view *v, int y)
{
    char s[100];
    text(20, y - 12, 32, v->code, strlen(v->code));
    if (button(49, 20, y + 30, 150, "Copy code"))
        copied_say(copy_text(v->code) ? "Code copied." : "Could not copy the code.");
    if (button(COPY_LINK, 182, y + 30, 150, "Copy link")) {
        snprintf(s, sizeof s, "https://nextural.dev/join#%s", v->code);
        copied_say(copy_text(s) ? "Link copied." : "Could not copy the link.");
    }
    if (button(31, 344, y + 30, 276, "Copy old join code") && nx_session_code(s)) {
        if (copy_text(s))
            copied_say("Old join code copied.");
        else
            nx_notice(s);
    }
}

static const char *hosting_line(const nx_online_view *v)
{
    static char s[48];
    nx_luau_net_peer players[NX_NET_PEERS_MAX];
    if (v->why || v->step != NX_ONLINE_WAITING)
        return nx_online_line();
    size_t n = nx_session_players(players, NX_COUNT(players));
    if (n == NX_NET_PEERS_MAX - 1)
        return "Your game is full.";
    if (!v->coming)
        return v->missed ? "A player could not reach you." : n ? "Your game is open. Others can still join." : nx_online_line();
    snprintf(s, sizeof s, v->coming == 1 ? "One player is coming." : "%d players are coming.", v->coming);
    return s;
}

static void online_failed(const nx_online_view *v)
{
    say(52, nx_online_line());
    say(76, nx_online_way_out());
    if (button(AGAIN, 20, 138, 160, "Try again")) {
        if (v->host)
            host_online();
        else
            join_now();
    } else if (v->host && button(FORWARDED, 20, 178, 360, "Host with a forwarded port")) {
        nx_online_leave();
        set_page(PORTS);
        suggest_address();
    } else if (!v->host && button(OTHER_CODE, 20, 178, 360, "Enter another code")) {
        nx_online_leave();
        open_play(JOIN);
    }
}

static void online_joining(const nx_online_view *v)
{
    int again = v->host && v->why, y = again ? 42 : 52;
    label(y, "%s", nx_online_line());
    if (again && v->why != NX_WHY_TOO_OLD)
        label(y + 16, TRIES_AGAIN);
    if (*v->code)
        text(20, 88, 32, v->code, strlen(v->code));
    else
        say(84, nx_online_way_out());
    if (v->unlinked)
        say(224, "The site has ended the link of this game.\nYou play without your account now.");
    if (button(30, 20, 146, 160, "Cancel")) {
        nx_online_leave();
    } else if (v->host && v->why && button(FORWARDED, 20, 186, 360, "Host with a forwarded port")) {
        nx_online_leave();
        set_page(PORTS);
        suggest_address();
    }
}
