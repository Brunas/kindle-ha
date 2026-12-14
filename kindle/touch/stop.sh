#!/bin/sh
# Emergency stop: stops everything and gives the device back to the Kindle interface.
# Over SSH: sh /mnt/us/kindle-ha/stop.sh
kill "$(cat /tmp/kindle-ha-launcher.pid 2>/dev/null)" 2>/dev/null
killall launcher 2>/dev/null
# Every app, then its after.sh
for d in /mnt/us/kindle-ha/apps/*/; do a=$(basename "$d"); [ -x "$d$a" ] && killall "$a" 2>/dev/null; done
for d in /mnt/us/kindle-ha/apps/*/; do [ -f "${d}after.sh" ] && APP_DIR="${d%/}" sh "${d}after.sh" 2>/dev/null; done
rm -f /tmp/kindle-ha-launcher.pid
touch /tmp/kindle-ha-exited
lipc-set-prop com.lab126.powerd preventScreenSaver 0
start x 2>/dev/null
start lab126_gui 2>/dev/null
start framework 2>/dev/null
for s in ttsd todo archive otaupd tmd phd appmgrd; do start $s 2>/dev/null; done
