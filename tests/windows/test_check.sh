#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
build=$1
shift
tmp=$(mktemp -d "$build/windows-check.XXXXXX")
trap 'rm -rf -- "$tmp"' EXIT
cat > "$tmp/new.c" <<'C'
#include <windows.h>
__declspec(dllimport) void WINAPI GetSystemTimePreciseAsFileTime(LPFILETIME out);
int main(void)
{
    FILETIME t;
    NEW(&t);
    return Beep(0, 0);
}
C
make_program() {
    local out=$1 call=$2
    shift 2
    "${WIN32_CC:-i686-w64-mingw32-gcc}" -DNEW="$call" -s -o "$tmp/$out" "$tmp/new.c" "$@"
}
refuses() {
    if "$root/tools/windows/check" "$tmp/$1" > /dev/null 2> "$tmp/said"; then echo "not ok: $1 passed"; exit 1; fi
    grep -qF -- "$2" "$tmp/said" || { echo "not ok: $1 was not refused for: $2"; cat "$tmp/said"; exit 1; }
    [ "$(wc -l < "$tmp/said")" = "$3" ] || { echo "not ok: more than one fault in $1"; cat "$tmp/said"; exit 1; }
}
printf 'EXPORTS\nBeep@8 @8 NONAME\n' > "$tmp/numbered.def"
i686-w64-mingw32-dlltool -D kernel32.dll -d "$tmp/numbered.def" -l "$tmp/numbered.a"
make_program unknown.exe GetSystemTimeAsFileTime "$@"
make_program late.exe GetSystemTimePreciseAsFileTime "$@"
make_program plain.exe GetSystemTimeAsFileTime
make_program numbered.exe GetSystemTimeAsFileTime "$tmp/numbered.a" "$@"
refuses unknown.exe 'kernel32.dll Beep is not in tools/windows/imports.txt' 1
refuses late.exe 'GetSystemTimePreciseAsFileTime came with Windows 8' 2
refuses plain.exe 'the manifest does not name Windows Vista' 4
refuses numbered.exe 'kernel32.dll is asked for a number instead of a name' 1
echo 'import check: newer, unknown and numbered functions, old headers and missing manifests are refused'
