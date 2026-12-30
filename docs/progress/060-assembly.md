# 0.6.0: several boards in one product

Started 30 December 2026 on the owner's order, with Astra 6.3 low as the lanes. Integration branch `060-assembly`, from main at 0.3.2 (76b34d2bcc). Nothing is pushed or released.

Read `docs/briefs/060/contract.md` first. One brief and one progress file (`docs/progress/060-<lane>.md`) for each lane.

| Lane | Builds on | State |
| --- | --- | --- |
| wiring | box kelvin-w60 | done, merged; board moves are reported once |
| fit | the PC | running |
| app | the PC | running |
| agents | box kelvin-a60 | running |
| snap | box kelvin-s60 | running |
| guide | box kelvin-g60 | running |

Boxes: 8 cores each, made 30 December about 15:10, deleted by themselves after 24 hours. Copy results first.

Merge order: wiring, fit, snap, agents, guide, app. Then the acceptance test of the contract on the merged branch, a review by someone who did not write the code, the full suites, `mac-check`, and pictures for the owner.
