#!/bin/sh
# Rebuilds the tile icons of apps/tiles: a font with only the Material Design Icons listed in apps/tiles/icons/icons.txt.
# To add an icon: write its name (https://pictogrammers.com/library/mdi/, without "mdi:") on a new line of icons.txt and
# run this script. It fills in the character codes and writes icons.ttf. Needs Docker and Internet access.
# Only a subset: the full font has 7000 glyphs, too slow to load and too big in memory for a Kindle.
set -e
cd "$(dirname "$0")/.."
docker run --rm -v "$PWD/apps/tiles/icons":/icons python:3-alpine sh -c '
  set -e
  pip install -q --root-user-action=ignore fonttools==4.60.1
  wget -q -O /tmp/mdi.tgz https://registry.npmjs.org/@mdi/font/-/font-7.4.47.tgz
  echo "66131558352dc8df724feac30f3b7bf7ee7311a79e4f8436f3637c0993edb773  /tmp/mdi.tgz" | sha256sum -c -
  tar xzf /tmp/mdi.tgz -C /tmp
  python3 - <<PY
import re
css = open("/tmp/package/css/materialdesignicons.css").read()
codes = dict(re.findall(r"\.mdi-([a-z0-9-]+)::before\s*\{\s*content:\s*\"\\\\([0-9A-F]+)\"", css))
names = sorted({line.split()[0] for line in open("/icons/icons.txt") if line.strip()})
unknown = [n for n in names if n not in codes]
if unknown:
    raise SystemExit("unknown icons: " + ", ".join(unknown))
open("/icons/icons.txt", "w").write("".join(f"{n} {codes[n]}\n" for n in names))
open("/tmp/codes", "w").write(",".join(codes[n] for n in names))
PY
  pyftsubset /tmp/package/fonts/materialdesignicons-webfont.ttf --unicodes-file=/tmp/codes --no-hinting     --layout-features= --output-file=/icons/icons.ttf'
ls -l apps/tiles/icons/icons.ttf
