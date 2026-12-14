# Fast and clean e-ink on a Kindle Touch: what we learned

A technical note on driving the screen of a jailbroken Kindle Touch (D01200, 2011, firmware 5.3.2.1) from our own
app, through FBInk. It covers what we measured, every visual bug we met and its cause, and the recipe we ended up
with (`ui/src/display.rs`). Everything was observed on one device in December 2026, mostly from photos of the
screen: e-ink artifacts do not show in a framebuffer dump, since the framebuffer holds what we asked for, not what
the panel shows.

## The short version

1. Send only the rectangle that changed.
2. Pick the waveform from the content: DU for black and white, GL16 when it is mostly gray, A2 only for touch
   feedback on pure black and white areas.
3. Always wait for each update to finish (`fbink -w`).
4. When the screen has been idle for ~0.5 s, redo the last fast (A2/DU) area once in GL16, so text is smooth again.
5. On a page change, do a full flash, **and force the waveform: `fbink -f -W GC16`**. A flash without `-W` let the
   driver choose, and ghosts of the previous page stayed. That was the key finding. Even so, after a big change
   (a grid of covers to a light gray cover), one flash leaves a trace: flash the new page twice, or, for the
   biggest changes, clear with INIT first.

## The hardware

- Freescale i.MX508 with its e-ink controller (EPDC), 600 × 800 panel, 167 dpi, 16 gray levels.
- The framebuffer `/dev/fb0` is 8 bits per pixel, 600 × 800 visible, with lines of 608 bytes
  (`/sys/class/graphics/fb0/virtual_size` reads `608,3584`). To see what the app drew, read it with a stride of
  608. It shows what we sent, not ghosts.
- We draw into our own buffer, write it as a PNG and hand it to **FBInk** (built statically ourselves: the minimal
  FBInk shipped with KOReader has image support disabled). FBInk talks to the driver (`MXCFB_SEND_UPDATE`).

## Waveforms, measured

A waveform is the sequence of voltages the controller uses to move the ink. Faster ones know fewer gray levels.
Time to repaint and wait for completion (`fbink ... -W <mode> -w`, 20 repaints each):

| Waveform | 500 × 400 area | Full screen | Gray levels | What it is good for |
|---|---|---|---|---|
| A2 | 172 ms | ~180 ms | 2 (black, white) | instant feedback on pure black and white |
| DU | 365 ms | ~330 ms | 2 | fast black and white changes |
| GL16 | ~770 ms | ~700 ms | 16 | grays (album art), smooth text, no flash |
| GC16 + flash | | ~700 ms | 16 | a clean page, erases previous images |

- **The time depends on the waveform, not on the area.** A small rectangle in GL16 is no faster than the whole
  screen in GL16. Sending smaller areas helps only because it lets you use a faster waveform for them.
- Starting FBInk costs about 20 to 40 ms per call.
- The CPU (Cortex-A8, 800 MHz) is not the bottleneck: drawing a frame in Rust is negligible next to the panel.

## What went wrong, and why

In the order we hit them, with the music remote (`apps/music`).

**1. Every touch was slow (before build 17).** Each touch redrew the whole screen in gray, twice, and only once the
finger was lifted: about 1.5 s with nothing visible. Rust was not the problem. Fix: compare each frame with the
previous one and send only the changed rectangle, with a waveform chosen from its content, and show feedback
when the finger goes down (A2), not when it is lifted.

**2. Two screens mixed together (build 17).** Updates were sent without waiting for the previous one. On this
controller, two overlapping updates in flight blend: half of one page over the other. Fix: `fbink -w` on every
update. It costs nothing visible, since the next update could not have been faster anyway.

**3. The album cover turned into a posterized black and white image (build 17).** The touch feedback (A2) was
sent for a rectangle that contained the cover. A2 knows only black and white, and applies to the whole rectangle,
not just the pixels that changed. Fix: A2 only if at most 1 % of the area is gray, otherwise DU.

**4. Ghosts of the album grid on the album page (builds 18 and 19).** Going from a page full of gray covers to
another page in DU, even after painting the area white first, left faint copies of the covers. DU only drives
pixels toward black or white, and it does not fully clear an intermediate gray. Painting white then gray in two
steps without a flash did not help either.

**5. Still faint ghosts with one GL16 update of the whole page (build 20).** Better, not clean. A non-flashing
update only drives the pixels whose value changes, from what the controller believes they are. Over a few page
changes, the real state of the ink drifts from that belief. Only a flashing update resets every pixel.

**6. A flash that did not clean: the key finding (builds 18, 21 to 24).** We had a full flash on page changes,
and ghosts were still there (photo: the grid printed under the Chopin cover). We sent `fbink -f` without a
waveform, so FBInk asked for the driver's automatic mode, and on this device that flash did not clear the old
image. Running `fbink -s -f -W GC16 -w` by hand on the same screen erased the ghosts at once. Fix: every flash
forces GC16 (`-f -W GC16`). Before that, we had blamed the panel's age and slowed everything down.

**7. Jagged text and half-faded words (build 22).** With the fast path, every button and number was redrawn in DU
or A2. Our text is anti-aliased: its edges are gray pixels. In a 2-level waveform those grays snap to black or
white, so letters come out jagged. A fast transition interrupted by the next one can also stop halfway (a word
left pale gray). Fix, as KOReader does: remember the area sent in a fast waveform, and once the screen has been
idle for 0.5 s, redo it once in GL16 (`display::idle()`, called by the app's event loop every ~200 ms when
nothing happens). Feedback stays fast, and the final state is smooth.

**8. "Faster, but not clean" (build 23).** The owner's feeling once all the above was in place: the screen never did
anything in one go (feedback, jagged result, gray pass, flash), and each intermediate step was ugly. People judge
the number of visible steps and how clean each one is, not only latency. We tried the opposite (builds 24 and 25:
no touch feedback, every update in GL16, ~0.7 s per action): calm and clean, but slow. With the real GC16 flash
found (point 6), we went back to the fast path (build 26), since the page changes, which were the worst part, are
now clean.

**9. One flash is not enough on a big change (builds 27 to 29).** With the forced GC16 flash, and no
fast update right before it (touch feedback is now skipped for touches that change the page, and the GL16 pass runs
even while Home Assistant keeps sending updates), the grid still showed through a light gray cover, sometimes.
A side-by-side test, from the grid to the page of the lightest gray cover, photographed each time:

| Method | Result | Time |
|---|---|---|
| one GC16 flash | clear ghosts | ~0.8 s |
| two GC16 flashes of the page | almost clean, a very faint trace | ~1.6 s |
| flash to white, then the page | clear ghosts, as bad as one flash | ~1.6 s |
| INIT, then the page | clean | 2.1 s |
| three GC16 flashes of the page | clean, same as INIT | 2.4 s |

Going through white does not help: the ghost is not the controller's idea of the pixels being wrong, it is the ink
remembering the previous image. Repeating the new image is what wears it off, and so does INIT, the waveform the
Kindle uses at boot, which drives every pixel through black and white several times before settling (that is the
long black-and-white blinking). On photos, INIT then the page and three flashes looked the same; INIT is a bit
faster. Since build 29, going from the grid to an album uses INIT then one GC16 flash
(`display::show_page_clean`, ~2.1 s), and going back to the grid, a smaller change for the ink, keeps two
flashes (`display::show_page`, ~1.6 s).

**10. The wall panel on the Kindle Touch: stale text under the new one (home build 22).** The home panel, drawn for
the Paperwhite and downscaled on the Touch, showed "Set point unknown" everywhere, jagged and doubled, while the
framebuffer held the right frame ("Set to 22"). The first frame is drawn before Home Assistant's states arrive, with a
flash; a second later the whole page changes, and that update went out in DU. Downscaling makes every edge gray, DU
cannot draw gray, and the panel kept most of the previous text. Fix (build 23): the panel sends every update in GL16
(`show_with(c, flash, Waveform::Gray)`) and flashes once more when the states arrive. For a calm dashboard, the clean
gray waveform beats the fast one; the fast path is for screens you touch a lot (the music remote).

## The recipe in code (`ui/src/display.rs`)

- `show(c, flash)`: compares with the previous frame, sends only the changed rectangle, waveform `Waveform::Auto` (GL16 if
  more than 25 % of the changed pixels are gray, otherwise DU). Nothing changed and no flash: nothing is sent.
- `show_with(c, flash, Waveform::Fast)`: touch feedback (A2 if the area has no gray, otherwise DU).
- `show_with(c, false, Waveform::Gray)`: force GL16.
- `show(c, true)`: full flash, GC16 forced; from time to time (the music app flashes every 20 updates) to reset
  drift.
- `show_page(c)`: page change, two GC16 flashes (see point 9). No touch feedback right before it.
- `show_page_clean(c)`: big change (grid of covers to one album): INIT (`fbink -c -f -W INIT -w`), then one GC16 flash.
- `idle()`: call it when idle; it redoes the last fast area in GL16 after 0.5 s of rest.

A typical touch in the music app: finger down → feedback in A2 on the touched zone (~180 ms); finger up → the
result in DU or GL16 on the changed rectangle; 0.5 s later → that area once more in GL16. A page change: two
GC16 flashes (~1.6 s), or INIT then one flash from the grid to an album (~2.1 s).

## Still open

- **A pure black and white design.** Text drawn without anti-aliasing and no gray backgrounds would make DU and A2
  clean the first time, with no second pass: probably the fastest clean result this panel can give. Untested,
  needs a mockup.
- **The Paperwhite 2** (newer panel and controller) shows none of these problems with our other app: the lessons
  above are about the Kindle Touch, check them before applying them elsewhere.

## How to check things yourself

- Timing: `time fbink -q -k -W GL16 -w` (clear and wait), repeated.
- What the app sent: `/tmp/kindle-ui.png` (full frame, written on flashes) and `/tmp/kindle-ui-area.png` (last area).
- What the panel shows: only a photo. A full refresh by hand, `fbink -q -s -f -W GC16 -w`, tells you whether a
  ghost is in the ink or in your frame.
