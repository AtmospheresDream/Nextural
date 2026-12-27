#!/bin/bash
set -u
quarry=$1
drive() {
  printf 'size 1920 1080\nopen rooms\nuntil Opened\n%b' "$1" >steps.txt
  "$quarry" --drive steps.txt >said.txt 2>&1 &
  job=$!
}
comes_to() {
  for _ in $(seq 400); do
    grep -q "$1" said.txt && return
    sleep 0.05
  done
  cat said.txt
  exit 1
}
done_well() {
  wait "$job" || { cat said.txt; exit 1; }
}
drive 'click 1251,232\nkey Right\nuntil Two Rooms*\nclick @values.place.0\nkey Ctrl+A\ntype -2\nsay typing\nuntil plan.json was changed by another program too\nmiss Whose changes stay\ntype 56\nkey Space\nwait 1500\nmiss Whose changes stay\nkey Enter\nuntil Whose changes stay\npicture waits.png\nkey Space\nkey Enter\ntype abc\nwait 200\nsee Whose changes stay\nclick @question.mine\nsee -256\ndo file.save\nuntil Saved\nsay again\nuntil cellar\ndo view.problems\nclick 1251,232\nkey Right\nuntil Two Rooms*\nclick @values.name\ntype Mine\nsay third\nuntil by another program too\nkey Ctrl+S\nuntil Whose changes stay\nkey Enter\nkey Space\nwait 200\nsee Whose changes stay\nkey Esc\nwait 200\nmiss Saved\nuntil Whose changes stay\nkey Tab\nkey Tab\nkey Enter\nuntil attic\n'
comes_to typing
sleep 1
sed -i 's/"vault"/"cellar"/g' rooms/plan.json
comes_to again
grep -q '"cellar"' rooms/plan.json && { echo "mine was not written"; exit 1; }
sed -i 's/"vault"/"cellar"/g' rooms/plan.json
comes_to third
sleep 1
sed -i 's/"cellar"/"attic"/g' rooms/plan.json
done_well
grep -q '"attic"' rooms/plan.json || { echo "Enter wrote over the other program"; exit 1; }

mkdir -p rooms/ui/story
printf 'Old story.\nOld end.\n' >rooms/ui/story/rooms.txt
drive 'do map.campaign\nuntil Check,\nclick @campaign.maps.1\nclick @campaign.map.rooms.story\nkey Ctrl+End\nsee Old end.\nsay open\nuntil New end.\nmiss Old end.\npicture story.png\ntype X\nkey Ctrl+S\nuntil Saved\nmiss Whose changes stay\n'
comes_to open
sleep 1
printf 'From the other program.\nNew end.\n' >rooms/ui/story/rooms.txt
done_well
[ "$(cat rooms/ui/story/rooms.txt)" = $'From the other program.\nNew end.X' ] || { cat rooms/ui/story/rooms.txt; echo "the old story came back"; exit 1; }
exit 0
