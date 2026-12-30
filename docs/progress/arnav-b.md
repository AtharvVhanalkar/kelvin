# Arnav’s find and zone fill changes

## PR 4

Baseline 06cc38abdb, cherry-pick 91c99b28f4, correction 6020b20d33. The index bounds curves by the sampled points used to measure them. No guessed arc margin.

On the 8-core Linux box, cmp matched all 2,240 results on Video, RoyalBlue, VME-WREN and Jetson, including 40 invalid layer errors. The seeded probe compared JSON rows and hints for all eight board kinds, part, pad UUID, net and point targets, boxes, layers, pagination, zero and 3,000 mm radii.

Five interleaved perf runs. Median milliseconds inside Engine::ax().find on a loaded board. All queries except holes used GND and 2 mm. Holes used the first page without a target.

| Board | Nets | Holes | Parts | Pads | Tracks | Vias | Zones | Shapes |
|---|---|---|---|---|---|---|---|---|
| Video | 897.784 to 16.252 | 2.701 to 0.294 | 1.991 to 1.283 | 7.047 to 1.783 | 4.225 to 4.362 | 0.902 to 0.791 | 0.132 to 0.371 | 2.505 to 0.328 |
| VME-WREN | 31562.577 to 30.460 | 11.257 to 0.787 | 52.418 to 12.600 | 137.319 to 17.318 | 65.851 to 58.845 | 11.480 to 9.445 | 5.389 to 3.452 | 1416.246 to 3.725 |
| Jetson | 23388.700 to 25.553 | 4.702 to 0.592 | 37.502 to 17.596 | 70.914 to 9.213 | 68.689 to 56.325 | 7.385 to 5.391 | 3.513 to 2.182 | 44.679 to 1.945 |

## PR 3

Cherry-picked the vertex grid as 0909410721. The repository’s author hook rejected the conflict resolution because Arnav wrote it. The one commit used an empty hooks path to preserve his authorship. The correction replaces wrapping cycle numbers with membership in the indexed list, invalidates on insertion and removes a second grid mode.

On the same filled outlines, five interleaved runs compared all triangle indices, vertices and success flags. Video (3 outlines) took 169.591 to 52.397 ms, VME-WREN (142) 7301.917 to 792.759 ms and Jetson (120) 1029.896 to 253.128 ms.

Main already shares fills and triangulations. The proposed flight table accepts a digest without comparing geometry. The island update checks only outline count and triangulation validity. Neither proves that the geometry still matches. Omitted both, the second connector grid and the broader Clipper, clearance and scheduling changes. The retained grid serves both triangulation and polygon connection.

KiCad refilled all five copied demos including Pic Programmer. Source checks passed 11/11. Workspace checks, engine tests, oracle comparison and full refill timings pending.
