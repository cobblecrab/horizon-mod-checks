#!/usr/bin/env bash
# Builds native mods the way a player's launcher does: Horizon's own launcher compiles them against
# the prebuilt game of our saved build. It catches what a type-check inside the game's source can't,
# such as a patched function that calls something private.
#
#   LAUNCHER=path/to/horizon-launcher SDK_BASE=folder/with/sdk-<commit> SOURCE=horizon/checkout \
#     tools/launcher-build/build.sh WORK MOD.hmod...
#
# WORK is kept between runs, so later builds are quick. SOURCE is a git checkout that has the commit.
# The server engine with the mods in it ends up in WORK/engine, or in PLACE/engine, so that an earlier one can go on playing.
set -euo pipefail
: "${LAUNCHER:?}" "${SDK_BASE:?}" "${SOURCE:?}"
work=$(mkdir -p "$1" && realpath "$1"); shift
# The Horizon the mods are made for: SDK_BASE can hold a newer one too.
commit=$(unzip -p "$1" horizon-mod.toml | sed -n 's/^horizon = "\(.*\)"/\1/p')
[ -d "$SDK_BASE/sdk-$commit" ] || { echo "no sdk-$commit in $SDK_BASE" >&2; exit 1; }
place=$(mkdir -p "${PLACE:-$work}" && realpath "${PLACE:-$work}")
data=$work/launcher
# The launcher would keep the server of every version of every mod, 1.5 GB each.
rm -rf "$place"/{mods,engine} "$data"/versions "$data"/native/server-builds
# The launcher keeps what it put together for a mod. When it builds A, then B, then A again, it finds the old A, thinks its library is
# still there too, and hands out the one of B.
rm -rf "$data"/native/prebuilt-build/*/stage-*
mkdir -p "$work"/{home,data,config,trash} "$place"/mods "$data"/versions/{base,native-ours}
for mod in "$@"; do unzip -q "$mod" -d "$place/mods/$(basename "$mod" .hmod)"; done

source=$data/native/source/$commit
if [ ! -f "$source/.pin" ] && [ ! -f "$source/.horizon-revision" ]; then  # .pin: the launcher fetched it itself
  mkdir -p "$source"
  git -C "$SOURCE" cat-file -e "$commit^{commit}" 2> /dev/null || git -C "$SOURCE" fetch -q --depth 1 https://github.com/horizon-rust/horizon.git "$commit"
  git -C "$SOURCE" archive "$commit" | tar -x -C "$source"
  find "$source" -type l -delete
  printf '%s' "$commit" > "$source/.horizon-revision"
fi


# An empty marker stands in for the prepared Minecraft files, as in Horizon's own build check: this
# only compiles, and the result needs a real prepared copy to run.
resources=$data/versions/base/.local/horizon-client/26.4.1
mkdir -p "$resources"
echo '{}' > "$resources/horizon-resources.json"
echo '{}' > "$resources/registries.json"  # launchers from 0.2.142 want this one too
touch "$data"/versions/{base,native-ours}/.installed
printf '{"base": "base", "horizon": "%s", "target": "server"}\n' "$commit" > "$data/versions/native-ours/native-mods.json"

exec env HORIZON_HOME="$work/home" HORIZON_LAUNCHER_HOME="$data" XDG_DATA_HOME="$work/data" \
  XDG_CONFIG_HOME="$work/config" HORIZON_LAUNCHER_TRASH="$work/trash" HORIZON_LAUNCHER_NO_SELF_UPDATE=1 \
  HORIZON_NO_AUDIO=1 HORIZON_SDK_BASE="$(realpath "$SDK_BASE")" \
  "$(dirname "$(realpath "$0")")/launcher.sh" "$LAUNCHER" native-build "$place/mods" --server-output "$place/engine" --version native-ours \
  --profile optimized --trust-native-code
