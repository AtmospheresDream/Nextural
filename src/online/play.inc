enum { ONLINE = 79, SIGNED_ONLY, FORWARDED, DIRECT, AGAIN, OTHER_CODE, COPY_LINK, EXIT_WAIT, YES = 92, NO };

#define TRIES_AGAIN "Your game tries again by itself."

static int signed_only, host_direct;

static nx_online_view online_view(void)
{
    nx_online_view v;
    nx_online_look(&v);
    return v;
}

static int tries_again(const nx_online_view *v)
{
    return v->why != NX_WHY_OLD_CODE && v->why != NX_WHY_TOO_OLD && v->why != NX_WHY_NO_FIT && strncmp(nx_online_way_out(), "Your game", 9);
}

static void exit_button(int y, int w)
{
    char s[32];
    int wait = nx_coop_patience(0);
    snprintf(s, sizeof s, !wait ? "Exit ends at once" : wait == NX_WAIT_FOR_ALL ? "Exit waits for all" : "Exit waits %d s", wait);
    if (button(EXIT_WAIT, 20, y, w, s))
        nx_coop_patience(1);
}

static void open_join(void)
{
    set_page(JOIN);
    focus = join_parts ? KEY : CODE;
}

static void join_again(void)
{
    set_page(NETWORK);
    if (nx_session_net() && !nx_session_state() && !nx_level_runs())
        join_now();
    else
        nx_notice("Could not join. Check your mods and try again.");
    if (page == QUESTION)
        return;
    if (!returning)
        restore_order();
    coming = 0;
}

static void say_no(void)
{
    if (coming) {
        coming = 0;
        code[0] = 0;
        cancel_join("Join cancelled.");
        came_from = NETWORK;
    }
    set_page(came_from);
}

static void question_page(void)
{
    static const char *const questions[] = {"Everybody who has the code can then see your\nIP address, and you see the address of each\n"
                                            "player who joins directly. Allow it?",
                                            "The host then sees your IP address, and you\nsee the address of the host. Connect directly\n"
                                            "if the host allows it too?",
                                            "The join code contains your IP address, and\nyou see the address of each player who joins.\nContinue?",
                                            "This code leads directly to the host. The\nhost sees your IP address, and you see the\n"
                                            "address of the host. Continue?"};
    say(60, questions[asked]);
    if (button(YES, 20, 132, 140, "Yes")) {
        if (asked == ASK_HOST) {
            host_direct = 1;
            set_page(HOST);
        } else if (asked == ASK_GUEST) {
            join_direct = 1;
            open_join();
        } else if (asked == ASK_PORT) {
            set_page(PORTS);
            suggest_address();
        } else {
            consent = 1;
            set_page(came_from);
            if (coming)
                join_again();
            else
                join_now();
            consent = 0;
        }
    } else if (button(NO, 180, 132, 140, "No")) {
        say_no();
    }
}

static void direct_switch(int y, int *on, enum question asks)
{
    if (!button(DIRECT, 20, y, 360, *on ? "Direct connections: on" : "Direct connections: off"))
        return;
    if (*on)
        *on = 0;
    else
        ask(asks);
}

static void host_online(void)
{
    if (nx_author())
        nx_notice(NX_MSG_ALONE);
    else if (nx_online_host(signed_only, host_direct))
        set_page(NETWORK);
    else
        nx_notice("The game could not open a session. Try again.");
}

static void host_page(void)
{
    say(40, "The game shows you a short code. Your friends\ntype it and their games find yours.");
    if (button(ONLINE, 20, 80, 240, "Host online"))
        host_online();
    say(114, host_direct ? "Players may connect directly. Then you see\neach other's IP address."
                         : "No player sees your IP address. While Steam\nruns, players can see your SteamID.");
    direct_switch(154, &host_direct, ASK_HOST);
    if (button(SIGNED_ONLY, 20, 188, 360, signed_only ? "Only signed-in players: on" : "Only signed-in players: off"))
        signed_only = !signed_only;
    say(222, signed_only ? "Only players whose game is linked with\nnextural.dev can join."
                         : "Everybody who has the code can join.");
    if (page == HOST && button(FORWARDED, 20, 262, 360, "Host with a forwarded port"))
        ask(ASK_PORT);
    say(296, "The old way needs no service. Your router\nforwards a UDP port, and the code is longer.");
    exit_button(338, 360);
    if (!nx.notice[0])
        say(374, "When one of you reaches the exit, the others\nhave this long to come too. Then the level ends.");
}

static const char *way_line(int way)
{
    return way == NX_NET_STEAM    ? "Through Steam. No player sees your IP address."
           : way == NX_NET_RELAY  ? "Through the relay. No player sees your IP address."
           : way == NX_NET_DIRECT ? "Direct. The host sees your IP address."
                                  : "Connected";
}

static const char *way_name(int way) { return way == NX_NET_STEAM ? ", Steam" : way == NX_NET_RELAY ? ", relay" : way == NX_NET_DIRECT ? ", direct" : ""; }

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
    if (nx_session_code(s) && button(31, 344, y + 30, 276, "Copy old join code")) {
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
    if (v->why || (v->step && v->step != NX_ONLINE_WAITING))
        return nx_online_line();
    size_t n = nx_session_players(players, NX_COUNT(players));
    int limit = nx_session_limit(0);
    if (n + 1 >= (size_t)limit) {
        snprintf(s, sizeof s, "This game is full (%d of %d).", limit, limit);
        return s;
    }
    if (!v->step)
        return "Hosting";
    if (!v->coming)
        return v->missed ? "A player could not reach you." : n ? "Your game is open. Others can still join." : nx_online_line();
    snprintf(s, sizeof s, v->coming == 1 ? "One player is coming." : "%d players are coming.", v->coming);
    return s;
}

static void to_port(void)
{
    nx_online_leave();
    set_page(NETWORK);
    ask(ASK_PORT);
}

static void online_failed(const nx_online_view *v)
{
    if (v->why == NX_WHY_ASK_DIRECT) {
        say(52, "Neither Steam nor the relay led to the host.\nThe host allows a direct connection. The host\n"
                "then sees your IP address, and you see the\naddress of the host. Connect directly?");
        if (button(YES, 20, 138, 140, "Yes")) {
            int kept = join_direct;
            join_direct = 1;
            join_now();
            join_direct = kept;
        } else if (button(NO, 180, 138, 140, "No")) {
            nx_online_leave();
            open_join();
        }
        return;
    }
    say(52, nx_online_line());
    say(76, nx_online_way_out());
    if (button(AGAIN, 20, 138, 160, "Try again")) {
        if (v->host)
            host_online();
        else
            join_now();
    } else if (v->host && button(FORWARDED, 20, 178, 360, "Host with a forwarded port")) {
        to_port();
    } else if (!v->host && button(OTHER_CODE, 20, 178, 360, "Enter another code")) {
        nx_online_leave();
        open_join();
    }
}

static void online_joining(const nx_online_view *v)
{
    int again = v->host && v->why, y = again ? 42 : 52;
    label(y, "%s", nx_online_line());
    if (again && tries_again(v))
        label(y + 16, TRIES_AGAIN);
    if (*v->code)
        text(20, 88, 32, v->code, strlen(v->code));
    else
        say(84, nx_online_way_out());
    if (v->unlinked)
        say(224, "The site has unlinked this game.\nYou're now playing without an account.");
    if (button(30, 20, 146, 160, "Cancel")) {
        nx_online_leave();
    } else if (v->host && v->why && button(FORWARDED, 20, 186, 360, "Host with a forwarded port")) {
        to_port();
    }
}
