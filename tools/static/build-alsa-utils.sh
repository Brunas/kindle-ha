#!/bin/sh
# Builds amixer and arecord (alsa-utils), static ARMv7: the Kindle Touch has neither. Output: bin/amixer, bin/arecord.
# Reuses the static alsa-lib of build-squeezelite.sh (Docker volume kindle-squeezelite): run that one first.
# arecord is aplay under another name (it records when called "arecord").
set -e
cd "$(dirname "$0")/../.."
mkdir -p bin
docker run --rm --platform linux/arm/v7 -v "$PWD/bin":/out -v kindle-squeezelite:/w -w /w alpine:3.20 sh -c '
  set -e
  apk add -q build-base curl linux-headers >/dev/null
  P=/w/prefix
  [ -f $P/lib/libasound.a ] || { echo "run tools/static/build-squeezelite.sh first (static alsa-lib)"; exit 1; }
  [ -d alsa-utils-1.2.12 ] || curl -sL https://www.alsa-project.org/files/pub/utils/alsa-utils-1.2.12.tar.bz2 | tar xj
  cd alsa-utils-1.2.12
  ./configure -q --disable-alsamixer --disable-alsaconf --disable-alsaloop --disable-xmlto --disable-rst2man --disable-nls --disable-bat \
    CFLAGS="-I$P/include -I$P/usr/include" LDFLAGS="-static -L$P/lib -L$P/usr/lib" LIBS="-lasound -lm -ldl -lpthread" >/dev/null
  for d in amixer aplay; do
    make -s -C $d clean >/dev/null; make -s -C $d LDFLAGS="-all-static -L$P/lib -L$P/usr/lib" >/dev/null
  done
  strip amixer/amixer aplay/aplay && cp amixer/amixer /out/amixer && cp aplay/aplay /out/arecord'
file bin/amixer bin/arecord
