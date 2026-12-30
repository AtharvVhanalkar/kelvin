# Guide and box build

Branch 060-guide. The app and CLI call `kelvin_ax::assembly_guide::export`. Its implementation lives in kelvin-plugins so that the script host can call the same generator and keep file writes under its permission and rollback rules.

`kelvin assembly guide FILE -o NEW_FOLDER --units 3 --save-steps` writes A4 PDF, self-contained HTML, parts and wiring CSV. Add `--letter` for US Letter. To revise an instruction, edit its title or text in the assembly, set `edited` to true and keep its id. Generation retains the text, marks changed inputs for review and excludes obsolete instructions from the build sequence. To regenerate an instruction, clear `edited`. A standalone board uses the saved case or repeated `--case PIECE.step` paths. It stays unchanged.

`kelvin assembly package FILE -o NEW.zip` runs wiring, fit and the PCBWay fab preset. [PCBWay’s OEM instructions](https://www.pcbway.com/blog/help_center/How_to_Place_an_OEM_Order_5d91cff0.html), checked 30 December 2026, request PCB fabrication data, BOM and placement files, enclosure files and assembly instructions. The ZIP groups the first two by board and includes case drawings, guide, parts, wiring, order sheet and a SHA-256 manifest. No quote, submission or factory approval.

Access is a raster check of the unobstructed vertical projection at 1024 × 1024, reversed for bottom fasteners. Tool space, flexible leads and subpixel features need hand checks. The wire table gives a minimum pad distance and suggested colours. The order sheet asks for unrecorded cut lengths, material choices and test limits.

First proof on kelvin-g60 used build123d base 94 × 38 × 18 mm and lid 94 × 38 × 2 mm. Relay main and output had 4 and 2 placements, 0 DRC errors, 8 and 12 warnings. StickHub refused packaging on annular ring, silk line width, silk text size and edge clearance. A wire page showed no headers without stock 3D files. Marking all eight pad locations fixed it. All four pairs match bridge.csv and span 14 mm.

Pending final full runs and PDF review. Initial checks passed 11/11 and agent-text. Words failed four unrelated app entries. AX passed 115/117, with stale pcbnew_index.tsv and plugin_raises.tsv on the base too. No tests added.
