# Placement for 0.4.0

The board palette, CLI and agent share three commands. KiCad found zero errors and zero open connections before and after all six edits. One undo restored every board item in each case.

- `board.place_pattern` takes parts, pattern and at_mm. Line, circle and grid use pitch_mm, grid also uses columns. Schematic uses the first unit of each reference on one sheet and an optional scale.
- `board.stretch` takes start_mm, end_mm, side_mm and by_mm. Straight edges, trace ends and zone vertices move independently. Other graphics move by their anchor.
- `board.test_points` takes nets and diameter_mm. It lists exposed surface pads and missing nets. It makes no edit. Confirm clearance for the physical probe and assembled parts.

The edit commands refuse locked items and check connections and design errors after refilling copper. Placement follows trace ends at pad centres. Off-centre attachments that would disconnect block the edit.

## Evidence for 99182eb963

On kelvin-c-3, Cargo built kelvin-app, kelvin and a scratch engine example. No permanent tests added. Each edit ran as one apply_batch call followed by save and one undo. The example compared the complete debug representation of all board items. KiCad checked the saved files with pcb drc --severity-error --format json.

- In a copy of the ECC83 project with a four-pad board and three connected traces, R10, R3, R1, R2 became R1, R2, R3, R10 on a line, clockwise circle and two-column grid. Schematic placement used R1 to R3 from the copied schematic at 0.4 scale. A 5 mm stretch moved two parts, two trace ends and the outline.
- On a separate copy of the original ECC83 board, stretching 1 mm to the right of x = 145 mm changed 40 items.
- Test points returned SIG at R1 pad 1 and listed UNKNOWN. At 2 mm minimum, SIG moved to missing. The original ECC83 board reported no suitable surface pad for GND. No changes or undo entry. KiCad returned 0 errors and 0 open connections before and after the read.
- kelvin do previews exercised all three commands through kelvin.apply. A pad moved onto the board edge was refused with memory and disk unchanged.
- Inspected kelvin-app --snap images in ~/place040 on the box. line.png, circle.png, grid.png and schematic.png show the connected paths in the requested arrangements. stretch.png shows the longer middle span. real.png shows the stretched ECC83 board with the outline closed.

The palette interaction, report dialog and separate MCP transport remain unverified. The probe suggestions check pad dimensions and mask layers, not fitted component heights or mask shrinkage. Stretch uses coordinate inputs for the line. No canvas drawing gesture was added. The shared target predates this lane and was left intact. The box had 4.5 GB free before its final pause.
