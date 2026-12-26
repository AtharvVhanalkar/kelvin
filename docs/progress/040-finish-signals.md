# Automatic fast-signal check

The read-only query `board.check_signals` selects names and project classes. Passing `nets` replaces that selection, including an empty list. The result reserves `rules` for the separate KiCad 11 check.

The private engine harness on kelvin-c-3 lives in `/var/tmp/kelvin-040-signals/auto`. The shared home volume had only 415 MB free, so the harness builds without incremental output or debug symbols on the root volume. Pending proof covers the frozen 60 boards, both overrides and a copied demo. No test counts changed.

## First run

At b307894680 the engine returned `UnknownCommand("board.check_signals")`. At a4ce29e699 the same call found the first gap. The 60-board run found 25/30 faults, with one extra warning at worst and none on controls. Five parallel runs were below the initial 3% noise threshold. The existing two-net query measured 64 to 101 mV on the five pairs probed with two auto-selected names. The revised warning level is 1% of the assumed step, or 33 mV for 3.3 V. It checks either polarity. These are screening assumptions, not measured limits of the receivers.

StickHub selected no nets until the check used Kelvin's interface and complementary-name recognisers. CM5 Minima selected 81, including HDMI power and a feedback connection on a sheet named PCIe. The revision checks the leaf name and uses supply and control evidence. CM5 also showed a 1 nm connector segment at (117.725649, 39.324350) on B.Cu. The endpoint tolerance needs to match the segment containment tolerance there.
