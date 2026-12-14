#!/bin/sh
# Run at boot by the jailbreak's hook (/mnt/us/emergency.sh). Starts the sleep-event loop and the app.
# /mnt/us/hadash/disabled = do nothing (escape hatch, see documents/hadash-stop.sh).
[ -f /mnt/us/hadash/disabled ] && exit 0
( sleep 30; sh /mnt/us/hadash/hadash.sh ) > /dev/null 2>&1 &
( sleep 45; sh /mnt/us/hadash/app.sh ) > /dev/null 2>&1 &
exit 0
