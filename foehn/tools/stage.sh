HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
unset SESSION_MANAGER DESKTOP_AUTOSTART_ID SteamAppId SteamGameId SteamOverlayGameId SteamEnv LD_PRELOAD WAYLAND_DISPLAY
. "$HERE/tools/slot.sh"
take_slot "${PORT:-}" "${FOEHN_DISPLAY:-}" "${JOIN_DISPLAY:-}"
export DISPLAY=:$BASE SDL_VIDEODRIVER=x11 SDL_AUDIODRIVER=dummy
export __GLX_VENDOR_LIBRARY_NAME=mesa LP_NUM_THREADS=4
export SDL_GAMECONTROLLER_IGNORE_DEVICES_EXCEPT=0x1209/0xfeed
XPID= WPID= FPID= PLAYPID= FAILED=0 N=0 MARK=1

start_display() {
	local socket=/tmp/.X11-unix/X${1#:} i
	[ ! -e "$socket" ] || { echo "display $1 is in use"; exit 1; }
	nice -n 19 Xvfb $1 -screen 0 ${SCREEN:-1280x960}x24 -nolisten tcp > "$2" 2>&1 9>&- &
	SERVER=$!
	for ((i = 0; i < 100; i++)); do [ -S "$socket" ] && break; sleep 0.2; done
	sleep 1
	kill -0 $SERVER 2>/dev/null || { echo "Xvfb did not start"; exit 1; }
	DISPLAY=$1 nice -n 19 openbox > "${2%.log}-openbox.log" 2>&1 9>&- &
	MANAGER=$!
	sleep 1
}

open_stage() {
	OUT=$(mkdir -p "$1/home" && cd "$1" && pwd)
	export HOME=$OUT/home
	rm -f "$OUT"/*.png
	export FOEHN_TEST=$OUT/pipe FOEHN_FENCE=${FOEHN_FENCE:-off}
	rm -f "$FOEHN_TEST"
	mkfifo "$FOEHN_TEST"
	exec 9<> "$FOEHN_TEST"
	start_display $DISPLAY "$OUT/xvfb.log"
	XPID=$SERVER WPID=$MANAGER
}

close_stage() {
	stop_game
	"$HERE/tools/stop" openbox "$WPID"
	"$HERE/tools/stop" Xvfb "$XPID"
	rm -f "$FOEHN_TEST"
}

start_game() {
	LOG=$2 MARK=1
	: > "$LOG"
	nice -n 19 "$HERE/build/foehn-test" "$1" > "$LOG" 2>&1 9>&- &
	FPID=$!
}

play_game() {
	local host=$HERE/build/host${DISPLAY#:} i
	mkdir -p "$host/tools" "$host/build" "$OUT/state/foehn"
	cp "$HERE/tools/play" "$host/tools/" && cp "$HERE/build/foehn-test" "$host/build/foehn" || exit 1
	LOG=$OUT/state/foehn/last.log MARK=1
	: > "$LOG"
	XDG_STATE_HOME=$OUT/state nice -n 19 "$host/tools/play" "$(dirname "$1")" > "$2" 2>&1 9>&- &
	PLAYPID=$!
	for i in $(seq 100); do
		FPID=$(pgrep -P $PLAYPID -x foehn) && return 0
		sleep 0.1
	done
	echo "tools/play did not start the game:"
	cat -v "$2"
	return 1
}

stop_game() {
	[ -n "$FPID" ] || return 0
	"$HERE/tools/stop" foehn "$FPID"
	wait ${PLAYPID:-$FPID}
	CODE=$?
	FPID= PLAYPID=
	return $CODE
}

shot() { N=$((N + 1)); SHOT=$OUT/$(printf %02d $N)-$1.png; import -window root "$SHOT"; }
click() { xdotool mousemove_relative 1 1 sleep 0.15 mousemove $1 $2 sleep 0.15 mousedown 1 sleep 0.2 mouseup 1 sleep 0.6; }
look() { local i; for i in $(seq $3); do xdotool mousemove_relative -- $1 $2 sleep 0.01; done; sleep 0.3; }
hold() { xdotool keydown $1 sleep $2 keyup $1 sleep 0.3; }
stride() {
	local from=$(ask state) i
	xdotool keydown $1
	for i in $(seq 20); do
		sleep 0.3
		echo "$from $(ask state)" | awk '{exit !(($3 - $11) ^ 2 + ($5 - $13) ^ 2 > 2500)}' && break
	done
	xdotool keyup $1 sleep 0.3
}
air() { xdotool keydown $1 sleep 0.15; }
tell() { local line; for line in "$@"; do printf '%s\n' "$line" >&9; sleep 0.3; done; }
console() { xdotool key grave sleep 0.3; xdotool type --delay 60 "$1"; xdotool key Return sleep 0.3 key grave sleep 0.3; }
result() { if [ "$1" = 0 ]; then echo "ok    $2"; else echo "FAIL  $2"; FAILED=1; fi; }
mark() { MARK=$(($(wc -l < "$LOG") + 1)); }
logged() { tail -n +$MARK "$LOG" | grep -aqE "$1"; result $? "$2"; }
ask() {
	local word=${1%% *} n i
	n=$(grep -ac "^$word:" "$LOG")
	echo "$1" >&9
	for ((i = 0; i < 1500; i++)); do
		[ $(grep -ac "^$word:" "$LOG") = $n ] || { grep -a "^$word:" "$LOG" | tail -1 | cut -d" " -f2-; return 0; }
		kill -0 $FPID 2>/dev/null || return 1
		sleep 0.02
	done
	return 1
}
until_world() {
	local limit=$1 test=$2 i
	for ((i = 0; i < limit * 2; i++)); do
		WORLD=$(ask world) || return 1
		echo "$WORLD" | awk '{menu = $1; page = $2; game = $3; tick = $4; health = $5; armour = $6; guns = $7; ammo = $8; map = $9
			exit !('"$test"')}' && return 0
		sleep 0.5
	done
	return 1
}
press() {
	local i
	for i in 1 2 3 4 5 6; do
		click $1 $2
		until_world 3 "$3" && return 0
	done
	return 1
}
aim() {
	local pixels=$(echo "$1" | awk '{wanted = atan2(-$2, -$4); turn = $5 - wanted; pi = 3.14159265
		while (turn > pi) turn -= 2 * pi; while (turn < -pi) turn += 2 * pi; printf "%d", turn / 0.0032}')
	look $((pixels / 10)) 0 10
}
fetch() {
	local kind=$1 test=$2 i near
	until_world 1 "$test" && return 0
	for i in 1 2 3 4 5 6 7 8 9 10; do
		near=$(ask "nearest $kind")
		[ "$near" = nearest: ] && return 1
		aim "$near"
		[ $i = 1 ] && shot before-pickup
		hold w $(echo "$near" | awk '{t = sqrt($2 * $2 + $4 * $4) / 500; printf "%.2f", (t > 1.2 ? 1.2 : t + 0.05)}')
		until_world 1 "$test" && return 0
	done
	return 1
}
state() { ask state; }
expect() {
	local name=$1 test=$2 before after
	shift 2
	before=$(state)
	"$@"
	after=$(state)
	shot "$name"
	echo "$before $after" | awk 'function far(a, b) {a -= b; return a < 0 ? -a : a}
		{menu = $9; page = $10; walked = sqrt(($3 - $11) ^ 2 + ($5 - $13) ^ 2); rose = $12 - $4; turned = far($7, $15); tilted = far($8, $16)
		exit !('"$test"')}'
	result $? "$name: $before -> $after"
}
gun_changes() {
	local name=$1 moved
	shift
	shot before-$name
	local before=$SHOT
	"$@"
	shot $name
	moved=$(compare -metric RMSE -extract 560x380+600+480 "$before" "$SHOT" null: 2>&1 | sed 's/.*(\(.*\))/\1/')
	awk -v b=$moved 'BEGIN {exit !(b > 0.03)}'
	result $? "$name: picture near the gun changed by $moved"
}
pad_press() {
	local i x y still=0
	for i in $(seq 400); do
		read -r x y <<< "$(ask cursor)"
		x=$(($1 - 128 - x)) y=$(($2 - 96 - y))
		printf 'axis 0 %d\naxis 1 %d\n' $(pad_push $x) $(pad_push $y) >&9
		[ $((x * x + y * y)) -lt 200 ] || { still=0; continue; }
		[ $((still += 1)) -lt 4 ] || break
	done
	tell 'button 2 1' 'button 2 0'
	until_world 5 "$3"
}
pad_push() { echo $(($1 > 30 ? 24000 : $1 > 9 ? 7000 : $1 < -30 ? -24000 : $1 < -9 ? -7000 : 0)); }
pad_pages() {
	local row
	for row in "$@"; do
		set -- $row
		pad_press 640 $1 "menu == 1 && page == $2" && { [ $2 = 6 ] || shot pad-page-$2; pad_press 280 $([ $2 = 1 ] && echo 174 || echo 826) 'menu == 1 && page == 0'; }
		result $? "pad-page-$2: opened and left with the stick and X: $WORLD"
	done
}
lose_focus() { xev -geometry 200x200+0+0 > /dev/null 2>&1 & EPID=$!; }
regain_focus() { "$HERE/tools/stop" xev "$EPID"; sleep 0.5; xdotool search --name 'Zortch - Build' windowactivate; }
[ "${FOEHN_SESSION:-x11}" = x11 ] || . "$HERE/tools/$FOEHN_SESSION.sh"
