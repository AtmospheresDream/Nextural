#!/bin/bash
set -u
[ $# -ge 2 ] || { echo "usage: duo.sh NAME SECONDS [LOSS% DELAY MS] (Z names the test harness, see tests/coop/README.md; MAP, SHOTS, SIZE and MOD change the game, FOEHN=\"host join\" names the sides that run in Foehn instead of Wine)" >&2; exit 2; }
Z=${Z:?names the folder of the test harness}
NAME=$1 LONG=$2 LOSS=${3:-0} DELAY=${4:-0}
[[ $NAME =~ ^[a-z0-9-]+$ && $LONG$LOSS$DELAY =~ ^[0-9]+$ ]] || exit 2
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
if [ -z "${DUO_CLOSED:-}" ]; then
	export DUO_CLOSED=1 TURN_MEMORY=${TURN_MEMORY:-7G}
	exec "$Z/tools/smoke/turn" unshare -cn --keep-caps bash -c 'ip link set lo up && exec setpriv --ambient-caps=-all --inh-caps=-all "$@"' closed "$ROOT/tests/steam/duo.sh" "$@"
fi
GAME=${GAME:-$Z/run/foehn/game}
SIZE=${SIZE:-640x480} SHOTS=${SHOTS:-3} MAP=${MAP:-e1m1} MOD=${MOD:-$ROOT/tests/coop/mods/judge}
WINESERVER=${WINESERVER:-/usr/lib/x86_64-linux-gnu/wine/wineserver}
RIG=$Z/run/rigs/steam-$NAME
FOEHN=" ${FOEHN:-} "
OUT=$RIG/out
ROLES=(host join)
IDS=(76561198000000001 76561198000000002)
SCREENS=() DISPLAYS=() GAMES=()
ROUTER=
mkdir -p "$OUT" "$RIG/home"
rm -f "$OUT"/*
export HOME=$RIG/home WINEDEBUG=${WINEDEBUG:--all} LC_ALL=C.UTF-8
export XDG_CONFIG_HOME=$HOME/config XDG_DATA_HOME=$HOME/data XDG_CACHE_HOME=$HOME/cache
unset SESSION_MANAGER DESKTOP_AUTOSTART_ID DBUS_SESSION_BUS_ADDRESS WAYLAND_DISPLAY LD_PRELOAD
unset "${!Steam@}" "${!STEAM@}"
unset ALSOFT_DRIVERS
export SDL_AUDIODRIVER=dummy __GLX_VENDOR_LIBRARY_NAME=mesa LP_NUM_THREADS=4 NEXTURAL_RUN=coop
export WINEDLLOVERRIDES="mscoree,mshtml,winepulse.drv,winealsa.drv,wineoss.drv=;winemenubuilder.exe=d"

end() { [[ ${2:-} =~ ^[0-9]+$ ]] && [ "$2" -gt 1 ] && ps -ww -o args= -p "$2" | grep -q -- "$1" && kill "$2"; }
in_foehn() { [[ $FOEHN == *" ${ROLES[$1]} "* ]]; }
quit_wine() {
	for i in 0 1; do
		[ ! -d "$RIG/prefix-$i" ] || WINEPREFIX=$RIG/prefix-$i "$WINESERVER" -k
		[ ! -d "$RIG/prefix-$i" ] || WINEPREFIX=$RIG/prefix-$i timeout 10 "$WINESERVER" -w
	done
}
stop_all() {
	for i in 0 1; do ! in_foehn "$i" || end foehn "${GAMES[i]:-}"; done
	quit_wine
	[ -z "$ROUTER" ] || { echo count >&9; sleep 0.3; echo stop >&9; wait "$ROUTER"; echo "router ended with $?"; }
	for i in "${DISPLAYS[@]}"; do end Xvfb "$i"; done
	rm -f "$OUT/orders"
}
quit_wine
trap stop_all EXIT
trap 'exit 1' INT TERM HUP

. "$ROOT/foehn/tools/slot.sh"
take_slot "" "" "" 1 2
for i in 0 1; do
	SCREENS+=($((BASE + i)))
	PATH=$Z/tools/smoke/igpu:$PATH Xvfb ":${SCREENS[i]}" -screen 0 "${SIZE}x24" -nolisten tcp > "$OUT/x-$i.log" 2>&1 7>&- &
	DISPLAYS+=("$!")
done
for ((n = 0; n < 50; n++)); do
	[ -S "/tmp/.X11-unix/X${SCREENS[0]}" ] && [ -S "/tmp/.X11-unix/X${SCREENS[1]}" ] && break
	sleep 0.2
done
for i in 0 1; do
	! in_foehn "$i" && [ ! -f "$RIG/prefix-$i/system.reg" ] || continue
	export DISPLAY=:${SCREENS[i]} WINEPREFIX=$RIG/prefix-$i
	timeout 120 wineboot --init > "$OUT/prefix-$i.log" 2>&1
	timeout 20 wine reg add 'HKCU\Software\Wine\WineDbg' /v ShowCrashDialog /t REG_DWORD /d 0 /f >> "$OUT/prefix-$i.log" 2>&1
done

mkfifo "$OUT/orders"
"$ROOT/build/steam/router" "$PORT" "$LOSS" "$DELAY" < "$OUT/orders" > "$OUT/router.log" 7>&- &
ROUTER=$!
exec 9> "$OUT/orders"

for i in 0 1; do
	G=$RIG/${ROLES[i]}
	[ ! -f "$G/.steam-duo" ] || rm -rf "${G:?}"
	[ ! -e "$G" ] || { echo "$G is not a copy made here" >&2; exit 1; }
	mkdir -p "$G/mods" "$G/save"
	touch "$G/.steam-duo"
	cp -a "$GAME"/{Zortch.exe,data.dat,data3.dat,data5.dat,OpenAL32.dll,custom,chair,help} "$G/"
	cp "$ROOT/build/win32/steam/steam_api.dll" "$ROOT/build/win32/steam/wsteam_orig.dll" "$ROOT/build/win32/duo/wsteam.dll" "$G/"
	printf 'SETWINPOS 0 0\nSETSCREEN %d %d 0\nSETMUTE 1\nVSYNC 0\nSETFRAMEMODE 1\n' ${SIZE/x/ } > "$G/settings.conf"
	cp -a "$MOD" "$G/mods/"
	printf 'format = 1\nenabled = %s\n' "${MOD##*/}" > "$G/mods/active.txt"
	printf 'role = %s\nport = 1\nplayers = 2\nseat = %d\nkeep = 200\nshots = %d\n%s\n' "${ROLES[i]}" "$i" "$SHOTS" "${PLAN:-}" > "$G/mods/coop_test.txt"
	printf 'skill = 2\nseconds = %d\nroute = 1\n' $((i ? LONG + 5 : LONG + 60)) > "$G/mods/test_run.txt"
	[ "$i" = 1 ] || echo "map = $MAP" >> "$G/mods/test_run.txt"
	RUN=(wine Zortch.exe)
	if in_foehn "$i"; then
		OWN=$RIG/home-$i
		RUN=(env HOME="$OWN" ALSOFT_DRIVERS=null "$ROOT/foehn/build/foehn" "$G/Zortch.exe")
		mkdir -p "$OWN/.steam/sdk32"
		echo $$ > "$OWN/.steam/steam.pid"
		cp "$ROOT/foehn/build/steamclient.so" "$OWN/.steam/sdk32/"
		cp "${WRAPPER:-$Z/stub/wsteam.dll}" "$G/wsteam_orig.dll"
	fi
	(cd "$G" && DISPLAY=:${SCREENS[i]} WINEPREFIX=$RIG/prefix-$i PRETEND_STEAM=$PORT:${IDS[i]} DUO_OTHER=${IDS[1 - i]} exec "${RUN[@]}") > "$OUT/${ROLES[i]}.log" 2>&1 7>&- 9>&- &
	GAMES+=("$!")
done
for ((n = 0; n < 300; n++)); do [ -s "$RIG/host/mods/coop_code.txt" ] && break; sleep 0.2; done
[ -s "$RIG/host/mods/coop_code.txt" ] || { echo "the host has no session"; tail -20 "$RIG/host/mods/loader.log"; exit 1; }
echo steam > "$RIG/join/mods/coop_join.tmp" && mv "$RIG/join/mods/coop_join.tmp" "$RIG/join/mods/coop_join.txt"
for ((n = 0; n < LONG + 90; n++)); do
	kill -0 "${GAMES[1]}" 2>/dev/null || break
	if [ "$n" = "${CUT:--1}" ]; then echo "cut ${IDS[1]}" >&9; fi
	if [ "$n" = "${HEAL:--1}" ]; then echo "heal ${IDS[1]}" >&9; fi
	[ "$n" != $((LONG / 2)) ] || for i in 0 1; do import -display ":${SCREENS[i]}" -window root "$OUT/${ROLES[i]}-screen.png"; done
	sleep 1
done
for i in "${ROLES[@]}"; do
	M=$RIG/$i/mods
	cp "$M/loader.log" "$OUT/$i-loader.log"
	mv "$M/coop_record.bin" "$OUT/$i.bin" 2>/dev/null
	cp "$M/${MOD##*/}/log.txt" "$OUT/$i-mod.txt" 2>/dev/null
	for ((n = 1; n <= SHOTS; n++)); do [ ! -f "$M/test_shot_$n.bmp" ] || convert "$M/test_shot_$n.bmp" "$OUT/$i-$n.png"; done
done
"$ROOT/build/coop/compare" --players 2 "$OUT/host.bin" "$OUT/join.bin" > "$OUT/compare.txt" 2>&1
cat "$OUT/compare.txt"
grep -hiE "steam|joined|left|lost|refus" "$OUT"/*-loader.log
ls "$OUT"
