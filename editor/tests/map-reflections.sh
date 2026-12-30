#!/bin/bash
set -eu
cat >rooms/plan.json <<'END'
{
  "lighting":"high",
  "floor":"tile157","wall":"tile514","ceiling":"tile124",
  "ambient":[0.04,0.05,0.07],"lightmap":512,
  "start":{"at":[0,0,384]},
  "exit":{"at":[0,0,-448],"angle":180,"label":"leave"},
  "rooms":[{"name":"room","min":[-512,0,-512],"max":[512,448,512],"faces":{"floor":{"reflection":22,"roughness":30}}}],
  "lights":[
    {"at":[-188,336,-256],"color":[1.0,0.34,0.11],"radius":580,"size":144,"lamp":"orangelight"},
    {"at":[188,336,-256],"color":[0.25,0.62,1.0],"radius":580,"size":144,"lamp":"bluelight1"}
  ]
}
END
"$1" --drive - <<'END'
size 1280 800
look sandstone
open rooms
until Opened rooms
click @tab.3d
eye 0 141 384 0 0
wait 1500
picture reflections.png
click 574,590
click 574,590
picture side.png
see Reflection
see 22%
click @values.reflection
click @popup.0
see 0%
click @values.roughness
click @popup.70
see 70%
do edit.undo
see 30%
do edit.undo
see 22%
do map.properties
see Reflections
see 25
twice @values.reflections.0
key Ctrl+A
type 0
key Enter
picture dry.png
do edit.undo
see 25
twice @values.reflections.0
key Ctrl+A
type 100
key Enter
see 100
do file.save
until Saved
report
END
grep -Eq '"reflections"[[:space:]]*:[[:space:]]*100([,}]|$)' rooms/plan.json
