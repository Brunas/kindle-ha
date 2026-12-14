# Kindle Touch setup: launcher, home screen and apps

How to install the framework and its apps on a jailbroken Kindle Touch (4th gen, firmware 5.3.x). Hardware notes and
measurements are in [kindle-touch.md](kindle-touch.md).

## What goes where on the device

```
/mnt/us/kindle-ha/            the framework
  launcher.sh start.sh stop.sh autostart.sh kindle-ha-autostart.conf
  launcher                    home screen (apps/launcher)
  fbink amixer arecord        static tools (tools/static/)
  tiles                       tiles of the home screen: one "app|Name|Detail|icon" per line
                              (icons: note, mic, speaker, headphones, house)
  startup-app                 app opened at boot (e.g. "music"); empty = the home screen
  lang                        on-screen language for every app: en or fr
  on-start.sh                 optional, run once before the launcher (e.g. start an SSH server)
  launcher.log
  apps/<app>/                 one folder per app (not directly in /mnt/us: the Kindle already has a music folder)
    <app>                     the binary
    before.sh after.sh        optional, run around the app (music: squeezelite, mixer)
    token ha_host             Home Assistant token (non-admin user) and address (IP:port)
    <app>.log
```

Settings per app:

| App | Files |
| --- | --- |
| music | `outputs` (`entity|Name|Detail|headphones or speaker`), `albums/list` (`uri|album or playlist|Title|Artist|cover file`) and the covers (8-bit gray, square, raw bytes), `local/<folder>/*.opus` + `titles` for offline albums, `play-opus`, `squeezelite`, `name`, `mac`, `output` |
| intercom | `speakers` (`entity|Name|Detail`); `state` is written by the app (last speaker and volume) |
| home | `home.json` (see `apps/home/home.example.json`) |

## Install

You need SSH on the Kindle (e.g. the dropbear shipped with KOReader, port opened in `iptables`) and a small `kssh`
script on your computer that runs `ssh -p <port> root@<kindle> "$@"`.

```sh
./build.sh launcher && ./build.sh music && ./build.sh intercom && ./build.sh home
tools/static/build-fbink.sh && tools/static/build-squeezelite.sh && tools/static/build-alsa-utils.sh \
  && tools/static/build-play-opus.sh
KSSH=./kssh tools/install-touch.sh music intercom home
# Static tools, once:
for t in fbink amixer arecord; do ./kssh "cat > /mnt/us/kindle-ha/$t" < bin/$t; done
for t in squeezelite play-opus; do ./kssh "cat > /mnt/us/kindle-ha/apps/music/$t" < bin/$t; done
./kssh 'chmod +x /mnt/us/kindle-ha/* /mnt/us/kindle-ha/apps/music/squeezelite /mnt/us/kindle-ha/apps/music/play-opus'
# Settings: token, ha_host, lang, tiles, startup-app, and each app's files (table above)
```

Try it by hand first: `./kssh 'setsid sh /mnt/us/kindle-ha/start.sh'`. Once it works, start at boot:
`./kssh 'sh /mnt/us/kindle-ha/autostart.sh install'`, then reboot to check a cold start.

## Using it

- **Home** in an app: back to the home screen. **Home** on the home screen: the Kindle interface comes back.
- The **power button** belongs to each app: sleep in music, push-to-talk in intercom, exit in home.
- To come back without rebooting: *Settings → Update your Kindle* with the jailbreak's file trick
  (`Update_x_$(cd mnt && cd us && cd kindle-ha && sh start.sh).bin` at the root of the USB storage), or over SSH.

## Escape hatches

- `/mnt/us/no_autostart` (drop it over USB): the next boot is a normal Kindle boot.
- Over SSH: `sh /mnt/us/kindle-ha/stop.sh` stops everything and gives the device back.
- If the launcher is not running 4 minutes after boot, the Kindle interface comes back by itself.
- `sh /mnt/us/kindle-ha/autostart.sh remove` removes the boot hook.
