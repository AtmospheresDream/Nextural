#!/bin/bash
set -u
quarry=$1
names=rooms/scripts/names/rooms.luau
printf 'size 1920 1080\nopen rooms\nuntil Opened\ndo view.script\nclick @script.this-map\nclick @script.text\ntype x\nwait 300\ndo file.save\nuntil Saved\n' >first.txt
"$quarry" --drive first.txt || exit 1
grep -q '"Brute".*create(448, ' "$names" || { echo "no names were written"; exit 1; }
sed -i '/beast_brute/s/448/320/' rooms/plan.json
printf 'open rooms\nuntil Opened\nmiss Two Rooms*\ndo file.save\nuntil Saved\nmiss Two Rooms*\n' >second.txt
"$quarry" --drive second.txt || exit 1
grep -q '"Brute".*create(320, ' "$names" || { echo "the names have the old place"; exit 1; }
