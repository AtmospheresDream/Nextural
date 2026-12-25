#!/usr/bin/env bash
set -euo pipefail

build=$1
wine=${WINE:-wine}
tmp=$(mktemp -d "$build/starter.XXXXXX")
game="$tmp/Größe & Co/Zortch"
export WINEPREFIX="$tmp/prefix" WINEDEBUG=-all WINEDLLOVERRIDES='mscoree,mshtml=' LC_ALL=C.UTF-8
unset DISPLAY WAYLAND_DISPLAY SESSION_MANAGER DESKTOP_AUTOSTART_ID
trap '"${wine}server" -k 2> /dev/null || true; chmod -R u+w "$tmp"; rm -rf -- "$tmp"' EXIT
timeout 300 "$wine" cmd /c exit > "$tmp/start.log" 2>&1 || { cat "$tmp/start.log"; exit 1; }

own=$game/nextural
mkdir -p "$own"
cp -- "$build/win32/accept/exports.exe" "$game/Zortch.exe"
cp -- "$build/win32/starter/wsteam.dll" "$game/"
cp -- "$build/win32/loader/fake_orig.dll" "$game/wsteam_orig.dll"

put() { mkdir -p "$own/$1"; cp -- "$build/win32/starter/$2.dll" "$own/$1/nextural.dll"; }
sum() { sha256sum < "$own/$1/nextural.dll" | cut -c1-64; }
lines() { local name; for name; do printf '%s %s\n' "$name" "$(sum "$name")"; done > "$own/current.txt"; }
say() { printf 'not ok: %s\n' "$1"; cat "$tmp/out"; tail -n +1 "$own"/*.txt "$own/starter.log" 2> /dev/null; exit 1; }
start() {
    rm -f -- "$own/starter.log" "$game/fake_orig.log"
    (cd "$game" && timeout 60 "$wine" Zortch.exe) 2> /dev/null | tr -d '\r' > "$tmp/out" || true
}
runs() {
    start
    [[ $(cat "$tmp/out") == "$(printf 'steamStart %s\nsteamAch %s\nsteamDelAch %s\nsteamResetAll %s\nsteamStop %s' "$2" "$2" "$2" "$2" "$2")" ]] || say "$1"
}
vanilla() {
    start
    [[ $(cat "$tmp/out") == $'steamStart 11\nsteamAch 13\nsteamDelAch 14\nsteamResetAll 15\nsteamStop 12' ]] || say "$1"
    [[ $(xargs < "$game/fake_orig.log") == 'start ach:ACH_ACCEPT del:DEL_ACCEPT reset stop' ]] || say "$1: arguments"
    grep -q 'without Nextural' "$own/starter.log" || say "$1: no reason"
}
tries() { [[ $(cat "$own/tries.txt") == "$1" ]] || say "tries.txt is not '$1'"; }

vanilla 'no current.txt'
put 1.1.0 old
lines 1.1.0
runs 'the only version' 21
tries '1.1.0 1'
[[ ! -e $own/starter.log ]] || say 'a log without a reason'
runs 'the only version again' 21
runs 'the only version a third time' 21
tries '1.1.0 2'
printf '1.1.0 ok\n' > "$own/tries.txt"

put 1.1.1 new
lines 1.1.1 1.1.0
runs 'a new version' 31
tries '1.1.1 1'
runs 'a new version, second start' 31
tries '1.1.1 2'
runs 'a new version that failed twice' 21
grep -q '1.1.1: did not reach the main menu twice' "$own/starter.log" || say 'no reason'
tries '1.1.1 2'
printf '1.1.1 ok\n' > "$own/tries.txt"
runs 'a version that is good' 31
tries '1.1.1 ok'
: > "$own/tries.txt"
runs 'an empty tries.txt' 31
tries '1.1.1 1'

put 1.1.2 crash
lines 1.1.2 1.1.1
start
start
tries '1.1.2 2'
runs 'the one before after two crashes' 31

rm -- "$own/tries.txt"
put 1.1.2 new
printf 'x' >> "$own/1.1.2/nextural.dll"
runs 'a damaged file' 31
[[ ! -e $own/tries.txt ]] || say 'a damaged file counts as a try'
rm -- "$own/1.1.2/nextural.dll"
runs 'a missing file' 31
printf 'no program\n' > "$own/1.1.2/nextural.dll"
lines 1.1.2 1.1.1
runs 'a file that does not load' 31
cp -- "$build/win32/accept/exports.exe" "$own/1.1.2/nextural.dll"
lines 1.1.2
vanilla 'a program without the five functions and nothing else'

put 1.1.2 new
lines 1.1.2 1.1.1
rm -f -- "$own/tries.txt"
mkdir "$own/tries.txt"
runs 'tries.txt cannot be written' 31
rmdir -- "$own/tries.txt"
runs 'tries.txt can be written again' 31
tries '1.1.2 1'

put 1.1.1 old
for wrong in "../1.1.2 $(sum 1.1.2)" "1.1.2  $(sum 1.1.2)" "1.1.2 $(sum 1.1.2 | tr a-f A-F)" "1.1.2 $(sum 1.1.2)0" "1.1.2 $(sum 1.1.2)"$'\r' '1.1.2'; do
    printf '%s\n1.1.1 %s\n' "$wrong" "$(sum 1.1.1)" > "$own/current.txt"
    vanilla "a wrong first line: $wrong"
done
printf '1.1.2 %s\n1.1.1' "$(sum 1.1.2)" > "$own/current.txt"
runs 'a wrong second line' 31
printf '1.1.2 %s\n1.1.1 %s' "$(sum 1.1.2)" "$(sum 1.1.1)" > "$own/current.txt"
runs 'no line end behind the second line' 31

rm -- "$game/wsteam_orig.dll" "$own/current.txt"
start
grep -qx 'steamStart 0' "$tmp/out" || say 'nothing at all to load'
echo 'starter: ok'
