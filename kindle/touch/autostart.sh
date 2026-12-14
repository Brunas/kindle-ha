#!/bin/sh
# Installs (or removes) the launcher at boot. Also removes the older musique-auto.conf and kindle-ha-auto.conf.
# Usage on the Kindle: sh /mnt/us/kindle-ha/autostart.sh install|remove
C=/etc/upstart/kindle-ha-autostart.conf
mntroot rw || exit 1
case "$1" in
  install)
    cp -f /mnt/us/kindle-ha/kindle-ha-autostart.conf $C && chmod 644 $C
    rm -f /etc/upstart/musique-auto.conf /etc/upstart/kindle-ha-auto.conf
    echo "installed: $C" ;;
  remove) rm -f $C && echo "removed" ;;
  *) echo "usage: autostart.sh install|remove" ;;
esac
sync
mntroot ro
