#!/bin/bash
set -eu
"$1" --drive - <<'END'
size 1280 720
look inside
do help.first
until 1 of 8
key Tab
until Do it for me
picture tab.png
key Tab Enter
until 2 of 8
key Enter
until 3 of 8
key Enter
until 4 of 8
picture start.png
key Enter
until 5 of 8
key Enter
until 6 of 8
key Enter
until 7 of 8
key Enter
until 8 of 8
key Tab Tab Tab
picture play.png
key Enter
until What next?
key Tab
picture next.png
key Enter
until 1 of 3
key Tab Tab
until Do it for me
key Tab Enter
until 2 of 3
key Enter
until 3 of 3
key Enter
until What next?
key Tab Tab Enter
until 1 of 2
key Tab Tab
until Do it for me
key Tab Enter
until 2 of 2
key Enter
until What next?
key Tab Tab Tab Enter
until 1 of 2
key Ctrl+S
until 2 of 2
key Esc
until You find this tour again under Help
do view.problems
until , checked
see Nothing is wrong
END
plan=$HOME/nextural-mods/my_first_map/maps/map_first/plan.txt
grep -q '"from": "room 1", "to": "room 2"' "$plan"
