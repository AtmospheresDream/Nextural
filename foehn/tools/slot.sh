take_slot() {
	local dir=${XDG_RUNTIME_DIR:-/tmp}/nextural-$UID n i fd from to p=${1:-} x=${2:-} y=${3:-} last=${4:-1} screens=${5:-1}
	mkdir -m 700 -p "$dir" && [[ -O $dir && ! -L $dir ]] || exit 1
	x=${x#:} y=${y#:}
	for i in "$x" "$y"; do [[ -z $i || $i =~ ^[1-9][0-9]{1,4}$ ]] || { echo "invalid display $i" >&2; exit 1; }; done
	if [[ -n $p ]]; then
		[[ $p =~ ^[1-9][0-9]{0,4}$ ]] && ((p + last < 32768 && (p > 27960 || p + last < 27960))) || { echo "invalid test port $p" >&2; exit 1; }
	fi
	for ((n = 0; n < 47; n++)); do
		exec 7> "$dir/slot-$n" || exit 1
		flock -n 7 || continue
		PORT=${p:-$((28000 + n * 100))} BASE=${x:-$((704 + n * 8))} SECOND=${y:-$((705 + n * 8))}
		((BASE != SECOND)) || continue
		printf -v from %04X "$PORT"
		printf -v to %04X $((PORT + last))
		LC_ALL=C awk -v from="$from" -v to="$to" '{split($2, a, ":"); if (a[2] "" >= from "" && a[2] "" <= to "") exit 1}' /proc/net/udp* || continue
		for ((i = BASE; i < BASE + screens; i++)); do [[ ! -e /tmp/.X11-unix/X$i ]] || continue 2; done
		[[ ! -e /tmp/.X11-unix/X$SECOND ]] || continue
		local -A held=([$n]=1)
		for i in $((PORT / 100 - 280)) $(((PORT + last) / 100 - 280)) $((BASE / 8 - 88)) $(((BASE + screens - 1) / 8 - 88)) $((SECOND / 8 - 88)); do
			[[ ${held[$i]:-} ]] && continue
			exec {fd}> "$dir/slot-$i" && flock -n "$fd" || { echo "requested test slot is busy" >&2; exit 1; }
			held[$i]=1
		done
		return
	done
	echo "no free test slot${p:+ with port $p}${x:+ with display :$x}${y:+ with display :$y}" >&2
	exit 1
}
