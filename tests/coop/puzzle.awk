function abs(x) { return x < 0 ? -x : x }
function take(side, i,   n) {
    n = $2
    if (!((side, n) in now) || now[side, n] != $0) {
        now[side, n] = $0
        since[side, n] = clock[side]
    }
    kind[n] = $3
    rows[n] = 1
}
function differs(n,   a, b, i) {
    if (split(now[1, n], a, " ") != split(now[2, n], b, " ") || a[4] != b[4])
        return 1
    if (!a[4])
        return 0
    if (kind[n] == "xTimeTrig")
        return a[5] != b[5] || (!a[5] && abs(a[14] - b[14]) > slack) || a[15] != b[15]
    if (a[5] != b[5] || a[7] != b[7] || abs(a[9] - b[9]) > 1.5 || abs(a[18] - b[18]) > 8)
        return 1
    return kind[n] ~ /Counter|Flag|Energy|Trig/ && (a[14] != b[14] || a[15] != b[15])
}
function judge(t,   n) {
    if (!ready || t < ready + 3000)
        return
    ++looks
    for (n in rows) {
        if (!((1, n) in now) || !((2, n) in now) || skip[n])
            continue
        if (kind[n] != "xTimeTrig" && (t - since[1, n] < 2000 || t - since[2, n] < 1000))
            continue
        ++settled[n]
        if (differs(n)) {
            if (!bad[n]++) {
                first[n] = t - ready
                was[1, n] = now[1, n]
                was[2, n] = now[2, n]
            }
            last[n] = t
        }
    }
    end = t
}
function next_block(side,   file, got) {
    file = ARGV[side]
    if (!(side in held) || held[side] == "")
        if ((getline held[side] < file) <= 0)
            return 0
    $0 = held[side]
    clock[side] = $2
    if (load[side] != $3) {
        load[side] = $3
        if (side == 2)
            ready = 0
        else
            for (n in rows)
                delete now[1, n]
        ++loads[side]
    }
    if (side == 2 && $5 && !ready)
        ready = $2
    while ((got = (getline held[side] < file)) > 0 && held[side] ~ /^R/) {
        $0 = held[side]
        take(side)
    }
    if (got <= 0)
        held[side] = ""
    return 1
}
function peek(side,   part) {
    if (held[side] == "" && (getline held[side] < ARGV[side]) <= 0)
        return 0
    split(held[side], part, " ")
    return part[2]
}
BEGIN {
    slack = slack ? slack : 45
    while ((a = peek(1)) && (b = peek(2))) {
        next_block(a <= b ? 1 : 2)
        if (a > b)
            judge(b)
    }
    for (n in bad) {
        wrong++
        printf "row %s %s wrong from %.1f s after ready, %s to the end (%d of %d looks)\n  host  %s\n  guest %s\n", n, kind[n],
               first[n] / 1000, last[n] == end ? "and it stays so" : "not", bad[n], looks, was[1, n], was[2, n]
    }
    printf "%s: %d rows differ, %d looks\n", ARGV[2], wrong, looks
    exit !!wrong || !looks
}
