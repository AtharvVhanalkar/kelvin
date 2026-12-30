mod access;
mod manual;
mod plan;
mod wires;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use kelvin_engine::assembly::{self, Assembly, BoardLink, LinkKind, Loaded, Pose, Role, Severity, Shape, Step, Thing, bom};
use kelvin_engine::pcb::board_bbox::board_edges_bbox;
use kelvin_render::model3d::assembly::{Scene, Shot, caches, scene};

use crate::testing::Scratch;

struct Table {
    header: Vec<String>,
    rows: Vec<Vec<String>>,
}

impl Table {
    fn new(header: &[&str]) -> Self {
        Self { header: header.iter().map(|s| s.to_string()).collect(), rows: Vec::new() }
    }

    fn csv(&self) -> Vec<u8> {
        let mut out = String::new();
        for row in std::iter::once(&self.header).chain(&self.rows) {
            let cells = row
                .iter()
                .map(|s| {
                    let prefix = if s.trim_start().starts_with(['=', '+', '-', '@'])
                        && !(s.chars().all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'V'))
                            && assembly::wiring::nominal_voltage(s).is_some())
                    {
                        "'"
                    } else {
                        ""
                    };
                    format!("\"{prefix}{}\"", s.replace('"', "\"\""))
                })
                .collect::<Vec<_>>();
            out.push_str(&cells.join(","));
            out.push_str("\r\n");
        }
        out.into_bytes()
    }
}

struct Section {
    label: String,
    title: String,
    image: Option<Vec<u8>>,
    lines: Vec<String>,
    tables: Vec<Table>,
}

fn open(file: &Path, cases: &[PathBuf]) -> Result<Loaded, String> {
    if !file.extension().is_some_and(|e| e == "kicad_pcb" || e == "kicad_pro") {
        if !cases.is_empty() {
            return Err("Add case pieces to the assembly file.".into());
        }
        return Loaded::open(file).map_err(|e| e.to_string());
    }
    let mut product = Assembly { version: 1, name: file.file_stem().ok_or("Choose a board.")?.to_string_lossy().to_string(), ..Assembly::default() };
    let pose = Pose { at: [0.; 3], turn: [0.; 3] };
    product.boards.push(BoardLink {
        id: "main".into(),
        project: file.with_extension("kicad_pro").file_name().ok_or("Choose a board.")?.to_string_lossy().to_string(),
        origin: [0.; 2],
        pose,
    });
    let folder = file.parent().unwrap_or(Path::new(""));
    let automatic = crate::enclosure::models(folder);
    let pieces = if cases.is_empty() { automatic.as_slice() } else { cases };
    for path in pieces {
        let file = path.canonicalize().map_err(|e| format!("{}: {e}", path.display()))?;
        let id = path.file_stem().ok_or("Choose a STEP file.")?.to_string_lossy().to_string();
        if product.things.iter().any(|t| t.id == id) || id == "main" {
            return Err(format!("Give {id} a unique name."));
        }
        product.things.push(Thing {
            name: id.clone(),
            id,
            role: Role::Case,
            shape: Some(Shape::Step { file: file.to_string_lossy().to_string() }),
            places: vec![pose],
            quantity: None,
            holes: vec![],
            grips: vec![],
            supply: None,
        });
    }
    let mut loaded = Loaded::of(file.parent().unwrap_or(Path::new("")).into(), product);
    if let Some(one) = loaded.boards.get("main") {
        let c = board_edges_bbox(&one.board).centre();
        loaded.assembly.boards[0].origin = [f64::from(c.x) / 1e6, f64::from(c.y) / 1e6];
    }
    Ok(loaded)
}

fn illustrate(product: &Loaded, scene: &Scene, hidden: Vec<String>, marked: Vec<String>) -> Result<Vec<u8>, String> {
    let mut shot = Shot { size: (480, 270), tilt_degrees: 38., turn_degrees: -25., hidden, marked, apart: 0. };
    if !shot.marked.is_empty() {
        let mut best = (0, 0., 0.);
        for (tilt, turn) in [(38., -25.), (12., 0.), (55., 145.), (145., -25.)] {
            shot.tilt_degrees = tilt;
            shot.turn_degrees = turn;
            let rgba = scene.rgba(&product.assembly, &shot)?;
            let count = rgba.chunks_exact(4).filter(|p| access::accent(p)).count();
            if count > best.0 {
                best = (count, tilt, turn);
            }
            if count >= 400 {
                break;
            }
        }
        if best.0 == 0 {
            return Err(format!("Cannot see {}. Check the model and placement.", shot.marked.join(", ")));
        }
        shot.tilt_degrees = best.1;
        shot.turn_degrees = best.2;
    }
    shot.size = (1280, 720);
    scene.picture(&product.assembly, &shot)
}

pub(crate) fn generate(product: &Loaded, units: u32, letter: bool, package: bool) -> Result<(BTreeMap<String, Vec<u8>>, Vec<Step>), String> {
    if units == 0 {
        return Err("Choose at least one unit.".into());
    }
    let stage = Scratch::empty().map_err(|e| e.to_string())?;
    let scratch = stage.path();
    if product.boards.is_empty() || !product.missing.is_empty() {
        return Err(product
            .missing
            .iter()
            .map(|f| f.message.clone())
            .reduce(|a, b| format!("{a}\n{b}"))
            .unwrap_or_else(|| "Add a board first.".into()));
    }
    let mut cache = caches(product);
    let mut issues = crate::assembly::check(product).findings;
    let mut errors = vec![];
    let mut notes = Vec::new();
    issues.sort_by_key(|f| f.severity != Severity::Unchecked);
    let mut missing = BTreeMap::<String, Vec<String>>::new();
    for f in issues {
        if let (Severity::Unchecked, assembly::Kind::ModelMissing, [assembly::Place::Part(part)]) = (f.severity, f.kind, f.places.as_slice()) {
            missing.entry(part.board.clone()).or_default().push(part.reference.clone());
            continue;
        }
        if f.severity == Severity::Error {
            errors.push(f.message.clone());
        }
        notes.push(format!("{:?}: {}", f.severity, f.message));
    }
    for (board, refs) in missing {
        notes.push(format!("Unchecked: {board} lacks 3D models for {}. Confirm fit by hand.", refs.join(", ")));
    }
    let mut files = BTreeMap::new();
    for item in &product.assembly.things {
        if item.shape.is_none() || item.places.is_empty() {
            notes.push(format!("Unchecked: no placed model for {}. Confirm fit by hand.", item.id));
        }
    }
    if package {
        crate::box_build::collect(product, scratch, &mut files, &mut notes, &mut errors)?;
        if !errors.is_empty() {
            return Err(format!("Fix these errors before packing:\n{}", errors.join("\n")));
        }
    }
    let mut complete = product.clone();
    wires::include_loose_parts(&mut complete)?;
    let product = &complete;
    let rows = bom::rows(product, units);
    if rows.is_empty() {
        return Err("No parts found. Check the linked boards.".into());
    }
    let mut numbers = BTreeSet::new();
    let mut conflicts = BTreeSet::new();
    for row in rows.iter().filter(|r| r.role.is_none() && !r.number.is_empty()) {
        if !numbers.insert(&row.number) && conflicts.insert(&row.number) {
            notes.push(format!("Unchecked: {} appears with different values or footprints. Confirm the part number before ordering.", row.number));
        }
    }
    let operations = plan::build(product, units, &rows)?;
    notes.extend(operations.iter().filter_map(|o| o.review.clone()));
    let table = wires::table(product, units);
    let parts = plan::parts(&rows, false);
    files.insert("parts.csv".into(), parts.csv());
    files.insert("wiring.csv".into(), table.csv());
    let mut questions = vec![];
    let missing = rows.iter().filter(|row| row.number.is_empty() || row.note.to_lowercase().contains("guess")).count();
    if missing > 0 {
        questions.push(format!("Confirm the {missing} missing or estimated part numbers in the parts list."));
    }
    if product.assembly.links.iter().any(|l| l.kind == LinkKind::Wires) {
        questions.push(
            "Confirm wire gauge, insulation, colours and cut lengths. The table gives suggested colours and straight pin distances before routing."
                .into(),
        );
    }
    let test = &operations.last().expect("test step").step;
    if !test.edited {
        questions.push("Specify the supply input, current limit, tolerances and expected product response before testing.".into());
    }
    if package {
        let order = format!(
            "{}\nQuantity: {units}\n\n{}\n\nTest\n{}\n\nOpen questions\n{}\n",
            product.assembly.name,
            notes.join("\n"),
            test.text,
            questions.join("\n")
        );
        files.insert("order.txt".into(), order.into_bytes());
    }
    if !errors.is_empty() {
        notes.insert(0, "Do not build until you resolve the errors below.".into());
    }
    notes.extend(questions);
    notes.push("Fit parts from above unless the step says otherwise. The guide checks for obstructions along that path. Check tool clearance and flexible leads by hand.".into());
    notes.push("Coordinates are in mm, right, back and up. Apply turns about X, Y and Z in order. Use the board origin on its top face.".into());
    let quantity = if units == 1 { "1 unit".to_string() } else { format!("{units} units") };
    let mut sections = vec![Section {
        label: format!("Assembly guide   /   {quantity}"),
        title: product.assembly.name.clone(),
        image: None,
        lines: notes,
        tables: vec![],
    }];
    let model = scene(product, &mut cache);
    let mut hidden: BTreeSet<_> = product
        .boards
        .keys()
        .cloned()
        .chain(product.assembly.things.iter().filter(|t| t.shape.is_some() && !t.places.is_empty()).map(|t| t.id.clone()))
        .collect();
    let mut steps = Vec::new();
    let mut number = 0;
    for op in operations {
        if op.removed {
            steps.push(op.step);
            continue;
        }
        number += 1;
        let mut marked = Vec::new();
        let mut added = Vec::new();
        for id in &op.step.shows {
            if hidden.remove(id) {
                added.push(id);
                marked.push(id.clone());
            }
        }
        let mut hidden_now: Vec<_> = hidden.iter().cloned().collect();
        for id in added {
            access::check(&product.assembly, &model, &hidden_now, id)?;
        }
        if !op.links.is_empty() {
            marked.extend(
                product
                    .assembly
                    .links
                    .iter()
                    .filter(|l| op.links.contains(&l.id))
                    .flat_map(|l| l.pins.iter().flatten())
                    .map(|pin| pin.part.to_string())
                    .collect::<BTreeSet<_>>(),
            );
        }
        let mut lines = Vec::new();
        if let Some(note) = op.review {
            lines.push(note);
        }
        lines.push(op.step.text.clone());
        let mut tables = vec![];
        if !op.parts.rows.is_empty() {
            tables.push(op.parts);
        }
        let mut pins = Table { header: table.header.clone(), rows: vec![] };
        pins.rows.extend(table.rows.iter().filter(|row| op.links.contains(&row[0])).cloned());
        if !pins.rows.is_empty() {
            if pins.rows.iter().any(|r| !r[5].is_empty()) {
                lines.push("Minimum length is the straight pin distance. Colours are suggestions.".into());
            }
            tables.push(pins);
        }
        if op.step.shows.is_empty() && op.links.is_empty() {
            hidden_now.extend(product.assembly.things.iter().filter(|t| plan::lid(t)).map(|t| t.id.clone()));
            if !hidden_now.is_empty() {
                lines.push("Lid hidden to show the boards.".into());
            }
        }
        let image = if marked.is_empty() && !op.step.shows.is_empty() {
            lines.push("Unchecked: no placed model for this item.".into());
            None
        } else if !op.links.is_empty() {
            let mut view = product.clone();
            if wires::mark_pins(&mut view, &op.links, &mut marked) {
                lines.push("Square markers show pin 1.".into());
            }
            Some(illustrate(&view, &scene(&view, &mut cache), hidden_now, marked)?)
        } else {
            Some(illustrate(product, &model, hidden_now, marked)?)
        };
        sections.push(Section { label: format!("Step {number:02}"), title: op.step.title.clone(), image, lines, tables });
        steps.push(op.step);
    }
    sections.push(Section {
        label: format!("Parts   /   {quantity}"),
        title: "Complete parts list".into(),
        image: None,
        lines: vec![],
        tables: vec![parts],
    });
    files.insert("guide.pdf".into(), manual::pdf(&product.assembly.name, &sections, scratch, letter)?);
    files.insert("guide.html".into(), manual::html(&product.assembly.name, &sections).into_bytes());
    if package {
        let zip = crate::box_build::pack(files)?;
        files = BTreeMap::from([("box-build.zip".into(), zip)]);
    }
    Ok((files, steps))
}

pub fn export(file: &Path, cases: &[PathBuf], output: &Path, units: u32, package: bool, letter: bool, save_steps: bool) -> Result<Vec<Step>, String> {
    if package && !output.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("zip")) {
        return Err("Choose a .zip output file.".into());
    }
    if save_steps && !file.extension().is_some_and(|e| e == assembly::EXTENSION) {
        return Err("Save steps in a .kelvin-assembly file.".into());
    }
    let mut product = open(file, cases)?;
    let (files, steps) = generate(&product, units, letter, package)?;
    if package {
        crate::box_build::write(output, &files["box-build.zip"])?;
    } else {
        fs::create_dir(output).map_err(|e| format!("Choose a new folder. {}: {e}", output.display()))?;
        for (name, bytes) in files {
            kelvin_engine::atomic_file::write_output(&output.join(name), &bytes).map_err(|e| e.to_string())?;
        }
    }
    if save_steps {
        if assembly::read(file).map_err(|e| e.to_string())? != product.assembly {
            return Err("The assembly changed. Reopen it before saving steps.".into());
        }
        product.assembly.steps.clone_from(&steps);
        assembly::write(file, &product.assembly).map_err(|e| e.to_string())?;
    }
    Ok(steps)
}

pub(crate) fn keep(
    engine: &kelvin_engine::core::Engine,
    state: &mut crate::host::HostState,
    mut made: crate::check::Made,
    op: &str,
) -> Result<serde_json::Value, crate::error::Failure> {
    let mut paths = vec![];
    for (name, data) in made.files {
        let relative = format!("build/{name}");
        let path = crate::outputs::target(engine, op, &relative, name.rsplit('.').next().unwrap_or_default())?;
        if !state.reach.dry {
            state.outputs.write(op, &path, &data)?;
            if name.ends_with(".zip") && fs::read(&path).as_deref().ok() != Some(data.as_slice()) {
                return Err(crate::error::Failure::new(
                    "verification failed",
                    op,
                    "The written ZIP differs from the package.",
                    "Check disk space and export again.",
                ));
            }
        }
        paths.push(relative);
    }
    made.reply[if state.reach.dry { "would_write" } else { "files" }] = serde_json::json!(paths);
    Ok(made.reply)
}
