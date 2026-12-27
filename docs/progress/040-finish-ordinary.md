# Ordinary Zynq connections

The two and four core link runs left 463 openings. The earlier four core stack-base run left 446. The category totals in [the repair log](040-finish-limited-repair.md) put the difference at 23 more ordinary gaps and six fewer constrained gaps.

The link-z4 judged board has 3,133 track and via records across 153 nets. Its only generated front copper within 0.7 mm of the reported sliver at (154.11, 98.8637) mm belongs to Net-(U8-FB). Removing this net in the prior diagnostic also reopened three connections. Any repair must preserve those joins.

Next compare geometry and open counts by net on stack-base. Measure openings before and after the mesh removes conflicting paths, then test whether those paths can rejoin around the remaining copper. The existing repair in stubs/repair.rs requires at most four openings and runs outside the intermediate checkpoint.

## Compare the saved boards

On c-2 compare `~/finish/ordinary/stack-base` with `~/finish/runs/link-z4`. For each judged board, group tracks and vias by net, remove UUIDs and compare the remaining fields including start and end order. Just 872 of 3,497 stack and 3,133 link items matched. Only 22 nets had identical geometry. Stack alone had copper on 15 nets and link alone on seven.

KiCad's missing connections grouped by net show 27 losses and 10 gains. Five losses on +1V8_AUX and three on +1V5_DDR_2 coincide with 13 and 54 fewer copper records respectively. PS_B501_MIO16, 23, 26, 29, 32 and 39 lost all 127 records and one join each. The link report lists all six as failed searches. Both runs timed out. Link reported 162 failed and 310 untried, stack 122 and 325. These reports cannot by themselves distinguish an unsuccessful search from a path removed after routing.

## Isolate the sliver

The routes share a point at (153.9281, 98.3382) mm on R23.1. Stack exits to the right, link to the left. On a scratch copy of link-z4, substituting stack's entire feedback net cleared the sliver but introduced two clearance errors and a crossing. Moving only the lower via and its two incident endpoints from (153.4295, 98.8368) to (153.55415, 98.71215) mm cleared only the sliver. The 700 remaining findings matched by severity, type and item IDs. All 463 openings remained on the same nets. The minimum pad to drill gap fell to 0.06218 mm, less than the 0.1 mm ring, so the via ring overlaps a pad.

Extending the same via by one grid step along its inner track to (153.4295, 98.96145) mm clears just the sliver with all 463 openings and the original 0.098522 mm minimum drill margin across 568 drills and 3,000 pads. The extension adds a short vertical front segment. Two changes to the front track alone left the warning. Moving the via west introduced shorts. These are isolated KiCad experiments on scratch copies with the original settings and rules. See `~/finish/ordinary/analysis/variations.py`, `variations.log` and `south.tar.zst` on c-2.
