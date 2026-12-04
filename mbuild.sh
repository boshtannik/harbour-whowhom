#!/bin/sh
# Build harbour-whowhom (RPM) via mb2 in the sailo-rs Docker image
# (Rust + Sailfish OS SDK, aarch64).
#
# Usage:
#   sg docker -c "./mbuild.sh"            # debug — fast, no optimizations
#   sg docker -c "./mbuild.sh --release"  # release — optimized, for distribution
set -e

PROJ="$(cd "$(dirname "$0")" && pwd)"
OUT="$HOME/.cache/harbour-whowhom-sailfish/out"
CACHE="$HOME/.cache/harbour-whowhom-sailfish/cache"
IMAGE=registry.gitlab.com/whisperfish/sailo-rs/rust-aarch64-5.1.0.11:sfos-5-1

MODE=debug
for arg in "$@"; do
    case "$arg" in
        --release) MODE=release ;;
        -h|--help)
            echo "Build harbour-whowhom (RPM)."
            echo "  ./mbuild.sh            — debug (default, fast)."
            echo "  ./mbuild.sh --release  — fully optimized."
            exit 0 ;;
        *) echo "unknown flag: $arg (only --release is allowed)"; exit 1 ;;
    esac
done

command -v docker >/dev/null 2>&1 || {
    echo "docker not found: the RPM is built in the sailo-rs image." >&2
    echo "Install Docker (and run via 'sg docker -c ./mbuild.sh'), or build on a host with the Sailfish SDK." >&2
    exit 1
}

for size in 86x86 108x108 128x128 172x172; do
    test -f "$PROJ/icons/$size/harbour-whowhom.png" || {
        echo "missing icons/$size/harbour-whowhom.png — run: python3 tools/gen-icon.py" >&2
        exit 1
    }
done

"$PROJ/tools/check_translations.sh" --strict

mkdir -p "$OUT"
mkdir -p "$CACHE/cargo"
chmod 777 "$CACHE" "$CACHE/cargo" 2>/dev/null || true
chmod 777 "$OUT"
rm -f "$OUT"/*.rpm

# Bump Release so the phone sees each build as an update.
SPEC="$PROJ/rpm/harbour-whowhom.spec"
REL="$(sed -n 's/^Release:[[:space:]]*\([0-9][0-9]*\).*/\1/p' "$SPEC")"
sed -i "s/^Release:.*/Release:    $((REL + 1))/" "$SPEC"
echo "release: $REL -> $((REL + 1))"

docker run --rm \
  -e MBUILD_MODE="$MODE" \
  -e CARGO_HOME=/home/mersdk/cargo-cache/cargo-home \
  -e CARGO_NET_RETRY=10 \
  -e CARGO_HTTP_TIMEOUT=300 \
  -e CARGO_HTTP_LOW_SPEED_LIMIT=0 \
  -v "$PROJ:/src:ro" \
  -v "$OUT:/out" \
  -v "$CACHE:/home/mersdk/cargo-cache" \
  "$IMAGE" bash -lc '
  set -e
  echo "MBUILD_MODE=$MBUILD_MODE"
  rm -rf ~/whowhom-build
  mkdir -p ~/whowhom-build
  cd /src
  tar -cf - \
    --exclude=./.git \
    --exclude=./target \
    --exclude=./core/target \
    . | tar -xf - -C ~/whowhom-build
  cd ~/whowhom-build
  mb2 -n -t SailfishOS-5.1.0.11-aarch64 --no-snapshot=force build
  echo "=== RPM ($MBUILD_MODE) ==="
  ls -l RPMS/*.rpm
  cp -v RPMS/*.rpm /out/
'

cp -v "$OUT"/*.rpm "$PROJ"
