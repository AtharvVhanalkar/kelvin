# Local power contacts on OpenRX

## Baseline

On kelvin-c-3, /tmp/lp040/build built b8d184355b and ran the open arena with two jobs, two cores per board, balanced routing and a 900 s limit. The arena and a separate KiCad 10.0.8 refill agreed. Run `bash verify before/openrx before/falera` inside /tmp/lp040. Each check uses a separate copy.

- OpenRX joined 130/136 in 242.82 s. Copper 34893a66d2, 88 vias, zero errors, 92 warnings. The closest drill was 0.073698 mm from a pad. Three +3V3 gaps, TXEN24 A, RXEN24 A and NSS_A remained.
- Falera joined 235/235 in 77.82 s. Copper c7d4380cc3, 155 vias, zero errors, 143 warnings. The closest drill was 0.075532 mm from a pad.
- Neither board lost a shape, locked copper or an input join. Neither added an error or warning. Full check and connectivity readback ran on both.

## Geometry probes on copies of the same copper

The free area reported after removing MISO is the same 0.01936 mm² for all three pads. It contains the MISO via joining front, back and In4.Cu. C5.1 already reaches R3.1 and U1.11. U3.15 reaches C11.1 and a via. R12.1 and C16.1 each stand alone.

- Removing the crossing ground segment between C5.2 and C16.2 left six gaps. A diagonal from C5.1 to C16.1 then left five with zero errors and 92 warnings at 0.09 and 0.15 mm. At 0.30 mm it violated clearance to both ground pads. See probe.py and diag*.
- Eight approaches from R3.1 to a via near (103.98, 109.1) mm traded one power gap for an isolated ground area containing C5.2 and C16.2. Five added a narrow connection warning. See rail and rail*/check.json.

These probes changed saved copies by hand. The automatic repair must pass the full board checks separately.

## Three power gaps closed on a saved copy

The group at R3.1 reaches a narrow opening north of it. The via interrupts a strip of ground on B.Cu between the hole and two parallel tracks. Shifting both whole tracks caused seven to nine errors. Bending only the nearby sections of CTRL1 and CTRL2 by 0.225 mm preserved the ground strip, both signals and their 0.09 mm widths. Placing the via one grid step farther south added a narrow copper warning.

On c-3, jog.py and combine made alljog0.225_0. This copy includes the ground crossing change, the rail via with a diagonal then a straight track from R3.1, and the R12.1 via clear of the lettering. KiCad refilled it and counted three gaps, zero errors and 92 warnings. All 90 drills cleared all 491 pad shapes by at least 0.073698 mm. MISO did not move. This is a geometry result only. TXEN24 A, RXEN24 A and NSS_A still need routes.

## First automatic repair

The local via search closed R12.1. The independent arena and KiCad refill agreed on 131/136, zero errors, 92 warnings and 89 drills clear of the pads. Falera kept 235/235, identical copper, zero errors and 143 warnings. No new warnings, input joins broken, shapes lost or locked copper lost on either board. OpenRX took 327.10 s and Falera 84.92 s during the next build. See first-check.log. The next trial tests the crossing ground segment. The first version repeats a refill for each failed pair.

## Second automatic repair

The crossing search closed C5.1 to C16.1. In /tmp/lp040/second, the arena and KiCad both report 132/136 in 297.41 s, copper 41b0fcf23c, zero errors, 92 warnings and all 89 drills clear of the pads. No broken input joins, lost shapes, lost locked copper or new warnings. A saved copper diff shows a single ground segment removed, a 0.09 mm diagonal added and the R12.1 connection at the full 0.300387 mm preferred width. The scratch binary printed candidates to stderr. No diagnostics ship.

The remaining power gap separates the C5 group from U3.15. The third trial tests the short bend around a via in the geometry proof. It caches the last successful refill and checks minimum copper connection width.
