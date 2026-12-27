#!/bin/bash
set -eu
quarry=$1
mkdir -p rooms/scripts rooms/gamedata
sed -i '/^scope =/a script = scripts/main.luau\ngamedata = gamedata/balance.gd, gamedata/last.gd' rooms/mod.txt
echo 'on("map_start", function() world.trigger("1") end)' >rooms/scripts/main.luau
printf '[beast_minibrute]\nhealth = 275 # test\n' >rooms/gamedata/balance.gd
printf '[beast_minibrute]\nhealth *= 0.5\n' >rooms/gamedata/last.gd
sed -i '/"actors": \[/a\    {"kind":"switch_8","at":[0,0,500],"sends":77},\n    {"kind":"trigsound","at":[0,0,760],"tag":77,"set":{"wname":"door5"}},' rooms/plan.json
cp rooms/plan.json original
for how in paste drag cut; do
  cp original rooms/plan.json
  cat >steps.txt <<'STEPS'
size 1920 1080
open rooms
until Opened rooms
click 1245,460
see landing
STEPS
  case "$how" in
    paste) printf 'do edit.copy\ndo edit.paste\n' ;;
    drag) printf 'hold Shift\ndrag 1245,460 by:200,0\nlet Shift\n' ;;
    cut) printf 'do edit.cut\ndo edit.paste\n' ;;
  esac >>steps.txt
  cat >>steps.txt <<'STEPS'
do edit.undo
do edit.redo
do file.save
until Saved
STEPS
  "$quarry" --drive steps.txt
  numbers=$(grep -oE '"(sends|tag)" *: *[0-9]+' rooms/plan.json | sed 's/.*: *//' | sort -n | xargs)
  echo "$how $numbers"
  if [ "$how" = cut ]; then
    [ "$numbers" = '77 77' ]
    [ "$(grep -o gun_shotgun rooms/plan.json | wc -l)" = 1 ]
  else
    [ "$numbers" = '2 2 77 77' ]
  fi
done
"$quarry" --drive - <<'STEPS'
size 1920 1080
open rooms
until Opened rooms
do tool.thing
click @shelf.find
type small brute
move @shelf.list.0
wait 850
see Small brute, 137.5 health. Fires small bullets
STEPS
