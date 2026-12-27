#!/bin/bash
set -u
quarry=$1
usual=rooms/maps/map_rooms
mkdir -p "$usual"
cp rooms/plan.json second.json
sed -i 's/"radius": [0-9]*/"radius": 777/' second.json
printf 'size 1920 1080\nopen rooms\nuntil Opened\nclick 1251,232\nkey Right\npicture moved.png\nuntil plan.json is now maps/map_rooms/plan.txt\npicture there.png\ndo file.save\nuntil Saved\npicture saved.png\nuntil Whose changes stay?\npicture asked.png\nclick @question.theirs\n' >steps.txt
"$quarry" --drive steps.txt &
own=$!
comes() {
  for _ in $(seq 300); do
    [ ! -e "$1" ] || return 0
    sleep 0.1
  done
  echo "$1 never came"
  kill "$own"
  exit 1
}
comes moved.png
sleep 1.5
mv rooms/plan.json "$usual/plan.txt"
comes saved.png
[ ! -e rooms/plan.json ] || { echo "it was saved into the old place"; exit 1; }
mv "$usual/plan.txt" rooms/plan.json
sleep 2.5
cp second.json "$usual/plan.txt"
wait "$own" || exit 1
printf 'open rooms\nuntil has two plans\npicture two.png\n' >again.txt
"$quarry" --drive again.txt
