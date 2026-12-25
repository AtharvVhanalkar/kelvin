# Trace fences and live stitching

Kelvin placed 21 ground vias beside a 20 mm signal trace. A crossing on net V blocked the twenty-second position at (12, 6) mm. KiCad 10.0.8 reported zero errors and zero open connections before and after.

On kelvin-c-2, ~/fence-proof/a.kicad_pcb is the input and b.kicad_pcb the saved result. The CLI used pcb stitch with --net GND --along trace --trace dddddddd-0000-4000-8000-000000000003 --offset 1. The board has two ground layers and no pads. Kelvin counted 4 violations before and after including warnings. The single undo restored the original board text.

The first edit comparison failed at edit 3. The refill merge copies vias by slot, replacing stable IDs with random ones after a move. Refill from the committed track order instead. Rerun 100 edits from seed 404 after reopening b, alternating signal and crossing movement against fresh a.

KiCad 11 RC1 pcbnew/generators/pcb_via_stitch.cpp specifies a generated object of type via_stitch. Adding that object with 21 members to b, keeping version 20260206, made KiCad 10.0.8 refuse native.kicad_pcb with “Cannot create generated object of type 'via_stitch'”. Kelvin therefore keeps ordinary vias and a board property on version 10 files. A native version 11 representation requires a separate version 11 file. No KiCad 11 CLI was installed on c-2. Its ~/k11 is an ELF file, docker images listed no images, and the only kicad-cli under the home directory reported 10.0.8.

After the refill fix, 100/100 edits matched a fresh run, with 20, 21 or 22 vias. The box-only example opened the saved CLI file, moved SIG vertically and V horizontally in alternating steps and compared sorted via positions with a fresh run after every step. The LCG used seed 404, multiplier 1664525, increment 1013904223 and wrapping u32 arithmetic. The next absolute offset was ((seed >> 16) % 41 - 20) × 0.1 mm. Undo after the first move restored the previous rendered board text. No permanent test or allowance change.

Inspected ~/fence-proof/fence.png and fence2.png from plugin-fence-preview. At time zero the overlay used the initial camera, above the board. At 0.6 s the 11 lower and 10 upper via circles aligned with SIG and the open red circle marked the end of V. The panel showed 21 places with room and one blocked. Scripted selection and plugin execution do not cover pointer input.

Scope limits: one straight segment per fence. The area, edge and zone modes take follow=true. Trace defaults to following. Kelvin saves a Kelvin.Stitch.<uuid> property with the recipe and recognises its free, unlocked vias by a generated ID based on the property and position. External editors that remove board properties detach the recipe. A missing target or missing two-layer pour can refuse a refresh. Multiple overlapping recipes, manual via edits and net renames have no proof. No native KiCad 11 area import, update or export.
