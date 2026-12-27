set -eu
foehn=foehn/build/foehn
load=foehn/build/load.exe
dll=$1
native=$2
base=$3
[ -x "$foehn" ] && [ -f "$load" ] || { echo "build Foehn and its tests first: make -C foehn build/foehn build/load.exe"; exit 1; }
new() {
	game=$(mktemp -d "$base/foehn-XXXXXX")
	mkdir "$game/data"
	cp -r tests/get/data/* "$game/data/"
	cp "$load" "$dll" "$game/"
}
run() {
	code=0
	timeout 300 "$foehn" "$game/load.exe" "$(basename "$dll")" || code=$?
	[ $code -eq 7 ] || { echo "FAIL: $1 answered $code, not 7"; exit 1; }
}
new
run "the whole test"
new
mkdir "$game/mods" "$game/outside"
echo mine > "$game/outside/mine.txt"
ln -s ../outside "$game/mods/ember"
printf links > "$game/data/mode.txt"
run "a linked mod"
new
outside=$(realpath "$(mktemp -d "$base/outside-XXXXXX")")
mkdir "$outside/ember"
echo mine > "$outside/ember/mine.txt"
ln -s "$outside" "$game/mods"
printf linked-mods > "$game/data/mode.txt"
run "a linked mods folder"
for link in ready old; do
	new
	mkdir -p "$game/mods" "$game/modsget" "$game/pictures/holiday/deep" "$game/pictures/work"
	echo mine > "$game/pictures/notes.txt"
	echo mine > "$game/pictures/holiday/deep/a.txt"
	cp -r "$game/pictures" "$game/before"
	ln -s ../pictures "$game/modsget/$link"
	printf starts > "$game/data/mode.txt"
	run "a start with a linked modsget/$link"
	diff -r "$game/before" "$game/pictures"
	[ "$(ls "$game/mods")" = use.lock ] || { echo "FAIL: something moved out of a linked modsget/$link"; exit 1; }
done
new
mkdir -p "$game/mods" "$game/modsget/ready" "$game/pictures"
for name in new-notes new-1-state new-1-makers state makers ready/ember ready/holiday; do
	echo mine > "$game/pictures/$(basename $name).txt"
	ln -sr "$game/pictures/$(basename $name).txt" "$game/modsget/$name.txt"
done
cp -r "$game/pictures" "$game/before"
for mode in starts installs-new starts; do
	printf $mode > "$game/data/mode.txt"
	run "links to files in modsget: $mode"
	diff -r "$game/before" "$game/pictures"
done
[ -f "$game/mods/ember/mod.txt" ] || { echo "FAIL: links to files in modsget kept a mod out"; exit 1; }
for name in save log.txt scripts/my.luau nowhere; do
	new
	outside=$(realpath "$(mktemp -d "$base/outside-XXXXXX")")
	echo mine > "$outside/mine.txt"
	printf installs-old > "$game/data/mode.txt"
	run "the first version"
	case $name in save) to=$outside;; nowhere) to=$outside/nothing;; *) to=$outside/mine.txt;; esac
	ln -s "$to" "$game/mods/ember/$name"
	printf linked-file > "$game/data/mode.txt"
	run "a mod with a link as $name"
	[ -L "$game/modsget/kept/ember-1/$name" ] && [ "$(cat "$outside/mine.txt")" = mine ] || { echo "FAIL: a mod with a link as $name was not kept"; exit 1; }
done
new
mkdir "$game/mods"
printf waits > "$game/data/mode.txt"
mkfifo "$game/in"
"$native" "$game/data" "$game" holds < "$game/in" > "$game/out" &
exec 7> "$game/in"
for i in 1 2 3 4 5 6 7 8 9; do
	grep -q held "$game/out" && break
	sleep 0.2
done
run "a second game"
[ -d "$game/modsget/ready/ember" ] && [ ! -e "$game/mods/ember" ] || { echo "FAIL: Foehn did not wait for the other game"; exit 1; }
exec 7>&-
wait
echo "get: Foehn is right"
