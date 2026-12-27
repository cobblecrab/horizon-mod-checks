#!/usr/bin/env bash
# Downloads Horizon's files from its own site into a new folder, and stops when one isn't the exact file we know.
#
#   fetch.sh FOLDER
set -euo pipefail
list=$(dirname "$0")/horizon-files.txt
to=${1:?a folder}
while read -r sum path address; do
  [[ $sum != "#"* ]] || continue
  mkdir -p "$to/$(dirname "$path")"
  curl -fsSL --retry 5 --retry-all-errors -o "$to/$path" "$address"
  echo "$sum  $to/$path" | sha256sum -c --quiet
done < "$list"
