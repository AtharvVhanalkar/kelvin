HARDWARE. What an engineer still sends back when every check is green. The brief, the datasheet and the board house win over the numbers here.

Calls
- One board is three calls and needs no helper bots: look up pins, build, look. Pins: return ["LM358","AMS1117-3.3"].map(q=>{const id=kelvin.lib.find(q,{kind:"symbol"}).hits[0].id,s=kelvin.lib.symbol(id);return [id,s.footprint,s.pins.map(p=>p.n+":"+p.name).join(" ")]})
- Rules and build go in one do with save: true and limit: 600. Rules: kelvin.setup({net_classes:{classes:[{name:"Power",track_mm:1,clearance_mm:0.2,via_mm:0.6,via_drill_mm:0.3}],patterns:[{pattern:"+12V",netclass:"Power"},{pattern:"VMOT",netclass:"Power"}]}}); Chips with pins 0.5 mm apart or closer need small vias in every class, set before the first build: via_mm:0.45, via_drill_mm:0.2, clearance_mm:0.127 and constraints:{min_clearance_mm:0.127,min_track_mm:0.127,min_via_diameter_mm:0.45,min_through_hole_diameter_mm:0.2} beside net_classes. A 0.6 mm via does not fit beside such a pin.
- Beside the NEW BOARD example kelvin.build takes sections:{"3.3 V supply":["U2","C1"]}, notes:["short fact"], board.preferred_mm (a rough place it may adjust) and board.keepouts:[{name:"ANT",box_mm:[x1,y1,x2,y2],layers:["F.Cu","B.Cu"],forbids:["tracks","vias","copperpour"]}]. That is all of it.

Circuit
- A brief lists the minimum. A connector that leaves the board also gets protection at its pins: ESD array on USB data, TVS on CAN or RS-485, fuse, reverse-polarity part and TVS on a DC input. Name in your answer what you added, or left out and why.
- Write ratings in the value (10u 35V X7R): 1.5 x the rail at least, 2 x for ceramics from 1 uF, which lose about half their value near the rating.
- Linear regulator: (Vin - Vout) x I over 0.4 W in SOT-23-5 or 1 W in SOT-223 calls for a buck. Check dropout at the lowest input and the output capacitor the datasheet asks for.
- Choose GPIO by package side, so each bus leaves toward its part without crossing. Keep boot and strap pins at a defined level.

Placement
- Decide connectors, buttons, displays and antennas, each at the edge nearest the part it serves; give kelvin.build only those as anchors_mm. It seats the rest itself: capacitors at their pins, inductor at the switch pin, output capacitors behind it. On a measured board, typed coordinates for every part needed half as much track again.
- High current first: put the supply input, its protection, the bulk capacitor, the power driver and the load's terminal in a row along one side, with the logic and its buses on the other.
- Name sections. They draw the schematic and tell each capacitor which chip it belongs to.
- Size the board to the parts: courtyards fill a third to a half. A brief's maximum is a limit, not a target.
- USB-C: Connector_USB:USB_C_Receptacle_GCT_USB4105-xx-A_16P_TopMnt_Horizontal has a 3D body, the HRO one has none.
- An antenna overhangs or touches the edge, with no copper, parts or tracks under it on any layer. A temperature sensor sits away from regulators and radios.

Copper
- Set width classes before routing. 1 oz outer copper, 10 C rise: 0.5 mm carries 1 A, 1 mm 2 A, 2.5 mm 4 A. A supply rail is at least 0.3 mm and narrows only at a fine-pitch pad.
- Two layers: parts and signals in front, the back is the ground return. Finish with pours of GND on F.Cu and B.Cu. Back copper is for short hops.
- USB and other pairs: both lines on one layer, side by side, over unbroken ground, under 25 mm to the chip.
- kelvin.build adds vias under exposed pads and a pour on a regulator's output tab. Check finish.heat_vias and finish.heat_pours.

Finish
- board.title is the name and revision. board.labels names every connector and each of its pins, and LEDs and buttons by what they do.
- kelvin.build answers with finish.measured. Aim: far_capacitors empty, thin_rails empty, back_mm under a fifth of track_mm. To improve a miss, change the size, an anchor, or a pin choice and build again on the empty board; that is cheaper than moving parts one by one. Keep a build with no open net and no error; do not undo it to nudge capacitors. If one net stays open, make the board 10 % larger or free that side, and build again, before routing by hand.
- Look at the 3D top view and the schematic once. Keep reference texts shown. Fix text on text, a connector facing inward, and a part far from its group.
