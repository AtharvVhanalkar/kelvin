# Thor after routing, signal layers only

A private Rust probe on kelvin-c-3 raised lead75 from 93.759892% to 93.945768%. It moved one section of CAM2.CSI4_CLK− on In7. The two traces now run together for 26.7661% of their length, up from zero. The planar length difference fell from 2.2142 to 2.0314 mm. The positive leg also had a route at 27.4748%, but that raised the difference to 3.6142 mm.

Neither leg could cross the full distance from the first via to the last on In5 or In7 in the one-leg search. That search used 0.05 mm steps, 5 mm of room around the endpoints and the existing opposite trace as a guide. It leaves open the possibility of moving both legs. In5 carries two power pours. In7 was the only inner layer with no pour.

## Private probe

The inputs on c-3 are in `/tmp/renew040/runs/lead75-full-t/thor`. The scratch directory is `/var/tmp/recover_auto`. The first search (`run.rs`, `log`) tried the 24 worst measured pairs and both leg orders. Only the clock gained more than one point without increasing skew. The single-pair replay (`single`) kept both vias and the original 0.125 mm width.

The independent Python sampler in `/tmp/renew040/recoverthor/score` counted 18,140 segments and 144 pairs. The other 143 scores stayed within 1e-8 of the record. KiCad after refill found zero opens, three existing courtyard errors and 222 warnings. Of 225 findings, 224 matched by severity, type, description and item IDs. The front 0.0561 mm width warning named another neighbour. No dangling trace or via appeared.

## Remaining

Build and run the engine entry point on the unedited copy. Check its output independently before integrating with the mesh.
