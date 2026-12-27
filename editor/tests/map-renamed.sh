#!/bin/bash
set -u
quarry=$1
mkdir -p rooms/maps/map_rooms
mv rooms/plan.json rooms/maps/map_rooms/plan.txt
printf 'size 1920 1080\nopen rooms\nuntil Opened\nclick 1251,232\nkey Right\npicture moved.png\nuntil maps/map_rooms/plan.txt is now maps/map_vault/plan.txt\npicture there.png\nmiss Whose changes stay?\nsee Two Rooms*\ndo file.save\nuntil Saved\nmiss Two Rooms*\n' >steps.txt
"$quarry" --drive steps.txt &
own=$!
for _ in $(seq 300); do
  [ ! -e moved.png ] || break
  sleep 0.1
done
mv rooms/maps/map_rooms rooms/maps/map_vault
before=$(sha256sum <rooms/maps/map_vault/plan.txt)
sed -i 's/\[map rooms\]/[map vault]/; s/^maps = rooms/maps = vault/' rooms/mod.txt
wait "$own" || exit 1
[ ! -e rooms/maps/map_rooms ] || { echo "the old folder is there again"; exit 1; }
[ "$(sha256sum <rooms/maps/map_vault/plan.txt)" != "$before" ] || { echo "the work is not in the map"; exit 1; }
