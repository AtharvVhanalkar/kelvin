use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use kelvin_engine::assembly::{self, Assembly, Face, Loaded, PartRef, Pose, Role, Shape, Thing};
use kelvin_engine::core::Engine;
use kelvin_render::model3d::fit;
use serde_json::{Value, json};

use super::measure::{Form, bounds, polygon, short};
use super::plan::Named;
use super::script::{Table, refused};
use super::{Built, Dimensions, Edge, Hole, Join, Measurements, OpeningAsk, Outline, Plan, Request};
use crate::assembly::{Pending, confined, locate, validate};
use crate::error::Failure;
use crate::policy::{Permission, Permissions};

pub(super) enum Input {
    Single(Table),
    Product(PathBuf),
}

pub(super) struct Scene {
    pub measured: Measurements,
    tables: Vec<(Table, Measurements)>,
    product: Option<Product>,
}

struct Product {
    path: PathBuf,
    model: Assembly,
    origin: [f64; 3],
    boards: Value,
    mounts: Vec<Value>,
    openings: Vec<OpeningAsk>,
}

fn extent(pose: Pose, low: [f64; 3], high: [f64; 3]) -> [[f64; 3]; 2] {
    let mut corners = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for mask in 0..8 {
        let point = pose.place(std::array::from_fn(|i| if mask & (1 << i) == 0 { low[i] } else { high[i] }));
        for i in 0..3 {
            corners[0][i] = corners[0][i].min(point[i]);
            corners[1][i] = corners[1][i].max(point[i]);
        }
    }
    corners
}

impl Input {
    pub fn of(engine: &Engine, permissions: &Permissions, op: &str) -> Result<Self, Failure> {
        if engine.design().board.is_some() { return Table::of(engine, op).map(Self::Single); }
        permissions.require(Permission::FilesRead, op)?;
        if op == "kelvin.case.build" {
            permissions.require(Permission::ProjectWrite, op)?;
            permissions.require(Permission::FilesWrite, op)?;
        }
        let dir = engine.design().dir.canonicalize().map_err(|e| refused(op, e.to_string()))?;
        Ok(Self::Product(dir))
    }

    pub fn measured(self, op: &str) -> Result<Scene, Failure> {
        match self {
            Self::Single(table) => {
                let (table, measured) = table.measured();
                Ok(Scene { measured: measured.clone(), tables: vec![(table, measured)], product: None })
            }
            Self::Product(dir) => Scene::open(&dir).map_err(|e| refused(op, e)),
        }
    }
}

impl Scene {
    fn open(dir: &Path) -> Result<Self, String> {
        let path = locate(dir)?;
        confined(dir, &path)?;
        let model = assembly::read(&path).map_err(|e| e.to_string())?;
        validate(dir, &model)?;
        let loaded = Loaded::of(dir.to_owned(), model);
        if let Some(finding) = loaded.missing.first() { return Err(finding.message.clone()); }
        let model = loaded.assembly;
        let mut tables = Vec::new();
        let mut boards = json!({});
        let mut all = Vec::new();
        let mut top = f64::NEG_INFINITY;
        let mut bottom = f64::INFINITY;
        for link in &model.boards {
            let board = &loaded.boards[&link.id];
            let cache = kelvin_engine::pcb::model3d::cache::ModelCache::new(board.project.as_deref(), board.file.parent().unwrap_or(dir));
            let (table, m) = Table { board: board.board.clone(), cache }.measured();
            let size = m.board.as_ref().ok_or_else(|| format!("Close the outline on {}.", link.id))?;
            let points = polygon(&board.board).ok_or_else(|| format!("Close the outline on {}.", link.id))?;
            let world: Vec<_> = points.iter().map(|[x,y]| {
                let [x,y,_] = link.pose.place([x-link.origin[0], y+link.origin[1], 0.0]);
                [x,y]
            }).collect();
            let normal = link.pose.turn_only([0.0,0.0,1.0]);
            if normal[2].abs() < 0.999999 {
                return Err(format!("{} needs angled supports. Lay it flat before building the case.", link.id));
            }
            let z = link.pose.at[2];
            let other = z - normal[2] * size.thickness;
            top = top.max(z.max(other));
            bottom = bottom.min(z.min(other));
            boards[&link.id] = json!({"box":bounds(&world).map(short),"z":[short(z.min(other)),short(z.max(other))],"above":short(m.above),"below":short(m.below),"holes":m.holes.len(),"missing":m.missing_models});
            all.extend(world);
            tables.push((table,m));
        }
        if tables.is_empty() { return Err("Add a board before measuring a case.".into()); }
        let [a,b,d,e] = bounds(&all);
        let origin = [(a+d)/2.0,(b+e)/2.0,top];
        let (w,h) = (d-a,e-b);
        let mut measured = Measurements {
            board: Some(Dimensions { center: [origin[0],origin[1]], width:w, depth:h, thickness:top-bottom }),
            outline: Some(Outline { form: Form::Rect([w,h,0.0]), bounds:[-w/2.0,-h/2.0,w/2.0,h/2.0] }),
            holes:vec![], hole_names:vec![], pads:vec![], parts:vec![], candidates:vec![], missing_models:vec![], above:0.0, below:0.0,
        };
        let mut mounts = Vec::new();
        for (link,(_,m)) in model.boards.iter().zip(&tables) {
            let size = m.board.as_ref().expect("outline checked");
            let center = link.pose.place([size.center[0]-link.origin[0],size.center[1]+link.origin[1],0.0]);
            let pose = Pose { at: std::array::from_fn(|i| center[i]-origin[i]), turn:link.pose.turn };
            let z = pose.at[2];
            let other = pose.place([0.0,0.0,-size.thickness])[2];
            for (hole,name) in m.holes.iter().zip(&m.hole_names) {
                let [x,y,_] = pose.place([hole.x,hole.y,0.0]);
                let key = format!("{}:{name}", link.id);
                let existing = model.things.iter().find_map(|thing| {
                    if thing.id.starts_with("case-") { return None; }
                    let Shape::Screw { thread, length, head, head_height } = thing.shape.as_ref()? else { return None };
                    thing.holes.iter().any(|hole| hole.to_string()==key).then_some([*thread,*length,*head,*head_height])
                });
                mounts.push(json!([z.min(other),z.max(other),existing]));
                measured.holes.push(Hole {x,y,diameter:hole.diameter});
                measured.hole_names.push(key);
            }
            for &[a,b,d,e] in &m.pads {
                let [lo,hi] = extent(pose,[a,b,0.0],[d,e,0.0]);
                measured.pads.push([lo[0],lo[1],hi[0],hi[1]]);
            }
            for mut part in m.parts.clone() {
                [part.low,part.high] = extent(pose,part.low,part.high);
                part.reference = format!("{}:{}", link.id,part.reference);
                measured.above = measured.above.max(part.high[2]);
                measured.below = measured.below.max(bottom-top-part.low[2]);
                measured.parts.push(part);
            }
            measured.missing_models.extend(m.missing_models.iter().map(|name| format!("{}:{name}",link.id)));
        }
        let mut openings = Vec::new();
        for o in &model.openings {
            let edge = match o.face {
                Face::Left => Edge::MinX, Face::Right => Edge::MaxX, Face::Front => Edge::MinY,
                Face::Back => Edge::MaxY, Face::Top => Edge::Top,
                Face::Bottom => return Err(format!("{} needs a floor cut. Add it to the base.",o.part)),
            };
            let name = o.part.to_string();
            let part = measured.parts.iter_mut().find(|p| p.reference==name).ok_or_else(|| format!("Check the opening for {name}. Its part is missing."))?;
            if o.plug.is_some() { part.plug = o.plug; }
            openings.push(OpeningAsk::Named(Named { part: Some(name), side: Some(edge), ..Named::default() }));
        }
        Ok(Self { measured, tables, product:Some(Product {path, model, origin, boards, mounts, openings}) })
    }

    pub fn describe(&self, reply: &mut Value) {
        if let Some(product) = &self.product {
            reply["boards"] = product.boards.clone();
            reply["origin"] = json!(product.origin);
            reply["connectors"] = json!(product.openings);
        }
    }

    pub fn plan(&self, request: &Request, op: &str) -> Result<Plan, Failure> {
        let mut ask = request.clone();
        if let Some(product) = &self.product {
            if ask.shell != Some(false) {
                if let Some(link) = product.model.boards.iter().find(|link| product.boards[&link.id]["holes"] == 0) {
                    return Err(refused(op,format!("{} needs mounting holes for its posts. Add holes or design the supports with shell off.",link.id)));
                }
                ask.headroom.get_or_insert(6.0);
                ask.standoff.get_or_insert((self.measured.below+1.0).max(5.0));
                ask.openings.get_or_insert_with(|| product.openings.clone());
                if product.mounts.iter().any(|m| !m[2].is_null()) { ask.join.get_or_insert(Join::Snap); }
            }
        }
        let mut plan = self.measured.plan(&ask).map_err(|e| refused(op,e.to_string()))?;
        if let Some(product) = &self.product {
            plan.world_z = Some(product.origin[2]);
            plan.mounts = product.mounts.clone();
        }
        Ok(plan)
    }

    pub fn hits(&mut self, op: &str, files: &[PathBuf], shift: [f64;3], turn: f64, heights: &BTreeMap<String,f64>) -> Result<Vec<Value>, Failure> {
        let Some(product) = &self.product else {
            let table = &mut self.tables[0].0;
            let boxes = self.measured.boxes(heights).map_err(|e| refused(op,e.to_string()))?;
            return super::script::hits(op,&table.board,&mut table.cache,files,(shift,turn),&boxes);
        };
        let mut out = Vec::new();
        for file in files {
            let mut model = fit::load_case(file).map_err(|_| refused(op,"Choose a STEP file with solid faces."))?;
            fit::place(&mut model,shift,turn);
            let bounds = fit::bounds(&model).map(|p| p.map(short));
            let mut hits = Vec::new();
            for (link,(table,m)) in product.model.boards.iter().zip(&mut self.tables) {
                let mut local = model.clone();
                let basis = [0,1,2].map(|axis| link.pose.turn_only(std::array::from_fn(|i| if axis==i {1.0} else {0.0})));
                let offset = [link.origin[0],-link.origin[1],m.board.as_ref().expect("outline checked").thickness/2.0];
                for v in local.meshes.iter_mut().flat_map(|mesh| &mut mesh.positions) {
                    *v = std::array::from_fn(|i| (offset[i]+(0..3).map(|j| basis[i][j]*(f64::from(v[j])-link.pose.at[j])).sum::<f64>()) as f32);
                }
                let local_heights = heights.iter().filter_map(|(key,h)| key.strip_prefix(&format!("{}:",link.id)).map(|k| (k.to_owned(),*h))).collect();
                let boxes = m.boxes(&local_heights).map_err(|e| refused(op,e.to_string()))?;
                let found = fit::case_hits(&table.board,&mut table.cache,&[&local],&boxes).ok_or_else(|| refused(op,format!("Check the outline of {}.",link.id)))?;
                hits.extend(found.into_iter().flatten().map(|name| format!("{}:{name}",link.id)));
            }
            out.push(json!({"file":file.file_name().unwrap_or_default().to_string_lossy(),"box":bounds.concat(),"hits":hits}));
        }
        Ok(out)
    }
}

impl Scene {
    pub fn attach(&self, built: &Built, reply: &mut Value, op: &str) -> Result<Option<Pending>, Failure> {
        let Some(product) = &self.product else { return Ok(None) };
        let mut after = product.model.clone();
        let origin = product.origin;
        let mut things = Vec::new();
        for name in built.report.pieces.keys() {
            things.push(Thing {
                id: format!("case-{name}"), name: format!("Case {name}"), role: Role::Case,
                shape: Some(Shape::Step { file:format!("case/{name}.step") }),
                places:vec![Pose {at:[0.0;3],turn:[0.0;3]}], quantity:None, holes:vec![],
                grips: if name == "lid" { vec!["case-base".into()] } else {vec![]}, supply:None,
            });
        }
        for &(index,thread,length,head,head_height,z) in &built.report.hardware {
            let hole = &self.measured.holes[index];
            let key = &self.measured.hole_names[index];
            let reference = key.parse::<PartRef>().map_err(|_| refused(op,format!("Check the hole {key}.")))?;
            let pose = Pose {at:[hole.x+origin[0],hole.y+origin[1],z+origin[2]],turn:[180.0,0.0,0.0]};
            let id = format!("case-screw-{thread}-{length}");
            if let Some(thing) = things.iter_mut().find(|t| t.id == id) {
                thing.places.push(pose);
                thing.holes.push(reference);
            } else {
                things.push(Thing {id, name:format!("M{thread} × {length} mm"),role:Role::Screw,
                    shape:Some(Shape::Screw {thread,length,head,head_height}), places:vec![pose],quantity:None,
                    holes:vec![reference],grips:vec!["case-base".into(),"case-lid".into()],supply:None});
            }
        }
        after.things.retain(|t| !matches!(&t.shape,Some(Shape::Step{file}) if t.role == Role::Case && file == &format!("case/{}.step",t.id.strip_prefix("case-").unwrap_or("")))
            && !(t.role==Role::Screw && t.id.starts_with("case-screw-") && t.grips==["case-base","case-lid"]));
        for thing in &mut after.things {
            if things.iter().any(|new| new.id==thing.id) { return Err(refused(op,format!("Rename {} before building the case.",thing.id))); }
            if thing.role==Role::Screw && thing.holes.iter().any(|h| self.measured.hole_names.contains(&h.to_string())) && !thing.grips.iter().any(|id| id=="case-base") {
                thing.grips.push("case-base".into());
            }
        }
        reply["things"] = json!(things.iter().map(|t| &t.id).collect::<Vec<_>>());
        reply["boards"] = product.boards.clone();
        reply["origin"] = json!(origin);
        after.things.extend(things);
        Ok(Some(Pending::case(product.path.clone(),product.model.clone(),after)))
    }
}
