# 032-build: build speed on GitHub runners

Branch: `tmp-032-build`. Worktree: `/Users/hridyaagrawal/.t3/worktrees/kelvin/t3-6d04f660-f30026a43df59fed`.

## Status (2026-12-29 17:45 UTC)

- PGO release gate: `tools/release/pgo.py` checks a profile before every release build. `tools/release/linux.sh`, `tools/release/macos.sh` and `tools/release/windows.sh` call `pgo.py flags --target <triple>` and stop on a missing, stale or mismatched profile. The same script trains and merges profiles (`pgo.py train`). Tested locally against a dummy profile: missing, stale, wrong rustc and valid cases.
- Experiment workflow: `.github/workflows/build-032.yml`, triggered only by commits on `tmp-032-build` with `[recon]`, `[all]` or `[macalloc]` in the message; `permissions: contents: read`; no signing or secrets. Every build and measurement runs on GitHub-hosted runners, never on the Windows PC. Spawned `kelvin-app` snapshots run headless (`xvfb-run` on Linux) with private `HOME`, `KELVIN_CACHE_DIR`, `KELVIN_KICAD_CONFIG` and `KELVIN_OFFLINE=1`.
- Dependencies: `llvm-bolt`, `lld`, `xvfb`, `mesa-vulkan-drivers`, `libxkbcommon-x11-0`, `libxcb-xkb1` and the build dev packages `libxkbcommon-dev`, `libxkbcommon-x11-dev`, `libxcb-xkb-dev` on Linux; `llvm-tools-preview` for `llvm-profdata`; slow demos fetched with a GitLab sparse checkout of 15 directories.
- 2026-12-29 15:29 UTC: the orchestrator asked for the macOS runners for 0.3.1 release tests and cancelled the allocator-variant run `52548989444`. No new job is started on a macOS runner until the orchestrator writes again. Linux and Windows work from run `52541251530` continues.

## Runs

- Recon (all three runners succeeded): https://github.com/hridaya423/kelvin/actions/runs/52536715968
- Full experiment `[all]`: https://github.com/hridaya423/kelvin/actions/runs/52541251530 — **cancelled** at 17:29 UTC (I tested the run-cancel endpoint to stop the macOS allocator job and it cancelled the whole run; the macOS panic measurement jobs had just started and no measurement ran). Builds and Windows PGO training that had completed are kept as artifacts.
- macOS allocator variants (cancelled by the orchestrator for 0.3.1 release tests): https://github.com/hridaya423/kelvin/actions/runs/52548989444
- Linux/Windows continuation `[linuxwin]` (first attempt cancelled after `import-old` failed: cross-run download needs `github-token`): https://github.com/hridaya423/kelvin/actions/runs/52575861369
- Linux/Windows continuation `[linuxwin]` (running): https://github.com/hridaya423/kelvin/actions/runs/52576064217

## Recon (dev profile, debug 0, all three runners)

| Runner | Dev build | Snapshot | DRC output |
| --- | ---: | --- | --- |
| ubuntu-24.04 x86-64 | 673 s | rc 0, 69,327 byte PNG | Found 58 violations, 0 unconnected |
| macos-15 arm64 | 1117 s | rc 0, 63,781 byte PNG | Found 58 violations, 0 unconnected |
| windows-2025 x86-64 | 1305 s | rc 0, 66,477 byte PNG | Found 58 violations, 0 unconnected |

## Build times and binary sizes so far (plain release, fat LTO, 1 CGU)

| Variant | Platform | Build time | `kelvin` | `kelvin-app` | Notes |
| --- | --- | ---: | ---: | ---: | --- |
| base | linux | 2116 s | 110,335,720 B (110.3 MB) | 170,170,296 B (170.2 MB) | `[all]` job 162559348783 |
| page 2 MB | linux | 1628 s | 110,061,984 B (110.1 MB) | not built | `-Wl,-z,common-page-size=2097152 -Wl,-z,max-page-size=2097152`; kelvin only; job 162559348887 |
| mimalloc without `no_thp` | linux | 1406 s | 110,060,432 B (110.1 MB) | not built | feature `v2` only; kelvin only; job 162559348588 |
| panic=abort | linux | 2001 s | 97,504,776 B (97.5 MB) | 149,364,208 B (149.4 MB) | job 162559348650 |
| panic=abort | macos | 8077 s | 74,089,888 B (74.1 MB) | 114,600,768 B (114.6 MB) | job 162559348648; 134.6 min for two fat-LTO binaries |
| base | windows | 3618 s | 112,879,104 B (112.9 MB) | 178,579,968 B (178.6 MB) | job 162559349178 |
| panic=abort | windows | 3525 s | 80,253,440 B (80.3 MB) | 120,400,384 B (120.4 MB) | job 162559348674 |

- base macOS: 10870 s for `kelvin` + `kelvin-app`, 88,132,544 B (88.1 MB) `kelvin` and 136,315,632 B (136.3 MB) `kelvin-app`.

The macOS base build took 10870 s (181 min) for the two fat-LTO binaries. The macOS `panic=abort` build took 8077 s. Windows PGO training (job in run `52541251530`): instrumented build 9967.2 s (166 min), instrumented `kelvin.exe` 203,285,504 B, `kelvin-app.exe` 311,666,176 B; 112/112 CLI training jobs, 3/3 app snapshots, 4749 functions, profile 2,310,280 B. The profile and manifest are committed under `tools/release/pgo/x86_64-pc-windows-msvc.{profdata,json}` (source fingerprint `49761d4e027e4699429466b1ba4c5ca7c5c78d4477bd8b97ccc23e7667343eb1`, rustc 1.101.0, LLVM 23.1.8).

Linux PGO training failed in run `52541251530` when the runner received a shutdown signal (exit code 143) during the instrumented build; it is retried in run `52576064217`. No timing, output-comparison or peak-memory table has completed yet. Every time row in the final table will have peak resident memory beside it.

## Experiment matrix

- PGO: `kelvin` and `kelvin-app` instrumented with `-Cprofile-generate`, trained on 8 demo boards (112 CLI jobs and app snapshots on `pic_programmer`, `video`, `ecc83`), then rebuilt with `-Cprofile-use` on Linux x86-64, macOS ARM and Windows x86-64. Measured boards: `vme-wren`, `jetson-agx-thor-baseboard`, `interf_u`, `openair-max`, `tiny_tapeout`, `stickhub`, `multichannel`.
- BOLT on Linux after PGO: unstripped PGO build with `--emit-relocs`, instrumented with `llvm-bolt`, trained with the same 8 boards, optimized with `-reorder-blocks=ext-tsp -reorder-functions=hfsort -split-functions -split-all-cold -split-eh`.
- Panic strategy: release with `panic = "abort"`, built and measured on all three systems.
- Page size: 2 MB common and max page size on Linux.
- Symbol ordering: GNU ld `--symbol-ordering-file` from `llvm-profdata show --all-function --counts` hot functions, Linux.
- mimalloc: Linux without `no_thp`; settings `MIMALLOC_PURGE_DECOMMITS=0`, `MIMALLOC_EAGER_COMMIT=0`, `MIMALLOC_PURGE_DELAY=0`, `MIMALLOC_ARENA_EAGER_COMMIT=0`, `MIMALLOC_PAGE_RESET=0`.
- macOS allocator question (pending): system allocator against mimalloc v2 default and settings `MIMALLOC_PURGE_DELAY` 0 and 1, `MIMALLOC_ARENA_PURGE_MULT` 0 and 1, `MIMALLOC_PURGE_EXTEND_DELAY=0`, `MIMALLOC_ARENA_RESERVE` 16M and 0, `MIMALLOC_ABANDONED_PAGE_PURGE=1`, `MIMALLOC_EAGER_COMMIT=0`, `MIMALLOC_GENERIC_COLLECT=1000`, and mimalloc v3 default and purge delays 0 and 1. Expected rows: `vme-wren:fill`, `pic_programmer:fill`, `vme-wren:bom`, `vme-wren:gerbers`, `vme-wren:drc`. Kept in the workflow behind the `[macalloc]` condition, not started while the release tests hold the macOS runners.

## Decisions

- Keep `lto = "fat"` and `codegen-units = 1`; PGO is applied through `RUSTFLAGS` from a checked-in profile, never silently skipped.
- The release gate fails when the profile file or manifest is absent, when rustc output differs from training, when the source fingerprint changes, or when the profile hash/bytes do not match the manifest.
- One workflow for the Linux/Windows continuation: `.github/workflows/build-032-continue.yml`, tag `[linuxwin]`, `permissions: contents: read` plus `actions: read` on `import-old` only. It re-imports the binaries and demos artifacts of run `52541251530` with `actions/download-artifact` (`run-id`, `github-token: ${{ github.token }}`) instead of rebuilding them, and it contains no macOS job. The old `.github/workflows/build-032.yml` stays on the branch; its jobs skip unless the message has `[recon]`, `[all]` or `[macalloc]`.
- macOS mimalloc on by default is currently out of 0.3.1: `e3b0ca1dc1` on `031-speed` reverted it after zone fill peaked at 988 to 1,008 MB instead of 748 MB. Note that `e3b0ca1dc1` changes `crates/cli/Cargo.toml` and `crates/cli/src/allocator.rs` but leaves `crates/cli/src/main.rs` compiling `mod allocator` on macOS, which removes the `mimalloc` target dependency on macOS and will fail to compile there; the `main.rs` cfg must exclude macOS as well if the revert is kept.
