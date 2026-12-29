#!/bin/bash
set -u
quarry=$1
names=rooms/scripts/names/rooms.luau
no_harm() {
  ! grep -rq "deleted" rooms/scripts || { echo "$1: names are marked as deleted"; exit 1; }
  grep -q '"Hollow 2"' "$names" || { echo "$1: a name is gone"; exit 1; }
}
cat >one.txt <<'END2'
size 1920 1080
open rooms
until Opened rooms
click 1251,232
do view.script
click @piece.dies
wait 1500
do file.save
see Saved
do map.campaign
twice @campaign.maps.1
wait 1500
do map.campaign
twice @campaign.maps.1
wait 1500
picture back.png
miss Two Rooms*
END2
"$quarry" --drive one.txt || exit 1
no_harm "opened again"
cat >two.txt <<'END2'
size 1920 1080
open rooms
until Opened rooms
click 1251,232
key Right
wait 900
picture two.png
wait 60000
END2
"$quarry" --drive two.txt &
own=$!
until [ -e two.png ] || ! kill -0 "$own" 2>/dev/null; do sleep 0.1; done
sleep 0.5
{ kill -KILL "$own" && wait "$own"; } 2>/dev/null
cat >three.txt <<'END2'
size 1920 1080
until Go on with the work
click @question.go-on
until The work from last time is back
wait 1500
do file.save
wait 300
quit
END2
"$quarry" --drive three.txt || exit 1
no_harm "after a crash"

mkdir -p rooms/maps/map_rooms
cp back.png rooms/maps/map_rooms/wall.png
echo "my notes" >rooms/maps/map_rooms/notes.txt
cat >four.txt <<'END2'
size 1920 1080
open rooms
until Opened rooms
do map.campaign
until 1  Two Rooms
do map.new
until A lamp
type Cellar
key Enter
until Cellar is made
picture cellar.png
see Cellar* - Two Rooms
miss Add this map to mod.txt
do map.campaign
until 2  Cellar
see 1  Two Rooms
picture both.png
click @campaign.maps.1
key Del
until 1  Cellar
picture gone.png
miss 1  Two Rooms
wait 600
do file.close
until Save the changes
click @question.do-not-save
wait 500
END2
"$quarry" --drive four.txt || exit 1
for file in rooms/plan.json rooms/maps/map_rooms/wall.png rooms/maps/map_rooms/notes.txt; do
  [ -e "$file" ] || { echo "$file is gone without a save"; exit 1; }
done
[ ! -e rooms/maps/map_cellar/plan.txt ] || { echo "the new map was saved"; exit 1; }
