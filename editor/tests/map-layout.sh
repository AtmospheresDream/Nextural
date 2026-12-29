#!/bin/bash
set -eu
quarry=$1
check() {
    { echo 'size 1920 1080'; echo 'open rooms'; echo 'until Opened rooms'; cat; } > "$1.txt"
    "$quarry" --drive "$1.txt"
}

sed -i 's/"beast_[^"]*"/"vending"/g' rooms/plan.json
check scenery <<'TEST'
key Shift+T
click 521,303
see Vending 1
see -900
TEST
sed -i 's/"vending"/"crate"/g' rooms/plan.json
check crate <<'TEST'
key Shift+T
click 521,312
see Crate
see -900
TEST

cat >rooms/plan.json <<'PLAN'
{
  "start":{"at":[0,0,384]},
  "exit":{"at":[0,0,-480],"angle":180,"tag":27},
  "rooms":[
    {"name":"first","min":[-512,0,-512],"max":[512,384,512]},
    {"name":"east","min":[640,0,-512],"max":[1664,384,512]}
  ],
  "doors":[
    {"from":"first","to":"east","across":-240,"width":192,"editor":{"name":"Gate One"}},
    {"from":"first","to":"east","across":0,"width":192,"kind":"closedoor","editor":{"name":"Gate Two"}}
  ],
  "actors":[
    {"kind":"switch_8","at":[512,0,240],"angle":90,"sends":28,"set":{"dtag":"27"}},
    {"kind":"switch_8","at":[480,0,336],"angle":90,"set":{"dtag":27}}
  ]
}
PLAN
check tags <<'TEST'
key Ctrl+Shift+F
type 27
see 2 send it
see 1 wait for it
key Ctrl+A
type 28
see Nothing in this map uses
TEST
check gates <<'TEST'
key Ctrl+F
type Gate One
key Enter
key Ctrl+K
see Locked
key Ctrl+F
type Gate
see Choose all 0
TEST
check buttons <<'TEST'
key Ctrl+F
type Push button
click @find.all
see 2 things
key Ctrl+D
see 1 go down to the green marks
click @preview.apply
do file.save
until Saved
TEST
grep -Eq '\[512, *0, *240\]' rooms/plan.json
grep -Eq '\[511, *0, *336\]' rooms/plan.json

cat >rooms/plan.json <<'PLAN'
{
  "start":{"at":[0,0,384]},
  "exit":{"at":[0,0,-480],"angle":180},
  "rooms":[
    {"name":"first","min":[-512,0,-512],"max":[512,384,512]},
    {"name":"east","corners":[[552,-512],[1576,-512],[1576,512],[552,512]],"bottom":40,"top":424}
  ],
  "corridors":[{"from":"first","to":"east","width":256,"slope":true,"frame":{},"editor":{"name":"Slope"}}],
  "blocks":[
    {"min":[-270,128,-64],"max":[-100,144,64]},
    {"min":[-320,0,192],"max":[-256,128,256],"editor":{"name":"Rail A"}},
    {"min":[-64,0,-64],"max":[0,128,0],"editor":{"name":"Rail B"}},
    {"min":[-256,0,-256],"max":[-192,128,-192],"turn":45,"editor":{"name":"Corner"}}
  ],
  "surfaces":[{"min":[-300,120,-72],"max":[-90,155,72],"spec":"nocol"}],
  "movers":[{"min":[120,128,-64],"max":[268,144,64],"kind":"fakemover","texture":"tile315"}],
  "actors":[{"kind":"food_soda","at":[-192,215,0]},{"kind":"food_soda","at":[192,215,0]}]
}
PLAN
check slope <<'TEST'
key Ctrl+F
type Slope
key Enter
see Rim width
miss Slanted wall
TEST
check support <<'TEST'
key Ctrl+F
type Soda
click @find.all
key Ctrl+D
click @preview.apply
do file.save
until Saved
TEST
grep -Eq '\[-192, *0, *0\]' rooms/plan.json
grep -Eq '\[192, *0, *0\]' rooms/plan.json

for piece in Rail Corner; do
    length=452.5
    if [ "$piece" = Corner ]; then length=426.0; fi
    check "$piece" <<TEST
key Ctrl+F
type $piece
click @find.all
key Ctrl+Shift+D
twice @strip.count
type 2
key Enter
twice @strip.step.0
type 128
key Enter
twice @strip.step.2
type 128
key Enter
see Last +362.0
see Length $length
TEST
done
