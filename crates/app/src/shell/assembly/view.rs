use super::*;
use rune::{Cursor,El,Key,KeyEvent,ScrollSpec,col,row,text,spacer};
use crate::theme::{radius,space,text as ty};
use crate::shell::{frame,parts};

pub(super) fn button(s: &State, name: impl Into<String>, action: impl Fn(&mut State,&mut Tx)+'static) -> El {
    let c = &s.theme.c;
    let name = name.into();
    row().h(space::ROW_H).px(space::ROW_PAD).items_center().radius(radius::BUTTON)
        .role("button").label(name.clone()).focusable(true).cursor(Cursor::Pointer)
        .hover(c.hover).press(c.pressed).on_press_tx(action)
        .child(text(name).font(ty::LABEL_STRONG).color(c.ink))
}

fn select(s: &mut State, index: usize) {
    if let Some(p) = s.product.as_mut() {
        p.selected = index;
        p.edit = None;
        p.marked.clear();
    }
}

fn inspector(s: &State,p: &Product) -> El {
    let c = &s.theme.c;
    let a = &p.loaded.assembly;
    let mut list = col().w_full().px(space::ROW_PAD)
        .child(parts::header_bar(c,text("Assembly").font(ty::BODY_STRONG).color(c.ink),button(s,"Add board",choose_board)));
    for (i,name) in a.boards.iter().map(|b|b.id.clone()).chain(a.things.iter().flat_map(|t|t.places.iter().enumerate().map(|(n,_)|if t.places.len()>1 {format!("{} {}",t.name,n+1)} else {t.name.clone()}))).enumerate() {
        let item = button(s,name,move |s,_| select(s,i)).w_full();
        list = list.child(if i==p.selected {item.fill(c.active)} else {item});
    }
    if let Some(pose) = p.pose() {
        list = list.child(parts::section_heading(c,"Placement").px(space::ROW_PAD).py(space::ROW_PAD));
        for (i,name) in ["X","Y","Z","Turn X","Turn Y","Turn Z"].into_iter().enumerate() {
            let v = if i<3 {pose.at[i]} else {pose.turn[i-3]};
            let draft = p.edit.as_ref().filter(|(j,_)| *j==i);
            let label = draft.map_or_else(||format!("{v:.3} {}",if i<3 {"mm"} else {"°"}),|(_,t)|format!("{t}│"));
            let value = button(s,label,move |s,_|if let Some(p)=s.product.as_mut(){p.edit=Some((i,String::new()));})
                .key(format!("asm-field-{i}")).grow(1.).fill(if draft.is_some(){c.active}else{c.hover});
            list = list.child(row().items_center().gap(space::ROW_PAD).h(space::PRIMARY_H).child(text(name).font(ty::LABEL).color(c.ink_muted).w(space::ROW_H * 3.)).child(value));
        }
        if let Some(b) = a.boards.get(p.selected) {
            let path = p.loaded.dir.join(&b.project);
            list = list.child(button(s,"Open board",move |s,_|crate::project_manager::open(s,&path,false)));
        }
    }
    list
}

fn checks(s: &State,p: &Product) -> El {
    let c = &s.theme.c;
    let mut list = col().w_full().px(space::ROW_PAD)
        .child(parts::header_bar(c,text("Checks").font(ty::BODY_STRONG).color(c.ink),button(s,"Run again",|s,_|if let Some(p)=s.product.as_mut(){p.start(s.waker.clone())})));
    if p.checking.is_some() {
        list = list.child(text(if p.report.findings.is_empty() {"Checking…"} else {"Checking… Previous results"}).font(ty::LABEL).color(c.ink_muted));
    }
    for (title,items) in [
        ("Issues",p.report.findings.iter().filter(|f|f.severity!=Severity::Unchecked).collect::<Vec<_>>()),
        ("Not checked",p.report.findings.iter().filter(|f|f.severity==Severity::Unchecked).collect()),
        ("Changes since acceptance",p.changes.iter().collect()),
    ] {
        list = list.child(parts::section_heading(c,format!("{title}   {}",items.len())).px(space::ROW_PAD).py(space::ROW_PAD));
        for f in items {
            let marks:Vec<_> = f.places.iter().map(|place|match place {
                Place::Board(id)|Place::Thing(id)|Place::Link(id)=>id.clone(),
                Place::Part(part)=>part.to_string(),Place::Pin(pin)=>pin.to_string()
            }).collect();
            list = list.child(col().w_full().px(space::ROW_PAD).py(space::ROW_PAD).hover(c.hover).role("button").focusable(true).label(f.message.clone()).on_press(move |s:&mut State| {
                if let Some(p)=s.product.as_mut(){ p.marked.clone_from(&marks);p.connect=false; } canvas::redraw(s);
            }).child(text(f.message.clone()).wrap().font(ty::BODY).color(if f.severity==Severity::Error{c.error}else{c.ink})));
        }
    }
    if p.checking.is_none() && !p.changes.is_empty() && !p.loaded.boards.is_empty() && p.report.findings.is_empty() && p.error.is_empty() {
        list = list.child(button(s,"Accept revision",|s,_|change(s,|p|{
            let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs().to_string();
            p.loaded.assembly.accepted = Some(revision::accept(&p.loaded,&p.report,at));
        })));
    }
    list
}

fn panel(s:&State,width:f32,body:El)->El {
    col().w(width).h_full().fill(s.theme.c.panel).scroll(ScrollSpec{stick_bottom:false}).child(body)
}

pub(in crate::shell) fn view(s:&State,p:&Product,frame:&frame::Frame)->El {
    let c=&s.theme.c;
    let title = row().h(frame::BAR_H).px(space::DIALOG_PAD).items_center().gap(space::ROW_PAD)
        .child(text(s.doc.project.clone()).font(ty::BODY_STRONG).color(c.ink))
        .children(p.dirty().then(||text("Edited").font(ty::LABEL).color(c.ink_muted)))
        .child(spacer()).child(button(s,"Undo",|s,_|history(s,false))).child(button(s,"Redo",|s,_|history(s,true)))
        .child(button(s,"Save",|s,_|{save(s);})).child(button(s,"Close",|s,_|workspace::close_active(s)));
    let mut middle = col().grow(1.).min_w(0.).h_full().items_center();
    if p.recovery {
        middle=middle.child(button(s,"Recover autosaved assembly",|s,_|change(s,|p|{
            match Loaded::open(&backup(&p.path)) {
                Ok(l)=>{p.loaded=l;p.recovery=false;}
                Err(e)=>p.error=format!("Cannot recover the copy. {e}"),
            }
        }))).child(button(s,"Keep saved assembly",|s,_|if let Some(p)=s.product.as_mut(){p.recovery=false;}));
    }
    if !p.error.is_empty(){middle=middle.child(text(p.error.clone()).font(ty::BODY).color(c.error));}
    middle=middle.child(spacer());
    if p.hardware { middle=middle.child(hardware::menu(s,p)); }else if p.connect {middle=middle.child(connections::view(s,p));}else if p.loaded.assembly.boards.is_empty(){
        middle=middle.child(text("Place the first board").font(ty::BODY_STRONG).color(c.ink))
            .child(button(s,"Choose a KiCad project",choose_board).fill(c.raised));
    }else{
        middle=middle.child(canvas::view(s,p,(frame.window[0]-super::super::layers_panel::WIDTH-super::super::checks::PANEL_W).min(frame.window[1]-frame::BAR_H-space::CONTROL*3.)));
    }
    middle=middle.child(spacer()).child(row().h(space::CONTROL).items_center().fill(c.raised).radius(radius::CONTROL)
        .child(button(s,"Place",|s,_|if let Some(p)=s.product.as_mut(){p.connect=false;}))
        .child(button(s,"Hardware",|s,_|if let Some(p)=s.product.as_mut(){p.hardware=!p.hardware;}))
        .child(button(s,"Connect",|s,_|if let Some(p)=s.product.as_mut(){p.connect=true;}))).pb(space::DIALOG_PAD);
    let body = row().w_full().grow(1.).min_h(0.)
        .child(panel(s,super::super::layers_panel::WIDTH,inspector(s,p))).child(middle)
        .child(panel(s,super::super::checks::PANEL_W,checks(s,p)));
    col().key("shell").w_full().h_full().fill(c.ground).child(title)
        .child(body.mt(workspace::tab_strip::height(s))).children(workspace::tab_strip::view(s,frame))
}

pub(in crate::shell) fn key(s:&mut State,ev:&KeyEvent,tx:&mut Tx)->bool {
    let Some(p)=s.product.as_mut() else{return false};
    if ev.mods.ctrl || ev.mods.cmd {
        match &ev.key {
            Key::Text(t) if t.eq_ignore_ascii_case("s")=>{save(s);}
            Key::Text(t) if t.eq_ignore_ascii_case("z")=>history(s,ev.mods.shift),
            Key::Text(t) if t.eq_ignore_ascii_case("y")=>history(s,true),
            Key::Tab=>{workspace::step(s,!ev.mods.shift);}
            _=>return false,
        }
    }else if let Some((i,value))=&mut p.edit {
        match &ev.key {
            Key::Escape=>p.edit=None,
            Key::Backspace=>{value.pop();}
            Key::Text(t)=>value.push_str(t),
            Key::Enter|Key::Tab=>{
                let Ok(v)=value.parse::<f64>() else {p.error="Enter a number.".into();return true};
                if !v.is_finite(){p.error="Enter a finite number.".into();return true}
                let i=*i;
                p.edit=None;
                p.error.clear();
                change(s,|p|if let Some(mut pose)=p.pose(){
                    if i<3{pose.at[i]=v}else{pose.turn[i-3]=v}
                    p.set_pose(pose);
                });
            }
            _=>return false
        }
    }else{
        let step=if ev.mods.shift{1.}else{0.1};
        match &ev.key {
            Key::Left|Key::Right|Key::Up|Key::Down=>change(s,|p|if let Some(mut pose)=p.pose(){
                match ev.key {Key::Left=>pose.at[0]-=step,Key::Right=>pose.at[0]+=step,Key::Up=>pose.at[1]+=step,_=>pose.at[1]-=step}
                p.set_pose(pose);
            }),
            Key::Text(t) if t.eq_ignore_ascii_case("b")=>choose_board(s,tx),
            _=>return false,
        }
    }
    true
}
