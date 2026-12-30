use std::path::{Path, PathBuf};
use std::sync::mpsc;
use kelvin_engine::assembly::{self as model, *};
use kelvin_render::model3d::assembly as render;
use rune::{FileDialogOptions, Tx};
use super::{State, workspace};

mod canvas;
mod hardware;
mod connections;
mod view;
pub(super) use view::{key, view};

pub struct Product {
    pub path: PathBuf,
    loaded: Loaded,
    saved: Option<Assembly>,
    undo: Vec<Loaded>,
    redo: Vec<Loaded>,
    pub generation: u64,
    selected: usize,
    report: Report,
    changes: Vec<Finding>,
    canvas: canvas::Canvas,
    checking: Option<mpsc::Receiver<(Report, Vec<Finding>, render::Scene)>>,
    error: String,
    edit: Option<(usize,String)>,
    first: Option<PartRef>,
    proposal: Option<Link>,
    hardware: bool,
    connect: bool,
    marked: Vec<String>,
    recovery: bool,
}

pub(crate) fn matches(path: &Path) -> bool {
    path.extension().is_some_and(|x| x.eq_ignore_ascii_case(EXTENSION))
}

fn backup(path: &Path) -> PathBuf {
    path.with_extension("kelvin-assembly.autosave")
}

impl Product {
    pub fn dirty(&self) -> bool {
        self.saved.as_ref() != Some(&self.loaded.assembly)
    }

    fn start(&mut self, wake: Option<rune::Waker>) {
        let loaded = self.loaded.clone();
        let (send, recv) = mpsc::channel();
        self.checking = Some(recv);
        std::thread::spawn(move || {
            let mut report = wiring::check(&loaded);
            let mut caches = render::caches(&loaded);
            report.findings.extend(render::fit(&loaded, &mut caches).findings);
            for missing in &loaded.missing {
                if !report.findings.contains(missing) { report.findings.push(missing.clone()); }
            }
            let changes = revision::changes(&loaded, &report);
            if send.send((report, changes, render::scene(&loaded,&mut caches))).is_ok() && let Some(wake) = wake { wake(); }
        });
    }

    fn pose(&self) -> Option<Pose> {
        let a = &self.loaded.assembly;
        a.boards.iter().map(|b| b.pose).chain(a.things.iter().flat_map(|t| t.places.iter().copied())).nth(self.selected)
    }

    fn set_pose(&mut self, pose: Pose) {
        let a = &mut self.loaded.assembly;
        if let Some(p) = a.boards.iter_mut().map(|b| &mut b.pose).chain(a.things.iter_mut().flat_map(|t| t.places.iter_mut())).nth(self.selected) {
            *p = pose;
        }
    }
}

pub(super) fn poll(s: &mut State) -> bool {
    let Some(p) = s.product.as_mut() else { return false };
    let drawn=canvas::poll(p);
    let Some(rx) = &p.checking else { return drawn };
    match rx.try_recv() {
        Ok((report, changes, scene)) => { canvas::draw(p,scene); p.report = report; p.changes = changes; }
        Err(mpsc::TryRecvError::Empty) => return drawn,
        Err(_) => p.error = "Checks stopped. Run checks again.".into(),
    }
    p.checking = None;
    true
}

fn changed(s: &mut State) {
    let Some(p) = s.product.as_mut() else { return };
    p.generation += 1;
    p.edit = None;
    p.marked.clear();
    s.doc.dirty = p.dirty();
    if !p.path.as_os_str().is_empty() {
        if let Err(e) = model::write(&backup(&p.path), &p.loaded.assembly) {
            p.error = format!("Cannot autosave {}. Save again. {e}",p.path.display());
        }
    }
    p.start(s.waker.clone());
}

fn change(s: &mut State, f: impl FnOnce(&mut Product)) {
    let Some(p) = s.product.as_mut() else { return };
    let before = p.loaded.clone();
    f(p);
    if p.loaded.assembly == before.assembly { return }
    p.undo.push(before);
    p.redo.clear();
    changed(s);
}

fn history(s: &mut State, redo: bool) {
    let Some(p) = s.product.as_mut() else { return };
    let (from,to) = if redo { (&mut p.redo,&mut p.undo) } else { (&mut p.undo,&mut p.redo) };
    if let Some(next) = from.pop() {
        to.push(std::mem::replace(&mut p.loaded,next));
        changed(s);
    }
}

pub(super) fn save(s: &mut State) -> bool {
    let Some(p) = s.product.as_mut() else { return false };
    if p.recovery || p.path.as_os_str().is_empty() { return false }
    match model::write(&p.path,&p.loaded.assembly) {
        Ok(()) => {
            p.saved = Some(p.loaded.assembly.clone());
            s.doc.dirty = false;
            p.error.clear();
            let copy = backup(&p.path);
            if copy.exists() && let Err(e) = std::fs::remove_file(&copy) {
                p.error = format!("Saved. Remove the old copy at {}. {e}",copy.display());
            }
            true
        }
        Err(e) => { p.error = format!("Cannot save {}. Check folder permissions. {e}",p.path.display()); false }
    }
}

pub(crate) fn open(s: &mut State, path: PathBuf) {
    if let Some(i) = workspace::tab_of(s,&path) { workspace::show(s,i); return }
    match Loaded::open(&path) {
        Ok(loaded) => install(s,path,loaded,true),
        Err(e) => {
            let message = format!("Cannot open {}. Choose another assembly. {e}",path.display());
            if s.engine.is_some() || s.product.is_some() { s.say(super::feedback::Kind::LoadFailed,"Cannot open assembly",&message); }
            else { s.opening = super::Opening::Failed {path,message}; }
        }
    }
}

fn install(s: &mut State, path: PathBuf, loaded: Loaded, saved: bool) {
    if s.engine.is_some() || s.product.is_some() || matches!(s.opening,super::Opening::Loading{..}) { workspace::park_and_add(s); }
    s.manager.shown = false;
    s.opening = super::Opening::Ready;
    s.doc.project = loaded.assembly.name.clone();
    s.doc.dirty = !saved;
    let recovery = !path.as_os_str().is_empty() && backup(&path).is_file();
    let mut p = Product {
        saved: saved.then(||loaded.assembly.clone()), path, loaded, undo:vec![],redo:vec![],generation:0,
        selected:0,report:Report::default(),changes:vec![],canvas:Default::default(),checking:None,error:String::new(),
        edit:None,first:None,proposal:None,hardware:false,connect:false,marked:vec![],recovery,
    };
    p.start(s.waker.clone());
    if !rune::is_headless() && !cfg!(test) && saved && kelvin_engine::project::history::ManagerSettings::load().push_project(&p.path) { s.manager.load_recent(); }
    s.product = Some(Box::new(p));
    refresh(s);
}

pub(crate) fn new(s: &mut State, tx: &mut Tx, boards: Vec<PathBuf>) {
    let options = FileDialogOptions { title:"New assembly".into(), ..Default::default() }.filter("Kelvin assembly",&[EXTENSION]);
    tx.save_file(options, move |s: &mut State,result,_| {
        let Ok(Some(mut path)) = result else { return };
        if !matches(&path) { path.set_extension(EXTENSION); }
        if path.exists() || backup(&path).exists() {
            s.say(super::feedback::Kind::SaveFailed,"Name already in use","Choose another assembly name.");
            return;
        }
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let loaded = Loaded::of(path.parent().unwrap_or(Path::new("")).into(), Assembly{version:1,name,..Default::default()});
        install(s,path,loaded,false);
        for board in &boards { add_board(s,board); }
        refresh(s);
        save(s);
    });
}

fn relative(dir: &Path, file: &Path) -> Option<String> {
    let mut base = dir;
    let mut path = PathBuf::new();
    while !file.starts_with(base) { base = base.parent()?; path.push(".."); }
    path.push(file.strip_prefix(base).ok()?);
    Some(path.to_str()?.replace('\\',"/"))
}

fn unique(a: &Assembly, stem: &str) -> String {
    let mut id = stem.to_owned();
    let mut n = 1;
    while a.boards.iter().any(|b| b.id == id) || a.things.iter().any(|t| t.id == id) || a.links.iter().any(|l| l.id == id) {
        n += 1;
        id = format!("{stem}-{n}");
    }
    id
}

fn add_board(s: &mut State, file: &Path) {
    use kelvin_engine::pcb::footprint_bbox::{BoardVisibility,compute_bounding_box};
    change(s, |p| {
        let Some(project) = relative(&p.loaded.dir,file) else { p.error = "Choose a project on the assembly drive.".into(); return };
        let a = &mut p.loaded.assembly;
        let id = unique(a,&file.file_stem().unwrap_or_default().to_string_lossy());
        let pose = Pose{at:[a.boards.len() as f64 * 100.,0.,0.],turn:[0.;3]};
        let mut link = BoardLink{id:id.clone(),project,origin:[0.;2],pose};
        let mut source = Loaded::of(p.loaded.dir.clone(),Assembly{boards:vec![link.clone()],..Default::default()});
        let Some(board) = source.boards.remove(&id) else { p.error = format!("Cannot read {}. Choose a project with a board.",file.display()); return };
        let center = compute_bounding_box(&board.board,&BoardVisibility::default(),true,true).center();
        link.origin = [center.x as f64/1e6,center.y as f64/1e6];
        p.selected = a.boards.len();
        a.boards.push(link);
        p.loaded.boards.insert(id,board);
    });
}

pub(crate) fn new_button(s: &State) -> rune::El {
    view::button(s,"New assembly",|s,tx| new(s,tx,vec![]))
}

pub(crate) fn choose_board(s: &mut State, tx: &mut Tx) {
    let first = workspace::opened_file(s);
    let options = FileDialogOptions { title:"Add another board".into(), ..Default::default() }.filter("KiCad project",&["kicad_pro"]);
    tx.open_file(options, move |s: &mut State,result,tx| {
        let Ok(Some(path)) = result else { return };
        if s.product.is_some() { add_board(s,&path); }
        else { new(s,tx,first.iter().cloned().chain([path]).collect()); }
    });
}

pub(super) fn scene(s:&mut State,name:&str) {
    if s.product.is_none() || name=="empty" {
        let loaded = Loaded::of(PathBuf::new(),Assembly{version:1,name:"New assembly".into(),..Default::default()});
        install(s,PathBuf::new(),loaded,true);
    }
    if let Some(p)=s.product.as_mut() {
        p.connect=name=="connect";
        if name=="missing-board" {
            p.loaded.assembly.boards.push(BoardLink{id:"Missing".into(),project:"missing.kicad_pro".into(),origin:[0.;2],pose:Pose{at:[0.;3],turn:[0.;3]}});
            p.loaded=Loaded::of(p.loaded.dir.clone(),p.loaded.assembly.clone());
            p.start(None);
        }
        if let Some(rx)=p.checking.take() && let Ok((report,changes,scene))=rx.recv(){canvas::draw(p,scene);p.report=report;p.changes=changes;}
    }
}

pub(super) fn refresh(s:&mut State) {
    let Some(p)=s.product.as_mut() else{return};
    let mut updated=false;
    for other in s.workspace.parked() {
        let Some((file,board))=other.engine.as_ref().and_then(|e|e.design().board.as_ref()) else{continue};
        for linked in p.loaded.boards.values_mut() {
            if !std::sync::Arc::ptr_eq(&linked.board,board) && (linked.file==*file || linked.file.canonicalize().is_ok_and(|a|file.canonicalize().is_ok_and(|b|a==b))) {
                linked.board=board.clone();
                updated=true;
            }
        }
    }
    if updated {p.start(s.waker.clone());}
}
