# Repairing timed pairs on accepted copper

Both runs at `b6cf903e4a` left 463 of 1,243 connections open. KiCad found one new copper sliver on the front layer. Removing the two PL_B13_L15 routes left the sliver and reopened both connections.

## Compare the checkpoints

On kelvin-c-2, `~/finish/runs/link-test2` took 923.76 s on two cores and `link-z4` took 914.66 s on four. Both used the 900 s limit. Each judged board has 3,133 copper items. The earlier c-4 `stack-base` result in [the router log](040-finish.md) left 446 open. It had 164 open connections with time limits, 120 with distance skew, 30 with via limits, two with length limits and 130 others. The new runs had 160, 120, 30, zero and 153 respectively. The difference is 23 more ordinary gaps and six fewer constrained ones. The earlier run used different source. Its checkpoint history is unavailable on c-2.

## Check the report limit

Work in `/dev/shm/limited/repair`. The script `intact.py` copies the original, stripped and judged board with its own project and rule files to three private directories. In each it runs `timeout 100 "$KICAD_CLI" pcb drc --severity-all --refill-zones --all-track-errors --format json -o out.json board.kicad_pcb` with private settings and cache. The original has one length finding. The stripped and judged files both reach 199. On diagnostic copies only, giving the 199 listed nets distinct temporary names exposes 163 further length findings on the stripped board and 161 on the judged board. The two cleared names are PL_B13_L15_N and PL_B13_L15_P. Use these copies only for the length rules on nets whose names stayed intact.

Never blank the excluded names. The first experiment in `shard.py` did that and produced 20 false TAP1 findings. In `attribution.py`, clearing just PS_DDR_ODT_TERM made KiCad report 120.48 ps against a 0.05 ps maximum on PS_DDR_ODT_TAP1. The two named pads, NT1048.2 and U9.K1, share (153.72, 67.19) mm. The In5.Cu segment `16e2054c-57ee-5a60-8d39-38566af81129` starts there and ends at (153.06985, 67.19) mm. The judged board assigns it to PS_DDR_ODT_TERM and has no tracks on PS_DDR_ODT_TAP1.

## Trial

The ordinary pair planner offers paired vias at the pad only above 2,500 connections. The trial enables those exits for a pair search that has to cross layers. A second mesh uses the proposed trunks as obstacles and their loose tips as terminals. The checker accepts or rejects each pair together with its new leads.

## Witnesses

`membership.py` partitions net names by SHA-256 modulo four, gives every excluded net its own temporary name and leaves each selected net alone. It checks only the selected length findings. On the stripped input the groups gave 94, 83, 84 and 101. On link-z4 they gave 93, 83, 84 and 100. All 360 remaining measurements and rule names matched. In the first blank-name group, restoring only the PS_DDR_ODT_TERM label reduced 98 to 97 and removed the 120.48 ps finding. The intact board has no such error. The footprint check in `shard.py` keeps one group of footprint UUIDs per copy and counts library issues only. Both boards had 150, 124, 119 and 130, or 523 in total.

The KiCad JSON gives the layer of the sliver but no items. The script `sliver` refills and saves a scratch copy with KiCad, then runs `kelvin ax check --per-rule 2 --json`. Kelvin located the sliver at (154.11, 98.8637) mm. The nearest front segment is `6db5f501-1de2-51ed-8b62-377e89ef2506` on Net-(U8-FB). It runs to via `4a12952c-2272-552f-b123-10cb01c9a054`. Removing only that net's tracks and vias on a diagnostic copy and refilling cleared the sliver and raised the open count to 466. See `point.py`, `isolate.py`, `sliver-remove.log` and `isolate.log`. The pair trial keeps this copper.

The first diagnostic checkpoint had 1,758 tracks and vias and 527.34 s left for search. Both planner modes returned 36 sections on this checkpoint. The ordinary planner left 32 loose tips. The extra diagnostic call spends part of the search budget, so its later checkpoints cannot establish how much time the baseline had.

On Falera, link and via both finished all 235 connections with no new findings. Wall time fell from 117.29 to 102.02 s and CPU time from 128.25 to 123.96 s in one run each. All 1,438 copper elements matched, with SHA-256 beginning c7d4380cc33f. All 155 drills cleared 571 pads, with at least 0.075532 mm to spare.
