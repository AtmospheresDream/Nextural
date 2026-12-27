#!/usr/bin/env bash
set -euo pipefail

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
build=$1
wine=${WINE:-wine}
tmp=$(mktemp -d "$build/windows-old.XXXXXX")
export WINEPREFIX="$tmp/prefix" WINEDEBUG=-all WINEDLLOVERRIDES='mscoree,mshtml,winebrowser.exe=' LC_ALL=C.UTF-8
unset DISPLAY WAYLAND_DISPLAY SESSION_MANAGER DESKTOP_AUTOSTART_ID
trap '"$root/tests/windows/old/wineserver" -k 2> /dev/null || true; rm -rf -- "$tmp"' EXIT
timeout 300 "$wine" winecfg -v vista > "$tmp/out" 2>&1 || { cat "$tmp/out"; exit 1; }

with() { ls -t "$build"/rust/i686-pc-windows-gnu/debug/deps/*.exe | xargs -d '\n' grep -l -- "$1" | head -n 1; }
units=$(with a_wait_runs_out) site=$(with only_this_computer_stands_in) programs=$tmp/vista
"$root/tests/oldwin/as_vista.sh" "$programs" "$units" "$site" "$build"/dist/windows/*.exe "$build/win32/tools/nextural-check.exe"
units=$programs/${units##*/} site=$programs/${site##*/}
say() { echo "not ok: $1"; tr -d '\r' < "$tmp/out"; exit 1; }
run() { local what=$1; shift; timeout 100 "$wine" "$@" > "$tmp/out" 2>&1 || say "$what"; }
told() { tr -d '\r' < "$tmp/out" | grep -q -- "$1" || say "no answer: $1"; }

run 'what stands in for newer functions' "$units" vista::
told '8 passed'
run 'the publisher and a site on this computer' "$site" site::
told '3 passed'

plan=$root/docs/design/one_room.json
"$build/dist/linux/nxmap" build "$plan" "$tmp/here" > /dev/null
run 'nxmap builds a map' "$programs/nxmap.exe" build "$plan" "$tmp/there"
diff -r "$tmp/here" "$tmp/there" || say 'another map'

run 'nextural-check on a mod' "$programs/nextural-check.exe" "$root/examples/hello_world"
told 'PASS'

mcp() { run "nextural-mcp $1" "${held[@]}" --work "$tmp/work" --check "$programs/nextural-check.exe" --call "$@"; }
held=("$programs/nextural-mcp.exe")
mkdir "$tmp/work"
mcp create_mod '{"id":"old","title":"Old","kind":"mod"}'
printf '{"id":"old","map":"one","plan":%s}' "$(cat "$plan")" > "$tmp/ask.json"
mcp build_map "@$tmp/ask.json"
diff "$tmp/here/map.mdx4" "$tmp/work/old/maps/map_one/map.mdx4" || say 'another map in the mod'
mcp check_mod '{"id":"old"}'
"${WIN32_CC:-i686-w64-mingw32-gcc}" -s -o "$programs/held.exe" "$root/tests/oldwin/held.c"
held=("$programs/held.exe" "Z:${programs//\//\\}\\nextural-mcp.exe")
if (mcp build_map "@$tmp/ask.json") > "$tmp/held"; then say 'a map was built without a limit for its memory'; fi
grep -q 'keeps it in a job' "$tmp/held" || say 'the wrong reason for a program in a job'

timeout 100 "$wine" "$programs/nextural-publish.exe" check "$tmp/work/old" > "$tmp/out" 2>&1 || true
told 'The game was not found'
echo 'programs on an old Windows: the map tool, the check, the AI tools and the publisher run'
