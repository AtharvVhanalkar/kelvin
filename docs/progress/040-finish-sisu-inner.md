# Sisu modem recovery

A scratch route closes 395 of 396 connections with 23 new vias in place of the [earlier witness](040-finish-sisu-modem.md)'s 37. Only LS1 remains open. The automatic score is still 394/396. The new result uses the earlier witness's inner trunk and three of its four approaches.

## What blocks the shorter route

The input is the small two-core judged copy for sisu-sse-9 on kelvin-c-2. Its PCB SHA-256 starts with 1978d76ba352796e, identical to the earlier witness input. Work under /tmp/inner040 with PYTHONPATH=lib and OPENBLAS_NUM_THREADS=1. Use the private box-sh environment and a separate project copy for each refill.

At y = 96.1 mm on B.Cu, the 0.3 mm MODEM_V_INT segment at x = 60.687 and the 0.4 mm MODEM_RFCTRL1 via at x = 61.587 leave 0.150 mm between extreme legal track centres. Subtract 0.15 mm clearance and a 0.05 mm trace radius on each side. The two USB centres need 0.22 mm. This second narrow section survives removal of the MODEM_V_INT via at y = 95.8. On the 0.05 mm grid, cutting either section alone disconnects the same 118,186 connector-side and 28,246 device-side through sites. This is a grid result with fixed surrounding copper.

I reserved both exits at each end, then searched in both signal orders, charging 3 mm per layer change. The lowest count across 24 spatially separated combinations was 28 signal vias before checking the inner trunk. At the earlier witness exits a single back trace around (29.45, 79.1) or front trace around (30.5, 85.4) raised the second connector approach from four to 17 vias. The front passage lies between two pads 0.5 mm apart edge to edge. The scan approximates the outline, pads and hole clearances, and omitted the back track restriction under U11. Only the KiCad checks below establish actual clearance.

## Move the backlight between existing vias

The old backlight run starts at (32.337, 83.2) and ends at (25.212, 111.775). Moving it to either In1.Cu or In4.Cu opens a seven-via route from J5.6. The two backlight replacements use 0.15 mm tracks over 31.805 and 31.629 mm. Both keep the original vias. Each copy removes 14 modem vias and adds nine N, twelve P and two ground vias. Both private KiCad refills found zero errors, 199 library warnings, 12 off-centre warnings, four width warnings and one open at LS1. No dangling tracks or vias. The drill scan against 1,089 pads including custom primitives found zero hits among 793 vias and a minimum gap of 0.002461 mm. It excludes drawings.

Run python3 proof.py then bash verify. The inputs are b, orig, replay.py and the unchanged project and rule files. The route rows in lines replace the 21 connector-side P rows of orig with seven. The two PCB hashes start with e3092a46f9ee and f8dfa59f4985. Run python3 ~/finish/limited/drills.py proof on the copies in run-proof. The grid probes are geo.py, probe.py, path.cpp, run.py, scan.py, neck.py and relax.py. Compile path.cpp with g++ -shared -fPIC -O3 path.cpp -o path.so. The later outer-only search adds the U11 back restriction in outer.py.

## Keep the original N trace

A second scratch result also reaches 395/396. This one leaves N in place, adds 12 P vias and needs no ground via. Its PCB hash is f24a6263003ee1c3b36f7aa5f47d155a38659d2438ea13835155b8f3086c6889. KiCad counted the same 215 warnings, zero errors and one missing LS1 connection. The drill check found zero hits across 796 vias and 1,089 pads with the same minimum gap.

I grouped outer tracks into runs between through vias. I removed long runs temporarily, searched on both outer faces with the other modem trace fixed, then restored runs one at a time and searched again. The remaining six runs could move to inner copper between the same vias. On In1.Cu these were MODEM_RESET, SIM_IO, HEADSET_BUTTON and MODEM_RXD. On In4.Cu they were SIM_CLK and BACKLIGHT. A 0.05 mm grid with a 3.5 mm penalty per change supplied the P route. The diagnostic selected runs manually from the reduction output. It does not establish the quality of either signal pair or check reference planes.

Reproduce with python3 strict.py and bash v4 under /tmp/inner040. The earlier six and five attempts missed the U11 restriction on B.Cu and one broke SYS_INT_N. The long attempt had three clearance findings because it used the smaller partner clearance against a different USB net. The short attempt split ground. The corrected strict attempt keeps 0.15 mm from the other USB nets. The engine trial starts from generated copper only and uses the router's existing checks for the proposed transaction.
