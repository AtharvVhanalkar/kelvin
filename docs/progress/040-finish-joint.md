# OpenRX paired exits

The six-net scratch route closes 136/136 from en0. The last verified automatic route is still en3 at 135/136 in 266.42 s. The first engine trial is j1.

## Six nets

On kelvin-c-3 in /tmp/pockets, source /tmp/channel040/env and export PYTHONPATH=.:/tmp/rxs:$PYTHONPATH. Run `python3 joint/near.py`, `python3 joint/proof-near`, then `(cd joint && bash check near136)`. Run `sed 's@en136@near136@g' joint/verify | python3` to compare the warnings, project and board expressions outside segments and vias. Keep enbase and the en0 input under /dev/shm/pockets.

The saved joint/near136 has SHA-256 6a7735389dcd36c457e50be01a2793f5c4ff1fbdc1f282f77ae073bf1a77f997. KiCad refill found zero gaps, zero errors and 92 warnings. All warnings matched en0 by type, description and item IDs. All 94 drills cleared 491 pad shapes by at least 4.271 µm. The project bytes and other board expressions matched. This script picks branches and sites by hand.

RX leaves through a 600 µm gap between U3.16 and U1.8. Its hole centre at (106.775, 113.280) is exactly 300 µm from each pad. TX takes the old reset via site. At the far end RX turns towards (110.300, 104.475), which keeps T2.10 on ground without an extra via.

MISO runs on three layers. Its new via at (106.001, 112.458) touches the front trace and shortens the back trace to 0.511 mm. That releases the old MISO site for MOSI. Reset takes the eastern MOSI site. BUSY runs west to a new site beyond the inductor. This leaves the clock, power, ground and CHIP_EN alone.

## Rejected orders

- joint/west moves CHIP_EN to (102.86, 110.91). The first BUSY site at (105.415, 115.030) isolated C20.1 and U3.13 on the front after refill. The second site at (105.100, 116.245) preserved ground. joint/island finds the isolated group in the saved KiCad refill.
- joint/east136 kept CHIP_EN by moving the three-layer MISO via. It passed with 95 drills but left a 33.142 mm MOSI detour on In1. Routing both enable signals and MOSI before BUSY in joint/small.py shortened that link to 11.645 mm on In2. BUSY took 15.046 mm. joint/near.py then removed the extra ground via.
- Removing only the front crystal trace opened an eastern path, but that path cut off the crystal pad. Moving the northern clock via up 35 µm cleared the front path but violated pad clearance.
