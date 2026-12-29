#!/bin/bash
set -eu
trouble() {
  look=$2
  export HOME=$HOME/$look
  export XDG_DATA_HOME=$HOME/data
  mkdir -p "$HOME"
  "$1" --drive - <<END
size 1280 720
look $look
do help.first
until 1 of 8
drag @tour.from @tour.to
until 2 of 8
say a light in the rock
click @view.2+30,160
until Inside a room, please.
picture $look-rock.png
click @tour.skip
until 3 of 8
say another map in the middle
do file.save
until Saved
open rooms
until Opened rooms
miss 3 of 8
open $HOME/nextural-mods/my_first_map
until 3 of 8
do map.campaign
wait 100
miss 3 of 8
do map.campaign
until 3 of 8
click @tour.skip
until 4 of 8
say the room is gone
do edit.find
type room 1
key Enter
wait 100
key Del
until 1 of 8
drag @tour.from @tour.to
until 4 of 8
say the first Esc drops only what is drawn
do tool.room
until Take the tool again
press @tour.from
move @tour.to
key Esc
release
until 4 of 8
key Esc
until You find this tour again under Help.
do help.first
until 4 of 8
picture $look-again.png
say a hidden room
do edit.find
type room 1
key Enter
wait 100
do view.hide
until The room is only hidden. U shows it again.
key U
until 4 of 8
miss The room is only hidden.
say a click on what the tour does not ask for
click @tool.light
until Take the tool again
drag @tour.from @tour.to
until 4 of 8
click @tour.take
wait 100
drag @tour.from @tour.to
until 5 of 8
END
}
jobs=()
for look in classic above inside; do
  trouble "$1" "$look" &
  jobs+=($!)
done
for job in "${jobs[@]}"; do
  wait "$job"
done
"$1" --drive - <<'END'
size 1280 720
do help.first
until 1 of 8
say Top is not among the views
do view.one
wait 200
see Everything is rock.
drag @tour.from @tour.to
until 2 of 8
click @view.2.name
wait 100
key Down Enter
wait 200
picture other-view.png
see Show the place
click @tour.take
wait 200
click @tour.mark
until 3 of 8
do view.script
do script.wide
wait 200
see Hold the right button in the 3D picture
click @tour.skip
until 4 of 8
wait 200
picture script.png
drag @tour.from @tour.to
until 5 of 8
END
