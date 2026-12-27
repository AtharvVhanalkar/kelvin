# VME chip exits

Reserving space before negotiation cost one connection. Starting routes through reserved vias cost ten. I removed both trials. All seven bare pads in IC14 row C stayed bare in every run.

## Public VME results on kelvin-c-3

The control was 3b4d8ea7e7 with elapsed logging. It reached a later checkpoint than the earlier 154-gap production result on c-1. The 137-gap lean experiment used another binary. Compare these trials to the local control.

| Trial | KiCad gaps | Length / other pairs / skipped / ordinary | Ordinary nets open | Bare pads / IC14 | Closed pairs | Together | Added width warnings | Vias | Copper |
| --- | ---: | --- | ---: | --- | ---: | ---: | ---: | ---: | --- |
| Control | 132 | 37 / 24 / 31 / 40 | 36 | 57 / 24 | 30 | 67.045% | 7 | 3,761 | a5f8aef519 |
| Reserve | 133 | 37 / 24 / 31 / 41 | 38 | 61 / 29 | 30 | 67.045% | 9 | 3,739 | 5a1ca011ad |
| Join | 142 | 37 / 23 / 32 / 50 | 44 | 74 / 29 | 31 | 69.157% | 6 | 3,704 | 9b3739d9d0 |

The independent counts matched the three results. The arena reported no new errors, broken joins, missing shapes or lost locked copper. All drills cleared all 6,883 pads, including the two custom shapes. The minimum gaps from drill to pad were 0.100, 0.098277 and 0.098277 mm. The input count was capped. None of the output counts was capped.

| Trial | Pairs ready s | Lengths ready s | Mesh ready s | First negotiation ended s | First pruning ended s | Accepted checkpoints, seconds (open jobs) | Wall / CPU s | Peak MB |
| --- | ---: | ---: | ---: | ---: | ---: | --- | --- | ---: |
| Control | 33.3 | 136.7 | 151.2 | 443.6 | 446.5 | 652.8 (367), 904.6 (185), 1103.4 (160) | 1209.9 / 1962.6 | 6836 |
| Reserve | 35.1 | 153.9 | 168.8 | 440.8 | 442.7 | 679.5 (381), 930.9 (185), 1104.5 (163) | 1209.8 / 1918.8 | 5934 |
| Join | 35.5 | 152.7 | 167.2 | 428.4 | 431.6 | 633.3 (271), 776.0 (193), 948.3 (171) | 1208.5 / 2002.3 | 5808 |

Reserve searched the active lattice within 0.85 mm of each small surface pad on components with at least 100 pads. It excluded length rules, pairs, via counts and pours. After the long pairs and lengths were fixed, the pads with fewer reachable via sites got first choice. The crowd map protected each exit until its net ran. Only real routes went to inspection. Of 274 pads, eight had no choice, seven lost to competing exits and 259 got a site in 0.01 s. Join went further and used the assigned exit as a source on all via layers. In 5.94 s it attached 116 of 138 two-terminal routes through the via. It discarded partial paths. First pruning left 240, 242 and 233 open jobs respectively. The earlier advantage for join disappeared at cleanup.

## Reproduction

Use /tmp/exits040-sh on the Mac. On c-3 set TMPDIR=/dev/shm/pockets, CARGO_TARGET_DIR=/dev/shm/pockets/target and CARGO_INCREMENTAL=0. Run `cargo build --offline --profile perf -p kelvin-cli -p kelvin-app --bin kelvin`. The trial build took 216 s. The unmodified build took 230 s.

From ~/wt/kelvin run `NO_EXITS=1 bash /var/tmp/exits040/run control`, `bash /var/tmp/exits040/run reserve` and `JOIN_EXITS=1 bash /var/tmp/exits040/run join` with fresh run names. The two alternatives ran concurrently on separate four-core sets. The control ran alone. All three used the same trial binary, input 4f177672ee09 and a 1,200 s limit. In /tmp/exits040/NAME/vme read record.json and router/log.txt. In /var/tmp/exits040 run `python3 report control reserve join`. For bare and drill.py set PYTHONDONTWRITEBYTECODE=1 and PYTHONPATH=$HOME/finish/openrx:$HOME/finish/openrx/lib. The bare count checks pad contact with same-net tracks and vias on shared layers, excluding fill. No ordinary net in these results had an arc.

## Next check

After cleanup, search only the missing ordinary connections against the retained routes. Check that the refill keeps the previous pad groups and that the judge accepts the extra copper.

# Last exits on small boards

None of the three changes improved the target boards while preserving the controls. I removed the experimental code. The starting point at 40ae038a7d has six gaps on OpenRX, three on Ocellus and two on Neo. The earlier four-gap OpenRX experiment changed clearances across the board and left five gaps on Neo.

On kelvin-c-4, use `~/finish/exits`. The binaries and build logs are beside each run. From `~/wt/kelvin` run `KELVIN_ARENA=$HOME/arena ~/finish/bin/judge2 router-arena --set open --board openrx,ocellus,neo-81 --cores 2 --jobs 3 --limit 900 --no-pictures --kelvin ~/finish/exits/near --out ~/finish/exits/run-near`. Use `python3 summary.py run-near` and `python3 drills.py run-near` from the evidence directory. The drill check covers standard pad shapes and uses only the anchor rectangle on custom pads.

The slot probe records turns that the existing grid search rejected because another exit was available. It admits at most 1 µm of slack between the expanded obstacles. The second trial keeps a turn when no via is reachable within the pad radius plus one small via diameter. Both keep the existing width, via and obstacle checks.

The third trial uses the existing list of unreachable signals to offer turns after a failed search, even where a straight launch or grid exit exists.

## Refuted

- `run-slot` left seven gaps on OpenRX (71833808c1, 239 s) and two on Ocellus (e24b27cbf4, 148 s). On OpenRX, two newly offered corners appear in the judged board, on +3V3 and RXEN24 A. The latter still has a gap. On Ocellus none of the five extra corners appear in the final copper. U203.26 and U203.35 remain open. The turn changed the search without directly fixing either exit.
- `run-near` left seven on OpenRX (c87b173f86, 316 s) and three on Ocellus (335b0deff2, 139 s). Both trials miss CTRL2 between U6.10 and U8.5. The latter has 0.33 mm between the exposed pad and adjacent pins on its west side, enough for a 0.09 mm trace and two 0.09 mm clearances. The remaining 0.06 mm exceeds the first grid pitch of 0.045 mm, so the narrow-turn finder skips it. A simple westward launch still faces the exposed pad.
- At four cores both trials closed all 208 connections and 18 pairs on CM5 with the starting copper 78bef153c9, 77.14% paired. Both closed all 128 connections and eight pairs on Stickhub but cut paired length from 71.17% to 27.12% (b85ce04e1e and b2881ef915). None of the extra exact-width corners remained on Stickhub. Apple closed 200/200 in both. Both closed Koppar 171/171.
- Neo kept two gaps in each trial. The slot probe (8d6470a848, 671 s) left two VBUS fills separate. The nearby-via trial (c44cc898f9, 540 s) joined them but opened KeyCol5 from U1.53 to SW35.1. Both left +5V open at U8.6. The pad is 0.35 mm wide. Its centre lies 0.325 mm from U8.5 copper. With 0.15 mm clearance, a centred launch can carry at most 0.35 mm of the requested 1 mm. Changing the power width across the board would affect the whole rail.
- The first fourteen runs had zero new KiCad errors, broken joins or lost locked copper. The independent pad check found no drill overlaps within its scope.
- `run-retry` matched the starting counts. OpenRX had six gaps (47b7c0af75, 279 s), Ocellus three (335b0deff2, 116 s) and Neo two (8d6470a848, 538 s). CM5 and Stickhub closed all 18 and eight pairs with 77.14% and 71.17% together. Apple and Koppar closed 200/200 and 171/171. All 21 runs used one input hash per board and had zero new KiCad errors, broken joins, lost shapes or lost locked copper.

## What to check next

On the OpenRX retry, CTRL2 leaves U8.5 west to (112.415, 105) mm, then north to (112.415, 104.485) and west again, all at 0.09 mm. Three +3V3 gaps remain, plus TXEN24 A, RXEN24 A and NSS_A. A local exit can work while neighbouring routes lose space.

The same retry has a 0.20 mm via drill at (104.02, 115.435) inside the copper of TP2.1, a 1.9 × 3.5 mm through-hole pad at (103.84, 117). It clears the existing holes. `ViaBan::of` in `pcb_route_limits.rs` checks hole spacing on every pad but reserves the whole pad only for Smd and Conn. Test a full copper keepout for through-hole pads before accepting this layout. The current work did not change that shared guard.

The box is paused with 2.9 GiB free on /data and 16 KiB free on /. The shared target was already large and remains in place. The runs and prior archives are intact. No permanent tests or allowance changes.
