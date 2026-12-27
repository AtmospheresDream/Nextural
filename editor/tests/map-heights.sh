#!/bin/bash
set -eu
mkdir -p tower
cat >tower/mod.txt <<'END2'
format = 1
id = tower
title = Tower
version = 1.0.0
scope = campaign

[campaign tower]
title = Tower
episode = one

[episode one]
title = One
maps = tower ending

[map tower]
title = Tower
END2
cat >tower/tower.json <<'END2'
{"rooms": [
  {"name": "hall", "min": [-512, 0, -512], "max": [512, 768, 512]},
  {"name": "gallery", "min": [640, 320, -256], "max": [1152, 704, 256]}],
 "start": {"at": [0, 0, 0]},
 "exit": {"at": [1000, 416, 200]},
 "lights": [{"at": [0, 600, 0], "radius": 900}, {"at": [900, 600, 0], "radius": 900}]}
END2
cat >steps.txt <<'END2'
size 1920 1080
open tower
until Opened tower
do tool.door
move 1388,330
wait 100
picture over.png
see Balcony
click 1388,330
see Too steep for steps
see Balcony to gallery
wait 300
picture made.png
do view.problems
until , checked
miss too steep
picture problems.png
do edit.undo
click @strip.door
click @popup.balcony
click 1388,330
see New balcony
do file.save
see Saved
END2
"$1" --drive steps.txt
grep -q '"glass": "none"' tower/tower.json
grep -q '"sill": 0' tower/tower.json
