#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C
[[ $# -ge 2 ]] || { echo 'usage: tests/oldwin/as_vista.sh FOLDER FILE...' >&2; exit 2; }
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
to=$1
shift
mkdir -p "$to"
names=$(mktemp -d "$to/names.XXXXXX")
trap 'rm -rf -- "$names"' EXIT
awk '{print "\"" $1 "\","}' "$here/../../tools/windows/lookups.txt" > "$names/later.inc"
i686-w64-mingw32-gcc -O2 -Wall -Wextra -Werror -D_WIN32_WINNT=0x0A00 -I"$names" -c -o "$names/vista.o" "$here/vista.c"
for file; do
    copy=$to/$(basename -- "$file")
    [[ $file -ef $copy ]] || cp -- "$file" "$copy"
    i686-w64-mingw32-objdump -p "$copy" | awk -v to="$names" '/DLL Name:/ {dll = tolower($3)} NF == 3 && $1 ~ /^[0-9a-f]+$/ && $2 ~ /^[0-9]+$/ {print $3 >> (to "/" dll)}'
    for pair in kernel32:vistak32 winhttp:vistahp ws2_32:vistws ntdll:vistn; do
        sed -i "s/${pair%:*}\.dll\x00/${pair#*:}.dll\x00/gI" "$copy"
    done
done
i686-w64-mingw32-nm "$names/vista.o" | sed -n 's/.* T _vista_\([A-Za-z0-9]*\)@\([0-9]*\)$/\1 \2/p' > "$names/ours"
for pair in kernel32:vistak32 winhttp:vistahp ws2_32:vistws ntdll:vistn; do
    real=${pair%:*} mine=${pair#*:}
    [[ -f $names/$real.dll ]] || continue
    { echo EXPORTS; sort -u "$names/$real.dll" | while read -r name; do
        size=$(awk -v name="$name" '$1 == name {print $2}' "$names/ours")
        if [[ -n $size ]]; then echo "$name=vista_$name@$size"; else echo "$name=$real.$name"; fi
    done; } > "$names/$mine.def"
    i686-w64-mingw32-gcc -shared -s -static -nostartfiles -e 0 -o "$to/$mine.dll" "$names/vista.o" "$names/$mine.def" -lwinhttp -lws2_32 -lntdll
done
