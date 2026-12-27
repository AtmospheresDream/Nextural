#!/bin/bash
set -eu
mkdir -p rooms/maps/map_b rooms/scripts
cp rooms/plan.json rooms/maps/map_b/plan.txt
mv rooms/plan.json original
printf '[episode one]\nmaps = a b ending\n[map a]\ndir = maps/map_b\n[map b]\nbgm = zortch88\n' >rooms/mod.txt
printf 'print("a")\n' >rooms/scripts/a.luau
printf 'print("b")\n' >rooms/scripts/b.luau
"$1" --drive - <<'DRIVE'
size 1920 1080
open rooms
until Opened
do map.campaign
until Check,
click @campaign.maps.2
key F4
see scripts/b.luau
see "b"
click @script.text+200,20
key Ctrl+A
type local changed = 3
key Ctrl+S
until Saved
do map.campaign
click @campaign.maps.1
key F4
see scripts/a.luau
see "a"
do edit.undo
until scripts/b.luau
see "b"
do edit.redo
until changed
do map.campaign
click @campaign.maps.2
do map.new
type Copy
wheel -8 @fresh.starts.1
click @fresh.starts.8
key Enter
until Copy is made
do map.campaign
click @campaign.maps.2
key Del
until b is removed
do edit.undo
until Undone: Remove b
do edit.redo
do file.save
until Saved
DRIVE
grep -qx 'maps = a copy ending' rooms/mod.txt
grep -qx 'bgm = zortch88' rooms/mod.txt
grep -qx 'local changed = 3' rooms/scripts/b.luau
grep -qx 'print("a")' rooms/scripts/a.luau
cmp original rooms/maps/map_b/plan.txt
