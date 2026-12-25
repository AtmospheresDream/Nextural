make_variant() {
	local to=$1
	[ ! -e "$to" ] || [ -f "$to/.playthrough" ] || { echo "$to exists and is not a playthrough copy" >&2; exit 2; }
	rm -rf "$to"
	cp -al "$GAME" "$to" || exit 2
	rm -rf "$to"/{settings.conf,save,mods,globsave.save,tempsave.sav,wsteam.dll,wsteam_orig.dll,nextural,online}
	mkdir "$to/save" "$to/nextural"
	echo "choice = no" > "$to/nextural/update.txt"
	touch "$to/.playthrough"
	printf 'SETWINPOS 128 96\nSETSCREEN 1024 768 0\nSETMUTE 0\nVSYNC 0\n' > "$to/settings.conf"
}

add_ember() {
	local to=$1 id source
	cp -a "$HERE/../examples/ember_station" "$to/mods/" || exit 2
	source=$(grep -lE "beast_[a-z0-9_]+" "$to"/custom/map_*/map.zone | head -1)
	[ -n "$source" ] || { echo "no custom map to lend to the Ember example" >&2; exit 2; }
	for id in ember_a ember_b ember_boss; do cp -a "${source%/*}/." "$to/mods/ember_station/maps/map_$id/"; done
}
