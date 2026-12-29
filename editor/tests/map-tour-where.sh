#!/bin/bash
set -eu
{
  cat <<'END'
size 1280 720
do help.tour
until Where do you want to begin?
picture chapters.png
key Esc
wait 100
miss Where do you want to begin?
do help.first
until 1 of 7
click @tour.end
until The tour is here in Help
picture bye.png
END
  for i in $(seq 0 15); do
    cat <<END
do help.where
until Click a line
click @tour.lines.$i
until Back to the list
wait 100
move @tour.mark
picture where-$i.png
click @tour.shut
wait 100
miss Back to the list
END
  done
  cat <<'END'
say from place to place
do help.where
until Click a line
picture list.png
click @tour.lines.3
until it is called Thing
click @tour.mark
until Monsters are a group
click @tour.mark
until Click Enemies.
click @tour.mark
until Here are all the monsters.
click @shelf.sawbot
wait 100
miss Here are all the monsters.
say back to the list, and by key
do help.where
until Click a line
click @tour.lines.11
until The keys for it are Ctrl and Z.
click @tour.list
until Click a line
key Tab Down Enter
until This flag opens the page
key Esc
wait 100
miss This flag opens the page
END
} | "$1" --drive -
