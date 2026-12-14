#!/bin/sh
# Builds FBInk (NiLuJe) for the Kindle: static ARMv7 binary with image support. Output: bin/fbink.
# The FBInk shipped with KOReader is a minimal build without images ("Image support is disabled").
set -e
cd "$(dirname "$0")/../.."
mkdir -p bin
docker run --rm --platform linux/arm/v7 -v "$PWD/bin":/out -v kindle-fbink:/w -w /w alpine:3.20 sh -c '
  set -e
  apk add -q build-base git linux-headers >/dev/null
  [ -d FBInk ] || git clone -q --recursive https://github.com/NiLuJe/FBInk
  cd FBInk && make clean >/dev/null 2>&1 || true
  make -s static KINDLE=true LDFLAGS="-static" >/dev/null
  strip Release/fbink && cp Release/fbink /out/fbink'
file bin/fbink
