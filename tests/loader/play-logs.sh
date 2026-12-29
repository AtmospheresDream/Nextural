set -eu
XDG_STATE_HOME=$(mktemp -d "$1/logs.XXXXXX")
trap 'rm -rf "$XDG_STATE_HOME"' EXIT
d=$XDG_STATE_HOME/foehn
mkdir "$d"
printf latest > "$d/last.log"
touch -d '2026-12-24 10:20:30Z' "$d/last.log"
touch "$d"/last-200001{01..11}-000000Z.log "$d/last-!Z.log" "$d/last-00000000-00000xZ.log"
chmod a-w "$d/last-20000101-000000Z.log"
ln -s last.log "$d/last-20300101-000000Z.log"
mkdir "$d/last-20310101-000000Z.log"
source <(sed -n '/^LOG=/,/^UPDATE=/{ /^UPDATE=/!p; }' foehn/tools/play)
test -f "$d/last-!Z.log" && test -f "$d/last-00000000-00000xZ.log" || { echo 'FAIL removed a non-log'; exit 1; }
test -L "$d/last-20300101-000000Z.log"
test -d "$d/last-20310101-000000Z.log"
test "$(cat "$d/last-20261224-102030Z.log")" = latest
for i in {01..03}; do test ! -e "$d/last-200001$i-000000Z.log"; done
for i in {04..11}; do test -f "$d/last-200001$i-000000Z.log"; done
printf second > "$d/last.log"
touch -d '2026-12-24 10:20:30Z' "$d/last.log"
source <(sed -n '/^LOG=/,/^UPDATE=/{ /^UPDATE=/!p; }' foehn/tools/play)
test "$(cat "$d/last-20261224-102030Z.log")" = latest
test "$(cat "$d/last-20261224-102030Z.log.01")" = second
test ! -e "$d/last-20000104-000000Z.log"
echo 'Foehn logs: nine archives kept, other files left alone'
