# 0.6.0: several boards in one product

Started 30 December 2026 on the owner's order, with Astra 6.3 low as the lanes. Integration branch `060-assembly`, from main at 0.3.2 (76b34d2bcc). Nothing is pushed or released.

Read `docs/briefs/060/contract.md` first. One brief and one progress file (`docs/progress/060-<lane>.md`) for each lane.

| Lane | Builds on | State |
| --- | --- | --- |
| wiring | box kelvin-w60 | done, merged; board moves are reported once |
| fit | the PC | done, merged |
| app | the PC | running |
| agents | box kelvin-a60 | done, merged |
| snap | box kelvin-s60 | done, merged with locking hooks |
| guide | box kelvin-g60 | done, merged after one review round |

Boxes: 8 cores each, made 30 December about 15:10, deleted by themselves after 24 hours. Copy results first.

Merge order: wiring, fit, snap, agents, guide, app. Then the acceptance test of the contract on the merged branch, a review by someone who did not write the code, the full suites, `mac-check`, and pictures for the owner.

Open before the merge into main:

- `cargo xtask words` fails on main too, with 4 problems: a stale entry for pcm_dialog/mod.rs, and raw errors in pcm_dialog/view.rs:388, checks/library.rs:259 and tools/snap_grid.rs:296.
- For main as well: e1712b4659 (track direction without a board) and the stale line in the undo test of export/fab_check.rs.
- Branch main-fixes (Arnav's five pull requests, the wording fixes and the tests that failed on main) goes into main first, then main into 060-assembly.
