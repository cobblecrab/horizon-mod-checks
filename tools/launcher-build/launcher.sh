#!/usr/bin/env bash
# Starts Horizon's launcher with the words it is given: launcher.sh path/to/horizon-launcher native-build ...
#
# Horizon's site drops old builds after some days, and then its launcher refuses to build native mods for them. On our own test
# computers a copy of a few of Horizon's own files, its signed list among them, answers as its site then. The launcher is
# unchanged and still checks the signature and every file. Only the launcher may see that copy: Horizon's mod kit wants today's
# list, and gets it from the real site. A player's computer never gets a copy, see docs/frozen-build.md.
#
# - On GitHub's computers the copy runs already, and SITE_COPY says so, see tools/public/checks.yml.
# - On Claude's cloud computers this script starts one from the saved builds, and takes it away again.
# - Anywhere else the launcher just starts.
set -euo pipefail

# The folder with a signed list that names a build of $commit
saved_list() {
  local list
  for list in "$saved"/signed-list*/*/releases.json; do
    [ -f "$list" ] && python3 -Ic 'import base64, json, sys; sys.exit(sys.argv[2].encode() not in base64.b64decode(json.load(open(sys.argv[1]))["payload"]))' "$list" "$commit" && { dirname "$list"; return; }
  done
  return 1
}

cloud=$HOME/.ccr/ca-bundle.crt  # only Claude's cloud computers have it
saved=${HORIZON_SDK_BASE:-${FROZEN:-/mnt/project-files/horizon-frozen-build}}
commit=${COMMIT:-0342a42bd8279d6d5ba4b06ef6f3271b797f5667}
if [ -z "${SITE_COPY:-}" ]; then
  if [ ! -f "$cloud" ] || [ "$(id -u)" != 0 ] || ! list=$(saved_list); then exec "$@"; fi  # exec, so that stopping this script stops the launcher too
fi

# One at a time: they share the computer's list of addresses
exec 9> "${TMPDIR:-/tmp}/horizon-site-copy.lock"
flock 9
root=(); [ "$(id -u)" = 0 ] || root=(sudo)
site=$(mktemp -d)
cp /etc/hosts "$site/hosts"
copy='' launcher=''
away() {
  [ -z "$launcher" ] || kill "$launcher" 2> /dev/null || true
  [ -z "$copy" ] || kill "$copy" 2> /dev/null || true
  "${root[@]}" cp "$site/hosts" /etc/hosts
  rm -rf "$site"
}
trap away EXIT
trap 'exit 143' TERM INT

if [ -z "${SITE_COPY:-}" ]; then
  mkdir "$site/horizon"
  cp -r "$list" "$site/horizon/dist"
  ln -s "$(dirname "$list")/objects" "$site/horizon/objects"
  # A certificate that only this one start of the launcher trusts, and that is gone afterwards
  (cd "$site"
   openssl req -x509 -newkey rsa:2048 -nodes -keyout ca.key -out ca.pem -days 2 -subj "/CN=throwaway test" -addext basicConstraints=critical,CA:TRUE
   openssl req -newkey rsa:2048 -nodes -keyout key.pem -out ask.pem -subj /CN=dl.playhorizon.dev
   printf 'subjectAltName=DNS:dl.playhorizon.dev\nbasicConstraints=CA:FALSE\nextendedKeyUsage=serverAuth\n' > how
   openssl x509 -req -in ask.pem -CA ca.pem -CAkey ca.key -CAcreateserial -days 2 -extfile how -out cert.pem) 2> "$site/openssl.log" || { cat "$site/openssl.log" >&2; exit 1; }
  cat "$cloud" "$site/ca.pem" > "$site/all.pem"
  python3 -I "$(dirname "$list")/mirror.py" "$site/horizon" "$site/cert.pem" "$site/key.pem" proxy 443 > "$site/log" 2>&1 9>&- &
  copy=$!
  for _ in $(seq 50); do
    curl -fsS --noproxy dl.playhorizon.dev --cacert "$site/ca.pem" --resolve dl.playhorizon.dev:443:127.0.0.1 https://dl.playhorizon.dev/dist/releases.json 2> /dev/null | cmp -s - "$list/releases.json" && break
    kill -0 "$copy" 2> /dev/null || { echo "The copy of Horizon's site didn't start:" >&2; cat "$site/log" >&2; exit 1; }
    sleep 0.2
  done
  export SSL_CERT_FILE=$site/all.pem NO_PROXY=${NO_PROXY:+$NO_PROXY,}dl.playhorizon.dev no_proxy=${no_proxy:+$no_proxy,}dl.playhorizon.dev
  # A newer list from an earlier start would win from the saved one
  [ -z "${HORIZON_LAUNCHER_HOME:-}" ] || rm -rf "$HORIZON_LAUNCHER_HOME/dist"
fi
echo "127.0.0.1 dl.playhorizon.dev" | "${root[@]}" tee -a /etc/hosts > /dev/null
"$@" 9>&- &
launcher=$!
code=0; wait "$launcher" || code=$?
launcher=''
exit "$code"
