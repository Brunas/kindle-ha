#!/bin/sh
# Builds play-opus (tools/static/play-opus.c) for the Kindle Touch: ARMv7, static musl, with libopus 1.5.2 and
# opusfile 0.12 built from source. Output: bin/play-opus (~200 KB). Used by the music app for offline albums.
set -e
cd "$(dirname "$0")/../.."
mkdir -p bin
docker run --rm --platform linux/arm/v7 -v "$PWD/bin":/out -v "$PWD/tools/static":/src:ro -v kindle-opus:/w -w /w alpine:3.20 sh -c '
  set -e
  apk add -q build-base curl libogg-static libogg-dev >/dev/null
  P=/w/prefix; mkdir -p $P
  if [ ! -f $P/lib/libopus.a ]; then
    curl -sL https://downloads.xiph.org/releases/opus/opus-1.5.2.tar.gz | tar xz
    cd opus-1.5.2 && ./configure -q --prefix=$P --enable-static --disable-shared --disable-doc --disable-extra-programs >/dev/null
    make -s -j4 >/dev/null && make -s install >/dev/null; cd /w
  fi
  if [ ! -f $P/lib/libopusfile.a ]; then
    curl -sL https://downloads.xiph.org/releases/opus/opusfile-0.12.tar.gz | tar xz
    cd opusfile-0.12 && PKG_CONFIG_PATH=$P/lib/pkgconfig ./configure -q --prefix=$P --enable-static --disable-shared --disable-http --disable-doc --disable-examples >/dev/null
    make -s -j4 >/dev/null && make -s install >/dev/null; cd /w
  fi
  gcc -O2 -static -I$P/include/opus -I$P/include /src/play-opus.c -o play-opus -L$P/lib -lopusfile -lopus -logg -lm
  strip play-opus && cp play-opus /out/play-opus'
file bin/play-opus
