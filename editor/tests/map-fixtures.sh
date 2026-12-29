#!/bin/bash
set -eu
cat >rooms/plan.json <<'END'
{
  "start": {"at": [0, 0, 1280]},
  "exit": {"at": [0, 64, -1950], "angle": 180, "tag": 27},
  "rooms": [
    {"name": "landing", "min": [-640, 0, 0], "max": [640, 576, 1536]},
    {"name": "vault", "min": [-896, 0, -2048], "max": [896, 832, -64]}
  ],
  "lights": [
    {"at": [0, 512, 512], "radius": 1500},
    {"at": [0, 700, -900], "radius": 1800}
  ],
  "blocks": [{"min": [-640, 0, 320], "max": [-128, 72, 768]}],
  "movers": [
    {"kind": "vator", "name": "lift", "min": [-384, 32, -1280], "max": [-128, 56, -1024],
     "texture": "tile101", "path": [{"by": [0, 256, 0], "seconds": 2.0, "wait": 3.0}]}
  ],
  "actors": [
    {"kind": "switch_8", "at": [256, 0, 384], "angle": 90, "sends": 27},
    {"kind": "food_soda", "at": [-320, 140, 512]},
    {"kind": "beast_hollow", "at": [256, 16, -900], "sends": 27},
    {"kind": "beast_bat", "at": [512, 216, -900]},
    {"kind": "gun_shotgun", "at": [-256, 56, -1152], "link": "lift"}
  ]
}
END
cat >steps.txt <<'END'
size 1920 1080
open rooms
until Opened rooms
move 1260,416
key Y
see New pieces start at height 72
key Shift+Y
see New pieces start at height 64
key Alt+Y
click @menu.edit
click @popup.find-by-signal-number
type 27
see 2 send it
see 1 wait for it
see Choose all 3
see Sends it
see Waits for it
click @find.next
picture tags.png
click @find.next
click @find.all
see 3 things
miss Two Rooms*
key Ctrl+Shift+F
type 270
see Nothing in this map uses this number
key Esc
do view.reset
open rooms/mod.txt
until Opened rooms
click @tool.door
click @strip.frame
twice @strip.frame-width
type 40
key Enter
twice @strip.frame-depth
type 12
key Enter
click @strip.frame-texture
type tile315
key Enter
click 1295,357
see New door
see Rim width
see tile315
picture frame.png
click @values.frame
miss Rim width
do edit.undo
see Rim width
do edit.undo
miss Two Rooms*
key Ctrl+Shift+B
key Ctrl+Shift+B
click 1295,357
see Rim width
do tool.select
key Esc
key Ctrl+F
click @find.group
click @popup.rooms
click @find.all
see 2 things
click @edit.drop
see 4 go down to the green marks
picture drop.png
click @preview.apply
see 4 stand on the floor
do edit.undo
key Ctrl+D
click @preview.apply
do file.save
see Saved
END
"$1" --drive steps.txt
grep -Fq '[-320, 72, 512]' rooms/plan.json
grep -Fq '[639, 0, 384]' rooms/plan.json
grep -Fq '[256, 0, -900]' rooms/plan.json
grep -Fq '[512, 216, -900]' rooms/plan.json
grep -Fq '[-256, 56, -1152]' rooms/plan.json
grep -Fq '"width": 40' rooms/plan.json
grep -Fq '"depth": 12' rooms/plan.json
grep -Fq '"texture": "tile315"' rooms/plan.json
cp rooms/plan.json framed.json
cat >rooms/plan.json <<'END'
{
  "start": {"at": [0, 0, 1280]},
  "exit": {"at": [0, 0, -1950], "angle": 180},
  "rooms": [
    {"name": "landing", "min": [-640, 0, 0], "max": [640, 576, 1536]},
    {"name": "vault", "bottom": 0, "top": 832, "corners": [[-896,-2048],[896,-2048],[896,-240],[-896,-64]]}
  ],
  "lights": [{"at": [0, 512, 512], "radius": 1500}]
}
END
cat >slant.txt <<'END'
size 1920 1080
open rooms
until Opened rooms
key Ctrl+Shift+B
move 1295,357
see Slanted wall, no frame
click 1295,357
see No frame here
see Slanted wall
picture slanted.png
do file.save
see Saved
END
"$1" --drive slant.txt
grep -q '"doors"' rooms/plan.json
if grep -q '"frame"' rooms/plan.json; then exit 1; fi
