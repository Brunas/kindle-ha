#!/bin/sh
# Renders an app on your computer, without a Kindle (native x86 build in Docker, no emulation).
# Usage:
#   tools/preview.sh launcher|intercom|music|messages [VAR=value ...]   mockup with fake data, no HA needed
#   HA_HOST=192.168.1.10:8123 HA_TOKEN=xxxx HOME_CONFIG_FILE=home.json tools/preview.sh home [VAR=value ...]
#   HA_HOST=192.168.1.10:8123 HA_TOKEN=xxxx TILES_CONFIG_FILE=tiles.json tools/preview.sh tiles [PREVIEW_PAGE=2]   (live, 12 s)
#       the home panel with your real HA states, for 12 s (HOME_PREVIEW=windows|fireplace|leaving|setpoint:0,
#       HOME_PREVIEW_PATIO=<minutes>, HOME_PREVIEW_AWAY=<hours>, HOME_PREVIEW_PEAK=<hours>: see apps/home/src/main.rs)
#       tiles: PREVIEW_STATES=cover.trunk=open,sensor.charging=charging replaces live states (no spaces)
# Useful variables: LANG_UI=fr|en, KINDLE_SCREEN=touch (downscale the home panel as on a Kindle Touch).
# Output: preview-<app>.png at the repository root (portrait, as sent to the panel).
set -e
R=$(cd "$(dirname "$0")/.." && pwd)
APP=${1:?usage: tools/preview.sh <app> [VAR=value ...]}
shift
ENVS=""
for kv in "$@"; do ENVS="$ENVS -e $kv"; done
CONF=""
[ -n "$HOME_CONFIG_FILE" ] && CONF="-v $(cd "$(dirname "$HOME_CONFIG_FILE")" && pwd)/$(basename "$HOME_CONFIG_FILE"):/conf/home.json -e HOME_CONFIG=/conf/home.json"
# The whole folder of the tiles config, for its pictures (*.pgm)
[ -n "$TILES_CONFIG_FILE" ] && CONF="$CONF -v $(cd "$(dirname "$TILES_CONFIG_FILE")" && pwd):/tiles:ro -e TILES_CONFIG=/tiles/$(basename "$TILES_CONFIG_FILE")"
# shellcheck disable=SC2086
docker run --rm -v "$R":/src -v kindle-ha-target-x86:/src/target -v kindle-ha-cargo-x86:/usr/local/cargo/registry -w /src \
  -e HA_HOST="$HA_HOST" -e HA_TOKEN="$HA_TOKEN" $CONF $ENVS rust:1-alpine sh -c "
  apk add -q musl-dev
  cargo build -q --release -p $APP
  if [ $APP = home ] || [ $APP = tiles ]; then
    [ -d /tiles ] && cp /tiles/*.pgm /tmp/ 2>/dev/null
    PREVIEW=1 APP_DIR=/tmp timeout 12 ./target/release/$APP 2>&1 | tail -3
    cp /tmp/kindle-ui.png /src/preview-$APP.png
  else
    MOCKUP=/src/preview-$APP.png ./target/release/$APP
  fi"
echo "-> preview-$APP.png"
