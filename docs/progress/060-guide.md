# Guide and box build

Branch 060-guide. The shared picture, fit, wiring and parts functions are stubs at 8905381a47. Next up are step planning, quantity checks, PDF and HTML, checked packages and proof on both fixtures.

[PCBWay's OEM instructions](https://www.pcbway.com/blog/help_center/How_to_Place_an_OEM_Order_5d91cff0.html), checked 30 December 2026, request PCB fabrication data, BOM and placement files, enclosure files and assembly instructions. The package will group these by board and product. No quote, submission or factory approval.

First implementation bc96c2f276. The two commands share assembly_guide::export. Use --units N, --letter, --save-steps and repeated --case paths for a standalone board. STEP fixtures are in ~/tmp/guide-relay and ~/tmp/guide-stick on kelvin-g60. Relay base 94 × 38 × 18 mm, lid 94 × 38 × 2 mm from build123d. Main fab preflight found 20 of 20 holes, 4 placements and 0 DRC errors (8 warnings). Pending access checks, full BOM and fit integration, visual review and gates.
