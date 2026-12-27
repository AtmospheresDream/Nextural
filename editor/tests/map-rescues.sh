#!/bin/bash
set -u
quarry=$1
mkdir one two alone
cp rooms/mod.txt rooms/plan.json one/
cp rooms/mod.txt rooms/plan.json two/
sed -i 's/^title = Two Rooms/title = Second Mod/' two/mod.txt
cp rooms/plan.json alone/
sum() { sha256sum <"$1"; }
old=$(sum rooms/plan.json)
crash() {
  printf 'size 1920 1080\nopen %s\nuntil Opened\nclick 1251,232\nkey Right\nwait 600\npicture %s\nwait 60000\n' "$1" "$2.png" >"$2.txt"
  "$quarry" --drive "$2.txt" &
  eval "$2=$!"
}
gone() {
  for _ in $(seq 400); do
    [ ! -e "$2.png" ] || break
    sleep 0.1
  done
  [ -e "$2.png" ] || echo "nothing was moved in $2"
  sleep 1
  { kill -KILL "$1" && wait "$1"; } 2>/dev/null
}
crash one first
crash two second
gone "$first" first
gone "$second" second
cat >steps.txt <<'END2'
until Go on with the work
click @question.go-on
until The work from last time is back
until Go on with the work
click @question.go-on
until Save the changes
picture both.png
click @question.save
until The work from last time is back
miss Go on with the work
do file.save
see Saved
END2
"$quarry" --drive steps.txt || exit 1
for mod in one two; do
  [ "$(sum "$mod/plan.json")" != "$old" ] || { echo "the work in $mod is lost"; exit 1; }
done
crash alone/plan.json third
gone "$third" third
printf 'until Go on with the work\nkey Esc\nuntil Quarry asks for it again\nmiss Go on\n' >later.txt
"$quarry" --drive later.txt || exit 1
printf 'until Go on with the work\nclick @question.go-on\nuntil The work from last time is back\npicture alone.png\ndo file.save\nsee Saved\n' >alone.txt
"$quarry" --drive alone.txt || exit 1
[ "$(sum alone/plan.json)" != "$old" ] || { echo "the work on a plan alone is lost"; exit 1; }
printf 'wait 200\nmiss Go on\n' >last.txt
"$quarry" --drive last.txt
