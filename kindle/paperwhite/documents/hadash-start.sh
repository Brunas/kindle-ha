#!/bin/sh
# Name: Home dashboard - start
# Shows up in the Kindle library (jailbreak "scriptlets"): tap to (re)start the dashboard.
rm -f /mnt/us/hadash/disabled /tmp/kindle-ha-pause
( sh /mnt/us/hadash/hadash.sh ) > /dev/null 2>&1 &
( sleep 2; sh /mnt/us/hadash/app.sh ) > /dev/null 2>&1 &
