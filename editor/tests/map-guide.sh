#!/bin/bash
set -eu
mkdir -p yard
cat >yard/mod.txt <<'END'
format = 1
id = first_steps
title = First Steps
version = 1.0.0
scope = campaign

[campaign first]
title = First Steps
episode = one

[episode one]
title = One
maps = yard ending

[map yard]
title = Yard
END
echo '{}' >yard/yard.json
cat >steps.txt <<'END'
size 1920 1080
open yard
until Yard
see A first room
see Drag a box in the view Top
drag 1100,250 1400,400
see New room
see room 1
key Enter
wait 300
see Click a place in the room
see Next: Say where the player starts
drag 1150,325 1200,325
see Next: Put in the exit
click 1385,325
see Pick one in the list
click 1300,300
see Gunbot
picture enemy.png
key Esc
key Esc
see Starts the map in the game
picture done.png
do view.problems
until , checked
see Nothing is wrong
click @guide.close
miss A first room
do file.save
see Saved
END
"$1" --drive steps.txt
grep -qE '"start": \{"at": \[-8[0-9]+, 0, -[0-9]+\], "angle": 270' yard/yard.json
grep -q '"kind": "beast_gunbot"' yard/yard.json
grep -q '"exit": {' yard/yard.json
grep -q '"lights": \[' yard/yard.json
