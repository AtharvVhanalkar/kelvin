use std::path::PathBuf;

use kelvin_ax::access::Job;
use kelvin_ax::bots::{Bot, Face, Mate, Model, Schedule, Standing as Lessons, Version};
use kelvin_ax::crew::{Choice, Cause, Crew, Event, Launch, Message, Note, Party, Phase, Point, Pointer, Seat};

use super::super::State;
use kelvin_ax::programs::agents::Like;
use super::{Account, Chat, Here, Offered, Side, Standing};

type Row = (&'static str, fn(&mut State));

pub(in crate::shell) const TABLE: &[Row] = &[
    ("desk-first", first), ("desk-none", none), ("desk-list", list), ("desk-crew", crew), ("desk-crew-chat", crew_chat), ("desk-member", member), ("desk-question", question), ("desk-question-plain", question_plain), ("desk-question-new", question_new), ("desk-stopped", stopped), ("desk-held", held), ("desk-limit", limit), ("desk-done", done), ("desk-one", one), ("desk-page", page), ("desk-new-bot", new_bot), ("desk-accounts", accounts), ("desk-history", history), ("desk-design", design), ("desk-large", large), ("desk-page-stock", stock_page), ("desk-faces", faces), ("desk-models", models), ("desk-none-accounts", none_accounts), ("desk-made", made), ("desk-page-made", page_made), ("desk-taught", taught), ("desk-page-versions", page_versions),
];

pub(in crate::shell) const fn joined<const N: usize>(own: &[Row]) -> [Row; N] {
    let mut all: [Row; N] = [own[0]; N];
    let mut at = 0;
    while at < N {
        all[at] = if at < own.len() { own[at] } else { TABLE[at - own.len()] };
        at += 1;
    }
    all
}

fn model(account: &str, model: &str, effort: &str) -> Model {
    Model { account: account.into(), model: model.into(), effort: effort.into() }
}

fn opus() -> Model { model("claude", "opus", "high") }
fn astra() -> Model { model("codex", "gpt-6.3-astra", "high") }

fn account(key: &str, name: &str, like: Option<Like>, models: &[(&str, &str)], standing: Standing) -> Account {
    let efforts = || ["low", "medium", "high"].map(String::from).to_vec();
    Account { key: key.into(), name: name.into(), like, standing, allowed: true, models: models.iter().map(|(id, name)| Offered { id: (*id).into(), name: (*name).into(), efforts: efforts() }).collect() }
}

fn accounts_here() -> Vec<Account> {
    vec![
        account("claude", "Claude", Some(Like::Claude), &[("opus", "Opus"), ("sonnet", "Sonnet"), ("haiku", "Haiku")], Standing::Ready),
        account("codex", "Codex", Some(Like::Codex), &[("gpt-6.3-astra", "GPT-6.3 Astra"), ("gpt-6.2-sol", "GPT-6.2 Sol")], Standing::Ready),
        account("codex-work", "Codex · Work", Some(Like::Codex), &[("gpt-6.3-astra", "GPT-6.3 Astra")], Standing::Limit),
        account("opencode", "OpenCode", Some(Like::OpenCode), &[("ollama/qwen3-coder", "qwen3-coder")], Standing::Ready),
        account("gemini", "Gemini", None, &[("gemini-4-neon", "Gemini 4 Neon")], Standing::SignedOut),
    ]
}

fn mate(bot: &str, model: Option<Model>, most: u8) -> Mate {
    Mate { bot: bot.into(), model, most }
}

fn own(number: u8, name: &str, instructions: &str, job: Job) -> Bot {
    Bot {
        id: format!("custom-00000000-0000-4000-8000-{number:012}"), name: name.into(), instructions: instructions.into(), requested: job, grant: Some(job),
        account: Some("claude".into()), model: "opus".into(), effort: "high".into(), schedule: Schedule::Manual, project: None,
        team: Vec::new(), helpers: Vec::new(), face: None, crew_trigger: String::new(), full: false, makes: false, made_by: None,
    }
}

const LEAD: &str = "custom-00000000-0000-4000-8000-000000000001";
const PROGRAMMER: &str = "custom-00000000-0000-4000-8000-000000000002";
const SHORTAGES: &str = "custom-00000000-0000-4000-8000-000000000003";
const LAMP: &str = "custom-00000000-0000-4000-8000-000000000004";

fn desk(s: &mut State) {
    let here = s.engine.as_ref().map(|engine| engine.design().dir.join("pic_programmer.kicad_pro"));
    let lamp = here.as_ref().and_then(|path| Some(path.parent()?.parent()?.join("desk-lamp/desk-lamp.kicad_pro")));
    let desk = &mut s.bots;
    desk.shown = true;
    desk.bots = Bot::stock().map(|bot| (bot.id.clone(), bot)).collect();
    let mut programmer = own(2, "PIC programmer", "Look after this board. Split larger changes between the specialists and check their work together before you show it.", Job::Design);
    programmer.project.clone_from(&here);
    programmer.team = vec![mate("schematic", None, 1), mate("layout", None, 1), mate("parts", Some(astra()), 3), mate("reviewer", Some(astra()), 1)];
    programmer.helpers = vec![astra()];
    let mut lamp_bot = own(4, "Desk lamp", "Look after the lamp board and its case.", Job::Design);
    lamp_bot.project = lamp;
    lamp_bot.team = vec![mate("layout", None, 1), mate("case", None, 1), mate("firmware", None, 1)];
    let mut lead = own(1, "Workbench", "Keep my boards moving. Give each project's work to its own bot and tell me only what needs a decision.", Job::Design);
    lead.team = vec![mate(PROGRAMMER, None, 1), mate(LAMP, None, 1)];
    lead.face = Some(Face { outline: 3, mark: 2, color: 5 });
    let mut shortages = own(3, "Shortages", "Check stock for 25 boards. Suggest a replacement with the same footprint for every part that runs short.", Job::Read);
    shortages.schedule = Schedule::Weekly;
    shortages.project.clone_from(&here);
    shortages.face = Some(Face { outline: 1, mark: 5, color: 2 });
    for bot in [lead, programmer, lamp_bot, shortages] {
        desk.bots.insert(bot.id.clone(), bot);
    }
    desk.order = [LEAD, PROGRAMMER, SHORTAGES, LAMP, "projects", "schematic", "parts", "layout", "reviewer", "case", "firmware"].map(String::from).to_vec();
    desk.accounts = accounts_here();
    desk.model = opus();
    desk.helpers = vec![astra()];
}

struct Tale {
    crew: Crew,
    at: u64,
}

impl Tale {
    fn new(bot: &str, name: &str, job: Job) -> Self {
        let mut tale = Tale { crew: Crew::default(), at: 1_798_272_000 };
        tale.add(Event::Opened { seat: seat(name, bot, "", &[], job, opus()) });
        tale
    }

    fn add(&mut self, event: Event) {
        self.at += 17;
        self.crew.apply(self.at, event).expect("the scene's crew is valid");
    }

    fn start(&mut self, by: &str, seat: Seat) {
        let name = seat.name.clone();
        self.add(Event::Started { by: by.into(), seat });
        self.launch(&name);
    }

    fn launch(&mut self, name: &str) {
        self.add(Event::Launched { name: name.into(), launch: Launch { attempt: 1, pid: 1, born: 1, run: String::new(), retry: false } });
    }

    fn does(&mut self, name: &str, words: &str) {
        self.add(Event::Doing { name: name.into(), words: words.into() });
    }

    fn says(&mut self, from: Party, to: Party, text: &str, ask: bool, answers: Option<u64>, about: &[&str], choices: &[&str]) -> u64 {
        let number = self.crew.messages().len() as u64 + 1;
        let about = about.iter().map(|label| Pointer::Item { document: "board".into(), id: String::new(), label: (*label).into() }).collect();
        self.add(Event::Said(Message { number, from, to, text: text.into(), ask, answers, about, choices: choices.iter().map(|&words| Choice { label: words.into(), effect: String::new(), advised: false }).collect(), why: String::new(), on_behalf: None, passed: None }));
        number
    }

    fn ends(&mut self, name: &str, phase: Phase, text: &str, points: Vec<Point>) {
        self.add(Event::Ended { name: name.into(), phase, text: text.into(), points });
    }
}

fn seat(name: &str, bot: &str, job: &str, done: &[&str], access: Job, model: Model) -> Seat {
    Seat { name: name.into(), bot: bot.into(), run: String::new(), job: job.into(), done: done.iter().map(|&want| want.into()).collect(), checks: Vec::new(), access, model, project: None, tokens: 200_000, seconds: 1800, helpers: vec![astra(), opus()], team: Vec::new(), give: Vec::new(), part: None, full: false, makes: false, projects: Vec::new() }
}

fn bot(name: &str) -> Party {
    Party::Bot(name.into())
}

const ASKED: &str = "Swap the 13 V boost circuit for one that runs from USB, and keep the board the same size.";

fn working() -> Tale {
    let mut tale = Tale::new(PROGRAMMER, "lead", Job::Design);
    tale.says(Party::Person, bot("lead"), ASKED, false, None, &[], &[]);
    tale.launch("lead");
    tale.does("lead", "Read the board and the supply sheet");
    tale.does("lead", "Traced VPP from the boost circuit to the sockets");
    tale.says(bot("lead"), Party::Person, "The programmer needs 13 V only while it writes a chip, so a small boost from 5 V is enough. Schematic draws it, three helpers look for the converter, and Layout keeps the outline.", false, None, &[], &[]);
    tale.start("lead", seat("schematic", "schematic", "Replace the 13 V supply with a boost from USB 5 V", &["VPP reaches 12.5 to 13.5 V", "No electrical rule errors"], Job::Schematic, opus()));
    for (name, job) in [("parts-1", "Find a boost converter for 13 V from 5 V, in a package I can solder by hand"), ("parts-2", "Find an inductor and a diode for a 13 V boost at 50 mA"), ("parts-3", "Find a USB-C socket for power only")] {
        tale.start("lead", seat(name, "parts", job, &["In stock, 500 or more", "Datasheet on file"], Job::Read, astra()));
    }
    tale.start("lead", seat("layout", "layout", "Place and route the new supply inside the present outline", &["All nets routed", "The outline stays 95 × 80 mm"], Job::Layout, opus()));
    tale.does("schematic", "Drew the boost stage around U7");
    tale.does("parts-2", "Compared nine inductors");
    tale.ends("parts-3", Phase::Done, "TYPE-C-31-M-17 has 41,200 in stock at $0.11 and takes power only.", vec![Point { want: "In stock, 500 or more".into(), claim: Some((true, "41,200 at LCSC".into())), found: Some((true, "41,200".into())) }]);
    tale.add(Event::Noted(Note { key: "vpp".into(), text: "13 V at 50 mA, only while a chip is written".into(), source: "PIC16F84A datasheet, page 63".into(), means: String::new(), instead: String::new(), by: bot("lead") }));
    tale.add(Event::Noted(Note { key: "usb".into(), text: "USB-C socket TYPE-C-31-M-17, power only".into(), source: "LCSC C283540".into(), means: String::new(), instead: String::new(), by: bot("parts-3") }));
    tale.does("parts-1", "Reading the MT3608 datasheet");
    tale.does("layout", "Cleared the old supply from the left edge");
    tale.add(Event::Parked { name: "lead".into(), on: ["schematic", "parts-1", "parts-2", "layout"].map(String::from).to_vec() });
    tale
}

fn asking() -> Tale {
    let mut tale = working();
    let number = tale.says(bot("layout"), bot("schematic"), "Can the enable pin of U7 come from the other side of J1? Its present net crosses the socket rows.", true, None, &["U7", "J1"], &[]);
    tale.add(Event::Parked { name: "layout".into(), on: vec![format!("m{number}")] });
    tale
}

fn place(s: &mut State, tale: Tale, title: &str, member: &str) {
    let desk = &mut s.bots;
    let (id, bot) = ("now".to_owned(), tale.crew.lead().expect("a lead").seat.bot.clone());
    let project = desk.bots.get(&bot).and_then(|bot| bot.project.clone());
    desk.chats.push(Chat { id: id.clone(), bot, name: String::new(), project, title: title.into(), crew: tale.crew, draft: String::new(), unread: false, held: false, log: Vec::new() });
    desk.here = Here::Chat { chat: id, member: member.into() };
}

fn other(s: &mut State, id: &str, bot_id: &str, asked: &str, finish: impl FnOnce(&mut Tale)) {
    let mut tale = Tale::new(bot_id, "lead", Job::Design);
    tale.says(Party::Person, bot("lead"), asked, false, None, &[], &[]);
    tale.launch("lead");
    finish(&mut tale);
    let project: Option<PathBuf> = s.bots.bots.get(bot_id).and_then(|bot| bot.project.clone());
    s.bots.chats.push(Chat { id: id.into(), bot: bot_id.into(), name: String::new(), project, title: asked.into(), crew: tale.crew, draft: String::new(), unread: false, held: false, log: Vec::new() });
}

fn others(s: &mut State) {
    other(s, "a", LAMP, "Fit the touch strip along the front edge", |tale| {
        tale.does("lead", "Moving the touch strip to the front edge");
    });
    other(s, "b", SHORTAGES, "Weekly check, 21 December", |tale| {
        tale.ends("lead", Phase::Done, "Two parts run short for 25 boards: the 74HC125 and the 220 µF capacitor. Both have a replacement with the same footprint.", Vec::new());
    });
    other(s, "c", "case", "Is there room for a USB plug beside the lid screw?", |tale| {
        tale.says(bot("lead"), Party::Person, "How thick is the sleeve of your plug?", true, None, &[], &["Up to 11 mm", "Up to 13 mm"]);
        tale.add(Event::Parked { name: "lead".into(), on: vec!["m2".into()] });
    });
    other(s, "d", LEAD, "What is left before I can order both boards?", |tale| {
        tale.ends("lead", Phase::Done, "The lamp is ready. The programmer waits for its new 13 V supply.", Vec::new());
    });
    if let Some(chat) = s.bots.chats.iter_mut().find(|chat| chat.id == "b") { chat.unread = true; }
}

fn first(s: &mut State) {
    desk(s);
    let desk = &mut s.bots;
    desk.bots.retain(|id, _| !id.starts_with("custom-"));
    desk.order.retain(|id| !id.starts_with("custom-"));
}

fn none(s: &mut State) {
    first(s);
    s.bots.accounts.clear();
    s.bots.edit = rune::TextEdit::new("A rechargeable rear light for my bike");
}

fn list(s: &mut State) {
    desk(s);
    others(s);
    s.bots.here = Here::New { bot: PROGRAMMER.into(), project: s.bots.bots[PROGRAMMER].project.clone() };
}

fn crew_chat(s: &mut State) {
    desk(s);
    others(s);
    place(s, asking(), ASKED, "lead");
}

fn crew(s: &mut State) {
    crew_chat(s);
    s.bots.side = Some(Side::Crew);
}

fn member(s: &mut State) {
    crew(s);
    s.bots.here = Here::Chat { chat: "now".into(), member: "layout".into() };
}

fn asked(s: &mut State, message: Message, shortest: bool) {
    desk(s);
    others(s);
    let mut tale = working();
    let number = tale.crew.messages().len() as u64 + 1;
    tale.add(Event::Said(Message { number, from: bot("layout"), to: bot("lead"), ..message.clone() }));
    tale.add(Event::Parked { name: "layout".into(), on: vec![format!("m{number}")] });
    let passed = Message { number: number + 1, from: bot("lead"), to: Party::Person, on_behalf: Some("layout".into()), passed: Some(number), ..message };
    tale.add(Event::Said(passed));
    if !shortest {
        tale.add(Event::Noted(Note { key: "return".into(), text: "GND pour under L3, two vias at C2".into(), source: "Layout".into(), means: "The new supply stays quiet enough for the chip.".into(), instead: String::new(), by: bot("lead") }));
    }
    place(s, tale, ASKED, "lead");
    s.bots.side = Some(Side::Crew);
}

fn corner(why: &str, choices: [(&str, &str, bool); 2], about: &[&str]) -> Message {
    Message {
        number: 0, from: bot("lead"), to: Party::Person, text: "The boost inductor and the mounting hole H2 want the same corner. Which one moves?".into(), ask: true, answers: None,
        about: about.iter().map(|label| Pointer::Item { document: "board".into(), id: String::new(), label: (*label).into() }).collect(),
        choices: choices.map(|(label, effect, advised)| Choice { label: label.into(), effect: effect.into(), advised }).to_vec(), why: why.into(), on_behalf: None, passed: None,
    }
}

fn question(s: &mut State) {
    let message = corner("Both need 4.2 mm of the same edge, and the case is drawn around the holes.", [
        ("Move the inductor", "The case stays as it is. The supply trace gets 3 mm longer.", true),
        ("Move the hole", "The shortest supply trace. The case needs a new screw post.", false),
    ], &["L3", "H2"]);
    asked(s, message, false);
}

fn question_plain(s: &mut State) {
    asked(s, corner("", [("Move the inductor", "", false), ("Move the hole", "", false)], &["L3", "H2"]), true);
}

fn question_new(s: &mut State) {
    asked(s, crate::first_run::talk::question(kelvin_ax::talk::Talk::New), true);
}

fn stopped(s: &mut State) {
    desk(s);
    others(s);
    let mut tale = working();
    tale.start("layout", seat("layout-check", "reviewer", "Check the return path under L3", &[], Job::Read, astra()));
    tale.ends("layout", Phase::Stopped, "", Vec::new());
    tale.ends("layout-check", Phase::Stopped, "", Vec::new());
    place(s, tale, ASKED, "lead");
    s.bots.side = Some(Side::Crew);
}

fn held(s: &mut State) {
    crew_chat(s);
    if let Some(chat) = s.bots.chats.last_mut() { chat.held = true; }
    s.bots.side = Some(Side::Crew);
}

fn limit(s: &mut State) {
    desk(s);
    others(s);
    let mut tale = working();
    tale.ends("parts-1", Phase::Failed(Cause::Limit), "Codex reached its usage limit. It resets at 18:00.", Vec::new());
    tale.ends("lead", Phase::Failed(Cause::Limit), "Claude reached its usage limit. It resets at 18:00.", Vec::new());
    place(s, tale, ASKED, "lead");
    s.bots.side = Some(Side::Crew);
}

fn done(s: &mut State) {
    desk(s);
    others(s);
    let mut tale = working();
    for (name, result) in [("parts-1", "MT3608, 60,300 in stock at $0.07."), ("parts-2", "A 22 µH shielded inductor and an SS34 diode."), ("schematic", "VPP is 13.1 V at 50 mA in the simulation."), ("layout", "The supply fits in the old corner.")] {
        tale.ends(name, Phase::Done, result, Vec::new());
    }
    tale.launch("lead");
    tale.does("lead", "Merged the circuit and the layout");
    tale.ends("lead", Phase::Short, "The new supply runs from USB and fits the old outline. It gives **13.1 V at 50 mA** in the simulation. I could not confirm how hot `L3` gets, because its maker gives no thermal figure.", vec![
        Point { want: "Swap the 13 V boost circuit for one that runs from USB".into(), claim: Some((true, "13.1 V at 50 mA from 5 V".into())), found: Some((true, "Simulation: 13.1 V".into())) },
        Point { want: "Keep the board the same size".into(), claim: Some((true, "The outline did not change".into())), found: Some((true, "95.0 × 80.0 mm".into())) },
        Point { want: "No new rule violations".into(), claim: Some((true, "None".into())), found: Some((false, "One: L3 stands 0.12 mm from H2, 0.20 mm needed".into())) },
    ]);
    place(s, tale, ASKED, "lead");
    s.bots.side = Some(Side::Crew);
}

fn one(s: &mut State) {
    desk(s);
    others(s);
    let mut tale = Tale::new("layout", "lead", Job::Layout);
    tale.says(Party::Person, bot("lead"), "Is there room for a 100 nF capacitor beside pin 14 of U2?", false, None, &[], &[]);
    tale.launch("lead");
    tale.does("lead", "Measured the free space around U2");
    tale.ends("lead", Phase::Done, "Yes. An 0805 fits 2.1 mm from **pin 14**, on the side of `R12`. The nearest copper is 0.42 mm away.", Vec::new());
    tale.says(Party::Person, bot("lead"), "Put it there and connect it.", false, None, &[], &[]);
    tale.launch("lead");
    tale.does("lead", "Placed C9 beside U2");
    tale.does("lead", "Routing C9 to VCC");
    place(s, tale, "Is there room for a 100 nF capacitor beside pin 14 of U2?", "lead");
}

fn page(s: &mut State) {
    list(s);
    s.bots.page.memory.insert(PROGRAMMER.into(), "Uses 0805 passives so they can be soldered by hand.\nKeeps the board at 95 × 80 mm.\nOrders from LCSC first, then Mouser.".into());
    other(s, "e", PROGRAMMER, "Is the reset line safe without a pull-up?", |tale| {
        tale.ends("lead", Phase::Done, "Add 10 kΩ from MCLR to VCC.", Vec::new());
    });
    other(s, "f", PROGRAMMER, ASKED, |tale| {
        tale.does("lead", "Reading the MT3608 datasheet");
    });
    s.bots.here = Here::Page(PROGRAMMER.into());
}

fn stock_page(s: &mut State) {
    list(s);
    s.bots.here = Here::Page("layout".into());
}

fn faces(s: &mut State) {
    list(s);
    s.bots.page.sheet = true;
    s.bots.here = Here::Page(String::new());
}

fn new_bot(s: &mut State) {
    list(s);
    s.bots.here = Here::Page(String::new());
}

fn accounts(s: &mut State) {
    list(s);
    s.bots.here = Here::Accounts;
}

fn models(s: &mut State) {
    one(s);
    s.bots.picking = Some(super::picker::Picking::Chat);
}

fn none_accounts(s: &mut State) {
    none(s);
    s.bots.here = Here::Accounts;
}

fn history(s: &mut State) {
    list(s);
    s.bots.here = Here::History;
}

fn design(s: &mut State) {
    desk(s);
    others(s);
    place(s, working(), ASKED, "lead");
    s.set_view(super::super::View::Board);
    s.bots.side = Some(Side::Design);
    for (name, part) in [("schematic", "U2"), ("layout", "J1")] {
        let found = s.engine.as_ref().and_then(|engine| {
            let footprint = engine.design().pcb().footprints.iter().find(|footprint| footprint.reference() == part)?;
            Some(Pointer::Item { document: engine.design().name(kelvin_engine::core::DocId::Board), id: footprint.uuid.to_string(), label: part.into() })
        });
        s.bots.map.at.extend(found.map(|pointer| (name.to_owned(), pointer)));
    }
}

fn large(s: &mut State) {
    desk(s);
    others(s);
    let mut tale = Tale::new(PROGRAMMER, "lead", Job::Design);
    tale.says(Party::Person, bot("lead"), ASKED, false, None, &[], &[]);
    tale.launch("lead");
    tale.does("lead", "Split the work into power, sockets and checks");
    for (name, id) in [("schematic", "schematic"), ("layout", "layout"), ("reviewer", "reviewer"), ("case", "case")] {
        tale.start("lead", seat(name, id, "Own one part of the change", &[], Job::Design, opus()));
    }
    let team: [(&str, &[(&str, &str, &str)]); 4] = [
        ("schematic", &[("parts-1", "parts", "Find the boost converter"), ("parts-2", "parts", "Find the inductor and the diode"), ("parts-3", "parts", "Find the USB-C socket"), ("parts-4", "parts", "Check stock for every new part with a name long enough to be cut off at the end of the line"), ("firmware", "firmware", "Write the first hardware test")]),
        ("layout", &[("layout-1", "layout", "Place the new supply"), ("layout-2", "layout", "Route the sockets"), ("layout-3", "layout", "Pour the ground zones"), ("parts-5", "parts", "Measure the courtyard of L3"), ("reviewer-1", "reviewer", "Check the return path")]),
        ("reviewer", &[("reviewer-2", "reviewer", "Run the electrical rules"), ("reviewer-3", "reviewer", "Run the design rules"), ("reviewer-4", "reviewer", "Read the datasheets again")]),
        ("case", &[("case-1", "case", "Move the USB cutout"), ("case-2", "case", "Check the lid screws")]),
    ];
    for (by, helpers) in team {
        for &(name, id, job) in helpers {
            tale.start(by, seat(name, id, job, &[], Job::Read, astra()));
        }
    }
    tale.ends("parts-1", Phase::Done, "MT3608 is in stock and needs four parts.", Vec::new());
    tale.ends("parts-3", Phase::Done, "TYPE-C-31-M-17 takes power only.", Vec::new());
    tale.ends("parts-4", Phase::Failed(Cause::Limit), "Codex reached its usage limit. It resets at 18:00.", Vec::new());
    tale.ends("layout-2", Phase::Stopped, "", Vec::new());
    tale.ends("layout-3", Phase::Done, "Both zones are poured.", Vec::new());
    tale.ends("reviewer-3", Phase::Failed(Cause::Died), "", Vec::new());
    tale.ends("case-2", Phase::Done, "The lid screws clear the plug.", Vec::new());
    tale.ends("case", Phase::Done, "The cutout moved 1.5 mm.", Vec::new());
    for (from, to, text) in [("parts-2", "parts-1", "Which switching frequency did you pick? The inductor depends on it."), ("layout-1", "schematic", "Can the enable pin of U7 come from the other side of J1?")] {
        let number = tale.says(bot(from), bot(to), text, true, None, &[], &[]);
        tale.add(Event::Parked { name: from.into(), on: vec![format!("m{number}")] });
    }
    tale.add(Event::Parked { name: "lead".into(), on: ["schematic", "layout", "reviewer"].map(String::from).to_vec() });
    tale.add(Event::Noted(Note { key: "vpp".into(), text: "13 V at 50 mA, only while a chip is written".into(), source: "PIC16F84A datasheet, page 63".into(), means: String::new(), instead: String::new(), by: bot("lead") }));
    place(s, tale, ASKED, "lead");
    s.bots.side = Some(Side::Crew);
}

fn chief_tale(s: &mut State) -> (Tale, PathBuf, PathBuf) {
    first(s);
    let root = s.engine.as_ref().and_then(|engine| engine.design().dir.parent().map(PathBuf::from)).unwrap_or_default();
    let (lamp, weather) = (root.join("desk-lamp/desk-lamp.kicad_pro"), root.join("weather-station/weather-station.kicad_pro"));
    let chief = s.bots.bots["projects"].clone();
    let lead = Seat::lead(&chief, &s.bots.bots, Job::Whole, opus(), None, vec![lamp.clone(), weather.clone()]);
    let mut tale = Tale { crew: Crew::default(), at: 1_798_272_000 };
    tale.add(Event::Opened { seat: lead });
    (tale, lamp, weather)
}

fn made_tale(s: &mut State) -> Tale {
    let (mut tale, lamp, weather) = chief_tale(s);
    tale.says(Party::Person, bot("lead"), "A desk lamp I can dim, and a small weather station for the window.", false, None, &[], &[]);
    tale.launch("lead");
    tale.does("lead", "Agreed the plan for both");
    tale.says(bot("lead"), Party::Person, "Both will go on, so each gets a bot of its own. Desk lamp starts on the dimmer now.", false, None, &[], &[]);
    for (number, name, job, project, team) in [
        (21, "Desk lamp", "Look after the lamp board and its case.", lamp, ["layout", "case", "firmware"]),
        (22, "Weather station", "Look after the sensor board that sits by the window.", weather, ["schematic", "parts", "layout"]),
    ] {
        let mut made = own(number, name, job, Job::Whole);
        (made.account, made.model, made.effort, made.project, made.made_by) = (None, String::new(), String::new(), Some(project), Some("projects".into()));
        made.team = team.iter().map(|&id| mate(id, None, 1)).collect();
        tale.add(Event::Made { by: "lead".into(), bot: Box::new(made) });
    }
    let lamp_id = tale.crew.made()[0].id.clone();
    tale.start("lead", seat("desk-lamp", &lamp_id, "Draw the dimmer for the lamp", &["Dims from 0 to 100 %"], Job::Schematic, opus()));
    tale.does("desk-lamp", "Choosing the LED driver");
    tale.add(Event::Parked { name: "lead".into(), on: vec!["desk-lamp".into()] });
    tale
}

fn made(s: &mut State) {
    let tale = made_tale(s);
    for bot in tale.crew.made().to_vec() {
        s.bots.order.insert(0, bot.id.clone());
        s.bots.store.layout.fresh.insert(bot.id.clone());
        s.bots.bots.insert(bot.id.clone(), bot);
    }
    place(s, tale, "A desk lamp and a weather station", "lead");
}

fn page_made(s: &mut State) {
    made(s);
    let id = s.bots.order[1].clone();
    s.bots.here = Here::Page(id);
}

const BEFORE: &str = "Look after this board. Split larger changes between the specialists and check their work together before you show it.";
const AFTER: &str = "Look after this board. Split larger changes between the specialists and check their work together before you show it. Keep every new part hand solderable, 0805 or larger.";

fn taught(s: &mut State) {
    desk(s);
    others(s);
    let mut tale = working();
    tale.add(Event::Taught { by: "lead".into(), bot: PROGRAMMER.into(), instructions: AFTER.into(), because: "You said you solder these by hand".into() });
    tale.add(Event::Taught { by: "lead".into(), bot: PROGRAMMER.into(), instructions: format!("{AFTER} Order from LCSC first."), because: "The stock check failed twice".into() });
    if let Some(bot) = s.bots.bots.get_mut(PROGRAMMER) { bot.instructions = AFTER.into(); }
    let version = |text: String, at: u64, by: Option<&str>, because: &str, standing: Lessons, key: &str| Version { text, at, by: by.map(Into::into), because: because.into(), standing, key: key.into(), before: BEFORE.into() };
    let now = super::now();
    s.bots.store.versions.insert(PROGRAMMER.into(), vec![
        version(BEFORE.into(), 0, None, "", Lessons::Used, ""),
        version(AFTER.into(), now - 7200, Some(PROGRAMMER), "You said you solder these by hand", Lessons::Used, "now:0"),
        version(format!("{AFTER} Order from LCSC first."), now - 600, Some(PROGRAMMER), "The stock check failed twice", Lessons::Unused, "now:1"),
    ]);
    place(s, tale, ASKED, "lead");
}

fn page_versions(s: &mut State) {
    taught(s);
    s.bots.here = Here::Page(PROGRAMMER.into());
    s.bots.page.bound = PROGRAMMER.into();
    s.bots.page.name = rune::TextEdit::new("PIC programmer");
    s.bots.page.instructions = rune::TextEdit::new(AFTER);
    s.bots.page.earlier = true;
    s.bots.page.version = Some(2);
}
