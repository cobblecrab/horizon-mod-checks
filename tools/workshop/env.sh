# Where everything is. The other scripts in here read it.
export HZ=${HZ:-$HOME/hz}
export FROZEN=${FROZEN:-/mnt/project-files/horizon-frozen-build}
# Another Horizon build: set the three in the next line, and FROZEN to a folder with that build, its SDK and that launcher. The
# folder can hold several, so everything takes the ones that are named here and never the first it finds.
export LAUNCHER_BUILD=${LAUNCHER_BUILD:-launcher-0.2.162}
export TAG=${TAG:-nightly-2026-12-29-fbf1ec3} COMMIT=${COMMIT:-fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6}
export PATH=$HZ/tool/bin:$PATH HORIZON_SDK_BASE=$FROZEN
# Claude's cloud computers go through a proxy with a certificate of its own, which the launcher has to be told.
[ ! -f "$HOME/.ccr/ca-bundle.crt" ] || export SSL_CERT_FILE=$HOME/.ccr/ca-bundle.crt
REPO=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
