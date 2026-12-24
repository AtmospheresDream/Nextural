DUO_PROBE=duo_probe

duo_put() {
    printf '%s\n' "${2:-}" > "$ACCEPT_DUO/$1.new" && mv "$ACCEPT_DUO/$1.new" "$ACCEPT_DUO/$1"
}

duo_until() {
    local what=$1 end=$((SECONDS+$2))
    shift 2
    until "$@"; do
        if [[ -e $ACCEPT_DUO/abort ]] || ((SECONDS >= end)); then
            shot stuck >/dev/null
            [[ ! -e $ACCEPT_DUO/abort ]] || fail harness "the other game stopped while waiting for $what"
            fail harness "no $what"
        fi
        sleep 0.3
        check_alive || return 1
    done
}

duo_wait() { duo_until "signal $1" "${2:-150}" test -e "$ACCEPT_DUO/$1"; }

duo_logged() {
    [[ -f mods/$DUO_PROBE/log.txt ]] &&
        (($(tr -d '\r' < "mods/$DUO_PROBE/log.txt" | grep -cxE "\[[^]]*\] info: $1") >= $2))
}

duo_says() { duo_until "'$1' (time ${2:-1}) in the probe log" "${3:-40}" duo_logged "$1" "${2:-1}"; }

duo_both() {
    duo_put "$1-$DUO_SIDE" && duo_wait "$1-host" && duo_wait "$1-join"
}

duo_pin() {
    local low=${ACCEPT_CPUS%-*} high=${ACCEPT_CPUS#*-} own
    own=$low
    [[ $DUO_SIDE == host ]] || own=$((low+1))
    taskset -acp "$((low+2))-$high" "$GPID" >/dev/null && taskset -cp "$own" "$GPID" >/dev/null ||
        fail harness "could not pin the game inside CPUs $ACCEPT_CPUS"
}

duo_title() {
    duo_pin
    DISPLAY=$DISP xset r off || fail harness "could not turn off key repeat"
    accept_hold_clicks
    keytap() { printf 'tap %s %d\n' "$1" "${2:-300}" | inj; }
    accept_title
}

duo_close() {
    local i
    for ((i=0; i<6; ++i)); do
        accept_click 77 438 || return 1
        ! accept_mods_shown || { rm -f "$OUT/page.ppm"; return 0; }
    done
    fail harness "could not close the Multiplayer page"
}

duo_start() {
    local i
    for ((i=0; i<3; ++i)); do
        enter_map1 || return 1
        ! duo_logged 'map e1m1' 1 || return 0
    done
    fail harness "map 1 did not start"
}

duo_share() {
    local code
    accept_click 400 134 && shot "$1" >/dev/null || return 1
    code=$(DISPLAY=$DISP "$ACCEPT_CLIP") || fail harness "Copy join code left nothing on the clipboard"
    [[ $code =~ ^ZT-127\.0\.0\.1:$ACCEPT_PORT-([0-9A-Z]{26})$ ]] || fail harness "the copied join code starts with ${code%-*}, not ZT-127.0.0.1:$ACCEPT_PORT"
    duo_put "$1" "${BASH_REMATCH[1]}"
}

duo_enter() {
    local key
    duo_wait "$1" && IFS= read -r key < "$ACCEPT_DUO/$1" && accept_click 335 110 || return 1
    if [[ -z ${DUO_ADDRESS:-} ]]; then
        accept_click 160 74 && accept_click 138 124 && accept_text 127.0.0.1 && keytap Return &&
            accept_port 340 124 || return 1
        DUO_ADDRESS=1
    fi
    accept_click 180 168 && accept_text "${key,,}" && keytap Return && accept_click 125 226
}

duo_walk() {
    local i
    for ((i=0; i<12; ++i)); do
        keytap w 1500 && settle 1 || return 1
        [[ ! -e $ACCEPT_DUO/$1 ]] || return 0
    done
    fail harness "the other game did not report this player walking"
}

duo_kill() {
    duo_put killed && kill -KILL "$GPID" && say "suite $SUITE complete" && finish
}

duo_jump() {
    local i
    for ((i=0; i<5; ++i)); do
        keytap space 500 && settle 2 || return 1
        ! duo_logged 'left 2 kicked' 1 || return 0
    done
}

duo_hud_lit() {
    DISPLAY=$DISP import -window root -crop "1024x768+$OX+$OY" +repage "$OUT/hud.ppm" &&
        awk -v g="$(green_frac "$OUT/hud.ppm" 85 705 120 40)" 'BEGIN{exit !(g>0.04)}'
}

duo_playing() {
    duo_until "HUD after the fade-in" 30 duo_hud_lit && rm -f "$OUT/hud.ppm" && assert_hud "$(shot "$1")" "$1"
}

suite_duo_play_host() {
    DUO_SIDE=host
    duo_title && accept_host_form && duo_says 'session true hosting' && duo_share code &&
        duo_says 'joined 2 Player' 1 180 && duo_close && duo_start && duo_playing map &&
        duo_both map || fail harness "hosting and starting map 1"
    duo_walk seen-join && shot walked >/dev/null && duo_put walk && duo_says 'peer 2 moved' 1 90 &&
        settle 2 && shot moved >/dev/null && duo_put seen-host && duo_both moved &&
        accept_console endmap && duo_both ended && duo_wait pressed && accept_click 320 240 &&
        duo_says 'map e1m2' 1 60 && duo_both next &&
        duo_says 'left 2 left' 1 90 && shot left >/dev/null && duo_put left ||
        fail harness "movement, the next map and clean leave"
    duo_says 'left 2 left' 2 180 && duo_says 'joined 2 Player' 3 120 && duo_wait killed && duo_says 'left 2 timeout' 1 45 &&
        shot lost >/dev/null && settle 2 && duo_playing after || fail harness "noticing the killed game"
}

suite_duo_play_join() {
    DUO_SIDE=join
    duo_title && accept_multiplayer && duo_enter code && duo_says 'session false joined' &&
        shot joined >/dev/null && duo_says 'map e1m1' 1 120 && settle 4 && duo_playing map &&
        duo_both map || fail harness "joining and following the host's map"
    duo_says 'peer 1 moved' 1 90 && settle 2 && shot moved >/dev/null && duo_put seen-join && duo_wait walk &&
        duo_walk seen-host && duo_both moved && duo_both ended && settle 3 && accept_click 320 240 &&
        accept_click 320 240 && shot waiting >/dev/null && duo_put pressed && duo_says 'map e1m2' 1 60 &&
        duo_both next && settle 4 && shot next >/dev/null &&
        ! grep -q '^episode.find_level map=e1m2' mods/loader.log &&
        accept_console 'gomap e1m3' && duo_says 'map e1m3' && duo_says 'map e1m2' 2 60 && settle 4 &&
        keytap Escape && settle 3 && accept_multiplayer && shot connected >/dev/null && accept_click 140 294 &&
        duo_says 'session ended left' && duo_wait left ||
        fail harness "movement, the next map with what the player carries and clean leave"
    duo_enter code && duo_says 'session false joined' 2 && settle 4 && shot rejoined >/dev/null &&
        keytap Escape && settle 3 && accept_click 323 399 && accept_click 232 280 &&
        duo_says 'session ended left' 2 && settle 4 && shot quit >/dev/null &&
        accept_multiplayer && duo_enter code && duo_says 'session false joined' 3 && settle 4 && duo_kill ||
        fail harness "rejoining a running game"
}

suite_duo_mods_host() {
    DUO_SIDE=host
    duo_title && accept_host_form && duo_says 'session true hosting' && duo_share code &&
        duo_wait refused && ! duo_logged 'joined .*' 1 || fail harness "refusing different mods"
}

suite_duo_mods_join() {
    DUO_SIDE=join
    duo_title && accept_multiplayer && duo_enter code && duo_says 'session ended mods' &&
        shot refused >/dev/null && duo_put refused || fail harness "being refused for different mods"
}

suite_duo_ban_host() {
    DUO_SIDE=host
    duo_title && accept_host_form && duo_says 'session true hosting' && duo_share code &&
        duo_says 'joined 2 Player' 1 180 && duo_close && duo_start && duo_both map &&
        duo_jump && duo_says 'left 2 kicked' && shot kicked >/dev/null && duo_wait again ||
        fail harness "kicking a player"
    keytap Escape && settle 3 && accept_multiplayer && accept_click 140 294 && accept_click 120 110 &&
        accept_click 130 246 && duo_says 'session true hosting' 2 && duo_share second && duo_wait banned &&
        accept_click 129 202 && shot bans >/dev/null && ! duo_logged 'joined .*' 2 ||
        fail harness "keeping the ban in a new session"
}

suite_duo_ban_join() {
    DUO_SIDE=join
    duo_title && accept_multiplayer && duo_enter code && duo_says 'map e1m1' 1 120 && settle 4 && duo_both map &&
        duo_says 'session ended kicked' && shot kicked >/dev/null && keytap Escape && settle 3 &&
        accept_multiplayer && duo_enter code && duo_says 'session ended banned' && shot refused >/dev/null &&
        duo_put again && duo_enter second && duo_says 'session ended banned' 2 && shot again >/dev/null &&
        duo_put banned || fail harness "being kicked and refused"
}

suite_duo_flood_host() {
    DUO_SIDE=host DUO_PROBE=flood_probe
    local flood
    duo_title && accept_host_form && duo_says 'session true hosting' && duo_share code &&
        duo_says 'joined 2 Player' 1 180 && duo_close && duo_start && duo_playing map &&
        duo_both map || fail harness "hosting and starting map 1"
    say "thread CPUs before pinning: $(grep -h Cpus_allowed_list "/proc/$GPID"/task/*/status | sort | uniq -c | tr -s ' \n\t' ' ')"
    duo_pin
    nice -n 19 "$ACCEPT_TOOLS/accept/flood" "ZT-127.0.0.1:$ACCEPT_PORT-$(<"$ACCEPT_DUO/code")" \
        "$(sha256sum "$GAME/Zortch.exe" | cut -d' ' -f1)" "$GAME/mods" "$(game_pid)" \
        "$GAME/mods/flood_probe/log.txt" "$(<"$ACCEPT_DUO/join-log")" "$ACCEPT_DUO" > "$OUT/flood.txt" 2>&1 &
    flood=$!
    duo_until "a flood" 60 grep -q '^ok .* stranger' "$OUT/flood.txt" && shot flooded >/dev/null &&
        duo_wait flooding 240 && settle 4 && shot joining >/dev/null && duo_wait rejoined 240 ||
        fail harness "the flood"
    wait "$flood" || say "flood client reported failures, see flood.txt"
    duo_playing after && duo_put done || fail harness "map 1 not playable after the flood"
}

suite_duo_flood_join() {
    DUO_SIDE=join DUO_PROBE=flood_probe
    duo_title && accept_multiplayer && duo_enter code && duo_says 'session false joined' &&
        duo_says 'map e1m1' 1 120 && settle 4 && duo_playing map &&
        duo_pin && duo_put join-log "$GAME/mods/flood_probe/log.txt" && duo_both map ||
        fail harness "joining and following the host's map"
    duo_wait flooding 300 && shot flooded >/dev/null && keytap Escape && settle 3 && accept_multiplayer &&
        accept_click 140 294 && duo_says 'session ended left' && duo_enter code &&
        duo_says 'session false joined' 2 60 && duo_says 'map e1m1' 2 120 && duo_playing rejoined && settle 4 &&
        duo_put rejoined && duo_wait done ||
        fail harness "joining again during a flood"
}
