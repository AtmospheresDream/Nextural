#!/bin/bash
set -eu
cat >rooms/plan.json <<'END'
{
  "rooms": [{"name":"first","min":[-512,0,-512],"max":[512,384,512],"sky":384}],
  "start": {"at":[0,0,384]}, "exit": {"at":[0,0,-480],"angle":180},
  "sky": {"light":[1,1,1]}
}
END
cat >sun.txt <<'END'
open rooms
until Opened rooms
click @column.map
click @values.lighting
click @popup.game
click @values.sun
see 000000
click @values.sun.colours.code
key Ctrl+A
type ffffff
key Enter
key Esc
click @values.sun
see ffffff
END
"$1" --drive sun.txt
