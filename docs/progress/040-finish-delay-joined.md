# Timing on the accepted Zynq board

The first combined build saved different copper on two and four cores. Neither result included a timed path. The multilayer version is in the arena now.

## Combined control

On kelvin-c-4, `5056f82ac3` built binary `e564f8c23145`. Both Zynq runs reached the 900 s limit and both independent counts agreed with KiCad. The input had 1,243 gaps. Neither run introduced an error, broke a pad group or lost a shape or locked item. The two-core result retained the sliver and the four-core result removed it.

| Cores | Gaps | Wall s | CPU s | Copper SHA-256 prefix | Judged file SHA-256 prefix |
| --- | ---: | ---: | ---: | --- | --- |
| 2 | 463 | 923.83 | 1,435.27 | 614accbad662 | 4ef276195e38 |
| 4 | 451 | 913.19 | 2,000.33 | 2b4095d9cb63 | 5a9b0a144388 |

The four-core file matches the earlier [ordinary result](040-finish-ordinary.md) byte for byte. The two-core file matches the [463-open control](040-finish-detours.md). The intact report and the check with those first reported nets renamed together gave the same 360 length findings and measurements on both. Run `python3 -B verify_join.py joined2 joined4` in `/tmp/detour040`.

In the new version a large board with more than half its search time left defers detours on the early mesh until the normal harvest threshold. The first timed pass competes with the ordinary repair for that time. The original run's logs do not give an exact duration for either pass.

## Fixed board experiment

On a scratch copy of the older 463-open result, KiCad 10.0.8 and Kelvin both counted 440 gaps. Of the 23 new joins, 17 stay on one layer and six use a through via. No net gained a gap. The non-length findings matched by type, severity and item IDs, including the existing sliver. All 23 measurements fell within their original windows on a diagnostic copy that raised the limits to print the times. Only the intact copy counts for clearance and connectivity.

The probe used the engine library, the layers of the two pads, the project profiles and the clearance evaluator. It did not make a checkpoint. It used 0.4 mm vias with a 0.2 mm drill. The automatic version takes sizes from the mesh, checks drill and pad exclusions, then runs the normal placement, refill, guard and checkpoint checks.

| Through-via signal | Minimum ps | Measured ps | Maximum ps |
| --- | ---: | ---: | ---: |
| PL_DDR_A7_S0 | 407.07 | 407.29 | 407.57 |
| PL_DDR_BA0_S0 | 409.43 | 409.49 | 409.93 |
| PL_DDR_CS_B_S0 | 413.03 | 413.10 | 413.53 |
| PS_DDR_A0_S0 | 440.78 | 440.91 | 441.28 |
| PS_DDR_BA1_S0 | 439.06 | 439.23 | 439.56 |
| PS_DDR_CAS_B_S0 | 451.25 | 451.41 | 451.75 |

The search starts on each pad's own layer. The project calculator supplies the delay for the part of the via the signal traverses. Each search uses its layer's width and delay per millimetre. The paths must meet at a legal drill site within the remaining time window. Single-layer joins go first. A later trace sees all the earlier additions.

## Rejected trials

- Approximating a rectangular pad by half its longer side missed capacitor corners. KiCad flagged three such clearances on two paths. Use the pad's bounding radius for shapes other than circles and ovals.
- Ignoring overlapping contacts on the front admitted nine more candidates. KiCad found 24 solder mask bridges. Keep those obstacles.
- A flat 0.1 mm clearance fit all 30 times and broke 26 clearances, crossed a track and added 14 ground gaps. With the rule evaluator, 31 proposals gave three clearance errors, a crossing and one time below its minimum. Shortening outer-layer runs increased the number of ground gaps from 11 to 19.
- Removing the four implicated proposals left 27 traces and 440 gaps, including four new ground gaps. On each refill the probe found the closest proposed copper to each separated island. Removing three routes and then one more retained 440 gaps with the ground connections intact. The engine repeats the checks after each removal.

On kelvin-c-4 the scratch directory is `/tmp/detour040/join-probe`. The input SHA-256 starts with `4ef276195e38` and the intact trial with `b10ac727b435`. Run `python3 -B report.py island` there for the 23 times. The files `rules.out`, `rules.report`, `rules-ok.out`, `islands.rs` and `island.out` hold the original proposals, findings, screened proposals, refill experiment and survivors. The scripts `drc` and `dopath` use private project copies and the box wrapper.

## Fixed 451-gap board

The same experiment on the exact four-core control above reached **435 gaps** by KiCad and Kelvin. The 25 proposals had two clearance faults and one short delay. The refill separated ground pads. Removing six paths next to those islands left 12 direct joins and four through vias. The 501 non-length findings matched by type, severity and item IDs. No net gained a gap. The 360 length failures fell to 344. Every remaining net and measurement matched. All 16 new measurements were inside their original windows.

On kelvin-c-4 see `/tmp/detour040/via451`. The trial board SHA-256 starts with `20b320742ec7`. Run `python3 -B report.py island`. The checks are `island-trial/out.json` with the original rules, `island-hidden/out.json` with the listed nets renamed and `island-measure/out.json` with limits raised for measurement only. The last two never select paths or decide whether the board passes.
