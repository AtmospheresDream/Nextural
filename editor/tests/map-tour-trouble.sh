#!/bin/bash
set -eu
"$1" --drive - <<END
size 1280 720
do help.first
until 1 of 7
click @tour.walked
until 1 of 10
click @tour.mark
until At first everything
drag @tour.from @tour.to
until 2 of 10
click @tour.skip
until 3 of 10
say another map in the middle
do file.save
until Saved
open rooms
until Opened rooms
miss 3 of 10
open $HOME/nextural-mods/my_first_map
until 3 of 10
do map.campaign
wait 100
miss 3 of 10
do map.campaign
until 3 of 10
click @tour.skip
until 4 of 10
say back and forth
click @tour.back
until 3 of 10
click @tour.skip
until 4 of 10
say the room is gone
do edit.find
type room 1
key Enter
wait 100
key Del
until 1 of 10
click @tour.mark
until At first everything
drag @tour.from @tour.to
until 4 of 10
say the first Esc drops only what is drawn
do tool.room
wait 100
press @view.2+60,60
move @view.2+160,160
key Esc
release
until 4 of 10
key Esc
until The tour is here in Help
do help.first
until 4 of 10
picture again.png
say a hidden room
do edit.find
type room 1
key Enter
wait 100
do view.hide
until The room is only hidden.
key U
until 4 of 10
miss The room is only hidden.
say Top is not among the views
do view.one
wait 200
picture one.png
see 4 of 10
click @tour.back
until 3 of 10
until as in the game
picture two.png
drag @tour.mark by:90,10 right
wheel 6 @tour.mark
until 4 of 10
END
