#!/bin/bash
set -eu
mkdir game
touch game/Zortch.exe
"$1" --drive - <<'STEPS'
size 860 560
see Zortch was not found. Choose Tools, Folder of Zortch.
open rooms
until Opened rooms
see Zortch was not found. Choose Tools, Folder of Zortch.
picture least.png
size 1280 720
see Zortch was not found. Choose Tools, Folder of Zortch.
picture normal.png
answer game
click @status.game
until Zortch is there
miss Zortch was not found
STEPS

mkdir -p "$HOME/.local/share/Steam/steamapps/common/Zortch"
touch "$HOME/.local/share/Steam/steamapps/common/Zortch/Zortch.exe"
"$1" --drive - <<'STEPS'
open rooms
until Opened rooms
miss Zortch was not found
STEPS
