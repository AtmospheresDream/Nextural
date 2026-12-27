#!/bin/bash
set -u
quarry=$1
printf 'size 1920 1080\nopen rooms\nuntil Opened\nclick 1251,232\nkey Right\nuntil Two Rooms*\npicture moved.png\nwait 60000\n' >first.txt
printf 'until Go on with the work\npicture asked.png\nclick @question.go-on\nuntil Two Rooms*\nsee The work from last time is back\ndo file.save\nsee Saved\n' >second.txt
printf 'wait 200\nmiss Go on\n' >third.txt
sum() { sha256sum <rooms/plan.json; }
old=$(sum)
"$quarry" --drive first.txt &
first=$!
for _ in $(seq 400); do
  [ ! -e moved.png ] || break
  sleep 0.1
done
[ -e moved.png ] || { echo "nothing was moved"; kill "$first"; exit 1; }
sleep 3
{ kill -KILL "$first" && wait "$first"; } 2>/dev/null
[ "$(sum)" = "$old" ] || { echo "a crash changed the file"; exit 1; }
"$quarry" --drive second.txt || exit 1
[ "$(sum)" != "$old" ] || { echo "the work was not saved"; exit 1; }
"$quarry" --drive third.txt
