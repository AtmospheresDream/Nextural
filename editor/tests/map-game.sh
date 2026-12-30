#!/bin/bash
set -eu
mkdir game
touch game/Zortch.exe
"$1" --drive - <<'STEPS'
size 860 560
see Zortch was not found. Choose Tools, Folder of Zortch.
open rooms
until Opened rooms
until Zortch was not found. Choose Tools, Folder of Zortch.
picture least.png
size 1280 720
until Zortch was not found. Choose Tools, Folder of Zortch.
picture normal.png
answer game
until Zortch was not found. Choose Tools, Folder of Zortch.
click @status.game
until Found Zortch.
miss Zortch was not found
STEPS

mkdir -p "$HOME/.local/share/Steam/steamapps/common/Zortch"
touch "$HOME/.local/share/Steam/steamapps/common/Zortch/Zortch.exe"
"$1" --drive - <<'STEPS'
open rooms
until Opened rooms
miss Zortch was not found
STEPS

mkdir script
printf 'format = 1\nid = script\ntitle = Script\nversion = 1.0.0\n' >script/mod.txt
"$1" --drive - <<'STEPS'
open script
until Opened script
do map.play-all
until This mod has no maps to play.
STEPS
