set -e
number() { printf "\\$(printf %03o $(($1 >> 24 & 255)))\\$(printf %03o $(($1 >> 16 & 255)))\\$(printf %03o $(($1 >> 8 & 255)))\\$(printf %03o $(($1 & 255)))"; }
rows=$((8192 * 1025))
head -c $rows /dev/zero | gzip -9n > "$1.gz"
packed=$(($(wc -c < "$1.gz") - 18))
{
    printf '\211PNG\r\n\032\n'
    number 13
    printf IHDR
    number 8192
    number 8192
    printf '\1\0\0\0\0'
    number 0
    number $((packed + 6))
    printf 'IDATx\001'
    tail -c +11 "$1.gz" | head -c $packed
    number $(((rows % 65521) << 16 | 1))
    number 0
    number 0
    printf IEND
    number 0
} > "$1"
rm "$1.gz"
