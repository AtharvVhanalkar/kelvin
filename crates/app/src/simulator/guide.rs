use std::sync::mpsc::{Receiver, channel};

use rune::{Cursor, El, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize};
use kelvin_engine::core::Stamp;
use kelvin_engine::sim::simulator::command_dialog::command_form;
use kelvin_engine::sim::simulator::queries::simulation_input;
use serde_json::Value;

use super::view::pill;
use super::{analysis, sim};
use crate::shell::{State, View, chrome};
use crate::theme::{Colors, motion, radius, space, text as ty};

const TRAN: &str = ".tran 10u 10m";
const AC: &str = ".ac dec 20 1 1meg";
const OP: &str = ".op";
const SOURCE_SYMBOL: &str = "Simulation_SPICE:VDC";
const GROUND_SYMBOL: &str = "power:GND";

pub struct Guide {
    stamp: Option<Stamp>,
    reading: Option<Receiver<Result<Value, String>>>,
    pub sources: Vec<String>,
    pub ground: bool,
    pub nets: Vec<String>,
    pub directive: String,
    pub error: Option<String>,
}

impl Guide {
    fn unread(s: &State) -> Guide {
        let stamp = s.engine.as_ref().map(|engine| engine.stamp());
        let mut guide = Guide { stamp, reading: None, sources: Vec::new(), ground: false, nets: Vec::new(), directive: String::new(), error: None };
        match s.engine.as_ref().map(simulation_input) {
            Some(Ok(loaded)) => {
                let read = move || command_form(&loaded, "*").map_err(|error| error.to_string());
                if rune::is_headless() || cfg!(test) {
                    guide.accept(read());
                    return guide;
                }
                let (send, reading) = channel();
                let waker = s.waker.clone();
                std::thread::Builder::new()
                    .name("kelvin-simulator-guide".into())
                    .spawn(move || {
                        let _ = send.send(read());
                        if let Some(waker) = waker {
                            waker();
                        }
                    })
                    .expect("the simulator guide thread starts");
                guide.reading = Some(reading);
            }
            Some(Err(error)) => guide.error = Some(error.to_string()),
            None => {}
        }
        guide
    }

    fn accept(&mut self, reply: Result<Value, String>) {
        self.reading = None;
        match reply {
            Ok(reply) => {
                let list = |value: &Value| value.as_array().into_iter().flatten().filter_map(|item| item.as_str().map(str::to_owned)).collect::<Vec<_>>();
                self.sources = list(&reply["sources"]["V"]);
                self.sources.extend(list(&reply["sources"]["I"]));
                let nets = list(&reply["nets"]);
                self.ground = nets.iter().any(|net| net == "0" || net.eq_ignore_ascii_case("gnd"));
                self.nets = nets.into_iter().filter(|net| net != "0" && !net.eq_ignore_ascii_case("gnd") && !net.starts_with("unconnected-")).collect();
                self.directive = reply["directives"].as_str().unwrap_or_default().trim().to_owned();
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn voltage_source(&self) -> Option<&str> {
        self.sources.iter().find(|name| name.starts_with('V')).map(String::as_str)
    }
}

impl State {
    pub fn simulator_guide_open(&mut self) {
        let guide = Guide::unread(self);
        sim(self).guide = Some(Box::new(guide));
        self.simulator_guide_default();
    }

    fn simulator_guide_default(&mut self) {
        let simulator = sim(self);
        let none_given = simulator.guide.as_ref().is_some_and(|guide| guide.reading.is_none() && guide.directive.is_empty());
        if none_given && simulator.command.text.is_empty() {
            simulator.command = rune::TextEdit::new(TRAN);
        }
    }

    pub fn simulator_guide_toggle(&mut self) {
        if sim(self).guide.take().is_none() {
            self.simulator_guide_open();
        }
    }

    pub fn simulator_guide_refresh(&mut self) -> bool {
        let stamp = self.engine.as_ref().map(|engine| engine.stamp());
        let Some(guide) = self.simulator.as_mut().and_then(|simulator| simulator.guide.as_mut()) else { return false };
        if let Some(reading) = guide.reading.as_ref() {
            let Ok(reply) = reading.try_recv() else { return false };
            guide.accept(reply);
            self.simulator_guide_default();
            return true;
        }
        if guide.stamp == stamp {
            return false;
        }
        let mut next = Guide::unread(self);
        if let Some(guide) = sim(self).guide.take() {
            next.sources = guide.sources;
            next.ground = guide.ground;
            next.nets = guide.nets;
            next.directive = guide.directive;
        }
        sim(self).guide = Some(Box::new(next));
        true
    }

    fn simulator_guide_place(&mut self, lib_id: &str) {
        self.simulator_expand(false);
        self.set_view(View::Schematic);
        crate::shell::tools::start_symbol_place(self, lib_id.to_owned(), false);
    }

    fn simulator_guide_analysis(&mut self, command: String) {
        sim(self).command = rune::TextEdit::new(command);
    }

    fn simulator_guide_signal(&mut self, signal: String) {
        let chosen = &mut sim(self).chosen;
        match chosen.iter().position(|name| *name == signal) {
            Some(at) => {
                chosen.remove(at);
            }
            None => chosen.push(signal),
        }
    }

    pub fn simulator_run_if_example(&mut self) {
        if let Some(file) = self.manager.run_example_when_loaded.take()
            && self.manager.project() == Some(file.as_path())
        {
            self.open_simulator();
            if self.simulator.is_some() {
                self.simulator_expand(false);
                self.simulator_run();
            }
        }
    }

    pub fn simulator_guide_open_example(&mut self) {
        self.before_leaving_the_project(|s| match crate::project_manager::demo::write_example() {
            Ok(file) => {
                crate::project_manager::open_in_place(s, file.clone(), false);
                if s.manager.project() == Some(file.as_path()) {
                    s.manager.run_example_when_loaded = Some(file);
                }
            }
            Err(error) => s.say(crate::shell::feedback::Kind::Refusal { near: None }, super::TITLE, format!("The example circuit could not be written: {error}")),
        });
    }
}

fn step(c: &Colors, number: usize, title: &str, done: bool, body: El) -> El {
    let mark = el()
        .w(space::FIELD_H)
        .h(space::FIELD_H)
        .center()
        .shrink()
        .radius(radius::FULL)
        .fill(if done { c.active } else { c.hover })
        .child(text(if done { "\u{2713}".to_owned() } else { number.to_string() }).font(ty::LABEL_STRONG).color(c.ink));
    row()
        .key(format!("sim-guide-step-{number}"))
        .gap(12.0)
        .items_start()
        .role("group")
        .label(format!("Step {number}: {title}{}", if done { ", done" } else { "" }))
        .child(mark)
        .child(col().grow(1.0).min_w(0.0).gap(8.0).child(text(title.to_owned()).font(ty::BODY_STRONG).color(c.ink)).child(body))
}

fn note(c: &Colors, words: impl Into<String>) -> El {
    text(words.into()).font(ty::LABEL).color(c.ink_muted).wrap().into()
}

fn choice(c: &Colors, key: &str, name: &str, hint: &str, on: bool, command: String) -> El {
    let line = col()
        .key(format!("sim-guide-{key}"))
        .px(space::ROW_PAD)
        .py(4.0)
        .radius(radius::ROW)
        .cursor(Cursor::Pointer)
        .press(c.pressed)
        .focusable(true)
        .motion(motion::FAST)
        .role("radio")
        .checked(on)
        .label(format!("{name}. {hint}"))
        .on_press(move |s: &mut State| s.simulator_guide_analysis(command.clone()))
        .child(text(name.to_owned()).font(if on { ty::LABEL_STRONG } else { ty::LABEL }).color(c.ink))
        .child(text(hint.to_owned()).font(ty::LABEL).color(c.ink_muted).wrap());
    chrome::row_state(line, c, if on { chrome::RowState::Selected } else { chrome::RowState::Rest })
}

fn analysis_step(c: &Colors, guide: &Guide, command: &str) -> El {
    let page = analysis::page_of_command(command);
    let mut rows = col().gap(4.0).role("radiogroup").label("Analysis");
    if !guide.directive.is_empty() {
        let first = guide.directive.lines().next().unwrap_or_default();
        rows = rows.child(choice(c, "directive", "As the schematic says", first, command.is_empty(), String::new()));
    }
    rows = rows
        .child(choice(c, "tran", analysis::plain_name("tran"), "Voltages and currents as they change", page == "tran", TRAN.to_owned()))
        .child(choice(c, "ac", analysis::plain_name("ac"), "Gain and phase of a filter or amplifier. A source needs an AC value, such as ac=1.", page == "ac", AC.to_owned()));
    if let Some(source) = guide.voltage_source() {
        rows = rows.child(choice(c, "dc", analysis::plain_name("dc"), &format!("Step {source} from 0 V to 5 V"), page == "dc", format!(".dc {source} 0 5 0.1")));
    }
    rows = rows.child(choice(c, "op", analysis::plain_name("op"), "One resting voltage for each net", page == "op", OP.to_owned()));
    if command.is_empty() {
        return rows;
    }
    rows.child(row().pl(space::ROW_PAD).gap(8.0).items_center().child(text("SPICE command").font(ty::LABEL).color(c.ink_muted)).child(text(command.to_owned()).font(ty::MONO).color(c.ink)))
}

fn signal_step(c: &Colors, guide: &Guide, command: &str, chosen: &[String]) -> El {
    if analysis::page_of_command(command) == "op" {
        return note(c, "Steady values show every net; there is nothing to pick.");
    }
    if guide.nets.is_empty() {
        return note(c, "Connect parts with wires to get signals to plot.");
    }
    let chips = row().gap(4.0).flex_wrap().children(guide.nets.iter().map(|net| {
        let signal = format!("V({net})");
        let on = chosen.contains(&signal);
        let pressed = signal.clone();
        pill(c, &format!("guide-signal-{net}"), &signal, on, move |s: &mut State| s.simulator_guide_signal(pressed.clone())).checked(on).border(0.5, c.edge)
    }));
    let hint = if chosen.is_empty() { "Nothing picked: the first two voltages are plotted." } else { "You can add or remove signals after the run." };
    col().gap(4.0).child(chips).child(note(c, hint))
}

pub(super) fn panel(s: &State, c: &Colors, w: f32, h: f32) -> El {
    let Some(simulator) = s.simulator.as_ref() else { return el() };
    let Some(guide) = simulator.guide.as_ref() else { return el() };
    let k = &simulator.kit;
    let command = simulator.command.text.trim();

    let example = row()
        .gap(12.0)
        .items_center()
        .flex_wrap()
        .child(text("New to SPICE? Try a filter that is ready to run.").font(ty::LABEL).color(c.ink_muted))
        .child(Button::new("Open example circuit").control_size(ControlSize::Regular).on_press(|s: &mut State| s.simulator_guide_open_example()).build(k).key("sim-guide-example"));

    let source = if let Some(name) = guide.sources.first() {
        let extra = if guide.sources.len() > 1 { format!(" and {} more", guide.sources.len() - 1) } else { String::new() };
        note(c, format!("{name}{extra} drives the circuit."))
    } else {
        col().gap(4.0).child(note(c, "Place a voltage source, then wire it into the circuit.")).child(row().child(Button::new("Add voltage source").control_size(ControlSize::Regular).on_press(|s: &mut State| s.simulator_guide_place(SOURCE_SYMBOL)).build(k).key("sim-guide-source")))
    };
    let ground = if guide.ground {
        note(c, "A ground symbol is connected. Voltages are measured against it.")
    } else {
        col().gap(4.0).child(note(c, "Every circuit needs a ground (GND) to measure voltages against.")).child(row().child(Button::new("Add ground").control_size(ControlSize::Regular).on_press(|s: &mut State| s.simulator_guide_place(GROUND_SYMBOL)).build(k).key("sim-guide-ground")))
    };

    let run = row()
        .gap(space::BUTTON_GAP)
        .items_center()
        .flex_wrap()
        .child(Button::new("Run simulation").variant(ButtonVariant::Submit).control_size(ControlSize::Regular).on_press(|s: &mut State| s.simulator_run()).build(k).key("sim-guide-run"))
        .child(Button::new("Skip the guide").control_size(ControlSize::Regular).on_press(|s: &mut State| s.simulator_guide_toggle()).build(k).key("sim-guide-skip"));

    let body = col()
        .key("sim-guide")
        .w(w)
        .px(space::DIALOG_PAD)
        .py(16.0)
        .gap(16.0)
        .child(col().gap(4.0).child(text("Set up a simulation").font(ty::BODY_STRONG).color(c.ink)).child(example))
        .children(guide.error.as_ref().map(|error| text(error.clone()).font(ty::LABEL).color(c.error).wrap()))
        .child(step(c, 1, "A source", !guide.sources.is_empty(), source))
        .child(step(c, 2, "Ground", guide.ground, ground))
        .child(step(c, 3, "Choose an analysis", true, analysis_step(c, guide, command)))
        .child(step(c, 4, "Pick signals", !simulator.chosen.is_empty(), signal_step(c, guide, command, &simulator.chosen)))
        .child(step(c, 5, "Run", false, run));
    chrome::scrolled(col().w(w).h(h).min_h(0.0)).child(body)
}
