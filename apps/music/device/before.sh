#!/bin/sh
# Run by the launcher before the music app: mixer settings, then squeezelite, so that the Kindle is a Music
# Assistant player ("Here") while the app is open. after.sh stops it.
# Settings in the app folder: ha_host (the Music Assistant server is the HA host), name (player name, default
# "Kindle"), mac (fixed MAC so Music Assistant keeps the same player), output (ALSA device, default "default").
D=${APP_DIR:-/mnt/us/kindle-ha/apps/music}
# squeezelite can write thousands of lines a minute when the output is busy: keep only the previous log
mv -f $D/squeezelite.log $D/squeezelite.1.log 2>/dev/null
HOST=$(cut -d: -f1 $D/ha_host 2>/dev/null)
NAME=$(cat $D/name 2>/dev/null || echo Kindle)
OUTPUT=$(cat $D/output 2>/dev/null || echo default)
echo "$(date '+%F %T') music: before; kernel $(uname -r)"
[ -f $D/mixer.sh ] && APP_DIR=$D sh $D/mixer.sh
# The command goes to /tmp/music-squeezelite.sh: the app runs it again after offline playback (squeezelite splits
# its own arguments in place, /proc/<pid>/cmdline does not give it back intact).
cat > /tmp/music-squeezelite.sh <<END
$D/squeezelite -n "$NAME" -m "$(cat $D/mac 2>/dev/null || echo 02:4b:69:6e:64:01)" -s "$HOST" -o "$OUTPUT" -a 160:4:16:0 -b 1024:2048 -f $D/squeezelite.log -d all=info > /dev/null 2>&1 < /dev/null &
echo \$! > /tmp/music-squeezelite.pid
END
sh /tmp/music-squeezelite.sh
echo "$(date '+%F %T') squeezelite pid $(cat /tmp/music-squeezelite.pid) (server $HOST, output $OUTPUT)"
