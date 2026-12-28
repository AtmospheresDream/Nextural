set -eu
game=$(mktemp -d "$2/menu-XXXXXX")
trap 'rm -r "$game"' EXIT
cp foehn/build/load.exe "$1" "$game/"
for dir in symbolic hard plain missing; do
    for id in alpha bravo; do
        mkdir -p "$game/$dir/$id"
        printf 'format=1\nid=%s\ntitle=%s\nversion=1.0.0\n' "$id" "$id" > "$game/$dir/$id/mod.txt"
    done
    printf 'format=1\nenabled=alpha,bravo\n' > "$game/$dir/active.txt"
done
printf 'alpha\nbravo\n' > "$game/order.txt"
ln -s ../order.txt "$game/symbolic/loadorder.txt"
ln "$game/order.txt" "$game/hard/loadorder.txt"
cp "$game/order.txt" "$game/plain/loadorder.txt"
mkdir "$game/saved"
cp "$game/plain/active.txt" "$game/saved/list.txt"
ln "$game/saved/list.txt" "$game/saved/active.txt"
timeout 30 foehn/build/foehn "$game/load.exe" menu.dll
test -L "$game/symbolic/loadorder.txt"
test "$game/hard/loadorder.txt" -ef "$game/order.txt"
test "$game/saved/active.txt" -ef "$game/saved/list.txt"
cmp "$game/saved/active.txt" "$game/plain/active.txt"
printf 'alpha\nbravo\n' | cmp - "$game/order.txt"
printf 'bravo\nalpha\n' | cmp - "$game/plain/loadorder.txt"
cmp "$game/plain/loadorder.txt" "$game/missing/loadorder.txt"
test -z "$(find "$game" -name '.nx-write-*' -print -quit)"
