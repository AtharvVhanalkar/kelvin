# Finish the router, 0.4.0

Kelvin now swaps two chip pins when the symbol lists both functions and the board can keep its connections. It shows the two program changes, and one undo restores the board and schematic. I caught and fixed a case where a missing saved fill hid a connection from the check.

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

## Measurements on 25 December

Use `~/kelvin-build/box-sh kelvin-c-1 040-finish` to sync and build, then `--peek` for independent runs. The binaries in `~/finish/bin` are frozen. Set `KELVIN_ARENA=$HOME/arena` from `~/wt/kelvin` and run `~/finish/bin/judge router-arena --set core --board vme --limit 1200 --cores 4 --jobs 1 --kelvin ~/finish/bin/base --out ~/finish/runs/NAME`. The logs are in `~/finish/logs`. On c-1, `python3 ~/finish/brief.py base speed` from `~/finish` gives the comparison. The arena orders its boards itself.

| Four cores | Base wall / CPU s | Three speed changes with counters | Open / new errors / broken groups | Copper SHA-256 prefix on both |
| --- | --- | --- | --- | --- |
| pic | 6.4 / 7.5 | 5.1 / 6.8 | 0 / 0 / 0 | 1948740829 |
| stickhub | 20.5 / 32.5 | 21.6 / 33.2 | 0 / 0 / 0 | a463dbb64c |
| cm5 | 236.7 / 390.5 | 262.9 / 447.6 | 0 / 0 / 0 | 78bef153c9 |

The untouched vme input on c-1 has SHA-256 prefix `a3890732d14e`. The first search connects all planned pad groups before resolving 1,938 clashes. Of 354,094,436 positions explored, 273,787,228 (77%) were on just 91 long searches. The first draft's check found 35 drills outside their size rules, 12 clearance errors, one hole separation error, and 61 pair errors. Those are rejected candidates, not errors left on a saved board. Source in `~/finish/logs/where` on c-1.

The first pad of each signal dictated its hole size everywhere. Under IC14, 324 ordinary and 21 paired pins had no free positions among 47,089. A 0.6 mm hole and ring cannot clear four 0.45 mm pads spaced 0.8 mm apart. The available gap is 0.041 mm where 0.1 mm is required. The rule inside the chip and memory areas allows a 0.4 mm ring with a 0.2 mm drill. The first search with size choice by position found 622 legal grid locations in the chip area, 1,899 clashes, 346,347,865 positions explored, no wrong drill size and four clearance errors. This does not establish a limit on the final number of connections.

The other design runs `board.escape` before the mesh on the same input. It placed 1,658 segments and 565 vias, reducing opens by 227 on its own. The wrapper subtracts its time from the search limit. Compare `runs/fixed-exits` and `runs/by-area` with `runs/base`. Counters and experiment switches live only on the box, in `probe` and `probe2`. The separate timed pair experiment on c-4 is `~/finish/runs/pairs`. It planned 48 pieces on vme and 192 on thor. Do not count pieces as completed pairs.

## Hand routing

`board.route_ribbon` already takes the path. On c-1, `python3 ~/finish/ribbon.py base` makes two eight-pad connectors. The path in mm goes through (41,50), (57,34), (78,34) and (94,50), changing layers on the first and last points. Both the CLI and MCP saved 198 segments, eight tracks on each side and 16 vias. KiCad 10.0.8 found 8, 0, 8, 0 opens on the starting, routed, undone and CLI copies, with no errors or warnings. One MCP undo removed all 214 items. Saving the intentionally open copy required accepting the reported eight opens. KiCad 11 RC1 checked the routed copy with zero errors and no opens. Inspected `~/finish/snaps/ribbon-base.png`, the app's route-ribbon-via scene at 1440 by 900 in light mode. The readout shows eight traces. The scene shows the first bank at a small scale. It does not exercise the whole gesture.

KiCad 11 on c-1 uses the official Ubuntu 24.04 package `11.0.0~rc1~ubuntu24.04.1` with the four matching wx packages, all compared with the PPA package SHA-256 values. From a scratch folder with copied input, set `KICAD_CLI=$HOME/finish/oracle11/run-k11` and call `timeout 60 "$KICAD_CLI"`. The container mounts only that folder, uses temporary settings, and runs with no network. The normal box wrapper remains KiCad 10.

## Pin swaps

The [pin checks](040-finish-pins.md) cover a stock STM32 symbol, a valid two-file change, undo and five refused changes including the missing fill. KiCad 10 found no board error and no open connection on each input and output. The small fixture still has its original 12 schematic errors.

## Refuted

| Experiment | Measurement |
| --- | --- |
| Treat the router's reason totals as the count of open board connections | 754 requests for 621 KiCad gaps on vme |
| Give each signal its own combination of local and normal holes | Two extra styles would raise the estimated 16,465,062,462 bytes by 1,004,789,760 past the 16 GiB limit. No mesh started. Stopped the fallback after 167 s. Group candidates by class and check the location instead. |
| Take all three changes from hunt/autoroute-speed on trust | Identical copper on three controls, 57.1 extra CPU seconds on cm5. Retest the first two without the speculative concurrent check or diagnostic output. |
| Check pad attachments only against the stored fill when swapping pins | Deleting the cached polygon, keeping its outline and refilling with KiCad gave zero opens before the swap and one after. The command had saved the broken connection. |

## Next

Compare the dense runs and measure the speed of `bin/reuse`. Replay the app tasks. Placement is extending the coordinate-only stretch to canvas input and checking test points. Fences are adding native 11 areas alongside the 10 representation. No new permanent tests or allowance changes.
