#!/bin/bash
set -eu
cat >rooms/plan.json <<'END2'
{
  "start": {"at": [128, 256, 128], "angle": 0},
  "exit": {"at": [1600, 96, 0], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "up", "min": [0, 256, 0], "max": [768, 640, 768]},
    {"name": "low", "min": [1024, 0, 0], "max": [2048, 384, 768]},
    {"name": "side", "min": [0, 256, 896], "max": [768, 640, 1408]}
  ],
  "corridors": [{"from": "up", "to": "low", "width": 256}],
  "doors": [{"from": "up", "to": "side", "kind": "keydoor_red"}],
  "actors": [
    {"kind": "food_soda", "at": [256, 256, 256]},
    {"kind": "item_redkey", "at": [512, 256, 512]},
    {"kind": "food_burger", "at": [1280, 256, 256]}
  ]
}
END2
cat >steps.txt <<'END2'
size 1920 1080
open rooms
until Opened rooms
key F7
until Hangs 256 above the floor. A jump is 145 high.
see Looks like a door without a key. The player cannot see that it needs the red key.
see Door to side, red key
picture hangs.png
click @checks.mend
wait 400
click @checks.mend
until Nothing is wrong with this map.
key F7
wait 200
picture mended.png
click 1086,215
see Soda
drag 1086,215 1420,215
wait 200
picture low.png
do file.save
see Saved
END2
"$1" --drive steps.txt
tr -d ' \n' <rooms/plan.json >flat.txt
grep -q '"kind":"food_soda","at":\[[0-9]*,0,[0-9]*\]' flat.txt
grep -q '"kind":"food_burger","at":\[1280,0,256\]' flat.txt
grep -q '"panel":"keydoor3"' flat.txt
