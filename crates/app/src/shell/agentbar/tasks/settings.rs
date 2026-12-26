use kelvin_ax::access::Job;
use kelvin_ax::bots::{Bot as Profile, Library, Schedule};
use rune::{El, FileDialogOptions, FileDialogResult, TextEdit, Tx, auto_grow, col, edit_access, row, spacer, text, text_input};

use super::{Bot, Pane, State, editing, open, show, shown, work};
use crate::shell::chrome::{Weight, button, button_if, scrolled};
use crate::theme::{radius, step, text as ty};

#[derive(Clone, Copy, PartialEq)]
enum Origin {
    Blank,
    Copy,
    Chat,
    Shared,
    Edit,
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Job,
    Memory,
    Activity,
}

pub(super) struct Form {
    item: Profile,
    origin: Origin,
    page: Page,
    name: TextEdit,
    instructions: TextEdit,
    memory: TextEdit,
    log: TextEdit,
    original_memory: String,
    original_log: String,
    access: bool,
    remove: bool,
    problem: Option<String>,
}

fn form(s: &State) -> &Form {
    work(s).form.as_ref().expect("bot settings are open")
}

fn draft(s: &mut State) -> &mut Form {
    editing(s).form.as_mut().expect("bot settings are open")
}

fn library(s: &State) -> Library {
    s.agent_bar.home.as_ref().expect("an open workspace has an agent folder").library()
}

pub(super) fn title(s: &State) -> &'static str {
    match form(s).origin {
        Origin::Blank => "New bot",
        Origin::Copy => "Copy a bot",
        Origin::Chat => "Make a bot from this chat",
        Origin::Shared => "Review a shared bot",
        Origin::Edit => "Bot settings",
    }
}

fn begin(s: &mut State, origin: Origin, shared: Option<Profile>) -> Result<(), String> {
    let bar = &s.agent_bar;
    let chat = &bar.history.active;
    let source = chat.bot;
    let library = library(s);
    let mut item = match origin {
        Origin::Shared => shared.ok_or("Choose a bot file.")?,
        Origin::Edit => source.profile(bar)?,
        Origin::Copy => {
            let mut item = library.duplicate(&source.profile(bar)?).map_err(|e| e.to_string())?;
            item.name.push_str(" copy");
            item.grant = Some(Job::Read);
            item
        }
        Origin::Blank | Origin::Chat => Profile {
            id: library.fresh_id().map_err(|e| e.to_string())?,
            name: String::new(),
            instructions: if origin == Origin::Chat {
                chat.turns.iter().rev().find(|turn| turn.outcome == super::super::store::Outcome::Answered)
                    .ok_or("Choose a conversation with an answer.")?.prompt.clone()
            } else { String::new() },
            requested: Job::Read,
            grant: Some(Job::Read),
            account: None,
            model: String::new(),
            effort: String::new(),
            schedule: Schedule::Manual,
            project: None,
            crew_trigger: String::new(),
        },
    };
    if origin != Origin::Shared && item.account.is_none() {
        use_current(s, &mut item);
    }
    let memory = library.memory(&item.id).map_err(|e| e.to_string())?;
    let log = library.log(&item.id).map_err(|e| e.to_string())?;
    let state = Form {
        origin, page: Page::Job, access: false, remove: false, problem: None,
        name: TextEdit::new(&item.name),
        instructions: TextEdit::new(&item.instructions),
        memory: TextEdit::new(&memory),
        log: TextEdit::new(&log),
        original_memory: memory,
        original_log: log,
        item,
    };
    editing(s).form = Some(state);
    editing(s).pane = Pane::Settings;
    s.agent_bar.menu = None;
    s.agent_bar.problem = None;
    Ok(())
}

fn use_current(s: &State, profile: &mut Profile) {
    profile.account = s.agent_bar.agent().map(|agent| agent.key());
    let choice = s.agent_bar.choice();
    profile.model = choice.model;
    profile.effort = choice.effort;
}

fn start(s: &mut State, origin: Origin) {
    if let Err(problem) = begin(s, origin, None) {
        s.agent_bar.problem = Some(problem);
        show(s, Pane::Conversation);
    }
}

pub(super) fn create(s: &mut State) {
    start(s, Origin::Blank);
}

fn save(s: &mut State) -> Result<(), String> {
    let f = form(s);
    let mut item = f.item.clone();
    item.name = f.name.text.trim().to_owned();
    item.instructions = f.instructions.text.trim().to_owned();
    if item.name.is_empty() || item.name.starts_with('@') {
        return Err("Give your bot a name without an initial @.".into());
    }
    if item.instructions.is_empty() {
        return Err("Describe what you want this bot to do.".into());
    }
    if item.effective_job().is_none() {
        return Err("Choose what the bot may change before you add it.".into());
    }
    let bot = Bot::from_id(&item.id).ok_or("This bot has an invalid ID.")?;
    if s.agent_bar.bots().any(|other| other != bot && other.title(&s.agent_bar).to_lowercase() == item.name.to_lowercase()) {
        return Err("Another bot has this name. Pick a name you can use with @.".into());
    }
    if item.schedule != Schedule::Manual && (item.project.is_none() || item.account.is_none()) {
        return Err("Open a project and choose an account before scheduling a run.".into());
    }
    library(s).update(&item, (&f.original_memory, &f.memory.text), (&f.original_log, &f.log.text)).map_err(|e| e.to_string())?;
    let fresh = f.origin != Origin::Edit;
    s.agent_bar.reload_bots();
    super::super::routines::refresh(s);
    editing(s).form = None;
    editing(s).pane = Pane::Conversation;
    if fresh {
        open(s, None, bot);
    } else if !s.agent_bar.busy() {
        s.agent_bar.bot_defaults(bot);
        s.agent_bar.save();
    }
    Ok(())
}

fn import(s: &mut State, tx: &mut Tx) {
    let options = FileDialogOptions { title: "Open a shared bot".into(), ..Default::default() }.filter("Kelvin bots", &["kelvinbot", "json"]);
    tx.open_file(options, |s: &mut State, result: FileDialogResult, _: &mut Tx| {
        if !shown(s) { return }
        let result = match result {
            Ok(Some(path)) => library(s).import(&path).map_err(|e| e.to_string()).and_then(|item| begin(s, Origin::Shared, Some(item))),
            Ok(None) => return,
            Err(e) => Err(e.to_string()),
        };
        if let Err(problem) = result {
            if editing(s).form.is_some() { draft(s).problem = Some(problem); } else { s.agent_bar.problem = Some(problem); }
        }
    });
    s.agent_bar.menu = None;
}

fn share(s: &mut State, tx: &mut Tx) {
    let Ok(profile) = s.agent_bar.history.active.bot.profile(&s.agent_bar) else { return };
    let folder = library(s);
    let options = FileDialogOptions { title: "Save a copy of this bot".into(), file_name: Some("Bot.kelvinbot".into()), ..Default::default() }.filter("Kelvin bot", &["kelvinbot"]);
    tx.save_file(options, move |s: &mut State, result: FileDialogResult, _: &mut Tx| {
        let problem = match result {
            Ok(Some(path)) => folder.export(&profile, &path).err().map(|e| e.to_string()),
            Err(e) => Some(e.to_string()),
            _ => return,
        };
        if let Some(problem) = problem {
            s.agent_bar.problem = Some(problem);
            if shown(s) { show(s, Pane::Conversation); }
        } else {
            s.say(crate::shell::feedback::Kind::Info, "Bot saved", "The file includes the job and requested access.");
        }
    });
}

pub(super) fn actions(s: &State) -> El {
    let kit = &s.theme.kit;
    let chat = &s.agent_bar.history.active;
    let history = chat.turns.iter().any(|turn| turn.outcome == super::super::store::Outcome::Answered);
    let own = chat.bot != Bot::Assistant;
    row().justify_center().flex_wrap().gap(step::S2)
        .children(own.then(|| button(kit, "bot-settings", "Settings", Weight::Secondary).on_press(|s: &mut State| start(s, Origin::Edit))))
        .children(own.then(|| button(kit, "bot-duplicate", "Duplicate", Weight::Secondary).on_press(|s: &mut State| start(s, Origin::Copy))))
        .children(history.then(|| button(kit, "bot-from-chat", "Make a bot from this chat", Weight::Secondary).on_press(|s: &mut State| start(s, Origin::Chat))))
        .children(own.then(|| button(kit, "bot-share", "Save a copy", Weight::Secondary).help("Only the name, job and requested access go into the file.").on_press_tx(share)))
}
#[derive(Clone, Copy)]
enum Field {
    Name,
    Instructions,
    Memory,
    Log,
}

fn input(s: &State, field: Field) -> El {
    let c = &s.theme.c;
    let f = form(s);
    let (value, key, label, hint, min, max) = match field {
        Field::Name => (&f.name, "bot-name", "Name", "Shortages", 1, 1),
        Field::Instructions => (&f.instructions, "bot-instructions", "Job", "Check the parts list for shortages. Suggest a replacement with the same footprint.", 3, 10),
        Field::Memory => (&f.memory, "bot-memory", "What should this bot remember?", "For example, use parts I can solder by hand.", 6, 20),
        Field::Log => (&f.log, "bot-log", "Run history", "Completed runs appear here.", 6, 20),
    };
    let input = text_input(value, ty::BODY).key(key).label(label).color(c.ink)
        .placeholder(hint, c.ink_muted).caret(c.ink, c.accent_wash)
        .on_edit(edit_access(move |s: &mut State| {
            let f = draft(s);
            match field {
                Field::Name => &mut f.name,
                Field::Instructions => &mut f.instructions,
                Field::Memory => &mut f.memory,
                Field::Log => &mut f.log,
            }
        }));
    col().min_w(0.0).gap(step::S2)
        .child(text(label).font(ty::BODY_MEDIUM).color(c.ink))
        .child(col().min_w(0.0).padding(step::S3).radius(radius::CONTROL)
            .border(1.0, if value.focused { c.ink_muted } else { c.edge })
            .child(auto_grow(input, min, max)))
}

fn access_name(job: Job) -> &'static str {
    match job {
        Job::Read => "Read only",
        Job::Design => "Schematic and board",
        Job::Brief => "Project brief",
        Job::Layout => "Board",
        Job::Schematic => "Schematic",
        Job::Parts => "Parts list",
        Job::Case => "Case files",
        Job::Firmware => "Firmware files",
    }
}

fn access(s: &State) -> El {
    let f = form(s);
    let c = &s.theme.c;
    let kit = &s.theme.kit;
    let limited = f.origin == Origin::Shared || !f.item.id.starts_with("custom-");
    let jobs = [Job::Read, Job::Brief, Job::Schematic, Job::Layout, Job::Design, Job::Parts, Job::Case, Job::Firmware];
    let options = jobs.into_iter().filter(|job| !limited || f.item.requested.narrow(*job) == *job);
    let status = f.item.grant.map(access_name).unwrap_or("Choose access");
    let change = button(kit, "bot-access", status, Weight::Secondary)
        .on_press(|s: &mut State| draft(s).access = !form(s).access);
    let allowed = row().flex_wrap().gap(step::S2).children(options.map(|job| {
        button(kit, format!("bot-access-{}", job.name()), access_name(job), Weight::of(f.item.grant == Some(job)))
            .on_press(move |s: &mut State| {
                let f = draft(s);
                f.access = false;
                if !limited { f.item.requested = job; }
                f.item.grant = Some(job);
            })
    }));
    col().gap(step::S2)
        .child(row().items_center().flex_wrap().gap(step::S2)
            .child(text("Can change").font(ty::BODY_MEDIUM).color(c.ink)).child(spacer()).child(change))
        .children((f.origin == Origin::Shared).then(|| text(format!("This shared bot asks for {}. It has no account or memory.", access_name(f.item.requested).to_lowercase())).font(ty::BODY).color(c.ink).wrap()))
        .children(f.access.then_some(allowed))
}

fn job(s: &State) -> El {
    let c = &s.theme.c;
    let kit = &s.theme.kit;
    let f = form(s);
    let account = f.item.account.as_ref().and_then(|key| s.agent_bar.agents.iter().find(|agent| agent.key() == *key));
    let account_name = account.map(|agent| agent.name.as_str()).unwrap_or(if f.item.account.is_some() { "Unavailable" } else { "Choose in chat" });
    let model = if f.item.model.is_empty() { String::new() } else { format!(" · {}", f.item.model) };
    let same = f.item.account == s.agent_bar.agent().map(|agent| agent.key()) && s.agent_bar.choice().model == f.item.model && s.agent_bar.choice().effort == f.item.effort;
    let run = [(Schedule::Manual, "Manual"), (Schedule::Weekly, "Weekly"), (Schedule::AfterCommit, "After each commit")];
    col().min_w(0.0).gap(step::S5)
        .children(f.item.id.starts_with("custom-").then(|| input(s, Field::Name)))
        .child(input(s, Field::Instructions))
        .child(access(s))
        .child(row().gap(step::S2).items_center().flex_wrap()
            .child(text("Default account").font(ty::BODY_MEDIUM).color(c.ink))
            .child(spacer())
            .child(text(format!("{account_name}{model}")).font(ty::BODY).color(c.ink).wrap_anywhere().shrink().min_w(0.0))
            .children((!same && s.agent_bar.agent().is_some()).then(|| button(kit, "bot-use-current", "Use this chat’s settings", Weight::Secondary)
                .on_press(|s: &mut State| {
                    let mut item = form(s).item.clone();
                    use_current(s, &mut item);
                    draft(s).item = item;
                }))))
        .child(col().gap(step::S2)
            .child(text("Run").font(ty::BODY_MEDIUM).color(c.ink))
            .child(row().gap(step::S2).flex_wrap().children(run.into_iter().enumerate().map(|(index, (schedule, title))| {
                button(kit, format!("bot-schedule-{index}"), title, Weight::of(f.item.schedule == schedule))
                    .on_press(move |s: &mut State| {
                        let project = s.agent_bar.project.clone();
                        let item = &mut draft(s).item;
                        item.schedule = schedule;
                        if schedule == Schedule::Manual {
                            item.project = None;
                        } else if item.project.is_none() {
                            item.project = project;
                        }
                    })
            })))
            .children((f.item.schedule != Schedule::Manual).then(|| {
                let project = f.item.project.as_ref().and_then(|p| p.file_stem()).and_then(|p| p.to_str()).unwrap_or("this project");
                text(format!("Runs on the selected account while {project} is open in Kelvin.")).font(ty::LABEL).color(c.ink).wrap_anywhere()
            })))
}

fn remove(s: &mut State) {
    if !form(s).remove {
        draft(s).remove = true;
        return;
    }
    match library(s).remove(&form(s).item.id) {
        Ok(()) => {
            s.agent_bar.reload_bots();
            editing(s).form = None;
            show(s, Pane::Conversation);
        }
        Err(error) => draft(s).problem = Some(error.to_string()),
    }
}

pub(super) fn view(s: &State) -> El {
    let c = &s.theme.c;
    let kit = &s.theme.kit;
    let f = form(s);
    let fresh = f.origin != Origin::Edit;
    let custom = f.item.id.starts_with("custom-");
    let name = match f.origin {
        Origin::Edit => f.item.name.as_str(),
        Origin::Blank => "Give your bot a job",
        Origin::Shared => "Check what this bot can do",
        Origin::Copy => "Make this bot your own",
        Origin::Chat => "Keep the part that worked",
    };
    let title = row().items_center().gap(step::S3).flex_wrap()
        .child(Bot::from_id(&f.item.id).unwrap_or(Bot::Projects).face(38.0))
        .child(text(name).font(ty::HEADING).color(c.ink).wrap_anywhere().shrink().min_w(0.0))
        .child(spacer())
        .children((f.origin == Origin::Blank).then(|| button(kit, "bot-import", "Import a bot…", Weight::Secondary).on_press_tx(import)));
    let tabs = [(Page::Job, "Job"), (Page::Memory, "Memory"), (Page::Activity, "Activity")];
    let pages = row().gap(step::S2).flex_wrap().children(tabs.into_iter().enumerate().map(|(i, (page, label))| {
        button(kit, format!("bot-tab-{i}"), label, Weight::of(page == f.page)).on_press(move |s: &mut State| draft(s).page = page)
    }));
    let body = match f.page {
        Page::Job => job(s),
        page => {
            let memory = page == Page::Memory;
            let key = if memory { "bot-clear-memory" } else { "bot-clear-log" };
            col().gap(step::S3).child(input(s, if memory { Field::Memory } else { Field::Log }))
                .child(row().child(button(kit, key, if memory { "Clear memory" } else { "Clear activity" }, Weight::Secondary)
                    .on_press(move |s: &mut State| {
                        if memory { draft(s).memory = TextEdit::default(); } else { draft(s).log = TextEdit::default(); }
                    })))
        }
    };
    let enabled = !f.name.text.trim().is_empty() && !f.instructions.text.trim().is_empty() && f.item.grant.is_some();
    let label = match f.origin { Origin::Shared => "Add bot", Origin::Edit => "Save changes", _ => "Create bot" };
    let controls = row().gap(step::S2).items_center().flex_wrap()
        .children((!fresh && custom).then(|| button(kit, "bot-remove", if f.remove { "Remove this bot?" } else { "Remove bot" }, if f.remove { Weight::Danger } else { Weight::Secondary }).on_press(remove)))
        .child(spacer())
        .child(button(kit, "bot-cancel", "Cancel", Weight::Secondary).on_press(|s: &mut State| show(s, Pane::Conversation)))
        .child(button_if(kit, "bot-save", label, Weight::Primary, enabled).on_press(|s: &mut State| {
            if let Err(error) = save(s) { draft(s).problem = Some(error); }
        }));
    let panel = col().min_w(0.0).w_full().max_w(580.0).gap(step::S5).padding(step::S6)
        .child(title).children((!fresh).then_some(pages)).child(body)
        .children(f.problem.as_ref().map(|problem| text(problem).font(ty::BODY).color(c.error).wrap_anywhere()))
        .child(controls);
    scrolled(col().key("bot-settings-form").min_h(0.0).grow(1.0).items_center()).child(panel)
}
