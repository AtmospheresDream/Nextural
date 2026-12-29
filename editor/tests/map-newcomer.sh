#!/bin/bash
set -eu
"$1" --drive - <<'END'
size 1280 960
look sandstone
open rooms
until Opened rooms
say a click into a number marks the old one
do edit.find
type light
key Enter
wait 300
see Reaches
click @values.reaches
type 777
key Enter
wait 300
say a box room turns by 90 degrees and says so
do edit.find
type vault
key Enter
wait 300
do tool.turn
wait 300
see A box room turns by 90 degrees.
miss Ctrl for any angle
do tool.select
say the list of things has them all
do tool.thing
click @toolbox.find
type spider
wait 300
see Bomb spider
see Falling spider
say Undo takes back one step of the campaign page
do map.campaign
wait 300
click @campaign.map.rooms.story
type The lift stopped.
click @campaign.version
key Ctrl+A
type 2.0.0
key Enter
wait 300
do edit.undo
wait 300
see The lift stopped.
miss 2.0.0
do edit.undo
wait 1500
miss The lift stopped.
do edit.redo
wait 300
see The lift stopped.
do file.save
until Saved
say rows of a menu by the word of the command and by the old name
do map.campaign
click @menu.map
click @popup.map.check-all
click @menu.edit
move @popup.repeat-selection
key Esc
say a full folder is not the mod itself
answer rooms
do file.zip
until To check the mod, choose Tools, Folder of Zortch first.
END
grep -q '"radius": 777' rooms/plan.json || { grep radius rooms/plan.json >&2; exit 1; }
[ ! -e rooms/two_rooms*.zip ]
