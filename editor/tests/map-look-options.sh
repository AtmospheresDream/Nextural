#!/bin/bash
set -eu
tools="select room door block lift thing light texture cut"

names() {
    {
        printf 'size 1800 1000\nlook %s\nopen rooms\nuntil Opened rooms\n' "$1"
        for tool in $tools; do
            printf 'do tool.%s\nwait 60\nsay == %s\nlist strip.\n' "$tool" "$tool"
        done
    } | "$quarry" --drive - | awk '/^==/ { tool = $2 } /^strip/ { print tool, $1 }' |
        grep -vE 'strip.(move|turn|scale|options)$' | sort -u
}

pages() {
    printf '%s\n' 'size 1800 1000' "look $1" 'open rooms' 'until Opened rooms' \
        'do view.problems' 'until , checked' 'click @toolbox.enemies' \
        'key Ctrl+F' 'type brute' 'key Enter' 'wait 300' 'say == map' words \
        'do view.script' 'wait 300' 'say == script' words \
        'do map.campaign' 'wait 300' 'say == campaign' words \
        'do view.start' 'wait 300' 'say == start' words "picture $1.png" |
        "$quarry" --drive - | sed 's/[0-9][0-9]*:[0-9][0-9]/then/'
}

quarry=$1
names classic > classic
names sandstone > sandstone
diff classic sandstone
[ "$(wc -l < classic)" -gt 35 ]
pages sandstone > pages-sandstone
[ "$(wc -l < pages-sandstone)" -gt 200 ]
for look in olivine granite slate bluestone; do
    names "$look" > "$look"
    diff sandstone "$look"
    pages "$look" > "pages-$look"
    diff pages-sandstone "pages-$look"
done
