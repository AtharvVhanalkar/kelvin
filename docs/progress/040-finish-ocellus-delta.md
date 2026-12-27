# Ocellus after the merge

The merged board needs a second opening 2.31 mm west of U203 pad 25. On a Python-edited copy of the 660/661 board, KiCad found zero gaps and zero errors after I opened both passages. Restoring the old width at the second opening alone gave three clearance errors.

## What changed

I compared the judged boards and records under kelvin-c-4 /var/tmp/oc040-final-open/ocellus (e3d5bc4633, 661/661, copper c4ad8edcc2) and kelvin-c-2 /dev/shm/finish-040/runs/link-test2/ocellus (b6cf903e4a, 660/661, copper 1cc7683b14). Both stripped inputs hash to 4e7c7ad4e900 after removing UUID strings. The project files match byte for byte. Both boards have the 1V0_ETH via at (70.025, 40.2) and ETH1_X1 at x 70.475. Only ETH1_ENSW from U203.25 to R208.2 remains open on c-2.

On c-4 the 3V3_ETH via from pad 26 at (67.325, 37.15) connects on In2 to (65.25, 35.95). ETH_5V changes layers at (66.125, 38.075). The signal runs west at y 36.625.

On c-2 the front branch from pad 26 crosses the exit at x 67.25 and forks at (66.875, 35.825). Even after lifting it, the 0.60 mm ETH_5V via at (65.75, 36.575) blocks the old signal line. Its front track runs southeast. Above the via the 0.40 mm 3V3_ETH track at y 35.7 leaves 0.375 mm of free space. The signal needs 0.10 plus twice 0.15 mm. Below the via C216 pad 2 and the ETH_5V track obstruct the return to R208.

## Reproduce the repair

All coordinates and widths are in mm. Keep the existing vias. Remove the five front segments from pad 26 to the fork. Use a 0.50 mm via with a 0.30 mm drill at the c-4 site. Run 0.20 from (68.0625, 37.2) through (67.375, 37.2) to it. Run 0.40 on In2 through (66.425, 37.15), (66.325, 37.25), (65.425, 37.25) to the existing via at (64.125, 35.95).

Replace the front ETH_5V run with 0.20 through (68.0625, 37.6), (67.55, 37.6), (67.5, 37.65), (66.825, 37.65), (66.625, 37.45). Narrow 3V3_ETH from 0.40 to 0.20 only between x 66.25 and 65.125 at y 35.7. Route ETH1_ENSW at 0.10 through (68.0625, 36.8), (67.6125, 36.8), (67.0125, 36.2), (66.4125, 36.2), (66.25, 36.0375), (65.375, 36.0375), (64.7875, 36.625), (63.4375, 36.625), (63.3125, 36.75).

On private project copies I ran `timeout 90 "$KICAD_CLI" pcb drc --refill-zones --all-track-errors --severity-error --format json -o check.json test.kicad_pcb`. At 0.40 all three errors measured 0.0875 against 0.15 required. At 0.20 both counts fell to zero. Scratch removed.

## Smallest retry to try in Kelvin

If the last signal search in `spacing.rs` fails after restoring the neighbor, try one generated straight segment of that same power net at its permitted neck width where it pinches against a via. Keep the existing checks. Expand the signal search margin on that retry to at least 0.7125 mm plus grid padding. The 0.60 mm margin in `spacing/fine.rs` stops at y 36.15, even though the via requires y at most 36.075. Widening the search alone leaves the 0.025 mm deficit.

This proves physical feasibility. The artifacts do not identify which earlier routing decision changed the power layout or which candidate Kelvin rejected first. No build, automatic rerun or warning comparison was made.
