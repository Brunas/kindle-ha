#!/bin/sh
# Run by the launcher after the music app: the Kindle stops being a Music Assistant player.
kill "$(cat /tmp/music-squeezelite.pid 2>/dev/null)" 2>/dev/null
killall squeezelite 2>/dev/null   # the app may have restarted it (after offline playback): another PID
# Offline playback left running (app killed): continue it if it was paused (SIGSTOP), then stop it; otherwise aplay
# keeps the sound output and squeezelite cannot start ("Resource busy")
for p in $(pidof play-opus) $(pidof aplay); do kill -CONT $p; kill $p; done 2>/dev/null
echo "$(date '+%F %T') music: after, squeezelite stopped"
