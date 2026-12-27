# Sisu ground joins

The previous automatic run left one modem line and LS1 open. The log in /tmp/inner040/arena2/sisu-sse-9/router on kelvin-c-2 shows that both modem lines were still open at the end of the pocket pass. A later pass connected N.

## Replay

I replayed the pass against router/board.kicad_pcb with the copper from router/routed.kicad_pcb grouped by net. I removed the two modem lines and kept the separate PHY pair. The replay approximates the log. Only the arena run can prove the result with the original order and grouping.

In the first probe I also removed the PHY pair. Moving every chain between two vias broke SYS_INT_N and a keypad row. A chain can touch a pad or another trace between its endpoints. Filtering those chains out using the connectivity graph kept both signals connected.

The second probe restored the original runs where the new pair fit. P first displaced 23 runs, N first displaced 19. Both split ground at (42.08796, 102.4) mm. One through via at (42.08796, 101.9) mm joined the overlapping ground areas. The next refill found no lost pad joins. KiCad checked the N-first copy in /tmp/ground040/second.kicad_pcb and found only LS1 open, but a CHR_STAT1 via at (52.662, 117.625) mm had both traces on In1.Cu. Kelvin rejected the copy.

The third probe excluded inner layers that already carry a trace at either end of the moved run. Kelvin accepted the P-first transaction in 6.405 s for the whole replay. P used two vias and 71.760 mm of track. N used four vias and 87.631 mm. A single ground via restored the split. The private KiCad refill found zero errors, 199 library warnings, 12 off-centre warnings and four width warnings. Only LS1 was open. All 777 drills cleared 1,089 pads by at least 0.002461 mm. The PCB SHA-256 starts with 29a965c186b8.

The replay source is in /tmp/ground040 on kelvin-c-2. To repeat it in a scratch copy, substitute probe.rs for pcb_route_auto.rs and debug.rs for pocket/inner.rs. Build the perf binary, copy board.kicad_pcb, board.kicad_dru and board.kicad_pro to a fresh directory and run with PROBE=1. The probe writes /tmp/ground040/candidate.kicad_pcb and exits without saving its input. The arena binary omits the probe.

```sh
export TMPDIR=/tmp CARGO_INCREMENTAL=1 CARGO_TARGET_DIR=/dev/shm/limited/target
cargo build --offline --profile perf -p kelvin-cli -p kelvin-app --bin kelvin
PROBE=1 timeout 140 "$CARGO_TARGET_DIR/perf/kelvin" pcb autoroute board.kicad_pcb -o out.kicad_pcb --json --force
```
