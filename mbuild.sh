#!/bin/sh
# Build harbour-whowhom (RPM) via mb2 in the sailo-rs Docker image
# (Rust + Sailfish OS SDK). Supports aarch64 (default) and armv7hl (32-bit ARM).
#
# Usage:
#   sg docker -c "./mbuild.sh"                        # debug aarch64
#   sg docker -c "./mbuild.sh --release"              # release aarch64
#   sg docker -c "./mbuild.sh --release --armv7hl"    # release 32-bit ARM
#   sg docker -c "./mbuild.sh --release --both"       # both arches, same Release
set -e

PROJ="$(cd "$(dirname "$0")" && pwd)"
CACHE="$HOME/.cache/harbour-whowhom-sailfish/cache"

MODE=debug
ARCH=aarch64
BUILD_BOTH=0
for arg in "$@"; do
    case "$arg" in
        --release) MODE=release ;;
        --aarch64) ARCH=aarch64 ;;
        --armv7hl|--arm|--32) ARCH=armv7hl ;;
        --arch=*) ARCH="${arg#--arch=}" ;;
        --both|--all-arches) BUILD_BOTH=1 ;;
        -h|--help)
            echo "Build harbour-whowhom (RPM)."
            echo "  ./mbuild.sh                         — debug aarch64 (default)."
            echo "  ./mbuild.sh --release               — release aarch64."
            echo "  ./mbuild.sh --release --armv7hl     — release 32-bit ARM (armv7hl)."
            echo "  ./mbuild.sh --release --both        — release both arches with one Release."
            echo "Architecture flags: --aarch64, --armv7hl (aliases: --arm, --32), --arch=<arch>."
            exit 0 ;;
        *) echo "unknown flag: $arg (allowed: --release, --aarch64, --armv7hl, --both)" >&2; exit 1 ;;
    esac
done

case "$ARCH" in
    aarch64|armv7hl) ;;
    *) echo "unsupported architecture: $ARCH (allowed: aarch64, armv7hl)" >&2; exit 1 ;;
esac

if [ "$BUILD_BOTH" -eq 1 ]; then
    ARCHES="aarch64 armv7hl"
else
    ARCHES="$ARCH"
fi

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

mkdir -p "$CACHE/cargo"
chmod 777 "$CACHE" "$CACHE/cargo" 2>/dev/null || true

# Bump Release once so every architecture built in this run shares it.
SPEC="$PROJ/rpm/harbour-whowhom.spec"
REL="$(sed -n 's/^Release:[[:space:]]*\([0-9][0-9]*\).*/\1/p' "$SPEC")"
sed -i "s/^Release:.*/Release:    $((REL + 1))/" "$SPEC"
echo "release: $REL -> $((REL + 1))"

build_arch() {
    arch="$1"
    case "$arch" in
        aarch64)
            image="registry.gitlab.com/whisperfish/sailo-rs/rust-aarch64-5.1.0.11:sfos-5-1"
            target="SailfishOS-5.1.0.11-aarch64"
            ;;
        armv7hl)
            image="registry.gitlab.com/whisperfish/sailo-rs/rust-armv7hl-5.1.0.11:sfos-5-1"
            target="SailfishOS-5.1.0.11-armv7hl"
            ;;
    esac
    out="$HOME/.cache/harbour-whowhom-sailfish/out-$arch"
    mkdir -p "$out"
    chmod 777 "$out"
    rm -f "$out"/*.rpm

    echo "=== building $arch ($MODE) ==="
    docker run --rm \
      -e MBUILD_MODE="$MODE" \
      -e MBUILD_ARCH="$arch" \
      -e MBUILD_TARGET="$target" \
      -e CARGO_HOME=/home/mersdk/cargo-cache/cargo-home \
      -e CARGO_NET_RETRY=10 \
      -e CARGO_HTTP_TIMEOUT=300 \
      -e CARGO_HTTP_LOW_SPEED_LIMIT=0 \
      -v "$PROJ:/src:ro" \
      -v "$out:/out" \
      -v "$CACHE:/home/mersdk/cargo-cache" \
      "$image" bash -lc '
      set -e
      echo "MBUILD_MODE=$MBUILD_MODE MBUILD_ARCH=$MBUILD_ARCH MBUILD_TARGET=$MBUILD_TARGET"
      rm -rf ~/whowhom-build
      mkdir -p ~/whowhom-build
      cd /src
      tar -cf - \
        --exclude=./.git \
        --exclude=./target \
        --exclude=./core/target \
        . | tar -xf - -C ~/whowhom-build
      cd ~/whowhom-build
      mb2 -n -t "$MBUILD_TARGET" --no-snapshot=force build
      echo "=== RPM $MBUILD_ARCH ($MBUILD_MODE) ==="
      ls -l RPMS/*.rpm
      cp -v RPMS/*.rpm /out/
    '
    cp -v "$out"/*.rpm "$PROJ"
}

for arch in $ARCHES; do
    build_arch "$arch"
done
