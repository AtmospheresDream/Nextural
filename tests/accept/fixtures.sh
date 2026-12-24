add_mod() {
    local id=$1
    cp -a "$tests/mods/$id" "$stage/" && printf 'enabled = %s\n' "$id" >> "$stage/active.txt" || return 1
    [[ $id != sandbox_probe ]] || printf '\x0e\x03\x00\x00\x01\x23\x01\x00\x00\x01\x0a\x00\x03\x41\x00\x00\x00\x04\x00\x2a\x00\x16\x00\x02\x00\x00\x00\x01\x00\x01\x18\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00' > "$stage/$id/scripts/compiled.luau"
}

prepare_mods() {
    local id
    mkdir -p "$stage" || return 1
    [[ $group != empty && $group != ach_empty ]] || return 0
    printf '%s/%s\n' "${run##*/}" "$group" > "$stage/.accept-run" || return 1
    printf 'format = 1\n' > "$stage/active.txt" || return 1
    if [[ $group == ember || $group == art ]]; then
        printf 'trace_vfs = 1\n' >> "$stage/active.txt" || return 1
    fi
    case $group in
        bypass_*|ach_mod) add_mod accept_probe ;;
        guards)
            for id in "${guard_mods[@]}"; do add_mod "$id" || return 1; done ;;
        hostile)
            for id in accept_probe bad_parent bad_absolute bad_stream bad_stream_dir bad_size bad_link; do add_mod "$id" || return 1; done
            mkdir -p "$stage"/{bad_link,bad_size}/assets/data &&
                ln -s ../../../accept_probe/mod.txt "$stage/bad_link/assets/data/out.txt" &&
                truncate -s 134217729 "$stage/bad_size/assets/data/large.txt" ;;
        host)
            add_mod net_probe ;;
        flood) add_mod flood_probe ;;
        duo_flood-*) add_mod flood_probe ;;
        duo_mods-join)
            add_mod duo_probe && add_mod accept_probe ;;
        duo_*)
            add_mod duo_probe ;;
        ember) prepare_ember ;;
        art) prepare_art ;;
    esac
}

prepare_ember() {
    local mod="$stage/ember_station" source zone xml match first dir id species replacement tail next original
    cp -a "$root/examples/ember_station" "$mod" &&
        printf 'enabled = ember_station\n' >> "$stage/active.txt" &&
        cat "$tests/ember.gd" >> "$mod/gamedata/ember.gd" &&
        cat "$tests/ember.luau" >> "$mod/scripts/main.luau" || return 1
    local typefield="(type=[\"']|<type>)(beast_[a-z0-9_]+)([\"']|</type>)"
    for zone in "$game"/custom/{map_*,map/map_*}/map.zone; do
        [[ -f $zone && $(realpath -e "$zone") == "$zone" ]] || continue
        xml=$(<"$zone")
        [[ $xml =~ $typefield ]] || continue
        match=${BASH_REMATCH[0]}
        first=${BASH_REMATCH[2]}
        source=${zone%/*}
        break
    done
    if [[ -z ${source:-} ]]; then
        fixture_error="isolated custom maps have no map.zone with a beast type field; supply a playable custom map with one placed beast in the smoke copy"
        return 1
    fi
    printf '%s\n' "$source" > "$case_dir/map-source.txt" || return 1
    for id in ember_a ember_b ember_boss; do
        case $id in ember_a) species=beast_undead ;; ember_b) species=beast_unclimb ;; ember_boss) species=beast_frogboss ;; esac
        dir="$mod/maps/map_$id"
        cp -a --reflink=auto "$source/." "$dir/" || return 1
        replacement=${match/"$first"/"$species"}
        tail=${xml#*"$match"}
        if [[ $id == ember_b && $tail =~ $typefield ]]; then
            next=${BASH_REMATCH[0]}
            original=${BASH_REMATCH[2]}
            tail=${tail/"$next"/"${next/"$original"/beast_brute}"}
        fi
        printf '%s%s%s\n' "${xml%%"$match"*}" "$replacement" "$tail" > "$dir/map.zone" || return 1
    done
}

prepare_art() {
    local archive="$game/data.dat" xms sheet file rect='' left top width height i
    local colors=(magenta cyan yellow cyan lime magenta cyan) bands=()
    add_mod title_art || return 1
    [[ -f $archive ]] || { fixture_error="no data.dat in the isolated copy"; return 1; }
    "${CC_HOST:-cc}" -std=c11 -O2 -Wall -Wextra -Werror "$tests/title.c" -o "$case_dir/title-tool" || return 1
    while IFS= read -r xms; do
        rect=$(unzip -p "$archive" "$xms" | sed -nE \
            's/.* x="([0-9]+)" y="([0-9]+)" width="([0-9]+)" height="([0-9]+)" name="gamelogo" .*/\1 \2 \3 \4/p')
        [[ -z $rect ]] || break
    done < <(unzip -Z1 "$archive" 'data/*.xms')
    sheet=${xms%.xms}.png
    file="$stage/title_art/assets/$sheet"
    [[ -n $rect && $sheet =~ ^data/[a-z0-9_-]+\.png$ && ! -e $game/$sheet ]] ||
        { fixture_error="no packed menu sprite sheet holds the logo sprite, or a loose copy hides it"; return 1; }
    read -r left top width height <<< "$rect"
    for ((i=0; i<7; ++i)); do
        bands+=(-fill "${colors[i]}" -draw "rectangle $((left+width*i/7)),$top $((left+width*(i+1)/7-1)),$((top+height-1))")
    done
    mkdir -p "${file%/*}" &&
        unzip -p "$archive" "$sheet" | convert png:- "${bands[@]}" "PNG32:$file" &&
        printf '%s\n' "$sheet" > "$case_dir/asset-paths.txt"
}
