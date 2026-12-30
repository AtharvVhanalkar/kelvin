# 060 snap

Old section from recipe.py dimensions: 1.2 mm continuous ring, up to 3 mm deep. The 0.55 mm ridge projects 0.40 mm past the wall at 0.15 mm fit (0.30 at 0.25). Even treating 3 mm as a free beam gives 8% strain at 0.40 mm travel. The ring is restrained on both sides, the ridge is nearer the root, and there is no release window or pad check.

In progress: horizontal straight beams, product measurements, CAD checks. No print.

Straight horizontal hooks, 12 × 1.2 × 3.2 mm, 0.6 mm root, 30° lead and 55° return. Limit and force inputs are design assumptions, not print data. [Bayer, Snap-Fit Joints for Plastics, pp. 12–14](https://cdn.sparkfun.com/assets/home_page_posts/1/4/1/0/Plastic_Snap_fit_design.pdf#page=12) gives PC/ABS 2.5%, 60% for repeated use. Molded uses 1.5%, FDM takes another 60% for 0.9% along layers. [BASF Snap-Fit Design Manual, IV-4](https://productdesignonline.com/wp-content/uploads/2019/08/Snap-Fit-Design-Manual.pdf#page=14) gives dry unfilled PA6 8%, 4% for force calculations. Nylon uses 40% of 4% for 1.6%. Neither guide certifies printed stock. Verify grade, friction and tolerances before manufacture.

On kelvin-s60, STEP solids from ecc83-pp, ecc83-pp_v2, complex_hierarchy and Relay, each FDM, nylon and molded. Independent build123d section vertices measured all 45 noses at 0.45 mm, arms 1.20 mm, stops 0.08 mm. Closed intersection 0 mm³. Manifold on STEP meshes with tips retracted 0.451 mm passed 0.25 mm lifts through separation (206, 206, 23, 17 positions per process). Inspected ~/kelvin-build/060/snap/{studio,section}.png. No print. Relay has six missing models, so part heights are estimates.

Old and new screw recipes on CM5_MINIMA_3, RoyalBlue54L-Feather and pic_programmer gave identical STLs. STEP differed only at the export time. With the exporter clock fixed all 12 files matched. Both versions flag P3 on pic_programmer. A raised-board trial found a false insertion hit from using one plate. Retest per-board insertion and run final checks.
