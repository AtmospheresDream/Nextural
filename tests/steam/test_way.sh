#!/bin/bash
set -u
BUILD=$1 WINE=${WINE:-wine}
R=$BUILD/steam/way
PORT=$((20000 + $$ % 9000)) A=76561198000000001 B=76561198000000002
rm -rf "$R"
mkdir -p "$R/home" "$BUILD/net-wine"
cp "$BUILD/win32/steam/steam_api.dll" "$BUILD/win32/steam/test_way.exe" "$R/"
cp "$BUILD/win32/steam/wsteam_orig.dll" "$R/steam_orig.dll"
cd "$R" || exit 1
mkfifo orders
run() {
    local who=$1 fault=$2
    shift 2
    env -i PATH="$PATH" HOME="$R/home" LC_ALL=C.UTF-8 WINEDEBUG=-all WINEPREFIX="$BUILD/net-wine/prefix" \
        WINEDLLOVERRIDES="mscoree,mshtml=" ${who:+PRETEND_STEAM=$who} ${PRETEND_PID:+PRETEND_PID=$PRETEND_PID} PRETEND_FAULT="$fault" \
        timeout 60 "$WINE" test_way.exe "$@"
}
router() { "$BUILD/steam/router" "$PORT" "$@" <orders >router.log & router=$!; exec 9>orders; }
bad() { echo "test_way: $*"; echo stop >&9; exit 1; }
run "" "" none || exit 1
router 3 30
for fault in name set read; do run "$PORT:$A" "$fault" refused || bad "$fault"; done
run "$PORT:$A" offline never || bad offline
run "$PORT:$A" away never || bad away
run "$PORT:$A" cannot cannot || bad cannot
for fault in late fails noname; do run "$PORT:$A" $fault=2500 late || bad $fault; done
echo 1 >steam.pid
PRETEND_PID=steam.pid run "$PORT:$A" "" ends || bad "Steam ends"
run "$PORT:$A" seen seen b & one=$!
run "$PORT:$B" seen seen || bad seen
wait $one || bad seen
sleep 1
for fault in "" slow=4000 slow=4000,keeps; do
    run "$PORT:$A" "$fault" host & one=$!
    run "$PORT:$B" "$fault" guest || bad "guest $fault"
    wait $one || bad "host $fault"
    sleep 1
done
grep -q WRONG router.log && bad "$(grep WRONG router.log)"
echo stop >&9
wait $router || bad "the router ended with an error"
echo "steam way under Wine: all right"
