enum { OPEN_PLAYERS = 1150, MUTE_GUEST, KICK_GUEST, BAN_GUEST, FREE_PLACE, FIRST_PLAYER = 1160 };

typedef struct player_row {
    uint64_t key;
    int id, reservation;
    char name[NX_NET_PEER_NAME_MAX + 1], detail[80];
} player_row;

static enum screen players_from, bans_from;
static uint64_t managing, positions[NX_NET_PEERS_MAX - 1];

static void open_players(void)
{
    players_from = page;
    set_page(PLAYERS);
}

static void manage_player(const player_row *row)
{
    label(30, "Manage player");
    if (!row) {
        label(94, "This player has left.");
        return;
    }
    label(90, "%s", row->name);
    label(122, "%s", row->detail);
    if (!row->id) {
        label(200, "Give this place to the next player who joins.");
        if (button(FREE_PLACE, 390, 424, 230, "Give place away")) {
            nx_net_release(nx_session_net(), row->reservation);
            set_page(PLAYERS);
        }
        return;
    }
    int muted = nx_chat_muted(row->id);
    label(198, muted ? "Nobody can see this player's chat." : "Mute hides this player's chat from everyone.");
    label(244, "Kick removes the player. They can come back.");
    paragraph(290, 4, "Ban keeps the player out. An address ban lasts one day and may affect others in the same home. Remove a ban under Banned players.");
    if (button(MUTE_GUEST, 170, 424, 140, muted ? "Unmute" : "Mute"))
        nx_chat_mute(row->id, !muted);
    if (button(KICK_GUEST, 325, 424, 140, "Kick")) {
        nx_net_dismiss(nx_session_net(), row->id);
        set_page(PLAYERS);
    } else if (button(BAN_GUEST, 480, 424, 140, "Ban")) {
        nx_net_kick(nx_session_net(), row->id);
        set_page(PLAYERS);
    }
}

static void player_name(char out[32], const player_row *rows, size_t n, size_t i, size_t slot)
{
    const char *name = rows[i].name;
    size_t len = strlen(name), limit = button_letters(196);
    if (len <= limit) {
        strcpy(out, name);
        return;
    }
    size_t side = limit - 3, middle = limit - 6;
    int prefix = 1, suffix = 1, centre = 1;
    for (size_t k = 0; k < n; ++k) {
        const char *other = rows[k].name;
        size_t size = strlen(other);
        if (k == i || size <= limit)
            continue;
        prefix &= strncmp(name, other, side) != 0;
        suffix &= strcmp(name + len - side, other + size - side) != 0;
        centre &= strncmp(name + (len - middle) / 2, other + (size - middle) / 2, middle) != 0;
    }
    if (prefix)
        snprintf(out, 32, "%.*s...", (int)side, name);
    else if (suffix)
        snprintf(out, 32, "...%s", name + len - side);
    else if (centre)
        snprintf(out, 32, "...%.*s...", (int)middle, name + (len - middle) / 2);
    else
        snprintf(out, 32, "%u. %.7s...", (unsigned)slot + 1, name);
}

static void players_page(void)
{
    nx_net *net = nx_session_net();
    nx_luau_net_peer peers[NX_NET_PEERS_MAX];
    player_row rows[NX_COUNT(positions)] = {0};
    int linked = online_view().step || nx_link_linked();
    size_t n = nx_session_players(peers, NX_COUNT(peers));
    for (size_t i = 0; i < n; ++i) {
        player_row *r = &rows[i];
        r->id = (int)peers[i].id;
        r->key = ((uint64_t)nx_session_generation(r->id) << 8) | peers[i].id;
        strcpy(r->name, peers[i].name);
        int known = 1;
        if (linked)
            nx_name_of(r->id, &known);
        snprintf(r->detail, sizeof r->detail, "%s%.0f ms%s%s", nx_chat_muted(r->id) ? "Muted, " : "",
                 peers[i].ping, way_name(nx_net_way(net, r->id)), known ? "" : ", not signed in");
    }
    int held = nx_net_getting(net, -1, NULL);
    for (int i = 0; i < held && n < NX_COUNT(rows); ++i) {
        player_row *r = &rows[n++];
        r->key = (1ULL << 63) | nx_net_place(net, i);
        r->reservation = i;
        nx_net_getting(net, i, r->name);
        strcpy(r->detail, "getting mods");
    }
    if (page == MANAGE) {
        for (size_t i = 0; i < n; ++i)
            if (rows[i].key == managing) {
                manage_player(&rows[i]);
                return;
            }
        manage_player(NULL);
        return;
    }
    label(12, "Players (%u). Choose a name to manage.", (unsigned)n);
    if (!n)
        label(86, "No other player is here.");
    for (size_t j = 0; j < NX_COUNT(positions); ++j) {
        size_t i = 0;
        while (i < n && positions[j] != rows[i].key)
            ++i;
        if (i == n)
            positions[j] = 0;
    }
    for (size_t i = 0; i < n; ++i) {
        player_row *r = &rows[i];
        size_t j = 0;
        while (j < NX_COUNT(positions) && positions[j] != r->key)
            ++j;
        if (j == NX_COUNT(positions)) {
            j = 0;
            while (positions[j])
                ++j;
            positions[j] = r->key;
        }
        int x = 18 + 204 * (int)(j / 8), y = 44 + 46 * (int)(j % 8);
        char name[32];
        player_name(name, rows, n, i, j);
        if (button(FIRST_PLAYER + (unsigned)j, x, y, 196, name)) {
            managing = r->key;
            set_page(MANAGE);
            return;
        }
        fitted(x + 3, y + 28, 190, r->detail);
    }
    if (button(48, 380, 424, 240, "Banned players")) {
        bans_from = PLAYERS;
        set_page(BANS);
    }
}
