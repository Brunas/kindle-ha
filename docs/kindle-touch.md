# Kindle Touch (D01200) field notes

What we learned turning a jailbroken Kindle Touch (4th gen, 2011, firmware 5.3.2.1) into a small
Home Assistant appliance: a music remote, an audio recorder, a test bench. Everything below was measured on
one device in December 2026, unless marked as an estimate.

## Hardware at a glance

| Part | What it is | Notes |
|---|---|---|
| SoC | Freescale i.MX508 (board "Yoshi"), ARM Cortex-A8, 800 MHz, NEON | single core; no hardware half-precision (`-mfp16-format=ieee` needed for ggml) |
| RAM | 256 MB | ~67 MB free with the stock UI running, ~125 MB once it is stopped (see below) |
| Storage | 4 GB, ~3 GB free on `/mnt/us` (FAT: no symlinks, no exec bit worries) | |
| Screen | 600 × 800 e-ink, 167 dpi | no front light |
| Touch | zForce (infrared), `/dev/input/event3`, 0–4095 on both axes | axes already match the screen in portrait |
| Buttons | Home button = `whitney-button`, `/dev/input/event2`, sends `KEY_HOME` (102) | the power button is **not** an input device, but its state can be polled: `/sys/devices/system/yoshi_button/yoshi_button0/pbutton_sense` reads 1, and 0 while pressed |
| Audio | Wolfson WM8962 codec, ALSA card `imxyoshi` | speaker, 3.5 mm headphone jack (jack detection on "imx-yoshi Headset"), **internal microphone** |
| Wi-Fi | Atheros AR6003 | no Bluetooth |
| Kernel | 2.6.31-rt11-lab126 | static musl binaries (Rust or C) run fine |

I2C devices seen in `/sys/bus/i2c/devices`: `MX50_Proximity` (a PIC12LF1822 capacitive proximity sensor in Amazon's sources; its driver is not built, and reading `/dev/i2c/0` at 0x0D gets no answer, so it is held in reset or simply not fitted),
`summit_smb347` (charger), `wm8962` (audio), `maxim_al32` (not identified yet), `papyrus` (e-ink power
supply), `Yoshi_Battery`, `zforce` (touch).

## How fast is it?

- **CoreMark: 936 iterations/s** (GCC `-O2 -mcpu=cortex-a8 -mfpu=neon`, static). For scale: a 2019 Intel
  i9 laptop does 27 097, so the Kindle is about 29× slower on one core. It is still hundreds of times
  faster than a Game Boy or a late-90s phone: think "2009 smartphone".
- **The screen is the bottleneck, not the CPU.** Time to repaint a 500 × 400 area and wait for completion
  (`fbink -k ... -W <mode> -w`, 20 repaints per mode):

  | Waveform | ms per update | Use it for |
  |---|---|---|
  | A2 | 172 | pure black/white feedback, ~6 fps |
  | DU | 365 | fast monochrome |
  | GL16 / GC16 | ~770 | clean grays (album art) |

  Spawning `fbink` itself costs ~21 ms. Full screen (600 × 800) is no slower: A2 ~180 ms, DU ~330 ms, GC16 ~700 ms.
  The time depends on the waveform, not on the area.
- **Making an app feel responsive** (full story in [eink-display.md](eink-display.md)). Send only the rectangle that changed, pick the waveform from its content (DU for
  black and white, GL16 for grays), show touch feedback when the finger goes down (A2, ~180 ms), not when it is
  lifted. Three traps seen on this device: updates sent without waiting for completion (`fbink -w`) overlap and mix
  two screens; A2 turns everything in its rectangle black and white, so a cover inside it gets posterized; DU does
  not clear grays: going from a page full of gray covers to another page in DU (even painting it white first) leaves
  ghosts of the covers, and even one partial GL16 update of the whole page leaves faint ones. Our pattern for a page
  change: a full flashing refresh (GC16, ~700 ms, like the stock reader), and
  DU/A2 only for buttons and text. A2 and DU are black and white only: anti-aliased text comes out jagged and a
  fast transition can stay half-done (a pale word). So, like KOReader, once the screen has been idle for ~0.5 s,
  redo the last fast area once in GL16. And force the waveform on a full flash (`fbink -f -W GC16`): `-f` alone let
  the driver pick, and ghosts of the previous page stayed.
- **Speech-to-text: Whisper is out of reach.** whisper.cpp v1.7.6 with `ggml-tiny-q5_1` (31 MB) ran for
  more than 9.5 minutes on a 6-second clip without producing text, using 190 MB of RAM (6 MB left), and was
  stopped. Small-vocabulary engines (Vosk, PocketSphinx) are untested; offloading to a bigger machine
  (Home Assistant Assist) is the realistic path for free-form speech.

## Running your own app

- **Launching without KUAL.** On 5.3.x, KUAL's PEKI did not show up and KUAL-KDK 1.0 displayed an error. What
  works: reuse the jailbreak's filename trick. A file named
  `Update_myapp_$(cd mnt && cd us && cd myapp && sh start.sh).bin` at the root of the USB storage runs
  `start.sh` when you tap *Settings → Update your Kindle*. Keep the script short and detach the real work
  (`setsid sh -c '...' &`), because the updater is waiting.
- **Wait for Wi-Fi.** After waking up, Wi-Fi takes ~45 s. Poll `lipc-get-prop com.lab126.wifid cmState`
  until it says `CONNECTED`, and show something on screen meanwhile (people will think it froze).
- **Taking over the screen.** `stop framework; stop lab126_gui`, then
  `lipc-set-prop com.lab126.powerd preventScreenSaver 1`. Draw with FBInk (build it yourself, statically:
  KOReader's minimal FBInk has image support disabled).
- **Going lighter.** These services are useless to a full-screen app and can be stopped while it runs:
  `ttsd todo archive otaupd tmd phd appmgrd x`. Measured gain: +14 MB free and 12 fewer processes, with
  Wi-Fi, audio and network untouched. On exit, restart **`x` first**, then `lab126_gui`, `framework` and the
  rest. Wi-Fi (`wifid`, `wpa_supplicant`), `powerd`, `lipcd`, `dbus` and `audio` must stay.
- **Power button.** While your app blocks sleep (`preventScreenSaver 1`), `powerd` ignores the power button and emits nothing. Poll `pbutton_sense` (every 100 ms is enough) to use it as a second button; leave `/dev/yoshibutton` alone, `powerd` reads it.
- **Quitting.** Read the Home button (`KEY_HOME` on the `whitney-button` device) without grabbing it. A
  "long press anywhere" exit is too easy to trigger by accident (a 6-second press closed our app).
- **SSH over Wi-Fi.** KOReader's dropbear works when started by hand
  (`dropbear -E -R -s -K 30 -I 900 -p 2222`) with the port opened in `iptables` (INPUT new/established,
  OUTPUT established). Use `-K`/`-I`: an orphaned session once spun at 99 % CPU for hours, and only
  `kill -9` stopped it.
- **Shell.** BusyBox 1.17: no `command -v` (use `type`), no `grep -E`, no `head -c`; `timeout -t <seconds>`; `ps` shows only the short name (`sh`), so track scripts by PID. To update a binary or a
  script that is running, upload it under another name and `mv` it into place.
- **No Tailscale.** Current Go binaries die at start on this kernel (`runtime: epollwait on fd 4 failed with 38`,
  i.e. a missing system call; tested with Tailscale 1.106.5 for ARM). To reach a Kindle on another network, have it
  open an outgoing reverse SSH tunnel instead.
- **Clock.** The system clock is wrong until Wi-Fi reconnects, and it runs in UTC.

## Audio

- **Playback.** squeezelite (static, with alsa-lib and FLAC built in, `-DLINKALL`) turns the Kindle into a
  Music Assistant player. It needs `-a 160:4:16:0` (16-bit, no mmap); other formats stay silent.
- **Mixer.** There is no `amixer` on the device: build `alsa-utils` statically (`-all-static`). Call it with
  `-D hw:0`. Out of the box the **headphone volume is 0** and the speaker is quiet. What we use:
  `Speaker Volume 127`, `Speaker Boost Volume 7`, `SPKOUT[LR] PGA 0`, `Headphone Volume 112`. Even then, the
  speaker is only loud enough near 100 % of Music Assistant's volume, whose curve attenuates a lot.
- **If squeezelite logs thousands of `start error: File descriptor in bad state` lines per minute**, the
  sound device is taken by something else. Rotate its log at each start.
- **Headphones: solved, with help from Amazon's driver source.** Amazon publishes the GPL sources for each
  firmware (`https://kindle.s3.amazonaws.com/Kindle_src_5.3.2.1_1840090002.tar.gz`, kernel in
  `gplrelease/linux-2.6.31.tar.gz`, driver `sound/soc/codecs/wm8962.c`). Plugging headphones in mutes the
  speaker by itself, and unplugging restores it. But when a stream starts, the driver checks for headphones
  right after enabling detection, before it is ready: it concludes "no headphones" and sets the headphone
  volume to 0. A moment later the detection interrupt mutes the speaker. Result: silence everywhere.
  Setting `Headphone Volume` or `Headphone Switch` through `amixer` does not help. What works is one write to
  the driver's diagnostic node:
  `echo "170 170 0 0" > /sys/devices/system/wm8962_codec_diags_volume/wm8962_codec_diags_volume0/wm8962_codec_diags_volume`
  (hex values for headphone left/right, speaker left/right). Do it **once**, about 1 s after the headphones
  are plugged in (poll `/sys/devices/system/wm8962_headset/wm8962_headset0/wm8962_headset`, 1 = plugged) and
  about 1.5 s after each stream start while they are plugged in. Never in a loop: a script writing every
  second froze the Kindle twice. Pausing on unplug, like phones do, avoids a burst of sound from the speaker.
  Note that this driver's register write does not update its cache, so `codec_reg` (the cache) does not
  always show the real chip state.

## Microphone

The internal microphone works. Record with a static `arecord`:
`arecord -D hw:0,0 -f S16_LE -r 16000 -c 2`. Only the **right channel** carries the voice. There is a click
during the first ~0.25 s, so drop it.

| Setting | Default | Max | Voice level (RMS, speaking at ~30 cm) |
|---|---|---|---|
| `Capture` | 47 | 63 | 100–290 with defaults |
| `MIXINR PGA` | 0 | 7 | 250–1 330 with all three at max |
| `Digital` (capture) | 96 | 127 | background noise 15–20 |

At max gain and normalized in software, a voice recorded on the Kindle and played back on its own speaker
(`aplay -D plughw:0,0`) was judged clear enough. That makes walkie-talkie style voice messages realistic.

## Sensors

- **Two temperature probes, no humidity.** `papyrus_temperature` (°C, from the e-ink power chip, which needs
  it to pick waveforms): `/sys/devices/virtual/i2c-adapter/i2c-1/1-0048/papyrus_temperature`. And
  `battery_temperature` (°F): `/sys/devices/system/yoshi_battery/yoshi_battery0/battery_temperature`.
  `papyrus_temperature` is the e-ink panel's thermistor. Over 8.7 hours (53 samples) it followed the room's
  thermostat within about ±1 °C, in whole degrees: fine to display the temperature, not to drive heating.
- **Battery.** `battery_capacity`, `battery_voltage`, `battery_current` (mA, negative = discharging) and
  `battery_lmd` (last measured full capacity, 1 335 mAh here) live next to it. With our app open, Wi-Fi
  on and no music: ~26–31 mA, about 2.5 % per hour, **~40 hours**. A device meant to receive messages has to
  stay awake, so plan for wall power.
- **A controllable LED (untested).** `/sys/class/leds/pmic_ledsr`, `pmic_ledsg` and `pmic_ledsb` (brightness
  0–255) exist; Amazon's button driver mentions a green LED. Probably the charge LED near the power button.
- **No GPIO, no Bluetooth, USB is device-only** with the stock kernel. There are UART pads on the board,
  but adding sensors to the Kindle itself is not worth it: put a cheap Zigbee sensor elsewhere and display
  its value.

## Buying used

A listing showing the "empty battery, plug in" picture is often just a deeply discharged battery: e-ink keeps
the last image without power. Charge for several hours on a wall charger, then hold the power button for
40 seconds. If it stays dead, the battery is the usual culprit. A cracked screen is the only failure not
worth fixing.
