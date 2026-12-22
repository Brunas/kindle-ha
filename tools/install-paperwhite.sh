#!/bin/sh
# Installs the home panel on a jailbroken Kindle Paperwhite 2 plugged in over USB (mass storage), then asks a
# running app to restart.
# First install:  HA_HOST=192.168.1.10:8123 HA_TOKEN_FILE=~/kindle_token HOME_CONFIG_FILE=~/home.json tools/install-paperwhite.sh
# Updates:        tools/install-paperwhite.sh   (keeps the app, address, token and config already on the Kindle)
# Optional: LANG_UI=fr writes the on-screen language.
# Tile panel instead of the home panel: APP=tiles TILES_CONFIG_FILE=~/tiles.json (plus HA_HOST, HA_TOKEN_FILE).
# Back to the home panel: APP=home.
set -e
K=${KINDLE:-/Volumes/Kindle}          # macOS; on Linux something like /media/$USER/Kindle
R=$(cd "$(dirname "$0")/.." && pwd)
P=$R/kindle/paperwhite
[ -d "$K/system" ] || { echo "No Kindle at $K (plug it in, or set KINDLE=/path)"; exit 1; }
APP=${APP:-$(cat "$K/hadash/app_name" 2>/dev/null || true)}
APP=${APP:-home}
[ -f "$R/bin/$APP" ] || { echo "Build first: ./build.sh $APP"; exit 1; }
mkdir -p "$K/hadash" "$K/documents"
cp -f "$P/app.sh" "$P/hadash.sh" "$R/bin/$APP" "$K/hadash/"
printf '%s\n' "$APP" > "$K/hadash/app_name"
[ -f "$K/hadash/config.sh" ] || cp -f "$P/config.sh" "$K/hadash/"
cp -f "$P/emergency.sh" "$K/emergency.sh"
cp -f "$P/documents/hadash-start.sh" "$P/documents/hadash-stop.sh" "$K/documents/"
# KUAL menu "Home dashboard" (start, stop), when KUAL is installed
if [ -d "$K/extensions" ]; then mkdir -p "$K/extensions/hadash" && cp -f "$P/extensions/hadash/config.xml" "$P/extensions/hadash/menu.json" "$K/extensions/hadash/"; fi
[ -n "$HA_HOST" ] && printf '%s\n' "$HA_HOST" > "$K/hadash/ha_host"
[ -n "$HA_TOKEN_FILE" ] && cp -f "$HA_TOKEN_FILE" "$K/hadash/token"
[ -n "$HOME_CONFIG_FILE" ] && cp -f "$HOME_CONFIG_FILE" "$K/hadash/home.json"
[ -n "$TILES_CONFIG_FILE" ] && cp -f "$TILES_CONFIG_FILE" "$K/hadash/tiles.json"
[ -n "$LANG_UI" ] && printf '%s\n' "$LANG_UI" > "$K/hadash/lang"
[ -f "$K/hadash/ha_host" ]   || echo "Warning: no $K/hadash/ha_host (set HA_HOST)"
[ -f "$K/hadash/token" ]     || echo "Warning: no $K/hadash/token (set HA_TOKEN_FILE)"
[ "$APP" != home ] || [ -f "$K/hadash/home.json" ] || echo "Warning: no $K/hadash/home.json (set HOME_CONFIG_FILE, see apps/home/home.example.json)"
[ "$APP" != tiles ] || [ -f "$K/hadash/tiles.json" ] || echo "Warning: no $K/hadash/tiles.json (set TILES_CONFIG_FILE, see apps/tiles/tiles.example.json)"
command -v dot_clean >/dev/null && dot_clean -m "$K/hadash" 2>/dev/null || true   # macOS ._ files
touch "$K/hadash/restart"
sync
echo "Installed. A running app restarts within a minute; otherwise eject and reboot the Kindle."
