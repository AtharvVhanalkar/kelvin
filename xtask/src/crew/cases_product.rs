use super::*;

pub(super) fn product(base: &Path) -> Outcome {
    let steps = scripts(vec![
        ("lead", json!([
            {"crew":{"start":[{"name":"left","bot":"layout","board":"main","job":"Mark left"},{"name":"right","bot":"layout","board":"output","job":"Mark right"}]}},
            {"wait":["left","right"]},{"crew":{"take":"left"}},{"crew":{"take":"right"}},
            {"crew":{"start":[{"name":"audit","bot":"reviewer","job":"Check the assembly"}]}},
            {"wait":["audit"]},{"end":"Both marked."}
        ])),
        ("left", json!([{"edit":"LEFTMARK"},{"end":"Left done."}])),
        ("right", json!([{"edit":"RIGHTMARK"},{"end":"Right done."}])),
        ("audit", json!([{"crew":{"accept_assembly":true}},{"end":"Checked."}])),
    ]);
    let world = World::new(base, "product", false, &steps)?;
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/assembly/example/relay.kelvin-assembly");
    let file = crew::make(&world.root.join("source"), &source)?;
    let mut mates = team(1);
    mates.push(Teammate { bot: "reviewer".into(), access: Job::Read, ..mates[0].clone() });
    let id = world.open(Some(file.clone()), mates, vec![], false)?;
    finish(world.run(30)?)?;
    let errors = world.lines("errors.log");
    require(errors.is_empty(), &errors.join(" / "))?;
    all_done(&world)?;
    let dir = crew::crews(&world.work()).join(id);
    let changes = crew::proposal(&dir)?;
    for (name, mark) in [("main","LEFTMARK"),("output","RIGHTMARK")] {
        let path = PathBuf::from(format!("{name}/{name}.kicad_pcb"));
        require(changes.proposed[&path].contains(mark) && !changes.original[&path].contains(mark), "Missing board mark")?;
    }
    let path = Path::new("relay.kelvin-assembly");
    let model: kelvin_engine::assembly::Assembly = serde_json::from_str(&changes.proposed[path]).map_err(|e| e.to_string())?;
    require(model.accepted.is_some(), "No acceptance")?;
    let result = crew::apply_product(&dir, &file, &changes, &Default::default(), None)?;
    require(matches!(result, crew::ProductResult::Applied), "Clean merge failed")?;
    for (name, mark) in [("main","LEFTMARK"),("output","RIGHTMARK")] {
        let path = file.parent().ok_or("No source")?.join(format!("{name}/{name}.kicad_pcb"));
        require(std::fs::read_to_string(path).map_err(|e| e.to_string())?.contains(mark), "Delivery lost a board")?;
    }
    crew::undo_product(&dir)?;
    require(kelvin_engine::assembly::read(&file).map_err(|e| e.to_string())?.accepted.is_none(), "Undo kept the review")?;
    let crew = world.crew()?.crew;
    let lead = crew.lead().ok_or("Missing lead")?;
    let copy = crew::working_project(&world.work(), &lead.seat.run)?;
    let board = copy.parent().ok_or("Missing root")?.join("main/main.kicad_pcb");
    let text = std::fs::read_to_string(&board).map_err(|e| e.to_string())?;
    std::fs::write(board, text.replace("LEFTMARK", "STALE")).map_err(|e| e.to_string())?;
    require(crew::proposal(&dir).is_err(), "Stale review allowed")?;
    Ok("Two board helpers, one reviewed result, stale delivery refused".into())
}
