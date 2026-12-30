use super::rows::{note, row, word};
use nxmap::Place;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
pub enum Class {
    Block,
    Room,
    Trigger,
    Light,
    Item,
    Enemy,
    Door,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Group {
    Ends,
    Enemies,
    Weapons,
    Pickups,
    Switches,
    Boxes,
    Sounds,
    Scenery,
    Furniture,
}

pub const GROUPS: [(Group, &str); 8] = [
    (Group::Enemies, "Enemies"),
    (Group::Weapons, "Weapons"),
    (Group::Pickups, "Pick-ups"),
    (Group::Switches, "Switches"),
    (Group::Boxes, "Boxes"),
    (Group::Sounds, "Sounds, effects"),
    (Group::Scenery, "Scenery"),
    (Group::Furniture, "Furniture"),
];

#[derive(Debug, PartialEq)]
pub struct Kind {
    pub list: &'static str,
    pub kind: &'static str,
    pub name: &'static str,
    pub group: Group,
    pub says: &'static str,
}

macro_rules! kinds {
    ($($group:ident $list:ident { $($kind:ident $name:literal $says:literal;)* })*) => {
        pub const KINDS: &[Kind] = &[$($(Kind {
            list: stringify!($list),
            kind: stringify!($kind),
            name: $name,
            group: Group::$group,
            says: $says,
        }),*),*];
    };
}

kinds! {
    Ends start { start "Player start" "Where the player begins. A map has one."; }
    Ends exit { exit "Exit" "The button that ends the map. A map has one."; }
    Enemies actors {
        beast_gunbot "Gunbot" "Robot with a gun";
        beast_sawbot "Sawbot" "Robot with a saw";
        beast_minibloop "Minibloop" "Small bloop";
        beast_brute "Brute" "Brute";
        beast_minibrute "Small brute" "Small brute";
        beast_greenbrute "Green brute" "Green brute";
        beast_shotbrute "Shotgun brute" "Brute with a shotgun";
        beast_launchbrute "Grenade brute" "Brute with a grenade launcher";
        beast_flamebrute "Flame brute" "Brute with a flame thrower";
        beast_fembrute "Fembrute" "Female brute";
        beast_femmach "Femmach" "Female brute with a machine gun";
        beast_femshot "Femshot" "Female brute with a shotgun";
        beast_femlaunch "Femlaunch" "Female brute with a grenade launcher";
        beast_femrocket "Femrocket" "Female brute with rockets";
        beast_femhoming "Femhoming" "Female brute with homing rockets";
        beast_femflame "Femflame" "Female brute with a flame thrower";
        beast_feminvis "Feminvis" "Female brute nobody sees";
        beast_hollow "Hollow" "Gets up again until its body is destroyed";
        beast_bloop "Bloop" "Bloop";
        beast_largebloop "Large bloop" "Large bloop, a boss";
        beast_jumpbrute "Jumpbrute" "Brute that jumps";
        beast_jumpbrutemach "Jump gunner" "Jumping brute with a machine gun";
        beast_jumpbruteshot "Jump shotgun" "Jumping brute with a shotgun";
        beast_jumpbrutelaunch "Jump grenadier" "Jumping brute with a grenade launcher";
        beast_jumpbruteflame "Jump flamer" "Jumping brute with a flame thrower";
        beast_jumpbruteinvis "Unseen jumper" "Jumping brute nobody sees";
        beast_skull "Skull" "Skull that flies";
        beast_floater "Floater" "Flies";
        beast_orbbot "Orbbot" "Robot that flies";
        beast_invader "Invader" "Flies";
        beast_bat "Bat" "Flies";
        beast_wasp "Wasp" "Flies";
        beast_waspbrute "Waspbrute" "Brute with wings";
        beast_waspnest "Wasp nest" "Wasp nest";
        beast_rocketbot "Rocketbot" "Robot with rockets";
        beast_launchbot "Launchbot" "Robot with a grenade launcher";
        beast_flamebot "Flamebot" "Robot with a flame thrower";
        beast_plasmbot "Plasmabot" "Robot with a plasma gun";
        beast_turret "Turret" "Stands on the floor";
        beast_ceilturret "Ceiling turret" "Hangs from the ceiling";
        beast_lizard "Lizard" "Lizard";
        beast_lizardred "Red lizard" "Red lizard";
        beast_dino "Dinosaur" "Dinosaur";
        beast_dinoblue "Blue dinosaur" "Blue dinosaur";
        beast_dinoshade "Shadow dinosaur" "Shadow dinosaur";
        beast_dinosmall "Small dinosaur" "Small dinosaur";
        beast_spiderclimb "Climbing spider" "Climbs walls";
        beast_spiderbomb "Bomb spider" "Fast spider";
        beast_spiderfall "Falling spider" "Spider";
        beast_splaser "Laser spider" "Spider with a laser";
        beast_insect "Insect" "Insect";
        beast_biginsect "Big insect" "Big insect";
        beast_creep "Creep" "Creep";
        beast_creepsmall "Small creep" "Small creep";
        beast_creepboss "Creep boss" "A boss";
        beast_rocketslug "Rocket slug" "Slug with rockets";
        beast_rocketslug_small "Small slug" "Small slug with rockets";
        beast_globule "Globule" "Globule";
        beast_monsthand "Right hand" "Hand of a monster";
        beast_monsthandleft "Left hand" "Hand of a monster";
        beast_bigeye "Big eye" "Big eye";
        beast_smalleye "Small eye" "Small eye";
        beast_brainsucker "Brainsucker" "Brainsucker";
        beast_brainsuckinv "Unseen sucker" "Brainsucker nobody sees";
        beast_brainsuckerboss "Sucker boss" "Large brainsucker, a boss";
        beast_brainprime "Prime brain" "A boss";
        beast_unclimb "Undead climber" "Undead that climbs";
        beast_undead "Undead" "Undead";
        beast_zombiecow "Zombie cow" "Zombie cow";
        beast_hunter "Hunter" "A boss";
        beast_frogboss "Frog" "A boss";
        beast_fishy "Shark" "For water";
        beast_jelly "Jellyfish" "For water";
        beast_deepmine "Sea mine" "For water";
        beast_waterbeast "Water beast" "For water";
        tripmine "Trip mine" "A mine on the wall that somebody has set";
        jumpnode "Jump node" "Where a jumping enemy can land";
        jumpnode_autolink "Jump node on a lift" "Follows the mover underneath it";
    }
    Weapons actors {
        gun_pistol "Pistol" "Pistol";
        gun_shotgun "Shotgun" "Shotgun";
        gun_subgun "Submachine gun" "Submachine gun";
        gun_launcher "Launcher" "Grenade launcher";
        gun_remote "Dynamite gun" "Dynamite that goes off from afar";
        gun_flame "Flame thrower" "Flame thrower";
        gun_bloop "Bloop gun" "Bloop gun";
        gun_railgun "Rail gun" "Rail gun";
        gun_tool "Tool" "The tool one hits with";
        ammo_pistol "Pistol rounds" "For the pistol";
        ammo_shell "Shells" "For the shotgun";
        ammo_shell3 "Three shells" "For the shotgun";
        ammo_mach "Rounds" "For the submachine gun";
        ammo_grenadebox "Grenades" "Box of grenades for the launcher";
        ammo_grenade "Few grenades" "For the launcher";
        ammo_grenade3 "One grenade" "For the launcher";
        ammo_remote "Dynamite" "Dynamite";
        ammo_flame "Gasoline" "For the flame thrower";
        ammo_bloop "Bloop charge" "For the bloop gun";
        ammo_snipe "Rail rounds" "For the rail gun";
        ammo_tripmine "Mines" "Trip mines to take along";
        ammo_box "Mixed box" "Some of everything";
    }
    Pickups actors {
        food_soda "Soda" "A little health";
        food_sixpack "Six-pack" "Six sodas for health";
        food_burger "Burger" "Restores health";
        item_healthkit "First-aid kit" "Carry it to restore health later";
        item_chocbar "Chocolate" "A chocolate bar for health";
        candy "Candy" "A little health";
        item_heart "Heart" "More health";
        armor_low "Light armour" "Light armour";
        armor_med "Armour" "Medium armour";
        armor_high "Heavy armour" "Heavy armour";
        armorbonus "Armour bonus" "A little armour";
        item_redkey "Red key" "For doors with a red lock";
        item_greenkey "Green key" "For doors with a green lock";
        item_bluekey "Blue key" "For doors with a blue lock";
        item_scuba "Diving gear" "To breathe under water";
        item_boot "Boots" "Lava does not hurt with them";
        item_nightvision "Night vision" "To see in the dark";
        powerup_damage "Damage" "More damage for a while";
        powerup_sphere "Sphere" "Power-up";
        powerup_bucket "Bucket" "Power-up";
    }
    Switches actors {
        switch_1 "Lever" "A box with a lever";
        switch_3 "Clear lever" "A large lever, easy to see";
        switch_6 "Valve wheel" "A wheel to turn";
        switch_8 "Push button" "A button to push";
        switch_7 "Hidden switch" "A small dark box, easy to miss";
        xgen "Generator" "Destroy it, and force fields that nothing else switches go off";
        wgen "Small generator" "Sets something off when it is destroyed";
        timed_trig "Timer" "Waits, and then sets something off";
        toastcounter "All dead" "Sets something off when every enemy that is connected to it is dead";
        trigcounter "Counter" "Sets something off when everything that is connected to it has gone off";
    }
    Boxes triggers {
        trig "Trigger box" "Sets something off when the player walks in, once";
        trig_multi "Trigger, again" "Sets something off each time the player walks in";
        secret "Secret" "Counts as a secret when the player finds it";
        telezone "Teleport box" "Takes the player to an arrival box";
        zone "Arrival box" "Where a teleport ends";
        topwater "Water" "Water with a surface at the top of the box";
        topfogwater "Murky water" "Water nobody sees through";
        water "Water, no top" "Water without a surface";
        lava "Lava" "Hurts, 26 health a second";
        nuke "Toxic pool" "Hurts, 26 health a second";
        antilight "Dark box" "Dark until something sets it off";
        ambientsound "Sound box" "Plays a sound inside the box";
        nosoundzone "Quiet box" "No background sound inside the box";
        nograv "No gravity" "The player floats";
        rain "Rain" "Rain";
        makething "Giver" "A thing appears here when something sets it off";
        lowammozone "Help box" "Helps a player who is short of ammunition";
        alertmonst "Alarm box" "Wakes the enemies in the box when something sets it off";
    }
    Sounds actors {
        trigsound "Sound" "Plays once when something sets it off";
        ambient "Steady sound" "Plays all the time";
        setbgm "Music" "Changes the music when something sets it off";
        trigexplo "Explosion" "When something sets it off";
        trigquake "Earthquake" "When something sets it off";
        smokegen "Smoke" "A column of grey smoke";
        fountsmoke "Creeping smoke" "White smoke over the floor";
        sparker "Sparks" "Sparks from a broken wire";
        torchfire "Flame" "A flame without a stand";
        torchfirebig "Large flame" "A large flame without a stand";
        firegen "Jet of flame" "It hurts";
        bubblegen "Bubbles" "For under water";
        waterfall "Spray" "For the foot of a waterfall";
        fakeflare "Star of light" "A small yellow star";
        coil "Electric coil" "A tall coil with an arc";
        spec_darkfog "Black fog" "Fills the distance with black";
    }
    Scenery actors {
        crate "Crate" "Breaks";
        hardcrate "Hard crate" "Breaks after more hits";
        emptycrate "Empty crate" "Breaks";
        trashcrate "Trash crate" "Breaks";
        explocrate "Exploding crate" "Blows up when shot";
        explobarrel "Barrel, explodes" "Blows up when shot";
        firebarrel "Burning barrel" "Burning barrel";
        oil "Oil drum" "Breaks";
        trashbag "Trash bag" "Breaks";
        vending "Vending 1" "Vending machine";
        vending2 "Vending 2" "Vending machine";
        vending3 "Vending 3" "Vending machine";
        vending_ammo "Vending, ammo" "Vending machine for ammunition";
        vent "Air duct" "Air duct";
        ventrust "Rusty duct" "Air duct, rusty";
        officechair "Office chair" "Office chair";
        brainjar "Brain in a jar" "Brain in a jar";
        statue "Statue" "Statue";
        decocam "Camera" "Camera below a mount";
        cadaver "Dead body" "Dead body";
        plant "Fern" "For sand or rock";
        smallpalm "Small palm" "Small palm";
        tallpalm "Tall palm" "Tall palm";
        beachball "Beach ball" "Beach ball";
        crategen "Crate maker" "Drops one crate after another";
    }
    Furniture props {
        crate "Fixed crate" "Holds, whatever hits it";
        barrel "Fixed barrel" "Holds, whatever hits it";
        table "Table" "Table";
        bench "Bench" "Bench";
        shelf "Shelf" "Shelf";
        couch "Couch" "Couch";
        console "Console" "Control desk with a screen";
        rail "Rail" "Rail";
        pipe "Pipe" "Pipe";
        beam "Beam" "Beam";
        lamp "Standing lamp" "Shines, but add a light beside it";
    }
}

const OTHERS: [(&str, &str); 38] = [
    ("closedoor", "Door"),
    ("fastdoor", "Fast door"),
    ("keepdoor", "Door that stays open"),
    ("usedoor", "Door with a handle"),
    ("usedoorstay", "Door with a handle"),
    ("swingdoor", "Swing door"),
    ("wooddoor", "Wooden door"),
    ("rotdoor", "Swing door"),
    ("keydoor_red", "Red door"),
    ("keydoor_green", "Green door"),
    ("keydoor_blue", "Blue door"),
    ("energydoor", "Force field"),
    ("destpathvator_trig", "Gate"),
    ("vator", "Lift"),
    ("vator_backforth", "Lift, to and fro"),
    ("pathvator", "Moving piece"),
    ("pathvator_backforth", "Moving piece"),
    ("rotate", "Turning piece"),
    ("conveyor", "Conveyor"),
    ("airplank", "Floating plank"),
    ("waterplank", "Plank"),
    ("boxmover", "Air shaft"),
    ("teleport", "Teleport pad"),
    ("glass", "Glass"),
    ("hardglass", "Hard glass"),
    ("maskmover", "Fence"),
    ("maskdeco", "Weak fence"),
    ("harddeco", "Fixed piece"),
    ("deco", "Breakable piece"),
    ("decorock", "Breakable rock"),
    ("explowall", "Weak wall"),
    ("fakemover", "False wall"),
    ("addmover", "Glow"),
    ("camview", "Camera screen"),
    ("telezone_player", "Teleport box"),
    ("jumppad", "Plate"),
    ("numpad", "Number pad"),
    ("hollowgen", "Hollow maker"),
];

pub const LEVELS: [(&str, i64); 7] = [
    ("Visitor", 1),
    ("Pushover", 2),
    ("Warrior", 4),
    ("Dominator", 8),
    ("Subjugator", 16),
    ("Maxed", 32),
    ("Not That Maxed", 128),
];
pub const EVERY_LEVEL: i64 = 191;

pub fn hostile(row: &Value) -> bool {
    use super::fields::number;
    number(row.pointer("/set/value")) != Some(-9.0)
        && !matches!(
            number(row.pointer("/set/exarg")).map(|v| v as i64),
            Some(10 | 50)
        )
}

pub fn skill(row: &Value) -> i64 {
    let mask = super::fields::number(row.pointer("/set/skill"))
        .map(|n| n as i64)
        .or_else(|| row["skill"].as_i64())
        .unwrap_or(255);
    if row["wait"] == "asleep" {
        mask & !(128 | 4096)
    } else {
        mask
    }
}

pub fn level_words(skill: i64) -> String {
    let on = LEVELS.map(|(_, bit)| skill & bit != 0);
    let count = on.iter().filter(|on| **on).count();
    let name = |i: usize| LEVELS[i].0;
    let (first, last) = (on.iter().position(|v| *v), on.iter().rposition(|v| *v));
    match (first, last) {
        _ if count == LEVELS.len() => "all".into(),
        (Some(a), Some(b)) if a == b => format!("only {}", name(a)),
        (Some(a), Some(6)) if count == 7 - a => format!("{} up", name(a)),
        (Some(0), Some(b)) if count == b + 1 => format!("up to {}", name(b)),
        (Some(_), _) => format!("{count} of {}", LEVELS.len()),
        _ => "never".into(),
    }
}

pub fn from_level(level: usize) -> i64 {
    let gone: i64 = LEVELS.iter().take(level).map(|l| l.1).sum();
    if level == 0 { 255 } else { 255 - gone }
}

pub fn with_level(skill: i64, level: usize, on: bool) -> i64 {
    let bit = LEVELS[level].1;
    let next = if on { skill | bit } else { skill & !bit };
    if next & EVERY_LEVEL == EVERY_LEVEL {
        next | 255
    } else {
        next
    }
}

pub fn of(list: &str, kind: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.kind == kind && k.list == list)
}

const SOLID: [&str; 11] = [
    "glass",
    "hardglass",
    "maskmover",
    "maskdeco",
    "harddeco",
    "deco",
    "decorock",
    "explowall",
    "fakemover",
    "addmover",
    "waterplank",
];

pub fn class(place: &Place, row: &Value) -> Class {
    match place.list {
        "rooms" | "pits" | "tunnels" | "corridors" => Class::Room,
        "movers" if SOLID.contains(&word(row, "kind")) => Class::Block,
        "doors" | "windows" | "movers" | "exit" => Class::Door,
        "lights" => Class::Light,
        "triggers" => Class::Trigger,
        "start" => Class::Item,
        "actors" => {
            let kind = word(row, "kind");
            let is = |heads: &[&str]| heads.iter().any(|h| kind.starts_with(h));
            if is(&["beast_", "tripmine"]) {
                Class::Enemy
            } else if is(&[
                "gun_", "ammo_", "food_", "armor", "item_", "powerup_", "candy",
            ]) {
                Class::Item
            } else if is(&["switch_", "numpad", "xgen", "wgen"]) {
                Class::Door
            } else if is(&[
                "trig", "timed", "toast", "ambient", "setbgm", "spec_", "jumpnode",
            ]) {
                Class::Trigger
            } else {
                Class::Block
            }
        }
        _ => Class::Block,
    }
}

pub fn family(kind: &Kind) -> &'static str {
    let says = |words: &[&str]| words.iter().any(|w| kind.says.contains(w));
    match kind.group {
        Group::Enemies if says(&["boss"]) => "Bosses",
        Group::Enemies if says(&["water"]) => "In water",
        Group::Enemies if says(&["lies", "wings"]) => "Flying",
        Group::Enemies => "On the ground",
        _ => "",
    }
}

pub fn kind_words(list: &str, kind: &str) -> String {
    if let Some(known) = of(list, kind) {
        return known.name.into();
    }
    if let Some((_, words)) = OTHERS.iter().find(|w| w.0 == kind) {
        return (*words).into();
    }
    let heads = ["beast_", "gun_", "ammo_", "food_", "armor_", "item_"];
    let plain = heads
        .iter()
        .find_map(|h| kind.strip_prefix(h))
        .unwrap_or(kind);
    let plain = plain.replace('_', " ");
    let mut letters = plain.chars();
    letters
        .next()
        .map_or(String::new(), |c| c.to_uppercase().chain(letters).collect())
}

pub fn emits(row: &Value) -> bool {
    if row["glow"] == "off" || row["glow_power"].as_f64() == Some(0.) {
        return false;
    }
    let glow = &row["set"]["glow"];
    row["glow"] == "on"
        || !row["glow_color"].is_null()
        || glow == true
        || glow.as_f64().is_some_and(|n| n > 0.)
        || glow
            .as_str()
            .is_some_and(|s| matches!(s, "true" | "on") || s.parse::<f32>().is_ok_and(|n| n > 0.))
        || nxmap::objects::infer(word(row, "kind")).is_some()
        || nxmap::objects::infer(word(row, "texture")).is_some()
}

pub fn given_name<'a>(place: &Place, row: &'a Value) -> Option<&'a str> {
    let noted = note(row, "name").and_then(Value::as_str);
    let own = matches!(place.list, "rooms" | "movers").then(|| word(row, "name"));
    noted.into_iter().chain(own).find(|name| !name.is_empty())
}

fn base(place: &Place, row: &Value) -> (String, bool) {
    if let Some(name) = given_name(place, row) {
        return (name.into(), true);
    }
    let named = |words: &str| (words.to_owned(), false);
    match place.list {
        "plan" => ("Map".into(), true),
        "start" => ("Player start".into(), true),
        "exit" => ("Exit".into(), true),
        "doors" | "windows" | "corridors" => {
            let what = match place.list {
                "doors" => "Door",
                "windows" if word(row, "glass") == "none" && row["sill"] == 0 => "Balcony",
                "windows" => "Window",
                _ => "Opening",
            };
            named(&format!("{what} to {}", word(row, "to")))
        }
        "trims" => named(&format!("Trim in {}", word(row, "room"))),
        "actors" | "triggers" | "props" | "movers" => {
            named(&kind_words(place.list, word(row, "kind")))
        }
        list => named(&kind_words(list, list.strip_suffix('s').unwrap_or(list))),
    }
}

pub fn is_helper(row: &Value) -> bool {
    note(row, "link").is_some()
}

pub fn titles(plan: &Value, all: &[Place]) -> HashMap<Place, String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut out = HashMap::with_capacity(all.len());
    for place in all {
        let Some(row) = row(plan, place).filter(|r| !is_helper(r)) else {
            continue;
        };
        let (words, own) = base(place, row);
        let count = seen.entry(words.clone()).or_insert(0);
        *count += 1;
        let words = if own || *count == 1 {
            words
        } else {
            format!("{words} {count}")
        };
        out.insert(*place, words);
    }
    out
}

pub fn title(plan: &Value, place: &Place) -> String {
    let whole = Place {
        part: None,
        ..*place
    };
    if let Some(words) = titles(plan, &super::rows::places(plan)).remove(&whole) {
        return words;
    }
    other_title(plan, &whole)
}

pub fn other_title(plan: &Value, whole: &Place) -> String {
    match (row(plan, whole), whole.index) {
        (Some(row), Some(i)) if i > 0 => format!("{} {}", base(whole, row).0, i + 1),
        (Some(row), _) => base(whole, row).0,
        _ => whole.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn things_have_names_a_player_understands() {
        let plan = json!({
            "start": {"at": [0, 0, 0]},
            "rooms": [{"name": "valves"}],
            "doors": [{"from": "valves", "to": "foot"}],
            "blocks": [{}, {}],
            "stairs": [{}],
            "actors": [{"kind": "beast_gunbot"}, {"kind": "item_healthkit"}, {"kind": "beast_gunbot"}, {"kind": "beast_gunbot", "editor": {"name": "Boss"}}],
            "movers": [{"kind": "vator"}, {"kind": "vator", "name": "lift_a"}],
            "surfaces": [{}, {}]
        });
        let title = |words: &str| words.parse().map(|p| title(&plan, &p)).unwrap_or_default();
        let want = [
            ("start", "Player start"),
            ("rooms[0]", "valves"),
            ("doors[0]", "Door to foot"),
            ("blocks[1]", "Block 2"),
            ("stairs[0]", "Stair"),
            ("actors[0]", "Gunbot"),
            ("actors[1]", "First-aid kit"),
            ("actors[2]", "Gunbot 2"),
            ("actors[3]", "Boss"),
            ("movers[0]", "Lift"),
            ("movers[1]", "lift_a"),
            ("movers[0].parts.blocks[3]", "Lift"),
            ("surfaces[1]", "Surface 2"),
        ];
        for (place, words) in want {
            assert_eq!(title(place), words, "{place}");
        }
    }

    #[test]
    fn everything_in_the_list_can_be_built() {
        let mut plan = json!({
            "start": {"at": [0, 0, 0]},
            "exit": {"at": [0, 0, -400], "angle": 180},
            "rooms": [{"name": "a", "min": [-512, 0, -512], "max": [512, 384, 512]}]
        });
        for kind in KINDS.iter().filter(|k| k.group != Group::Ends) {
            let mut row = json!({"kind": kind.kind});
            if kind.list == "triggers" {
                (row["min"], row["max"]) = (json!([0, 0, 0]), json!([64, 64, 64]));
            } else {
                let deep = if kind.list == "props" { 300 } else { -400 };
                row["at"] = json!([0, 0, deep]);
                row["angle"] = json!(180);
            }
            assert!(super::super::rows::add(&mut plan, kind.list, row).is_some());
        }
        let found = nxmap::geometry(&plan);
        assert!(found.problems.is_empty(), "{:?}", found.problems);
        let mut names: Vec<_> = KINDS.iter().map(|k| k.name).collect();
        names.sort_unstable();
        let count = names.len();
        names.dedup();
        assert_eq!(names.len(), count, "two kinds have the same name");
    }

    #[test]
    fn difficulties_have_words() {
        let all = [
            (255, "all"),
            (1279, "all"),
            (252, "Warrior up"),
            (3, "up to Pushover"),
            (8, "only Dominator"),
            (5, "2 of 7"),
            (0, "never"),
        ];
        for (skill, words) in all {
            assert_eq!(level_words(skill), words);
        }
        assert_eq!([0, 2, 3, 4].map(from_level), [255, 252, 248, 240]);
        assert_eq!(with_level(255, 0, false), 254);
        assert_eq!(with_level(190, 0, true), 255);
        assert_eq!(with_level(1279, 0, false), 1278);
    }
}
