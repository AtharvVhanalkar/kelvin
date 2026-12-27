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

The original copper shows a pattern across the eight bytes. Every member of byte 0 or 2 uses two vias. Every member of byte 1 or 3 stays on the surface. The extra track beyond the shortest path using 45-degree turns has a median of 0.66 to 3.86 mm by byte. See `original.png` for the DDR groups in cyan, storage in yellow and the connector pairs in pink. The plot overlays the copper layers. The right edge crops the last column of memory pads.

Use `python3 counts.py run-early`, `python3 coverage.py ~/finish/runs/area-rare` and `python3 lengths.py` to repeat those counts. The scripts use the open input and its reference copper only for measurement.
