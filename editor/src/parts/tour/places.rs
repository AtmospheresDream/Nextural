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
    "The Toolbox is closed. Open the menu View, and click Toolbox there.",
);
const OPENS: Hop = ("popup.view.toolbox", "Click Toolbox.");
const BEHIND: Hop = (
    "toolbox.tab",
    "The Toolbox shares this place with other lists now. Click its name here.",
);
const BEHIND_VALUES: Hop = (
    "properties.front",
    "Properties shares this place with other lists now. Click its name here.",
);
const BEHIND_MAPS: Hop = (
    "explorer.tab",
    "The Map Explorer shares this place with other lists now. Click Explorer here.",
);
const LOOK: Hop = ("toolbox", FURTHER);
const FULL: Hop = (
    "toolbox.clear",
    "The Toolbox shows only what you have searched for. Click this cross, and everything is back.",
);
const NO_VALUES: Hop = (
    "menu.view",
    "Properties is closed. Open the menu View, and click Properties there.",
);
const OPENS_VALUES: Hop = ("popup.view.properties", "Click Properties.");
const PAGE: Hop = (
    "column.selected",
    "That is on the page Selected. Click its name here.",
);
const PLAN: Hop = (
    "tab.split",
    "You need the map from above for this. Click Split, and you see it beside the 3D view.",
);
const POINTER: Hop = (
    "toolbox.build",
    "Pointer is in the Toolbox, under Build. Click the line Build, and it opens.",
);
const THING: Hop = (
    "tool.thing",
    "Everything that stands in a map is behind this button, and it is called Thing. Click it.",
);
const ALL: [Hop; 2] = [
    (
        "shelf.kind",
        "This list shows only one group now. Click here to see the groups.",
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

pub const WAYS: &[Way] = &[
    Way {
        key: "walk.tools",
        window: &[
            SHUT,
            OPENS,
            BEHIND,
            (
                "toolbox",
                "Welcome. First we walk once round the window, and then you build a map. This is the Toolbox. Everything you can put into a map is in here: rooms, lamps, monsters, weapons.",
            ),
        ],
        classic: &[(
            "tool",
            "Welcome. First we walk once round the window, and then you build a map. These buttons are the tools. With them you make rooms and doors, hang up lamps, and put in monsters and weapons.",
        )],
    },
    Way {
        key: "walk.map",
        window: &[
            PLAN,
            (
                "top",
                "This is your map as a bird sees it. It is still empty. Turn the mouse wheel to come closer, or press the wheel down and pull to move it. Try it.",
            ),
        ],
        classic: &[(
            "top",
            "This is your map as a bird sees it. It is still empty. Turn the mouse wheel to come closer, or press the wheel down and pull to move it. Try it.",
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
                "Click something in the map, and this window tells you all about it: how large it is, what colour it has, how strong it is. The box at the bottom explains the line you have clicked.",
            ),
        ],
        classic: &[
            PAGE,
            (
                "column.selected+column.values",
                "Click something in the map, and this page tells you all about it: how large it is, what colour it has, how strong it is. You can change all of it here.",
            ),
        ],
    },
    Way {
        key: "walk.maps",
        window: &[
            (
                "menu.view",
                "Map Explorer is closed. Open the menu View, and click Map Explorer there.",
            ),
            ("popup.view.explorer", "Click Map Explorer."),
            BEHIND_MAPS,
            (
                "explorer",
                "This is a list of everything you have made: your maps, the rooms in them, and what stands in the rooms. One click chooses a thing, and two clicks take you to it.",
            ),
        ],
        classic: &[(
            "map.campaign",
            "This flag opens a page with all your maps. There you can make another one, and say which one comes first. Click the flag again, and you are back here.",
        )],
    },
    Way {
        key: "walk.faults",
        window: &[
            (
                "dock.problems",
                "Quarry checks your map all the time. If something is missing or wrong, it stands in a list that opens here. Click a line twice, and you are at the place.",
            ),
            (
                "dock.faults+dock.problems",
                "Quarry checks your map all the time. If something is missing or wrong, it stands in this list. Click a line twice, and you are at the place.",
            ),
        ],
        classic: &[(
            "status.problems",
            "Quarry checks your map all the time. If something is missing or wrong, it stands in a list that opens here. Click a line twice, and you are at the place.",
        )],
    },
    Way {
        key: "walk.play",
        window: &[(
            "play",
            "The green triangle starts the game with your map in it. In the list beside it you choose where the game begins, and how hard it is.",
        )],
        classic: &[(
            "map.play+play.more",
            "The green triangle starts the game with your map in it. The small arrow beside it has more to choose, for example how hard the game is.",
        )],
    },
    Way {
        key: "walk.help",
        window: &[(
            "menu.help",
            "This tour is in here, so you can see it again whenever you like. There is also a list called Where do I find ...?, and a page with all the keys.",
        )],
        classic: &[(
            "menu.help",
            "This tour is in here, so you can see it again whenever you like. There is also a list called Where do I find ...?, and a page with all the keys.",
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
        classic: &[(
            "tool.room",
            "This button makes rooms, and it is called Room. Click it.",
        )],
    },
    here!("room.here" "At first everything is solid rock, and you cut the rooms out of it. Press the left mouse button in this corner, hold it down, pull to the other corner and let go."),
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
                "It is dark in the room. Lamps are in the Toolbox, under Light and texture. Click that line, and it opens.",
            ),
            (
                "tool.light",
                "It is dark in the room. Lamps are in the Toolbox, under Light and texture. Click Light.",
            ),
        ],
        classic: &[(
            "tool.light",
            "It is dark in the room. This button makes lamps, and it is called Light. Click it.",
        )],
    },
    here!("light.here" "Click here, in the middle of the room. The lamp hangs itself up below the ceiling."),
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
                "The lamp is still in your hand. To put it away, click Pointer, the first line in the Toolbox.",
            ),
        ],
        classic: &[(
            "tool.select",
            "The lamp is still in your hand. To put it away, click this arrow. It is called Select.",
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
                "First put away what is in your hand. Click Pointer, the first line in the Toolbox.",
            ),
        ],
        classic: &[(
            "tool.select",
            "First put away what is in your hand. Click this arrow. It is called Select.",
        )],
    },
    Way {
        key: "inside",
        window: &[
            (
                "tab.split",
                "You need the 3D view for this. Click Split, and you see it beside the map from above.",
            ),
            (
                "3d",
                "This is your room from the inside, as in the game. Hold the right mouse button down in here and move the mouse, and you look round. Hold W down as well, and you walk.",
            ),
        ],
        classic: &[(
            "3d",
            "This is your room from the inside, as in the game. Hold the right mouse button down in here and move the mouse, and you look round. Hold W down as well, and you walk.",
        )],
    },
    here!("bright.here" "The room is still rather dark. Click the lamp here. What you click is chosen, and it turns yellow."),
    Way {
        key: "bright",
        window: &[
            NO_VALUES,
            OPENS_VALUES,
            BEHIND_VALUES,
            ("properties", FURTHER),
            (
                "values.brightness.label+values.brightness",
                "Properties now tells you all about the lamp. Click the number beside Brightness, type 200 and press Enter. The box at the bottom says what the line is for.",
            ),
        ],
        classic: &[
            PAGE,
            ("column.values", FURTHER),
            (
                "values.brightness.label+values.brightness",
                "All about the lamp now stands here on the right. Click the number beside Brightness, type 200 and press Enter.",
            ),
        ],
    },
    here!("undo.here" "Everybody makes mistakes, so let us make one. Click the lamp here."),
    here!("undo.drop" "Everybody makes mistakes, so let us make one. The lamp is still chosen. Press the Delete key, and it is gone."),
    Way {
        key: "undo",
        window: &[(
            "edit.undo",
            "The lamp is gone. This arrow takes back the last thing you did, and you can click it as often as you like. It is called Undo. Click it.",
        )],
        classic: &[(
            "edit.undo",
            "The lamp is gone. This arrow takes back the last thing you did, and you can click it as often as you like. It is called Undo. Click it.",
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
                "The player needs a place to begin. It is in the Toolbox, under Start and exit. Click that line, and it opens.",
            ),
            (
                "toolbox.start.player-start",
                "The player needs a place to begin. It is in the Toolbox, under Start and exit. Click Player start.",
            ),
        ],
        classic: &[
            (
                "tool.thing",
                "The player needs a place to begin. Everything that stands in a map is behind this button, and it is called Thing. Click it.",
            ),
            ALL[0],
            ALL[1],
            (
                "shelf.in.everything|shelf.player-start",
                "This is the list of all things. The first one is Player start. Click it.",
            ),
        ],
    },
    here!("start.here" "The player begins here. Press the left mouse button here, pull along the arrow and let go. The way you pull is the way he looks."),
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
                "The exit is in the Toolbox, under Start and exit. Click that line, and it opens.",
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
    here!("exit.here" "Click here, at the wall across from the player. The exit is a button, and when he presses it, he has finished the map."),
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
                "Weapons are in the Toolbox, under Weapons. Click the line Weapons, and it opens.",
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
    here!("gun.here" "Click here, in front of the player. When he walks over it, he has it."),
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
                "Monsters are in the Toolbox, under Enemies. Click the line Enemies, and it opens.",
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
    here!("enemy.here" "Click here, close to the exit. The player has to get past him."),
    Way {
        key: "play",
        window: &[(
            "map.play",
            "Your map is ready. Click this green triangle, and the game starts with it. There you walk with W, A, S and D, shoot with the left mouse button and press the exit with E.",
        )],
        classic: &[(
            "map.play",
            "Your map is ready. Click Play, and the game starts with it. There you walk with W, A, S and D, shoot with the left mouse button and press the exit with E.",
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
                "Now a second room. Click the line Build in the Toolbox, and it opens.",
            ),
            (
                "tool.room",
                "Now a second room. Click Room again, in the Toolbox under Build.",
            ),
        ],
        classic: &[("tool.room", "Now a second room. Click Room again.")],
    },
    here!("second.here" "Pull out a room here, beside the first one. Leave the small gap between them, and Quarry makes a door there by itself."),
    here!("moves.here" "Press the left mouse button on the exit, hold it down, and pull the exit into the new room."),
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
                "The door should stay shut until the monster is dead. That is in the Toolbox, under Connect. Click the line Connect, and it opens.",
            ),
            (
                "tool.connect",
                "The door should stay shut until the monster is dead. Connection does that, in the Toolbox under Connect: it ties two things together. Click it.",
            ),
        ],
        classic: &[(
            "tool.connect",
            "The door should stay shut until the monster is dead. This button ties two things together, and it is called Connect. Click it.",
        )],
    },
    here!("opens.foe" "First click the monster."),
    here!("opens.door" "Now click the door. From now on it opens when he is dead."),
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
                "The pictures on walls and floors are called textures. They are in the Toolbox, under Light and texture. Click that line, and it opens.",
            ),
            (
                "tool.texture",
                "The pictures on walls and floors are called textures. They are in the Toolbox, under Light and texture. Click Texture.",
            ),
        ],
        classic: &[(
            "tool.texture",
            "The pictures on walls and floors are called textures. They are behind this button, Texture. Click it.",
        )],
    },
    Way {
        key: "walls.pick",
        window: &[
            NO_VALUES,
            OPENS_VALUES,
            BEHIND_VALUES,
            (
                "textures",
                "The pictures are on the page Textures. Click its name here.",
            ),
            (
                "browser.tiles",
                "These are the pictures for walls and floors. The box above them says which: those of this map, or all of Zortch. Click a picture that you like.",
            ),
        ],
        classic: &[(
            "browser.tiles",
            "These are the pictures that are in your map already. The box above them has all the others. Click a picture that you like.",
        )],
    },
    Way {
        key: "walls.here",
        window: &[
            (
                "tab.split",
                "You need the 3D view for this. Click Split, and you see it beside the map from above.",
            ),
            (
                "3d",
                "Now click a wall in here with the right mouse button, and it gets your picture.",
            ),
        ],
        classic: &[(
            "3d",
            "Now click a wall in here with the right mouse button, and it gets your picture.",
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
                "Properties tells you all about the lamp. Click the small field beside Colour.",
            ),
            (
                "values.colour.colours",
                "Pull the first bar to a colour that you like, and the second one to the right.",
            ),
        ],
        classic: &[
            PAGE,
            ("column.values", FURTHER),
            (
                "values.colour.label+values.colour",
                "All about the lamp stands here on the right. Click the small field beside Colour.",
            ),
            (
                "values.colour.colours",
                "Pull the first bar to a colour that you like, and the second one to the right.",
            ),
        ],
    },
    Way {
        key: "save",
        window: &[(
            "file.save",
            "This button saves your map. As long as something is not saved, there is a star behind the name of the map at the top. Click the button.",
        )],
        classic: &[(
            "file.save",
            "This button saves your map. As long as something is not saved, there is a star behind the name of the map at the top. Click the button.",
        )],
    },
    Way {
        key: "zip",
        window: &[
            (
                "menu.file",
                "To give your map to a friend, you pack all of it into one file, a ZIP. That is in the menu File. Click it.",
            ),
            ("popup.file.zip", "Click Make ZIP."),
        ],
        classic: &[
            (
                "menu.file",
                "To give your map to a friend, you pack all of it into one file, a ZIP. That is in the menu File. Click it.",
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
                "Rooms are in the Toolbox, under Build. Click Room, then pull out a room in the map.",
            ),
        ],
        classic: &[(
            "tool.room",
            "This button makes rooms, and it is called Room. Click it, then pull out a room in the map.",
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
                "They are in the Toolbox, under Start and exit. Click that line, and it opens.",
            ),
            (
                "toolbox.start.player-start+toolbox.start.exit",
                "Here are both. Click one, then click where it should be. A map has one of each.",
            ),
        ],
        classic: &[
            THING,
            ALL[0],
            ALL[1],
            (
                "shelf.in.everything|shelf.player-start+shelf.exit",
                "Here are both. Click one, then click where it should be. A map has one of each.",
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
                "The pictures on walls and floors are called textures. They are in the Toolbox, under Light and texture. Click that line, and it opens.",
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
            (
                "toolbox.build",
                "Doors are in the Toolbox, under Build. Click the line Build, and it opens.",
            ),
            (
                "tool.door",
                "Doors are in the Toolbox, under Build. Click Door, then click the wall between two rooms. Windows and openings are in the list above the map.",
            ),
        ],
        classic: &[(
            "tool.door",
            "This button is called Door. Click it, then click the wall between two rooms. Windows and openings are in the list above the map.",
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
                "They are in the Toolbox, under Build. Click the line Build, and it opens.",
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
                "Monsters are in the Toolbox, under Enemies. Click the line Enemies, and it opens.",
            ),
            (
                "toolbox.enemies.brute",
                "Here are all the monsters. Click one, then click where he should stand.",
            ),
        ],
        classic: &[
            THING,
            TO_ENEMIES[0],
            TO_ENEMIES[1],
            (
                "shelf.in.enemies",
                "Here are all the monsters. Click one, then click where he should stand.",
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
                "Weapons are in the Toolbox, under Weapons. Click the line Weapons, and it opens.",
            ),
            (
                "toolbox.weapons.shotgun",
                "Here are the weapons. Ammunition is in the group below, Ammunition and health.",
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
                "Food and armour are in the Toolbox, under Ammunition and health. Click that line, and it opens.",
            ),
            (
                "toolbox.health.burger",
                "Food and armour are here. Keys have a group of their own below it.",
            ),
        ],
        classic: &[
            THING,
            (
                "shelf.kind",
                "Food, armour and keys are a group in this list, and it is called Pick-ups. Click here to see the groups.",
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
                "Lamps are in the Toolbox, under Light and texture. Click that line, and it opens.",
            ),
            (
                "tool.light",
                "Lamps are in the Toolbox, under Light and texture. Click Light, then click into a room.",
            ),
        ],
        classic: &[(
            "tool.light",
            "This button makes lamps, and it is called Light. Click it, then click into a room.",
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
                "It is in the Toolbox, under Connect. Click the line Connect, and it opens.",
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
                "Click the thing in the map, and everything about it stands here in Properties.",
            ),
        ],
        classic: &[
            PAGE,
            (
                "column.selected+column.values",
                "Click the thing in the map, and everything about it stands here on the right.",
            ),
        ],
    },
    Way {
        key: "find.undo",
        window: &[(
            "edit.undo",
            "This arrow takes back the last thing you did. It is called Undo. The keys for it are Ctrl and Z.",
        )],
        classic: &[(
            "edit.undo",
            "This arrow takes back the last thing you did. It is called Undo. The keys for it are Ctrl and Z.",
        )],
    },
    Way {
        key: "find.maps",
        window: &[
            (
                "menu.view",
                "Map Explorer is closed. Open the menu View, and click Map Explorer there.",
            ),
            ("popup.view.explorer", "Click Map Explorer."),
            BEHIND_MAPS,
            (
                "explorer",
                "All your maps are in this list, at the top. Click one twice to open it.",
            ),
        ],
        classic: &[(
            "map.campaign",
            "This flag opens the page with all your maps. Click one twice to open it.",
        )],
    },
    Way {
        key: "find.wall",
        window: &[
            (
                "tab.split",
                "You need the 3D view for this. Click Split, and you see it beside the map from above.",
            ),
            (
                "3d",
                "Click a wall in here, and you have the room. Click the same wall again, and you have this wall alone. Ctrl and a click add another one.",
            ),
        ],
        classic: &[(
            "3d",
            "Click a wall in here, and you have the room. Click the same wall again, and you have this wall alone. Ctrl and a click add another one.",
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
                "The light is a value of the whole map. Click this list, and choose The whole map at the top.",
            ),
            ("popup.the-whole-map", "Click The whole map."),
            (
                "values.base-light.label+values.base-light",
                "Base light is the light that is everywhere, also where no lamp hangs. With a larger number the whole map gets brighter.",
            ),
        ],
        classic: &[
            (
                "column.map",
                "The light is a value of the whole map. Click Map here.",
            ),
            (
                "values.base-light.label+values.base-light",
                "Base light is the light that is everywhere, also where no lamp hangs. With a larger number the whole map gets brighter.",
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
            "Click the green triangle, and the game starts with your map. In the list beside it you choose where the game begins, and how hard it is.",
        )],
        classic: &[(
            "map.play+play.more",
            "Click the green triangle, and the game starts with your map. The small arrow beside it has more to choose, for example how hard the game is.",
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
