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
        grep -vE 'strip.(move|turn|scale)$' | sort -u
}

quarry=$1
names classic > classic
names sandstone > sandstone
diff classic sandstone
[ "$(wc -l < classic)" -gt 35 ]
