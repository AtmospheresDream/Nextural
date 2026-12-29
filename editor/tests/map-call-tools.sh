#!/bin/bash
set -eu
cp rooms/plan.json two-rooms
cat >rooms/plan.json <<'PLAN'
{
  "start": {"at": [0, 0, 1024]},
  "exit": {"at": [0, 0, -960], "angle": 180},
  "rooms": [
    {"name": "landing", "min": [-1024, 0, 0], "max": [1024, 832, 1536]},
    {"name": "vault", "min": [-1024, 0, -1024], "max": [1024, 832, -128]}
  ],
  "doors": [{"from": "landing", "to": "vault", "sends": 27}],
  "actors": [
    {"kind": "beast_hollow", "at": [-448, 160, -480], "wait": "hidden", "tag": 27, "editor": {"name": "Pair guard"}},
    {"kind": "jumpnode", "at": [-448, 160, -736], "lift": 96, "editor": {"name": "Pair node"}}
  ]
}
PLAN
"$1" --drive - <<'STEPS'
size 860 560
open rooms
until Opened rooms
click @column.map
see As in maps made with older
click @values.lighting
click @popup.game
until An older form of the Zortch light
do edit.undo
until As in maps made with older
click @values.lighting
click @popup.zortch
until As in the maps of the game
do edit.undo
until As in maps made with older
click @column.selected
do tool.texture
see Match...
picture texture.png
do tool.door
click @strip.frame
picture frame.png
do tool.select
key Ctrl+Shift+F
type 27
see 1 send it
see 1 wait for it
see Pair guard
picture caller.png
key Esc
key Ctrl+F
type Pair
see Choose all 2
click @find.all
key Ctrl+D
see 2 go down to the green marks
click @preview.apply
wait 250
key Ctrl+Shift+D
click @preview.cancel
miss Apply
key Ctrl+Shift+D
twice @strip.count
type 1
key Enter
twice @strip.step.0
type 512
key Enter
see Length 640.0
picture repeat.png
click @preview.apply
see 2 pieces added
do edit.undo
do edit.redo
do file.save
until Saved
key Ctrl+Shift+F
type 27
see 1 send it
see 2 wait for it
picture copies.png
STEPS
grep -Fq '[64, 0, -480]' rooms/plan.json
grep -Fq '[64, 0, -736]' rooms/plan.json
test "$(grep -o '"hidden"' rooms/plan.json | wc -l)" = 2
test "$(grep -oE '"lift" *: *96' rooms/plan.json | wc -l)" = 2

cp two-rooms rooms/plan.json
"$1" --drive - <<'STEPS'
size 1920 1080
open rooms
until Opened rooms
click 1251,232
hold Ctrl
click 1333,265
let Ctrl
do tool.connect
click 1340,223
key Esc
key Esc
do tool.select
click 1340,223
do edit.cut
do edit.paste
do edit.undo
do edit.redo
do file.save
until Saved
STEPS
test "$(grep -o 'toastcounter' rooms/plan.json | wc -l)" = 1
"$1" --drive - <<'STEPS'
size 1920 1080
open rooms
until Opened rooms
click 1347,230
see all are dead
STEPS

sed '/"kind": "beast_hollow"/s/"angle": 180/"angle": 180, "wait":"hidden", "tag":27/' two-rooms >rooms/plan.json
sed -i '/^scope =/a script = scripts/main.luau' rooms/mod.txt
mkdir -p rooms/scripts
echo 'on("map_start", function() world.trigger("27") end)' >rooms/scripts/main.luau
"$1" --drive - <<'STEPS'
size 1920 1080
open rooms
until Opened rooms
do tool.connect
click 1292,357
click 1251,232
do file.save
until Saved
STEPS
grep -q 'timed_trig' rooms/plan.json
"$1" --drive - <<'STEPS'
size 1920 1080
open rooms
until Opened rooms
key Ctrl+F
type Soda
click @find.all
do edit.delete
do edit.undo
do edit.redo
do view.reset
wait 250
click 1333,265
click @values.starts
key Up Up Enter
see stands there
do file.save
until Saved
STEPS
grep -q 'timed_trig' rooms/plan.json
"$1" --drive - <<'STEPS'
size 1920 1080
open rooms
until Opened rooms
click 1251,232
do edit.delete
do file.save
until Saved
STEPS
test "$(grep -o 'timed_trig' rooms/plan.json | wc -l)" = 0
