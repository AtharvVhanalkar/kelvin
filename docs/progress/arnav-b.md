# Arnav’s find and zone fill changes

## PR 4

Baseline 06cc38abdb, cherry-pick 91c99b28f4. The index now bounds curves by the same sampled points used to measure them. No guessed arc margin.

On the 8-core Linux box, cmp matched all 2,240 results on Video, RoyalBlue, VME-WREN and Jetson, including 40 invalid layer errors. The seeded probe compared JSON rows and hints, with all eight board kinds, part, pad UUID, net and point targets, boxes, layers, pagination, zero and 3,000 mm radii. Five interleaved perf runs on Video gave median 897.784 to 16.252 ms for nets within 2 mm of GND and 2.701 to 0.294 ms for the first page of holes. Zones went from 0.132 to 0.371 ms. Larger-board medians pending.

## PR 3

KiCad refilled all five copied demos including Pic Programmer. Skip the digest-only cache and the island update that checks only the outline count. Measure the independent geometry changes. Workspace checks and engine tests pending.
