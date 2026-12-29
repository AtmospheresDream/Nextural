#!/bin/bash
set -eu
tools="select room door block lift thing light texture cut"

names() {
    {
        printf 'size 1800 1000\nlook %s\nopen rooms\nuntil Opened rooms\n' "$1"
        for tool in $tools; do
            printf 'do tool.%s\nwait 60\nsay == %s\nlist strip.\n' "$tool" "$tool"
            case "$1 $tool" in
                "inside select" | "inside thing" | "inside texture")
                    printf 'click @strip.more\nwait 60\nlist strip.\nkey Esc\n' ;;
            esac
        done
    } | "$quarry" --drive - | awk '/^==/ { tool = $2 } /^strip/ { print tool, $1 }' |
        grep -v 'strip.more$' | sort -u
}

quarry=$1
names classic > classic
names inside > inside
diff classic inside
[ "$(wc -l < classic)" -gt 35 ]
