# Signal arrival times and via limits

On kelvin-c-2 the open arena input for zynq7035-hardware is in `~/arena/prepared/6cc44a1ce78237f5364d8d98`. Its independent KiCad check lists 199 length and 85 skew errors. The board before stripping has one length error and no skew errors. The 164 figure in the earlier diagnosis counts missing connections, not distinct rules or signals.

## Which signals must move together

The DDR rules compare all 11 signals in each byte against the slowest member. Each byte includes the two strobe signals. In all eight groups the lowest permitted arrival time exceeds the longest initial delay by more than the allowed spread. As soon as one signal meets its minimum, every untouched member gains a skew finding unless it already had one. A route that meets its own target can therefore fail on pads it never touches.

The table uses picoseconds. The last column names every member that starts without a skew finding. At least those members must move together to bring a byte into range without introducing any new skew finding. That condition alone does not prove a route legal.

| Byte | Lowest minimum | Highest initial delay | Spread allowed | Required members |
| --- | ---: | ---: | ---: | --- |
| PL0 | 258 | 133.85 | 5 | DQ0 |
| PL1 | 253 | 159.58 | 5 | DM1, DQ9 |
| PL2 | 238 | 102.93 | 5 | DQ20 |
| PL3 | 208 | 110.94 | 5 | DQ27 |
| PS0 | 245 | 116.38 | 10 | DQ0, DQ2, DQ5, DQ6 |
| PS1 | 245 | 137.12 | 10 | DQ15, DQ9 |
| PS2 | 250 | 139.39 | 10 | DQ16, DQ17, DQ22, DQ23 |
| PS3 | 250 | 156.40 | 10 | DM3, DQ28, DQ29, DQ30, DQ31 |

The storage rules cap eMMC at two vias and QSPI at four. All 13 named storage signals also have time windows. The input fails the lower bound on each. For instance PS_EMMC_CLK starts at 94.85 ps and must reach 242.49 to 252.49 ps.

## Experiments

The control starts at 42146df09d. Compare admitting via-limited signals during negotiation with adding them after a clean harvest. Also try adding the single-ended signals with time-based skew rules. Keep the judge, board settings and connectivity checks unchanged. Work files are under `/dev/shm/limited` on kelvin-c-2. Run `python3 groups.py` there to repeat the table from the input report.

## Trace of the active rules

The instrumented `net_spec` records the resolved rule on pads, tracks and layer probes. Joining the trace to the 557 KiCad rows from `~/finish/runs/area-rare` reproduces 88 byte-group gaps and 76 pair-specific time gaps. The latter cover 72 signals. Four clock signals each need two connections. A further 120 gaps have distance skew rules, 30 have via caps, two have a distance window, 104 have a delay window alone and 137 have none of these rules. The 104 already enter ordinary search. The mesh excludes skew and via limits through `counted`. Its distance window list skips time-domain lengths.

The original copper shows a pattern across the eight bytes. Every member of byte 0 or 2 uses two vias. Every member of byte 1 or 3 stays on the surface. The extra track beyond the shortest path using 45-degree turns has a median of 3.35 to 7.14 mm including arcs by byte. See `original.png` for the DDR groups in cyan, storage in yellow and the connector pairs in pink. The plot overlays the copper layers.

Use `python3 counts.py run-early`, `python3 coverage.py ~/finish/runs/area-rare` and `python3 lengths.py` to repeat those counts. The scripts use the open input and its reference copper only for measurement.

## What the cap hides

KiCad 10.0.8 lists at most 199 length failures here. It reports open connections separately, with a different limit. The arena already verifies the latter with a second count. Leave both the arena and Kelvin's acceptance checks unchanged.

On scratch copies of the stripped board I restored subsets of the reference copper to test the rules in isolation. The router never sees that copper. These are diagnostic checks only. They use `$KICAD_CLI pcb drc --refill-zones --all-track-errors --format json` with private settings, a private cache and a 100 second timeout on each copy. I compared violation types and item UUIDs to the input. Counts below exclude missing connections.

| Reference copper restored | Length findings listed | Old length findings cleared | Newly visible length findings | New skew findings | New gap findings |
| --- | ---: | ---: | ---: | ---: | ---: |
| PS_DDR_DQ0 alone | 199 | 1 | 1 | 3 | 0 |
| PS0 DQ0, DQ2, DQ5 and DQ6 | 199 | 4 | 4 | 0 | 0 |
| All 11 members of PS0 | 199 | 11 | 11 | 0 | 0 |
| All eight bytes | 199 | 88 | 88 | 0 | 0 |
| All 13 storage signals | 199 | 13 | 13 | 0 | 0 |
| All 199 listed length signals | 163 | 199 | 163 | 0 | 0 |
| All 64 J2 HR signals | 199 | 0 | 0 | 0 | 70 |

PS_DDR_DQ0 at 250.00 ps leaves the untouched DQ2, DQ5 and DQ6 behind by 133.62, 137.67 and 141.18 ps. Those are real new skew failures. The newly visible PL_DDR_CKE_S0 length error is on a signal with no added copper. It already falls short on its pads alone. The next three revealed are PL_DDR_CAS_B_S0, PL_DDR_CAS_B_S1 and PL_DDR_CAS_B_TAP1.

The two disjoint lists establish 362 failing signals. The 163 outside the initial list comprise 18 PL DDR, 49 bank 35 and 48 each from banks 12 and 13. The same-source control added no copper on any of those 362. With the same order and rule matches, clearing one listed length failure would expose another unless every hidden failure also cleared. The arena treats a newly listed item as a finding either way. This explains why solving one small group alone cannot pass the requested gate. The 64 J2 signals are outside the initial list and require a separate pair search.

Run `proof.py`, `proof2.py` and `census.py` on the box for the seven diagnostic checks. `cap.py` and `capped.py` read the stored outputs. The comparison scripts count length findings by signal, independently of the original 499-entry cap on open connections.

## Full arena trials

All c-2 trials use `~/finish/bin/judge2 router-arena --set open --board zynq7035-hardware --limit 900 --cores 4 --jobs 1 --no-pictures`, with `KELVIN_ARENA=$HOME/arena`. The judge freezes each binary, transplants only its copper onto the input, refills with KiCad 10.0.8 and runs an independent connectivity check. The two counts agreed on every result below. Both comparisons matter. The separate c-4 stack-base experiment reached 446. The unmodified source here at 42146df09d reached 465.

| Run | Open of 1,243 | Gain / loss vs 465 by net | New errors / warnings | Wall s | CPU s |
| --- | ---: | ---: | ---: | ---: | ---: |
| c-4 stack-base | 446 | separate experiment | 0 / 0 | 916 | |
| base | 465 | 0 / 0 | 0 / 0 | 913.36 | 2041.84 |
| early | 451 | 28 / 14 | 2 / 0 | 916.78 | 2248.35 |
| late | 461 | 14 / 10 | 1 / 0 | 911.37 | 2110.12 |

Gain and loss compare the number of open connections on each signal with the control. They can miss exchanges within one signal. The separate arena test for splits of existing pad groups returned zero. Locked copper and shapes were intact. A drill footprint check against 3,000 pads found zero overlaps in 567, 623 and 583 vias respectively. The narrowest margin was 0.098074 mm in each.

Early admission during negotiation closed PS_QSPI_IO2 and PS_QSPI_CS0_B, five connections. Two newly listed errors on PL_DDR_CKE_S0 and PL_DDR_CAS_B_S1 replace the two resolved length errors. Neither signal received copper. The late pass held the ordinary routes fixed within a clean harvest. Eight of 13 proposed nets met the via limit. Three survived the congestion check. PS_EMMC_DAT0 was 70.05 ps too short, PS_QSPI_IO1 was 23.17 ps too long and only PS_QSPI_CS0_B survived. Its two new connections exposed the PL_DDR_CKE_S0 finding. Preparing extra nets still changed which ordinary routes survived the overall search. Reject both versions.
