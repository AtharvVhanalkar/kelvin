# Automatic fast-signal check

The read-only query `board.check_signals` selects names and project classes. Passing `nets` replaces that selection, including an empty list. The result reserves `rules` for the separate KiCad 11 check.

The private engine harness on kelvin-c-3 lives in `/var/tmp/kelvin-040-signals/auto`. The shared home volume had only 415 MB free, so the harness builds without incremental output or debug symbols on the root volume. Pending proof covers the frozen 60 boards, both overrides and a copied demo. No test counts changed.
