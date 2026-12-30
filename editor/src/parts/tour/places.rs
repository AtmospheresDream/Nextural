use super::show;
use crate::desk::{Desk, Kind};
use crate::paint::{Area, area};
use crate::parts::toolbox;
use crate::ui::Ui;

pub type Hop = (&'static str, &'static str);

pub struct Way {
    pub key: &'static str,
    pub window: &'static [Hop],
    pub classic: &'static [Hop],
}

pub const HERE: &str = "here";
const SEEN: f32 = 10.0;
pub const FURTHER: &str = "It is in this list, but out of sight now. Turn the mouse wheel over the list until you see it.";

pub const OLD: [(&str, &str); 3] = [
    ("walk.tools", "The tools"),
    ("walk.values", "Selected"),
    ("walk.maps", "All your maps"),
];

pub const FINDS: [(&str, &str); 20] = [
    ("A room", "find.room"),
    ("One wall of a room", "find.wall"),
    ("A door or a window between two rooms", "find.door"),
    ("Blocks, pillars, stairs and lifts", "find.blocks"),
    ("Enemies, the monsters", "find.enemies"),
    ("Weapons and ammunition", "find.weapons"),
    ("Food, armour and keys", "find.food"),
    ("Player start and exit", "find.start"),
    ("Lights and lamps", "find.light"),
    ("The light of the whole map", "find.base"),
    ("Textures for walls and floors", "find.texture"),
    ("A door that waits for something", "find.connect"),
    ("The size, the colour or the name of a thing", "find.values"),
    ("Take something back", "find.undo"),
    ("My other maps", "find.maps"),
    ("A new map", "find.new-map"),
    ("What is wrong with my map", "find.faults"),
    ("Hide the names, the lamps or the walls", "find.shown"),
    ("Play my map", "find.play"),
    ("A file for a friend", "zip"),
];

const SHUT: Hop = (
    "menu.view",
    "The Toolbox is closed. Open View and click Toolbox.",
);
const OPENS: Hop = ("popup.view.toolbox", "Click Toolbox.");
const BEHIND: Hop = (
    "toolbox.tab",
    "Click the Toolbox tab to bring it to the front.",
);
const BEHIND_VALUES: Hop = (
    "properties.front",
    "Click the Properties tab to bring it to the front.",
);
const BEHIND_MAPS: Hop = (
    "explorer.tab",
    "Click the Explorer tab to bring Map Explorer to the front.",
);
const LOOK: Hop = ("toolbox", FURTHER);
const FULL: Hop = (
    "toolbox.clear",
    "The Toolbox only shows your search results. Click this cross to clear the search.",
);
const NO_VALUES: Hop = (
    "menu.view",
    "Properties is closed. Open View and click Properties.",
);
const OPENS_VALUES: Hop = ("popup.view.properties", "Click Properties.");
const PAGE: Hop = ("column.selected", "Click Selected to see the settings.");
const PLAN: Hop = (
    "tab.split",
    "Click Split to see the plan beside the 3D view.",
);
const POINTER: Hop = (
    "toolbox.build",
    "Click Build in the Toolbox to find Pointer.",
);
const THING: Hop = (
    "tool.thing",
    "Click Thing to see what you can put on the map.",
);
const ALL: [Hop; 2] = [
    (
        "shelf.kind",
        "You're looking at one group. Click here to see the others.",
    ),
    ("popup.everything", "Click Everything."),
];
const TO_WEAPONS: [Hop; 2] = [
    (
        "shelf.kind",
        "This list has groups, and one of them is Weapons. Click here to see the groups.",
    ),
    ("popup.weapons", "Click Weapons."),
];
const TO_ENEMIES: [Hop; 2] = [
    (
        "shelf.kind",
        "Monsters are a group in the same list, and it is called Enemies. Click here to see the groups.",
    ),
    ("popup.enemies", "Click Enemies."),
];

macro_rules! here {
    ($key:literal $says:literal) => {
        Way {
            key: $key,
            window: &[PLAN, (HERE, $says)],
            classic: &[(HERE, $says)],
        }
    };
}

const OPEN_RULES: &[Hop] = &[
    (
        "menu.view",
        "Click View. A rule says when something happens and what to do. You can also select a Brute and click When this dies in Properties.",
    ),
    (
        "popup.view.rules",
        "Click Rules to see the sentences beside your map.",
    ),
];
const ADD_RULE: &[Hop] = &[
    ("menu.view", "Click View and choose Rules."),
    (
        "popup.view.rules",
        "Click Rules to see the sentences beside your map.",
    ),
    (
        "rules.new",
        "Click New rule. It starts with a message when the map starts.",
    ),
    (
        "question.add-rule",
        "Click Add rule. This sets up co-op even if you play alone. The host runs the rule once for everyone.",
    ),
];
const CHANGE_WORDS: &[Hop] = &[
    ("menu.view", "Click View and choose Rules."),
    (
        "popup.view.rules",
        "Click Rules to see the sentences beside your map.",
    ),
    (
        "rules.last-message",
        "Click Run!, press Ctrl+A and type Find the door. Press Enter to keep your message.",
    ),
];

pub const WAYS: &[Way] = &[
    Way {
        key: "rules.open",
        window: OPEN_RULES,
        classic: OPEN_RULES,
    },
    Way {
        key: "rules.add",
        window: ADD_RULE,
        classic: ADD_RULE,
    },
    Way {
        key: "rules.words",
        window: CHANGE_WORDS,
        classic: CHANGE_WORDS,
    },
    Way {
        key: "walk.tools",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            (
                "toolbox",
                "Welcome. Let's look round before you build your first map. This is the Toolbox. You'll find everything from rooms and lamps to monsters and weapons here.",
            ),
        ],
        classic: &[(
            "tool",
            "Welcome. Let's look round before you build your first map. These are your tools. Use them to draw rooms and doors, hang lamps or put monsters and weapons on the map.",
        )],
    },
    Way {
        key: "walk.map",
        window: &[
            PLAN,
            (
                "top",
                "Here's your empty map from above. Turn the mouse wheel to zoom. Hold the wheel down and drag to move the plan. Give it a go.",
            ),
        ],
        classic: &[(
            "top",
            "Here's your empty map from above. Turn the mouse wheel to zoom. Hold the wheel down and drag to move the plan. Give it a go.",
        )],
    },
    Way {
        key: "walk.values",
        window: &[
            NO_VALUES,
            OPENS_VALUES,
            BEHIND_VALUES,
            (
                "properties",
                "Click something on the map to see its settings here. A lamp has a colour and brightness, for example. Click a row for an explanation in the box below.",
            ),
        ],
        classic: &[
            PAGE,
            (
                "column.selected+column.values",
                "Click something on the map to see its settings here. This is where you can change a lamp's colour or brightness, for example.",
            ),
        ],
    },
    Way {
        key: "walk.maps",
        window: &[
            (
                "menu.view",
                "Map Explorer is closed. Open View and click Map Explorer.",
            ),
            ("popup.view.explorer", "Click Map Explorer."),
            BEHIND_MAPS,
            (
                "explorer",
                "Map Explorer lists your maps and the rooms and things in them. Click once to select something. Double-click to go there.",
            ),
        ],
        classic: &[(
            "map.campaign",
            "This flag opens a page with all your maps. Add a map or change the order you play them in. Click the flag again to come back.",
        )],
    },
    Way {
        key: "walk.faults",
        window: &[
            (
                "dock.problems",
                "Quarry checks the map as you work. Open this list to see what's wrong or missing. Double-click a problem to go straight to it.",
            ),
            (
                "dock.faults+dock.problems",
                "Quarry checks the map as you work. This list shows what's wrong or missing. Double-click a problem to go straight to it.",
            ),
        ],
        classic: &[(
            "status.problems",
            "Quarry checks the map as you work. Open this list to see what's wrong or missing. Double-click a problem to go straight to it.",
        )],
    },
    Way {
        key: "walk.play",
        window: &[(
            "play",
            "Play opens the game in the map view. Click to play. F10 releases the mouse. The list beside Play offers a separate window and difficulty.",
        )],
        classic: &[(
            "map.play+play.more",
            "Click the green triangle to play your map. The small arrow beside it gives you more options, including the difficulty.",
        )],
    },
    Way {
        key: "walk.help",
        window: &[(
            "menu.help",
            "Come back to Help to repeat the tour. You'll also find a list called Where do I find ...? and a page with all the keys.",
        )],
        classic: &[(
            "menu.help",
            "Come back to Help to repeat the tour. You'll also find a list called Where do I find ...? and a page with all the keys.",
        )],
    },
    Way {
        key: "room",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            (
                "toolbox.build",
                "Rooms are in the Toolbox, under Build. Click the line Build, and it opens.",
            ),
            (
                "tool.room",
                "Rooms are in the Toolbox, under Build. Click Room.",
            ),
        ],
        classic: &[("tool.room", "Click Room to draw your first room.")],
    },
    here!("room.here" "At first everything is solid rock. To cut out a room, hold the left mouse button in this corner, drag to the opposite corner and let go."),
    Way {
        key: "light",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            (
                "toolbox.light",
                "Let's light the room. Click Light and texture in the Toolbox to open the group.",
            ),
            (
                "tool.light",
                "Let's light the room. Click Light under Light and texture in the Toolbox.",
            ),
        ],
        classic: &[("tool.light", "Click Light to add a lamp to the dark room.")],
    },
    here!("light.here" "Click here in the middle of the room. Quarry hangs the lamp just below the ceiling."),
    Way {
        key: "lamp",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            POINTER,
            (
                "tool.select",
                "To stop placing lamps, click Pointer at the top of the Toolbox.",
            ),
        ],
        classic: &[(
            "tool.select",
            "To stop placing lamps, click this arrow. It's called Select.",
        )],
    },
    Way {
        key: "away",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            POINTER,
            (
                "tool.select",
                "To select things on the map, click Pointer at the top of the Toolbox.",
            ),
        ],
        classic: &[(
            "tool.select",
            "Click the Select arrow so you can pick things on the map.",
        )],
    },
    Way {
        key: "inside",
        window: &[
            (
                "tab.split",
                "Click Split to see the 3D view beside the plan.",
            ),
            (
                "3d",
                "Look round as in the game. Hold the right mouse button down and move the mouse. Hold W to walk. Quarry updates light and shadows automatically, which can take a moment.",
            ),
        ],
        classic: &[(
            "3d",
            "Look round as in the game. Hold the right mouse button down and move the mouse. Hold W to walk. Quarry updates light and shadows automatically, which can take a moment.",
        )],
    },
    here!("bright.here" "The room's still a bit dark. Click the lamp here to select it. It'll turn yellow."),
    Way {
        key: "bright",
        window: &[
            NO_VALUES,
            OPENS_VALUES,
            BEHIND_VALUES,
            ("properties", FURTHER),
            (
                "values.brightness.label+values.brightness",
                "In Properties, click the number beside Brightness. Now type 200 and press Enter. The box below explains the setting.",
            ),
        ],
        classic: &[
            PAGE,
            ("column.values", FURTHER),
            (
                "values.brightness.label+values.brightness",
                "Look on the right for the lamp settings. Click the number beside Brightness, type 200 and press Enter.",
            ),
        ],
    },
    here!("undo.here" "Try removing the lamp. Click it here."),
    here!("undo.drop" "The lamp is still selected. Press the Delete key to remove it."),
    Way {
        key: "undo",
        window: &[(
            "edit.undo",
            "The lamp is gone. Click the Undo arrow to bring it back. Each click takes you back one step.",
        )],
        classic: &[(
            "edit.undo",
            "The lamp is gone. Click the Undo arrow to bring it back. Each click takes you back one step.",
        )],
    },
    Way {
        key: "start",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            (
                "toolbox.start",
                "Choose where the player starts. Click Start and exit in the Toolbox.",
            ),
            (
                "toolbox.start.player-start",
                "To choose where the player starts, click Player start under Start and exit in the Toolbox.",
            ),
        ],
        classic: &[
            (
                "tool.thing",
                "Choose where the player starts. Click Thing to see what you can put on the map.",
            ),
            ALL[0],
            ALL[1],
            (
                "shelf.in.everything|shelf.player-start",
                "Click Player start at the top of the list.",
            ),
        ],
    },
    here!("start.here" "The player begins here. Hold the left mouse button, drag along the arrow and let go. You'll face that way when you start."),
    Way {
        key: "exit",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            (
                "toolbox.start",
                "Click Start and exit in the Toolbox to find the exit.",
            ),
            (
                "toolbox.start.exit",
                "The exit is in the Toolbox too, under Start and exit. Click Exit.",
            ),
        ],
        classic: &[
            THING,
            ALL[0],
            ALL[1],
            (
                "shelf.in.everything|shelf.exit",
                "The exit is in the same list. Click Exit.",
            ),
        ],
    },
    here!("exit.here" "Click here at the wall across from the player. In the game, press this button to finish the map."),
    Way {
        key: "gun",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            (
                "toolbox.weapons",
                "Click Weapons in the Toolbox to see the list.",
            ),
            (
                "toolbox.weapons.shotgun",
                "Here are the weapons. Click Shotgun.",
            ),
        ],
        classic: &[
            THING,
            TO_WEAPONS[0],
            TO_WEAPONS[1],
            (
                "shelf.in.weapons|shelf.shotgun",
                "Here are the weapons. Click Shotgun.",
            ),
        ],
    },
    here!("gun.here" "Click here in front of the player. Walk over the gun to pick it up."),
    Way {
        key: "enemy",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            (
                "toolbox.enemies",
                "Click Enemies in the Toolbox to see the monsters.",
            ),
            (
                "toolbox.enemies.brute",
                "Here are all the monsters. Click Brute.",
            ),
        ],
        classic: &[
            THING,
            TO_ENEMIES[0],
            TO_ENEMIES[1],
            (
                "shelf.in.enemies|shelf.brute",
                "Here are all the monsters. Click Brute.",
            ),
        ],
    },
    here!("enemy.here" "Click here, close to the exit. You'll have to get past the brute."),
    Way {
        key: "play",
        window: &[(
            "map.play",
            "Play opens a separate window so you can still see the tour. After the tour, play inside Quarry. F10 releases the mouse.",
        )],
        classic: &[(
            "map.play",
            "Click Play. Classic opens a separate game window. Move with W, A, S and D. Click to shoot and press E at the exit.",
        )],
    },
    Way {
        key: "second",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            (
                "toolbox.build",
                "For the second room, click Build in the Toolbox.",
            ),
            (
                "tool.room",
                "Now a second room. Click Room again, in the Toolbox under Build.",
            ),
        ],
        classic: &[("tool.room", "Now a second room. Click Room again.")],
    },
    here!("second.here" "Pull out a room here beside the first one. Leave a small gap for Quarry to add a door."),
    here!("moves.here" "Hold the left mouse button on the exit and drag it into the new room."),
    here!("foe.here" "Click here, in the first room."),
    Way {
        key: "connect",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            (
                "toolbox.connect",
                "Let's keep the door shut until the monster dies. Click Connect in the Toolbox.",
            ),
            (
                "tool.connect",
                "To keep the door shut until the monster dies, link the two. Click Connection under Connect in the Toolbox.",
            ),
        ],
        classic: &[(
            "tool.connect",
            "To keep the door shut until the monster dies, link the two. Click Connect.",
        )],
    },
    here!("opens.foe" "First click the monster."),
    here!("opens.door" "Now click the door. Killing the monster will open it."),
    Way {
        key: "texture",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            (
                "toolbox.light",
                "The pictures on walls and floors are called textures. Click Light and texture in the Toolbox to find them.",
            ),
            (
                "tool.texture",
                "The pictures on walls and floors are called textures. Click Texture under Light and texture in the Toolbox.",
            ),
        ],
        classic: &[(
            "tool.texture",
            "The pictures on walls and floors are called textures. Click Texture to see them.",
        )],
    },
    Way {
        key: "walls.pick",
        window: &[
            NO_VALUES,
            OPENS_VALUES,
            BEHIND_VALUES,
            ("textures", "Click the Textures tab to see the pictures."),
            (
                "browser.tiles",
                "These are the pictures for walls and floors. The box above shows whether you're looking at this map or all of Zortch. Pick a picture you like.",
            ),
        ],
        classic: &[(
            "browser.tiles",
            "These are the pictures already in your map. Use the box above to see the others. Pick one you like.",
        )],
    },
    Way {
        key: "walls.here",
        window: &[
            (
                "tab.split",
                "Click Split to see the 3D view beside the plan.",
            ),
            (
                "3d",
                "Use the right mouse button on a wall or the floor to put your texture on it.",
            ),
        ],
        classic: &[(
            "3d",
            "Use the right mouse button on a wall or the floor to put your texture on it.",
        )],
    },
    here!("colour.here" "Click the lamp here."),
    Way {
        key: "colour",
        window: &[
            NO_VALUES,
            OPENS_VALUES,
            BEHIND_VALUES,
            ("properties", FURTHER),
            (
                "values.colour.label+values.colour",
                "In Properties, click the box beside Colour.",
            ),
            (
                "values.colour.colours",
                "Pull the first bar to pick a colour. Drag the second bar to the right.",
            ),
        ],
        classic: &[
            PAGE,
            ("column.values", FURTHER),
            (
                "values.colour.label+values.colour",
                "Here are the lamp settings. Click the box beside Colour.",
            ),
            (
                "values.colour.colours",
                "Pull the first bar to pick a colour. Drag the second bar to the right.",
            ),
        ],
    },
    Way {
        key: "save",
        window: &[(
            "file.save",
            "This button saves your map. A star after the map name means you have unsaved changes. Click the button now.",
        )],
        classic: &[(
            "file.save",
            "This button saves your map. A star after the map name means you have unsaved changes. Click the button now.",
        )],
    },
    Way {
        key: "zip",
        window: &[
            (
                "menu.file",
                "To give your map to a friend, pack it into a ZIP. Click File to open the menu.",
            ),
            ("popup.file.zip", "Click Make ZIP."),
        ],
        classic: &[
            (
                "menu.file",
                "To give your map to a friend, pack it into a ZIP. Click File to open the menu.",
            ),
            ("popup.file.zip", "Click Make ZIP."),
        ],
    },
    Way {
        key: "find.room",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            (
                "toolbox.build",
                "Rooms are in the Toolbox, under Build. Click the line Build, and it opens.",
            ),
            (
                "tool.room",
                "Rooms are in the Toolbox, under Build. Click Room, then drag on the map to draw one.",
            ),
        ],
        classic: &[(
            "tool.room",
            "Click Room, then drag on the map to draw a room.",
        )],
    },
    Way {
        key: "find.start",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            (
                "toolbox.start",
                "Click Start and exit in the Toolbox to see both.",
            ),
            (
                "toolbox.start.player-start+toolbox.start.exit",
                "Each map has one start and one exit. Pick one here, then click where you want it on the map.",
            ),
        ],
        classic: &[
            THING,
            ALL[0],
            ALL[1],
            (
                "shelf.in.everything|shelf.player-start+shelf.exit",
                "Each map has one start and one exit. Pick one here, then click where you want it on the map.",
            ),
        ],
    },
    Way {
        key: "find.texture",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            (
                "toolbox.light",
                "The pictures on walls and floors are called textures. Click Light and texture in the Toolbox to find them.",
            ),
            (
                "tool.texture",
                "Click Texture, then a picture in the list. The right mouse button puts it on a wall in the 3D view.",
            ),
        ],
        classic: &[(
            "tool.texture",
            "The pictures on walls and floors are called textures. Click this button, then a picture on the right. The right mouse button puts it on a wall in the 3D view.",
        )],
    },
    Way {
        key: "find.door",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            ("toolbox.build", "Click Build in the Toolbox to find Door."),
            (
                "tool.door",
                "Doors are in the Toolbox, under Build. Click Door, then click the wall between two rooms. Windows and openings are in the list above the map.",
            ),
        ],
        classic: &[(
            "tool.door",
            "Click Door, then click the wall between two rooms. Windows and openings are in the list above the map.",
        )],
    },
    Way {
        key: "find.blocks",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            (
                "toolbox.build",
                "Click Build in the Toolbox to find Block and Lift.",
            ),
            (
                "tool.block+tool.lift",
                "They are in the Toolbox, under Build. Block makes blocks, pillars, stairs and ramps, and Lift makes everything that moves.",
            ),
        ],
        classic: &[(
            "tool.block+tool.lift",
            "The upper button is Block. It makes blocks, pillars, stairs and ramps. The lower one is Lift, for everything that moves.",
        )],
    },
    Way {
        key: "find.enemies",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            (
                "toolbox.enemies",
                "Click Enemies in the Toolbox to see the monsters.",
            ),
            (
                "toolbox.enemies.brute",
                "Here are all the monsters. Pick one, then click where you want it to stand.",
            ),
        ],
        classic: &[
            THING,
            TO_ENEMIES[0],
            TO_ENEMIES[1],
            (
                "shelf.in.enemies",
                "Here are all the monsters. Pick one, then click where you want it to stand.",
            ),
        ],
    },
    Way {
        key: "find.weapons",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            (
                "toolbox.weapons",
                "Click Weapons in the Toolbox to see the list.",
            ),
            (
                "toolbox.weapons.shotgun",
                "Type shotgun in the Toolbox to find both the gun and the brute. Look below Weapons for ammunition.",
            ),
        ],
        classic: &[
            THING,
            TO_WEAPONS[0],
            TO_WEAPONS[1],
            (
                "shelf.in.weapons",
                "Here are the weapons, and the ammunition is further down in the same list.",
            ),
        ],
    },
    Way {
        key: "find.food",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            (
                "toolbox.health",
                "Food and armour are in the Toolbox. Click Ammunition and health to see them.",
            ),
            (
                "toolbox.health.burger",
                "Type health in the Toolbox to find the burger and first aid. Keys have their own group below.",
            ),
        ],
        classic: &[
            THING,
            (
                "shelf.kind",
                "You'll find food, armour and keys under Pick-ups. Click here to see the groups.",
            ),
            ("popup.pick-ups", "Click Pick-ups."),
            (
                "shelf.in.pick-ups",
                "Here is everything that the player can pick up: food, armour and keys.",
            ),
        ],
    },
    Way {
        key: "find.light",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            (
                "toolbox.light",
                "Click Light and texture in the Toolbox to find the lamps.",
            ),
            (
                "tool.light",
                "Under Light and texture in the Toolbox, click Light. Then click in a room to hang a lamp.",
            ),
        ],
        classic: &[(
            "tool.light",
            "Click Light, then click in a room to hang a lamp.",
        )],
    },
    Way {
        key: "find.connect",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            LOOK,
            FULL,
            (
                "toolbox.connect",
                "Click Connect in the Toolbox to find Connection.",
            ),
            (
                "tool.connect",
                "This is Connection. Click it, then click what has to happen first, for example a monster that has to die. Then click the door.",
            ),
        ],
        classic: &[(
            "tool.connect",
            "This is Connect. Click it, then click what has to happen first, for example a monster that has to die. Then click the door.",
        )],
    },
    Way {
        key: "find.values",
        window: &[
            NO_VALUES,
            OPENS_VALUES,
            BEHIND_VALUES,
            (
                "properties",
                "Click something on the map to see its settings here in Properties.",
            ),
        ],
        classic: &[
            PAGE,
            (
                "column.selected+column.values",
                "Click something on the map to see its settings here on the right.",
            ),
        ],
    },
    Way {
        key: "find.undo",
        window: &[(
            "edit.undo",
            "Click the Undo arrow or press Ctrl and Z to undo your last change.",
        )],
        classic: &[(
            "edit.undo",
            "Click the Undo arrow or press Ctrl and Z to undo your last change.",
        )],
    },
    Way {
        key: "find.maps",
        window: &[
            (
                "menu.view",
                "Map Explorer is closed. Open View and click Map Explorer.",
            ),
            ("popup.view.explorer", "Click Map Explorer."),
            BEHIND_MAPS,
            (
                "explorer",
                "Your maps are at the top of this list. Double-click one to open it.",
            ),
        ],
        classic: &[(
            "map.campaign",
            "This flag opens the page with all your maps. Double-click one to open it.",
        )],
    },
    Way {
        key: "find.wall",
        window: &[
            (
                "tab.split",
                "Click Split to see the 3D view beside the plan.",
            ),
            (
                "3d",
                "Click a wall to select the room. Click again to select just that wall. Hold Ctrl and click another wall to add it to the selection.",
            ),
        ],
        classic: &[(
            "3d",
            "Click a wall to select the room. Click again to select just that wall. Hold Ctrl and click another wall to add it to the selection.",
        )],
    },
    Way {
        key: "find.base",
        window: &[
            NO_VALUES,
            OPENS_VALUES,
            BEHIND_VALUES,
            (
                "properties.list",
                "Click this list and choose The whole map at the top to adjust the lighting.",
            ),
            ("popup.the-whole-map", "Click The whole map."),
            (
                "values.base-light.label+values.base-light",
                "Base light brightens the whole map. Quarry updates the shadows as you edit. Choose Normal or High for reflections.",
            ),
        ],
        classic: &[
            (
                "column.map",
                "Click Map to adjust the lighting for the whole map.",
            ),
            (
                "values.base-light.label+values.base-light",
                "Base light is the light you get even without lamps. Raise it to brighten the whole map.",
            ),
        ],
    },
    Way {
        key: "find.new-map",
        window: &[
            ("menu.file", "A new map is in the menu File. Click it."),
            ("popup.map.new", "Click New map."),
        ],
        classic: &[
            ("menu.map", "A new map is in the menu Map. Click it."),
            ("popup.map.new", "Click New map."),
        ],
    },
    Way {
        key: "find.play",
        window: &[(
            "play",
            "Play opens the game in the map view. Click to play. F10 releases the mouse. The list beside Play offers a separate window and difficulty.",
        )],
        classic: &[(
            "map.play+play.more",
            "Click the green triangle to play your map. The small arrow beside it gives you more options, including the difficulty.",
        )],
    },
    Way {
        key: "find.faults",
        window: &[
            (
                "dock.problems",
                "Click here, and a list opens with everything that is missing or wrong.",
            ),
            (
                "dock.faults+dock.problems",
                "This list has everything that is missing or wrong. Click a line twice, and you are at the place.",
            ),
        ],
        classic: &[(
            "status.problems",
            "Click here, and a list opens with everything that is missing or wrong.",
        )],
    },
    Way {
        key: "find.shown",
        window: &[
            (
                "menu.view",
                "The menu View says what you see in the map. The game always shows everything.",
            ),
            (
                "view.shown",
                "This is the list Show. Click it, and tick what you want to see in the map. The game always shows everything.",
            ),
        ],
        classic: &[(
            "shown",
            "A tick here says what you see in the map. The game always shows everything.",
        )],
    },
];

pub struct Found {
    pub part: &'static str,
    pub says: &'static str,
    pub area: Area,
    pub list: Option<Area>,
    pub last: bool,
}

pub fn way(key: &str) -> Option<&'static Way> {
    WAYS.iter().find(|w| w.key == key)
}

pub fn in_toolbox(key: &str) -> Option<&'static str> {
    let last = way(key)?.window.last()?.0;
    last.split('+')
        .next()
        .filter(|p| toolbox::home(p).is_some())
}

pub fn whole(ui: &Ui, name: &str) -> Option<Area> {
    ui.place(name).or_else(|| some(ui, name))
}

fn some(ui: &Ui, name: &str) -> Option<Area> {
    let under = format!("{name}.");
    let rows = ui.places.iter().flatten();
    let rows = rows.filter(|(own, a)| {
        let inside = own.strip_prefix(&under);
        inside.is_some_and(|rest| !matches!(rest, "tab" | "front")) && a.w > 0.0 && a.h > 0.0
    });
    rows.map(|(_, a)| *a).reduce(union)
}

pub fn union(a: Area, b: Area) -> Area {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    let right = (a.x + a.w).max(b.x + b.w);
    let low = (a.y + a.h).max(b.y + b.h);
    area(x, y, right - x, low - y)
}

fn spot(ui: &Ui, desk: &Desk, part: &str, here: Option<Area>) -> Option<Area> {
    match part {
        HERE => here,
        "top" => show::slot_of(ui, desk, Kind::Top).map(|v| v.1),
        "3d" => show::slot_of(ui, desk, Kind::Space).map(|v| v.1),
        _ => {
            let some = |a: &Area| a.h >= SEEN || !part.starts_with("tool");
            let each = part.split('+').map(|p| whole(ui, p).filter(some));
            each.collect::<Option<Vec<_>>>()?.into_iter().reduce(union)
        }
    }
}

fn is_open_group(ui: &Ui, part: &str) -> bool {
    let name = part.strip_prefix("toolbox.");
    name.is_some_and(|n| !n.contains('.')) && some(ui, part).is_some()
}

fn along(ui: &Ui, desk: &Desk, hops: &'static [Hop], here: Option<Area>) -> Option<Found> {
    let seen = |i: usize| {
        let (part, says) = hops[i];
        let (list, own) = match part.split_once('|') {
            Some((list, own)) => (Some(spot(ui, desk, list, here)?), own),
            None => (None, part),
        };
        let last = i + 1 == hops.len();
        let area = spot(ui, desk, own, here);
        if !last && is_open_group(ui, own) {
            return None;
        }
        if list.is_some() && area.is_none() {
            return Some(Found {
                part,
                says: FURTHER,
                area: list?,
                list,
                last: false,
            });
        }
        Some(Found {
            part: own,
            says,
            area: area?,
            list,
            last,
        })
    };
    (0..hops.len()).rev().find_map(seen)
}

pub fn find(ui: &Ui, desk: &Desk, key: &str, here: Option<Area>) -> Option<Found> {
    let way = way(key)?;
    let new = || along(ui, desk, way.window, here);
    let old = || along(ui, desk, way.classic, here);
    if ui.look().is_classic() {
        old()
    } else {
        new().or_else(old)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands;
    use crate::parts::tour::CHAPTERS;
    use std::collections::HashSet;

    const PAGE: &str = include_str!("../../../../docs/editor/tour.md");

    #[test]
    fn every_note_has_its_places_in_both_windows() {
        let mut keys = HashSet::new();
        for way in WAYS {
            assert!(keys.insert(way.key), "{} is there twice", way.key);
            assert!(
                !way.window.is_empty() && !way.classic.is_empty(),
                "{}",
                way.key
            );
        }
        let steps = CHAPTERS.iter().flat_map(|c| c.steps);
        let all = steps.flat_map(|s| s.beats).map(|b| b.key);
        let all = all.chain(OLD.iter().map(|w| w.0));
        for key in all.chain(FINDS.iter().map(|f| f.1)) {
            assert!(way(key).is_some(), "{key}");
        }
    }

    #[test]
    fn a_note_has_at_most_four_short_sentences_and_says_what_to_click() {
        for (part, says) in WAYS.iter().flat_map(|w| w.window.iter().chain(w.classic)) {
            assert!(says.ends_with(['.', '?']), "{says}");
            assert!(says.len() <= 200, "{} letters: {says}", says.len());
            let ends = says.replace("...", "").matches(['.', '?']).count();
            assert!(ends <= 4, "{says}");
            if part.starts_with("tool.") {
                for one in part.split('+') {
                    assert!(commands::named(one).is_some(), "{one}");
                }
            }
        }
    }

    #[test]
    fn a_line_of_a_menu_is_a_command() {
        for (part, _) in WAYS.iter().flat_map(|w| w.window.iter().chain(w.classic)) {
            if let Some(word) = part.strip_prefix("popup.").filter(|w| w.contains('.')) {
                assert!(commands::named(word).is_some(), "{word}");
            }
        }
    }

    #[test]
    fn the_page_about_the_tour_has_every_sentence() {
        for (part, says) in WAYS.iter().flat_map(|w| w.window.iter().chain(w.classic)) {
            assert!(PAGE.contains(says), "{part}: {says}");
        }
        for (words, _) in FINDS {
            assert!(PAGE.contains(&format!("### {words}\n")), "{words}");
        }
        for step in CHAPTERS.iter().flat_map(|c| c.steps) {
            assert!(PAGE.contains(step.title), "{}", step.title);
        }
    }
}
