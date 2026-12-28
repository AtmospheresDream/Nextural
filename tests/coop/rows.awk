FNR == 1 { ++side }
$2 == "map" && $6 == 1 { valid[side]++ }
$2 == "use" && $6 == 11 { use[side]++; door[side] = $3 }
$2 == "use" && $6 == 33 { bad++ }
$2 == "end" || ($2 == "meet" && $6 != 0) { dead[side,$3] = $4 }
$2 == "removed" && $6 { removed[side,$3] = 1 }
($2 == "alive" && $6) || ($2 == "meet" && !$6) { live[side,$3] = 1 }
$2 == "counter" { count[side,$5] = $6 }
$2 == "alive" { alive[side,$3] = $6 + 1 }
$2 == "lethal" && $6 { guard = $3; hit++ }
$2 == "kill" && $6 { other = $3; killed++ }
$2 == "charge" && $6 == 3 { returned[side] = $3 ":" $4 ":" $5; refunds[side]++ }
$2 == "charge" && $6 == 5 { blast[side] = $3 ":" $4 ":" $5; bangs[side]++ }
function death(row) {
    return dead[1,row] && (dead[2,row] ? dead[2,row] == dead[1,row] : removed[2,row])
}
END {
    if (blast[1] != blast[2] || returned[1] != returned[2] || blast[1] == returned[1])
        bad++
    for (i = 1; i <= 2; ++i)
        if (refunds[i] != 1 || bangs[i] != 1)
            bad++
    for (i = 1; i <= 2; ++i)
        if (!valid[i] || use[i] != 1 || count[i,31] != 1 || count[i,32] != 2 || alive[i,guard] != 1 || alive[i,other] != 1)
            bad++
    if (!hit || !killed || guard == other || !death(guard) || !death(other) || door[1] != door[2] || (late && live[2,guard]))
        bad++
    print FILENAME, bad ? "check guard deaths, counters, door 11 and TNT" : "guards, door 11 and TNT agree"
    exit !!bad
}
