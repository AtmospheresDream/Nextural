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
