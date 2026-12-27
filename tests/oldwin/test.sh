#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
wine=${WINE:-wine}
cd "$root"
[[ -x build/vfs_test && -f build/win32/vfs_test.exe && -f build/online/test_call.exe ]] || {
    echo 'first: make build/vfs_test build/win32/vfs_test.exe build/online/test_call.exe' >&2
    exit 2
}
tmp=$(mktemp -d "$root/build/oldwin.XXXXXX")
export WINEPREFIX="$tmp/prefix" WINEDEBUG=-all WINEDLLOVERRIDES='mscoree,mshtml='
unset DISPLAY WAYLAND_DISPLAY SESSION_MANAGER DESKTOP_AUTOSTART_ID
server=$(command -v "${wine}server" /usr/lib/x86_64-linux-gnu/wine/wineserver /usr/lib/wine/wineserver | head -n 1 || true)
trap '[[ -z $server ]] || { "$server" -k || true; "$server" -w; }; rm -rf -- "$tmp"' EXIT
timeout 300 "$wine" winecfg -v vista > "$tmp/start.log" 2>&1 || { cat "$tmp/start.log"; exit 1; }
tests/oldwin/as_vista.sh "$tmp/vista" build/win32/vfs_test.exe build/online/test_call.exe
build/vfs_test --keep "$tmp/files" > /dev/null
timeout 300 "$wine" "$tmp/vista/vfs_test.exe" "Z:$tmp/files" > "$tmp/out" 2>&1 || { grep FAIL "$tmp/out" || tail "$tmp/out"; exit 1; }
tail -1 "$tmp/out"
timeout 60 "$wine" "$tmp/vista/test_call.exe" 1 old
