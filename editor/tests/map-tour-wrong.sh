#!/bin/bash
set -eu
wrong() {
  look=$2
  export HOME=$HOME/$look
  export XDG_DATA_HOME=$HOME/data
  mkdir -p "$HOME"
  "$1" --drive - <<END
size 1280 720
look $look
do help.first
until 1 of 8
miss problems
miss Do it for me
say a click where a box is wanted
click @tour.mark
until Hold the button down and pull to the other corner.
see Do it for me
picture $look-pull.png
wait 200
move @tour.mark
drag @tour.from @tour.to
until 2 of 8
miss Hold the button down
click @tour.skip
until 3 of 8
say the wrong button, the wrong picture and no button
click @tour.mark
until That was the left button. Use the right one.
picture $look-left.png
key W
until Hold the right button while you press W.
$3
say against a wall
press @tour.mark right
move @tour.mark+300,40
hold w
wait 1200
let w
release right
until 4 of 8
miss You are in the rock.
wait 100
picture $look-wall.png
click @tour.skip
until 5 of 8
click @tour.skip
until 6 of 8
click @tour.skip
until 7 of 8
click @tour.skip
until 8 of 8
say what is skipped and needed is there
do view.problems
until , checked
see Nothing is wrong
do view.problems
click @tour.skip
until What next?
say an enemy is missing for the door
click @tour.go.0
until 1 of 3
drag @tour.from @tour.to
until 2 of 3
drag @tour.from @tour.to
until 3 of 4
see Put an enemy into
picture $look-foe.png
click @tour.mark
until 4 of 4
click @tour.mark
wait 100
click @tour.mark
until What next?
say all is taken back
do edit.undo
do edit.undo
do edit.undo
do edit.undo
do edit.undo
do edit.undo
do edit.undo
do edit.undo
wait 200
until 1 of 8
END
}
there='click @view.2 right
until Over there, in the 3D picture.
picture there.png'
jobs=()
wrong "$1" classic "$there" &
jobs+=($!)
wrong "$1" above "$there" &
jobs+=($!)
wrong "$1" inside "" &
jobs+=($!)
for job in "${jobs[@]}"; do
  wait "$job"
done
