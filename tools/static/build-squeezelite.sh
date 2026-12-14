#!/bin/sh
# Builds squeezelite for the Kindle Touch (ARMv7, static musl) in an emulated Alpine container. Output: bin/squeezelite.
# squeezelite = the "Squeezebox" player Music Assistant drives (slimproto, port 3483). Everything is linked
# statically (-DLINKALL): alsa-lib and FLAC built here from source, ogg/vorbis from Alpine. Codecs kept: FLAC (Music
# Assistant's default output), PCM, Ogg Vorbis. Takes 15 to 30 min under emulation.
# On the device it needs `-a 160:4:16:0` (16-bit, no mmap): other formats stay silent.
set -e
cd "$(dirname "$0")/../.."
mkdir -p bin
docker run --rm --platform linux/arm/v7 -v "$PWD/bin":/out -v kindle-squeezelite:/w -w /w alpine:3.20 sh -c '
  set -e
  apk add -q build-base git curl cmake linux-headers libogg-static libogg-dev libvorbis-static libvorbis-dev >/dev/null
  P=/w/prefix; mkdir -p $P
  if [ ! -f $P/lib/libasound.a ]; then
    curl -sL https://www.alsa-project.org/files/pub/lib/alsa-lib-1.2.12.tar.bz2 | tar xj
    cd alsa-lib-1.2.12
    # Configuration paths of the Kindle (/usr/share/alsa): the binary reads the system alsa.conf
    ./configure -q --prefix=/usr --enable-static --disable-shared --disable-python --disable-ucm --disable-topology --without-debug >/dev/null
    make -s -j4 >/dev/null && make -s install DESTDIR=$P >/dev/null
    cp -r $P/usr/* $P/ ; cd /w
  fi
  if [ ! -f $P/lib/libFLAC.a ]; then
    curl -sL https://github.com/xiph/flac/releases/download/1.4.3/flac-1.4.3.tar.xz | tar xJ
    cd flac-1.4.3
    ./configure -q --prefix=$P --enable-static --disable-shared --disable-cpplibs --disable-programs --disable-examples --disable-doxygen-docs >/dev/null
    make -s -j4 >/dev/null && make -s install >/dev/null; cd /w
  fi
  [ -d squeezelite ] || git clone -q --depth 1 https://github.com/ralph-irving/squeezelite
  cd squeezelite && make clean >/dev/null 2>&1 || true
  make -s OPTS="-DLINKALL -DNO_FAAD -DNO_MAD -DNO_MPG123" \
    CFLAGS="-O2 -I$P/include -I$P/usr/include" \
    LDFLAGS="-static -L$P/lib -L$P/usr/lib" \
    LDADD="-lasound -lFLAC -lvorbisfile -lvorbis -logg -lpthread -lm -lrt -ldl"
  strip squeezelite && cp squeezelite /out/squeezelite'
file bin/squeezelite
