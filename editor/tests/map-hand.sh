#!/bin/bash
set -eu
cat >rooms/plan.json <<'END2'
{
  "start": {"at": [128, 0, 128], "angle": 0},
  "exit": {"at": [512, 96, 0], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "hall", "min": [0, 0, 0], "max": [1024, 384, 1024]},
    {"name": "office", "min": [0, 512, 0], "max": [1024, 896, 1024]},
    {"name": "dock", "min": [-1024, 0, 1536], "max": [1024, 768, 2560]}
  ],
  "corridors": [{"from": "hall", "to": "dock"}]
}
END2
cat >steps.txt <<'END2'
size 1920 1080
open rooms
until Opened rooms
click 700,740
see office
do tool.room
drag 1465,180 1541,257
wait 200
picture hand.png
click @values.name
key Ctrl+A
type furnace
key Enter
wait 100
key Enter
wait 200
picture room.png
do tool.block
drag 1330,200 1360,230
wait 200
click @values.name
key Ctrl+A
type Crate
key Enter
wait 100
key Enter
wait 200
see Crate
key F7
until , checked
miss nknown
picture kept.png
do file.save
see Saved
END2
"$1" --drive steps.txt
tr -d ' \n' <rooms/plan.json >flat.txt
grep -q '"from":"hall","to":"furnace"' flat.txt
grep -q '"editor":{"name":"Crate"}' flat.txt
