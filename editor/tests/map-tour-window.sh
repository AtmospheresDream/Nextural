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
until sign in front of Build.
picture folded.png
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
END
