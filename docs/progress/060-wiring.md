# Assembly wiring

Relay example committed at b3e67562a7. Kelvin wrote and reopened two 40 × 30 mm boards, each with four mounting holes. KiCad 10 DRC found 0 errors and 0 unconnected pads on each. The four socket jumpers follow bridge.csv. Relay is a passive USB breakout with CC resistors.


The hand map and both proposals match all four links. Thirteen isolated changes produced the expected categories and cleared on repair. Five additional differential naming forms, unused pins, the cable table and a three-board 5 V to 3.3 V path passed. StickHub J2 and RoyalBlue54L Feather J5 share 153 ground pins. The first run blamed two Feather outputs already on ground. The check now compares drivers on distinct original nets. The same map passed and moving J2.4 to J2.1 identified +5V against J5.1 GND.

Review facts survive save and reopen. A 3 × 4 mm translation reported 5 mm on H1 and J2. A separate 0.5 mm drill shift and a slot change were identified. Changing width from 40 to 42 mm, thickness from 1.6 to 2 mm, USB_D+ to SDA and adding an overlap produced the expected six changes with the two translations. Removing all tracks and board text produced none. Accepting again cleared the changes.

Product BOM uses fab assembly fields. Relay has 8 rows and 20 pieces per unit. Seven units total 140 pieces, dropping to 126 with one DNP and one omitted resistor. A shared maker number joined two different footprints into a single row of 14. Workspace checks and engine tests remain.
