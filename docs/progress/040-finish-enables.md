# OpenRX enable signals

The manual trial en9b closes 135/136 while keeping CHIP_EN in place. RXEN24 A remains. The earlier [southern route](040-finish-pockets.md) also needed to move CHIP_EN.

On kelvin-c-3, change to /tmp/pockets, source /tmp/channel040/env and prepend /tmp/rxs to PYTHONPATH. Run `python3 en9`, then `cd etest && bash check en9b`. SHA-256 46a856622c8be758f4f3f1036ab8013d49176aac04408faaef03464592b06302. KiCad refill found zero errors and 92 warnings (86 library, four edge, two courtyard). All 92 drills cleared the 491 pad shapes by at least 7.213 µm. KiCad substituted Noto Sans for Tokyo.

Starting from n134, remove the west branch of MOSI and reconnect its two other vias on In2. Move RST_A to (105.11, 116.30) and reconnect it to the same via on In2 instead of In1. Move BUSY_A into the space RST_A left. TXEN24 takes the space beside the old BUSY_A site and reaches its existing via on In2.

## Rejected trials

- encomb tried all 36 assignments and orders of the three back traces with fixed sites. The shortest paths blocked one another. The bend on BUSY_A has to leave room above it for RST_A.
- en5 put RST_A where the MOSI via used to be. KiCad found a split ground plane after refill.
- en6 moved RST_A south. Ground rejoined but In1 could no longer reach the other end. en7 found no direct path across the back. en8 reached a different RST_A via on In2.
- On n134, removing SCK alone leaves the new NSS_A via across the northern exit. Removing both gives a continuous front path to U4 in enline. This leaves both displaced signals to reconnect.

Next, test a search over chains of generated vias and verify each result after refill.
