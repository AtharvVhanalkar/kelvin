# Finish the router, 0.4.0

KiCad found 621 missing connections in the saved run on vme-wren. Of these, 389 touch the main chip and 119 have a length rule that kept them out of the search. The groups overlap by 69, so the first experiment measures how the router gets out from under that chip.

## Starting point

Work on `040-finish` from `0217ecba9e`, local commits only. The brief is `~/kelvin-build/briefs/040-finish-router.md`. Follow the 0.4.0 section of `git show 030-roadmap:docs/plans/2026-12-21-roadmap.md`. No release, push, tag, or merge to main.

On 25 December, kelvin-c-1 had the 21 core board inputs in `~/040/in/A-*`, selected open boards, the prepared cache, earlier runs, the Rust build cache and KiCad 10.0.8. The core boards also come from the reference copies through the arena. On kelvin-c-4, `~/arena` still has the open manifest, judge scripts, the old runs, Java 25, and Freerouting 2.6.0 (jar SHA-256 starts with `a2929fe37767`). Confirmed the sealed manifest exists without opening it. The Mac harness is gone. Rebuild Kelvin and xtask on c-1, keep binaries, logs and runs in `~/finish`, and use the repository's `router-arena` commands. No need to fetch boards or recreate the judge.

`hunt/autoroute-speed` contains three changes. It reuses the last clean polish check, shares the untouched board check between attempts, and runs the guard beside the refill analysis. Its three files have no intervening changes on this branch. Compare the copper and time on finishing boards before keeping them.

## What stayed open

Source on c-4, `~/arena/runs/fb4b44ccee-core-vme/vme/{record.json,router/said.json}`. I grouped KiCad's 621 actual open rows by signal name, class, and endpoint, with length rules first, then pairs, then nets that also name a skipped copper area. Each row appears once.

| Group | Touch IC14 | Other | Total |
| --- | ---: | ---: | ---: |
| Signals outside the next three groups | 252 | 70 | 322 |
| Length rule, never tried | 69 | 50 | 119 |
| Net also has a skipped copper area | 40 | 72 | 112 |
| One side of a signal pair | 28 | 40 | 68 |
| Total | 389 | 232 | 621 |

The 590 failed, 119 untried and 45 skipped jobs in the router report count requests, so their sum overstates the missing connections. The 112 include 39 ground, 18 P3V3 and 16 P1V8 connections. Sharing a net with a copper area does not establish what blocked a connection. The input's 3,745 is a lower bound because KiCad caps its report. The second count was 4,651. Both counts agree on 621 remaining, with zero new errors, zero broken pad groups and six new width warnings. Seven of 42 pairs closed and 2.19% of the length ran together. I inspected `result-faults.png`, `result-L5.png` and `original-L5.png` from that run. The original takes many tracks out of IC14 on layer five where Kelvin left open space.

## Plan and proof

1. Rebuild the starting commit and rerun vme, thor and three controls. Count initial exits, search work, removals and checked connections. Compare using the local hole and clearance rules under the chip with changing how the search reaches distant pads. Keep the design that closes more real connections with no new errors. Measure a bound separately from a search failure.
2. Check pairs on both dense boards. The shipped timed search skips pair planning above 2,500 connections. Compare against the same run without pairs and check 95% side by side. Keep prior copper and check results with the same judge. Compare core and open, then use sealed only for the final exam. Check core counts, elapsed time, and Freerouting on the same inputs.
3. Replay a bent path with the current ribbon tool, including a layer change. Check the saved tracks and undo. The independent jobs cover symbol-authorized pin swaps, trace fences and live stitching, and the four placement actions. Review each change and integrate locally. Require one command, one undo, a real KiCad check and an inspected app image for changes to the interface.
4. Check what shipped for bus lengths and fast signals. Check `040-router-escape-bus` on a memory bus with KiCad 11. Fix the list of 30 planted faults before starting the fast-signal implementation. Record misses and false warnings by board.

## Refuted

| Experiment | Measurement |
| --- | --- |
| Treat the router's reason totals as the count of open board connections | 754 requests for 621 KiCad gaps on vme |

## Next

The baseline build and run on c-1 write `~/finish/logs/build-base` and `~/finish/logs/base`. Compare the measured causes with the result saved on c-4. No new tests or allowance changes.
