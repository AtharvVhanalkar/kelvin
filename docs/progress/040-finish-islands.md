# Joining two copper fills

Neo-81 has one gap after the 1 mm +5V repair. KiCad identifies the two ends as PWR_VBUS_IN2 and PWR_VBUS_C18. The c-1 report is in `~/finish/zoneproof/field/judged/judged.drc.json`. The existing planner skips edges between zones. Its short pad drops cannot reach across this gap.

The trial searches the fill for a through via and routes to it from an existing via on the other side. The project minimum drill and annular width set the smallest legal diameter. The normal field search, refill, connectivity and design checks decide whether to keep a path.

## Saved board

On c-2, `/dev/shm/islands-040/base` holds copies of the board, project and rules from `/dev/shm/neck040/field-open/neo-81/judged`. The prior CLI skipped VBUS and added nothing. KiCad 10.0.8 found one gap and zero errors on the input and after that command. The arena judge confirmed 399/400 in `rejudge`.

The first build ran `pcb autoroute judged.kicad_pcb --net VBUS --max-seconds 90 --json` in `first`. It added six 1 mm tracks on In1 and a 0.46 mm via with a 0.20 mm drill. KiCad found zero gaps and zero errors with `pcb drc --refill-zones --all-track-errors --format json --severity-error`. All 6,181 original IDs and all original tracks, arcs and vias remained. The independent pad check found zero drill overlaps across 429 vias and 566 pads, including 104 custom pads.

The first report still listed VBUS as skipped. The next build checks the final refilled board before removing a skip. On a fresh run the planner starts with a pad pair, so the bridge also tries failed routes that leave a gap between fills. Pending the combined run with the two +5V files from bc0e711b4d and four completed controls.

## Combined build

The optimized build used the two `pcb_route_connect` files from bc0e711b4d in the private source copy. All ten source checks passed. Both `combined` (VBUS only, 5.25 s) and `whole` (no filter, 5.13 s) gave the same board as `first` (SHA-256 f829afa5956fff5c5fe06e2710d6efe15a432126bf2b346abc5a5b9ba19baf73). Both reported zero skips, gaps, dangling removals and unjoined routes. KiCad found zero errors and zero gaps. Neither run lost an ID or changed prior copper. The drill check found no overlaps. With `--net VBUS --no-vias` or `--net +5V`, no copper changed and the one gap remained.

The search handles two connected groups on a net and requires an existing via. It samples the opposite fill at 0.1 mm spacing, skips grids over 250,000 sites and tries at most six separated sites for each of the three nearest starting vias. It stops after one successful bridge. These checks establish connectivity and design-rule compliance on the saved copy. They do not establish current capacity.
