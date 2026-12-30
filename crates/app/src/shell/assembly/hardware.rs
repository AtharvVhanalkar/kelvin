use super::view::button;
use super::*;
use crate::theme::space;
use rune::{El, col};

fn add(s: &mut State, role: Role, name: String, shape: Option<Shape>, holes: Vec<PartRef>) {
    change(s, move |p| {
        let mut places = vec![];
        for hole in &holes {
            let Some((link, _, fp)) = p.loaded.part(hole) else { return };
            places.push(Pose { at: link.world(fp.pos, 0.), turn: link.pose.turn });
        }
        if places.is_empty() {
            places.push(Pose { at: [0.; 3], turn: [0.; 3] });
        }
        let a = &mut p.loaded.assembly;
        let id = unique(a, &format!("{role:?}").to_lowercase());
        p.selected = a.boards.len() + a.things.iter().map(|t| t.places.len()).sum::<usize>();
        a.things.push(Thing { id, name, role, shape, places, quantity: None, holes, grips: vec![], supply: None });
        p.mode = Mode::Place;
    });
}

pub(super) fn free(p: &Product, b: &BoardLink) -> Vec<PartRef> {
    let Some(board) = p.loaded.boards.get(&b.id) else { return vec![] };
    board
        .board
        .footprints
        .iter()
        .filter(|fp| fp.reference().starts_with('H') && fp.pads.iter().any(|pad| pad.padstack.drill.size.x >= 1_000_000))
        .map(|fp| PartRef { board: b.id.clone(), reference: fp.reference().to_owned() })
        .filter(|part| !p.loaded.assembly.things.iter().any(|t| t.holes.contains(part)))
        .collect()
}

fn screw() -> Shape {
    Shape::Screw { thread: 2.5, length: 6., head: 4.5, head_height: 1.7 }
}

pub(super) fn fit(s: &mut State, holes: Vec<PartRef>) {
    add(s, Role::Screw, "M2.5 × 6 mm screw".into(), Some(screw()), holes);
}

fn step(_s: &mut State, tx: &mut Tx, role: Role) {
    let options = FileDialogOptions { title: "Choose a STEP file".into(), ..Default::default() }.filter("STEP", &["step", "stp"]);
    tx.open_file(options, move |s: &mut State, result, _| {
        let Ok(Some(path)) = result else { return };
        let Some(p) = s.product.as_mut() else { return };
        let Some(file) = relative(&p.loaded.dir, &path) else {
            p.error = "Choose a STEP file on the assembly drive.".into();
            return;
        };
        add(s, role, path.file_stem().unwrap_or_default().to_string_lossy().into_owned(), Some(Shape::Step { file }), vec![]);
    });
}

fn import_case(s: &mut State) {
    change(s, |p| {
        let mut files = kelvin_ax::enclosure::models(&p.loaded.dir);
        let mut pose = Pose { at: [0.; 3], turn: [0.; 3] };
        if files.is_empty()
            && let Some(b) = p.loaded.assembly.boards.get(p.selected)
            && let Some(folder) = p.loaded.boards.get(&b.id).and_then(|board| board.file.parent())
        {
            files = kelvin_ax::enclosure::models(folder);
            pose = b.pose;
        }
        if files.is_empty() {
            p.error = "No saved case here. Add a case from STEP.".into();
            return;
        }
        let a = &mut p.loaded.assembly;
        let first = a.boards.len() + a.things.iter().map(|t| t.places.len()).sum::<usize>();
        let count = a.things.len();
        for path in files {
            let Some(file) = relative(&p.loaded.dir, &path) else { continue };
            let shape = Some(Shape::Step { file });
            if a.things.iter().any(|t| t.shape == shape) {
                continue;
            }
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let id = unique(a, &format!("case-{name}"));
            a.things.push(Thing { id, name, role: Role::Case, shape, places: vec![pose], quantity: None, holes: vec![], grips: vec![], supply: None });
        }
        if a.things.len() == count {
            p.error = "The case pieces are already in this assembly.".into();
            return;
        }
        p.error.clear();
        p.selected = first;
        p.mode = Mode::Place;
    });
}

pub(super) fn menu(s: &State, p: &Product) -> El {
    let header = |label| crate::shell::parts::section_heading(&s.theme.c, label).px(space::ROW_PAD).py(space::ROW_PAD);
    let mut menu = col().w_full().px(space::ROW_PAD).py(space::ROW_PAD).child(header("Fasteners"));
    for b in &p.loaded.assembly.boards {
        let holes = free(p, b);
        let count = holes.len();
        if count == 0 {
            continue;
        }
        let label = if count == 1 { format!("Screw in {}", holes[0]) } else { format!("Screws in the {count} free holes of {}", b.id) };
        menu = menu.child(button(s, label, move |s, _| fit(s, holes.clone())).key(format!("asm-fill-{}", b.id)));
    }
    for (name, role, shape) in [
        ("M2.5 × 6 mm screw", Role::Screw, Some(screw())),
        ("6 mm standoff", Role::Standoff, Some(Shape::Tube { outer: 5., inner: 2.7, length: 6. })),
        ("M2.5 insert", Role::Insert, Some(Shape::Tube { outer: 4., inner: 2.5, length: 4. })),
        ("Cable", Role::Cable, None),
        ("Battery, 40 × 30 × 6 mm", Role::Battery, Some(Shape::Block { size: [40., 30., 6.] })),
        ("Label", Role::Label, None),
    ] {
        if role == Role::Cable {
            menu = menu.child(header("Other parts"));
        }
        menu = menu.child(button(s, name, move |s, _| add(s, role, name.into(), shape.clone(), vec![])).key(format!("asm-add-{role:?}")));
    }
    menu.child(button(s, "Add STEP file", |s, tx| step(s, tx, Role::Other)))
        .child(header("Case"))
        .child(button(s, "Import saved case", |s, _| import_case(s)))
        .child(button(s, "Add case from STEP", |s, tx| step(s, tx, Role::Case)))
}
