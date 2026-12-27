# OpenRX pad escapes

Moving three traces together closed NSS_A on a copy of 45733c98aa. KiCad 10.0.8 refilled the board and found 134/136 joins, zero errors and the original 92 warnings. TXEN24 A and RXEN24 A remain open.

## Reproduce on kelvin-c-3

In /tmp/pockets, source /tmp/channel040/env and prepend /tmp/rxs to PYTHONPATH. Run `python3 manual && bash check ntrial`. The original stripped board is orig. It has 86 footprints and no tracks or vias. pic.png shows both sides of the routed board around the open pads.

The [single obstacle search](040-finish-rx-signal.md) ruled out removing any one segment or via. On the stripped input the opening beside U1.4 spans only 24 by 9 µm. The new via at (109.092, 114.051) mm displaces +3V3 and TCXO_Out on the front and DIO1_A on In4. The opposite via sits at (108.160, 109.390). The first trial crossed MOSI on In1, missed the supply via clearance twice and left a dangling clock segment. Going around SCK on In2 and extending the clock bend cleared all four findings. All 92 drills clear all 491 pad shapes, including custom polygons. Minimum gap 7.213 µm.

## Fresh baseline

Run `bash run` with fresh output paths, then `bash verify before`. The arena used /tmp/lp040/third-bin, two cores each on open and four each on loop, with a 900 s limit. All five had full checks, zone refill, connectivity readback and independent KiCad agreement. No lost joins, locked copper or shapes. No errors, new warnings or pad drills.

| Board | Joined | Seconds | Warnings | Vias | Copper |
| --- | --- | --- | --- | --- | --- |
| OpenRX | 133/136 | 265.69 | 92 | 90 | 45733c98aa |
| Falera | 235/235 | 86.98 | 143 | 155 | c7d4380cc3 |
| PIC | 86/86 | 7.60 | 63 | 0 | 1948740829 |
| Sonde | 48/48 | 0.92 | 25 | 1 | d211098089 |
| Mixer | 173/173 | 3.47 | 120 | 18 | 69b2d93e04 |
