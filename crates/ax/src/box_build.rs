use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use kelvin_engine::assembly::{Loaded, Role, Shape};
use kelvin_engine::fab::{bundle, checks::Level, house::{House, safe_name}};
use kelvin_engine::geom::V2;
use kelvin_engine::pcb::{export::{DateTime, archive, step::{mesh_formats::write_stl, model::{Body, Material, Part}}}, model3d::step::load_text};
use sha2::{Digest, Sha256};

type Files = BTreeMap<String, Vec<u8>>;

fn case_stl(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let scene = load_text(&String::from_utf8_lossy(bytes)).map_err(|e| format!("Cannot read the case STEP model: {e:?}"))?;
    let model = scene.get_model().ok_or("No solids in the case model. Export it again as STEP.")?;
    let material = Material { name: "Case", color: [0.7,0.7,0.7,1.], metallic: 0., roughness: 0.5 };
    let mut triangles = vec![];
    for mesh in model.meshes {
        for face in mesh.face_idx.chunks_exact(3) {
            let mut tri = [[0.; 3]; 3];
            for (point, index) in tri.iter_mut().zip(face) {
                *point = mesh.positions.get(*index as usize).ok_or("Invalid triangle in the case.")?.map(f64::from);
            }
            triangles.push(tri);
        }
    }
    if triangles.is_empty() { return Err("The case has no faces. Export it again as STEP.".into()); }
    let body = Body { name: "Case".into(), product: "Case".into(), label: "Case", material, solids: vec![], parts: vec![Part { material, triangles }], instance: None };
    Ok(write_stl(&[body], V2::ZERO))
}

pub(crate) fn collect(product: &Loaded, scratch: &Path, files: &mut Files, notes: &mut Vec<String>, errors: &mut Vec<String>) -> Result<(), String> {
    for (i, (id, board)) in product.boards.iter().enumerate() {
        let folder = format!("boards/{:02}-{}", i+1, safe_name(id));
        let options = bundle::Options { house: House::Pcbway, board: board.file.clone(), out: scratch.join(format!("fab-{i}")), check_zones: true, smd_only: false, drc: true };
        let result = match bundle::build(&options) {
            Ok(result) => result,
            Err(e) => { errors.push(format!("{id}: {e}")); continue }
        };
        for c in &result.checks {
            let message = format!("{id}: {}: {}", c.title, c.detail);
            match c.level {
                Level::Fail => errors.push(message),
                Level::Warn => notes.push(format!("Warning: {message}")),
                _ => (),
            }
        }
        for path in [result.zip, result.bom, result.cpl, result.order, result.fabrication, result.preflight, result.report].into_iter().chain(result.sides) {
            let name = path.file_name().and_then(|v| v.to_str()).ok_or("Check the board filename.")?;
            files.insert(format!("{folder}/{name}"), fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?);
        }
    }
    let mut specs = String::new();
    for (i, t) in product.assembly.things.iter().filter(|t| t.role == Role::Case).enumerate() {
        let Some(Shape::Step { file }) = &t.shape else {
            errors.push(format!("Attach a STEP file for {} to make the case.", t.id));
            continue
        };
        let path = Path::new(file);
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("step") || e.eq_ignore_ascii_case("stp")) {
            errors.push(format!("Choose a .step or .stp file for {}.", t.id));
            continue
        }
        let bytes = fs::read(product.dir.join(path)).map_err(|e| format!("{file}: {e}"))?;
        let stl = case_stl(&bytes)?;
        let stem = format!("case/{:02}-{}", i+1, safe_name(&t.id));
        files.insert(format!("{stem}.step"), bytes);
        files.insert(format!("{stem}.stl"), stl);
        let spec = t.supply.as_ref().map_or("", |s| s.note.as_str());
        specs.push_str(&format!("{stem}  {}\nMaterial, process and colour: {spec}\n", t.name));
        if spec.is_empty() {
            notes.push(format!("Unchecked: confirm material, process and colour for {}.", t.id));
            specs.push_str("Confirm all three before production.\n");
        }
    }
    if specs.is_empty() { errors.push("Add the enclosure STEP files before packing.".into()); }
    files.insert("case/specification.txt".into(), specs.into_bytes());
    Ok(())
}

pub(crate) fn write(path: &Path, mut files: Files) -> Result<(), String> {
    let mut manifest = String::new();
    for (name, bytes) in &files {
        manifest.push_str(&format!("{:x}  {name}\n", Sha256::digest(bytes)));
    }
    files.insert("SHA256SUMS".into(), manifest.into_bytes());
    let entries: Vec<_> = files.iter().map(|(name, data)| (name.as_str(), data.as_slice())).collect();
    let zip = archive::zip(&entries, &DateTime::now()).map_err(|_| "The package exceeds ZIP limits.")?;
    let mut out = fs::File::create_new(path).map_err(|e| format!("Choose a new ZIP path. {}: {e}", path.display()))?;
    let result = (|| {
        use std::io::Write;
        out.write_all(&zip).and_then(|_| out.sync_all()).map_err(|e| e.to_string())?;
        drop(out);
        let bytes = fs::read(path).map_err(|e| e.to_string())?;
        let read = archive::unzip(&bytes).ok_or("Cannot reopen the package.")?;
        if read.len() != files.len() || read.into_iter().collect::<Files>() != files {
            return Err("The written files differ from the manifest. Check the disk.".to_string());
        }
        Ok(())
    })();
    if result.is_err() { fs::remove_file(path).map_err(|e| format!("Discard the incomplete ZIP at {}: {e}", path.display()))?; }
    result
}
