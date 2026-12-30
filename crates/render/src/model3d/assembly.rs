use std::collections::BTreeMap;

use kelvin_engine::assembly::{Loaded, Report};
use kelvin_engine::pcb::model3d::cache::ModelCache;

pub type Caches = BTreeMap<String, ModelCache>;

pub fn caches(loaded: &Loaded) -> Caches {
    loaded.boards.iter().map(|(id, one)| {
        let folder = one.file.parent().unwrap_or(&loaded.dir);
        (id.clone(), ModelCache::new(one.project.as_deref(), folder).substituting_missing_wrl().with_installed_libraries())
    }).collect()
}

pub fn fit(_loaded: &Loaded, _caches: &mut Caches) -> Report {
    Report::default()
}

pub struct Shot {
    pub size: (u32, u32),
    pub tilt_degrees: f32,
    pub turn_degrees: f32,
    pub hidden: Vec<String>,
    pub marked: Vec<String>,
    pub apart: f64,
}

pub fn picture(_loaded: &Loaded, _caches: &mut Caches, _shot: &Shot) -> Result<Vec<u8>, String> {
    Err("This picture cannot be drawn yet.".to_owned())
}
