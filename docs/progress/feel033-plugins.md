# Plugin installation and recovery

## Installation

The catalog opens on Plugins. A single file or a compatible single plugin goes straight to its setup panel. Trust stays a separate action. Enter in the search field leaves an untrusted plugin disabled. The package list and toolbar stay in place. Versions contains pinning, downloads, repairs and the batch queue. The footer offers Apply and Discard only with pending changes.

Python, Java, wxPython, KiKit, API and platform checks and the local inventory run outside the frame. Cached metadata is independent of the first repository download. A failed update restores the original folders. The two loaders skip withheld packages, including the whole package subtree on an unreadable trust file. A fresh scan publishes actions after environment setup completes. A Python action checks the package path, class and name again on dispatch.

## Reproduction and evidence

The files below live in output/feel-033/implementation in the primary checkout. The Windows binaries were debug builds with a private profile, Direct3D 12 and no network. Ubuntu ran the staged Kelvin launcher with a private filesystem, Vulkan, no network, no system Python and no KiCad. Scripts used the same pinned ZIP contents on both systems.

- Before, pc-install-seed/{trust,ibom-listed,pdf-listed,setup,after-install}-960-d.png showed a clipped version bar, a warning below the fold, and a return to Libraries after Done.
- After, pc-plug3 rendered 50/50 states. I inspected trust-960-d, setup-1440-l, details-960-d, ibom-960-d, pdf-960-d, kikit-960-d, ibom-versions-960-d, ibom-pending-960-d, ibom-removed-960-d, missing-file-960-d, after-trust-960-d and triage-960-d. The version choice and trust controls fit at 960 × 640. Setup and trust scenes supply a missing-wxPython probe. Other headless scenes skip launching external interpreters.
- pc-plug20 rendered 60/60 states across 20 packages on Windows. I inspected plugin-06-960-d, plugin-16-960-d, enable-12-960-d and remove-20-960-d. Across both runs, 466 action and search targets measured at least 24 × 24, stayed inside the dialog and did not overlap each other. SHA-256 and modification times of the example designs stayed unchanged.
- clean-run-4 and clean-run-4b passed 120/120 separate Ubuntu 24.04 launches. Twenty new profiles installed from ZIP, pressed Enter, reopened still held, explicitly trusted, reopened trusted and removed the package. The script read the saved trust and installed lists and counted files. No project file changed and no network call was attempted. I inspected 01-install, 01-trusted, 06-enter and 06-remove. Run `python3 verify_plugins.py pc-plug3 pc-plug20` to reconstruct package-trials.csv and the control and PDF checks.
- Source checks passed 11/11. With the trust write deliberately disabled, pc-pcm-negative2 failed on an empty held list. With it restored, pc-pcm-engine3 passed all six selected engine checks, including a malformed update after a working install.
- In manager-first, Board2Pdf saved its black-and-white profile under the app version. In manager-plot1, the supplied API uses the KiCad version inside Board2Pdf's private plot profile. The board drawing areas went from 24,173 and 108,116 chromatic pixels to zero on both pages. The board stayed byte-identical. I inspected 6-run/{SettingsDialog,sheet-1,sheet-2}.png. This used a real API manager and the archive's own entry point in a private Linux X11 session with dependencies available.

## Remaining checks

A fresh install, permission choice and uninstall do not establish that each plugin can perform its main task. The coverage set in plugins.csv has no verified popularity order. The Windows scenes ran outside the interactive desktop. The Linux package still needs a solution for computers without Python or GUI libraries. The existing action tests and the planned private interpreter are separate checks. The machine did not provide a macOS build or GUI run.

## Plugin changes survive a failed update

The installation list now saves atomically while Kelvin still has the previous folders. Replacing a package that contains plugin code requires trust again. A failed update restores the old trust decision, registration and files and removes new folders. A damaged list or a change from another manager stops a write.

Before the fix, Linux kept `resources/org_example_tool` after a broken upgrade. The first test launch was missing the PCM schema. With the stock schemas the same test failed on the surviving folder in `pcm-txn-red.log`. After the change, Windows `logs/pc-pcm-upgrade4.log` passed 6 out of 6, including the rollback, fresh trust, malformed list and uninstall cases. The local-server test was excluded. The app and the command core use the same write.

The native Ubuntu trial also caught a Linux startup panic before the first frame in `desk-trial-1/first.err`. The missing dependency was libxkbcommon-x11. Loading it from a separate Ubuntu prefix let Kelvin start. The first private Python setup on that desktop succeeded in `desk-python-1/ready.png`. Reopening retained Python and trust in `desk-trust-1/verified.png`. The plugin was absent from `desk-trust-1/listed.png` after trust because its bridge needed kipy. Both fixes still need an end-to-end run with the packaged libraries.
