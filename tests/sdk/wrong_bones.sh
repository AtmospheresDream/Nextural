set -e
zeros() { head -c "$1" /dev/zero; }
ones() { printf '\0\0\200\77\0\0\200\77\0\0\200\77\0\0\200\77'; }
{
    printf 'SKELBINF004\0\1\0\0\0\1\0\0\0'
    zeros 20
    printf '\377\377\377\377'
    zeros 28
    ones
    zeros 24
    printf 'SKINPAR\0'
    zeros 24
    printf '\1'
    zeros 19
    printf '\0\0\200\77'
    zeros 12
} > "$1.xskb"
{
    printf 'BAX003_2013\0\2\0\0\0\1\0\0\0'
    zeros 40
    ones
    zeros 24
    ones
} > "$1_anim.xska"
