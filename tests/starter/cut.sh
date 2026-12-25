#!/usr/bin/env bash
set -euo pipefail

usage='usage: Z=TEST_HARNESS NXG=GAME_COPY tests/starter/cut.sh OUTPUT_FOLDER
Stops the exchange of a version at every step and starts the real game after each. The game copy has the loader in place of wsteam.dll and the wrapper as wsteam_orig.dll.'
[[ $# == 1 && -n ${Z:-} && -f ${NXG:-}/Zortch.exe && -f ${NXG:-}/wsteam_orig.dll ]] || { printf '%s\n' "$usage" >&2; exit 2; }
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
mkdir -p "$1"
out=$(cd -- "$1" && pwd)
build=${BUILD:-$root/build}
own=$NXG/nextural
game=$NXG
. "$Z/tools/smoke/lib.sh"
set +u

as() {
    local wide
    wide=$(printf '%s' "$1" | sed 's/./&\\x00/g')
    LC_ALL=C sed -e "s/1\.1\.0/$1/g" -e "s/1\x00\.\x001\x00\.\x000\x00/$wide/g" "$build/win32/loader/wsteam.dll"
}
sum() { sha256sum < "$1" | cut -c1-64; }

mkdir -p "$out/before/1.1.1" "$out/before/1.1.0" "$out/before/1.1.2"
for version in 1.1.0 1.1.1; do as "$version" > "$out/before/$version/nextural.dll"; done
as 1.1.2 > "$out/new.dll"
printf 'half a file' > "$out/before/1.1.2/nextural.dll"
printf '1.1.1 %s\n1.1.0 %s\n' "$(sum "$out/before/1.1.1/nextural.dll")" "$(sum "$out/before/1.1.0/nextural.dll")" > "$out/before/current.txt"
printf '1.1.2 2\n' > "$out/before/tries.txt"
printf 'choice = no\n' > "$out/before/update.txt"
cp -- "$build/win32/starter/wsteam.dll" "$game/wsteam.dll"
cp -- "$build/win32/starter/cut.exe" "$out/new.dll" "$game/"

title() {
    GAME=$game SMOKE_EXTRA_SUITES=$root/tests/accept/suites.sh "$Z/tools/smoke/turn" "$Z/tools/smoke/run" -n "$name" -s accept_art > "$out/$name.txt" 2>&1
}
put() {
    rm -rf -- "$own"
    cp -R -- "$out/before" "$own"
    (cd "$game" && wine_env timeout 60 "$WINE" cut.exe . 1.1.1 1.1.2 new.dll "$1" "$2") 2> /dev/null | tr -d '\r' > "$out/steps.txt" || true
}

put 0 0
grep -qx 'put 0' "$out/steps.txt" || { cat "$out/steps.txt"; exit 1; }
steps=$(grep -c '^[0-9]' "$out/steps.txt")
cp -- "$out/steps.txt" "$out/all-steps.txt"
bad=0
for ((step = 1; step <= steps + 1; ++step)); do
    for half in 0 1; do
        [[ $half == 0 ]] || sed -n "${step}p" "$out/all-steps.txt" | grep -q ' create ' || continue
        put "$step" "$half"
        state=$( (cd "$own" && find . -type d; cd "$own" && find . -type f -exec sha256sum {} +) | sort | sha256sum | cut -c1-16)
        what="$(sed -n "${step}p" "$out/all-steps.txt") half=$half"
        name=${NAME:-u-cut}-$step-$half
        if [[ " ${seen:-} " == *" $state "* ]]; then
            printf 'same    step %s\n' "$what"
            continue
        fi
        seen+=" $state"
        if title; then result=ok; else result=FAILED bad=1; fi
        printf '%-7s step %s: %s, %s, tries %s\n' "$result" "$what" "$(sed -n 1p "$game/mods/loader.log")" "$(xargs < "$own/starter.log" 2> /dev/null)" "$(cat "$own/tries.txt" 2> /dev/null)"
    done
done | tee "$out/summary.txt"
! grep -q '^FAILED' "$out/summary.txt"
