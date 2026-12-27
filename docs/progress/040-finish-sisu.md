# Sisu through holes

The historical board still has eight gaps after an independent refill. Five are USB connections. Each has a possible detour in a simplified model of the whole board.

## Reproduce on kelvin-c-4

Use the prepared checkout at 869e8f5c9d and a private copy of box-sh with only its worktree line changed. The working directory on the box is ~/wt/kelvin. Scratch files live in /var/tmp/sisu040. The lead supplied /var/tmp/kelvin-040-sisu-evidence as read-only input.

```sh
d=/var/tmp/sisu040
cargo build --profile perf -p kelvin-cli -p kelvin-app --bin kelvin
cp ~/target/perf/kelvin "$d/base"
KELVIN_ARENA=$HOME/arena ~/finish/bin/judge2 router-arena --set open --board sisu-sse-9 --cores 2 --limit 900 --no-pictures --kelvin "$d/base" --out "$d/base-open"
cd "$d"
bash verify base
```

The 253 s build succeeded. The short name sisu failed selection. A duplicate launch failed copying the running judge, so use the records and the individual board log. Fresh run in progress. Restore the inactive debug cache from /dev/shm/sisu-cache to ~/target/debug/incremental before pausing.

## Historical comparison

On a scratch copy with the original board.kicad_pro and board.kicad_dru, `bash verify old` ran `timeout 120 "$KICAD_CLI" pcb drc --refill-zones --format json -o full.json judged.kicad_pcb`. KiCad reported zero errors, eight gaps, 199 library warnings and 11 tracks off via centres. The separate drills.py check found zero overlapping holes across 735 vias and 1,089 pads. The expanded check includes the 17 custom rings, six custom polygon pads and eight exposed copper rectangles. One GND drill at (60.237, 94.975) crosses a GND rectangle. That rectangle is a drawing, separate from the 1,089 pads. The trial excludes new vias on exposed drawings. The project defines microvia size limits but gives no explicit fabrication approval. The earlier five-gap copy used microvias.

The front contact LS1.1 has radius 1 mm. The opposing ring starts at 1.2 mm. A through drill of radius 0.075 needs a centre at least 1.075 mm from the centre of the contact and at most 0.925 mm from it to clear the ring by 0.2 mm. A front track would have to cross the ring.

With PYTHONDONTWRITEBYTECODE=1 and PYTHONPATH=/var/tmp/kelvin-040-sisu-evidence, run `python3 outline.py judged/judged.kicad_pcb` and `python3 limit.py proof-old/geometry`. The outline covers 4,710.48 mm². The model clips each outer layer to the outline inset by 0.349 mm. It subtracts foreign copper expanded by 0.05 mm plus 0.15 mm clearance (0.10 against USB), and permits a layer change where both regions overlap a point 0.275 mm from all foreign copper. Buffers round down by 0.0002 mm. It ignores keepouts, movable pours, self collisions and same-net drill exclusions. It measures individual connections on fixed copper.

| Endpoints | Fewest layer changes in model | With y restricted to 60 to 156 mm |
| --- | ---: | ---: |
| U7.66 and R24.2 | 10 | 10 |
| J5.2 and U6.1 | 1 | 11 |
| J5.3 and U6.3 | 1 | 11 |
| J5.5 and U14.1 | 4 | 8 |
| J5.6 and U14.3 | 4 | 8 |

The first three have no outer path between y = 60 and 105 mm in this model. Expanding to y = 50 to 115 mm restores all three. The table gives conditional limits only. It does not establish a legal simultaneous route.

## Experiments

The first strict field search used the minimum through hole and annular ring, then checked every segment and hole against the routing tool. It searched both directions, restricting differential pairs to the outer layers. On the historical copy, `taskset -c 2,3 timeout 360 ./trial2 pcb autoroute pilot-trial2/judged.kicad_pcb -o pilot-trial2/routed.kicad_pcb --json --force --max-seconds 330` took 214 s. The normal search had already closed I2S before the new pass ran. Both modem paths reached the final check in each direction and failed it. The three RP paths and LS1 had no strict grid path. The drawing was skipped because the pass excluded nets marked protect. The plan uses protect to hold existing copper in place and skip to exclude a net. The next experiment only adds copper and checks both the keep regions and skip.
