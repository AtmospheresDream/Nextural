function lowest(column, from, to, i, low) {
	low = seen[from, column]
	for (i = from; i <= to; i++) if (seen[i, column] < low) low = seen[i, column]
	return low
}
function more(name, column, room, early, late) {
	early = lowest(column, 1, w)
	late = lowest(column, n - w + 1, n)
	printf "%s: at least %d in the first %d returns to the title, %d in the last %d\n", name, early, w, late, w
	return late > early * (1 + room * 0.03) + room * 2
}
$5 ~ /^menu/ && $4 > 1 {
	n++
	for (i = 6; i <= 13; i++) seen[n, i] = $i
}
END {
	if (n < 4) exit 1
	w = n < 8 ? int(n / 2) : 4
	exit !!(more("memory in MB", 6, 1) + more("graphics memory in MB", 9, 1) + more("open files", 11, 0) + more("threads", 13, 0))
}
