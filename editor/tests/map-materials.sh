#!/bin/bash
set -eu
cat >rooms/plan.json <<'END'
{
  "rooms":[{"name":"first","min":[-512,0,-512],"max":[512,384,512]}],
  "start":{"at":[0,0,384]},
  "pictures":[{"name":"beam","kind":"fall","dark":[0.02,0.03,0.05],"bright":[0.05,0.08,0.16]}],
  "movers":[
    {"kind":"addmover","texture":"beam","min":[-240,0,0],"max":[240,380,128]},
    {"kind":"maskmover","texture":"rustfencemask","min":[-240,0,-192],"max":[240,200,-184]},
    {"kind":"hardglass","texture":"glass","min":[40,0,-64],"max":[240,200,-56]}
  ]
}
END
"$1" --drive - <<'END'
size 1280 720
look sandstone
open rooms
until Opened rooms
click @tab.3d
wait 500
picture materials.png
report
END
