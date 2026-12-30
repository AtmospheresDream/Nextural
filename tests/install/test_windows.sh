#!/usr/bin/env bash
set -euo pipefail

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
wine=${WINE:-wine}
mkdir -p "$root/build"
tmp=$(mktemp -d "$root/build/install-windows.XXXXXX")
export WINEPREFIX="$tmp/prefix" WINEDEBUG=-all WINEDLLOVERRIDES='mscoree,mshtml=' LC_ALL=C.UTF-8
unset DISPLAY WAYLAND_DISPLAY SESSION_MANAGER DESKTOP_AUTOSTART_ID
trap '"${wine}server" -k 2> /dev/null || true; chmod 755 "$game" 2> /dev/null || true; rm -rf -- "$tmp"' EXIT

drive="$WINEPREFIX/drive_c"
timeout 300 "$wine" cmd /c exit > "$tmp/start.log" 2>&1 || { cat "$tmp/start.log"; exit 1; }
timeout 60 "$wine" winecfg -v vista > "$tmp/start.log" 2>&1 || { cat "$tmp/start.log"; exit 1; }
unpacked="$drive/Spiele für Zoë (neu) & mehr/nextural-1.0.3"
game="$drive/Program Files (x86)/Größe & Co/Zortch"
mkdir -p "$unpacked/bin" "$unpacked/examples" "$unpacked/tools" "$unpacked/nextural/1.1.0" "$game"
cp -R -- "$root/examples/bottomless" "$unpacked/examples/"
cp -R -- "$root/tools/old" "$unpacked/tools/"
cp -- "$root"/tools/windows/*.cmd "$unpacked/"
printf 'original wrapper\n' > "$tmp/original"
head -c 1000001 /dev/zero > "$unpacked/wsteam.dll"
head -c 1000002 /dev/zero > "$tmp/older"
printf 'the loader\n' > "$unpacked/nextural/1.1.0/nextural.dll"
printf '1.1.0 %s\n' "$(sha256sum < "$unpacked/nextural/1.1.0/nextural.dll" | cut -c1-64)" > "$unpacked/nextural/current.txt"
for tool in nextural-mcp nextural-check nxmap; do printf '%s\n' "$tool" > "$unpacked/bin/$tool.exe"; done

run() {
    local script=$1 rc=0
    shift
    (cd "$unpacked" && timeout 60 "$wine" cmd /c "$script" "$@") < "${answer:-/dev/null}" > "$tmp/out" 2>&1 || rc=$?
    return "$rc"
}
say() { printf 'not ok: %s\n' "$1"; tr -d '\r' < "$tmp/out"; ls -l "$game"; exit 1; }
good() { local what=$1; shift; run "$@" || say "$what"; }
bad() { local what=$1; shift; if run "$@"; then say "$what"; fi; }
told() { tr -d '\r' < "$tmp/out" | grep -q "$1" || say "no message: $1"; }
is() { cmp -s -- "$1" "$game/$2" || say "$2 is not $1"; }
gone() { [[ ! -e $game/$1 ]] || say "$1 is still there"; }
fresh() {
    chmod 755 "$game"
    find "$game" -mindepth 1 -delete
    printf 'program\n' > "$game/Zortch.exe"
    cp -- "$tmp/original" "$game/wsteam.dll"
}
new_bottomless() { diff -r -- "$root/examples/bottomless" "$game/mods/bottomless" || say 'Bottomless is not the new one'; gone bottomless.new; }
layout() {
    is "$unpacked/wsteam.dll" wsteam.dll
    is "$unpacked/nextural/current.txt" nextural/current.txt
    is "$unpacked/nextural/1.1.0/nextural.dll" nextural/1.1.0/nextural.dll
    gone wsteam.new
    [[ -z $(find "$game/nextural" -name 'new-*') ]] || say 'a new file was left'
}
installed() { layout; is "$tmp/original" wsteam_orig.dll; }
folder='C:\Program Files (x86)\Größe & Co\Zortch'

fresh
printf 'keep me\n' > "$game/mods"
bad 'a file in the way of the mods folder' install.cmd "$folder"
told 'mods'
is "$tmp/original" wsteam.dll
gone wsteam_orig.dll
grep -qx 'keep me' "$game/mods" || say 'the file called mods changed'

fresh
good 'install into a named folder' install.cmd "$folder"
installed
[[ -d $game/mods ]] || say 'no mods folder'
is "$unpacked/bin/nextural-mcp.exe" nextural/nextural-mcp.exe
new_bottomless
printf 'my notes\n' > "$game/mods/bottomless/scripts/log.txt"
good 'install with a log in a subfolder' install.cmd "$folder"
grep -qx 'my notes' "$game/mods/bottomless/scripts/log.txt" || say 'the log in scripts was lost'
told 'left your copy of Bottomless'
rm -- "$game/mods/bottomless/scripts/log.txt"
for old in "$root"/tools/old/bottomless-*; do
    rm -r -- "$game/mods/bottomless"
    cp -R -- "$old" "$game/mods/bottomless"
    printf 'said something\n' > "$game/mods/bottomless/log.txt"
    good "install over $old" install.cmd "$folder"
    new_bottomless
    rm -r -- "$game/mods/bottomless"
    cp -R -- "$old" "$game/mods/bottomless"
    printf -- '-- mine\n' >> "$game/mods/bottomless/scripts/main.luau"
    good "install over a changed $old" install.cmd "$folder"
    told 'left your copy of Bottomless'
    grep -qx -- '-- mine' "$game/mods/bottomless/scripts/main.luau" || say 'a changed script was replaced'
    cp -- "$old/scripts/main.luau" "$game/mods/bottomless/scripts/"
    printf 'mine\n' > "$game/mods/bottomless/scripts/mine.luau"
    good "install over $old with one more file" install.cmd "$folder"
    told 'left your copy of Bottomless'
    [[ -f $game/mods/bottomless/scripts/mine.luau ]] || say 'a file of the player is gone'
done
printf 'changed by the player\n' > "$game/mods/bottomless/mod.txt"
printf 'keep me\n' > "$game/mods/mine"
good 'install twice, with the other kind of slash' install.cmd "${folder//\\//}"
installed
printf 'newer wrapper\n' > "$game/wsteam.dll"
cp -- "$game/wsteam.dll" "$tmp/newer"
good 'install after Steam put its file back' install.cmd "$folder"
layout
is "$tmp/newer" wsteam_orig.dll
mkdir -p "$game"/nextural/{1.1.1,1.1.0-beta.2,new-7,new-9,for-foehn}
for name in 1.1.1/nextural.dll 1.1.0-beta.2/nextural.dll new-7/nextural.dll new-8.txt for-foehn/list tries.txt update.txt list.txt starter.log; do printf 'x\n' > "$game/nextural/$name"; done
mkdir "$game/online"
printf 'mark' > "$game/online/mark"
good 'uninstall' uninstall.cmd "$folder"
is "$tmp/newer" wsteam.dll
gone wsteam_orig.dll
gone nextural
grep -qx 'keep me' "$game/mods/mine" || say 'the mods folder changed'
grep -qx 'changed by the player' "$game/mods/bottomless/mod.txt" || say 'the mod was replaced'
! grep -q 'account' "$tmp/out" || say 'an account for a game without one'
printf 'secret' > "$game/online/token"
if grep -q modsget "$tmp/out"; then say 'it names modsget, which is not there'; fi
mkdir -p "$game/modsget/kept"
printf 'keep me\n' > "$game/modsget/kept/mine"
good 'uninstall twice' uninstall.cmd "$folder"
told 'The folder modsget'
grep -qx 'keep me' "$game/modsget/kept/mine" || say 'the modsget folder changed'
is "$tmp/newer" wsteam.dll
told 'The online folder links this game'
! grep -q 'secret' "$tmp/out" || say 'the token was shown'

fresh
good 'install before Steam puts its file back' install.cmd "$folder"
cp -- "$tmp/newer" "$game/wsteam.dll"
good 'uninstall after Steam put its file back' uninstall.cmd "$folder"
is "$tmp/newer" wsteam.dll
gone wsteam_orig.dll

fresh
mv -- "$game/wsteam.dll" "$game/wsteam_orig.dll"
cp -- "$tmp/older" "$game/wsteam.dll"
mkdir "$game/nextural"
printf 'x\n' > "$game/nextural/tries.txt"
printf 'mine\n' > "$game/nextural/notes"
good 'install over 1.0.2' install.cmd "$folder"
installed
[[ -f $game/nextural/tries.txt ]] || say 'tries.txt is gone'
good 'uninstall with a file of the player' uninstall.cmd "$folder"
is "$tmp/original" wsteam.dll
[[ $(ls "$game/nextural") == notes ]] || say 'nextural does not hold the file of the player alone'

fresh
good 'Zortch.exe dropped on the installer' install.cmd "$folder\\Zortch.exe"
installed

fresh
mv -- "$game/wsteam.dll" "$game/wsteam_orig.dll"
good 'finish an interrupted install' install.cmd "$folder"
installed

fresh
cp -- "$unpacked/wsteam.dll" "$game/wsteam.dll"
bad 'install without the original' install.cmd "$folder"
told 'Verify integrity'
bad 'uninstall without the original' uninstall.cmd "$folder"
is "$unpacked/wsteam.dll" wsteam.dll

if [[ $(id -u) != 0 ]]; then
    fresh
    chmod 555 "$game"
    bad 'install into a read-only folder' install.cmd "$folder"
    told 'could not be changed'
    is "$tmp/original" wsteam.dll
    gone wsteam_orig.dll
    chmod 755 "$game"
    good 'install when it can be written again, without the folder' install.cmd
    [[ ! -e $unpacked/folder.txt ]] || say 'the folder is still kept'
    chmod 555 "$game"
    bad 'uninstall from a read-only folder' uninstall.cmd "$folder"
    told 'could not be changed'
    installed
    rm -- "$unpacked/folder.txt"
fi

fresh
bad 'a folder without the game' install.cmd 'C:\windows'
told 'no Zortch.exe'
bad 'no folder and no Steam' install.cmd
told 'Could not find the Zortch folder'
printf '"%s"\r\n\r\n' "$folder" | iconv -t CP850 > "$tmp/typed"
answer="$tmp/typed" good 'a folder typed into the window' install.cmd
installed
place=$game
for game in "$drive/Program Files (x86)/Zortch" "$drive/Games/Zortch" "${unpacked%/*}/Zortch"; do
    mkdir -p "$game"
    fresh
    good "the game in $game, without Steam" install.cmd
    installed
    rm -r -- "$game"
done
game=$place

steam="$drive/Program Files (x86)/Steam"
mkdir -p "$steam/steamapps"
printf '"libraryfolders"\n{\n\t"0"\n\t{\n\t\t"path"\t\t"C:\\\\Program Files (x86)\\\\Steam"\n\t}\n\t"1"\n\t{\n\t\t"path"\t\t"C:\\\\More Games"\n\t\t"apps"\n\t\t{\n\t\t\t"2443360"\t\t"1"\n\t\t}\n\t}\n}\n' > "$steam/steamapps/libraryfolders.vdf"
"$wine" reg add 'HKCU\Software\Valve\Steam' /v SteamPath /d 'c:/program files (x86)/steam' /f > /dev/null 2>&1
fresh
mkdir -p "$drive/More Games/steamapps/common"
mv -- "$game" "$drive/More Games/steamapps/common/Zortch"
game="$drive/More Games/steamapps/common/Zortch"
good 'find the game in the second Steam library' install.cmd
installed
good 'find it again to remove Nextural' uninstall.cmd
is "$tmp/original" wsteam.dll
mkdir -p "$steam/steamapps/common"
mv -- "$game" "$steam/steamapps/common/Zortch"
game="$steam/steamapps/common/Zortch"
good 'find the game in the first Steam library' install.cmd
installed

fresh
for tool in xcopy reg fc; do printf '@echo planted > "%%~dp0ran.txt"\r\n' > "$game/$tool.cmd"; done
good 'programs of the same name in the game folder' install.cmd
installed
new_bottomless
good 'the same again, with a Bottomless to compare' install.cmd 'C:\Program Files (x86)\Steam\steamapps\common\Zortch'
gone ran.txt

fresh
cp -Rn -- "$unpacked/." "$game/"
apart=$unpacked unpacked=$game
bad 'unpacked into the game folder, its own file kept' install.cmd
told 'outside the game'
is "$tmp/original" wsteam.dll
gone wsteam_orig.dll
cp -- "$apart/wsteam.dll" "$game/wsteam.dll"
bad 'unpacked into the game folder over its own file' install.cmd
told 'Verify integrity'
told 'outside the game'
cp -- "$tmp/original" "$game/wsteam_orig.dll"
good 'unpacked into the game folder, its own file kept under the other name' install.cmd
installed
unpacked=$apart

mv -- "$unpacked/nextural/1.1.0/nextural.dll" "$tmp/away"
bad 'only half unpacked' install.cmd "$folder"
told 'not complete'
mv -- "$tmp/away" "$unpacked/nextural/1.1.0/nextural.dll"
mv -- "$unpacked/wsteam.dll" "$tmp/away"
bad 'started from inside the ZIP file' install.cmd
told 'Unpack the whole ZIP'
mv -- "$tmp/away" "$unpacked/wsteam.dll"
timeout 60 "$wine" winecfg -v win10 > "$tmp/start.log" 2>&1 || { cat "$tmp/start.log"; exit 1; }
fresh
good 'install on Windows 10' install.cmd 'C:\Program Files (x86)\Steam\steamapps\common\Zortch'
installed
new_bottomless
good 'install on Windows 10 over an older Bottomless' install.cmd 'C:\Program Files (x86)\Steam\steamapps\common\Zortch'
installed
good 'uninstall on Windows 10' uninstall.cmd 'C:\Program Files (x86)\Steam\steamapps\common\Zortch'
is "$tmp/original" wsteam.dll
gone nextural
echo 'install.cmd and uninstall.cmd: ok'
