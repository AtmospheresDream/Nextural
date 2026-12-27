#!/usr/bin/env bash
set -euo pipefail
[[ $# == 2 ]] || { echo "usage: test_update.sh FOLDER FOEHN" >&2; exit 2; }
command -v openssl > /dev/null || { echo "skipped the updates of Foehn: needs openssl"; exit 0; }
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
mkdir -p -- "$1"
all=$(cd -- "$1" && mktemp -d "$PWD/run.XXXXXX")
foehn=$(realpath "$2") key=$all/key.pem
openssl genpkey -algorithm ed25519 -out "$key"
public=$(openssl pkey -in "$key" -pubout -outform DER | tail -c 32 | od -An -v -tx1 | sed 's/ \(..\)/0x\1,/g' | tr -d '\n')
printf '#define NX_GET_%s\n' 'HOST "127.0.0.1"' 'PORT 1' 'SECURE 0' 'SERIAL_MIN 0' 'KEY_COUNT 1' "KEYS {{$public}}" > "$all/nx_get_test.h"
given=1.1.0
make -s -C "$root" NX_VERSION="-DNX_VERSION='\"$given\"'" GET_TEST="$all/nx_get_test.h" build/get-test/nextural-update > "$all/make.log" 2>&1 || { cat -- "$all/make.log"; exit 1; }
export HOME=$all/home XDG_DATA_HOME= XDG_CONFIG_HOME= XDG_CACHE_HOME= XDG_STATE_HOME= PULSE_SERVER=none LC_ALL=C
unset FOEHN_FENCE FOEHN_UPDATES
versions=$HOME/.local/share/nextural/versions
game=$all/game
offer=$game/nextural/for-foehn
now=$(date +%s)
other=$all/other.pem

fail() { printf 'FAIL: %s\n' "$*" >&2; exit 1; }
aside() { mv -- "$1" "$(mktemp -d "$all/aside/XXXXXX")/"; }
le() { local n=$1 i text=; for ((i = 0; i < $2; i++)); do printf -v text '%s\\x%02x' "$text" $((n >> 8 * i & 255)); done; printf "$text"; }
size() { stat -Lc %s -- "$1"; }
sum() { sha256sum < "$1" | cut -d ' ' -f 1; }
pack() {
    local name=nextural/foehn shared=$all/shared n
    n=$(size "$1")
    { printf '\x14\0\0\0\0\0\0\0\x21\0'; gzip -c -- "$1" | tail -c 8 | head -c 4; le "$n" 4; le "$n" 4; le ${#name} 2; le 0 2; } > "$shared"
    {
        printf 'PK\x03\x04'; cat -- "$shared"; printf '%s' "$name"; cat -- "$1"
        printf 'PK\x01\x02\x14\0'; cat -- "$shared"; le 0 10; le 0 4; printf '%s' "$name"
        printf 'PK\x05\x06\0\0\0\0\x01\0\x01\0'; le $((46 + ${#name})) 4; le $((30 + ${#name} + n)) 4; le 0 2
    } > "$2"
}
sign() {
    printf 'nextural mod list 1\n' | cat - "$2" > "$all/message"
    openssl pkeyutl -sign -inkey "$1" -rawin -in "$all/message" -out "$all/signature"
    printf 'NXLIST1\nsign = %s %s\n\n' "$(openssl pkey -in "$1" -pubout -outform DER | tail -c 32 | sha256sum | head -c 16)" \
        "$(od -An -v -tx1 "$all/signature" | tr -d ' \n')"
    cat -- "$2"
}
make_offer() {
    [[ ! -e $offer ]] || aside "$offer"
    mkdir -p -- "$offer"
    printf 'format = 1\nserial = %s\nmade = %s\nuntil = %s\n[nextural %s]\nloader = 1 %064d\nfoehn = %s %s\n' \
        "$2" "${4:-$((now - 60))}" "${5:-$((now + 86400))}" "$1" 0 "$(size "$3")" "$(sum "$3")" > "$all/body"
    cp -- "$3" "$offer/foehn.zip"
    sign "$key" "$all/body" > "$offer/list"
}
offer_of() {
    make_offer "$1" 10 "$all/$1.zip"
    sed -i 's/^\[nextural \(.*-beta\)/[beta \1/' "$all/body"
    printf '[%s]\nloader = 1 %064d\nfoehn = 1 %064d\n' "$2" 0 0 >> "$all/body"
    sign "$key" "$all/body" > "$offer/list"
    [[ $# == 2 ]] || printf 'from = %s\n' "$3" > "$offer/back.txt"
}
loader() { printf '%s %064d\n' "$1" 0 > "$game/nextural/current.txt"; }
runs() {
    local try got
    for try in 1 2 3; do
        got=$(chosen)
        [[ $got == "$1" && ! -s $all/why ]] || fail "$2, start $try: $got is started and not $1"
        "$all/download/bin/nextural-update" --ended "$got"
    done
}
play() { "$all/download/tools/play" "$game" "$@" > "$all/told" 2>&1; }
named() {
    local was new=$1
    was=$(grep -aom 1 'nextural version [0-9a-z.-]*' "$foehn" | head -n 1)
    was=${was#nextural version }
    while (( ${#new} < 4 * (${#was} - ${#1}) + ${#1} )); do new+='\x00'; done
    sed "s/nextural version $was/nextural version $new/" "$foehn"
}
program() {
    named "$1" > "$all/foehn-$1"
    pack "$all/foehn-$1" "$all/$1.zip"
}
chosen() { "$all/download/bin/nextural-update" "$game" "$all/download/bin/foehn" 2> "$all/why"; }
state() {
    find "$HOME/.local/share" "$all/download" -not -name state.txt -printf '%p %y %m ' \( -type f -exec sha256sum {} \; -o -printf '\n' \) | sort
}
stays() {
    local before got
    before=$(state)
    got=$(chosen)
    [[ $got == "$1" ]] || fail "$2: $got is started and not $1"
    [[ $(state) == "$before" ]] || { diff <(echo "$before") <(state) || :; fail "$2: something has changed"; }
    [[ -s $all/why ]] || fail "$2: no word about it"
}
damage() { printf x | dd of="$1" bs=1 seek=9999 conv=notrunc status=none; }

mkdir -p "$HOME" "$game" "$all/aside" "$all/download/bin" "$all/download/tools"
openssl genpkey -algorithm ed25519 -out "$other"
cp -- "$root/foehn/tools/play" "$all/download/tools/"
cp -- "$root/build/get-test/nextural-update" "$all/download/bin/nextural-update"
named "$given" > "$all/download/bin/foehn"
chmod 755 "$all"/download/*/*
for_foehn=(-O1 -Wall -Wextra -msse -fno-builtin -fno-omit-frame-pointer -nostdlib)
i686-w64-mingw32-gcc "${for_foehn[@]}" -Wl,--image-base,0x400000,--disable-dynamicbase,-e,_start -o "$game/Zortch.exe" "$root/tests/update/takeover.c" -lkernel32
i686-w64-mingw32-gcc "${for_foehn[@]}" -shared -Wl,-e,_start@12 -o "$game/tell.dll" "$root/tests/update/tell.c" -lkernel32
own=$all/download/bin/foehn
[[ $(size "$own") == "$(size "$foehn")" ]] || fail "the version in $foehn has another length"
program 1.1.1
program 1.1.2

play quiet || { cat -- "$all/told"; fail "the game does not start"; }
[[ $(chosen) == "$own" && ! -s $all/why ]] || fail "a game without an update does not start its own Foehn"
make_offer 1.1.1 5 "$all/1.1.1.zip"
play quiet
first=$versions/1.1.1/foehn
cmp -- "$first" "$all/foehn-1.1.1"
[[ $(stat -c %a "$first") == 755 && $(cat "$versions/tries.txt") == '1.1.1 ok' ]] || fail "the update did not run"
[[ $(chosen) == "$first" && ! -s $all/why ]] || fail "the update is not used"
play v
grep -qx 'version 1.1.1.0' "$HOME/.local/state/foehn/last.log" || fail "the new Foehn does not tell its version"
"$first" "$game/Zortch.exe" v 2>&1 | grep -qx 'version none' || fail "a Foehn that nobody updates tells a version"
aside "$versions/1.1.1"
play quiet
cmp -- "$first" "$all/foehn-1.1.1"
truncate -s 5000 "$first"
[[ $(chosen) == "$first" ]] || fail "a damaged Foehn is not put back"
cmp -- "$first" "$all/foehn-1.1.1"
play quiet
[[ $(cat "$versions/tries.txt") == '1.1.1 ok' ]] || fail "the Foehn that was put back did not run"
play a
grep -qx 'started again' "$HOME/.local/state/foehn/last.log" || fail "the game does not start again when it asks for it"
[[ $(cat "$versions/tries.txt") == '1.1.1 ok' ]] || fail "a game that starts again counts as one that failed"
"$first" "$game/Zortch.exe" a 2>&1 | grep -qx 'nobody starts it again' || fail "a Foehn without tools/play promises another start"
echo "ok    a signed Foehn is used at the next start and put back when it is lost or damaged"

printf mine > "$game/mine"
for file in "$versions"/{current,tries,state}.txt "$first" "$own" "$all"/download/{bin/nextural-update,tools/play}; do
    [[ -f $file ]] || fail "$file is missing, so the mod has nothing to attack"
done
before=$(state)
code=0
play '!' || code=$?
if [[ $code == 42 ]]; then
    echo "skipped the mod that has taken over the game: this kernel has no Landlock"
else
    [[ $code == 0 ]] || { cat -- "$all/told"; fail "a mod that has taken over the game reaches the versions"; }
    [[ $(state) == "$before" ]] || fail "a mod that has taken over the game has changed something"
    ! FOEHN_FENCE=off play '!' || fail "the attack does not see that the fence is missing"
    [[ $(state) == "$before" ]] || fail "the attack without a fence has changed something"
    echo "ok    a mod that has taken over the game changes no program and no note outside"
fi

printf '\x7fELF of a mod' > "$all/evil"
pack "$all/evil" "$all/evil.zip"
make_offer 1.1.2 6 "$all/evil.zip"
{ printf 'NXLIST1\n\n'; cat -- "$all/body"; } > "$offer/list"
stays "$first" "a list without a signature"
make_offer 1.1.2 6 "$all/evil.zip"
ours=$(sed -n '2s/^\(sign = .\{16\}\).*/\1/p' "$offer/list")
sign "$other" "$all/body" > "$offer/list"
stays "$first" "a list with a signature of somebody else"
sed -i "2s/^sign = .\{16\}/$ours/" "$offer/list"
stays "$first" "a list with the name of our key and a signature of somebody else"
make_offer 1.1.2 6 "$all/1.1.2.zip"
sed -i 's/^\[nextural 1.1.2\]/[nextural 9.9.9]/' "$offer/list"
stays "$first" "a signed list that was changed"
make_offer 1.1.2 6 "$all/1.1.2.zip"
cp -- "$all/evil.zip" "$offer/foehn.zip"
stays "$first" "a signed list with another archive"
make_offer 1.1.2 6 "$all/1.1.2.zip"
damage "$offer/foehn.zip"
stays "$first" "a signed list with an archive that has one other byte"
make_offer 1.1.2 4 "$all/1.1.2.zip"
stays "$first" "an older list"
make_offer 1.1.2 6 "$all/1.1.2.zip" $((now - 90000)) $((now - 60))
stays "$first" "a list that has expired"
make_offer 1.1.2 6 "$all/1.1.2.zip"
aside "$offer/foehn.zip"
mkfifo "$offer/foehn.zip"
stays "$first" "a pipe in place of the archive"
make_offer 1.1.2 6 "$all/1.1.2.zip"
mv -- "$offer/list" "$all/list"
ln -s "$all/list" "$offer/list"
stays "$first" "a link in place of the list"
make_offer 1.1.2 6 "$all/1.1.2.zip"
truncate -s 5G "$offer/foehn.zip"
stays "$first" "an archive of 5 GB"
make_offer 1.0.9 7 "$all/evil.zip"
[[ $(chosen) == "$first" && ! -e $versions/1.0.9 ]] || fail "an older version comes back"
echo "ok    nothing is used that is not signed, not whole or older"

make_offer 1.1.2 8 "$all/1.1.2.zip"
second=$versions/1.1.2/foehn
for try in 1 2; do
    ! play 1 || fail "the second update has started"
    grep -q 'stopped with status 1' "$all/told"
    [[ $(cat "$versions/tries.txt") == "1.1.2 $try" ]] || fail "start $try of the second update is not counted"
done
[[ $(chosen) == "$first" ]] || fail "after two failed starts the old Foehn does not come back"
aside "$offer"
[[ $(chosen) == "$first" ]] || fail "the update that failed twice comes back"
aside "$versions/tries.txt"
[[ $(chosen) == "$second" ]] || fail "the second update is gone"
damage "$second"
[[ $(chosen) == "$first" ]] || fail "a damaged version is started"
aside "$second"
[[ $(chosen) == "$first" ]] || fail "a missing version is started"
aside "$first"
[[ $(chosen) == "$own" ]] || fail "without the versions the own Foehn does not start"
play quiet
echo "ok    a Foehn that does not start or is damaged gives way to the one before"

chmod 777 "$versions"
[[ $(chosen) == "$own" && -s $all/why ]] || fail "a folder that is open to others is used"
aside "$versions"
mkdir "$game/theirs"
chmod 700 "$game/theirs"
ln -s "$game/theirs" "$versions"
make_offer 1.1.1 9 "$all/1.1.1.zip"
[[ $(chosen) == "$own" && -s $all/why ]] || fail "a link into the game's folder is used"
[[ $(XDG_DATA_HOME=$game/theirs chosen) == "$own" && -s $all/why ]] || fail "versions inside the game's folder are used"
echo "ok    versions are only kept where nobody else can write"

beta=1.2.0-beta.1
printf '\x7fELF of the beta' > "$all/foehn-beta"
pack "$all/foehn-beta" "$all/$beta.zip"
printf '\x7fELF of the finished one' > "$all/foehn-finished"
pack "$all/foehn-finished" "$all/1.1.0.zip"
rm -- "$versions"
for given in 1.1.0 1.1.0-beta.3; do
    make -s -C "$root" BUILD="$all/$given" RUST_TARGET_DIR="$root/build/rust" NX_VERSION="-DNX_VERSION='\"$given\"'" \
        GET_TEST="$all/nx_get_test.h" "$all/$given/get-test/nextural-update" > "$all/make.log" 2>&1 || { cat -- "$all/make.log"; exit 1; }
    cp -- "$all/$given/get-test/nextural-update" "$all/download/bin/nextural-update"
    finished=$versions/1.1.0/foehn
    [[ $given != 1.1.0 ]] || finished=$own
    loader 1.1.0
    offer_of $beta 'nextural 1.1.0'
    runs "$own" "$given: a yes to a beta that was cut off before the loader was in place"
    for round in 1 2; do
        loader $beta
        offer_of $beta 'nextural 1.1.0'
        runs "$versions/$beta/foehn" "$given: the beta, round $round"
        offer_of 1.1.0 "beta $beta" $beta
        runs "$versions/$beta/foehn" "$given: a way back that was cut off before the loader was in place, round $round"
        loader 1.1.0
        runs "$finished" "$given: the way back, round $round"
    done
    loader 1.1.1
    offer_of 1.1.1 "beta $beta"
    runs "$versions/1.1.1/foehn" "$given: a finished version below the beta that was left"
    aside "$versions"
    loader 1.1.0
    offer_of 1.1.0 "beta $beta"
    runs "$finished" "$given: the finished version"
    loader $beta
    offer_of $beta 'nextural 1.1.0'
    for try in 1 2; do
        [[ $(chosen) == "$versions/$beta/foehn" ]] || fail "$given: start $try of the beta that fails"
    done
    runs "$finished" "$given: a beta that failed twice"
    loader 1.1.1
    offer_of 1.1.1 "beta $beta"
    runs "$versions/1.1.1/foehn" "$given: a finished version below the beta that failed twice"
    aside "$versions"
done
echo "ok    Foehn goes to a beta and back together with the loader, also twice and to the version of the download"
echo "ok    a finished version is taken although a higher beta was left or failed twice"
