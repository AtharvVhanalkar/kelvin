use kelvin_engine::assembly::{LinkKind, Loaded, PinRef, Pose, Role, Shape, Thing};

use super::Table;
use kelvin_engine::assembly::wiring::nominal_voltage;

pub(super) fn endpoint(product: &Loaded, pin: &PinRef) -> Option<(String, [f64; 3])> {
    let (link, board, part) = product.part(&pin.part)?;
    let pad = part.pads.iter().find(|p| p.number == pin.pin)?;
    let z = if part.layer == kelvin_engine::pcb::layer::B_CU { -f64::from(board.design.board_thickness) / 1e6 } else { 0. };
    Some((board.net_name(pad.net).to_owned(), link.world(pad.pos, z)))
}

fn colour(net: &str, index: usize) -> &'static str {
    match net.trim_start_matches('/').to_ascii_uppercase().as_str() {
        "GND" | "0V" | "VSS" => "Black",
        "VCC" | "VDD" | "VBUS" | "VIN" => "Red",
        name if nominal_voltage(name) == Some(0.) => "Black",
        name if nominal_voltage(name).is_some() => "Red",
        _ => ["Blue", "Yellow", "Green", "White", "Orange", "Violet"][index % 6],
    }
}

pub(super) fn table(product: &Loaded, units: u32) -> Table {
    let mut table = Table::new(&["Link", "From", "To", "Net", "Colour", "Min. mm", "Each", "Total"]);
    for link in &product.assembly.links {
        for (i, [from, to]) in link.pins.iter().enumerate() {
            let a = endpoint(product, from);
            let b = endpoint(product, to);
            let net = match (&a, &b) {
                (Some((left, _)), Some((right, _))) if left != right => format!("{left} / {right}"),
                (Some((name, _)), Some(_)) if !name.is_empty() => name.clone(),
                _ => "Unchecked".into(),
            };
            let mut row = vec![link.id.clone(), from.to_string(), to.to_string(), net.clone()];
            if link.kind == LinkKind::Wires {
                let length = match (a, b) {
                    (Some((_, a)), Some((_, b))) => {
                        let mm = (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]);
                        format!("{:.1}", (mm * 10.).ceil() / 10.)
                    }
                    _ => "Unchecked".into(),
                };
                row.extend([colour(&net, i).into(), length, "1".into(), units.to_string()]);
            } else {
                row.extend([format!("{:?}", link.kind), String::new(), String::new(), String::new()]);
            }
            table.rows.push(row);
        }
    }
    table
}

pub(super) fn test(product: &Loaded) -> String {
    let mut rails = Vec::new();
    for (id, board) in &product.boards {
        for net in &board.board.nets {
            if let Some(v) = nominal_voltage(net)
                && v != 0.
            {
                let mut probes = board
                    .board
                    .footprints
                    .iter()
                    .filter(|fp| fp.reference().starts_with(['J', 'P']) || fp.reference().starts_with("TP"))
                    .flat_map(|fp| {
                        fp.pads
                            .iter()
                            .filter(|pad| board.board.net_name(pad.net) == net && !pad.number.is_empty())
                            .map(|pad| format!("{id}:{}.{}", fp.reference(), pad.number))
                    })
                    .collect::<Vec<_>>();
                probes.sort();
                probes.dedup();
                let location = if probes.is_empty() { format!("{id} {net}") } else { format!("{} ({net})", probes.join(", ")) };
                rails.push(format!("{location} = {v} V"));
            }
        }
    }
    let mut text = if product.assembly.links.is_empty() {
        "With power off, check the supply rails for shorts to ground.".to_string()
    } else {
        "With power off, check each listed pair. The meter should show continuity. Check the supply rails for shorts to ground.".to_string()
    };
    text.push_str(" Confirm the supply input, voltage, polarity and current limit against the schematic before applying power.");
    if !rails.is_empty() {
        text.push_str(&format!(" Check these nominal readings against local ground with a meter (from net names): {}.", rails.join(", ")));
    }
    text.push_str(" Stop if the supply reaches its limit or a reading falls outside the approved range. Record the readings and the result of the product test.");
    text
}

pub(super) fn mark_pins(view: &mut Loaded, links: &[String], marked: &mut Vec<String>) -> bool {
    let mut first = vec![];
    let mut others = vec![];
    for pin in view.assembly.links.iter().filter(|l| links.contains(&l.id)).flat_map(|l| l.pins.iter().flatten()) {
        let Some((board, pcb, part)) = view.part(&pin.part) else { continue };
        let Some(pad) = part.pads.iter().find(|pad| pad.number == pin.pin) else { continue };
        let bottom = part.layer == kelvin_engine::pcb::layer::B_CU;
        let height = if bottom { -f64::from(pcb.design.board_thickness) / 1e6 - 0.35 } else { 0.05 };
        let poses = if pin.pin == "1" { &mut first } else { &mut others };
        poses.push(Pose { at: board.world(pad.pos, height), turn: board.pose.turn });
    }
    let has_first = !first.is_empty();
    for (places, shape) in [(first, Shape::Block { size: [1.9, 1.9, 0.3] }), (others, Shape::Tube { outer: 1.9, inner: 0.85, length: 0.3 })] {
        if places.is_empty() {
            continue;
        }
        let mut id = "guide-pins".to_owned();
        while view.boards.contains_key(&id) || view.assembly.things.iter().any(|t| t.id == id) {
            id.push('_');
        }
        marked.push(id.clone());
        view.assembly.things.push(Thing {
            id,
            name: "Pin locations".into(),
            role: Role::Other,
            shape: Some(shape),
            places,
            quantity: None,
            holes: vec![],
            grips: vec![],
            supply: None,
        });
    }
    has_first
}

pub(super) fn include_loose_parts(product: &mut Loaded) -> Result<(), String> {
    let a = &mut product.assembly;
    let mut ids: std::collections::BTreeSet<_> =
        a.boards.iter().map(|b| b.id.clone()).chain(a.things.iter().map(|t| t.id.clone())).chain(a.links.iter().map(|l| l.id.clone())).collect();
    for link in &mut a.links {
        if link.thing.is_some() || link.kind == LinkKind::Mate {
            continue;
        }
        let mut id = format!("{}-leads", link.id);
        while !ids.insert(id.clone()) {
            id.push('_');
        }
        let (name, count) = if link.kind == LinkKind::Wires { ("Wire", link.pins.len()) } else { ("Cable", 1) };
        let quantity = u32::try_from(count).map_err(|_| "Reduce the wire count.")?;
        link.thing = Some(id.clone());
        a.things.push(Thing {
            id,
            name: format!("{name} for {}", link.id),
            role: Role::Cable,
            shape: None,
            places: vec![],
            quantity: Some(quantity),
            holes: vec![],
            grips: vec![],
            supply: None,
        });
    }
    Ok(())
}
