# Ocellus exits

Kelvin closes 659 of 661 connections on Ocellus. Retrying a branch after removing conflicting paths closes pad 37. A manual copy closes the last two gaps, but the router still needs to find those moves.

On kelvin-c-4, cd4c52c463 closed 658 of 661 connections in 150.5 s. KiCad found three gaps on U203. The route from pad 26 to 3V3_ETH crosses the way out of pad 25 (ETH1_ENSW). A 1V0_ETH via blocks pad 35 (ETH1_X1). Pad 37 (1V0_ETH) has no track. Both A_BAT and pad 26 joined.

## Reproduce

Use the two-core arena with a 900 s limit. From ~/wt/kelvin use `KELVIN_ARENA=$HOME/arena ~/finish/bin/judge2 router-arena --set open --board ocellus --cores 2 --limit 900 --no-pictures --kelvin ~/finish/oc040/base --out <fresh directory>`. The baseline records are in ~/finish/oc040/base-{open,core}. All runs used the full stripped board. Times include concurrent work.

## Automatic result

After pruning, if one to four gaps remain, retry each open signal with three or more groups and no copper pour. Use the original costs without penalties from earlier conflicts. Keep existing branches. Restore the old paths unless the whole signal joins without a conflict. The usual placement, refill and guard checks still run.

The binary /var/tmp/oc040-calm and results /var/tmp/oc040-calm-{open,core,controls} are on kelvin-c-4. Ocellus went from 697 to 347 vias and 57.51% to 58.24% of paired length together. All 21 pairs joined. Zero new errors or warnings, broken joins, lost shapes or lost locked copper on all six. The five controls kept identical copper. Concurrent runs do not establish a speedup.

| Board | Open before / after | Copper SHA-256 prefix | Wall seconds before / after | CPU seconds before / after |
| --- | --- | --- | --- | --- |
| Ocellus | 3 / 2 | 08a7d62be0 | 150.5 / 118.7 | 157.3 / 149.8 |
| OpenRX | 6 / 6 | 34893a66d2 | 330.2 / 296.7 | 299.6 / 303.9 |
| Neo-81 | 2 / 2 | 8d6470a848 | 598.5 / 555.0 | 781.9 / 784.6 |
| CM5 | 0 / 0 | a2669264a0 | 359.9 / 298.1 | 409.8 / 404.4 |
| Stickhub | 0 / 0 | 910cc10ea9 | 36.1 / 30.2 | 44.3 / 39.3 |
| Falera | 0 / 0 | 33f6cb5d75 | 111.0 / 85.7 | 133.2 / 117.2 |

KiCad 10.0.8 independently refilled private copies in ~/finish/oc040/proof-{base,calm}. CM5 had the same two edge clearances on J1 pads 15 and 16. The drill check uses ~/finish/exits/drills.py. It checks the anchor only on custom pads in OpenRX, Neo-81 and Stickhub. Ocellus has no custom pads. No overlap was found across 347, 88, 428, 235, 51 and 155 vias in table order. KiCad matched every gap count in the table. It substituted Noto Sans for Tokyo on OpenRX.

## What fits

In ~/finish/oc040/joined-0.5, three tracks from pads 26, 34 and 37 reach vias at (67.375, 37.2), (70.125, 40.325) and (70.875, 40.325) mm. KiCad refill with all track errors found zero errors with 0.50 mm vias and four with 0.60 mm vias. The drill stayed at 0.30 mm. The back pads of C241 and C242 block the positions directly opposite pads 34 and 37.

That leaves a second constraint at pad 26. C216 ends at x 66.925 mm. A 0.50 mm via must lie at x 67.325 mm or farther right to keep 0.15 mm clearance. At y 37.2 mm the rounded corners of pads 25 and 27 limit x to 67.3963 mm. The only 0.125 mm grid column in that interval is 67.375 mm. From that via centre to the copper of pad 28 the distance is hypot(0.3375, 0.7375) − 0.0625 = 0.74856 mm. The via radius, two clearances and the 0.20 mm ETH_5V neck need 0.750 mm. That rules out passing the neck between the via and pad 28 at this position. It does not rule out a different grid or another route.

## Trials

- In lift-open, lifting up to eight nearby paths and keeping the change only if each signal rejoined closed pad 37. Copper 08a7d62be0, 124 s. Independent KiCad refill found two gaps and zero errors. No drill hit a pad in 347 vias and 1,073 pads.
- In /var/tmp/oc040-pockall-open and /var/tmp/oc040-edge-open, smaller vias left pads 26 and 35 open. The second moved the 1V0_ETH via to x 70.125 mm. The first measured the via farther from the end of the pad. Limiting that first trial to signals with fills reproduced the baseline copper 900f663294.
- Restricting the smaller vias to rows tighter than the requested trace width reached 659/661 but cut the paired share from 57.51% to 13.79%. Repeating on an 83,333 nm grid of 8,894,808 nodes kept the same copper. Offering the smaller vias only on the finer retry kept the original three gaps.

## Moving both obstructions

On a private copy of the automatic 659 result, both gaps close. In ~/finish/oc040/manual on kelvin-c-4, move.py reads /var/tmp/oc040-calm-open/ocellus/judged/judged.kicad_pcb and writes test.kicad_pcb. The matching project is test.kicad_pro. The saved drc.json came from `timeout 90 "$KICAD_CLI" pcb drc --refill-zones --all-track-errors --severity-error --format json -o drc.json test.kicad_pcb`. KiCad found zero errors and zero gaps. No drill touched any of 1,073 pads across 348 vias. These numbers describe a manual feasibility check.

At pad 35 the 0.60 mm via at (70.25, 40.325) leaves 0.15 mm to X2. A 0.10 mm trace between them needs 0.40 mm with clearances. On the other side, the same via reaches pad 34 by a track. On a copy I moved it to (70.025, 40.30) with a 0.50 mm diameter and a 0.30 mm drill. The back 3V3_ETH trace from C241 turns at (69.25, 40.125) and (69.8, 39.575). X1 leaves pad 35 at x 70.30, turns at y 39.875, and runs at x 70.485 past the via. X2 stays at x 70.75. Both are 0.10 mm through the pinch. The intermediate south.json has zero errors and one gap.

At pad 25 the bridge joins pads 23 and 26 on the front. The 0.15 mm gaps between neighboring pads and the 0.225 mm gap behind them both fall short of the required 0.40 mm. I took out only the branch from pad 26 to the fork at (67.5, 35.95). A 0.50/0.30 mm via at (67.326, 37.132) takes pad 26 to In3, then a 0.40 mm trace reaches the existing via at (65.25, 35.95). ETH_5V stays 0.20 mm or wider. Its front trace passes at y 37.64 between x 67.555 and 67.125. Its back trace turns at (67.325, 38.075) and (68.075, 37.325). This leaves SW_1V0_ETH untouched. ETH1_ENSW turns from (67.64, 36.8) to (67.39, 36.55) and continues west to R208.
