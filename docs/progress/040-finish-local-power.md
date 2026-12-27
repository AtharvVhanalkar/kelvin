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
