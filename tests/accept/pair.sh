pfx2=${PFX2:-${PFX:+${PFX}2}}
cpus=${SMOKE_CPUS:-}
nxg2=${NXG2:-${game%/*}/second/nxgame}

pair_side() {
    local side=$1 case_dir="$case_dir/$1" stage="$stage/$1" trouble= rc
    export ACCEPT_CPUS=$cpus
    if [[ $side == join ]]; then
        export PFX=$pfx2 NXG=$nxg2 LOCKS=${nxg2%/*}/locks DISP=${DISP2:-:94}
        game=$NXG
    fi
    mkdir -p "$case_dir" || return 1
    run_deploy "$side" -s "$suite"_"$side" -m "$stage"
    rc=$?
    ((rc == 0)) || : > "$ACCEPT_DUO/abort"
    if [[ -s $out/result.json ]]; then
        snapshot || trouble+=" could not snapshot game evidence"
        cp -- "$game/mods/bans.txt" "$case_dir/mods/" 2>/dev/null
        printf '%s\n' "$out" > "$case_dir/shots.txt"
        jq -e --arg s "$suite"_"$side" '.suite==$s and .result=="pass" and .isolation=="ok"' "$out/result.json" >/dev/null &&
            contains "$out/harness.txt" "] suite ${suite}_$side complete" || trouble=${trouble:-"$side suite did not complete"}
    fi
    trouble=${trouble:-$stopped}
    [[ -z $trouble ]] || printf '%s: %s\n' "$side" "$trouble" > "$case_dir/trouble.txt"
    return "$rc"
}

side_says() {
    local side=$1 case_dir="$case_dir/$1"
    shift
    mod_says "$probe" "$*" || { reason="$side: $reason"; return 1; }
}

side_silent() {
    ! grep -q "\] info: $2" "$case_dir/$1/mods/duo_probe/log.txt" || problem "$1 reported '$2'"
}

side_shot() {
    local f=("$(<"$case_dir/$1/shots.txt")"/*-"$2".png)
    [[ -s ${f[0]} ]] || problem "no $2 screenshot from the $1 game"
}

last_map() { sed -n 's/\r$//; s/^\[[^]]*\] info: map //p' "$case_dir/$1/mods/duo_probe/log.txt" | tail -1; }

check_pair() {
    local map flood line= bans="$case_dir/host/mods/bans.txt"
    case $case_name in
        matched-join)
            side_says host 'joined 2 Player' && side_says join 'session false joined' &&
                side_shot host map && side_shot join map && reason="joined over loopback; map screenshots from both games" ;;
        same-map)
            map=$(last_map host)
            [[ -n $map && $map == "$(last_map join)" ]] || { problem "host in '$map', joiner in '$(last_map join)'"; return 1; }
            reason="both games loaded $map" ;;
        movement)
            side_says host 'peer 2 moved' && side_says join 'peer 1 moved' &&
                side_shot host moved && side_shot join moved && reason="each game received the other player's movement" ;;
        leave)
            side_says host 'left 2 left' && side_says join 'session ended left' && reason="clean leave seen at once by the host" ;;
        killed)
            side_says host 'left 2 timeout' && side_shot host lost && side_shot host after &&
                reason="rejoined, then killed; host reported the lost player and kept playing" ;;
        mismatch)
            side_says join 'session ended mods' && side_silent host joined && side_silent join 'session false' &&
                side_shot join refused && reason="refused with 'mods'; message in the joiner's refused screenshot" ;;
        kick)
            side_says host 'left 2 kicked' && side_says join 'session ended kicked' && reason="host kick ended the joiner's session" ;;
        ban)
            [[ $(grep -c '\] info: session ended banned' "$case_dir/join/mods/duo_probe/log.txt") == 2 &&
                $(grep -c '\] info: joined' "$case_dir/host/mods/duo_probe/log.txt") == 1 ]] ||
                { problem "expected two refused rejoins and one join"; return 1; }
            [[ $(grep -cxE 'ip 127\.0\.0\.1 [0-9]+ Player' "$bans") == 1 && $(wc -l < "$bans") == 1 ]] ||
                { problem "bans.txt does not hold exactly one 127.0.0.1 record"; return 1; }
            reason="rejoin refused in the same session and in a new one read from bans.txt" ;;
        fair)
            flood="$(<"$case_dir/host/shots.txt")/flood.txt"
            ! line=$(grep -m1 '^FAIL ' "$flood") && line_is "$flood" PASSED || { problem "${line:-no result} (see $flood)"; return 1; }
            side_says join 'session ended left' && side_shot host flooded && side_shot join rejoined &&
                reason="the second player kept its answers under every flood and joined again during one, see $flood" ;;
        *) problem "unknown check $case_name" ;;
    esac
}

drive_pair() {
    local group=$1 suite=$2 probe=duo_probe pair criterion case_name side reason verdict host_pid host_rc rc
    shift 2
    [[ ${selected[${1%/*}]:-0} == 1 ]] || return 0
    local case_dir="$run/$group" stage="$run/$group/input" out= trouble= status=FAIL
    [[ $group != duo_flood ]] || probe=flood_probe
    export ACCEPT_DUO="$case_dir/signals"
    mkdir -p "$ACCEPT_DUO" || exit 1
    if [[ -n $stopped || -n $infra ]]; then
        trouble=${stopped:-$infra}; status=BLOCKED
    elif [[ ! -d $pfx2 ]]; then
        trouble="no second Wine prefix; set PFX2 or source a rig that has one"; status=BLOCKED
    elif [[ ! $cpus =~ ^([0-9]+)-([0-9]+)$ ]] || ((BASH_REMATCH[2]-BASH_REMATCH[1] < 3)); then
        trouble="two games need SMOKE_CPUS as a range of at least four CPUs"; status=BLOCKED
    elif [[ $(LOCKS=/own bash -c '. "$1/tools/smoke/lib.sh" >/dev/null; echo "$LOCKS"' _ "$Z") != /own ]]; then
        trouble="tools/smoke/lib.sh ignores LOCKS, so two games cannot run at once"; status=BLOCKED
    elif [[ -n $clip_error ]]; then
        trouble=$clip_error; status=BLOCKED
    else
        for side in host join; do
            (stage=$stage/$side; group=$group-$side; prepare_mods) > "$case_dir/prepare-$side.txt" 2>&1 ||
                trouble="could not stage fixtures, see prepare-$side.txt"
        done
    fi
    if [[ -z $trouble ]]; then
        mkdir -p "${nxg2%/*}/locks" || exit 1
        (pair_side host) &
        host_pid=$!
        (pair_side join)
        rc=$?
        wait "$host_pid"
        host_rc=$?
        ((rc <= 1 && host_rc <= 1)) || status=BLOCKED
        ((rc != 5 && host_rc != 5)) || stopped="a game is being played on this computer (nx-deploy exit 5), stopped"
        trouble=${stopped:-$(cat "$case_dir"/{host,join}/trouble.txt 2>/dev/null)}
    fi
    for pair in "$@"; do
        criterion=${pair%/*} case_name=${pair#*/} reason= verdict=PASS
        if [[ -n $trouble ]]; then report "$status" "$trouble"; continue; fi
        check_pair || verdict=FAIL
        report "$verdict" "$reason"
    done
}
