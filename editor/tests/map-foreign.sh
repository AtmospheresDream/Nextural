#!/bin/bash
set -u
quarry=$1
printf 'size 1920 1080\nopen rooms\nuntil Opened\nclick 1251,232\nkey Right\nuntil Two Rooms*\npicture moved.png\nwait 60000\n' >first.txt
printf 'until Go on with the work\nclick @question.go-on\nuntil Two Rooms*\ndo file.save\nuntil Whose changes stay?\npicture asked.png\n' >second.txt
"$quarry" --drive first.txt &
first=$!
for _ in $(seq 300); do
  [ ! -e moved.png ] || break
  sleep 0.1
done
[ -e moved.png ] || { echo "nothing was moved"; kill "$first"; exit 1; }
sleep 3
{ kill -KILL "$first" && wait "$first"; } 2>/dev/null
sed -i 's/"radius": [0-9]*/"radius": 777/' rooms/plan.json
new=$(sha256sum <rooms/plan.json)
"$quarry" --drive second.txt || exit 1
[ "$(sha256sum <rooms/plan.json)" = "$new" ] || { echo "the changes of somebody else are gone"; exit 1; }
