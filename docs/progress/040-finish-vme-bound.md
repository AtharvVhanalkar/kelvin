# VME-WREN timing bounds on storm

**Zero of the 29 gaps is proved unavoidable.** Six short command paths rule out two complete bottom-layer excursions on a continuous measured centreline. BG0 also rules out a series detour through R110. Neither restriction forces a gap. The best observed upper bound here is 29 timed gaps in a board with 127 total. Closing all 29 would leave 98 only if every other connection stayed unchanged.

## Count and endpoints

On kelvin-c-1 under `~/finish`, `runs/storm/vme/record.json` identifies copper b2e8aa882715 and a 1,200 s limit. I intersected the 69 nets with length rules in `router/said.json` with KiCad's 127 entries in `judged/judged.drc.json`. The resulting counts by net exactly match the 29 untried requests. Eleven byte nets have one gap each. Six command nets each have four isolated pads and three gaps. Their two chip paths per net bring the total to 23 constrained paths. No track, arc, via or zone names these 17 nets on either the stripped or judged board.

All names below start with `/DDR4-PS.`. Lengths are mm, rounded for display. The first pad is on IC14. The command rows end at IC13, then continue to the same pin number on IC5. The last column names pad 1 of the termination resistor. No rule sets delay in ps, skew or resistor branch length. Byte 2's optimum of 40.5 exceeds its hard maximum of 40.

| Net | IC14 | Destination | Allowed | Disc gap | 45° centre route | Resistor |
|---|---|---|---:|---:|---:|---|
| DQ0 | AH21 | IC13.G2 | 29.5–30.5 | 14.167 | 15.610 | |
| DQS_N0 | AG21 | IC13.F3 | 29.5–30.5 | 14.856 | 16.410 | |
| DQS_P0 | AF21 | IC13.G3 | 29.5–30.5 | 15.709 | 17.072 | |
| DQ8 | AG24 | IC13.A3 | 31–32 | 11.020 | 12.353 | |
| DQS_N1 | AG23 | IC13.A7 | 31–32 | 14.871 | 16.353 | |
| DQS_P1 | AF23 | IC13.B7 | 31–32 | 15.322 | 17.016 | |
| DQ16 | AH26 | IC5.G2 | 39–40 | 19.917 | 22.017 | |
| DQS_N2 | AF26 | IC5.F3 | 39–40 | 20.963 | 23.148 | |
| DQS_P2 | AF25 | IC5.G3 | 39–40 | 22.016 | 24.280 | |
| DQS_N3 | AF27 | IC5.A7 | 33–34 | 22.081 | 23.892 | |
| DQS_P3 | AE27 | IC5.B7 | 33–34 | 22.447 | 24.554 | |
| A11 | AA26 | IC13.T2 | 42.5–43.5 | 21.638 | 23.881 | R81 |
| A6 | Y22 | IC13.P2 | 42.5–43.5 | 22.363 | 24.406 | R76 |
| A8 | AA22 | IC13.R2 | 42.5–43.5 | 22.363 | 24.406 | R78 |
| BG0 | W24 | IC13.M2 | 42.5–43.5 | 20.878 | 22.944 | R110 |
| CK_N | W26 | IC13.K8 | 42.5–43.5 | 21.278 | 22.669 | R112 |
| CK_P | W25 | IC13.K7 | 42.5–43.5 | 21.278 | 22.669 | R111 |

All six IC13 to IC5 paths allow **16.5–17.5**. Each displacement is (+0.016520, −10.400500). The disc gap is 10.000513 and the 45° route is 10.407343. IC14 pads have radius 0.225 and both memories 0.200, all on F.Cu. No pad-to-die length was present. The disc gap subtracts both radii from Euclidean distance. It bounds continuous planar travel even with arbitrary angles and arcs. The project has no explicit angle constraint. For absolute offsets u ≤ v, the axis and diagonal construction costs v + (√2 − 1)u. It gives an obstacle-free example only. Every path still falls below its minimum with that construction and one full return trip through the board.

## Layer budgets

Height accounting is on. Each rule applies across all twelve signal layers. For a single trip from F.Cu to one layer and back, subtract the following from **both** ends of the window to get the planar range. F.Cu costs zero. In1 through In10 cost 0.292, 0.734, 1.008, 1.450, 1.741, 2.011, 2.302, 2.744, 3.018 and 3.460. B.Cu costs 3.752. For other paths sum the absolute changes in depth, using half these return costs as depths.

The stack has 1.626 dielectric and 0.250 copper. The nominal 1.896 includes two 0.010 masks. Kelvin's KiCad port in `pcb/board_stackup.rs` counts outer copper in full, half the destination inner foil and no mask. The matched-length calculator optimises via spans to contacted layers. A drilled through hole alone does not imply a 1.876 charge.

A short command path using In2 and returning needs 15.766–16.766 planar. Using B.Cu instead needs 12.748–13.748. Four full crossings leave at most 9.996, **0.004513 below even the disc gap**. This narrow exclusion assumes continuous planar travel charged to one rule and four fully counted spans. It is a geometric inequality, not a guarantee about KiCad rounding, overlapping copper, free motion inside intermediate pads or shared items assigned to another rule.

## Where to route

- Join BG0 from IC13.M2 (173.498800, 200.600665) to IC5.M2 (173.515320, 190.200165), then branch to R110 (179.089290, 186.175315). Even allowing free travel inside the resistor pad, the two distances to its centre minus 0.400 and twice its half diagonal √(0.310² + 0.290²) total at least 21.0969. That exceeds 17.5 by 3.5969 before any layer change. This excludes a fully counted series path through the pad. The same lower bounds through R81, R76 and R78 are 10.217, 13.340 and 11.329. None excludes a planar route.
- Keep the clock together between the chips. The bottom pads R112 (172.314770, 186.301255) and R111 (171.385930, 187.310755) can take separate branches. Even a series route through their centres with one bottom return costs only 14.490 and 14.584 respectively in the empty 45° model. Reserve space to add length. Pair widths are 0.115 outer and 0.100 inner, gap 0.1–1 and uncoupled maximum 5 per applicable rule. The 0.800 chip pitch allows a 0.685 outer gap on parallel exits. This proves no coupling percentage.
- Reserve tuning space early for DQ8 from (161.127820, 210.674395) to (164.698800, 199.800665). Even a bottom return on the direct 45° construction needs another 14.895 mm to reach 31. The [earlier tuning run](040-finish-tune.md) cleared the length errors on DQ0, DQ8 and DQ16 among eight selected nets. It did not retain storm's neighbours.

Keep the two command paths distinct at IC13. Check each completed path against its own minimum and maximum. An unfinished branch can still grow. The [path-order proof](040-finish-length-oracle.md) shows why a passing traversal cannot certify shared copper. Prefer a single contact path without shortcuts and remeasure after adding branches. None of these estimates establishes simultaneous escape, clearance, tuning room or a valid routed board.

## Reproduction

On c-1, run `cd ~/finish/vme-bound && (ulimit -v 165000 && python3 verify.py)`. This runs survey.py, checks all 46 pad UUIDs against the stripped input, prints coordinates and distances, and streams the judged board with zstdcat. The base and decompressed storm inputs matched by SHA-256 (a3890732d14e), as did the project (202dbdc998da) and rules (90f428d65948). No router or DRC ran for this analysis.
