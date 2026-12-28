BEGIN {
    split("glass crate barrel generator", names)
}
function fail(message) {
    print "FAIL", message
    bad = 1
}
function check_load(side, index_no, whole,    k) {
    k = side SUBSEP index_no
    if (!(k in opened)) {
        fail(side " missing load " index_no)
        return
    }
    if (whole) {
        if (!intact[k] || !locked[k] || cleared[k] || damaged[k])
            fail(side " did not restart with a whole pane and locked exit")
    } else if (!cleared[k] || relocked[k] || (side == "join" && cleared[k] - opened[k] > 1000))
        fail(side " load " index_no " did not keep a clear exit")
}
function check_shots(k,    i) {
    for (i = 0; i <= 6; i++)
        if (required[k,i] && !hit[k,i])
            fail(label[k] " missed stop " i)
}
{
    side = (FILENAME == ARGV[1] ? "host" : "join")
}
$1 == "T" {
    print side, "load", $3, "row", $4, "turn", $5, "shot", $6, "player", $7, "request", $8, "tag", $9
    if (NF != 9 || !$5 || !$8 || ++sent[side,$3,$4,$5] > 1 || ++shot[side,$3,$4,$7,$8] > 1)
        fail(side " bad or repeated switch send at " $2)
    sends[side,$9]++
}
$1 == "P" {
    required[k,$2] = 1
    if ($2 == 5 || $2 == 6) fired[$2] = 1
}
$1 == "S" {
    time = $2
    load = $3
    if (load != current[side]) {
        current[side] = load
        loads[side]++
    }
    k = side SUBSEP loads[side]
    if (!(k in opened)) {
        opened[k] = time
        label[k] = side " load " load
        intact[k] = $4
    }
    if (!first[side]) first[side] = time
    if (!$4) damaged[k] = 1
    if (!$4) hit[k,0] = 1
    if (!$5) hit[k,1] = 1
    if (!$7) hit[k,2] = 1
    if (!$6) hit[k,6] = 1
    barrel[k] = $6
    for (i = 1; i <= 4; i++) {
        if ($(i+3) && !seen[side,load,i]) seen[side,load,i] = time
        if (!$(i+3) && seen[side,load,i] && !gone[side,load,i]) {
            gone[side,load,i] = time
            printf "%s load %d %s gone at %.0f ms\n", side, load, names[i], time
            if (!firstgone[side,i]) firstgone[side,i] = time
        }
    }
    if ($8 != "-" && !prize[side,load]) {
        prize[side,load] = $8
        if (!drop[side]) drop[side] = $8
        printf "%s load %d drop %s\n", side, load, $8
    }
    n = split($0, objects, / \| /)
    for (j = 2; j <= n; j++) {
        split(objects[j], f, " ")
        if (f[1] == "xGlass" && f[5] != 90) damaged[k] = 1
        if (f[1] == "xSwitch" && f[2] == -1900) {
            if (f[6] != 99) damaged[k] = 1
            if (time == opened[k]) locked[k] = (f[6] == 99)
            if (!$4 && f[6] == 0) {
                if (!cleared[k]) cleared[k] = time
            } else if (cleared[k]) relocked[k] = 1
        }
        if (f[1] !~ /^x(SwitchShoot(Once)?|DoorShoot|EnergyDoor)$/) continue
        key = f[1] " at X " f[2]
        at = key SUBSEP sprintf("%.0f", int(time / 50))
        value = f[1] == "xEnergyDoor" ? f[7] : f[8]
        if (value) active[side,f[2]] = 1
        if (value && f[2] == -280) hit[k,3] = 1
        if (value && f[2] == 300) hit[k,4] = 1
        if (f[2] == 884) {
            door[k] = value && f[9] > 0
            if (door[k]) hit[k,5] = 1
        }
        last = side SUBSEP load SUBSEP key
        if ((last in was) && was[last] != value)
            printf "%s load %d %s changed to %d at %.0f ms\n", side, load, key, value, time
        was[last] = value
        if (side == "host") {
            x[at] = f[2]
            y[at] = f[3]
            z[at] = f[4]
            state[at] = value
            round_at[at] = loads[side]
        } else if ((at in x) && round_at[at] == (reset && loads[side] >= (reload ? 3 : 2) ? 2 : 1)) {
            key = key ", host load " round_at[at] ", join load " loads[side]
            d = sqrt((x[at]-f[2])^2 + (y[at]-f[3])^2 + (z[at]-f[4])^2)
            if (d > peak[key]) peak[key] = d
            endpos[key] = d
            endstate[key] = state[at] == value && d <= 1
            pairs[key]++
        }
    }
}
END {
    for (k in opened) check_shots(k)
    for (side in loads) {
        k = side SUBSEP loads[side]
        if (fired[5] && !door[k]) fail(label[k] " shot door stayed shut")
        if (fired[6] && barrel[k]) fail(label[k] " barrel still present")
    }
    if (late) {
        check_load("host", 1, 0)
        if (!intact["host",1] || !locked["host",1] || !cleared["host",1] || cleared["host",1] >= first["join"])
            fail("host must break the pane before the join")
        check_load("join", 1, 0)
        if (reload) {
            check_load("join", 2, 0)
            if (reset && cleared["join",2] >= opened["host",2])
                fail("guest reload did not precede host restart")
        }
        if (reset) {
            check_load("host", 2, 1)
            check_load("join", reload ? 3 : 2, 1)
        }
    } else {
        for (side in first) {
            if (!cleared[side,1] || relocked[side,1]) fail(side " exit did not unlock")
            if (sends[side,21] != 1 || sends[side,23] != 1) fail(side " expected one send on each switch")
            if (!active[side,-610] || !active[side,-8]) fail(side " field did not open")
            if (!active[side,524] || !active[side,884]) fail(side " door did not open")
        }
        if (!drop["host"] || drop["host"] != drop["join"]) fail("missing or different drops")
    }
    for (i = 1; i <= 4; i++) {
        a = firstgone["host",i]
        b = firstgone["join",i]
        if (!late && (!a || !b)) fail("missed " names[i])
        if (!late && (i == 1 || i == 4) && (a-b)^2 > (line == "near" ? 500 : 1000)^2)
            fail(names[i] " took too long")
        if (a && b && a >= first["join"] && b >= first["host"])
            printf "%s first break, guest minus host %.0f ms\n", names[i], b-a
        else printf "%s first break could not be compared\n", names[i]
    }
    if (drop["host"] && drop["join"]) print "First drops", (drop["host"] == drop["join"] ? "match" : "differ")
    else print "First drops could not be compared"
    for (key in pairs) {
        printf "%s, %d pairs, greatest gap %.1f units, last gap %.1f, last states %s\n", key, pairs[key], peak[key], endpos[key], (endstate[key] ? "match" : "differ")
        if (!endstate[key]) fail(key " final states differ")
    }
    if (!bad) print "Co-op range checks passed"
    exit bad
}
