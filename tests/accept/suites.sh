source "${BASH_SOURCE[0]%/*}/duo.sh"

accept_hold_clicks() {
    click() {
        DISPLAY=$DISP xdotool mousemove_relative 1 1 sleep 0.15 mousemove "$((OX+$1))" "$((OY+$2))" sleep 0.3 mousedown 1 sleep 0.4 mouseup 1
    }
}

[[ -z ${ACCEPT_HOLD:-} ]] || accept_hold_clicks

accept_click() {
    click "$(( $1 * 8 / 5 ))" "$(( $2 * 8 / 5 ))" && settle 2
}

accept_open_ember() {
    accept_click 568 454 && accept_click 568 454 && accept_click 108 344 && accept_click 108 344
}

accept_enter_ember() {
    local log="$GAME/mods/loader.log" before try
    before=$(grep -c '^map.load_end map=ember_station__' "$log")
    for try in 1 2 3; do
        accept_click "$1" "$2" && settle 8 || return 1
        (($(grep -c '^map.load_end map=ember_station__' "$log") == before)) || return 0
    done
}

accept_text() {
    local text=$1 c
    while [[ -n $text ]]; do
        c=${text:0:1}
        case $c in '.' ) c=period ;; ' ') c=space ;; esac
        keytap "$c" 65 || return 1
        text=${text:1}
    done
}

accept_console() {
    keytap grave && settle 2 && accept_text "$1" && keytap Return && settle 2 && keytap grave && settle 3
}

accept_title() {
    settle 8 && assert_menu "$(shot title)" title
}

accept_play() {
    enter_map1 && assert_hud "$(shot playing)" map1 && play_for 5 && assert_hud "$(shot later)" later
}

suite_accept_play() {
    accept_title && accept_play || fail harness "could not enter and continue map 1"
}

suite_accept_art() {
    accept_title || fail harness "title screenshot or menu check failed"
}

accept_mods_shown() {
    DISPLAY=$DISP import -window root -crop "1024x768+$OX+$OY" +repage "$OUT/page.ppm" &&
        awk -v g="$(green_frac "$OUT/page.ppm" 860 712 100 30)" 'BEGIN{exit !(g>=0.02)}'
}
accept_multiplayer() {
    local i
    for ((i=0; i<4; ++i)); do
        accept_click 568 454 && DISPLAY=$DISP xdotool mousemove "$((OX+512))" "$((OY+20))" && settle 2 || return 1
        accept_mods_shown || break
    done
    rm -f "$OUT/page.ppm"
    accept_click 304 344
}

accept_port() {
    local i
    accept_click "$1" "$2" || return 1
    for ((i=0; i<5; ++i)); do keytap BackSpace || return 1; done
    accept_text "$ACCEPT_PORT" && keytap Return
}

accept_host_form() {
    local i
    accept_multiplayer && accept_click 120 110 ||
        fail harness "could not navigate MODS / Multiplayer / Host"
    accept_click 145 110 || fail harness "bind address field"
    for ((i=0; i<7; ++i)); do keytap BackSpace || fail harness "clearing bind address"; done
    accept_text 127.0.0.1 && keytap Return && accept_click 145 190 && accept_text 127.0.0.1 &&
        keytap Return && accept_port 368 110 && accept_click 130 246 ||
        fail harness "configuring loopback hosting"
}

accept_hosting() {
    local mod=$1 try
    accept_hold_clicks
    accept_title || fail harness "title screenshot or menu check failed"
    for try in 1 2 3; do
        accept_host_form
        grep -qF '] info: session true hosting' "mods/$mod/log.txt" 2>/dev/null && break
        accept_click 77 438 && accept_click 77 438 && accept_click 77 438 || fail harness "returning to the main menu"
    done
    shot hosting >/dev/null
    grep -qF '] info: session true hosting' "mods/$mod/log.txt" 2>/dev/null ||
        fail harness "missing net_session_start(true) in hosting state on 127.0.0.1:$ACCEPT_PORT"
}

suite_accept_host() {
    accept_hosting net_probe || return 1
    if [[ $ACCEPT_UDP == 1 ]]; then
        "$ACCEPT_SENDER" "$ACCEPT_PORT" > "$OUT/udp.txt" 2>&1 || fail harness "UDP sends failed, see udp.txt"
        settle 4 || return 1
    fi
    accept_click 135 238 && accept_click 77 438 && accept_click 77 438 && accept_play ||
        fail harness "could not leave the session and play map 1"
}

accept_rss() {
    printf '%s %s\n' "$1" "$(awk '/^Vm(RSS|Swap):/{s += $2} END{print s}' "/proc/$(game_pid)/status")" >> "$OUT/rss.txt"
}

suite_accept_flood() {
    accept_hosting flood_probe || return 1
    local code flood
    accept_click 400 134 && code=$(DISPLAY=$DISP "$ACCEPT_CLIP") ||
        fail harness "Copy join code left nothing on the clipboard"
    accept_click 77 438 && accept_click 77 438 && enter_map1 &&
        assert_hud "$(shot hosting-map1)" map1 || fail harness "could not play map 1 while hosting"
    accept_rss before
    nice -n 19 "$ACCEPT_TOOLS/accept/flood" "$code" "$(sha256sum "$GAME/Zortch.exe" | cut -d' ' -f1)" "$GAME/mods" "$(game_pid)" \
        > "$OUT/flood.txt" 2>&1 &
    flood=$!
    while kill -0 "$flood" 2>/dev/null; do
        settle 2 || { kill "$flood" 2>/dev/null; return 1; }
        accept_rss during
    done
    wait "$flood" || say "flood client reported failures, see flood.txt"
    accept_rss after
    assert_hud "$(shot after-flood)" after-flood && play_for 5 && assert_hud "$(shot later)" later ||
        fail harness "map 1 not playable after the flood"
}

accept_transition() {
    accept_console nextmap && settle 7 || return 1
    shot "$1" >/dev/null
}

accept_vanilla_saves() (
    shopt -s nullglob globstar
    local f
    for f in globsave.save tempsave.sav save/**/* demo/**/*; do
        [[ -f $f && ! -L $f ]] || continue
        sha256sum -- "$f" || return 1
    done
    return 0
)

suite_accept_ember() {
    accept_vanilla_saves > "$OUT/vanilla-before.txt" || fail harness "snapshotting vanilla saves"
    accept_title && accept_open_ember || fail harness "opening campaigns list"
    shot campaigns >/dev/null
    accept_click 300 58 && accept_click 300 58 || fail harness "selecting first campaign"
    shot ember-detail >/dev/null
    local loader="$GAME/mods/loader.log" before
    before=$(stat -c %s "$loader") || fail harness "missing loader.log before New"
    accept_enter_ember 104 164 || fail harness "starting Ember Station"
    local first_shot
    first_shot=$(shot ember-a) || fail harness "capturing Ember entry"
    tail -c "+$((before+1))" "$loader" > "$OUT/ember-entry.txt" || fail harness "reading loader.log after New"
    if ! grep -Fxq 'map.load_end map=ember_station__ember_a' "$OUT/ember-entry.txt"; then
        local lookup
        lookup=$(grep -F 'episode.find_level map=ember_station__ember_a result=' "$OUT/ember-entry.txt" | tail -1) || lookup=
        fail harness "no map.load_end for ember_station__ember_a after New; ${lookup:-no episode.find_level result}"
        return 1
    fi
    assert_hud "$first_shot" ember_a || return 1
    local log=mods/ember_station/log.txt jump_offset
    jump_offset=$(stat -c %s "$log") || fail harness "missing Ember script log at map entry"
    keytap space 120 && settle 2 || fail harness "jump input"
    tail -c "+$((jump_offset+1))" "$log" > "$OUT/jump-window.txt" || fail harness "capturing jump samples"
    accept_console 'save slot0' || fail harness "issuing SAVE slot0"
    leave_map ember-a && accept_open_ember &&
        accept_click 300 58 && accept_click 300 58 && accept_enter_ember 308 164 || fail harness "reloading slot 0 via Ember Continue"
    assert_hud "$(shot reloaded)" reloaded || return 1
    accept_transition b && assert_hud "$(shot ember-b)" ember_b || fail harness "advancing to ember_b"
    if [[ ${ACCEPT_CAPTURE:-} == 1 ]]; then
        "$ACCEPT_SLOTXML" "$GAME/modsaves/ember_station/ember" > "$OUT/brute-slot.xml" 2> "$OUT/slot-capture.txt" &
        local watcher=$!
        local i
        for ((i=0; i<30; ++i)); do
            [[ ! -s $OUT/slot-capture.txt ]] || break
            sleep 0.1
        done
        accept_console 'save slot1' || fail harness "saving brute slot"
        wait "$watcher" || say "slot XML unavailable, see slot-capture.txt"
    fi
    accept_transition boss && assert_hud "$(shot ember-boss)" ember_boss || fail harness "advancing to ember_boss"
    accept_transition ending && check_alive || fail harness "advancing beyond the boss"
    accept_vanilla_saves > "$OUT/vanilla-after.txt" || fail harness "snapshotting vanilla saves after ending"
}

suite_accept_ach() {
    accept_title || fail harness "opening title for stub control"
    cp "$GAME/stub.log" "$OUT/start.stub" || fail harness "recording startup stub trace"
    accept_play || fail harness "entering map 1 for stub control"
    cp "$GAME/stub.log" "$OUT/before.stub" || fail harness "recording pre-reset trace"
    local phase
    for phase in first second; do
        accept_console resetsteam && settle 3 || fail harness "issuing $phase RESETSTEAM"
        cp "$GAME/stub.log" "$OUT/$phase.stub" || fail harness "recording $phase reset trace"
    done
    shot after-reset >/dev/null
}
