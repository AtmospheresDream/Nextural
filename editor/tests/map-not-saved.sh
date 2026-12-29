#!/bin/bash
set -eu
trap 'chmod u+w rooms' EXIT
mkfifo steps
"$1" --drive - < steps > said &
quarry=$!
exec 3> steps
cat >&3 <<'END'
size 1280 720
look sandstone
open rooms
until Opened rooms
do tool.light
click @view.1
key Enter
wait 200
say ready
END
for _ in $(seq 100); do grep -q ready said && break; sleep 0.1; done
chmod a-w rooms
cat >&3 <<'END'
do file.save
until Not saved
picture sandstone.png
look classic
see Not saved
picture classic.png
END
exec 3>&-
wait "$quarry"
