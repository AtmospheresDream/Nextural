#!/bin/bash
set -u
quarry=$1
printf 'size 1920 1080\nopen rooms\nuntil Opened\nclick 1251,232\nkey Right\nuntil Two Rooms*\npicture moved.png\nwait 60000\n' >first.txt
printf 'until Go on with the work\nclick @question.go-on\nuntil Two Rooms*\nsee The work from last time is back\nsee plan.json cannot be read\npicture back.png\ndo file.save\nuntil Whose changes stay?\nclick @question.mine\nuntil Saved\n' >second.txt
"$quarry" --drive first.txt &
first=$!
for _ in $(seq 300); do
  [ ! -e moved.png ] || break
  sleep 0.1
done
[ -e moved.png ] || { echo "nothing was moved"; kill "$first"; exit 1; }
sleep 3
{ kill -KILL "$first" && wait "$first"; } 2>/dev/null
old=$(wc -c <rooms/plan.json)
printf '{"rooms": [' >rooms/plan.json
"$quarry" --drive second.txt || exit 1
[ "$(wc -c <rooms/plan.json)" -ge $((old - 20)) ] || { echo "the work is not in the file"; exit 1; }
