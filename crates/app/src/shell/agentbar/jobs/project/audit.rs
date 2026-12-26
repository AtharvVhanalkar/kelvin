use std::sync::mpsc::{self, Receiver, TryRecvError};

use kelvin_engine::threads::run_on_thread_or_here;

use super::{Home, Product, State, current};
use crate::shell::datasheet::Document;

#[derive(PartialEq, Eq)]
struct Key {
    run: String,
    editor_revision: Option<u64>,
    modified: bool,
}

pub(in crate::shell::agentbar::jobs) struct Audit {
    key: Key,
    response: Receiver<Result<(), String>>,
    result: Option<Result<(), String>>,
    open_order: bool,
    pub(super) expanded: bool,
}

fn key(s: &State) -> Option<Key> {
    let product = current(&s.agent_bar)?.product.as_ref()?;
    Some(Key {
        run: product.run.clone(),
        editor_revision: s.engine.as_ref().map(|engine| engine.revision()),
        modified: s.engine.as_ref().is_some_and(|engine| !engine.modified().is_empty()),
    })
}

fn check(product: &Product, home: &Home, key: &Key) -> Result<(), String> {
    if key.modified { return Err("You edited this board. These results apply to the saved version.".into()); }
    let root = product.root(home)?;
    product.board.unchanged(&root)?;
    if let Some(Ok(case)) = &product.case {
        if kelvin_ax::package::case_files(&root.join("case"), None)? != case.files {
            return Err("The case files changed after the fit check. Check them again before printing.".into());
        }
        if product.package.is_some() && !case.findings.is_empty() { return Err("Review the case clearances before ordering.".into()); }
    }
    if product.package.is_some() {
        let review = product.review.as_ref().ok_or("Missing review.")?;
        if !product.board.passes() || !review.concerns.is_empty() || review.requirements.is_empty() || !review.requirements.iter().all(|item| item.met) {
            return Err("Resolve the open checks before ordering.".into());
        }
        let actual = kelvin_ax::package::contents(&root.join("package"))?;
        if product.files.as_ref() != Some(&actual) {
            return Err("The factory files have changed. Prepare the package again.".into());
        }
    }
    Ok(())
}

pub(super) fn status(s: &State) -> Option<&Result<(), String>> {
    let audit = s.agent_bar.jobs.audit.as_ref()?;
    (key(s)? == audit.key).then_some(audit.result.as_ref()?)
}

fn begin(s: &mut State, key: Key, open_order: bool) {
    let bar = &mut s.agent_bar;
    let Some(home) = bar.home.clone() else { return };
    let Some(product) = current(bar).and_then(|p| p.product.clone()) else { return };
    let (send, response) = mpsc::channel();
    let wake = s.waker.clone();
    let expanded = bar.jobs.audit.as_ref().is_some_and(|old| old.key.run == key.run && old.expanded);
    let revision = Key { run: key.run.clone(), ..key };
    bar.jobs.audit = Some(Audit { key, response, result: None, open_order, expanded });
    run_on_thread_or_here("kelvin-check-delivery", move || {
        if send.send(check(&product, &home, &revision)).is_ok() && let Some(wake) = wake { wake(); }
    });
}

pub(super) fn order(s: &mut State) {
    if let Some(key) = key(s) && status(s).is_some_and(Result::is_ok)
        && current(&s.agent_bar).is_some_and(|p| p.product.as_ref().is_some_and(|p| p.package.is_some())) {
        begin(s, key, true);
    }
}

pub(in crate::shell::agentbar::jobs) fn poll(s: &mut State) -> bool {
    let Some(key) = key(s).filter(|_| !s.agent_bar.busy()) else {
        return s.agent_bar.jobs.audit.take().is_some();
    };
    let Some(audit) = s.agent_bar.jobs.audit.as_mut().filter(|audit| audit.key == key) else {
        begin(s, key, false);
        return true;
    };
    if audit.result.is_some() { return false; }
    let result = match audit.response.try_recv() {
        Ok(result) => result,
        Err(TryRecvError::Disconnected) => Err("Could not check the saved design.".into()),
        Err(TryRecvError::Empty) => return false,
    };
    let open = audit.open_order && result.is_ok() && !rune::is_headless() && !cfg!(test);
    audit.result = Some(result);
    if open {
        s.launch_document(Document::Url("https://cart.jlcpcb.com/quote/".into()));
    }
    true
}
