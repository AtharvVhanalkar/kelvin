# Placement for 0.4.0

The board palette, CLI and agent share three commands. Verification is in progress on kelvin-c-3. KiCad found no errors or open connections on the connected four-pad example before editing.

- `board.place_pattern` takes parts, pattern and at_mm. Line, circle and grid use pitch_mm, grid also uses columns. Schematic uses the first unit of each reference on one sheet and an optional scale.
- `board.stretch` takes start_mm, end_mm, side_mm and by_mm. Straight edges, trace ends and zone vertices move independently. Other graphics move by their anchor.
- `board.test_points` takes nets and diameter_mm. It lists exposed surface pads and missing nets. It makes no edit. Confirm clearance for the physical probe and assembled parts.

The edit commands refuse locked items and check connections and design errors after refilling copper. Placement follows trace ends at pad centres. Off-centre attachments that would disconnect block the edit.

Remaining proof covers the build, KiCad before and after, undo and board snapshots. No permanent tests added.
