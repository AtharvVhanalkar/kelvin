use kelvin_engine::assembly::{LinkKind, Loaded, PinRef};

use super::Table;

fn endpoint(product: &Loaded, pin: &PinRef) -> Option<(String, [f64; 3])> {
    let (link, board, part) = product.part(&pin.part)?;
    let pad = part.pads.iter().find(|p| p.number == pin.pin)?;
    Some((board.net_name(pad.net).to_owned(), link.world(pad.pos, 0.0)))
}

fn colour(net: &str, index: usize) -> &'static str {
    match net.trim_start_matches('/').to_ascii_uppercase().as_str() {
        "GND" | "0V" | "VSS" => "Black",
        "VCC" | "VDD" | "VBUS" | "VIN" => "Red",
        name if voltage(name).is_some() => "Red",
        _ => ["Blue", "Yellow", "Green", "White", "Orange", "Violet"][index % 6],
    }
}

fn voltage(net: &str) -> Option<f64> {
    let name = net.rsplit('/').next()?.to_ascii_uppercase();
    let (whole, fraction) = name.split_once('V')?;
    if !fraction.bytes().all(|b| b.is_ascii_digit()) { return None }
    let number = if fraction.is_empty() { whole.to_string() } else { format!("{whole}.{fraction}") };
    number.parse::<f64>().ok().filter(|v| v.is_finite() && *v != 0.)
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
                        let mm = (a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2]);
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
            if let Some(v) = voltage(net) {
                rails.push(format!("{id} {net} = {v} V"));
            }
        }
    }
    let mut text = "With power off, check continuity across each listed pair and check for shorts to ground. Confirm the supply voltage, polarity and current limit against the schematic before applying power.".to_string();
    if !rails.is_empty() {
        text.push_str(&format!(" Check these nominal readings against local ground with a meter (from net names): {}.", rails.join(", ")));
    }
    text.push_str(" Stop if the supply reaches its limit or a reading falls outside the approved range. Record the readings and the result of the product test.");
    text
}

pub(super) fn markers(product: &Loaded, links: &[String]) -> Option<kelvin_engine::assembly::Thing> {
    use kelvin_engine::assembly::{Pose, Role, Shape, Thing};
    let places: Vec<_> = product.assembly.links.iter().filter(|link| links.contains(&link.id))
        .flat_map(|link| link.pins.iter().flatten())
        .filter_map(|pin| {
            let (board, pcb, part) = product.part(&pin.part)?;
            let pad = part.pads.iter().find(|pad| pad.number == pin.pin)?;
            let bottom = part.layer == kelvin_engine::pcb::layer::B_CU;
            let height = if bottom { -f64::from(pcb.design.board_thickness)/1e6 - 0.35 } else { 0.05 };
            Some(Pose { at: board.world(pad.pos, height), turn: board.pose.turn })
        }).collect();
    if places.is_empty() { return None }
    let mut id = "guide-pins".to_owned();
    while product.boards.contains_key(&id) || product.assembly.things.iter().any(|t| t.id == id) { id.push('_'); }
    Some(Thing { id, name: "Pin locations".into(), role: Role::Other, shape: Some(Shape::Tube { outer: 1.9, inner: 0.85, length: 0.3 }), places, quantity: None, holes: vec![], grips: vec![], supply: None })
}
