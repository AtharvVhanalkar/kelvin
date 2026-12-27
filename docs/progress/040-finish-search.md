# Mesh search time, 27 December

Base `aed9b8a92c`. On kelvin-c-3, a 100 s sample of the warm router on stripped CM5 with four cores put 5.77% of cycles in forward search, 2.16% in cell lookup, 1.26% in ground cost, 2.26% in distance sweeps and 2.17% in heap removal. The sample includes work outside search. See `/dev/shm/search040/profile/data`.

Compare the same requests in both orders, then compare completed runs with the arena judge. Inputs are scratch copies of the stripped boards from c-1. The proposed change skips forbidden turns in numeric order and uses direct offsets inside a tile.

The box's monotonic clock repeated the same value for 10,000 reads. Discard the individual wall timings in `p1`, `ps` and `sample-vme`. The second probe (`cpu.rs` in scratch only) used Linux thread CPU time. Within each request it ran the original and candidate searches on separate reusable storage and compared the full returned node sequence and expansion count. At 1,000 or more forward expansions it reset the counts and ran them again in reverse order. The two middle timings belong to the candidate. No probe ships.

StickHub, 1,628 such requests and 15,547,158 expansions once through, took 2.739 / 2.424 / 2.296 / 2.594 CPU seconds. Savings across both orders came to 11.5%. The arena returned the same copper SHA-256 as the base, `a463dbb64cd873b6353fe92183f068ee5627b43e31a7c5a6bea9d29b59c55107`. The first paired CM5 run also matched its base, `78bef153c92a9856c54607989244fdd1f865e75dfcda8f109f249e2cade0612e`. Full production comparisons are in progress.

CM5, 2,473 requests and 244,758,120 expansions, took 41.126 / 35.526 / 34.188 / 39.019 CPU seconds, a 13.0% reduction. Both four-core probe runs finished with zero opens, new errors, new warnings, broken pad groups or lost locked copper. These percentages apply to the measured searches only.

I checked the turn mask against the old rule for 41 incoming values at three turn prices. All 123 ordered lists matched. All 57,600 interior moves on 32×64 and 96×64 grids stayed in their tile and matched the full address calculation.
