#!/bin/bash
set -eu
cat >rooms/plan.json <<'MAP'
{
  "lighting":"normal",
  "rooms":[{"name":"hall","min":[-512,0,-512],"max":[512,512,512]}],
  "start":{"at":[0,0,384]},
  "exit":{"at":[0,0,-480],"angle":180},
  "lights":[{"at":[0,448,0],"size":160,"lamp":"lightsquare","color":[0.4,0.6,1]}]
}
MAP
"$1" --drive - <<'STEPS'
size 1600 1000
look sandstone
open rooms
until Opened rooms
key Ctrl+F
click @find.group
click @popup.lights
click @find.all
see Shaft
click @values.shaft
click @popup.off
click @values.shaft
click @popup.automatic
click @values.shaft
click @popup.on
picture shaft-plan.png
click @tab.3d
wait 1000
picture shaft-hidden.png
click @view.shown
click @shown.light
click @shown.lamp
key Esc
picture shaft.png
eye 0 141 40 0 0
wait 100
picture shaft-inside.png
eye 0 141 40 0 74
wait 100
picture shaft-up.png
do file.save
see Saved
STEPS
grep -Eq '"shaft":[[:space:]]*true' rooms/plan.json
