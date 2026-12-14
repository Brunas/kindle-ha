#!/bin/sh
# Installs the home panel on a jailbroken Kindle Paperwhite 2 plugged in over USB (mass storage), then asks a
# running app to restart.
# First install:  HA_HOST=192.168.1.10:8123 HA_TOKEN_FILE=~/kindle_token HOME_CONFIG_FILE=~/home.json tools/install-paperwhite.sh
# Updates:        tools/install-paperwhite.sh   (keeps the address, token and config already on the Kindle)
# Optional: LANG_UI=fr writes the on-screen language.
set -e
K=${KINDLE:-/Volumes/Kindle}          # macOS; on Linux something like /media/$USER/Kindle
R=$(cd "$(dirname "$0")/.." && pwd)
P=$R/kindle/paperwhite
[ -d "$K/system" ] || { echo "No Kindle at $K (plug it in, or set KINDLE=/path)"; exit 1; }
[ -f "$R/bin/home" ] || { echo "Build first: ./build.sh home"; exit 1; }
mkdir -p "$K/hadash" "$K/documents"
cp -f "$P/app.sh" "$P/hadash.sh" "$R/bin/home" "$K/hadash/"
[ -f "$K/hadash/config.sh" ] || cp -f "$P/config.sh" "$K/hadash/"
cp -f "$P/emergency.sh" "$K/emergency.sh"
cp -f "$P/documents/hadash-start.sh" "$P/documents/hadash-stop.sh" "$K/documents/"
[ -n "$HA_HOST" ] && printf '%s\n' "$HA_HOST" > "$K/hadash/ha_host"
[ -n "$HA_TOKEN_FILE" ] && cp -f "$HA_TOKEN_FILE" "$K/hadash/token"
[ -n "$HOME_CONFIG_FILE" ] && cp -f "$HOME_CONFIG_FILE" "$K/hadash/home.json"
[ -n "$LANG_UI" ] && printf '%s\n' "$LANG_UI" > "$K/hadash/lang"
[ -f "$K/hadash/ha_host" ]   || echo "Warning: no $K/hadash/ha_host (set HA_HOST)"
[ -f "$K/hadash/token" ]     || echo "Warning: no $K/hadash/token (set HA_TOKEN_FILE)"
[ -f "$K/hadash/home.json" ] || echo "Warning: no $K/hadash/home.json (set HOME_CONFIG_FILE, see apps/home/home.example.json)"
command -v dot_clean >/dev/null && dot_clean -m "$K/hadash" 2>/dev/null || true   # macOS ._ files
touch "$K/hadash/restart"
sync
echo "Installed. A running app restarts within a minute; otherwise eject and reboot the Kindle."
