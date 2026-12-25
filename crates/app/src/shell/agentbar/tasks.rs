use rune::{Color, Cursor, El, Icon, col, icon, row, spacer, text};

use super::super::chrome::{Cut, disabled_with, icon_button, scrolled};
use super::super::ghost_diff::Drc;
use super::super::keymap::Action;
use super::super::{State, View, dock, icons};
use super::store::{Conversation, Outcome};
use super::{Line, chat, glyph, line, review};
use crate::theme::{motion, radius, space, step, text as ty};

const RAIL: f32 = 52.0;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Direction {
    List,
    Rail,
    Desk,
}

pub(super) struct Workspace {
    direction: Direction,
    was_open: bool,
    was_docked: bool,
    panels: bool,
    picking: bool,
}

pub(in crate::shell) fn shown(s: &State) -> bool {
    s.agent_bar.workspace.is_some() && chat::shown(s)
}

pub(super) fn enter(s: &mut State, direction: Direction) {
    let was_open = s.agent_bar.open;
    let was_docked = s.agent_bar.docked;
    let panels = s.ui.panels;
    if !was_open {
        super::toggle(s);
    }
    dock::keeping_still(s, |s| {
        let bar = &mut s.agent_bar;
        bar.workspace = Some(Workspace { direction, was_open, was_docked, panels, picking: false });
        bar.docked = true;
        bar.menu = None;
        s.ui.panels = true;
    });
}

pub(in crate::shell) fn toggle(s: &mut State) {
    if !crate::ai_switch::on(s) {
        return;
    }
    if s.agent_bar.workspace.is_some() {
        dock::keeping_still(s, |s| {
            let bar = &mut s.agent_bar;
            if let Some(old) = bar.workspace.take() {
                bar.open = old.was_open;
                bar.docked = old.was_docked;
                bar.menu = None;
                bar.edit.focused = false;
                s.ui.panels = old.panels;
            }
        });
    } else {
        enter(s, Direction::List);
    }
}

pub(in crate::shell) fn switch(s: &State, wide: bool) -> El {
    let c = &s.theme.c;
    let active = s.agent_bar.workspace.is_some();
    let label = if active { "Back to editor" } else { "Open agent mode" };
    row().key("agent-workspace").h(space::ROW_H).px(step::S2).gap(step::S1H).items_center()
        .radius(radius::BUTTON).fill(if active { c.active } else { Color::TRANSPARENT })
        .hover(c.hover).press(c.pressed).motion(motion::FAST).cursor(Cursor::Pointer).focusable(true)
        .role("button").label(label).help(label).help_keys(s.keymap.caps(Action::AgentWorkspace))
        .child(icon(&glyph::TASKS, 16.0).color(c.ink))
        .children(wide.then(|| text("Agents").font(ty::BODY_MEDIUM).color(c.ink)))
        .on_press(|s: &mut State| s.run(Action::AgentWorkspace))
}

pub(super) fn width(s: &State, room: f32) -> f32 {
    let Some(work) = s.agent_bar.workspace.as_ref() else { return 0.0 };
    if room < RAIL {
        0.0
    } else if work.direction == Direction::Rail || room < 212.0 {
        RAIL
    } else if work.direction == Direction::Desk {
        room.min(272.0)
    } else {
        room.min(244.0)
    }
}

pub(super) fn on_drawing(s: &State) -> bool {
    shown(s) && s.agent_bar.workspace.as_ref().is_some_and(|work| work.direction == Direction::Rail) && line::of(s) == Line::Review
}

fn title(chat: &Conversation) -> &str {
    let prompt = chat.turns.first().map_or(chat.draft.as_str(), |turn| turn.prompt.as_str());
    prompt.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("New task")
}

fn subtitle(chat: &Conversation, reviewing: bool) -> (&'static Icon, &str) {
    if reviewing {
        return (&glyph::PLACEMENT, "Ready for review");
    }
    if !chat.draft.is_empty() {
        return (&icons::SHEETS, "Draft");
    }
    match chat.turns.last() {
        None => (&glyph::TASKS, "Start a conversation"),
        Some(turn) => match &turn.outcome {
            Outcome::Running => (&glyph::TRACE, turn.steps.last().map_or("Working", String::as_str)),
            Outcome::Failed(problem) => (&icons::MARK, problem),
            Outcome::Stopped => (&glyph::HISTORY, "Stopped"),
            Outcome::Answered => (&icons::CHECKS, turn.reply.lines().next().unwrap_or("Answered")),
        }
    }
}

fn pick(s: &mut State) {
    if let Some(work) = &mut s.agent_bar.workspace {
        work.picking = !work.picking;
    }
}

pub(super) fn has_new(s: &State) -> bool {
    let frame = super::super::frame::Frame::of(s, s.ui.window_size);
    frame.sidebar > 0.0 && s.agent_bar.workspace.as_ref().is_some_and(|work| work.direction != Direction::Desk)
}

pub(super) fn choosing(s: &State) -> bool {
    s.agent_bar.workspace.as_ref().is_some_and(|work| work.picking)
}

fn open(s: &mut State, id: Option<u64>) {
    if choosing(s) {
        pick(s);
    }
    if Some(s.agent_bar.history.active.id) != id {
        super::select_chat(s, id);
    }
}

fn blocked(s: &State) -> Option<&'static str> {
    if s.agents.pending.is_some() {
        Some("Review the proposed edit first")
    } else {
        s.agent_bar.running.is_some().then_some("Stop the run before changing tasks")
    }
}

fn item(s: &State, chat: &Conversation, compact: bool) -> El {
    let c = &s.theme.c;
    let id = chat.id;
    let active = id == s.agent_bar.history.active.id;
    let reviewing = active && line::of(s) == Line::Review;
    let (face, detail) = subtitle(chat, reviewing);
    let name = title(chat);
    let label = format!("{name}. {detail}");
    let ink = if reviewing { c.accent } else if active { c.ink } else { c.ink_muted };
    let button = row().key(format!("agent-task-{id}")).min_w(0.0).radius(radius::ROW)
        .fill(if active { c.selected_wash } else { Color::TRANSPARENT }).hover(c.hover).press(c.pressed)
        .cursor(Cursor::Pointer).focusable(true).role("button").label(&label).help(label)
        .child(icon(face, 16.0).color(ink));
    let button = if compact {
        button.size(36.0, 36.0).items_center().justify_center()
    } else {
        button.px(step::S2).py(step::S2H).gap(step::S2H).items_center()
            .child(col().min_w(0.0).grow(1.0).gap(step::HALF)
                .child(Cut::Tail.text(name).font(if active { ty::BODY_STRONG } else { ty::BODY_MEDIUM }).color(c.ink).max_lines(1).min_w(0.0))
                .child(Cut::Tail.text(detail).font(ty::LABEL).color(if reviewing { c.accent } else { c.ink_muted }).max_lines(1).min_w(0.0)))
    };
    if !active && let Some(why) = blocked(s) {
        button.help(why)
    } else {
        button.on_press(move |s: &mut State| open(s, Some(id)))
    }
}

fn list(s: &State, compact: bool) -> El {
    let mut chats: Vec<_> = s.agent_bar.history.chats().collect();
    chats.sort_unstable_by_key(|chat| std::cmp::Reverse(chat.id));
    scrolled(col().key("agent-task-list").min_h(0.0).min_w(0.0).grow(1.0).padding(step::S2)
        .gap(if compact { step::S2 } else { step::HALF }))
        .role("region").label("Saved tasks")
        .children(chats.into_iter().map(|chat| item(s, chat, compact)))
}

fn new_task(s: &State) -> El {
    let c = &s.theme.c;
    let button = icon_button(c, "task-new".into(), &icons::PLUS, space::ICON_BUTTON, false).role("button").label("New task");
    if let Some(why) = blocked(s) {
        disabled_with(button, Some(why))
    } else {
        button.help("New task").on_press(|s: &mut State| open(s, None))
    }
}

pub(super) fn heading(s: &State) -> El {
    let c = &s.theme.c;
    let active = &s.agent_bar.history.active;
    let name = title(active);
    let label = if choosing(s) { "Back to conversation" } else { "Switch tasks" };
    row().key("task-chooser").min_w(0.0).shrink().mx(-step::S1H).px(step::S1H).h(space::ROW_H)
        .gap(step::S1H).items_center().radius(radius::ROW).hover(c.hover).press(c.pressed)
        .cursor(Cursor::Pointer).focusable(true).role("button").label(label).help(label)
        .child(Cut::Tail.text(if choosing(s) { "All tasks" } else { name }).font(ty::BODY_STRONG).color(c.ink).max_lines(1).min_w(0.0).shrink())
        .child(icon(&icons::CHEVRON_DOWN, 13.0).color(c.ink_muted)).on_press(pick)
}

pub(super) fn picker(s: &State) -> El {
    list(s, false)
}

pub(super) fn locate(s: &mut State) {
    let Some(bounds) = s.agents.ghost.as_ref().and_then(|ghost| ghost.bounds()) else { return };
    let (lo, hi) = (bounds.origin(), bounds.end());
    s.set_view(View::Board);
    let centre = [(f64::from(lo.x) + f64::from(hi.x)) / 2.0, (f64::from(lo.y) + f64::from(hi.y)) / 2.0];
    let canvas = &mut s.canvases[super::super::BOARD];
    let [width, height] = canvas.viewport();
    let wide = (f64::from(hi.x) - f64::from(lo.x)).max(16e6);
    let high = (f64::from(hi.y) - f64::from(lo.y)).max(16e6);
    canvas.jump_to((centre, (width / wide).min(height / high) / 2.4));
}

fn evidence(s: &State) -> El {
    let c = &s.theme.c;
    let task = &s.agent_bar.history.active;
    let request = task.turns.last().map_or(title(task), |last| &last.prompt);
    let mut body = scrolled(col().key("task-evidence").min_h(0.0).grow(1.0).padding(step::S4).gap(step::S2))
        .child(text("Request").font(ty::LABEL_STRONG).color(c.ink_muted))
        .child(text(request).font(ty::BODY_MEDIUM).color(c.ink).wrap_anywhere());
    if let Some(ghost) = s.agents.ghost.as_ref().filter(|_| !s.proposal_stale()) {
        body = body.child(text("On the drawing").font(ty::LABEL_STRONG).color(c.ink_muted).pt(step::S4))
            .children(review::edit_lines(s).into_iter().map(|line| text(line).font(ty::BODY).color(c.ink).wrap_anywhere()))
            .child(row().child(super::view::soft(c, "task-locate", "Show the proposed change").gap(step::S1H).px(step::S1H).ml(-step::S1H)
                .child(icon(&icons::MARK, 15.0).color(c.accent))
                .child(text("Show change").font(ty::LABEL_STRONG).color(c.accent)).on_press(locate)));
        if let Drc::Delta { new, cleared } = &ghost.drc {
            body = body.child(text("Board checks").font(ty::LABEL_STRONG).color(c.ink_muted).pt(step::S4))
                .child(text(format!("{} new, {} cleared", new.len(), cleared.len())).font(ty::BODY_STRONG).color(if new.is_empty() { c.ink } else { c.error }))
                .children(new.iter().map(|line| text(line).font(ty::LABEL).color(c.ink).wrap_anywhere().py(step::S1)));
        }
    }
    body
}

pub(in crate::shell) fn navigator(s: &State, width: f32) -> El {
    let c = &s.theme.c;
    let compact = width <= RAIL;
    let desk = !compact && s.agent_bar.workspace.as_ref().is_some_and(|work| work.direction == Direction::Desk);
    let header = row().h(space::HEADER_H).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.rule);
    let header = if compact {
        header.justify_center().child(icon_button(c, "task-expand".into(), &icons::SIDEBAR, space::ICON_BUTTON, false)
            .role("button").label("Show task names").help("Show task names").on_press(pick))
    } else {
        header.pl(step::S4).pr(step::S2).child(text(if desk { "Review" } else { "Tasks" }).font(ty::BODY_STRONG).color(c.ink))
            .child(spacer()).children((!desk).then(|| new_task(s)))
    };
    col().key("task-navigator").min_h(0.0).min_w(0.0).grow(1.0)
        .child(header)
        .child(if desk { evidence(s) } else { list(s, compact) })
        .children(compact.then(|| row().justify_center().py(step::S2).child(new_task(s))))
}
