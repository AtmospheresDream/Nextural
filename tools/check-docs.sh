#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
mapfile -d '' files < <(git ls-files -z -- '*.md' ':!third_party/**')
((${#files[@]})) || exit 0
shopt -s lastpipe
failed=0
awk '
function heading(s,    base,id,n) {
    sub(/[ \t]+#+[ \t]*$/, "", s)
    gsub(/^[ \t]+|[ \t]+$/, "", s)
    gsub(/\]\([^)]*\)/, "", s)
    gsub(/[!"#$%&\047()*+,./:;<=>?@\[\\\]^`{|}~]|[[:cntrl:]]|–|—|“|”|‘|’|…/, "", s)
    gsub(/ /, "-", s)
    id=base=tolower(s)
    while ((FILENAME,id) in seen) id=base "-" ++n
    seen[FILENAME,id]=1
}
function check(s,repo,    loc,file,frag,i,n,k,dir,part,stack) {
    if (!repo && s ~ /^([a-zA-Z][a-zA-Z0-9+.-]*:|\/)/) return
    loc=FILENAME ":" FNR; file=s
    if (!repo) {
        sub(/[?#].*/, "", file)
        if (s ~ /#/) { frag=s; sub(/^[^#]*#/, "", frag) }
        dir=FILENAME; sub(/[^/]+$/, "", dir)
        file=file=="" ? FILENAME : dir file
    }
    gsub(/%20/, " ", file)
    n=split(file,part,"/"); k=0
    for (i=1;i<=n;i++) {
        if (part[i]=="" || part[i]==".") continue
        if (part[i]==".." && k && stack[k]!="..") k--
        else stack[++k]=part[i]
    }
    file=k ? stack[1] : "."
    for (i=2;i<=k;i++) file=file "/" stack[i]
    if (file ~ /^build(\/|$)/ || file ~ /[<*{]/) return
    if (!reported[loc,file]++) print loc "\t" file "\t" (repo ? ":" : "")
    if (frag!="") refs[loc,file,frag]=1
}
FNR==1 { fence=prev="" }
/^ *(```|~~~)/ {
    mark=substr($1,1,3)
    if (!fence || fence==mark) fence=fence ? "" : mark
    prev=""; next
}
fence { next }
{
    if (/^ *#+[ \t]/) { title=$0; sub(/^ *#+[ \t]+/,"",title); heading(title) }
    else if (prev!="" && /^ *(=+|-+) *$/) heading(prev)
    prev=$0
    if (match($0,/<a (id|name)="[^"]+"/)) { tag=substr($0,RSTART,RLENGTH-1); sub(/^[^"]*"/,"",tag); seen[FILENAME,tag]=1 }
    n=split($0,span,"`")
    for (i=2;i<n;i+=2) if (span[i] ~ /^(docs|src|rust|tools|tests|sdk|examples|foehn|mk|editor)\//) {
        sub(/[ \t].*/, "", span[i]); check(span[i],1)
    }
    gsub(/`[^`]*`/,"")
    if (/^ *\[[^]]+\]:[ \t]+/) check($2,0)
    while (match($0,/\]\([ \t]*(<[^>]+>|([^() \t]|\([^()]*\))+)/)) {
        link=substr($0,RSTART+2,RLENGTH-2); $0=substr($0,RSTART+RLENGTH)
        sub(/^ *<?/,"",link); sub(/>$/,"",link); check(link,0)
    }
}
END {
    for (ref in refs) { split(ref,a,SUBSEP)
        if (!((a[2],a[3]) in seen)) print a[1] "\t" a[2] "\t" a[3]
    }
}' "${files[@]}" | while IFS=$'\t' read -r loc file anchor; do
    if [[ $anchor == : ]]; then
        [[ $loc == */* && -e ${loc%/*}/$file ]] && continue
        anchor=
    fi
    case $file in
        docs/DEPLOY.md|docs/ONLINE.md|docs/PLAN.md|tests/visit.mjs|editor/xed.*|tools/play|tools/mods|tools/publish|tools/publish/*|tools/test|tools/test/*|tools/smoke/*|tools/tbl2c) continue ;;
    esac
    case $(git ls-files -- "*/$file") in
        ?*) continue ;;
    esac
    if [[ ! -e $file ]]; then [[ -z $anchor ]] || continue
    elif [[ -z $anchor ]]; then continue
    fi
    printf '%s: missing %s%s\n' "$loc" "$file" "${anchor:+#$anchor}" >&2
    failed=1
done
exit "$failed"
