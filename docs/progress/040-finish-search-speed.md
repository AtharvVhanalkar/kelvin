# VME search time, 27 December

Base `4a959bf44c73fcac7bc40416eff05ba0c4cd65b6`. The [earlier search change](040-finish-search.md) already skips forbidden turns and uses direct offsets within a tile. The two and four core VME runs stop at different checkpoints. Compare the same requests before drawing conclusions about speed.

## Replay on kelvin-c-1

Use `~/kelvin-build/box-sh kelvin-c-1 --peek`. Scratch files live in `/tmp/search-speed040`. The lead applies `sed -i -f /tmp/search-speed040/hook.sed crates/engine/src/core/pcb_route_mesh/search.rs` in a disposable source tree and sets `CAP040=1` on VME. The hook records up to twelve successful requests of at least 50,000 expansions under `/dev/shm/search-speed040`. Each file holds the window and two extra cells on each side for the crowd check, rounded out to tiles. The hook skips requests over 24 MB.

In scratch, `bash build b0` builds the replay with rustc 1.99.1 on CPU 14. It uses the original three modules with the Job import adjusted, the lattice addressing functions and the recorded answers to the landing and via checks. Cancellation stays off. The first replay warms storage. Every replay checks the entire returned path and forward expansion count against the capture. Linux thread CPU time covers only Scratch::find. The callback costs differ from production.

## Experiments

The first scratch hook failed to compile because a macro expanded to statements in expression position. The corrected hook compiled. The first one-way sweep borrowed the sheet twice. Passing the scan direction explicitly fixed it. On CPU 14, `./diff` and `./diff2` each compared every cell with the original on 40,960 generated sheets of widths and heights 1 through 64. Both the one-way horizontal pass and its version with separate edge handling matched.

Pending the VME capture, compare candidates in both orders and check the heap trace before changing production code.
