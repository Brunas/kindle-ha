#!/bin/sh
# Sleep/wake event loop (lipc-wait-event on powerd).
# - Going to sleep: stop the app (frees the touchscreen), optionally draw IMG_URL as the sleep screen.
# - While asleep: RTC wake-up every INTERVAL seconds to refresh that image.
# - Waking up: restart the app (unless the user left it with a long press).
D=/mnt/us/hadash
. $D/config.sh
LOG=$D/hadash.log
PIDF=/tmp/hadash.pid
LOCK=/tmp/hadash.verrou
FBINK=/var/local/kmc/bin/fbink
IMG=/tmp/hadash.png

[ -f $PIDF ] && kill -0 "$(cat $PIDF)" 2>/dev/null && exit 0
echo $$ > $PIDF
md5sum $D/hadash.sh | cut -d" " -f1 > /tmp/hadash.version   # lets app.sh detect an update
rmdir $LOCK 2>/dev/null

log() { echo "$(date '+%F %T') $*" >> $LOG; }
[ -f $LOG ] && [ "$(wc -c < $LOG)" -gt 200000 ] && tail -n 500 $LOG > $LOG.tmp && mv $LOG.tmp $LOG

wifi_ok() {
  i=0
  while [ $i -lt 60 ]; do
    lipc-get-prop com.lab126.wifid cmState 2>/dev/null | grep -q CONNECTED && return 0
    sleep 1; i=$((i + 1))
  done
  return 1
}

draw() {   # one drawing at a time; always run in the background so the event loop stays free
  [ -n "$IMG_URL" ] || return
  mkdir $LOCK 2>/dev/null || return
  if wifi_ok && curl -s -f -m 20 -o $IMG "$IMG_URL"; then
    $FBINK -q -c -f -g file=$IMG && log "sleep image shown" || log "fbink failed"
  else
    log "sleep image unavailable"
  fi
  rmdir $LOCK
}

wakeup() {   # scheduled RTC wake-up: stay awake long enough, bring Wi-Fi back, redraw
  lipc-set-prop com.lab126.powerd deferSuspend 90 2>/dev/null
  lipc-set-prop com.lab126.cmd wirelessEnable 1 2>/dev/null
  draw
}

log "start (interval ${INTERVAL}s)"
lipc-wait-event -m com.lab126.powerd goingToScreenSaver,outOfScreenSaver,readyToSuspend,wakeupFromSuspend |
while read ev rest; do
  log "event $ev"
  case "$ev" in
    goingToScreenSaver) touch /tmp/kindle-ha-asleep
                        [ -f /tmp/hadash-app.pid ] && kill "$(cat /tmp/hadash-app.pid)" 2>/dev/null
                        killall home tiles 2>/dev/null
                        ( sleep 3; draw ) & ;;
    readyToSuspend) [ -n "$IMG_URL" ] && lipc-set-prop com.lab126.powerd rtcWakeup $INTERVAL ;;
    wakeupFromSuspend) wakeup & ;;
    outOfScreenSaver)
      if [ -f /tmp/kindle-ha-pause ]; then log "app paused by the user, not restarting"
      else
        ( sleep 2; sh $D/app.sh ) > /dev/null 2>&1 &
      fi ;;
  esac
done
