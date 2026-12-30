#!/bin/bash
set -eu
tests=$(dirname "$(realpath "$0")")
quarry=$(realpath "$1")
jobs=()
for size in "1024 700" "1920 1080"; do
  own=$PWD/${size/ /x}
  mkdir -p "$own"
  (
    cd "$own"
    export HOME=$own/home XDG_DATA_HOME=$own/home/data XDG_CONFIG_HOME=$own/home/config
    mkdir -p "$HOME"
    exec "$tests/tour" "$quarry" sandstone $size
  ) &
  jobs+=($!)
done
for job in "${jobs[@]}"; do
  wait "$job"
done
"$quarry" --drive - <<'END'
size 1280 720
look sandstone
do help.first
until 1 of 7
click @tour.walked
until 1 of 10
say a folded group
click @toolbox.build
until Build, and it opens.
picture folded.png
click @tour.mark
until under Build. Click Room
say a search that hides the place
click @toolbox.find
type shotgun b
until cross to clear the search.
picture searched.png
click @tour.mark
until under Build. Click Room
say a closed window
click @toolbox.close
until The Toolbox is closed.
picture closed.png
click @tour.mark
until Click Toolbox.
picture menu.png
click @tour.mark
until under Build. Click Room
say from a wall to the light of the whole map
click @tour.mark
until At first everything
drag @tour.from @tour.to
until 2 of 10
click @tour.end
click @explorer.room.room-1.open
click @explorer.room.room-1.north
until room 1, north wall
do help.where
until Click a line
click @tour.lines.9
until Click this list
picture light-1.png
click @tour.mark
until Click The whole map.
picture light-2.png
click @tour.mark
until Base light brightens the whole map
picture light-3.png
END
