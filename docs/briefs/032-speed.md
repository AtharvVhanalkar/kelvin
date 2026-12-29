# 032-speed: make Kelvin's Rust as fast as it can be

The owner's order of 2026-12-29: use every technique that works, "the FASTEST possible". Also his: "make sure it should have ZERO disadvantages or bugs whatsoever". Speed that changes an output, costs memory or makes code fragile does not count.

## What the profile says (0.3.0, Apple M4 Pro, 18 jobs)

| Job | 1 thread | 8 threads | 14 threads |
| --- | ---: | ---: | ---: |
| fill and check, vme-wren | 16.8 s | 4.6 s | 4.4 s |
| fill and check, jetson | 8.6 s | 2.3 s | 2.2 s |
| check, vme-wren | 4.1 s | 1.0 s | 0.9 s |
| check, jetson | 2.9 s | 0.66 s | 0.55 s |
| Gerbers, vme-wren | 0.95 s | 0.51 s | 0.50 s |
| STEP, vme-wren | 0.49 s | 0.24 s | 0.23 s |
| ERC, vme-wren | 0.29 s | 0.22 s | 0.21 s |

- Most jobs have one busy thread or none for 40 to 90 % of their wall time. Serial stretches and waits come first.
- Threads that wait in Rayon take 10 to 40 % of the CPU time.
- Hottest functions: `Clipper64::execute_internal` (13 to 14 % of a fill), `VertexSet::is_ear_matching` (16 % on vme-wren), `CrossingChain::new`, `connection_width::narrow_spots` (5 to 8 % of a check), `Lexer::next_tok` (7 to 21 % of the board exports), `ExprBoard::zones_named`, `sexpr::prettify` (serial in a re-save), RTree search.
- Already in: fat LTO, one codegen unit, mimalloc, FxHash in some hot places. Tried, no gain: x86-64-v3. Read `docs/progress/023-speed.md`, `024-speed-checks.md`, `024-speed-wide.md` and `perf-pf-*.md` for your area before you start, so that you repeat no dead end.

## Techniques, in the order that pays

1. Do not do the work: skip, cache per revision, reject early by box, compute on demand, no second parse.
2. Better algorithm or index: sorted lists, grids, packed trees in place of all-pairs scans.
3. Use the cores: split the longest serial stretch, start independent stages together, order big jobs first, choose grain sizes so that no thread waits for one large item.
4. Data layout: smaller hot structs (u32 ids, boxed cold fields), struct of arrays in scan loops, no pointer chasing.
5. Allocation: reuse buffers, `with_capacity` from a known count, borrowed `&str` in place of `String`, no clones of boards, polygons or zones.
6. Hashing: `rustc_hash` maps where a profile shows SipHash. Only where nothing depends on the iteration order.
7. SIMD and byte tricks in scan loops (lexer, number parsing, box tests): stable Rust that LLVM vectorizes, or `std::arch` with run-time detection and a plain fallback that gives the same bits on x86-64 and ARM.
8. Bounds checks and inlining last, only in a loop that the profile names. New `unsafe` needs a proof in the progress file and at least 5 % on a job.

## Rules

- Output is exact. No float operation is reordered, no rounding changes, no order in a file changes. This code ports KiCad: keep the port's names and structure readable.
- Read `AGENTS.md`, sections "Porting rules" and "Code rules". No comments in Rust code. No new dependency without the orchestrator's yes.
- Stay in your paths. Another lane owns the rest.
- One change, one commit. A change stays only if `speed-gate` shows no DIFFERENT output, at least 3 % on a job (wall or cycles), no job slower by more than 2 % and no peak memory up by more than 3 %. Otherwise revert it and write it under "Dropped" with its numbers.
- Never claim a number that you did not measure. Paste the gate's lines.
- No new test unless it meets the bar in `AGENTS.md`, "Verification". Where you replace a function by a faster one, compare old and new on millions of random and real inputs in a temporary test, record the counts, and do not commit the test.
- Commit on your branch with `git -c user.name='Hridya Agrawal' -c user.email='66767013+hridaya423@users.noreply.github.com'`. Do not push, merge, open a PR, or post anywhere. Never use `git stash`.

## Loop

- Builds and tests run on the Windows PC through `~/kelvin-build/pc-sh <lane> '<command>'`; it has three seats that all lanes share, and a busy pool makes the call wait. Never run cargo on this Mac: its disk is nearly full. On the PC, start no window and write nothing in `D:/kelvin/ref`. Stop only what you started, by process id.
- `pc-sh` finds your files through `~/Honey/kelvin-wt/<lane>`. Your first command: `ln -s "$PWD" ~/Honey/kelvin-wt/<lane>`.
- `~/kelvin-build/speed-gate <lane> time <job>` builds and times one job (jobs: gerbers drill svg pdf dxf pos step drc fill resave ipc bom netlist spdf ssvg erc). `quick` compares 40 files and times all jobs: run it before each commit. `full` compares all 731 files: run it once before you hand back. `speed-gate <lane> show '<command>'` looks at outputs that differ. "noisy" means that the old program differs from itself.
- Compare `Gcycles` when the PC is busy; wall time is only good on a quiet PC. Prove a gain in parallel work with wall time, twice.
- Tests before you hand back: `~/kelvin-build/pc-sh <lane> 'cargo test -p kelvin-engine -p kelvin-app --lib -- <your modules>'` and `~/kelvin-build/pc-sh <lane> 'cargo checks'`.
- Do not end your turn while a run is in flight or while ideas are left that could pass the 3 % bar. Start a long run in the background with a log file, work on the next idea, and read the log.
- Keep `docs/progress/032-<lane>.md`: done with numbers, dropped with numbers, next.

## Lanes

| Lane | Owns | First targets |
| --- | --- | --- |
| `032-fill` | `crates/engine/src/pcb/zone_fill/`, `pcb/connectivity/` | The serial 2.8 s of the vme-wren fill: stage overlap, order of the zones, waits; clones of the board and of fills |
| `032-geom` | `crates/engine/src/geom/` | Clipper, triangulation (`is_ear_matching`), `CrossingChain`, RTree, polygon containment |
| `032-check` | `crates/engine/src/pcb/drc/`, `pcb/expr/`, `libeval/` | `narrow_spots`, `test_zones_to_zones`, `zones_named`, provider schedule, hash maps |
| `032-files` | `crates/engine/src/pcb/{lexer.rs,parser*,out*,plot/,export/}`, `sexpr*`, `sch/`, `plot/`, `jobs/`, `crates/ax/src/cli/` | Lexer and number parsing, `prettify` in a re-save, schematic load and ERC, serial start of each export |
| `032-build` | `.github/workflows/`, `tools/release/`, `Cargo.toml` profiles, `crates/cli/src/allocator.rs` | PGO for the three release systems, BOLT on Linux, page size and allocator settings |
