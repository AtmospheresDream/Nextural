#!/bin/bash
set -eu
cat >steps.txt <<'END2'
size 1920 1080
open rooms
until Opened rooms
eye
drag 1295,495 1335,455
eye
picture moved.png
press 1295,495
release
click 1251,232
do view.go
wait 200
eye
drag 1296,340 by:32,0
see across +64
do edit.undo
drag 460,815 by:32,0
see across +64
do edit.undo
eye
key Esc
wait 100
miss When it dies
click @column.map
see Default textures
click 1296,340
see When it dies
miss Default textures
click @column.map
see Default textures
do tool.texture
miss Default textures
see tile157
key Esc
key Esc
do view.reset
open rooms/mod.txt
until Opened rooms
do tool.room
drag 1450,300 1520,304
key Enter
do view.go
do tool.thing
move 440,780
move 450,790
move 1290,780
move 1292,790
see room 3
picture thin.png
do file.close
until Save the changes
click @question.do-not-save
END2
"$1" --drive steps.txt >said.txt || { cat said.txt; exit 1; }
cat said.txt
