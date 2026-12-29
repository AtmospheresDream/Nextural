#!/bin/bash
set -eu
"$1" --drive - <<'END'
size 1280 720
say the walk by key
do help.first
until 1 of 7
key Tab Enter
until 2 of 7
key Enter
until 3 of 7
key Tab
picture walk.png
key Enter
until 1 of 10
say each half of a step can be done for somebody
key Tab Tab
until Do it for me
key Tab
picture tab.png
key Enter
until At first everything
key Enter
until 2 of 10
key Enter
until in the middle of the room
key Enter
until 3 of 10
key Enter
until as in the game
key Enter
until 4 of 10
key Enter
until type 200
key Enter
until Press the Delete key
key Enter
until The lamp is gone.
key Enter
until 6 of 10
key Enter
until The player begins here.
key Enter
until 7 of 10
picture exit.png
key Enter
until at the wall
key Enter
until 8 of 10
key Enter
until in front of the player
key Enter
until 9 of 10
key Enter
until close to the exit
key Enter
until 10 of 10
say the chapters
key Tab Tab Enter
until That was your first map.
picture chapters.png
key Tab Enter
until 1 of 3
END
