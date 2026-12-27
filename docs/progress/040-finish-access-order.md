# Reserve the last joint exit before a pair takes it

On stripped Thor, 13 pads fit a short row pattern that includes U56.22. Three lose every sampled exit when the 144 judged pairs go back on the board. On VME the same pattern finds none. Protect the last option during length routing there.

## Pick the row before routing

Take surface contacts on multi-pad nets in the job without a partner or length rule. Keep axis-aligned standard shapes up to 0.700 mm on each side. Count distinct launch directions with at least one short trace and through hole. For a pad with one direction, look along its transverse axis within 0.550 mm of the centre and 0.035 mm of the row. Require a paired contact on one side and a different ordinary one-direction contact on the other, all on the same face. This uses only pad geometry and the job spec.

Of 2,025 Thor reference and pin keys, 124 have no sampled site and 453 have one direction. Pair copper takes the last site from 69 of those 453. The row filter selects U33.3 and .23, U56.5, .13 and .22, and pins 3 and 8 of U25, U28, U38 and U58. Only U33.23, U56.5 and U56.22 lose all sites. Reserving the shortest option for each of 13 would touch five pairs. Protecting every alternative would touch nine. These counts measure direct collisions with steep-full-t, before any reroute. For comparison, all 453 clouds together touch 61 pairs.

## VME-WREN

Of 2,131 keys, 91 lack a site and 341 have one direction. Only IC30.14, IC30.29, C491.2 and both R391 pins lose all sites to storm's 42 pairs. All 614 screened IC5, IC13 and IC14 contacts retain a site. Of the 38 bare chip contacts from the fill study, only one has a single direction and 31 have four or more.

Overlay length nets as well and 66 of 614 lose all sites, including 24 of the 38. On all foreign copper, 35 of 38 lose all sites. The minimum blocker count is zero for three, one for 25, two for four, three for five and four for one. DQ14 alone blocks a best option at IC13.D1, D2 and E1. IC13.B1 needs at least three nets moved in this sample. Check for an existing connection before charging anyone. Many contacts with no free drill already have a trace.
