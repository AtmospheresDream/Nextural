#!/bin/bash
set -eu
"$1" --drive - <<'END'
size 1280 720
do help.first
until 1 of 7
click @tour.walked
until 1 of 10
miss Do it for me
say another tool, and a click in the map too early
click @tool.door
until That is Door. Click the one in the red frame.
see Do it for me
picture tool.png
click @view.2
until Not in the map yet.
click @tool.room
until At first everything
miss Not in the map yet.
say a click where one has to pull, and a room that is too small
click @tour.from
until Hold the left mouse button down
picture pull.png
wait 200
drag @tour.from by:20,14
until That is too small for anybody to walk in.
see At first everything
wait 200
drag @tour.from @tour.to
until 2 of 10
say a lamp in the rock
click @tool.light
until in the middle of the room
click @view.2+30,160
until That is still rock.
picture rock.png
click @tour.mark
until 3 of 10
say the wrong button, the wrong view and no button
click @tool.select
until as in the game
click @tour.mark
until That was the left button. Use the right one.
picture left.png
click @view.2 right
until Not here. Do it in the picture
key W
until Hold the right mouse button down
press @tour.mark right
hold w
wait 700
let w
release right
until Now move the mouse as well
picture still.png
press @tour.mark right
move @tour.mark+300,40
hold w
wait 700
let w
release right
until 4 of 10
say something else than the lamp
click 734,240
until That is not the lamp.
picture lamp.png
click @tour.mark
until type 200
say what is skipped and needed is there
click @tour.skip
until 5 of 10
click @tour.skip
until 6 of 10
click @tour.skip
until The map needs that, so Quarry did it for you.
picture skipped.png
until 7 of 10
click @tour.skip
until 8 of 10
click @tour.skip
until 9 of 10
click @tour.skip
until 10 of 10
do view.problems
until , checked
see Nothing is wrong
do view.problems
click @tour.skip
until That was your first map.
say a monster is missing for the door
click @tour.go.2
until 1 of 3
click @tool.room
until Pull out a room here
drag @tour.from @tour.to
until 2 of 3
click @tool.select
until button on the exit
drag @tour.from @tour.to
until 3 of 4
see A monster
picture foe.png
click @tour.skip
until 4 of 4
click @tool.connect
until First click the monster.
say the door first, twice
click 812,230
until First the monster, then the door.
picture door.png
click 812,230
until First the monster, then the door.
say the monster, and then the exit
click @tour.mark
until Now click the door.
miss First the monster
click 1007,245
until That tied two other things together
picture exit.png
click @tour.mark
until Now click the door.
click @tour.mark
until What do you want to do next?
say a wall gets the texture back that it had
click @tour.go.3
until 1 of 2
click @tool.texture
until These are the pictures
click @browser.tiles.1
until right mouse button
click @view.1+100,100
until That took the picture off the wall
click @view.1+100,100 right
wait 300
see 1 of 2
picture wall.png
click @browser.tiles.1
until right mouse button
click @view.1+100,100 right
until 2 of 2
END
