# Where everything is. The other scripts in here read it.
export HZ=${HZ:-$HOME/hz}
export FROZEN=${FROZEN:-/mnt/project-files/horizon-frozen-build}
# Another Horizon build: set the three in the next line, and FROZEN to a folder with that build, its SDK and that launcher. The
# folder can hold several, so everything takes the ones that are named here and never the first it finds.
export LAUNCHER_BUILD=${LAUNCHER_BUILD:-launcher-0.2.128}
export TAG=${TAG:-nightly-2026-12-25-0342a42} COMMIT=${COMMIT:-0342a42bd8279d6d5ba4b06ef6f3271b797f5667}
export PATH=$HZ/tool/bin:$PATH HORIZON_SDK_BASE=$FROZEN
# Claude's cloud computers go through a proxy with a certificate of its own, which the launcher has to be told.
[ ! -f "$HOME/.ccr/ca-bundle.crt" ] || export SSL_CERT_FILE=$HOME/.ccr/ca-bundle.crt
REPO=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
