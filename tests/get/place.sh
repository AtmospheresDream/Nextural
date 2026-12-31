set -eu
data=$1
base=$2
shift 2
mkdir -p "$base"
run=$(mktemp -d "$base/run-XXXXXX")
mkdir -p "$run/links/mods" "$run/outside"
echo mine > "$run/outside/mine.txt"
ln -s ../../outside "$run/links/mods/ember"
"$@" "$data" "$run/game"
for mode in visit-open visit-owner; do
    mkdir -p "$run/$mode/mods"
    "$@" "$data" "$run/$mode" "$mode"
done
for version in old new; do
    at=$run/race-$version
    mkdir -p "$at/mods/from_disk"
    cp "$data/list.txt" "$at/mods/from_disk/index"
    cp "$data/$version.zip" "$at/mods/from_disk/mod.zip"
    "$@" "$data" "$at" disk-race-$version
done
at=$run/during
mkdir -p "$at/mods/from_disk"
cp "$data/list.txt" "$at/mods/from_disk/index"
cp "$data/old.zip" "$at/mods/from_disk/mod.zip"
"$@" "$data" "$at" disk-during
if [ "$#" -eq 1 ] && [ "$(id -u)" != 0 ]; then
    for mode in ready old blocked blocked-live backup; do
        at=$run/$mode
        mkdir -p "$at/mods/from_disk" "$at/modsget/kept" "$at/modsget/old"
        case $mode in ready|old) cp "$data/list.txt" "$at/mods/from_disk/index";; esac
        "$@" "$data" "$at" installs-old
        cp "$data/new.zip" "$at/mods/from_disk/mod.zip"
        "$@" "$data" "$at" disk-$mode
    done
fi
at=$run/missing
mkdir -p "$at/mods/from_disk"
"$@" "$data" "$at" installs-old
cp "$data"/missing-*.zip "$data/many-needs.zip" "$at/mods/from_disk/"
"$@" "$data" "$at" disk-missing
at=$run/names
mkdir -p "$at/mods/from_disk"
for name in 森 雨 Ember~1; do
    cp "$data/old.zip" "$at/mods/from_disk/$name.zip"
done
"$@" "$data" "$at" disk-names
at=$run/disk
inbox=$at/mods/from_disk
mkdir -p "$inbox"
cp "$data/old.zip" "$inbox/mod.ZIP"
"$@" "$data" "$at" disk-unsigned
cmp "$data/old.zip" "$inbox/mod.ZIP"
cp "$data/list.txt" "$inbox/index"
LC_ALL=C sed 's@ember/maps/map_one/a.png@ember/maps/map_one/a.PNG@g' "$data/old.zip" > "$inbox/altered.zip"
cp "$data/open/yard-1.0.1.zip" "$inbox/yard.zip"
"$@" "$data" "$at" disk-unlisted
rm "$inbox/altered.zip" "$inbox/yard.zip"
cp "$data/new.zip" "$inbox/second.zip"
"$@" "$data" "$at" disk-double
mv "$inbox/second.zip" "$inbox/mod.ZIP"
"$@" "$data" "$at" disk-update
cmp "$data/new.zip" "$inbox/mod.ZIP"
cp "$data/old.zip" "$inbox/mod.ZIP"
"$@" "$data" "$at" disk-newer
printf 'broken' > "$inbox/index"
"$@" "$data" "$at" disk-list
rm "$inbox/index"
cp "$data/open/lift.zip" "$inbox/bad.zip"
head -c 150 "$data/new.zip" > "$inbox/half.zip"
ln -s mod.ZIP "$inbox/link.zip"
"$@" "$data" "$at" disk-bad
mkdir -p "$run/signed/mods/from_disk"
inbox=$run/signed/mods/from_disk
printf 'broken' > "$inbox/index"
cp "$data/open/owner.txt" "$inbox/index.txt"
cp "$data/open/open.txt" "$inbox/open.txt"
cp "$data/open/yard-1.0.1.zip" "$inbox/mod.zip"
mkdir -p "$run/refresh/mods"
cp -r "$inbox" "$run/refresh/mods/"
"$@" "$data" "$run/refresh" disk-refresh
"$@" "$data" "$run/signed" disk-open
cmp "$data/open/yard-1.0.1.zip" "$inbox/mod.zip"
mkdir -p "$run/changed/mods/from_disk"
cp "$data/list.txt" "$run/changed/mods/from_disk/index"
cp "$data/new.zip" "$run/changed/mods/from_disk/mod.zip"
"$@" "$data" "$run/changed" disk-change
"$@" "$data" "$run/links" links
mkdir -p "$run/all/outside/ember"
echo mine > "$run/all/outside/ember/mine.txt"
ln -s outside "$run/all/mods"
"$@" "$data" "$run/all" linked-mods
for link in ready old; do
	for mode in starts starts-like-windows; do
		at=$run/$mode-$link
		mkdir -p "$at/mods" "$at/modsget" "$at/pictures/holiday/deep" "$at/pictures/work"
		echo mine > "$at/pictures/notes.txt"
		echo mine > "$at/pictures/holiday/deep/a.txt"
		cp -r "$at/pictures" "$at/before"
		ln -s ../pictures "$at/modsget/$link"
		"$@" "$data" "$at" $mode
		diff -r "$at/before" "$at/pictures"
		[ "$(ls "$at/mods")" = use.lock ] || { echo "FAIL: $mode moved something out of a linked modsget/$link"; exit 1; }
	done
done
at=$run/files
mkdir -p "$at/mods" "$at/modsget/ready" "$at/pictures"
for name in new-notes new-1-state new-1-makers state makers ready/ember ready/holiday; do
	echo mine > "$at/pictures/$(basename $name).txt"
	ln -sr "$at/pictures/$(basename $name).txt" "$at/modsget/$name.txt"
done
cp -r "$at/pictures" "$at/before"
for mode in starts installs-new starts; do
	"$@" "$data" "$at" $mode
	diff -r "$at/before" "$at/pictures"
done
[ -f "$at/mods/ember/mod.txt" ] || { echo "FAIL: links to files in modsget kept a mod out"; exit 1; }
for name in save log.txt scripts/my.luau; do
	at=$run/mod-$(basename $name)
	mkdir "$at" "$at-outside"
	echo mine > "$at-outside/mine.txt"
	"$@" "$data" "$at" installs-old
	if [ $name = save ]; then to=$at-outside; else to=$at-outside/mine.txt; fi
	ln -s "$(realpath "$to")" "$at/mods/ember/$name"
	"$@" "$data" "$at" linked-file
	[ -L "$at/modsget/kept/ember-1/$name" ] && [ "$(cat "$at-outside/mine.txt")" = mine ] || { echo "FAIL: a mod with a link as $name was not kept"; exit 1; }
done
if [ -d "${WINEPREFIX:-}/dosdevices" ]; then
	mkdir "$run/drive"
	ln -sfn "$(realpath "$run/drive")" "$WINEPREFIX/dosdevices/n:"
	"$@" "$data" n:/
	[ -f "$run/drive/mods/ember/mod.txt" ] || { echo "FAIL: nothing on the drive"; exit 1; }
fi
echo "the files of this run are in $run"
