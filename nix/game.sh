# Puts the ROM into $out/game, finds its launch file and writes the session.
extension=${romName##*.}
extension=${extension,,}
if [ -d "$rom" ]; then
  cp -rL --no-preserve=mode "$rom/." "$out/game"
elif [[ $extension =~ ^(zip|7z)$ && " ${extensions[*]} " != *" $extension "* ]]; then
  7zz x -bd -o"$out/game" "$rom"
else
  cp -L "$rom" "$out/game/$romName"
fi

if [ -z "$launch" ]; then
  for extension in "${extensions[@]}"; do
    mapfile -d '' found < <(cd "$out/game" && find . -type f -iname "*.$extension" -printf '%P\0' | sort -z)
    [ ${#found[@]} = 0 ] || break
  done
  if [ ${#found[@]} != 1 ]; then
    echo "wrap: $romName has ${#found[@]} launch files. Set launch to one of these files:" >&2
    find "$out/game" -type f -printf '  %P\n' | sort >&2
    exit 1
  fi
  launch=${found[0]}
fi
[ -f "$out/game/$launch" ] || { echo "wrap: $romName has no file $launch" >&2; exit 1; }
jq --arg game "game/$launch" '.session + { game: $game }' "$NIX_ATTRS_JSON_FILE" > "$out/session.json"
