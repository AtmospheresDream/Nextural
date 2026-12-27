#!/bin/bash
set -u
quarry=$1
cat >steps.txt <<'END2'
size 1920 1080
open rooms
until Opened
click 1251,232
click @values.name
type x
picture ready.png
until Save the changes
picture asked.png
key Esc
wait 100
miss Save the changes
do edit.undo
wait 300
see Two Rooms
say stays
click 1251,232
key Right
wait 1200
picture again.png
until Whose changes stay
key Esc
until Nothing is replaced
see Two Rooms*
do file.save
until Whose changes stay
click @question.mine
until Saved
END2
"$quarry" --drive steps.txt >said.txt &
own=$!
until [ -e ready.png ] || ! kill -0 "$own" 2>/dev/null; do sleep 0.1; done
kill -TERM "$own"
until [ -e again.png ] || ! kill -0 "$own" 2>/dev/null; do sleep 0.1; done
grep -q stays said.txt || { echo "it did not stay"; wait "$own"; exit 1; }
sed -i 's/"radius": 1[0-9]*/"radius": 901/' rooms/plan.json
wait "$own" || exit 1

cp rooms/plan.json before.json
cat >fails.txt <<'END2'
size 1920 1080
open rooms
until Opened
click 1251,232
key Right
picture locked.png
wait 600
do file.close
until Save the changes
click @question.save
until cannot be
miss Save the changes
picture free.png
wait 600
do file.save
until Saved
wait 200
see When it dies
END2
"$quarry" --drive fails.txt &
own=$!
until [ -e locked.png ] || ! kill -0 "$own" 2>/dev/null; do sleep 0.05; done
chmod a-w rooms
until [ -e free.png ] || ! kill -0 "$own" 2>/dev/null; do sleep 0.05; done
chmod u+w rooms
wait "$own" || exit 1
! cmp -s rooms/plan.json before.json || { echo "nothing was saved"; exit 1; }
