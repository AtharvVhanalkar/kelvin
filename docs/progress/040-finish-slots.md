# Off-grid pad exits

OpenRX still had nine missing connections, including both RXEN24 gaps. The run took 66 seconds longer and added no KiCad errors. I removed the change and kept the evidence on kelvin-c-3.

## Full runs against f3a0507484

Both binaries ran with `router-arena --set open --board NAME --limit 900 --cores 2 --jobs 1 --no-pictures`.

| Board | Base | Candidate | New errors | Wall seconds |
| --- | --- | --- | --- | --- |
| OpenRX | 127/136 | 127/136 | 0 both | 231.70 to 297.74 |
| Falera | 235/235 | 235/235 | 0 both | 80.46 to 82.92 |

Falera had identical copper (SHA-256 c7d4380cc33f4628a7678b988b37d70fe68be7bf2f7dcf38bd374ddf539b79e0). OpenRX copper changed. Both judged KiCad reports still list U6.20 to U7.6 and U7.6 to R12.2. The candidate's judged board contains no vertex at x = 115.985 mm, the sole legal centre line for a 0.090 mm track with 0.090 mm clearance between these pads.

The candidate used opposing obstacle bounds to find a turn on pads without straight stubs. It checked each segment against the router's obstacle shapes. The final board alone cannot tell whether the search generated a legal exit and discarded it. Trace U7.6 through candidate generation, scoring and final acceptance before trying this approach again.

The paused box holds candidate.rs and run-{base,slot}-{openrx,falera} under ~/finish/slots. Each run includes records.jsonl and the board's judged/judged.drc.json. The earlier physical proof remains in ~/finish/openrx/report.md.
