#!/bin/sh
# Kindle Touch launcher (kindle-ha framework): takes over the screen, lightens the Kindle, shows the home screen
# (`launcher` binary), starts the app picked there, comes back to the home screen when that app exits, and gives
# the device back to the Kindle interface when Home is pressed on the home screen.
# Usage: sh /mnt/us/kindle-ha/launcher.sh [app]   (app = folder apps/<app>; default: the `startup-app` file)
# An app is /mnt/us/kindle-ha/apps/<app>/<app> (the binary), with optional before.sh / after.sh run around it (e.g.
# squeezelite for the music app). It gets APP_DIR and FBINK; its output goes to apps/<app>/<app>.log.
# The home screen writes the app tapped to /tmp/kindle-ha-next, or nothing (Home: give the device back).
F=/mnt/us/kindle-ha
LOG=$F/launcher.log
PIDF=/tmp/kindle-ha-launcher.pid
[ -f $PIDF ] && kill -0 "$(cat $PIDF)" 2>/dev/null && exit 0
echo $$ > $PIDF
[ "$(wc -c < $LOG 2>/dev/null || echo 0)" -gt 200000 ] && mv -f $LOG $F/launcher.1.log
log() { echo "$(date '+%F %T') $*" >> $LOG; }
export FBINK=$F/fbink

# Lighten: the Kindle interface and services useless here (text-to-speech, sync, updates, downloads, stats, app
# manager, X server). Measured: +14 MB free, 12 fewer processes, Wi-Fi, sound and HA untouched. All restarted on
# exit (X first).
LIGHTEN="ttsd todo archive otaupd tmd phd appmgrd"
stop framework > /dev/null 2>&1
stop lab126_gui > /dev/null 2>&1
for s in $LIGHTEN x; do stop $s > /dev/null 2>&1; done
lipc-set-prop com.lab126.powerd preventScreenSaver 1
log "--- launcher: $(ps | wc -l) processes, $(grep MemFree /proc/meminfo | tr -s ' ' | cut -d' ' -f2) kB free"

run() {
  A=$1; D=$F/apps/$A
  if [ ! -x "$D/$A" ]; then log "app $A not found ($D/$A)"; return; fi
  [ "$(wc -c < $D/$A.log 2>/dev/null || echo 0)" -gt 200000 ] && mv -f $D/$A.log $D/$A.1.log
  [ -f $D/before.sh ] && APP_DIR=$D sh $D/before.sh >> $D/$A.log 2>&1
  log "app $A"
  APP_DIR=$D $D/$A >> $D/$A.log 2>&1
  log "app $A exited (code $?)"
  [ -f $D/after.sh ] && APP_DIR=$D sh $D/after.sh >> $D/$A.log 2>&1
}

NEXT=${1:-$(cat $F/startup-app 2>/dev/null)}
while :; do
  [ -n "$NEXT" ] && run "$NEXT"
  rm -f /tmp/kindle-ha-next /tmp/kindle-ha-sleep
  APP_DIR=$F $F/launcher >> $LOG 2>&1
  NEXT=$(cat /tmp/kindle-ha-next 2>/dev/null)
  # Home on the home screen (or a broken home screen): give the device back
  [ -n "$NEXT" ] || break
done

touch /tmp/kindle-ha-exited   # no automatic restart when the Kindle interface comes back
lipc-set-prop com.lab126.powerd preventScreenSaver 0
start x > /dev/null 2>&1
start lab126_gui > /dev/null 2>&1
start framework > /dev/null 2>&1
for s in $LIGHTEN; do start $s > /dev/null 2>&1; done
log "Kindle interface restarted"
rm -f $PIDF
