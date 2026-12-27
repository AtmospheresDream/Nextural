#!/bin/bash
set -u
quarry=$1
cp -r rooms two
drive() {
  printf 'size 1920 1080\nopen rooms\nuntil Opened\nsay ready\n%b' "$1" >steps.txt
  "$quarry" --drive steps.txt >said.txt 2>&1 &
  job=$!
  for _ in $(seq 200); do
    grep -q ready said.txt && break
    sleep 0.05
  done
}
done_well() {
  wait "$job" || { cat said.txt; exit 1; }
}
change() { sed -i "s/\"name\": \"$1\"/\"name\": \"$2\"/; s/\"$1\"/\"$2\"/g" rooms/plan.json; }

drive 'until cellar\nsee changed outside\ndo edit.undo\nuntil vault\nmiss cellar\ndo edit.redo\nuntil cellar\nmiss Two Rooms*\n'
change vault cellar
done_well

drive 'click 1251,232\nkey Right\nuntil Whose changes stay\npicture whose.png\nclick @question.mine\ndo file.save\nsee Saved\nsee cellar\n'
sleep 1.5
change cellar attic
done_well
grep -q '"cellar"' rooms/plan.json || { echo "my own changes were not written"; exit 1; }
grep -rq '"attic"' "$XDG_DATA_HOME/quarry/copies" || { echo "no copy of the other changes"; exit 1; }

drive 'click 1251,232\nkey Right\nuntil Whose changes stay\nclick @question.theirs\nuntil attic\nmiss Two Rooms*\ndo edit.undo\nuntil cellar\nsee Two Rooms*\n'
sleep 1.5
change cellar attic
done_well

rm -rf "$XDG_DATA_HOME/quarry"
cp two/*.json rooms/
drive 'click 1251,232\nkey Right\ndo map.campaign\nwait 600\ntwice @campaign.maps.2\nuntil Parts* - Two Rooms\nwait 300\nclick 1320,239\nkey Right\nwait 300\nsay both\nuntil Whose changes stay\nkey Esc\nwait 100\nuntil Whose changes stay\nkey Esc\nwait 200\ndo file.save\nuntil parts.json was changed\nclick @question.mine\nuntil plan.json was changed\npicture second.png\nclick @question.theirs\nuntil Saved\nmiss Whose\n'
for _ in $(seq 200); do
  grep -q both said.txt && break
  sleep 0.05
done
sed -i 's/"name": "/"name": "their /' rooms/plan.json rooms/parts.json
done_well
grep -q '"their ' rooms/plan.json || { echo "the other program lost its map"; exit 1; }
grep -q '"their ' rooms/parts.json && { echo "my own map was not written"; exit 1; }
exit 0
