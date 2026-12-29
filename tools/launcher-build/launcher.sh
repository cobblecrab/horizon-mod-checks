#!/usr/bin/env bash
# Starts Horizon's launcher with the words it is given: launcher.sh path/to/horizon-launcher native-build ...
#
# On GitHub's computers a copy of a few of Horizon's own files answers as its site, see tools/public/checks.yml. Only the launcher
# may see that: Horizon's mod kit wants today's list, and gets it from the real site.
set -euo pipefail
if [ -z "${SITE_COPY:-}" ]; then exec "$@"; fi  # exec, so that stopping this script stops the launcher too
before=$(mktemp)
cp /etc/hosts "$before"
trap 'sudo cp "$before" /etc/hosts; rm "$before"' EXIT
echo "127.0.0.1 dl.playhorizon.dev" | sudo tee -a /etc/hosts > /dev/null
"$@"
