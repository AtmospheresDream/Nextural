set -eu
server=$1
port=$2
shift 2
"$server" > "$port" &
pid=$!
sleep 0.5
code=0
"$@" "$(cat "$port")" || code=$?
[ "$pid" -gt 1 ] && kill "$pid"
exit "$code"
