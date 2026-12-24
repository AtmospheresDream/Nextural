export SDL_VIDEODRIVER=wayland WAYLAND_DISPLAY=foehn-test
unset DISPLAY
declare -A CODES=([Escape]=1 [grave]=41 [space]=57 [Return]=28)
while read -r first letters; do
	for ((i = 0; i < ${#letters}; i++)); do CODES[${letters:i:1}]=$((first + i)); done
done <<'ROWS'
2 1234567890
16 qwertyuiop
30 asdfghjkl
44 zxcvbnm
ROWS

order() { printf '%s\n' "$@" >&8; }
open_stage() {
	OUT=$(mkdir -p "$1" && cd "$1" && pwd)
	rm -f "$OUT"/*.png
	export FOEHN_TEST=$OUT/pipe FOEHN_FENCE=${FOEHN_FENCE:-off} XDG_RUNTIME_DIR=$OUT/run
	mkdir -p -m 700 "$XDG_RUNTIME_DIR"
	rm -f "$FOEHN_TEST" "$OUT/orders" "$XDG_RUNTIME_DIR"/*
	mkfifo "$FOEHN_TEST" "$OUT/orders"
	exec 9<> "$FOEHN_TEST" 8<> "$OUT/orders"
	nice -n 19 "$HERE/build/wayland" $WAYLAND_DISPLAY 1280x960 <&8 > "$OUT/wayland.log" 2>&1 9>&- &
	XPID=$!
	sleep 1
	grep -q ready "$OUT/wayland.log" || { echo "the Wayland stand-in did not start"; cat "$OUT/wayland.log"; exit 1; }
}
close_stage() {
	stop_game
	"$HERE/tools/stop" build/wayland "$XPID"
	rm -f "$FOEHN_TEST" "$OUT/orders"
}
shot() {
	local i was
	N=$((N + 1)) SHOT=$OUT/$(printf %02d $N)-$1.png
	was=$(grep -cE '^(saved|no picture)' "$OUT/wayland.log")
	order "shot $OUT/shot.ppm"
	for i in $(seq 50); do [ "$(grep -cE '^(saved|no picture)' "$OUT/wayland.log")" -gt "$was" ] && break; sleep 0.05; done
	convert "$OUT/shot.ppm" "$SHOT"
}
xdotool() {
	local i
	while [ $# -gt 0 ]; do
		case $1 in
		sleep) sleep $2; shift 2 ;;
		mousemove) order "to $2 $3"; shift 3 ;;
		mousemove_relative) [ "$2" = -- ] && shift; order "turn $2 $3"; shift 3 ;;
		mousedown) order "button $((271 + $2)) 1"; shift 2 ;;
		mouseup) order "button $((271 + $2)) 0"; shift 2 ;;
		click) order "wheel $((($2 - 4) * 2 - 1))"; shift 2 ;;
		keydown) order "key ${CODES[$2]} 1"; shift 2 ;;
		keyup) order "key ${CODES[$2]} 0"; shift 2 ;;
		key) order "key ${CODES[$2]} 1"; sleep 0.05; order "key ${CODES[$2]} 0"; shift 2 ;;
		type)
			for ((i = 0; i < ${#4}; i++)); do
				case ${4:i:1} in ' ') xdotool key space ;; *) xdotool key "${4:i:1}" ;; esac
				sleep 0.06
			done
			shift 4 ;;
		*) echo "wayland.sh: no $1" >&2; return 1 ;;
		esac
	done
}
lose_focus() { order "focus 0"; }
regain_focus() { order "focus 1"; sleep 1; }
