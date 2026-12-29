#!/usr/bin/env bash
# Downloads Horizon's files into a new folder, and stops when one isn't the exact file we know. A file with several addresses
# lies there in pieces, which are put together in that order.
#
#   fetch.sh FOLDER
set -euo pipefail
list=${LIST:-$(dirname "$0")/horizon-files.txt}
to=${1:?a folder}
while read -r sum path addresses; do
  [[ $sum != "#"* ]] || continue
  mkdir -p "$to/$(dirname "$path")"
  : > "$to/$path"
  for address in $addresses; do
    curl -fsSL --connect-timeout 10 --speed-limit 100000 --speed-time 15 --retry 5 --retry-all-errors -o "$to/$path.piece" "$address"
    cat "$to/$path.piece" >> "$to/$path"
    rm "$to/$path.piece"
  done
  echo "$sum  $to/$path" | sha256sum -c --quiet
done < "$list"
