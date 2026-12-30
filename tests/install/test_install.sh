#!/usr/bin/env bash
set -euo pipefail

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
mkdir -p -- "$root/build"
tmp=$(mktemp -d -- "$root/build/install.XXXXXXXX")
open=$(mktemp -d /tmp/nextural-install.XXXXXXXX)
trap 'rm -rf -- "$tmp" "$open"' EXIT

fixture="$tmp/Nextural checkout"
game="$tmp/Fake game"
mkdir -p "$fixture/tools" "$fixture/addr" "$fixture/build/win32/loader" "$fixture/build/win32/starter" "$fixture/examples" "$game"
cp -- "$root/tools/nx-install" "$fixture/tools/"
cp -R -- "$root/examples/bottomless" "$fixture/examples/"
cp -R -- "$root/tools/old" "$fixture/tools/"
dll="$fixture/build/win32/loader/wsteam.dll"
starter="$fixture/build/win32/starter/wsteam.dll"
own="$game/nextural"
printf 'dummy executable\n' > "$tmp/exe"
printf 'original wrapper\n' > "$tmp/original"
printf '\x00nextural start-up\n\x00dummy loader' > "$dll"
printf '\x00nextural start-up\n\x00dummy starter' > "$starter"
printf 'exe_sha256 = %s\n' "$(sha256sum < "$tmp/exe" | cut -d ' ' -f 1)" > "$fixture/addr/fixture.tbl"

export XDG_DATA_HOME="$tmp/data"
helpers="$XDG_DATA_HOME/nextural"
run() { "$fixture/tools/nx-install" "$@"; }
refuse() {
    if run "$@" > "$tmp/result" 2>&1; then
        printf 'Unexpected success: %s\n' "$*" >&2
        exit 1
    fi
}
installed() {
    cmp -- "$tmp/original" "$game/wsteam_orig.dll"
    cmp -- "$starter" "$game/wsteam.dll"
    cmp -- "$2" "$own/$1/nextural.dll"
    test "$(cat "$own/current.txt")" = "$1 $(sha256sum < "$2" | cut -d ' ' -f 1)"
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
installed source "$dll"
test -d "$game/mods"
printf 'keep me\n' > "$game/mods/my-mod"
diff -r -- "$root/examples/bottomless" "$game/mods/bottomless"
test ! -e "$game/mods/active.txt"
version=$(sed -n 's/^version = //p' "$root/examples/bottomless/mod.txt")
for old in "$root"/tools/old/bottomless-*; do
    grep -qx "version = ${old##*-}" "$old/mod.txt"
    if [[ $version == "${old##*-}" ]]; then
        printf 'Bottomless %s is already out, raise the version in examples/bottomless/mod.txt\n' "$version" >&2
        exit 1
    fi
    grep -q "^saves_from = .*${old##*-}" "$root/examples/bottomless/mod.txt"
    rm -r -- "$game/mods/bottomless"
    cp -R -- "$old" "$game/mods/bottomless"
    printf 'said something\n' > "$game/mods/bottomless/log.txt"
    run install "$game"
    diff -r -- "$root/examples/bottomless" "$game/mods/bottomless"
    test -z "$(find "$game" -name '.nx-install.*')"
    rm -r -- "$game/mods/bottomless"
    cp -R -- "$old" "$game/mods/bottomless"
    printf 'my notes\n' > "$game/mods/bottomless/scripts/log.txt"
    run install "$game" > "$tmp/result"
    grep -qx 'my notes' "$game/mods/bottomless/scripts/log.txt"
    grep -q 'left your copy of Bottomless' "$tmp/result"
    rm -- "$game/mods/bottomless/scripts/log.txt"
    printf -- '-- mine\n' >> "$game/mods/bottomless/scripts/main.luau"
    run install "$game" > "$tmp/result"
    grep -q 'left your copy of Bottomless' "$tmp/result"
    grep -qx -- '-- mine' "$game/mods/bottomless/scripts/main.luau"
    cp -- "$old/scripts/main.luau" "$game/mods/bottomless/scripts/"
    printf 'mine\n' > "$game/mods/bottomless/scripts/mine.luau"
    run install "$game" > "$tmp/result"
    grep -q 'left your copy of Bottomless' "$tmp/result"
    test -f "$game/mods/bottomless/scripts/mine.luau"
done
ln -s "$root/examples/bottomless" "$tmp/linked"
rm -r -- "$game/mods/bottomless"
mv -T -- "$tmp/linked" "$game/mods/bottomless"
run install "$game" > "$tmp/result"
test -L "$game/mods/bottomless"
rm -- "$game/mods/bottomless"
run install "$game"
printf 'changed by the player\n' > "$game/mods/bottomless/mod.txt"
printf '\x00nextural start-up\n\x00updated loader' > "$tmp/updated loader.dll"
run install "$game" --dll "$tmp/updated loader.dll"
installed source "$tmp/updated loader.dll"
run install "$game" --dll "$tmp/updated loader.dll"
installed source "$tmp/updated loader.dll"
run status "$game" > "$tmp/result"
grep -qi 'Nextural' "$tmp/result"
grep -qi 'wsteam_orig.dll' "$tmp/result"

cp -- "$tmp/original" "$game/wsteam.dll"
run install "$game"
installed source "$dll"
mkdir -p "$own/1.1.1" "$own/1.1.0" "$own/for-foehn" "$own/new-7" "$game/modsget/kept"
cp -- "$dll" "$own/1.1.1/nextural.dll"
cp -- "$dll" "$own/1.1.0/nextural.dll"
printf 'mine\n' > "$own/1.1.0/notes"
for name in tries.txt update.txt list.txt starter.log new-7/nextural.dll new-8.txt for-foehn/list; do printf 'x\n' > "$own/$name"; done
printf 'keep me\n' > "$game/modsget/kept/mine"
mkdir "$game/online"
printf 'secret' > "$game/online/token"
run uninstall "$game" > "$tmp/result"
grep -q 'modsget left in place' "$tmp/result"
grep -q 'The online folder links this game' "$tmp/result"
test "$(cat "$game/online/token")" = secret
rm "$game/online/token"
run uninstall "$game" > "$tmp/result"
! grep -q 'account' "$tmp/result" || exit 1
grep -qx 'keep me' "$game/modsget/kept/mine"
rm -r "$game/modsget" "$game/online"
cmp -- "$tmp/original" "$game/wsteam.dll"
test ! -e "$game/wsteam_orig.dll"
test "$(cd "$own" && find . -type f)" = ./1.1.0/notes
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
if grep 'look for MODS' "$tmp/result"; then exit 1; fi
cmp -- "$starter" "$game/wsteam.dll"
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
cmp -- "$starter" "$game/wsteam.dll"
run uninstall "$game"
cmp -- "$tmp/original" "$game/wsteam.dll"

if [[ $(id -u) != 0 ]]; then
    reset_game
    chmod 555 "$game"
    refuse install "$game"
    grep -q 'read-only for you' "$tmp/result"
    chmod 755 "$game"
    mkdir "$game/mods"
    chmod 555 "$game/mods"
    refuse install "$game"
    chmod 755 "$game/mods"
    cmp -- "$tmp/original" "$game/wsteam.dll"
    test ! -e "$game/wsteam_orig.dll"
    grep -q 'mods is read-only for you' "$tmp/result"
    run install "$game"
    chmod 555 "$own"
    refuse install "$game" --dll "$tmp/updated loader.dll"
    chmod 755 "$own"
    installed source "$dll"
    grep -q 'read-only for you' "$tmp/result"
    chmod 555 "$game"
    refuse uninstall "$game"
    grep -q 'read-only for you' "$tmp/result"
    chmod 755 "$game"
    installed source "$dll"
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
cmp -- "$dll" "$library/steamapps/common/Zortch/nextural/source/nextural.dll"
HOME="$tmp/home" run uninstall
cmp -- "$tmp/original" "$library/steamapps/common/Zortch/wsteam.dll"

reset_game
run install "$game" > "$tmp/result"
grep -q 'make tools' "$tmp/result"
test ! -e "$helpers"
mkdir -p "$fixture/build/tools" "$game/nextural"
for tool in nextural-mcp nextural-check; do
    printf 'stand-in %s\n' "$tool" > "$fixture/build/tools/$tool"
    chmod +x "$fixture/build/tools/$tool"
    printf 'replaced by a mod\n' > "$game/nextural/$tool"
done
run install "$game" > "$tmp/result"
grep -q 'mcp remove' "$tmp/result"
test "$(ls "$game/nextural" | xargs)" = 'current.txt source'
run install "$game" > "$tmp/result"
if grep -q 'mcp remove' "$tmp/result"; then
    echo "The second install asked to remove MCP again" >&2
    exit 1
else
    test "$?" = 1
fi
grep -qF -- "$(printf '%q --game %q' "$helpers/nextural-mcp" "$game")" "$tmp/result"
cmp -- "$fixture/build/tools/nextural-mcp" "$helpers/nextural-mcp"
test -x "$helpers/nextural-check"
test "$(ls -A "$helpers" | wc -l)" = 2
run status "$game" > "$tmp/result"
grep -q 'tools: present' "$tmp/result"
if [[ $(id -u) != 0 ]]; then
    chmod 555 "$game"
    refuse uninstall "$game"
    chmod 755 "$game"
    test -x "$helpers/nextural-mcp"
fi
mkdir -p "$fixture/foehn/build"
printf 'stand-in foehn\n' > "$fixture/foehn/build/foehn"
chmod +x "$fixture/foehn/build/foehn"
run install "$game"
cmp -- "$fixture/foehn/build/foehn" "$helpers/foehn"
mkdir -p "$helpers/versions/1.1.1"
touch "$helpers/versions/1.1.1/foehn" "$helpers/versions/"{current,tries,state}.txt
run install "$game"
test ! -e "$helpers/versions"
mkdir -p "$helpers/versions/1.1.1"
touch "$helpers/versions/1.1.1/foehn" "$helpers/versions/current.txt"
printf 'keep me\n' > "$helpers/notes"
run uninstall "$game"
test "$(ls -A "$helpers")" = notes
rm -f -- "$helpers/notes"
run install "$game"
run uninstall "$game"
test ! -e "$helpers"
mkdir "$tmp/elsewhere"
touch "$tmp/elsewhere/foehn"
reset_game
ln -s "$tmp/elsewhere" "$game/nextural"
refuse install "$game"
grep -q 'Not a directory' "$tmp/result"
run uninstall "$game"
test -e "$tmp/elsewhere/foehn"
cmp -- "$tmp/original" "$game/wsteam.dll"
reset_game
cp -R -- "$fixture" "$game/unpacked here"
ln -s "$game" "$tmp/link to the game"
for unpacked in "$game" "$tmp/link to the game"; do
    for named in "$game" "$tmp/link to the game"; do
        if "$unpacked/unpacked here/tools/nx-install" install "$named" 2> "$tmp/result"; then exit 1; fi
        grep -q "into the game's folder" "$tmp/result"
        cmp -- "$tmp/original" "$game/wsteam.dll"
    done
done

release="$tmp/Unpacked release"
mkdir -p "$release/tools" "$release/bin" "$release/addr" "$release/nextural/1.1.0"
printf '1.1.0\n' > "$release/VERSION"
cp -- "$root/tools/nx-install" "$release/tools/"
cp -- "$fixture/addr/fixture.tbl" "$release/addr/"
cp -- "$starter" "$release/wsteam.dll"
cp -- "$dll" "$release/nextural/1.1.0/nextural.dll"
printf '1.1.0 %s\n' "$(sha256sum < "$dll" | cut -c1-64)" > "$release/nextural/current.txt"
for tool in nextural-mcp nextural-check foehn; do
    printf 'released %s\n' "$tool" > "$release/bin/$tool"
    chmod +x "$release/bin/$tool"
done
reset_game
cp -- "$tmp/updated loader.dll" "$game/wsteam.dll"
cp -- "$tmp/original" "$game/wsteam_orig.dll"
"$release/tools/nx-install" install "$game"
installed 1.1.0 "$dll"
cmp -- "$release/bin/foehn" "$helpers/foehn"
truncate -s -1 "$release/nextural/1.1.0/nextural.dll"
if "$release/tools/nx-install" install "$game" > "$tmp/result" 2>&1; then
    echo 'Installed a cut-off loader over a working copy' >&2
    exit 1
fi
grep -q 'nextural.dll' "$tmp/result"
installed 1.1.0 "$dll"
"$release/tools/nx-install" install "$game" --dll "$tmp/updated loader.dll"
installed source "$tmp/updated loader.dll"
cp -- "$dll" "$release/nextural/1.1.0/nextural.dll"
run uninstall "$game"
cp -R -- "$release" "$open/release"
ln -s "$open" "$tmp/link to tmp"
for unpacked in "$open" "$tmp/link to tmp"; do
    if "$unpacked/release/tools/nx-install" install "$game" 2> "$tmp/result"; then exit 1; fi
    grep -q 'unpacked into /tmp' "$tmp/result"
    test ! -e "$helpers"
    cmp -- "$tmp/original" "$game/wsteam.dll"
done

printf 'Installer tests passed\n'
