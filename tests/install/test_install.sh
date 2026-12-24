#!/usr/bin/env bash
set -euo pipefail

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT

fixture="$tmp/Nextural checkout"
game="$tmp/Fake game"
mkdir -p "$fixture/tools" "$fixture/addr" "$fixture/build/win32/loader" "$fixture/examples" "$game"
cp -- "$root/tools/nx-install" "$fixture/tools/"
cp -R -- "$root/examples/bottomless" "$fixture/examples/"
dll="$fixture/build/win32/loader/wsteam.dll"
printf 'dummy executable\n' > "$tmp/exe"
printf 'original wrapper\n' > "$tmp/original"
printf '\x00nextural start-up\n\x00dummy loader' > "$dll"
printf 'exe_sha256 = %s\n' "$(sha256sum < "$tmp/exe" | cut -d ' ' -f 1)" > "$fixture/addr/fixture.tbl"

run() { "$fixture/tools/nx-install" "$@"; }
refuse() {
    if run "$@" > "$tmp/result" 2>&1; then
        printf 'Unexpected success: %s\n' "$*" >&2
        exit 1
    fi
}
reset_game() {
    rm -rf -- "$game"
    mkdir -- "$game"
    cp -- "$tmp/exe" "$game/Zortch.exe"
    cp -- "$tmp/original" "$game/wsteam.dll"
}

reset_game
run status "$game" > "$tmp/result"
grep -qi vanilla "$tmp/result"
run install "$game"
cmp -- "$tmp/original" "$game/wsteam_orig.dll"
cmp -- "$dll" "$game/wsteam.dll"
test -d "$game/mods"
printf 'keep me\n' > "$game/mods/my-mod"
diff -r -- "$root/examples/bottomless" "$game/mods/bottomless"
test ! -e "$game/mods/active.txt"
printf 'changed by the player\n' > "$game/mods/bottomless/mod.txt"
printf '\x00nextural start-up\n\x00updated loader' > "$tmp/updated loader.dll"
run install "$game" --dll "$tmp/updated loader.dll"
cmp -- "$tmp/original" "$game/wsteam_orig.dll"
cmp -- "$tmp/updated loader.dll" "$game/wsteam.dll"
run install "$game" --dll "$tmp/updated loader.dll"
cmp -- "$tmp/original" "$game/wsteam_orig.dll"
cmp -- "$tmp/updated loader.dll" "$game/wsteam.dll"
run status "$game" > "$tmp/result"
grep -qi 'Nextural' "$tmp/result"
grep -qi 'wsteam_orig.dll' "$tmp/result"

cp -- "$tmp/original" "$game/wsteam.dll"
run install "$game"
cmp -- "$tmp/original" "$game/wsteam_orig.dll"
cmp -- "$dll" "$game/wsteam.dll"
run uninstall "$game"
run uninstall "$game"
cmp -- "$tmp/original" "$game/wsteam.dll"
test ! -e "$game/wsteam_orig.dll"
grep -qx 'keep me' "$game/mods/my-mod"
grep -qx 'changed by the player' "$game/mods/bottomless/mod.txt"

reset_game
printf 'unknown exe\n' > "$game/Zortch.exe"
refuse install "$game"
grep -qi vanilla "$tmp/result"
cmp -- "$tmp/original" "$game/wsteam.dll"
test ! -e "$game/wsteam_orig.dll"
test ! -e "$game/mods"
run install "$game" --force > "$tmp/result" 2>&1
grep -qi vanilla "$tmp/result"
cmp -- "$dll" "$game/wsteam.dll"
run uninstall "$game"
cmp -- "$tmp/original" "$game/wsteam.dll"

reset_game
printf 'foreign backup\n' > "$tmp/foreign"
cp -- "$tmp/foreign" "$game/wsteam_orig.dll"
refuse install "$game" --force
refuse uninstall "$game"
cmp -- "$tmp/original" "$game/wsteam.dll"
cmp -- "$tmp/foreign" "$game/wsteam_orig.dll"
test ! -e "$game/mods"

reset_game
cp -- "$dll" "$game/wsteam.dll"
refuse install "$game"
refuse uninstall "$game"
cmp -- "$dll" "$game/wsteam.dll"
test ! -e "$game/wsteam_orig.dll"

reset_game
cp -- "$dll" "$game/wsteam_orig.dll"
refuse install "$game"
refuse uninstall "$game"
cmp -- "$tmp/original" "$game/wsteam.dll"
cmp -- "$dll" "$game/wsteam_orig.dll"

reset_game
refuse install "$game" --dll "$tmp/original"
cmp -- "$tmp/original" "$game/wsteam.dll"
test ! -e "$game/wsteam_orig.dll"

reset_game
printf 'not a directory\n' > "$game/mods"
refuse install "$game"
cmp -- "$tmp/original" "$game/wsteam.dll"
test ! -e "$game/wsteam_orig.dll"
grep -qx 'not a directory' "$game/mods"

reset_game
mv -- "$game/wsteam.dll" "$game/wsteam_orig.dll"
run install "$game"
cmp -- "$dll" "$game/wsteam.dll"
run uninstall "$game"
cmp -- "$tmp/original" "$game/wsteam.dll"

if [[ $(id -u) != 0 ]]; then
    reset_game
    chmod 555 "$game"
    refuse install "$game"
    grep -q 'read-only for you' "$tmp/result"
    chmod 755 "$game"
    run install "$game"
    chmod 555 "$game"
    refuse uninstall "$game"
    grep -q 'read-only for you' "$tmp/result"
    chmod 755 "$game"
    cmp -- "$dll" "$game/wsteam.dll"
    refuse install "$game" --dll "$tmp/nothing"
    grep -q 'Build it first' "$tmp/result"
fi

library="$tmp/A library"
steam="$tmp/home/.local/share/Steam/steamapps"
mkdir -p "$steam" "$library/steamapps/common"
if HOME="$tmp/home" run status > "$tmp/result" 2>&1; then exit 1; fi
grep -q 'was not found' "$tmp/result"
printf '"libraryfolders"\n{\n\t"0"\n\t{\n\t\t"path"\t\t"%s"\n\t}\n}\n' "$library" > "$steam/libraryfolders.vdf"
reset_game
mv -- "$game" "$library/steamapps/common/Zortch"
HOME="$tmp/home" run install --dll "$dll"
cmp -- "$dll" "$library/steamapps/common/Zortch/wsteam.dll"
HOME="$tmp/home" run uninstall
cmp -- "$tmp/original" "$library/steamapps/common/Zortch/wsteam.dll"

reset_game
run install "$game" > "$tmp/result"
grep -q 'make tools' "$tmp/result"
test ! -e "$game/nextural"
mkdir -p "$fixture/build/tools"
for tool in nextural-mcp nextural-check; do
    printf 'stand-in %s\n' "$tool" > "$fixture/build/tools/$tool"
    chmod +x "$fixture/build/tools/$tool"
done
run install "$game"
run install "$game"
cmp -- "$fixture/build/tools/nextural-mcp" "$game/nextural/nextural-mcp"
test -x "$game/nextural/nextural-check"
test "$(ls -A "$game/nextural" | wc -l)" = 2
run status "$game" > "$tmp/result"
grep -q 'tools present' "$tmp/result"
if [[ $(id -u) != 0 ]]; then
    chmod 555 "$game"
    refuse uninstall "$game"
    chmod 755 "$game"
    test -x "$game/nextural/nextural-mcp"
fi
mkdir -p "$fixture/foehn/build"
printf 'stand-in foehn\n' > "$fixture/foehn/build/foehn"
chmod +x "$fixture/foehn/build/foehn"
run install "$game"
cmp -- "$fixture/foehn/build/foehn" "$game/nextural/foehn"
printf 'keep me\n' > "$game/nextural/notes"
run uninstall "$game"
test "$(ls -A "$game/nextural")" = notes
rm -f -- "$game/nextural/notes"
run install "$game"
run uninstall "$game"
test ! -e "$game/nextural"
ln -s "$tmp" "$game/nextural"
refuse install "$game"
cmp -- "$tmp/original" "$game/wsteam.dll"

release="$tmp/Unpacked release"
mkdir -p "$release/tools" "$release/bin" "$release/addr"
cp -- "$root/tools/nx-install" "$release/tools/"
cp -- "$fixture/addr/fixture.tbl" "$release/addr/"
cp -- "$dll" "$release/wsteam.dll"
for tool in nextural-mcp nextural-check foehn; do
    printf 'released %s\n' "$tool" > "$release/bin/$tool"
    chmod +x "$release/bin/$tool"
done
reset_game
"$release/tools/nx-install" install "$game"
cmp -- "$dll" "$game/wsteam.dll"
cmp -- "$release/bin/foehn" "$game/nextural/foehn"

printf 'Installer tests passed\n'
