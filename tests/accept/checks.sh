contains() {
    local file=$1 needle=$2 line
    [[ -r $file ]] || return 1
    while IFS= read -r line || [[ -n $line ]]; do
        [[ $line == *"$needle"* ]] && return 0
    done < "$file"
    return 1
}

problem() { reason=$*; return 1; }
blocked() { verdict=BLOCKED; problem "$@"; }

line_is() {
    local file=$1 expected=$2 line
    [[ -r $file ]] || { problem "missing $file"; return 1; }
    while IFS= read -r line || [[ -n $line ]]; do
        [[ ${line%$'\r'} != "$expected" ]] || return 0
    done < "$file"
    problem "missing exact record '$expected' in $file"
}

mod_says() {
    local id=$1 message=$2 file="$case_dir/mods/$1/log.txt" line
    [[ -r $file ]] || { problem "missing $file"; return 1; }
    while IFS= read -r line || [[ -n $line ]]; do
        [[ ${line%$'\r'} == '['*'] info: '"$message" ]] && return 0
    done < "$file"
    problem "$id did not report '$message' (see $file)"
}

check_mode() {
    local expected last= line
    case $group in
        empty|ach_empty) expected='mode menu-only: no enabled mod' ;;
        bypass_flag) expected='mode vanilla: -nomods on the command line' ;;
        bypass_lock) expected='mode menu-only: safe mode: previous start crashed while loading mods' ;;
        *) expected='mode modded: mods active' ;;
    esac
    [[ -s $out/loader.log ]] || { problem "missing $out/loader.log"; return 1; }
    while IFS= read -r line; do [[ $line != 'mode '* ]] || last=${line%$'\r'}; done < "$out/loader.log"
    [[ $last == "$expected" ]] || problem "expected '$expected', last mode was '${last:-missing}'"
}

ember_order() {
    local line map names=()
    local file="$case_dir/mods/ember_station/log.txt"
    [[ -r $file ]] || { problem "missing Ember script log"; return 1; }
    while IFS= read -r line; do
        [[ $line == *'] info: map '* ]] || continue
        map=${line##*'] info: map '}
        names+=("${map%$'\r'}")
    done < "$file"
    [[ ${names[*]} == 'ember_station__ember_a ember_station__ember_a ember_station__ember_b ember_station__ember_boss' ]] ||
        problem "wrong map_start sequence (second A is slot reload): ${names[*]:-empty}"
}

ending() {
    ember_order && mod_says ember_station 'end ember_station__ember_boss exit' || return 1
    line_is "$out/loader.log" 'map.choose_next map=ember_station__ember_b state=-3' &&
        line_is "$out/loader.log" 'map.choose_next map=ember_station__ember_boss state=-3' &&
        line_is "$out/loader.log" 'map.choose_next map=ending state=-25' || return 1
    reason="B and boss chosen in order, then the literal ending with the episode-end state"
}

check_slots() {
    local rel bytes
    mod_says ember_station 'saved 0' && mod_says ember_station 'loaded 0' || return 1
    for rel in sav mod mst gdb; do
        [[ -s $case_dir/slot0.$rel ]] || { problem "missing or empty modsaves/ember_station/ember/slot0.$rel"; return 1; }
    done
    while IFS=$'\t' read -r rel bytes; do
        [[ $rel == modsaves/ember_station/ember/* ]] ||
            { problem "stray save output $rel ($bytes bytes), see save-files.txt"; return 1; }
    done < "$case_dir/save-files.txt"
    [[ -f $out/vanilla-before.txt && -f $out/vanilla-after.txt && $(<"$out/vanilla-before.txt") == "$(<"$out/vanilla-after.txt")" ]] ||
        { problem "vanilla progress, demo, or save tree changed; compare vanilla-before.txt and vanilla-after.txt"; return 1; }
    reason="loaded slot0; save and three sidecars confined to Ember campaign"
}

check_art() {
    local path rows files=("$out"/*-title.png)
    path=$(<"$case_dir/asset-paths.txt")
    [[ -n $path ]] || { problem "missing sprite sheet path"; return 1; }
    [[ ${#files[@]} == 1 && -s ${files[0]} ]] || { problem "missing unique title screenshot"; return 1; }
    local crop="$case_dir/title-region.png"
    convert "${files[0]}" -crop 1024x300+0+0 +repage "$crop" ||
        { problem "could not crop title"; return 1; }
    rows=$(convert "$crop" -depth 8 rgb:- | "$case_dir/title-tool") ||
        { problem "could not measure marker pixels"; return 1; }
    printf '%s\n' "$rows" > "$case_dir/marker-rows.txt"
    line_is "$case_dir/mods/conflicts.log" "asset"$'\t'"$path"$'\t'"title_art"$'\t'"_game" || return 1
    ((rows >= 8)) ||
        { problem "$path shadows _game, but its seven bands occur on $rows rows in 1024x300+0+0. Compare trace_vfs in loader.log with title-region.png"; return 1; }
    reason="$path overrides _game; its seven marker bands occur on $rows rows in 1024x300+0+0"
}

check_control() {
    local file records
    for file in start.stub before.stub first.stub second.stub stub.log; do
        [[ -s $out/$file ]] || { problem "missing $file control snapshot"; return 1; }
    done
    records=$(jq -n --rawfile start "$out/start.stub" --rawfile before "$out/before.stub" \
        --rawfile first "$out/first.stub" --rawfile second "$out/second.stub" --rawfile final "$out/stub.log" '
        def lines: gsub("\r";"") | split("\n") | map(select(length>0));
        ($start|lines) as $a | ($before|lines) as $b | ($first|lines) as $c | ($second|lines) as $d |
        select(($a|length)==1 and $b[0]==$a[0] and $c[0:($b|length)]==$b and $d[0:($c|length)]==$c) |
        ($c[($b|length):]) as $r | select(($r|length)==1 and $r[0]!=$a[0] and $d[($c|length):]==$r) |
        ($final|lines) as $z | select($z[0:($d|length)]==$d) |
        ($z[($d|length):]) as $tail |
        select($tail==[] or (($tail|length)==1 and ($tail[0]|ascii_downcase)==($a[0]|ascii_downcase|split(" ")[0]|sub("start";"stop")) and $tail[0]!=$a[0])) |
        {start:$a[0],reset:$r[0],stop:($tail[0] // null)}') || { problem "could not parse raw stub control"; return 1; }
    [[ -n $records ]] || { problem "two RESETSTEAM commands must each append one identical, distinct record after startup. Inspect *.stub"; return 1; }
    printf '%s\n' "$records" > "$case_dir/stub-records.json" || { problem "could not save measured stub format"; return 1; }
    reason="observed startup and two RESETSTEAM records in recording stub"
}

check_flood() {
    local line first peak
    while IFS= read -r line; do
        [[ $line != 'FAIL '* ]] || { problem "$line (see $out/flood.txt)"; return 1; }
    done < "$out/flood.txt"
    line_is "$out/flood.txt" PASSED && mod_says flood_probe 'left 3 flood' && mod_says flood_probe 'left 3 bad_packets' || return 1
    first=$(awk '$1 == "before" {print $2}' "$out/rss.txt")
    peak=$(awk '$2 > m {m = $2} END {print m + 0}' "$out/rss.txt")
    ((first > 0 && peak - first <= 32768)) ||
        { problem "game memory grew from ${first:-unknown} to $peak KiB during the flood"; return 1; }
    reason="limits held, three abusers dropped and banned, honest peer kept every message; frame rate held, memory +$((peak - first)) KiB"
}

check_exports() {
    local names=(steamStart steamAch steamDelAch steamResetAll steamStop) v values i
    for v in 'stub 0 0 0 0 0' 'returns 11 13 14 15 12' 'missing 0 0 0 0 0'; do
        read -ra values <<< "$v"
        [[ $(<"$case_dir/${values[0]}/returned.txt") == "$(for i in {0..4}; do echo "${names[i]} ${values[i+1]}"; done)" ]] ||
            { problem "wrong return values in ${values[0]}/returned.txt"; return 1; }
    done
    [[ $(tr -d '\r' < "$case_dir/stub/stub.log") == $'steamStart no-steam stub\nsteamAch ACH_ACCEPT\nsteamDelAch DEL_ACCEPT\nsteamResetAll\nsteamStop' ]] ||
        { problem "the stub did not record all five calls and arguments, see stub/stub.log"; return 1; }
    [[ $(tr -d '\r' < "$case_dir/returns/fake_orig.log") == $'start\nach:ACH_ACCEPT\ndel:DEL_ACCEPT\nreset\nstop' ]] ||
        { problem "the recording DLL did not see all five calls and arguments, see returns/fake_orig.log"; return 1; }
    line_is "$case_dir/missing/mods/loader.log" 'wsteam_orig.dll not loaded (126); Steam exports return 0' || return 1
    reason="all five exports reached the stub with their arguments; five distinct return values passed through; all return 0 without the original DLL"
}

check_case() {
    local id line msg expected file
    reason="smoke passed"
    case $case_name in
        baseline) line_is "$out/loader.log" 'enabled mods: 0' && reason="stock baseline suite passed; zero enabled, menu-only" ;;
        campaign) ember_order && reason="MODS / Campaigns / New reached Ember; A, reload A, B, boss in order" ;;
        ending) ending ;;
        slots) check_slots ;;
        title) check_art ;;
        parent|absolute|stream)
            if [[ $case_name == stream ]]; then
                line_is "$out/loader.log" "bad_stream_dir/mod.txt:5: error: script: bad value, expected a file such as scripts/main.luau" || return 1
            fi
            line_is "$out/loader.log" "bad_$case_name/mod.txt:5: error: script: bad value, expected a file such as scripts/main.luau" &&
                reason="manifest rejected at the script field on line 5; map 1 still playable" ;;
        link|size)
            id=bad_$case_name
            if [[ $case_name == size ]]; then
                line_is "$out/loader.log" "$id/assets/data/large.txt: file too large" || return 1
            else
                line_is "$out/loader.log" "$id/assets/data/out.txt: symlink or reparse point" ||
                    line_is "$out/loader.log" "$id/assets/data/out.txt: path escapes the mod folder" || return 1
            fi
            line_is "$out/loader.log" "$id disabled: unsafe or oversized file in mod directory" &&
                reason="$id rejected with path-specific diagnostic; map 1 still playable" ;;
        cpu|memory|pattern)
            id=budget_$case_name
            msg='CPU budget'; [[ $case_name != memory ]] || msg='memory cap, see memory_mb in mod.txt'
            mod_says "$id" 'budget probe entered' && line_is "$out/loader.log" "$id: script scripts/main.luau stopped: $msg" &&
                reason="$id entered and its script was stopped ($msg); continued through map 1 HUD and movement" ;;
        sandbox)
            mod_says sandbox_probe 'os=nil io=nil debug=nil load=nil loadstring=nil' &&
                mod_says sandbox_probe 'bytecode accepted=false' &&
                mod_says sandbox_probe 'compiled accepted=false' &&
                line_is "$out/loader.log" 'sandbox_probe/scripts/compiled.luau: embedded NUL' &&
                contains "$case_dir/mods/sandbox_probe/log.txt" "cannot load module 'scripts/binary.luau': not Luau source text (bytecode and binary data are rejected)" ||
                { problem "${reason/smoke passed/missing binary-source rejection in sandbox_probe log}"; return 1; }
            reason="forbidden globals all nil; require rejected binary module at source check" ;;
        host) mod_says net_probe 'session true hosting' && mod_says net_probe 'session ended left' &&
                reason="loopback session_start reported hosting; left session and returned to play" ;;
        packets)
            [[ -z $udp_error ]] || { problem "$udp_error"; return 1; }
            [[ -s $out/udp.txt && $(wc -l < "$out/udp.txt") == 8 ]] &&
                mod_says net_probe 'session true hosting' && mod_says net_probe 'session ended left' ||
                { problem "missing eight loopback sends, verified hosting state or post-send session exit"; return 1; }
            reason="eight size/header boundary datagrams sent to hosting game; left session and played map 1" ;;
        rate) check_flood ;;
        stub-control) check_control ;;
        tainted)
            mod_says accept_probe 'accept started' || return 1
            file="$run/ach_empty/stub-records.json"
            [[ -s $file ]] || { blocked "missing unmodded stub positive control (see ach_empty)"; return 1; }
            expected=$(jq -er .start "$file") || { problem "invalid measured stub control"; return 1; }
            for file in start.stub before.stub first.stub second.stub; do
                [[ -s $out/$file ]] && jq -Res --arg start "$expected" 'gsub("\r";"") | split("\n") | map(select(length>0)) == [$start]' "$out/$file" >/dev/null ||
                    { problem "stray modded stub records in $file, compare ach_empty/stub-records.json"; return 1; }
            done
            [[ -s $out/stub.log ]] && jq -Res --slurpfile control "$run/ach_empty/stub-records.json" '
                (gsub("\r";"") | split("\n") | map(select(length>0))) as $trace | $control[0] |
                $trace==[.start] or (.stop!=null and $trace==[.start,.stop])' "$out/stub.log" >/dev/null ||
                { problem "final stub.log contains records outside the measured lifecycle"; return 1; }
            reason="mod active, startup reached recording stub; two RESETSTEAM actions and map play added no achievement records" ;;
        nomods|startup-lock)
            [[ ! -e $case_dir/mods/accept_probe/log.txt && ! -e $case_dir/mods/schema.txt ]] ||
                { problem "bypassed mod produced a script log or gameplay schema"; return 1; }
            if [[ $case_name == startup-lock ]] && line_is "$out/mods.after" 'startup.lock'; then
                problem "planted lock survived safe startup"; return 1
            fi
            [[ -f $out/mods.after ]] || { problem "missing mods.after"; return 1; }
            reason="expected bypass mode; requested probe stayed inactive while map 1 played" ;;
        jump)
            file="$out/jump-window.txt"
            [[ -r $file ]] || { problem "missing $file"; return 1; }
            local dy
            dy=$(jq -Rrs 'split("\n") | map(capture(" info: jump first dy=(?<v>[0-9.eE+-]+)$").v | tonumber) | first // empty' "$file")
            [[ -n $dy ]] && jq -en --argjson d "$dy" '$d >= 5.3 and $d <= 6.1' >/dev/null ||
                { problem "expected first upward displacement 5.3..6.1 for jump_speed=6 (stock 13.5), measured ${dy:-none}"; return 1; }
            reason="ground jump first upward displacement $dy with jump_speed=6" ;;
        placements)
            mod_says ember_station 'ember_a xUndead hp=431' && mod_says ember_station 'ember_b xUndead hp=719' &&
                reason="two map-factory placements of xUndead received their distinct HP values" ;;
        boss) mod_says ember_station 'skill 1' && mod_says ember_station 'ember_boss xFrogBoss hp=8250' &&
                reason="Pushover frog boss 3300 x 1.25 x 2 = 8250 HP" ;;
        brute-damage)
            [[ -z $capture_error ]] || { problem "$capture_error"; return 1; }
            mod_says ember_station 'brute hp=255' && mod_says ember_station 'saved 1' || return 1
            [[ -s $out/brute-slot.xml ]] || { blocked "could not capture redirected tempsave.sav during slot 1 save; see slot-capture.txt"; return 1; }
            local values
            values=$(jq -Rsc -f "$tests/brute.jq" "$out/brute-slot.xml") || { problem "could not parse captured slot XML"; return 1; }
            [[ $values != '[]' ]] || { blocked "no identifiable xBrute/dmg record in captured slot XML; inspect brute-slot.xml for serializer layout"; return 1; }
            jq -en --argjson v "$values" '$v | length>0 and all(.[]; .==43)' >/dev/null ||
                { problem "serialized brute projectile base damage $values, expected 43 on every xBrute"; return 1; }
            reason="fresh brute HP 255, its serialized projectile base damage $values (stock 31)" ;;
        reload)
            for msg in 'before slot hp=217' 'saved 0' 'saved hp=217' 'after slot hp=101' 'loaded 0' 'restored hp=217'; do
                mod_says ember_station "$msg" || return 1
            done
            reason="damaged HP 217 saved, changed to 101, read back 217 after slot 0 load" ;;
        *) problem "unknown check $case_name" ;;
    esac
}
