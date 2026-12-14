#!/bin/sh
# Starts the framework on the Kindle Touch: waits for Wi-Fi (up to 90 s, with a message on screen: without it,
# nothing moves for 40 s after waking up), runs an optional on-start.sh (SSH, for instance), then the launcher,
# detached. Called at boot (kindle-ha-autostart.conf) or by hand. Returns at once.
F=/mnt/us/kindle-ha
echo "$(date '+%F %T') start.sh" >> $F/launcher.log
[ -f $F/on-start.sh ] && sh $F/on-start.sh
$F/fbink -q -m -M -S 3 "Wi-Fi..." >/dev/null 2>&1
RUN='i=0; until [ "$(lipc-get-prop com.lab126.wifid cmState 2>/dev/null)" = CONNECTED ] || [ $i -ge 90 ]; do sleep 2; i=$((i + 2)); done;
echo "$(date +%T) Wi-Fi: $(lipc-get-prop com.lab126.wifid cmState 2>/dev/null) after ${i} s" >> /mnt/us/kindle-ha/launcher.log; sleep 2; sh /mnt/us/kindle-ha/launcher.sh'
setsid sh -c "$RUN" > /dev/null 2>&1 < /dev/null &
exit 0
