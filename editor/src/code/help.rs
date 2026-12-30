pub struct Help {
    pub name: &'static str,
    pub shape: &'static str,
    pub words: &'static str,
}

const fn help(name: &'static str, shape: &'static str, words: &'static str) -> Help {
    Help { name, shape, words }
}

pub const GROUPS: [(&str, &[Help]); 10] = [
    (
        "Things of the map",
        &[
            help(
                "map.thing",
                "(name)",
                "A thing of this map, by the name it has here in the editor.",
            ),
            help(
                "thing:when",
                "(what, function, distance)",
                "Runs the function when something happens to the thing: \"dies\", \"taken\", \"used\", \"entered\", \"near\", \"moves\" or \"returns\". The distance is for \"near\", 300 if there is none.",
            ),
            help(
                "thing:open",
                "()",
                "Opens the gate or sets the thing off, and everything else that has the same number.",
            ),
            help(
                "thing:start",
                "()",
                "The same as open. It reads better for a sound or an earthquake.",
            ),
            help(
                "thing.alive",
                "",
                "true as long as the thing is there: not dead, not taken, not broken.",
            ),
            help(
                "thing.moved",
                "",
                "true while a gate, door or lift is away from its place.",
            ),
            help("thing.at", "", "Where the thing stands on the map."),
            help(
                "thing.entity",
                "",
                "The thing in the running game, with its place and health. nil when it is not on the map, for example on another difficulty.",
            ),
            help(
                "map.on",
                "(event, function)",
                "The same as on, but only while this map runs.",
            ),
            help(
                "map.say",
                "(words)",
                "Large words in the lower middle of the screen, for three seconds and longer the more there is to read. ui.message is a small line at the top left.",
            ),
        ],
    ),
    (
        "Events",
        &[
            help(
                "on",
                "(event, function)",
                "Runs the function each time the event happens, on every map.",
            ),
            help(
                "\"map_start\"",
                "(map, from_save)",
                "The map and its monsters are ready. from_save is true when the player loaded a saved game.",
            ),
            help(
                "\"map_end\"",
                "(map, reason)",
                "A map ends. The reason is \"exit\", \"death\", \"load\", \"quit\" or \"other\".",
            ),
            help(
                "\"tick\"",
                "(dt)",
                "Many times a second, while the game runs. dt is the time since the last one, in seconds.",
            ),
            help(
                "\"spawn\"",
                "(ent)",
                "Something new appeared. The things that are there from the start do not count.",
            ),
            help(
                "\"damage\"",
                "(ent, info)",
                "Something is about to be hit. info has amount, source and kind. Return another number to change the hit, or false to cancel it.",
            ),
            help(
                "\"death\"",
                "(ent, killer)",
                "A monster or the player died. killer is nil when nobody knows who did it.",
            ),
            help(
                "\"input\"",
                "(action, down)",
                "The player pressed a control, or let go of it. The action is its name in the game, such as \"use\" or \"jump\", whichever key it is.",
            ),
            help(
                "\"pickup\"",
                "(player, item)",
                "The player tries to take an item. Return false to stop it in solo play or as host.",
            ),
            help(
                "\"pickup_taken\"",
                "(player, kind, pos)",
                "The local player took the item. kind is its name and pos is where it lay.",
            ),
            help(
                "\"shot\"",
                "(player, info)",
                "The local player fired. info.weapon is the weapon, info.mode is \"primary\" or \"alt\", and info.count is how many bullets or things left it.",
            ),
            help(
                "\"reload\"",
                "(player, info)",
                "Ammunition went into the local player's weapon. info.count is how much, info.loaded what is in it now and info.reserve what is left.",
            ),
            help(
                "\"weapon_change\"",
                "(player, weapon, previous)",
                "The local player holds another weapon. Both are names, \"none\" for an empty hand.",
            ),
            help(
                "\"run_finish\"",
                "(steps, info)",
                "The game accepted the exit. Divide steps by 60 for seconds. info.clean is true for a whole run without help.",
            ),
            help(
                "\"zone_enter\"",
                "(zone, ent)",
                "Somebody walked into a trigger box.",
            ),
            help(
                "\"secret_found\"",
                "(count)",
                "The player found a secret. count is how many he has on this map.",
            ),
            help(
                "\"ui_draw\"",
                "()",
                "Once for every picture. The only place where ui.text, ui.rect and ui.image work.",
            ),
            help("\"save\"", "(slot)", "The game was saved."),
            help(
                "\"load\"",
                "(slot)",
                "A saved game was loaded. map_start came just before.",
            ),
            help(
                "\"net_session_start\"",
                "(is_host)",
                "A game together has begun.",
            ),
            help(
                "\"net_session_end\"",
                "(reason)",
                "The game together is over.",
            ),
            help("\"net_join\"", "(peer, name)", "Another player came in."),
            help("\"net_leave\"", "(peer, reason)", "Another player left."),
        ],
    ),
    (
        "World",
        &[
            help(
                "world.spawn",
                "(kind, place, turn)",
                "Lets a monster appear. A place on the floor is right.",
            ),
            help(
                "world.find",
                "(kind_or_prefix)",
                "Lists all live matches. Use \"beast_*\" for monsters or \"*\" for everything. Each search scans the map.",
            ),
            help(
                "world.secrets",
                "()",
                "How many secrets the player has found and how many the map has in total. Both are nil if unavailable.",
            ),
            help(
                "world.control",
                "(thing, action)",
                "Open or close a door, gate or lift. Also stops, locks, hides, wakes or freezes the right kind of thing.",
            ),
            help(
                "world.pickup",
                "(kind, at)",
                "Places a pick-up at this spot. Gives its entity or nil.",
            ),
            help(
                "world.trigger",
                "(number)",
                "Sets off everything with this number, as a switch does. The number is written as a text: \"12\".",
            ),
            help(
                "world.raycast",
                "(from, to, ignore)",
                "Looks along a line. Gives true if something is in the way, then where, then what, nil for a wall. It looks past the thing to ignore.",
            ),
            help(
                "world.set_next_map",
                "(name)",
                "Which map comes after this one.",
            ),
            help("world.map_name", "()", "The name of the map in the game."),
            help(
                "world.map_info",
                "()",
                "More about the map: name, local_name, mod, campaign, episode.",
            ),
        ],
    ),
    (
        "Player",
        &[
            help(
                "player.get",
                "()",
                "The player with place and health, or nil while no map runs.",
            ),
            help(
                "player.inventory",
                "(kind)",
                "How much the player carries, including loaded rounds. Unknown items give nil.",
            ),
            help(
                "player.take",
                "(kind, amount)",
                "Takes from the player. Always leaves at least one health point.",
            ),
            help(
                "player.set_inventory",
                "(kind, amount)",
                "Sets the amount the player carries. Use 1 or 0 for a weapon.",
            ),
            help(
                "player.give",
                "(kind)",
                "Puts something to take at the feet of the player.",
            ),
            help(
                "player.view",
                "()",
                "Where the eye of the player is, and in which direction it looks. nil while a camera of the map has the view.",
            ),
            help(
                "player.set_down",
                "(down)",
                "true shows the others in a game together that this player has fallen, false that he is up again.",
            ),
        ],
    ),
    (
        "A monster or thing in the running game",
        &[
            help("ent.kind", "", "What it is, for example \"beast_gunbot\"."),
            help("ent.pos", "", "Where it is."),
            help("ent.ori", "", "Where it looks, in degrees."),
            help("ent.hp", "", "Its health. nil for things without health."),
            help(
                "ent.hp_max",
                "",
                "Its starting health, or nil if unknown. Its health can rise above this number.",
            ),
            help("ent.alive", "", "false once it is dead or gone."),
            help("ent.id", "", "Its number in the running game."),
            help(
                "ent.vel",
                "",
                "How fast it moves, in units a second. nil where nobody knows.",
            ),
            help(
                "ent.awake",
                "",
                "false as long as a monster has not noticed anybody. nil for everything that is no monster.",
            ),
            help(
                "ent.peer",
                "",
                "In a game together the number of this player. nil for everything that is no player.",
            ),
            help(
                "ent:hurt",
                "(amount, source)",
                "A hit, with armour and difficulty as always. In a game together only the host can do this.",
            ),
            help(
                "ent:kill",
                "(source)",
                "Kills a monster or the player. In a game together only the host can do this.",
            ),
            help(
                "ent:push",
                "(speed)",
                "Gives it a push, in units a second. Heavy things move less.",
            ),
            help(
                "ent:set_hp",
                "(health)",
                "Changes its health. It has to be above 0 and never gets above the full health of its kind.",
            ),
            help(
                "ent:set_pos",
                "(place)",
                "Moves it. Good for monsters. A door moved like this looks as if it stayed.",
            ),
        ],
    ),
    (
        "On the screen",
        &[
            help(
                "ui.aspect",
                "()",
                "The picture width divided by its height, or nil if either is missing or zero.",
            ),
            help(
                "ui.message",
                "(words)",
                "A line at the top left for two seconds, at most 128 letters.",
            ),
            help(
                "ui.text",
                "(x, y, words, options)",
                "Writes on the screen, only in ui_draw. x and y go from 0 to 1. Options: size, color, align.",
            ),
            help(
                "ui.rect",
                "(x, y, w, h, color)",
                "A filled box, only in ui_draw. The colour is 0xRRGGBBAA, the last two digits say how solid it is.",
            ),
            help(
                "ui.image",
                "(file, x, y, w, h)",
                "A PNG picture of the mod, only in ui_draw.",
            ),
            help(
                "ui.project",
                "(place)",
                "Where a place of the map is on the screen, as x and y for ui.text. Only in ui_draw, nil behind the player.",
            ),
        ],
    ),
    (
        "Game",
        &[
            help("game.time", "()", "Seconds since the map started."),
            help(
                "game.skill",
                "()",
                "The difficulty: its name in small letters, then its number.",
            ),
            help("game.build", "()", "The number of the game version."),
            help(
                "game.steps",
                "()",
                "The steps of this run so far, 60 for each second. nil outside a run.",
            ),
            help(
                "game.practice",
                "()",
                "Marks this run as practice, so it does not count for a record.",
            ),
            help(
                "ghost.race",
                "(limit, mode)",
                "Records this run and gives the length of the old one in steps, 0 for the first. Call it in map_start. limit is the most steps to keep, mode is \"last\" or \"best\".",
            ),
            help(
                "ghost.pose",
                "(step)",
                "Where the old run was at this step, and which way it looked. Without a step it is the current one.",
            ),
            help(
                "ghost.status",
                "()",
                "How the recording is going, for example \"recording\", \"saved\" or \"off\".",
            ),
        ],
    ),
    (
        "Values that stay",
        &[
            help(
                "store.get",
                "(name)",
                "A value that was kept, or nil. It is still there on the next map and in a saved game.",
            ),
            help(
                "store.set",
                "(name, value)",
                "Keeps a number, a text, true or false, or a flat list.",
            ),
            help("store.del", "(name)", "Forgets a value."),
            help(
                "assets.read_text",
                "(file)",
                "Reads a text file of the mod, or gives nil and the reason.",
            ),
        ],
    ),
    (
        "The log",
        &[
            help(
                "log.info",
                "(...)",
                "Writes into the log of the run, below this window.",
            ),
            help("log.warn", "(...)", "The same, as a warning."),
            help("print", "(...)", "The same as log.info."),
        ],
    ),
    (
        "Playing together",
        &[
            help(
                "net.state",
                "()",
                "\"none\", \"hosting\", \"joining\" or \"joined\".",
            ),
            help("net.is_host", "()", "true for the one who opened the game."),
            help("net.self", "()", "The number of this player, or nil."),
            help(
                "net.peers",
                "()",
                "All players, each with id, name and ping.",
            ),
            help(
                "net.request_host",
                "()",
                "Asks the player whether he wants to open a game.",
            ),
            help(
                "net.define",
                "(name, fields, options)",
                "Names a message and what is in it. Do this once, at the start of the script.",
            ),
            help(
                "net.send",
                "(to, name, values)",
                "Sends a message to one player, \"all\" or \"host\".",
            ),
            help(
                "net.on",
                "(name, function)",
                "Runs the function when the message arrives.",
            ),
            help("net.kick", "(peer)", "Sends a player away. Host only."),
        ],
    ),
];

pub fn of(name: &str) -> Option<&'static Help> {
    let (on, last) = match name.rfind(['.', ':']) {
        Some(0) => ("?", &name[1..]),
        Some(at) => (&name[..at], &name[at + 1..]),
        None => ("", name),
    };
    let known = |on: &str| {
        let own = [
            "world", "player", "game", "ghost", "ui", "store", "assets", "log", "net",
        ];
        own.contains(&on) || on == "map"
    };
    let all = GROUPS.iter().flat_map(|g| g.1);
    let mut close = all.filter(|h| {
        let (head, tail) = h
            .name
            .rfind(['.', ':'])
            .map_or(("", h.name), |at| (&h.name[..at], &h.name[at + 1..]));
        tail == last
            && (head == on || !known(on) && !on.is_empty() && !known(head) && !head.is_empty())
    });
    close.next()
}

pub fn event(name: &str) -> Option<&'static Help> {
    let bare = |h: &&Help| h.name.trim_matches('"') == name && h.name.starts_with('"');
    GROUPS[1].1.iter().find(bare)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::code::host::Checker;

    #[test]
    fn every_function_of_nextural_has_its_words() {
        let checker = Checker::new().unwrap();
        for on in [
            "world", "player", "game", "ghost", "ui", "store", "assets", "log", "net",
        ] {
            checker.put("main", Some(&format!("{on}.\n")));
            for offer in checker.complete("main", (0, on.len() + 1)) {
                let name = format!("{on}.{}", offer.label);
                assert!(of(&name).is_some(), "{name}");
            }
        }
        checker.put(
            "main",
            Some("local me = player.get()\nif me then me. end\n"),
        );
        for offer in checker.complete("main", (1, 14)) {
            let name = format!("me.{}", offer.label);
            assert!(of(&name).is_some(), "{name}");
        }
    }

    #[test]
    fn a_name_finds_its_own_words() {
        assert_eq!(of("ui.message").unwrap().name, "ui.message");
        assert_eq!(of("gate:open").unwrap().name, "thing:open");
        assert_eq!(of("me.hp").unwrap().name, "ent.hp");
        assert_eq!(event("map_start").unwrap().shape, "(map, from_save)");
        assert_eq!(event("pickup_taken").unwrap().shape, "(player, kind, pos)");
        assert_eq!(of("on").unwrap().name, "on");
        assert!(of("ui.hp").is_none() && of("open").is_none());
        assert!(event("tick").is_some() && event("damage").is_some() && event("hit").is_none());
    }
}
