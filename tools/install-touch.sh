#!/bin/sh
# Installs the framework (launcher, home screen) and apps on a jailbroken Kindle Touch, over SSH.
# Usage: KSSH=/path/to/kssh tools/install-touch.sh [app...]   (apps: music, intercom, home)
#   KSSH = a command opening a shell on the Kindle ("kssh 'command'", standard input passed through).
# Each file is sent under another name, then renamed: never overwrite a running program.
# Settings (token, ha_host, lang, tiles, speakers, outputs, home.json…) are not touched: set them once by hand
# (see docs/kindle-touch-setup.md).
set -e
cd "$(dirname "$0")/.."
K=${KSSH:?KSSH: SSH command to the Kindle}
send() { # source destination
  $K "cat > '$2.new'" < "$1"
  $K "chmod +x '$2.new' 2>/dev/null; mv '$2.new' '$2'"
  echo "  $1 -> $2"
}
$K 'mkdir -p /mnt/us/kindle-ha'
for f in launcher.sh start.sh stop.sh autostart.sh kindle-ha-autostart.conf; do send kindle/touch/$f /mnt/us/kindle-ha/$f; done
send bin/launcher /mnt/us/kindle-ha/launcher
for a in "$@"; do
  $K "mkdir -p /mnt/us/kindle-ha/apps/$a"
  send bin/$a /mnt/us/kindle-ha/apps/$a/$a
  # Scripts that go with the app on the device (before.sh, after.sh, mixer.sh…)
  for f in apps/$a/device/*.sh; do [ -f "$f" ] && send "$f" /mnt/us/kindle-ha/apps/$a/$(basename "$f"); done
done
echo "Installed. Start at boot: $K 'sh /mnt/us/kindle-ha/autostart.sh install'"
