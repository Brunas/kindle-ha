#!/bin/sh
# Kindle Touch mixer (WM8962): out of the box the headphone volume is 0 (muted) and the speaker is quiet.
# Uses the static amixer of the framework (tools/static/build-alsa-utils.sh). Fine volume stays Music Assistant's.
A="/mnt/us/kindle-ha/amixer -D hw:0"
$A -q cset name='Headphone Switch' on,on
$A -q cset name='Headphone Volume' 112,112     # ≈ -9 dB: hardware ceiling of the headphones
$A -q cset name='HPOUTL PGA' 0
$A -q cset name='HPOUTR PGA' 0
$A -q cset name='Speaker Switch' on,on
$A -q cset name='Speaker Volume' 127,127       # +6 dB (maximum)
$A -q cset name='Speaker Boost Volume' 7        # amplifier at maximum
$A -q cset name='SPKOUTL PGA' 0
$A -q cset name='SPKOUTR PGA' 0
echo "mixer: headphones $($A cget name='Headphone Volume' | sed -n 's/.*: values=//p'), speaker $($A cget name='Speaker Volume' | sed -n 's/.*: values=//p')"
