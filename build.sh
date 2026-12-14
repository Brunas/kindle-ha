#!/bin/sh
# Cross-compiles an app for the Kindle (ARMv7, fully static musl binary) inside an emulated Alpine container.
# Usage: ./build.sh <app>   (home, music, intercom, launcher, messages). Output: bin/<app>.
# Needs Docker with QEMU / binfmt for linux/arm/v7 (Docker Desktop has it). First build: 10-20 min; later: 2-5 min.
# The IBM Plex Sans fonts (ui/fonts/, OFL licence) are embedded in the binary.
set -e
cd "$(dirname "$0")"
APP=${1:?usage: ./build.sh <app>}
[ -f "apps/$APP/Cargo.toml" ] || { echo "unknown app: $APP (see apps/)"; exit 1; }
mkdir -p bin
docker run --rm --platform linux/arm/v7 -v "$PWD":/src -v kindle-ha-cargo:/root/.cargo -w /src alpine:3.20 sh -c "
  apk add -q rust cargo >/dev/null
  # Explicit --target so RUSTFLAGS only applies to the final binary, not to build scripts (qemu would segfault)
  TARGET=\$(rustc -vV | sed -n 's/^host: //p')
  # Alpine Rust ignores crt-static alone: force a static link too (old Kindle kernels + old libc => static musl)
  RUSTFLAGS='-C target-feature=+crt-static -C relocation-model=static -C link-arg=-static' cargo build --release --target \$TARGET -p $APP
  cp target/\$TARGET/release/$APP bin/$APP"
file bin/$APP
