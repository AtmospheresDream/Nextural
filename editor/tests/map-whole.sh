#!/bin/bash
set -u
quarry=$1
mkdir mods
cat >build.txt <<END
size 1920 1080
click @welcome.new
type The Vault
click @fresh.folder
key Ctrl+A
type $PWD/mods
click @fresh.starts.0
click @fresh.go
until Drag a box in Top
drag 1190,341 1394,474
click @values.name
key Ctrl+A
type hall
click @values.size.2
key Ctrl+A
type 512
key Enter
key Enter
wait 300
do tool.room
drag 1190,136 1394,321
wait 200
key Enter
wait 300
drag 1550,200 by:0,88 middle
drag 1251,153 1333,204
click @values.name
key Ctrl+A
type vault
key Enter
key Enter
wait 200
do tool.thing
click @shelf.find
type player start
key Enter
drag 1241,547 1241,500
wait 200
click @shelf.find
key Ctrl+A
type exit
key Enter
click 1292,157
wait 300
do tool.block
drag 1333,501 1394,562
click @values.size.2
key Ctrl+A
type 192
key Enter
key Enter
wait 200
do tool.lift
drag 1302,521 1333,552
wait 200
key Enter
wait 200
do tool.thing
click @shelf.find
type red key
key Enter
click 1364,532
wait 200
do tool.select
click 1292,419
wait 200
click @values.opens
wait 100
click @popup.needs-red-key
wait 100
do tool.thing
click @shelf.find
key Ctrl+A
type shotgun
wait 100
key Enter
click 1211,480
click @shelf.find
key Ctrl+A
type sawbot
key Enter
drag 1231,270 1231,330
drag 1352,270 1352,330
click @shelf.find
key Ctrl+A
type brute
key Enter
wait 100
drag 1292,260 1292,330
wait 200
key Esc
key F4
wait 200
click @piece.dies
click @piece.open
wait 200
click @popup.click-it-in-a-view
click 1292,214
wait 500
click @piece.say
type The vault is open.
wait 600
key Esc
key F4
key Shift+A
wait 300
click @browser.find
type tile157
wait 500
click @browser.tiles.0
click @strip.wall
click 700,220 right
see tile157 is on hall, east
key Shift+L
click 1230,370
wait 300
key Esc
picture built.png
do view.problems
until , checked
see Nothing is wrong with this map
do view.problems
key Ctrl+S
until Saved
miss The Vault*
END
cat >again.txt <<END
size 1920 1080
open mods/the_vault
until Opened the_vault
do view.problems
until , checked
see Nothing is wrong with this map
do view.problems
wait 300
picture again.png
click 1292,419
click @values.name
key Ctrl+A
type the red door
key Enter
key Ctrl+S
until Saved
wait 1200
do edit.undo
key Ctrl+S
until Saved
miss The Vault*
END
"$quarry" --drive build.txt || exit 1
cp -r mods/the_vault first
"$quarry" --drive again.txt || exit 1
diff -r first mods/the_vault || { echo "opening and saving changed the files"; exit 1; }
"$quarry" --drive - <<'END' || exit 1
size 1920 1080
open mods/the_vault
until Opened the_vault
wait 300
click 1294,396
click @values.opens
click @popup.waits-for-signal
see Waits for signal
do edit.undo
see Needs red key
miss The Vault*
do edit.redo
do file.save
until Saved
END
grep -E '"kind": "destpathvator_trig".*"from": "hall".*"tag": 2[},]' mods/the_vault/maps/map_first/plan.txt
