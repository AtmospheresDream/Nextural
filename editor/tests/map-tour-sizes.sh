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
    exec "$tests/tour" "$quarry" classic $size
  ) &
  jobs+=($!)
done
for job in "${jobs[@]}"; do
  wait "$job"
done
