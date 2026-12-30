#!/bin/bash
set -eu
"$1" --drive - <<'END'
size 1024 700
look sandstone
open rooms
until Opened rooms
say the search, and three ways out of it
click @toolbox.find
type shotgun b
miss Light and texture
picture search.png
key Esc
see Light and texture
click @toolbox.find
type shotgun b
key Enter
until Shotgun brute
miss Light and texture
key Esc
see Light and texture
click @toolbox.find
type shotgun b
click @toolbox.clear
see Light and texture
say a place is asked for while the search hides it
click @toolbox.find
type shotgun b
key Enter
miss Light and texture
do help.where
until Click a line
click @tour.lines.0
until Rooms are in the Toolbox
see Light and texture
picture room.png
click @tour.shut
say a place above and a place below
click @toolbox.enemies
wheel -10 @toolbox.list
wheel -10 @toolbox.list
miss Light and texture
do help.where
until Click a line
click @tour.lines.0
until Rooms are in the Toolbox
see Light and texture
click @tour.shut
do help.where
until Click a line
click @tour.lines.6
until Food and armour are in the
picture below.png
click @tour.mark
until Type health in the Toolbox
picture food.png
wheel 10 @toolbox.list
wheel 10 @toolbox.list
until out of sight now
picture away.png
click @tour.shut
say the last part of the tour with an own map
do help.tour
until The tour has a map of its own.
picture chapters.png
click @tour.go.4
until For a friend
miss First map
picture own.png
click @tour.end
until The tour is here in Help
do edit.find
type Soda
key Enter
wait 100
key Del
wait 100
do help.tour
until The tour has a map of its own.
click @tour.go.4
until This button saves your map.
miss Save the changes?
picture save.png
click @tour.mark
until 2 of 2
END
test ! -e "$HOME/nextural-mods/my_first_map"
