# VME chip exits

The 137-gap lean run used a separate experimental binary. This comparison starts from 3b4d8ea7e7. The earlier production run on c-1 had 154 gaps, including 53 ordinary gaps, 30 closed pairs at 67.045% together and seven width warnings.

## Experiment in progress

On kelvin-c-3 the stock perf build took 230 s. The trial uses the same code for the control and both alternatives, with elapsed time at pair selection, length routing, mesh setup, negotiation, repair and checkpoint offers. Use the private box-sh copy /tmp/exits040-sh. The build uses CARGO_INCREMENTAL=0, TMPDIR=/dev/shm/pockets and CARGO_TARGET_DIR=/dev/shm/pockets/target with cargo build --offline --profile perf -p kelvin-cli -p kelvin-app --bin kelvin.

The first alternative assigns short routes on the actual grid after fixing the pairs and length rules. It gives pads with fewer reachable via sites the first choice. Only the space each exit takes counts during negotiation. The normal search releases that space as it picks up the net. The second alternative asks the solver to finish two-terminal connections through the assigned via. It joins the two paths only where the new path touches the via on another layer. No provisional copper goes to the judge.

From ~/wt/kelvin on the box, run NO_EXITS=1 bash /var/tmp/exits040/run control, then bash /var/tmp/exits040/run reserve and JOIN_EXITS=1 bash /var/tmp/exits040/run join. Read /tmp/exits040/NAME/vme/record.json and router/log.txt. Compare KiCad gaps and the independent count, pair completion and coupling, new findings, joins, shapes, locked copper and pad drill clearance. Discard losing code.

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
